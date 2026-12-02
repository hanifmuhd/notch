# Notch

Notch is a small black notch joined to the top edge of your Windows screen (or a capsule in your taskbar). A double ring shows how much of your Claude 5-hour session limit (outside) and weekly limit (inside) you have used, next to the session % and the time until the session resets. At the top of the screen it rests as a small lip so you can see your app behind it; point at it to see the numbers, click it for more. It warns you before you run out, shows when a Claude Code session needs you, and hides itself while a full-screen app is on the same screen.

## Requirements

- Windows 10 or 11 with WebView2 (already part of Windows 11).
- Claude Code installed and logged in, either on Windows or inside WSL.

If Claude Code is not found, the notch says so and links to the install page. It has no other way to read your limits.

## Install

Either way installs for your user only, needs no admin rights, and also updates an older version.

**With one command.** Open PowerShell (Start, type `PowerShell`) and paste:

```
irm https://raw.githubusercontent.com/hanifmuhd/notch/main/install.ps1 | iex
```

It downloads the newest installer, installs it quietly and starts the notch.

**With the installer.** Download `Notch-setup.exe` from the [latest release](https://github.com/hanifmuhd/notch/releases/latest) and run it. Windows SmartScreen may warn that the app is unrecognised, because the installer is not signed. Choose **More info**, then **Run anyway**. The notch appears at the top of your screen when the install ends.

## Using it

- At rest (top of the screen): a small black lip in the middle of the top edge with a thin line as long as your session use. The line turns amber past your alert level and red when you are full (whichever of session or week stops you), and goes half bright when the numbers are old.
- Rest the pointer on the lip for a moment and it grows into the notch: the double ring and your session % on the left, the time until the session resets on the right (`1:32`, or `45m` under an hour), `back in 1:32` when full, `ready` when no session is running. As soon as the pointer leaves, it goes back to the lip. Moving past it on the way to your browser tabs does nothing.
- Click the lip or the notch, or press Enter, to open the panel; it grows out of the notch. Esc closes it. In the taskbar, resting the pointer on the capsule opens the panel as before.
- The panel has pages, named along its top: **Usage**, **Prayer** (with prayer times on) and **Sessions** (with Task alerts on). Click a name or press ← → to switch. A prayer alert opens Prayer and a session that needs you opens Sessions; otherwise the panel opens on the page you used last.
- **Sessions** lists your Claude Code sessions. A session you typed into while the notch was running is a button: click it to bring that window to the front (restored if minimised), whether Claude runs in a WSL terminal, VS Code or the Claude desktop app. It brings the window, not a tab inside it.
- **PC** shows your battery (%, charging or time left), CPU, memory and network (measured every 2 seconds only while this page is open), and the weather for your prayer zone's town: now, today's high and low, and the chance of rain. At 20% on battery you get one notification, again after you plug in.
- When a limit was full, the notch tells you the moment it resets: a Windows notification ("Claude is ready again"), a short pop ("Session limit reset") and your alert sound.
- **Usage** shows small rings beside one line per limit with its reset time ("Session runs out around" when you use the session faster than the clock), then one sentence on where your week ends ("At this pace the week ends near 82%. You'll last.", or in amber when it runs out before the reset) and one bar per day of the current week: how much of the weekly limit each day used, against a dashed even pace of 14% a day. Today's bar is lighter (the day isn't over), days to come are dashed boxes, and a day with no reading (the PC was off) says "no data": its use lands on the next day's bar. Point at a bar for its numbers. Days before the notch started keeping history stay blank.
- Under it, **This session by project** shows which projects used the current 5-hour session: up to four, biggest first, each with its share of the session's tokens, then "Others". It counts Claude in WSL and on Windows and starts over when the session resets.
- The gear opens the settings window (also in the tray menu). The refresh button updates now; it also updates by itself every 5 minutes.
- When a newer version is out, Windows shows one notification ("Notch 1.4.1 is ready"), and the panel shows **Update to 1.4.1** (or whichever version) at the top. Click it and the notch downloads the new version, installs it and starts again by itself, with your settings kept.
- Old numbers turn grey and show "As of" with the time. This happens when WSL is stopped, you are offline, or Claude returns an error.
- If Claude Code is logged out, the notch says "Log in to Claude Code" and hides the old numbers until you run `claude`, then `/login`.
- With **Task alerts** on, the notch tells you when a Claude Code session needs your permission or answer, and when a reply that took a minute or more finishes. The notch shows the line for a few seconds, then a bell with a count; the panel lists the sessions. Each also gives a Windows notification. Closing the panel clears the finished ones.
- While a Claude Code session is working, a blue light runs from the middle of the lip to both ends, again and again with a short pause. When a session needs you, the notch opens by itself with the line for a few seconds, then an amber light pulls into the middle of the lip and an amber glow stays under it, blinking now and then, until you open the panel. When a task finishes, the notch shows it for a few seconds and the lip gives a small hop. Clicks in the first half second after the notch opens by itself go nowhere, so a click aimed at your app is not caught. In the taskbar, a blue glow round the whole capsule spreads from its middle to both ends while a session works, and a soft amber glow breathes around the capsule when one needs you. A session that stops sending news (Esc, a crash, a closed terminal) disappears after 10 minutes.
- If Claude Code is logged out or missing, the notch opens once to say so and the amber glow stays until you open the panel.
- With **Prayer times** on, the panel shows the next prayer for your JAKIM zone, its time and how long until it, a line since the previous prayer, and today's five times (Subuh, Zohor, Asar, Maghrib, Isyak). At each prayer time the notch shows a moon with "Maghrib · It's time to pray · 18:58" for a minute, and before it "Maghrib in 10 min · 18:58" for 20 seconds; each also gives a Windows notification. After that the prayer glow (green unless you change it) stays under the lip (in the taskbar, a small blue moon beside the numbers) until you open the notch. If the times cannot be downloaded, the panel says "Prayer times unavailable. Will retry." and nothing alerts.
- **Sounds**: when more sessions need you, and before a prayer, the notch plays a bell; at the prayer time it plays your own azan if you added one, or the bell. The prayer sound wins over a bell, and opening the notch stops any sound.

