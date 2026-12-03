# Notch

A small notch at the top of your Windows screen (or a capsule in your taskbar) that shows how much of your Claude Code limits you have used. It rests as a thin line so you can see your app behind it; point at it for the numbers, click it for more.

- Session and week limits, a warning before you run out, and a notice when the limit is back.
- Alerts when a Claude Code session needs you or finishes.
- Your week's use per day, and which projects used this session.
- Optional prayer times for your JAKIM zone, and a PC page with battery, CPU, memory, network and weather.

## Install

1. Download **[Notch-setup.exe](https://github.com/hanifmuhd/notch/releases/latest/download/Notch-setup.exe)** from the [latest release](https://github.com/hanifmuhd/notch/releases/latest).
2. Run it. If Windows SmartScreen warns that the app is unrecognised (the installer is not signed), choose **More info**, then **Run anyway**.

The notch appears when the install ends, and it updates itself from then on.

Needs Windows 10 or 11 and [Claude Code](https://docs.claude.com/en/docs/claude-code/setup) installed and logged in, on Windows or in WSL. Notch never reads your Claude login: it only asks the `claude` command for your usage.

More: [full guide](docs/GUIDE.md) (settings, privacy, uninstall) · [maintainer notes](docs/MAINTAINING.md).

Copyright © 2026 hanifmuhd. Released under the [MIT License](LICENSE): you may use, change and share it, keeping this copyright notice.
