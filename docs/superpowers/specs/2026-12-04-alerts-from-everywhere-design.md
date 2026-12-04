# Task alerts from every Claude Code on the PC

**Why.** The owner runs Claude Code sometimes in Windows (PowerShell, the Claude app's Code tab) and sometimes in WSL, on the same day. Task alerts and the working animation came only from the one Claude Code picked in "Get usage from", so the other side was silent.

**Approaches.** A (chosen by the owner): when "Show when Claude needs you" is on, put the hooks in Windows Claude Code and in every WSL distro that has Claude Code, automatically. B: a checklist of places under Task alerts (more setup, new distros start off). Dropped: one choice plus an "also the other" switch (fails with two distros).

**Design.**
- Turning alerts on or off edits the chosen Claude Code (errors shown as now), then every other Claude Code found: Windows' if `claude` is found there, and each running WSL distro with Claude Code. Stopped distros are never booted for this, whatever "Start WSL if it's stopped" says (it would boot Docker Desktop's distro too); hooks once added stay, so a distro gets them the next time Notch starts while it runs.
- At start, when alerts are on, the same runs again, so a distro that was stopped or got Claude Code later is picked up.
- Changing "Get usage from" no longer takes hooks out of the old place; it only makes sure the new place has them.
- "Get usage from" now only decides where the usage numbers come from.
- Ubuntu: unchanged (one Claude Code).
- The Task alerts hint says alerts come from Claude Code on Windows and in WSL, and from the Claude app's Code tab.

**Known limit.** Turning alerts off while a distro is stopped leaves that distro's hooks until it runs and alerts are switched again; uninstall still removes them all.