## Settings

The gear in the panel, or **Settings…** in the tray menu, opens the settings window. Changes are saved as you make them, and Esc closes the window. Groups:

- **Display**: Show in, Show on, Stay behind windows, Animate while Claude works.
- **Claude**: Get usage from, Start WSL, Show when Claude needs you, Also when a task finishes.
- **Prayer**: Prayer times, Zone, Remind before, Glow colour.
- **PC**: Weather, Low battery alert.
- **Sounds**: the bell, what Claude needs you plays, what the prayer time plays.
- **Alert levels**: Session alert at, Week alert at.
- **About**: your version, with **Check for updates** (or **Update to x.y.z** when one is out).

- **Show in**: Top of screen (default) or Taskbar. In the taskbar the notch is a capsule just left of the tray that opens upward. When the taskbar gets crowded it shrinks to the rings, and when there is no room at all it moves to the top until room returns. An auto-hiding or vertical taskbar uses the top.
- **Show on**: which screen the notch sits on, by the monitor's own name. If that screen is unplugged, it moves to your main screen.
- **Stay behind windows**: off by default. On, the notch stays under other windows, so a maximised window covers it instead of the notch covering its title bar.
- **Animate while Claude works**: on by default. Off, the empty part of the usage line turns blue while a session works (nothing moves) and the amber glow stays steady instead of blinking. In the taskbar, off shows a still blue dot on the ring instead of the light. Windows' "Animation effects" off does the same. Show on and Stay behind windows apply to Top only. The notch always sits in the middle of the screen.
- **Get usage from**: Auto looks on Windows first, then in each WSL distro. Or pick Windows, or one WSL distro.
- **Start WSL if it's stopped**: only for a WSL source. When off, the notch will not start WSL and shows old numbers instead.
- **Show when Claude needs you** (Task alerts): adds the notch's own hooks to Claude Code's `settings.json` for the install it reads usage from, and removes them when you turn it off. Your other hooks stay as they are, and the first change keeps a copy as `settings.json.notch-backup`. It is greyed out until Claude Code is found, or while WSL is stopped and "Start WSL" is off.
- **Glow colour** (Claude): the glow under the notch while Claude needs you or has no numbers, and round the taskbar capsule when a session needs you. Amber by default; six colours to choose from, each visible over light and dark apps.
- **Also when a task finishes**: on by default. Off means only "needs you" alerts.
- **Prayer times**: off by default. **Zone** is your JAKIM zone (default WLY01, Kuala Lumpur and Putrajaya). **Remind before**: Off, 5, 10 (default) or 15 minutes. **Glow colour**: the glow under the notch after a prayer alert (green by default). Zone, Remind before and Glow colour show while Prayer times is on.
- **Bell**: Chime (default), Ding, Soft or Double. **Play** lets you hear it.
- **Claude needs you**: Bell (default), My file or Off. **Prayer time**: Bell (default), My azan or Off; the reminder before a prayer plays the bell unless this is Off. **Choose file** takes an mp3, wav, ogg or m4a up to 10 MB and keeps a copy in the app's folder, so moving the original does not matter; **Remove** deletes the copy and goes back to the bell.
- **Session alert at** and **Week alert at**: the percentage that triggers an amber warning and one Windows notification, from 50 to 99. At 100 percent it always alerts as full.

