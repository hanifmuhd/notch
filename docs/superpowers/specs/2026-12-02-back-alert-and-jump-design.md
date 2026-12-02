# "Back" alert and jump to session: design

Status: approved in conversation by the owner, 2026-12-02 (short design). Batch A, part 2 of the feature list. Part 1 (pages, usage history) shipped in 1.8.0.

## Why

- **Back alert:** after a limit is used up, the owner wants to know the moment Claude can be used again, without watching the notch.
- **Jump to session:** from the Sessions page, get straight to the window of the session that needs you or finished, wherever Claude runs (Ubuntu in WSL in a terminal, VS Code, or the Claude desktop app).

## Goals, non-goals, anti-goals

- Goals: a notification, a short notch pop and the alert sound at the exact reset time of a full limit (session or week); a session row that brings its window to the front.
- Non-goals: choosing a tab inside a window; alerts after an alert level (only after full); any new Claude command.
- Anti-goals: a notice that comes late (waiting for the next 5-minute reading); a row that looks clickable but does nothing; stealing focus by itself.

## Approaches

Back alert:
1. **Timer at the known reset time (chosen).** When the "full" toast fires, the notch keeps that limit's reset time and notifies when it passes. Exact, no extra calls.
2. Wait for the next reading to drop below 100%: up to 5 minutes late, and right after a reset Claude prints no reset time while the session is idle, so it is unreliable.

Jump:
1. **Remember the window in front when the prompt was sent (chosen).** The user just typed into that window, so it is the session's window, whatever app it is.
2. Follow the hook's process to its window: Windows cannot see WSL's Linux processes. Rejected.
3. Match window titles to project names: titles change. Rejected.

## Design

### Back alert
- `alerts.rs`: when a `Full(kind, resets_at)` event fires, the state keeps `back_at[kind] = resets_at` (in memory; a restart while full re-fires "full" on the first reading, which re-arms it).
- The existing 15-second loop checks the time; when `now >= back_at[kind]`, it fires `Back(kind)` once and clears it, then starts a refresh so the numbers update.
- Text: toast title "Claude is ready again", body "Your session limit has reset." or "Your week limit has reset."; the notch pops with "Session limit reset" or "Week limit reset" (like a finished notice, bell icon) and plays the alert sound (the needs-you sound setting).
- A reading that shows the limit below 100% before the reset time (Claude reset early) clears the timer without a notice. *(Builder's call: the next reading's own numbers are the truth.)*

### Jump to session
- When a `UserPromptSubmit` event is taken in, the app notes the window in front at that moment for that session (the notch itself never counts; it uses the last other window the foreground tracker saw).
- `SessionRow` gains `id` and `can_jump` (a window was noted and still exists).
- Sessions page: a row with `can_jump` is a button ("Bring {project}'s window to the front" as its accessible name, a hover state like the icon buttons); clicking it calls `jump_session(id)`, which restores the window if minimised and brings it forward. A row without one stays plain text.
- If the window is gone when clicked, nothing moves and the row loses its button on the next render.
- Bringing a window forward happens only on the owner's click.

## Testing

- Rust unit tests: back timer fires once at the reset time and not before; a reading below 100% clears it; the week and the session are separate; a prompt event notes the window for its session; `can_jump` false for an unknown or closed window (window check behind a trait or function argument so it is testable).
- Live: debug build over CDP: fake hook events with a real window in front, click the row, check the foreground window; fire the back timer with a near reset time, see the toast and the pop.
