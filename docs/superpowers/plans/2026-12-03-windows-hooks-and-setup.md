# Windows hooks and setup Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans. Steps use checkbox (`- [ ]`) syntax.

**Goal:** Hooks that work on Windows without Git Bash; one-click install and login for Claude Code.
**Spec:** `docs/superpowers/specs/2026-12-03-windows-hooks-and-setup-design.md`

## Review Focus
1. A user path with spaces (`C:\Users\a b`) in the exe and events paths.
2. Updating never removes the hooks (uninstall-only `--unhook`).
3. `--hook` with the events folder missing writes nothing and exits 0.

---
### Task 1: hooks
- [ ] Failing tests (`hooks.rs`): `hook_for(Windows)` is `{"type":"command","command":<exe>,"args":["--hook",<win dir>]}`; WSL stays the bash line; `install` takes a hook object; `run_hook` writes one `.json` with the stdin into an existing dir and nothing into a missing one; `remove` strips the exec-form hook (exe path contains the marker).
- [ ] Implement `hook_for`, `run_hook`, `unhook_windows`; `main` handles `--hook` / `--unhook` first; `hooks.nsh` PREUNINSTALL runs `--unhook` unless updating; PATH prepend.
- [ ] Verify: cargo tests; live: switch Task alerts on (Windows target) and read the settings.json written (on a copy); `--hook` run by hand with piped JSON creates the file.
### Task 2: install and login buttons
- [ ] Commands `install_claude`, `login_claude` (new console window, refresh when it closes); panel notices and copy; design pass; screenshot.
- [ ] Commit; ask owner before release.