## Tray menu

Right-click the tray icon. Its tooltip shows the current numbers.

- **Hide notch** or **Show notch**
- **Start with Windows** (off by default)
- **Settings…**
- **Refresh now**
- **Quit**

## Privacy

Never reads your Claude login; only runs `claude /usage`.

The app runs `claude -p --settings '{"disableAllHooks":true}' --output-format json /usage` (inside WSL when needed), reads the percentages and reset times from the answer, and keeps them on your PC. It does not open your Claude credentials file and does not contact claude.ai or api.anthropic.com itself.

This session by project reads Claude Code's own log files on your PC (`.claude/projects`, in WSL and in your Windows user folder), only the lines added since its last look, and keeps nothing but each project's token count in memory. It does not store or send any of your prompts or replies.

Weather, when on (Settings, PC), sends a town name from your prayer zone (for example "Gombak") to Open-Meteo (`geocoding-api.open-meteo.com`) once to find its coordinates, then those coordinates to `api.open-meteo.com` every 30 minutes, with Windows' own `curl.exe`. Like any web request, Open-Meteo also sees your IP address; nothing else about you is sent. Battery, CPU, memory and network come from Windows itself and never leave your PC.

Usage history is kept in `history.json` beside the settings file: one week % per day of the current week, nothing else. It starts over when your week resets.

Task alerts use Claude Code's own hooks. Each hook copies the whole event Claude Code hands it into a file in the app's folder on your PC. That copy can include your prompt, Claude's last reply, or the command or file it asked permission for. The app reads each file and deletes it within about a second. When you quit the app it deletes that folder, and the hooks then write nothing until it starts again (only if the app crashes can files wait for its next start). Nothing is sent anywhere.

Prayer times, when on, download your zone's times for this month from JAKIM's e-solat (`www.e-solat.gov.my`) with Windows' own `curl.exe`, and next month's on the last day of the month, so they are in before Maghrib. It also downloads when you change zone. Only the zone code and the month's first and last dates are sent. The times are kept beside the settings file. Last month's times are deleted after Subuh on the 1st, and another zone's times as soon as you change zone.

To look for updates, the notch asks GitHub (`api.github.com`) for the newest release when it starts and every 6 hours, with Windows' own `curl.exe`. Nothing about you is sent. Clicking **Update** downloads the installer from the project's GitHub releases page.

## Uninstall

Turn **Show when Claude needs you** off first, so Claude Code's `settings.json` no longer lists the notch's hooks. If you forget, uninstalling still deletes the app's `events` folder, and the leftover hooks then do nothing; you can remove the lines containing `claude-notch` by hand.

## Build from source

Needs Rust (MSVC toolchain) and `tauri-cli` on Windows. The code can stay in WSL. From a Linux shell, run:

```
powershell.exe -NoProfile -Command '$env:Path = [Environment]::GetEnvironmentVariable("Path","User") + ";" + [Environment]::GetEnvironmentVariable("Path","Machine"); $env:CARGO_TARGET_DIR = "C:\Users\hanif\code\notch-target"; Set-Location \\wsl.localhost\Ubuntu\home\hanif\own\notch-project\src-tauri; cargo tauri build'
```

The installer lands in `C:\Users\hanif\code\notch-target\release\bundle\nsis\`. Use `cargo test` instead of `cargo tauri build` to run the tests. Always run cargo through PowerShell, not from Linux.

To release, raise `version` in `src-tauri/tauri.conf.json` and `src-tauri/Cargo.toml`, build, then attach the installer under two fixed names: `Notch-setup.exe`, which the install command, the download link and the Update button expect, and `ClaudeNotch-setup.exe`, which copies from before the rename (1.6.x and older) download when they update:

```
cp "/mnt/c/Users/hanif/code/notch-target/release/bundle/nsis/Notch_1.11.0_x64-setup.exe" /tmp/Notch-setup.exe
cp /tmp/Notch-setup.exe /tmp/ClaudeNotch-setup.exe
gh release create v1.11.0 /tmp/Notch-setup.exe /tmp/ClaudeNotch-setup.exe --title "Notch 1.11.0" --notes "What changed"
```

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
22. In a WSL terminal, ask Claude something that needs permission (for example to create a file). You get a "Claude needs you" notification, the notch shows "<project> needs you" for a few seconds, then a bell with 1.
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
52. Restart the notch: it stays a quiet lip while the first numbers load. Make Claude ask permission: the notch opens by itself with "<project> needs you", goes back to the lip, an amber light pulls in three times and the amber glow stays (blinking every 30 s) until you open the panel. Clicking at the notch's spot right as it appears does not open the panel.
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
