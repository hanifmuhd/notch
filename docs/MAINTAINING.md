# Maintaining Notch

Notes for whoever builds and releases Notch. Users only need the [README](../README.md) and the [guide](GUIDE.md).

## Building from WSL

The code can stay in WSL; cargo must run on Windows, through PowerShell, not from Linux. From a Linux shell (put your own distro, path and target folder):

```
powershell.exe -NoProfile -Command '$env:Path = [Environment]::GetEnvironmentVariable("Path","User") + ";" + [Environment]::GetEnvironmentVariable("Path","Machine"); $env:CARGO_TARGET_DIR = "C:\<target-folder>"; Set-Location \\wsl.localhost\<distro>\<path-to>\notch\src-tauri; cargo tauri build'
```

The installer lands in `C:\<target-folder>\release\bundle\nsis\`. Use `cargo test` instead of `cargo tauri build` to run the tests.

## Releasing

Raise `version` in `src-tauri/tauri.conf.json` and `src-tauri/Cargo.toml`, build, then attach the installer as `Notch-setup.exe`, the fixed name the install command, the download link and the Update button expect. Since 1.13.2 the old `ClaudeNotch-setup.exe` copy is no longer attached, so copies from before the rename (1.6.x and older) cannot update themselves; their owners install the new version by hand:

```
cp "<target-folder>/release/bundle/nsis/Notch_X.Y.Z_x64-setup.exe" /tmp/Notch-setup.exe
gh release create vX.Y.Z /tmp/Notch-setup.exe --title "Notch X.Y.Z" --notes "What changed"
```

**Sign every release (since 1.12.15).** The Update button installs only an installer signed with the owner's key, so attach its signature too, as `Notch-setup.exe.minisig`. The secret key lives outside the repo at `C:\Users\hanif\.notch-signing\notch.key` (no password); its public half is `PUBLIC_KEY` in `src-tauri/src/update.rs`. Keep a backup of the key: without it no later update can install. From PowerShell:

```
cargo tauri signer sign --private-key-path C:\Users\hanif\.notch-signing\notch.key "--password=" <path>\Notch-setup.exe
```

That writes `Notch-setup.exe.sig` (base64); decode it to the plain minisign text and attach it with the installers:

```
base64 -d Notch-setup.exe.sig > /tmp/Notch-setup.exe.minisig
gh release create vX.Y.Z /tmp/Notch-setup.exe /tmp/Notch-setup.exe.minisig --title "Notch X.Y.Z" --notes "What changed"
```

Then check what GitHub serves: `cargo test latest_release_is_signed -- --ignored` (from `src-tauri`). A release without it leaves everyone on 1.12.15 or later unable to update ("Update blocked: not signed by Notch"); attach the file to fix it. Copies before 1.12.15 do not check.

**Ubuntu package (since the Linux port).** Every release must also attach `Notch-amd64.deb` and `Notch-amd64.deb.minisig`: Linux copies update from those names and refuse an unsigned one. Build it on Ubuntu 24.04 (the oldest supported, so the package runs on newer ones) with `libwebkit2gtk-4.1-dev build-essential curl wget file libxdo-dev libssl-dev libayatana-appindicator3-dev librsvg2-dev`, Rust and `tauri-cli` installed, from `src-tauri`:

```
cargo tauri build --bundles deb
cp target/release/bundle/deb/Notch_X.Y.Z_amd64.deb /tmp/Notch-amd64.deb
```

Sign it on Windows with the same key and command as the installer, decode `Notch-amd64.deb.sig` to `Notch-amd64.deb.minisig` the same way, and attach both with the Windows files. `latest_release_is_signed` checks both installers. Known limit: between the signature check and the password prompt, the .deb waits in the user's own cache folder, so software already running as that user could swap it; other users cannot. The package puts the program at `/usr/bin/claude-notch` and the GNOME extension (from `linux/`) under `/usr/share/gnome-shell/extensions/`.

**Selangor district times (yearly, since 1.13.4).** JAKIM e-solat has only Selangor's old zones, so the districts' times (SGRD01-09) are bundled from the Selangor Mufti's PDFs (one per district at https://www.muftiselangor.gov.my/takwim-solat/). Before each new year, until JAKIM lists the districts: download the nine PDFs and the cross-check copies (`https://cdn.jsdelivr.net/gh/waktu-solat/malaysia@main/SGRD0n/<year>.json`), set `YEAR` in `tools/selangor_districts.py`, and run it in a throwaway venv with pypdf: `python -I tools/selangor_districts.py <pdfs> <copies> /tmp/selangor-<year>.txt`. It refuses a district without every day or with times out of order and lists every difference from the copy; the PDF wins. Add its lines to the end of `src-tauri/data/selangor-districts.txt`, keeping the year that is ending so December still comes from it, then release before 1 January. Remove a year's lines once it has passed. If JAKIM adds the districts, switch to its codes instead.
**Mac (since 1.14.0).** Nothing to build by hand: the `macos` workflow (`.github/workflows/macos.yml`) runs on GitHub's macOS runner for every `v*` tag, tests, builds a universal `Notch.dmg` and attaches it to that release. Create the release first (as above) so the tag exists with its release; then check `gh run list -w macos` and that `Notch.dmg` is on the release. Not signed or notarised by Apple and not minisign-signed: the Mac has no updater yet. The workflow also runs on pushes to `feature/macos` and by hand (`gh workflow run macos --ref <branch>`), leaving the `.dmg` as the run's `Notch-dmg` artifact and a best-effort screenshot as `notch-screenshot`.

