# Notch for macOS Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A first Mac build of Notch (menu-bar notch with Usage, Prayer, Sessions and task alerts), shipped as `Notch.dmg` built on GitHub's Macs.

**Architecture:** The same Tauri app with `cfg(target_os = "macos")` branches beside the existing Windows and Linux ones. Mac-only window calls go in one new file, `src-tauri/src/macos.rs`. The page hides what the Mac lacks, the way it already does for Linux. A GitHub Actions workflow on a macOS runner tests and builds the `.dmg`, because no Mac is available locally.

**Tech Stack:** Rust, Tauri 2 (tauri-cli 2.13.0), `objc2` / `objc2-app-kit` (already in Cargo.lock through Tauri), plain JS, GitHub Actions `macos-latest`.

**Spec:** `docs/superpowers/specs/2026-12-14-macos-port-design.md`

## Global Constraints

- Windows and Linux behaviour must not change: every change sits behind `cfg(target_os = "macos")` or a Mac check in the page. The Windows suite (307) and Linux suite (297) must stay green.
- Never read or use the Claude login token.
- No Update button, Music page or PC page on the Mac. No Apple signing (ad-hoc only).
- Only the notch's shape takes the mouse. Clicks beside it reach the menu bar.
- Universal build: `--target universal-apple-darwin`. Release asset name: `Notch.dmg`.
- Local checks run on Windows cargo (see `docs/MAINTAINING.md`). Mac compile and tests run only on the macOS runner, so each task pushes `feature/macos` and reads the workflow result with `gh run watch`.

## Review Focus

1. **App run from the Downloads folder or straight from the mounted .dmg.** macOS runs it from a random temporary path (App Translocation) or from `/Volumes/…`. Hooks written with that path break once it closes. Expected: Notch writes no hooks from such a path and tells the user to move it to Applications. Test in Task 3.
2. **Claude Code installed with Homebrew.** A GUI app's PATH lacks `/opt/homebrew/bin` and `/usr/local/bin`. Expected: found anyway. Test in Task 3.
3. **Install / Log in scripts containing quotes.** Expected: they run in Terminal exactly as on Linux, with no quoting through AppleScript. Test in Task 3.
4. **Keyboard tab order with the Music and PC tabs hidden.** Expected: arrow keys skip hidden tabs and never land on an invisible one. Test in Task 4.
5. **A Mac without a camera notch, or a second screen.** Expected: the notch centres at the top of the chosen screen. Covered by the existing `placement` tests (centre at monitor top), plus a checklist line for the friend.

---

### Task 1: macOS build and test workflow (baseline)

**Files:**
- Create: `.github/workflows/macos.yml`
- Modify: `src-tauri/tauri.conf.json` (`app.macOSPrivateApi: true`), `src-tauri/Cargo.toml` (tauri feature `macos-private-api`)

**Interfaces:**
- Produces: workflow `macos` that runs on push to `feature/macos`, on tags `v*` and by hand (`workflow_dispatch`). Jobs: `cargo test`, then `cargo tauri build --target universal-apple-darwin --bundles dmg`. Uploads artifact `Notch-dmg` holding `Notch.dmg`. On a `v*` tag it runs `gh release upload <tag> Notch.dmg --clobber` with `permissions: contents: write`.

- [ ] **Step 1: Write the workflow.** `runs-on: macos-latest`. Add the `aarch64-apple-darwin` and `x86_64-apple-darwin` targets. Cache `~/.cargo` and `src-tauri/target` keyed on `Cargo.lock`. Run `cargo install tauri-cli --version 2.13.0 --locked`. Work from `src-tauri`. Copy `target/universal-apple-darwin/release/bundle/dmg/Notch_*_universal.dmg` to `Notch.dmg`.
- [ ] **Step 2: Turn on transparent windows for the Mac.** Add `"macOSPrivateApi": true` under `app`, and `"macos-private-api"` to tauri's features. Run the Windows suite: `cargo test` → 307 passed.
- [ ] **Step 3: Push and read the result.** `git push -u origin feature/macos`, then `gh run watch`. Expected: the build passes. Any test that fails on the Mac because it assumes Linux gets the narrowest cfg fix (`target_os = "linux"` in place of `not(windows)`) and is listed in the commit message.
- [ ] **Step 4: Commit** — "Build and test Notch on GitHub's Macs".

### Task 2: The notch window in the Mac menu bar

