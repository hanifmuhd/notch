# Notch: full guide

Notch is a small black notch joined to the top edge of your Windows screen (Ubuntu: see [Ubuntu](#ubuntu)) (or a capsule in your taskbar). A double ring shows how much of your Claude 5-hour session limit (outside) and weekly limit (inside) you have used, next to the session % and the time until the session resets. At the top of the screen it rests as a small lip so you can see your app behind it; point at it to see the numbers, click it for more. It warns you before you run out, shows when a Claude Code session needs you, and hides itself while a full-screen app is on the same screen.

## Requirements

- Windows 10 or 11 with WebView2 (already part of Windows 11).
- Claude Code installed and logged in, either on Windows or inside WSL.

If Claude Code is not found, the panel offers **Install Claude Code**, which opens Anthropic's official installer in a PowerShell window; if it is installed but not logged in, **Log in to Claude Code** opens a terminal running `claude auth login`. If Claude Code is found but gives no numbers, the notch says "Claude Code gave no reading" and the panel shows what Claude Code said, with **Log in to Claude Code** and **Install it again**. The Claude desktop app alone is not enough: the notch reads your limits only through Claude Code. Git for Windows is not needed.

## Install

Either way installs for your user only, needs no admin rights, and also updates an older version.

**With one command.** Open PowerShell (Start, type `PowerShell`) and paste:

```
irm https://raw.githubusercontent.com/hanifmuhd/notch/main/install.ps1 | iex
```

It downloads the newest installer, installs it quietly and starts the notch.

**With the installer.** Download `Notch-setup.exe` from the [latest release](https://github.com/hanifmuhd/notch/releases/latest) and run it. Windows SmartScreen may warn that the app is unrecognised, because the installer is not signed. Choose **More info**, then **Run anyway**. The notch appears at the top of your screen when the install ends.

## Ubuntu

Notch also runs on Ubuntu 24.04 and newer, on 64-bit Intel or AMD computers (not ARM), with the standard Ubuntu desktop. Debian 12 and Ubuntu-based systems such as Linux Mint, Pop!_OS and Zorin should work too, but only Ubuntu is tested.

**Install.** Download `Notch-amd64.deb` from the [latest release](https://github.com/hanifmuhd/notch/releases/latest). Open a terminal in the folder you saved it in and run `sudo apt install ./Notch-amd64.deb` (it also installs `curl` if missing). Start **Notch** from the app list; the tray menu's **Start when I log in** starts it with Ubuntu from then on.

**Full screen.** Ubuntu keeps the notch above full-screen apps, so the package adds a small GNOME Shell extension, "Notch full screen", that hides the notch while an app is full screen on its screen. Notch turns it on by itself, but Ubuntu loads new extensions only at login: log out and back in once after installing. You can turn it off in the Extensions app; Notch then leaves it off.

**What differs from Windows.** The notch always sits at the top, hanging just below Ubuntu's top bar (Ubuntu has no taskbar to sit in, and its top bar is off limits to apps). Claude Code is the one on this computer (no WSL choice). Install and Log in open a terminal window. There is no mic and camera dot. Updates download the signed `.deb` and Ubuntu asks for your password to install it.

**Uninstall.** Run `sudo apt remove notch`. It takes Notch's hooks out of each user's Claude Code settings first. Your settings stay in `~/.config/com.hanifmuhd.claudenotch`; delete that folder to remove them too.

## Mac

Notch for Mac is new: it is built and tested by GitHub on its Macs, but has not yet been tried on a real one. It runs on Apple Silicon and Intel Macs.

**Install.** Download `Notch.dmg` from the [latest release](https://github.com/hanifmuhd/notch/releases/latest), open it and drag **Notch** into **Applications**. Open Notch from Applications. The first time, macOS says it cannot check the developer (the app is not signed with an Apple Developer ID): open **System Settings > Privacy & Security**, scroll down and click **Open Anyway**, then open Notch again. Allow notifications when macOS asks, so task alerts can show.

**Open it from Applications.** Opened straight from the disk image or from Downloads, macOS runs Notch from a temporary place, and Notch will not set up task alerts from there: move it to Applications first.

**What differs from Windows.** The notch sits at the top middle of the screen, over the menu bar, which on MacBooks is where the camera notch is. It has no Dock icon: use its menu bar icon. It hides by itself in full-screen apps. Claude Code is the one on this Mac (installed with Anthropic's installer or Homebrew). Install and Log in open Terminal. There is no Music page, no PC page and no mic and camera dot.

**Updates.** The Mac version cannot update itself yet: download the new `Notch.dmg` and drag it into Applications again (choose **Replace**).

**Uninstall.** Turn **Task alerts** off first, so Claude Code is not left with hooks pointing at a deleted app. Then quit Notch from its menu bar icon and drag it from Applications to the Bin. Your settings stay in `~/Library/Application Support/com.hanifmuhd.claudenotch`; delete that folder to remove them too.

## Using it

- At rest (top of the screen): a small black lip in the middle of the top edge with a thin line as long as your session use. The line turns amber past your alert level and red when you are full (whichever of session or week stops you), and goes half bright when the numbers are old.
- Rest the pointer on the lip for a moment and it grows into the notch: the double ring and your session % on the left, the time until the session resets on the right (`1h 32m`, or `45m` under an hour), `back in 1h 32m` when full, `ready` when no session is running. As soon as the pointer leaves, it goes back to the lip. Moving past it on the way to your browser tabs does nothing.
- Click the lip or the notch, or press Enter, to open the panel; it grows out of the notch. Esc closes it. In the taskbar, resting the pointer on the capsule opens the panel as before.
- Each item in the panel sits on its own lighter layer. The panel has pages, shown as icons along its top (the open page's icon also shows its name): **Usage**, **Prayer** (with prayer times on), **Sessions** (with Task alerts on), **Music**, **Clipboard** (Windows) and **PC**. Click an icon or press ← → to switch. **Usage** shows Session and Week as two rings with the % in the middle and when each resets (amber "Runs out …" when the session will run out first), then the week's days and this session by project. **Prayer** shows the next prayer with how long until it, and the day as an arc from Subuh to Isyak with a sun where the day is now. A prayer alert opens Prayer and a session that needs you opens Sessions; otherwise the panel opens on the page you used last.
- When Claude needs you, click the notch: its window comes to the front (the newest one, if several wait). Click again for the panel.
- Click the "Claude needs you" or "Claude finished" notification to bring that session's window to the front (or, with no window noted for it, to open the notch).
- **Sessions** lists your Claude Code sessions, each on its own layer with Needs you, Working, Finished or Idle. A finished session turns Idle once you have seen it or after 30 minutes, and stays listed until you close Claude (/exit or Ctrl+C); one closed with the terminal's X goes after 12 hours without news. A Claude you opened but have not typed to yet does not show. One that needs you is amber with a **Jump to it** button; other sessions you typed into while the notch was running are buttons themselves. Either brings that window to the front (restored if minimised), whether Claude runs in a WSL terminal, VS Code or the Claude desktop app. It brings the window, not a tab inside it.
- **PC** shows your battery (%, charging or time left), CPU and memory as rings, and network with a line of its last minute (measured every 2 seconds only while this page is open), and the weather for your prayer zone's town: now, today's high and low, and the chance of rain. At 20% on battery you get one notification, again after you plug in.
- **Music** shows the song Windows' own media controls show: from the Spotify or Apple Music app, or from YouTube Music, Spotify or Apple Music in Chrome or Edge, in a tab or installed as an app. You see the album picture the playing app gives (a record that turns while the song plays when it gives none), song, artist and app, how far into the song you are, with previous, play/pause and next. Its layer takes the album picture's colour. With Lyrics on, the sung line and the next show inside it while the page is open. Small bars before the app's name bounce in the colour of the album picture while a song plays, and stop in grey with "Paused".
- **Clipboard** (Windows) shows your last 10 copies, text and pictures (screenshots too), from Windows' own clipboard history, the list Win+V shows, newest first. A link shows its site first; other text shows its first line, then the rest. Each says how long ago you copied it. Click one to copy it, then paste it where you want with Ctrl+V. Notch keeps no copy: it reads the list only while this page is open. If Clipboard history is off in Windows (Settings, PC, Clipboard), the page says so. The same text copied twice shows once. Files are not shown.
- **Lyrics** (off until you turn it on with the **Lyrics** button on the Music page, or in Settings): while a song plays, two lines float under the lip (in the taskbar: just above the capsule), the one being sung and the next. In the intro and in music breaks of 3 seconds or more, three dots light up one by one over the next line; the third lights just before the words come back. The pointer goes straight through them, so you can click what is underneath; hovering the lip still opens the notch, and the words move below it. They hide when you pause, open the panel (the Music page shows them inside instead) or go full screen. Lyrics come from Noctis when it plays (turn on its Local API), otherwise from LRCLIB. Timing follows the player; the Apple Music web app gives no position, so there the lines are counted from the song's start and can drift after you skip within a song.
- **Mic and camera dot**: while an app uses your microphone (white dot) or camera (green dot), a dot sits just right of the lip, and the PC page names the app ("Microphone in use · Teams").
- When a limit was full, the notch tells you the moment it resets: a Windows notification ("Claude is ready again"), a short pop ("Session limit reset") and your alert sound.
- **Usage** shows small rings beside one line per limit with its reset time ("Session runs out around" when you use the session faster than the clock), then one sentence on where your week ends ("At this pace the week ends near 82%. You'll last.", or in amber when it runs out before the reset) and one bar per day of the current week: how much of the weekly limit each day used, against a dashed even pace of 14% a day. Today's bar is lighter (the day isn't over), days to come are dashed boxes, and a day with no reading (the PC was off) says "no data": its use lands on the next day's bar. Point at a bar for its numbers. Days before the notch started keeping history stay blank.
- Under it, **This session by project** shows which projects used the current 5-hour session: up to four, biggest first, each with its share of the session's tokens, then "Others". It counts Claude in WSL and on Windows and starts over when the session resets.
- The gear opens the settings window (also in the tray menu). The refresh button updates now; it also updates by itself every 5 minutes.
- When a newer version is out, Windows shows one notification ("Notch 1.4.1 is ready"), and the panel shows **Update to 1.4.1** (or whichever version) at the top. Click it and the notch downloads the new version, installs it and starts again by itself, with your settings kept.
- Old numbers turn grey and show "As of" with the time. This happens when WSL is stopped, you are offline, or Claude returns an error.
- If Claude Code is logged out, the notch says "Log in to Claude Code" and hides the old numbers until you run `claude`, then `/login`.
- With **Task alerts** on, the notch tells you when a Claude Code session needs your permission or answer, and when a reply that took a minute or more finishes. The notch shows the line for a few seconds, then a bell with a count; the panel lists the sessions. Each also gives a Windows notification. Closing the panel clears the finished ones.
- While a Claude Code session is working, a blue light runs from the middle of the lip to both ends, again and again with a short pause. When a session needs you, the notch opens by itself with the line for a few seconds, then shows a bell with a count, and stays open with an amber glow under it, blinking now and then, until you answer in the terminal or open the panel; then it goes back to the lip. When a task finishes, the notch shows it for a few seconds and the lip gives a small hop. Clicks in the first half second after the notch opens by itself go nowhere, so a click aimed at your app is not caught. In the taskbar, a blue glow round the whole capsule spreads from its middle to both ends while a session works, and the same glow as at the top rings the capsule when one needs you, blinking now and then, until you open the panel. A session that stops sending news (Esc, a crash, a closed terminal) disappears after 10 minutes.
- If Claude Code is logged out or missing, the notch opens once to say so and the amber glow stays until you open the panel.
- With **Prayer times** on, the panel shows the next prayer for your JAKIM zone, its time and how long until it, a line since the previous prayer, and today's five times (Subuh, Zohor, Asar, Maghrib, Isyak). At each prayer time the notch shows a moon with "Maghrib · It's time to pray · 18:58" for a minute, and before it "Maghrib in 10 min · 18:58" for 20 seconds; each also gives a Windows notification. After that the prayer glow (green unless you change it) stays under the lip (in the taskbar, round the capsule, with a small moon beside the numbers) until you open the notch. If the times cannot be downloaded, the panel says "Prayer times unavailable. Will retry." and nothing alerts.
- **Sounds**: when more sessions need you, and before a prayer, the notch plays a bell; at the prayer time it plays your own azan if you added one, or the bell. The prayer sound wins over a bell, and opening the notch stops any sound.

## Settings

The gear in the panel, or **Settings…** in the tray menu, opens the settings window. Changes are saved as you make them, and Esc closes the window. Groups:

- **General**: Show in, Show on, Let me move the notch, Always show usage; **Sound** (the bell Claude's alerts and the reminder before a prayer ring).
- **Claude**: Get usage from, Start WSL, Show when Claude needs you, Also when a task finishes, Glow colour, Animate while Claude works; **Alert levels** (Session alert at, Week alert at); **Sounds** (the bell, what Claude needs you plays, whether the bell rings when Claude finishes a reply of a minute or more).
- **Prayer**: Prayer times, Zone, Remind before, Glow colour; **Sound** (what the prayer time plays, and Lower other sound during the alert: on Windows, while the prayer sound plays, every other app such as Spotify or a browser drops to 20% of its own volume and comes back when it ends. Your main volume and Notch's own sound stay as they are; an app you turn up or down during the alert stays where you put it; volumes always come back, at the latest after 15 minutes or when you quit Notch).
- **Music**: **Lyrics** (Show lyrics at the notch, a line saying what the playing song's lyrics are doing (found, looking, none found, LRCLIB unreachable), Background (how dark the box behind the words is, 0% to 90%), Text size (Small, Medium, Large) and Colour (white or one of six colours for the sung line; over light pages a darker Background keeps it easy to read). The notch follows the Background slider while you drag it; shown while lyrics are on.) and **Glow** (Glow with the music, Follows, Colour).
- **PC**: Weather, Low battery alert, Mic and camera dot.
- **About**: your version, with **Check for updates** (or **Update to x.y.z** when one is out); **Open the guide** (this page) and **What's new** (the release notes) open in your browser.

- **Show in**: Top of screen (default) or Taskbar. In the taskbar the notch is a capsule just left of the tray that opens upward. When the taskbar gets crowded it shrinks to the rings, and when there is no room at all it moves to the top until room returns. An auto-hiding or vertical taskbar uses the top. With two screens, **Show on** picks whose taskbar it sits in.
- **Show on**: which screen the notch sits on, by the monitor's own name. If that screen is unplugged, it moves to your main screen.
- **Let me move the notch**: off by default. On, hold the notch and drag it left or right: at the top it stays far enough from the edges for the panel to open, in the taskbar it stays between your app buttons and the clock. Off puts it back in its usual place.
- **Always show usage**: off by default, so the notch rests as a thin line until you point at it. On, the ring, the % and the countdown stay showing, and the light while Claude works runs along the bottom of the notch.
- **Glow with the music** (Windows, off by default): while music plays and the panel is closed, the glow under the notch (in the taskbar: round the capsule) moves with the song. **Follows**: Beat flashes on each drum or bass hit and goes dark between hits; Loudness rises and falls with how loud the whole song is, so voice-only music glows too. **Colour**: the note takes each song's album cover colour, or pick white or one of six colours. It stops when you pause, stays still with Windows' reduce-motion setting, and gives way to Claude's or the prayer glow.
- **Animate while Claude works**: on by default. The light needs Task alerts on (Claude tab), since that is how the notch learns a session is working. Off, the empty part of the usage line turns blue while a session works (nothing moves) and the amber glow stays steady instead of blinking. In the taskbar, off shows a still blue dot on the ring instead of the light. Windows' "Animation effects" off does the same. Show on picks the screen for both Top and Taskbar.
- **Get usage from**: Auto looks on Windows first, then in each WSL distro. Or pick Windows, or one WSL distro.
- **Start WSL if it's stopped**: only for a WSL source. When off, the notch will not start WSL and shows old numbers instead.
- **Show when Claude needs you** (Task alerts): adds the notch's own hooks to Claude Code's `settings.json` for the install it reads usage from, and removes them when you turn it off. Your other hooks stay as they are, and the first change keeps a copy as `settings.json.notch-backup`. It is greyed out until Claude Code is found, or while WSL is stopped and "Start WSL" is off.
- **Glow colour** (Claude): the glow under the notch while Claude needs you, and round the taskbar capsule for the same. With no numbers (not installed, logged out, no reading) the resting line shows dashed instead. Amber by default; six colours to choose from, each visible over light and dark apps.
- **Also when a task finishes**: on by default. Off means only "needs you" alerts.
- **Prayer times**: off by default. **Zone** is your JAKIM zone (default WLY01, Kuala Lumpur and Putrajaya). From 1 January 2027 Selangor sets prayer times per district, not per zone: pick your district (SGRD01 Hulu Selangor to SGRD09 Kuala Langat) under Selangor. Their 2027 times are the Selangor Mufti's official timetable, built into Notch, so they need no download; until then, and after 2027 until JAKIM lists the districts, a district uses its old zone's times. Someone still on SGR01, SGR02 or SGR03 in 2027 sees "Selangor uses districts from 2027. Choose yours in Settings." on the Prayer page. **Remind before**: Off, 5, 10 (default) or 15 minutes. **Glow colour**: the glow under the notch after a prayer alert (green by default). Zone, Remind before and Glow colour show while Prayer times is on.
- **Bell**: Chime (default), Ding, Soft or Double. **Play** lets you hear it.
- **Claude needs you**: Bell (default), My file or Off. **Prayer time**: Bell (default), My azan or Off; the reminder before a prayer plays the bell unless this is Off. **Choose file** takes an mp3, wav, ogg or m4a up to 10 MB and keeps a copy in the app's folder, so moving the original does not matter; **Remove** deletes the copy and goes back to the bell; **Undo** shows for 8 seconds and puts it back.
- **Session alert at** and **Week alert at**: the percentage that triggers an amber warning and one Windows notification, from 50 to 99. At 100 percent it always alerts as full.

## Tray menu

Right-click the tray icon. Its tooltip shows the current numbers.

- **Open notch** (Windows: also **Ctrl+Alt+N** from any app): while the notch shows, opens the panel with the keyboard on its tabs; the arrow keys switch pages, Escape closes it and goes back to your app. If another app already uses Ctrl+Alt+N, only the tray item works. On Ubuntu there is no shortcut, since GNOME does not let apps take one.
- **Hide notch** or **Show notch**
- **Start with Windows** (off by default)
- **Settings…**
- **Refresh now**
- **Quit**

## Privacy

Never reads your Claude login; only runs `claude /usage`.

The app runs `claude -p --settings '{"disableAllHooks":true}' --output-format json /usage` (inside WSL when needed), reads the percentages and reset times from the answer, and keeps them on your PC. It does not open your Claude credentials file and does not contact claude.ai or api.anthropic.com itself.

This session by project reads Claude Code's own log files on your PC (`.claude/projects`, in WSL and in your Windows user folder), only the lines added since its last look, and keeps nothing but each project's token count in memory. It does not store or send any of your prompts or replies.

The Clipboard page reads Windows' clipboard history on your PC only while the page is open; nothing from it is saved or sent anywhere.

Weather, when on (Settings, PC), sends a town name from your prayer zone (for example "Gombak") to Open-Meteo (`geocoding-api.open-meteo.com`) once to find its coordinates, then those coordinates to `api.open-meteo.com` every 30 minutes, with Windows' own `curl.exe`. Like any web request, Open-Meteo also sees your IP address; nothing else about you is sent. Battery, CPU, memory and network come from Windows itself and never leave your PC.

Lyrics, when on (Settings, Music), send the playing song's title, artist, album and length to LRCLIB (`lrclib.net`) with `curl`, once per song; the answer is kept in `lyrics-cache.json` in Notch's settings folder (the last 400 songs). A paused song is never looked up. When Noctis plays and its Local API is on, Notch asks Noctis on your own PC (`127.0.0.1`) instead, with the key Noctis saves in its folder; LRCLIB is asked for a Noctis song only when Noctis has no timed lyrics for it after 10 seconds.

Glow with the music, when on, listens to what your speakers play (never the microphone) only while music plays and the panel is closed, and keeps nothing: it only measures how loud the song or its bass is.

The Music page and the mic and camera dot come from Windows itself (its media controls and its privacy list of apps that used the microphone or camera) and never leave your PC.

Usage history is kept in `history.json` beside the settings file: one week % per day of the current week, nothing else. It starts over when your week resets.

Task alerts use Claude Code's own hooks. Each hook writes a small file in the app's folder on your PC with only what the notch needs: the session, its folder, the kind of event, the tool name and Claude Code's short notification text. Your prompts and Claude's replies are left out. The app reads each file and deletes it within about a second. When you quit the app it deletes that folder, and the hooks then write nothing until it starts again (only if the app crashes can files wait for its next start). Nothing is sent anywhere.

Prayer times, when on, download your zone's times for this month from JAKIM's e-solat (`www.e-solat.gov.my`) with Windows' own `curl.exe`, and next month's on the last day of the month, so they are in before Maghrib. It also downloads when you change zone. Only the zone code and the month's first and last dates are sent. The times are kept beside the settings file. Last month's times are deleted after Subuh on the 1st, and another zone's times as soon as you change zone.

To look for updates, the notch asks GitHub (`api.github.com`) for the newest release when it starts and every 6 hours, with Windows' own `curl.exe`. Nothing about you is sent. Clicking **Update** downloads the installer from the project's GitHub releases page.

## Uninstall

Uninstalling takes the notch's hooks out of Windows Claude Code's `settings.json` (from 1.12.8) and out of Claude Code in each WSL distro (from 1.13.1; a distro that is not running starts for a moment). Hooks an older version left in WSL do nothing once the app's `events` folder is gone, but you can remove them by hand: delete the hook entries containing `claude-notch` from `~/.claude/settings.json` inside WSL. Versions before 1.12.8 left their hooks behind: remove the hook entries containing `claude-notch` from `%USERPROFILE%\.claude\settings.json` by hand. If Claude Code ever reports that `claude-notch.exe` is missing after an uninstall, remove those entries the same way.

## Build from source

On Windows, with Rust (MSVC toolchain) and `tauri-cli` installed, run from `src-tauri`:

```
cargo tauri build
```

The installer lands in `target\release\bundle\nsis\`. Run `cargo test` for the Rust tests and `node --test tests/*.test.js` for the page tests. Maintainer notes (building from WSL, releasing, the test checklist) are in [MAINTAINING.md](MAINTAINING.md).