The app was called Claude Notch until 1.7.0. Its installer removes an old "Claude Notch" copy first and keeps the settings, which live under the unchanged app ID `com.hanifmuhd.claudenotch`.

## Acceptance checklist

Try each step on your own PC before a release, and write down anything that fails.

### Look and window

1. Install and start it. You see a black notch joined to the top of your screen, its sides curving into the edge, with the double ring, your session % and the countdown.
2. The notch stays above other windows and has no taskbar entry. The installer, tray and notifications show the ring icon.

### Panel and click-through

3. Click the notch. The panel grows out of it with a small bounce; Esc or a click elsewhere closes it. Sweep the pointer quickly across the lip: it does not grow. (In the taskbar, resting the pointer opens the panel.)
4. Click on the screen just beside the notch, and below it where the open panel would be. The click reaches the app underneath.
5. Open the panel, open a settings drop-down, then click another app. The pinned panel closes.
6. With no Claude Code available, click "Install Claude Code to see your limits". The Claude Code setup page opens in your browser.

### Cold start timing

7. In Windows PowerShell, run `wsl --shutdown`, then right away:
   `Measure-Command { cmd /c 'wsl.exe -d Ubuntu -- bash -lc "claude -p --output-format json /usage" < NUL' }`
   Write the time in `docs/spikes/usage-output.md` under "Cold timing".

### Screens and position

8. With two monitors, set "Show on" to each screen in turn. The notch moves there. Check the screen numbers against Settings, System, Display, Identify.
9. On each screen, try Left, Centre and Right. The notch lands at the left edge, middle, and right with a gap for the window buttons.
10. Unplug the screen you chose. The notch moves to your main screen.
11. On a screen with scaling above 100 percent, the notch and its gaps scale and nothing is cut off.

### Full screen

12. Run `cargo run --example fullscreen_probe` as written in `docs/spikes/fullscreen.md` and fill in the Observed column: F11 in a browser, YouTube full screen, a game, a maximised window, and the desktop.
13. Full screen on the notch's screen (F11, YouTube full screen, a game) hides the notch. Leaving it shows the notch again.
14. A maximised window does not hide the notch.
15. Full screen on the other screen does not hide the notch.

### Alerts and tray

16. In settings, lower a threshold below your current usage. You get exactly one Windows notification, and the value turns amber.
17. Right-click the tray icon. You see Hide notch, Start with Windows, Refresh now and Quit. Hide notch hides the notch and the item becomes Show notch.
18. Turn on Start with Windows, sign out and back in. The notch is there and the item is still ticked.
19. Quit from the tray closes the app.

### Idle session

20. After at least 5 hours with no Claude Code use (for example first thing in the morning), run the `/usage` command from step 7 once and save the output. If the session line has no `resets …` part, tell Claude so the parser can accept it.

### Task alerts and follow-ups (v1.1)