**Files:**
- Create: `src-tauri/src/macos.rs`
- Modify: `src-tauri/src/main.rs` (setup block next to the `#[cfg(windows)]` and `#[cfg(target_os = "linux")]` blocks around line 1328; `track_pointer`), `src-tauri/Cargo.toml` (`[target.'cfg(target_os = "macos")'.dependencies]`: `objc2` and `objc2-app-kit` at the versions already in Cargo.lock, with the `NSWindow` feature)

**Interfaces:**
- Produces: `pub fn float_above_menu_bar(win: &tauri::WebviewWindow)` in `macos.rs`. It sets the level to `NSMainMenuWindowLevel + 1` and collection behaviour to `CanJoinAllSpaces | Stationary | IgnoresCycle` (no `FullScreenAuxiliary`, so full-screen Spaces leave it out).
- `track_pointer` becomes `#[cfg(any(windows, target_os = "macos"))]`. On the Mac it reads the pointer with `app.cursor_position()` instead of `GetCursorPos`; the rest of the loop is unchanged.

- [ ] **Step 1: Write `float_above_menu_bar`** using `win.ns_window()` cast to `NSWindow`. Call it on the main thread (`run_on_main_thread`).
- [ ] **Step 2: Mac setup block:** `app.set_activation_policy(tauri::ActivationPolicy::Accessory)` (no Dock icon), `float_above_menu_bar`, `set_ignore_cursor_events(true)`, `track_pointer(handle)`. Leave the existing top-centre placement alone (`notch_origin` puts it at `y = monitor.y`).
- [ ] **Step 3: Allow sound without a click.** If wry's WKWebView still requires a user action for media, set `mediaTypesRequiringUserActionForPlayback` to none for this window. Check wry's source in `~/.cargo/registry` first; if it already does this, write nothing.
- [ ] **Step 4: Windows suite** `cargo test` → 307 passed. Push, then `gh run watch` → Mac build passes.
- [ ] **Step 5: Screenshot on the runner.** Add a workflow step that starts the built app for 15 s, runs `screencapture -x notch.png` and uploads it as an artifact. If the runner blocks screen capture, drop the step and note it in the commit. Look at the screenshot: the notch should sit at the top centre.
- [ ] **Step 6: Commit** — "Show the notch above the Mac menu bar and let clicks beside it through".

### Task 3: Claude Code on the Mac (finding it, Install, Log in, hooks)

**Files:**
- Modify: `src-tauri/src/main.rs` (PATH block near line 1210, `run_in_terminal`), `src-tauri/src/hooks.rs`
- Test: in the same files' `mod tests`

**Interfaces:**
- Produces: `fn extra_bins(home: &Path, mac: bool) -> Vec<PathBuf>` in main.rs. It returns `[home/.local/bin]`, plus `/opt/homebrew/bin` and `/usr/local/bin` when `mac`. The PATH block calls it with `cfg!(target_os = "macos")`.
- Produces: `fn command_file(script: &str) -> String` in main.rs, which returns `"#!/bin/bash\n" + script + "\n"`. The Mac `run_in_terminal` writes it to `<app cache dir>/notch-terminal.command`, sets mode 0700, and runs `open -a Terminal <file>`.
- Produces: `pub fn hookable_exe(exe: &Path) -> bool` in hooks.rs. It is false when the path contains an `AppTranslocation` component or starts with `/Volumes/`, true otherwise. Wherever hooks are written, a false result skips the write and returns `HookError::Io("Move Notch to your Applications folder first, then turn task alerts on again.")`.

- [ ] **Step 1: Failing tests:**

```rust
#[test]
fn mac_also_looks_in_homebrew() {
    let h = Path::new("/Users/a");
    assert_eq!(extra_bins(h, false), vec![h.join(".local/bin")]);
    assert_eq!(extra_bins(h, true), vec![h.join(".local/bin"), "/opt/homebrew/bin".into(), "/usr/local/bin".into()]);
}
#[test]
fn terminal_file_keeps_the_script_as_is() {
    let s = "echo 'hi'; read -rp 'Press Enter.'";
    assert_eq!(command_file(s), format!("#!/bin/bash\n{s}\n"));
}
#[test]
fn no_hooks_from_a_temporary_app_path() {
    assert!(!hookable_exe(Path::new("/private/var/folders/x/T/AppTranslocation/ABC/d/Notch.app/Contents/MacOS/claude-notch")));
    assert!(!hookable_exe(Path::new("/Volumes/Notch/Notch.app/Contents/MacOS/claude-notch")));
    assert!(hookable_exe(Path::new("/Applications/Notch.app/Contents/MacOS/claude-notch")));
    assert!(hookable_exe(Path::new("/usr/bin/claude-notch")));
}
```

