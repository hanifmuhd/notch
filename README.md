# Notch

A small notch at the top of your Windows, Ubuntu or Mac screen (or a capsule in your Windows taskbar) that shows how much of your Claude Code limits you have used. It rests as a thin line so you can see your app behind it; point at it for the numbers, click it for more.

- Session and week limits, a warning before you run out, and a notice when the limit is back.
- Alerts when a Claude Code session needs you or finishes.
- Your week's use per day, and which projects used this session.
- Optional prayer times for your JAKIM zone, and a PC page with battery, CPU, memory, network and weather.

## Install

1. Download **[Notch-setup.exe](https://github.com/hanifmuhd/notch/releases/latest/download/Notch-setup.exe)** from the [latest release](https://github.com/hanifmuhd/notch/releases/latest).
2. Run it. If Windows SmartScreen warns that the app is unrecognised (the installer is not signed), choose **More info**, then **Run anyway**.

The notch appears when the install ends, and it updates itself from then on.

**Ubuntu** (24.04 or newer, 64-bit Intel/AMD): download **[Notch-amd64.deb](https://github.com/hanifmuhd/notch/releases/latest/download/Notch-amd64.deb)**, then in a terminal run `sudo apt install ./Notch-amd64.deb` from the folder you saved it in. Start **Notch** from the app list. Log out and back in once so it can hide itself in full screen. Details in the [guide](docs/GUIDE.md#ubuntu).

**Mac** (new, not yet tried on a real Mac): download **[Notch.dmg](https://github.com/hanifmuhd/notch/releases/latest/download/Notch.dmg)**, drag Notch into Applications and open it from there. macOS will say it cannot check the developer: open System Settings > Privacy & Security and click **Open Anyway**. Details in the [guide](docs/GUIDE.md#mac).

Needs Windows 10 or 11, Ubuntu or a Mac, and [Claude Code](https://docs.claude.com/en/docs/claude-code/setup) installed and logged in (on Windows, in WSL, or on the Mac or Ubuntu itself). Notch never reads your Claude login: it only asks the `claude` command for your usage.

More: [full guide](docs/GUIDE.md) (settings, privacy, uninstall) · [maintainer notes](docs/MAINTAINING.md).

Copyright © 2026 hanifmuhd. Released under the [MIT License](LICENSE): you may use, change and share it, keeping this copyright notice.