21. Turn on **Show when Claude needs you**. Claude Code's `settings.json` now has five entries containing `claude-notch`, your other hooks are unchanged, and `settings.json.notch-backup` exists.
22. In a WSL terminal, ask Claude something that needs permission (for example to create a file). You get a "Claude needs you" notification, the notch shows "<project> needs you" for a few seconds, then a bell with 1, and stays open until you answer (or open the panel).
23. Ask something that takes over a minute. When it finishes you get "Claude finished". A quick reply only adds a quiet row in the panel.
24. Open and close the panel. Finished rows are gone; "needs you" rows stay until you answer in that terminal.
25. The 5-minute usage refresh never adds a "finished" row.
26. Turn the switch off. The `claude-notch` entries are gone and the rest of the file is unchanged.
27. Lower a threshold below your usage (one notification), then quit and restart the app. No second notification.
28. **Show on** lists your monitor by name (for example "MSI MP252 (main)").
29. If you have Claude Code on Windows (not WSL), choose it as the source and check the numbers still load. This checks the Windows command quoting, which could not be tested here.
30. Log out of Claude Code, refresh. The notch says "Log in to Claude Code" and hides the numbers. Log back in.

### Redesign (v1.2)

31. Turn off "Animation effects" in Windows (Settings, Accessibility, Visual effects). The panel opens without the bounce or blur, and the needs-you glow becomes a still amber outline.
32. With Task alerts on, start a Claude Code reply in a WSL terminal. The panel lists "<project> working" with a timer (at the top, the lip shows the blue light). When Claude asks permission it turns amber with a bell and the notch glows; approve it and the amber goes away within a few seconds.
33. Press Esc in the middle of a Claude reply. The pod disappears within 10 minutes.
34. Choose Show in: Taskbar. The capsule sits just left of the tray and opens upward. Open many apps until the taskbar is crowded: it shrinks to the rings, then moves to the top when there is no room; close apps and it comes back.
35. In Taskbar mode, click an empty part of the taskbar. The capsule stays visible.
36. In Top mode, turn on Stay behind windows and maximise a window. The window covers the notch; turn it off and the notch is on top again.

### Prayer times (v1.3)

37. Turn on Prayer times with zone WLY01. The panel shows "Prayer · Kuala Lumpur, Putrajaya" and today's five times match e-solat.gov.my for that zone.
38. Wait for a reminder (or a prayer time) with the notch closed. The notch shows the moon and the banner line, and one Windows notification arrives. Quit and restart within the minute: no second notification.
39. Choose Show in: Taskbar and wait for the next alert. The capsule shows the short form, for example "Maghrib · 18:58", without cutting it off.
40. Change the zone. The panel's place and times change to the new zone.
41. Turn off Wi-Fi, delete the `prayer-*.json` files in the app's folder and restart. The panel says "Prayer times unavailable — will retry"; turn Wi-Fi back on and the times appear within an hour.

### Updates (v1.4)

42. With 1.4.0 installed and a newer release on GitHub, open the panel within 6 hours of the release. It shows "Update to <version>"; click it. The notch closes, comes back within a minute without the Update line, Windows Settings → Apps lists the new version, and your settings are the same.
43. With six or more sessions listed, open the panel. Only the session list scrolls; the rings, prayer times and the footer stay in view.

### Settings window and sounds (v1.5)

44. Click the gear, then Settings… in the tray: one settings window, brought to the front. Esc closes it.
45. Change Show in from the window: the notch moves at once. Hide the notch from the tray with the window open, change any setting: the notch stays hidden.
46. Sounds: choose each bell and press Play. Choose a 12 MB file: "Choose a file under 10 MB." and nothing changes. Add an azan mp3: My azan turns on and Play plays it. Remove: back to Bell.
47. Wait for a prayer reminder and a prayer time with the notch closed: the bell for the reminder, your azan (or the bell) at the time. Open the notch while it plays: it stops. A small moon stays after the banner until you open the notch.
48. In the taskbar, with a bell and the moon showing, the capsule shows "34%  4:01  bell 1  moon" without cutting anything.

### Tiny notch (v1.6)

