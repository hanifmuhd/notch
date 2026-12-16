# Notch for macOS — first version

Date: 2026-12-14. Branch: `feature/macos`. Approved by the owner in conversation ("go with your design").

## Why

The owner's friend uses a Mac and wants Notch. Nobody involved has a Mac to test on: the owner
builds from WSL, so the Mac build runs on GitHub's Macs, and the friend is the first real tester.

## Goals

- The notch sits in the Mac menu bar: centred on the camera notch on MacBooks that have one,
  centred at the top of the screen on Macs without one. Hover or click opens the panel as on Windows.
- Pages: Usage, Prayer, Sessions. Task alerts (needs-you, finished) from Claude Code hooks, with
  their notifications and sounds.
- Claude Code is the Mac's own (`claude`, like Linux): no WSL. Install and Log in buttons open
  Terminal with Anthropic's official `install.sh` / `claude auth login`.
- Menu bar icon (tray) with the same menu; "Start when I log in"; no Dock icon.
- Hidden while an app is in full screen.
- A `Notch.dmg` (universal: Apple Silicon and Intel) attached to every release, built by GitHub
  Actions from the release tag.

## Non-goals (this version)

- No Update button on the Mac (no signed .app updater yet). The friend downloads the new `.dmg`.
- No Music page (macOS 15.4+ blocks other apps from reading what is playing) and no PC page.
- No Apple Developer signing or notarisation (costs US$99/year). The README tells Mac users how
  to allow it once: System Settings > Privacy & Security > Open Anyway.
- No taskbar mode, no screen-recording or camera/mic dot, no jump-to-session window focus.

## Anti-goals

- Must not change behaviour on Windows or Linux. Every Mac change sits behind
  `cfg(target_os = "macos")` or a Mac platform check in the page script; Windows and Linux tests
  stay green.
- Never read or use the Claude login token (same rule as everywhere in Notch).
- Must not cover the menu bar's own items: only the notch's shape takes the mouse; clicks beside
  it reach the menu bar.

## Constraints

- No Mac to test on. The Mac code must compile and its tests pass on GitHub's macOS runner;
  behaviour on screen is checked by the friend with a short checklist (docs/MAINTAINING.md).
  Whatever the runner can show without a person (app starts, window exists, a screenshot if the
  runner allows it) is checked there.
- GitHub Actions is free for this public repo; macOS runners are available.
- GUI apps on macOS start with a short PATH (`/usr/bin:/bin:/usr/sbin:/sbin`). `~/.local/bin`
  (Anthropic's native installer) is already put first; `/opt/homebrew/bin` and `/usr/local/bin`
  (Homebrew installs of Claude Code) are added on the Mac.

## Approaches considered

1. **Same Tauri app, Mac branches, built on GitHub Actions (picked).** Reuses everything the
   Linux port already made platform-neutral (Local source, hooks under `$HOME`, hit rects,
   settings wording). Cost: Mac window code written without seeing it run.
2. **Rent a Mac in the cloud (MacinCloud etc.) to build and look at it.** Lets us see the notch,
   but costs money each month and still is not the friend's machine. Not worth it for a first version.
3. **Separate native Swift app.** Best Mac feel, but a second codebase with none of the existing
   logic. Ruled out.

## How it works (decided)

- **Window level and Spaces.** Tauri's always-on-top puts a window under the menu bar. On the
  Mac the notch window's level is raised above the menu bar (status-window level) and it joins
  all Spaces as a stationary window that is not a full-screen auxiliary. macOS then leaves it out
  of full-screen Spaces, which gives the full-screen hide with no polling.
- **Camera notch.** The notch is centred on the screen's middle at y = 0, which is where a
  MacBook's camera notch is, so no notch detection is needed. Its resting size stays as on Windows;
  tuning it to the menu bar height waits for the friend's screenshot.
- **Click-through.** As on Windows: the window ignores the mouse until the pointer is over the
  shape the page reports; a small loop reads the pointer position (Tauri's cross-platform
  cursor position) and switches it. Same fast/slow polling as Windows.
- **No Dock icon.** The app runs as an accessory app; the menu bar icon is how to reach it.
- **Transparent window.** Tauri needs `macOSPrivateApi` for transparent windows on the Mac. It
  only matters for the App Store, which Notch is not on.
- **Terminal for Install / Log in.** `osascript` asks Terminal to run the script. Terminal does
  not tell Notch when the window closes, so Notch looks for Claude Code again on its normal
  refresh after that.
- **Hooks.** Same `~/.claude/settings.json` exec-form hook, pointing at the binary inside
  `Notch.app`. Notch already rewrites hooks on start, so moving the app to Applications fixes the
  path at the next start.
- **Page script.** The Mac is detected like Linux (`navigator.platform` starts with `Mac`): Top
  only, no "Get usage from", no Music/PC tabs, no Update button.
- **Build and release.** A workflow on the GitHub macOS runner runs `cargo test` and
  `cargo tauri build --bundles dmg --target universal-apple-darwin` (ad-hoc signed, as Apple
  Silicon requires). On a release tag it attaches `Notch.dmg` to the release; it can also be run
  by hand to make a test `.dmg` from a branch.

## Settled while writing this up (my calls)

- Start at login already uses the autostart plugin's LaunchAgent mode on the Mac; nothing new.
- Sounds play through the page's `Audio`. macOS's web view may require a click before audio
  plays; if wry does not already allow it, the builder allows it for this window, and the
  friend's checklist includes "a finished-task bell plays".
- Notifications go through the existing notification plugin; an ad-hoc signed app may need the
  friend to allow notifications once. That goes in the checklist and the README.
- The menu bar icon uses a template (black and clear) version of the current icon so macOS tints
  it for light and dark menu bars.

## Left to the builder

- Exact Objective-C calls (via the `objc2` crates Tauri already uses) for the window level,
  collection behaviour and activation policy.
- Whether the runner can take a screenshot of the running app; use it if so.
- The wording of the README's Mac section and the friend's test checklist.

## Release

- Version 1.14.0 adds the Mac. Every release from then attaches `Notch.dmg` too.
- The friend tests a hand-run `.dmg` from `feature/macos` first; only after their OK is it merged
  and released.