- [ ] **Step 2:** Run `cargo test extra_bins command_file hookable` on Windows → fails (functions not defined).
- [ ] **Step 3:** Implement the three functions and wire them in as described under Interfaces.
- [ ] **Step 4:** Windows `cargo test` → all pass (307 + 3). Push, then `gh run watch` → Mac tests pass.
- [ ] **Step 5: Commit** — "Find, install and log in to Claude Code on the Mac, and keep hooks off temporary paths".

### Task 4: The page on the Mac

**Files:**
- Modify: `src/notch.js`, `src/settings.js`, `src-tauri/src/main.rs` (`install_update`)
- Test: `tests/pages.test.js`

**Interfaces:**
- Produces: `const IS_MAC = navigator.platform.startsWith('Mac')` in both scripts. On the Mac, notch.js hides `#tab-music` and `#tab-pc` and never shows `#update`. settings.js applies the same rows as Linux (show-in, source, capture dot); turn the Linux `if` into `if (!navigator.platform.startsWith('Win'))`.
- `install_update` on the Mac returns `Err("Download the new Notch.dmg from GitHub.")` before downloading anything.

- [ ] **Step 1: Failing test** in `tests/pages.test.js`: with `tab-music` and `tab-pc` hidden, pressing ArrowRight from `tab-sessions` moves focus to `tab-usage`, and ArrowLeft from `tab-usage` moves to `tab-sessions`. Use the file's existing DOM setup.
- [ ] **Step 2:** `node --test tests/` → the new test fails (if it already passes, the tab code skips hidden tabs; keep the test and note it).
- [ ] **Step 3:** Implement the Mac hiding, plus hidden-tab skipping in the tab arrow-key handler if needed.
- [ ] **Step 4:** `node --test tests/` → all pass (26 + 1). Windows `cargo test` → pass.
- [ ] **Step 5: Commit** — "Hide Music, PC and Update on the Mac".

### Task 5: Menu bar icon

**Files:**
- Create: `src-tauri/icons/tray-template.png` (black plus transparent, 44×44, made from the existing 128×128 icon's shape)
- Modify: `src-tauri/src/tray.rs`

**Interfaces:**
- On the Mac, the tray uses `tray-template.png` with `icon_as_template(true)`. Windows and Linux keep the current icon.

- [ ] **Step 1:** Make the template with Python/Pillow from `icons/128x128.png`: alpha kept, colour set to black, resized to 44×44. Check by eye that the shape reads at menu-bar size.
- [ ] **Step 2:** Wire it in tray.rs behind `cfg(target_os = "macos")`. Windows `cargo test` → pass. Push → Mac build passes.
- [ ] **Step 3: Commit** — "Use a template menu bar icon on the Mac".

### Task 6: Docs, friend's checklist and test build

**Files:**
- Modify: `README.md` (Mac section), `docs/MAINTAINING.md` (Mac release + checklist)

- [ ] **Step 1: README, Mac section:** download `Notch.dmg`, drag Notch to Applications, open it, then System Settings > Privacy & Security > Open Anyway. Allow notifications when asked. No Update button yet: download the new `.dmg`. Before deleting Notch, turn task alerts off. There is no Music or PC page. Use plain user wording.
- [ ] **Step 2: MAINTAINING:** the `macos` workflow attaches `Notch.dmg` to every `v*` release by itself; check it is there. Add the friend's checklist: notch at top centre or around the camera notch; hover and click open the panel; clicks beside it reach the menu bar; usage numbers show; Log in opens Terminal; a finished-task alert shows and its bell plays; notch hidden in a full-screen app; menu bar icon menu works; Start when I log in survives a restart.
- [ ] **Step 3:** Push, then `gh run watch`. Download the `Notch-dmg` artifact into the scratchpad and confirm it opens as a disk image (`7z l` lists `Notch.app`).
- [ ] **Step 4: Commit** — "Document Notch for Mac and the Mac test checklist".

After Task 6: code review and a security audit of the branch, then hand the owner the test `.dmg` for the friend. Merging, version 1.14.0 and the release wait for the friend's OK.