49. At rest the top notch is a small lip in the middle with a usage line; nothing else covers your app. An old settings file with Position left or right still loads, centred.
50. Rest the pointer on the lip: after a moment it grows into the notch with the ring, % and countdown. Move away: it is the lip again at once. Click the lip or the notch: the panel opens. Esc closes it.
51. Start a Claude Code reply: a blue light splits across the lip again and again, with a short pause, until it ends. Turn off Animate while Claude works: the empty part of the line turns blue instead, and the usage stays readable.
52. Restart the notch: it stays a quiet lip while the first numbers load. Make Claude ask permission: the notch opens by itself with "<project> needs you", then shows the bell and stays open with the amber glow (blinking every 30 s) until you answer in the terminal (then it goes back to the lip with no amber light) or open the panel. Clicking at the notch's spot right as it appears does not open the panel.
53. Let a reply of a minute or more finish: the notch shows "<project> finished", then the lip hops once.
54. Cross your alert level, or log out of Claude Code: the notch opens by itself once. Week full with a low session: the line is red and full.
55. Turn off Windows Animation effects: no light runs, the glow does not blink, nothing hops.

Pages and usage history (v1.8)

56. Open the panel: Usage, Prayer and Sessions are named at the top (only Usage with prayer times and Task alerts off, and then no names). Click each, then use ← →: the page changes and the panel resizes.
57. The Usage page shows the week sentence and today's bar. After a day or two, each day has its own bar; turn the PC off for a day and that day says "no data" while the next bar holds its use.
58. Get a prayer alert, then open the notch: it opens on Prayer. Make Claude ask permission, then open it: it opens on Sessions.
59. Send a prompt in a terminal, switch to another app, open Sessions and click that session's row: the terminal comes to the front (minimise it first: it is restored).
60. Use up your session limit and wait for its reset time: "Claude is ready again" appears, the notch pops "Session limit reset" and the alert sound plays.
61. Work in two projects in one session: the Usage page lists both under "This session by project", the busier one first; the shares add up to 100%.
62. Open the PC page: battery, CPU, memory and network show and change every 2 seconds; the weather shows your zone's town. Close the panel: the notch's CPU drops back. Turn Weather off in Settings: the weather section goes.
63. Open the Music page with nothing playing: it says "Nothing playing". Play a song in YouTube Music in a Chrome tab, then in the installed YouTube Music app, then in the Spotify app (and Apple Music if installed): the Music page shows the song, artist, album picture and the app's name; previous, play/pause and next work; there is no time bar.
64. Join a call or open Voice Recorder: a white dot appears right of the lip and the PC page says "Microphone in use · <app>". Open the Camera app: a green dot. Close them: the dots go. Turn "Mic and camera dot" off in Settings: dot and line go at once.
65. Switch Show in to Taskbar with the mic in use: no dot (Windows shows its own mic icon by the clock).
66. Choose a Selangor district in Settings (e.g. SGRD03 Petaling): the Prayer page shows "Petaling" with times (in December 2026, SGR01's), and the PC page shows a Selangor town's weather. With SGR01 chosen, from 1 January 2027 the Prayer page shows "Selangor uses districts from 2027. Choose yours in Settings." under its title.
67. Turn Lyrics on in Settings and play a song in the Spotify app, then in YouTube Music in a Chrome tab: two lines float under the lip, the sung one bright, and change on time. Point at the words and click a link under them: the app below gets the click and the notch does not open. Hover the lip: the notch grows and the words move below it; open the panel: the words go; pause: they go. Set Background to 0%, then 90%: the box changes when you let go of the slider.
68. Play a song in the Apple Music web app: the lines follow roughly (counted from the song's start). Play in Noctis with its Local API on: the lines match Noctis's own lyrics page exactly, also after a seek. Turn the Local API off: Noctis songs still get lyrics (from LRCLIB) while Noctis shows in Windows' media controls.
69. Go full screen (F11 in a browser) with a song playing: the words hide with the notch. Disconnect the network and play a new song: no words, and after reconnecting the song gets them (a failed lookup is not kept).
70. With Clipboard history on in Windows, copy three bits of text, open the notch and pick **Clipboard**: they show newest first. Click the second: it shows "Copied"; paste in Notepad with Ctrl+V: that text arrives. Turn Clipboard history off: the page says so. With Prayer and Task alerts on, all six page names fit on one line.
71. Press **Ctrl+Alt+N** in any app: the panel opens with the page name focused; ← → switch pages; Escape closes it and typing goes back to the app. Tray, **Open notch**: the same.
72. Play a song whose app gives no album picture: the Music page shows a record that turns while it plays and stops when paused.

### Layered pages (1.13.4)

73. Open each page: every item sits on its own lighter layer; the page icons are along the top and the open one shows its name. Tab and ← → move between them.
74. Usage: Session and Week rings show the same % as the notch; with the session set to run out before its reset, the Session layer says "Runs out around …" in amber.
75. Prayer: the arc's markers sit over the five times; the ones passed are blue and the sun sits between the last prayer and the next.
76. Sessions: make Claude ask permission: that session's layer is amber with **Jump to it**, which brings its window forward; a working session's layer is a button that does the same. No sessions: one layer says so.
77. Music: the layer takes the cover's colour; the line under the buttons moves with the song. Turn Lyrics on and open the Music page: the sung line shows inside the layer, and none under the notch.
78. Clipboard: copy a link, a two-line text and a screenshot: the link shows its site in bold, the text its first line, the screenshot its picture; each says how long ago.
79. PC: battery glyph and %, CPU and Memory rings, and a network line that fills over a minute.
80. Show in Taskbar: the panel floats above the capsule with round corners and a thin edge; when a session needs you the capsule itself turns amber.
81. Show in Taskbar with Lyrics on and a song playing: the two lines float just above the capsule, ending at its right edge; hovering the capsule opens the panel and the lines hide; on the Music page they show inside its layer.
82. Make Claude ask permission in a terminal, switch to another app, then click the "Claude needs you" notification: the terminal comes to the front. For a session typed before Notch started, the click opens the notch.
84. Make Claude ask permission in a terminal, switch to another app, then click the notch (top and taskbar): the terminal comes to the front and the panel stays shut; a second click opens the panel. A session typed before Notch started: the click opens Sessions.
85. Settings > Lyrics with a song playing: pick Small, then Large: both lines change size at once (top and taskbar). Pick each colour: the sung line takes it, the next stays grey, and the box keeps your Background %. Drag Background slowly: the box behind the words changes while you hold the slider, not only when you let go. Turn Lyrics off: Text size and Colour hide.
86. Give Claude a prompt, let it finish, open and close the panel: the session shows Idle and stays (also after 30 minutes, and with Also when a task finishes off). Type /exit: it goes at once.
87. Settings > Lyrics > Glow with the music on, a song playing, panel closed: with Follows Beat the glow flashes on the bass, with Loudness it rises and falls with the song (switching takes effect at once); with the note it takes the cover's colour, with a swatch that colour (top and taskbar); pause stops it at once; a Claude needs-you glow replaces it; with reduce motion on it stays dark.
88. Prayer sound set to your own azan, Lower other sound on, a song playing: trigger a prayer alert. The music drops as the azan starts and comes back when it ends; turn the music app's volume during the alert and it stays where you put it. With the switch off, the music stays loud.
83. Settings: make the window short and scroll the Claude group to the bottom: only the settings list scrolls, with one scroll bar.

### Mac (v1.14)

Nobody here has a Mac: a Mac user runs these with the `Notch.dmg` from the release or the workflow artifact.

1. Install as the guide's Mac section says (Applications, Open Anyway): the notch shows at the top middle, over the menu bar; on a MacBook it sits around the camera notch. There is no Dock icon; the menu bar icon shows the Notch menu and tints with a light and a dark menu bar.
2. Point at the notch: it opens. Click beside it on the menu bar (the clock, Wi-Fi): those still work.
3. With Claude Code installed and logged in, the Usage page shows the session and week numbers. Log out of Claude Code (`claude auth logout`): Log in opens Terminal, and after logging in the numbers come back.
4. Open Notch straight from the opened disk image and turn Task alerts on: it says to move Notch to Applications first. From Applications: a Claude Code task that finishes shows a notification and plays the bell; one that asks for permission shows on the Sessions page.
5. Put an app in full screen (green button): the notch is not shown there; it is back on the normal desktop.
6. Tabs are Usage, Prayer (when on) and Sessions: no Music, no PC, and no update link in the panel or Settings.
7. Turn on Start when I log in, restart the Mac: Notch starts.

