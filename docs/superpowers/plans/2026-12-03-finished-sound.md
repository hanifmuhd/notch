# Finished sound Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans. Steps use checkbox (`- [ ]`) syntax.

**Goal:** Play the bell when Claude finishes a reply of 1 minute or more, with a Settings switch.
**Spec:** `docs/superpowers/specs/2026-12-03-finished-sound-design.md`

## Global Constraints
- Copy: row label "Claude finishes", options "Bell" / "Off". Default Bell.
- Branch `build/finished-sound` (on top of `fix/apple-music-web-bar`).

## Review Focus
1. A short reply (under a minute) stays silent; "Also when a task finishes" off stays silent.
2. A finished bell during the azan does not play.

---
### Task 1
- [ ] **Failing tests:** `settings.rs`: `finished_sound` defaults to Bell, saves Off, a file without it loads Bell. `events.rs`: a finished notice has `finished: true`, a needs-you notice `false`.
- [ ] **Implement:** `Notice.finished`; `scan_events` emits `finished` when any notice is finished; `notch.js` listens and calls `playAlert('finished')`, `pickSound('finished')` → bell unless `finished_sound === 'off'` or a prayer sound plays; Settings row in `settings.html`/`settings.js`.
- [ ] **Verify:** cargo + JS tests; live: a fake Stop event after a fake prompt 61 s earlier plays the bell; one 10 s earlier does not; Off is silent. Commit "Play the bell when Claude finishes".
