# Back alert and jump to session Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans. Steps use checkbox (`- [ ]`) syntax.

**Goal:** Notify at the reset time of a full limit, and let a session row bring its window to the front.
**Architecture:** `alerts.rs` gains `AlertEvent::Back(kind)` plus pure helpers that keep and release reset times of full limits; the 15 s loop in `main.rs` fires them. `AppState` notes the last non-notch foreground window when a prompt event arrives; rows carry `id`/`can_jump`; a `jump_session` command brings the window forward.
**Tech Stack:** Rust (windows crate, already a dependency), plain JS.
**Spec:** `docs/superpowers/specs/2026-12-02-back-alert-and-jump-design.md`

## Global Constraints
- No new Claude command; nothing leaves the PC; no focus change except on the owner's click.
- Copy: toast "Claude is ready again" / "Your session limit has reset." / "Your week limit has reset."; pop "Session limit reset" / "Week limit reset"; row name "Bring {project}'s window to the front".
- Cargo through PowerShell; JS `node --test tests/*.test.js`.

## Review Focus
- App restarted while a limit is full: the first reading re-fires "full" and re-arms the back timer (no lost alert, no double).
- Claude resets early (reading below 100% before the time): no back alert.
- Session window closed or minimised: click restores or does nothing; never a dead-looking button for long.
- Prompt sent while the notch itself was in front (clicked the notch, then typed elsewhere quickly): the noted window is never the notch.
- Several sessions in one window: each row brings that window (tab not chosen), as designed.

---

### Task 1: back alert
**Files:** `src-tauri/src/alerts.rs`, `src-tauri/src/app_state.rs`, `src-tauri/src/view.rs` (toast text), `src-tauri/src/main.rs` (15 s loop), `src/notch.js` (sound on `back`)
**Interfaces:** `AlertEvent::Back(LimitKind)`; `pub fn track_back(back: &mut Vec<(LimitKind, DateTime<Utc>)>, events: &[AlertEvent], r: &UsageReading)`; `pub fn back_due(back: &mut Vec<(LimitKind, DateTime<Utc>)>, now: DateTime<Utc>) -> Vec<AlertEvent>`; `AppState::take_back_due(&self, now) -> Vec<AlertEvent>`.
- [ ] Failing tests (`alerts.rs`): `full_arms_back_at_reset`, `back_fires_once_at_reset_not_before`, `early_drop_below_full_clears_back`, `session_and_week_back_are_separate`; (`view.rs`) `toast_text_back`.
- [ ] Run `cargo test alerts:: view::` → FAIL. Implement. Run `cargo test` → PASS. Commit "Tell me when a full limit is back".
- [ ] main.rs: every loop pass, `take_back_due` → `on_alert` toasts, `emit_flash` with the pop text and announce, `app.emit("back", ())`, then start a refresh. notch.js: `listen('back', () => playAlert('needs'))`.

### Task 2: jump to session
**Files:** `src-tauri/src/events.rs` (`SessionRow { id, can_jump }`, `Sessions::has(id)`), `src-tauri/src/app_state.rs` (windows map, note on prompt, prune, `can_jump` in view via `alive: fn(isize) -> bool`), `src-tauri/src/main.rs` (`jump_session(id) -> bool` command; Win32 IsWindow/IsIconic/ShowWindow/SetForegroundWindow), `src/notch.js`, `src/notch.css`
- [ ] Failing tests (`app_state.rs`): `prompt_notes_the_window_in_front`, `row_cannot_jump_without_a_live_window`, `window_note_goes_with_the_session`.
- [ ] Run → FAIL. Implement. `cargo test` → PASS. Commit "Bring a session's window to the front from its row".
- [ ] UI: row as a button when `can_jump` (accessible name per Global Constraints, hover/focus states), click → `jump_session`; plain text otherwise.

### Task 3: docs, live checks, review
- [ ] README (Using it, acceptance steps). Live over CDP: fake prompt event with a real window in front, click the row → that window in front; back timer with a near reset time → toast, pop, sound. Design pass (antislop during, unslop review). Final review; fix pass.
