# Windows hooks without Git Bash, and one-click Claude Code setup: design

Status: approved by the owner, 2026-12-03 (hook fix; install button option a).

## Why
- A friend without Git for Windows got a PowerShell parse error on every hook: Claude Code on native Windows runs a shell-form hook in Git Bash when Git for Windows is installed, otherwise in PowerShell (docs: hooks, `shell` field). Notch wrote a bash line.
- Another friend only had the Claude desktop app, so Notch showed "Install Claude Code" with no easy way forward. Notch can only read usage through the `claude` command (never the login token, owner rule).

## Approaches (hooks)
1. **Exec form running Notch itself (chosen):** `{"type":"command","command":"<claude-notch.exe>","args":["--hook","<events dir>"]}`. No shell, so Git Bash, PowerShell or neither all work; starts fast.
2. `"shell":"powershell"` with a PowerShell one-liner: works everywhere but starts PowerShell on every event (PostToolUse fires often). Rejected.
3. Ask users to install Git for Windows. Rejected: needs admin and another install.

## Design
- `claude-notch.exe --hook <dir>`: before anything else in `main`, copies stdin into `<dir>/<nanos>-<pid>.json` (via `.tmp`, like the bash hook) only if `<dir>` exists, then exits 0. No window, no second notch.
- Windows target installs the exec-form hook; WSL keeps the bash line. `refresh_hooks` at start re-installs hooks that are on, so existing users switch over on update.
- `claude-notch.exe --unhook`: removes Notch's hooks from Windows Claude's settings.json; the uninstaller runs it (not on updates), so no hook is left pointing at a deleted program.
- PATH: at start Notch puts `%USERPROFILE%\.local\bin` (where Anthropic's installer puts `claude.exe`) in front of its own PATH, so a fresh install is found without restarting Notch.
- No Claude Code: the panel's button "Install Claude Code" opens a PowerShell window running Anthropic's official installer `irm https://claude.ai/install.ps1 | iex` (the window stays so the user sees it); when it closes Notch refreshes. A line under it: "The Claude desktop app alone is not enough: Notch reads your usage through Claude Code."
- Logged out: a "Log in to Claude Code" button opens a terminal running `claude auth login` (Windows) or `wsl.exe -d <distro> -- bash -lc "claude auth login"` (WSL); when it closes Notch refreshes.
- Anti-goals: never read or pass the login token; never run anything without the user's click.
