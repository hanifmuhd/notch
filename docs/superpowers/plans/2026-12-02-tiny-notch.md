# Tiny Notch Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** In top mode the notch rests as a small lip (usage line, Split while working, amber glow when something waits), peeks into today's pill on hover, opens the panel on click, and pops by itself for alerts.

**Architecture:** Same fixed 860 × 560 transparent window and Rust hit-test loop; the lip, peek and panel are CSS states of `.notch` (`is-rest`, `is-peek`, `is-open`). The lip's look comes from two pure functions in a new `src/lip.js` (tested with `node --test`); `notch.js` drives states and timers. Rust only loses the Position setting and gains one switch.

**Tech Stack:** Tauri v2, Rust (`windows` 0.62), plain HTML/CSS/JS, Node 22 `node:test` for the new pure module.

**Spec:** `docs/superpowers/specs/2026-12-02-tiny-notch-design.md`

## Global Constraints

- Top mode only. Taskbar mode (`data-mode^="taskbar"`) keeps today's look and hover-opens behaviour.
- Lip: 112 × 8 px, bottom radius 4 px, shoulders 4 px; hover hit area 200 × 10 px centred at the top.
- Usage line: 2 px tall, 96 px track `#ffffff3d`, fill `--cream`; amber `--alert` at alert level, red `--danger` when full.
- Peek = today's pill. Hover intent 300 ms (`HOVER_INTENT`); back to rest 2000 ms after the pointer leaves.
- Split: blue `--week` line, no glow, from the centre to both ends, once every 3 s while a session works and the "Animate while Claude works" switch is on.
- Needs-you pull-in: amber light from both ends to the centre, 3 times. Finished hop: one spring bounce + cream light closing inward, once.
- Glow: amber, on a pseudo-element; 3 blinks, then one blink every 30 s until the panel opens; blinks animate `opacity` only. Switch off → still glow.
- Pops: peek for 6 s (`FLASH_MS`) or the banner's own seconds; ignore clicks for the first 500 ms.
- `prefers-reduced-motion: reduce`: no Split/pull-in/hop/blink motion; Split shows a still blue line, glow is still.
- Copy: sentence case, no em dash. Setting label exactly `Animate while Claude works`.
- CPU: idle stays near today's 0.2–0.7 % of a core (measure with `C:\Users\hanif\code\notch-qa\cpu.ps1`).
- Build on Windows: `powershell.exe` cargo on the `\\wsl.localhost\...` path with `CARGO_TARGET_DIR=C:\Users\hanif\code\notch-target`. Back up and restore the owner's `settings.json` around live tests.

## Review Focus

- Pointer still resting on the peek when a pop's time runs out: it stays peeked until the pointer leaves (+2 s). Test: `notch.js` pop end checks hover state (Task 4 live check).
- A pop arriving while the panel is open: the panel stays, no glow is left behind (opening = seen). Test in Task 4 live check.
- An old `settings.json` with `"position":"left"` or `"right"`: loads with every other value kept. Test `old_position_is_ignored` (Task 1).
- Week full with session low: line red at full length. Test `line_week_full_wins` (Task 2).
- Reduced motion on: nothing moves, glow and Split line still show. Live check in Task 5.

---

### Task 1: Drop Position, add the animate switch

**Files:**
- Modify: `src-tauri/src/settings.rs` (remove `Position` enum and `position` field; add `pub animate: bool`, default `true`)
- Modify: `src-tauri/src/placement.rs` (`notch_origin(monitor, width)` centres; delete LEFT_GAP/RIGHT_GAP and their tests)
- Modify: `src-tauri/src/main.rs:511-540` (call the new `notch_origin`, stop reading `s.position`)
- Modify: `src/settings.html:38-46` (remove the Position row; hint text drops "position"), `src/settings.js:64,113` (remove position wiring; add the switch wiring like the existing switches)

**Interfaces:**
- Produces: `Settings.animate: bool` (serialized `"animate"`), read by `notch.js` through `get_settings`.
- Produces: `placement::notch_origin(monitor: Rect, width: i32) -> (i32, i32)`.

- [ ] **Step 1: Tests** in `settings.rs`: `old_position_is_ignored` loads `{"session_threshold":80,"position":"left","stay_behind":true}` → `session_threshold == 80`, `stay_behind`, `animate == true`; `animate_round_trips` saves `animate: false` and reloads false. In `placement.rs`: keep the centre and second-monitor and negative-y cases with the new signature (`notch_origin(M0, 220) == (850, 0)`).
- [ ] **Step 2: Run** `cargo test` via powershell → the new tests fail to compile.
- [ ] **Step 3: Implement.** Serde already ignores unknown keys (`#[serde(default)]`, no `deny_unknown_fields`), so removing the field is enough. Settings window: switch with label `Animate while Claude works`, hint `Off keeps the notch still while a task runs.`
- [ ] **Step 4: Run** `cargo test` → all pass, 0 warnings.
- [ ] **Step 5: Commit** `Always centre the notch and add the Animate while Claude works switch`.

### Task 2: The lip's look as pure functions

**Files:**
- Create: `src/lip.js` (plain script; at the end `if (typeof module !== 'undefined') module.exports = { lineOf, eventOf };`)
- Create: `tests/lip.test.js` (`node --test tests/`)
- Modify: `src/index.html` (load `lip.js` before `notch.js`, `defer`)

**Interfaces:**
- Produces: `lineOf(vm) -> { hidden: bool, pct: number /*0-100*/, level: 'normal'|'alert'|'full', stale: bool }`. Hidden when `vm.pill` is `no_claude`, `logged_out` or `no_data`. `pct` = session `used_pct`, except 100 when either limit is `full`. `level` = the worse of session and week levels. `stale` = `vm.pill === 'stale'`.
- Produces: `eventOf(prev, vm) -> 'needs'|'finished'|'alert'|'nodata'|null`. `needs` when `vm.attention > prev.attention`; `finished` when `vm.flash` is set and attention did not rise; `alert` when the worse level rose (normal→alert, →full); `nodata` when `prev` is null or had numbers and `lineOf(vm).hidden`; else null. Order: needs, finished, alert, nodata.

- [ ] **Step 1: Tests:** `line_session_only` (47 %, normal → pct 47, normal); `line_week_alert_turns_amber` (session 20 normal, week alert → level alert, pct 20); `line_week_full_wins` (session 20, week full → pct 100, full); `line_stale`; `line_hidden_when_logged_out`; `event_needs_beats_flash` (attention 0→1 with flash → `needs`); `event_finished`; `event_alert_once` (alert→alert → null); `event_nodata_on_start` (prev null, logged_out → `nodata`).
- [ ] **Step 2: Run** `node --test tests/` → fail (module missing).
- [ ] **Step 3: Implement** the two functions.
- [ ] **Step 4: Run** `node --test tests/` → 9 pass.
- [ ] **Step 5: Commit** `Work out the lip's usage line and alert events in a tested module`.

### Task 3: Rest, peek, open (top mode)

**Files:**
- Modify: `src/notch.css` (`.notch[data-mode="top"]` states; delete `data-align` rules and the top-mode pod rules), `src/notch.js` (state machine, hit rects, remove pod rendering in top mode and `notch.dataset.align`), `src/index.html` (add `<span class="lip" aria-hidden="true"><i class="lip__fill"></i><i class="lip__run"></i></span>` inside `.pill`)

**Interfaces:**
- Consumes: `lineOf` (Task 2) for the fill width/colour.
- Produces in `notch.js`: `setPeek(on: boolean)`, `peekUntil(ms: number)` (pop), `state` one of `'rest'|'peek'|'open'`, class names `is-rest`, `is-peek`, `is-open` on `#notch`.

- [ ] **Step 1: Implement states.** Rest shows only the lip (pill shrinks to 112 × 8 with the same spring; its ears fade out). Hover (Rust `pointer` event or mouseenter) after 300 ms → peek; leave → rest after 2000 ms; click on lip or peek → open (pinned as today); Esc/blur close to rest. Hit rect at rest: `{x: centre-100, y: 0, w: 200, h: 10}`. The pill keeps `aria-label` and `aria-expanded`; focus ring stays visible on the lip.
- [ ] **Step 2: Usage line** from `lineOf`: fill width `pct%` of 96 px via `transform: scaleX()`, colour by level, `opacity: .5` when stale, hidden when `hidden`.
- [ ] **Step 3: Release build + live check** with the QA kit (`cdp.js shot`): rest, peek on hover, back to rest after 2 s, click opens, Esc closes, taskbar mode unchanged. Save shots to the scratchpad.
- [ ] **Step 4: Commit** `Rest the notch as a small lip that peeks on hover and opens on click`.

### Task 4: Pops and the glow

**Files:**
- Modify: `src/notch.js` (`takeFlash`, `render`, `setOpen`; drop the `moon` state), `src/notch.css` (glow pseudo-element, `breathe` → opacity)

**Interfaces:**
- Consumes: `eventOf` (Task 2), `peekUntil` (Task 3), `Settings.animate` (Task 1, via `followSettings`).

- [ ] **Step 1: Pops.** `needs`, `finished`, `alert`, `nodata`, and a prayer banner call `peekUntil(FLASH_MS)` (banner: `seconds * 1000`) showing today's flash/banner text; usage `alert` shows the pill's normal content. A pop ends into rest only if the pointer is not on the notch. Clicks within 500 ms of a pop's start are ignored.
- [ ] **Step 2: Glow** (`.notch.is-glow`) set by `needs`, a prayer banner and `nodata`; cleared by `setOpen(true)`. Pseudo-element `::after` on the lip with the amber `box-shadow`; keyframe `blink` on its `opacity`, 3 runs, then a JS timer adds one run every 30 s while `is-glow` and `animate` are on. Today's `.is-needs` breathe uses the same opacity method.
- [ ] **Step 3: Live check:** trigger needs-you and finished via the hooks (or `NOTCH_*` test paths in the QA kit), prayer via `run.ps1 -Offset N`, logged-out by renaming nothing: use a debug view if needed. Check the Review Focus cases 1 and 2.
- [ ] **Step 4: Commit** `Pop the notch for alerts and keep an amber glow until it is opened`.

### Task 5: Split, pull-in, hop, reduced motion

**Files:**
- Modify: `src/notch.css` (keyframes `split`, `pull`, `hop`, reduced-motion block), `src/notch.js` (start/stop Split from `vm.pod.status === 'working'` and `animate`; play `pull` 3 times on `needs`, `hop` once on `finished`)

- [ ] **Step 1: Implement** with `transform`/`opacity` only; Split runs as an animation with a 3 s cycle (light 540 ms, rest of the cycle still), removed when no session works. Reduced motion: Split = still `--week` line, no pull/hop/blink.
- [ ] **Step 2: Measure CPU** with `cpu.ps1` (30 s): idle rest, rest while working (Split), glow waiting. Record numbers in the ledger; idle must stay within 0.2–0.7 %, Split under 2 %.
- [ ] **Step 3: Live check** with Windows "Animation effects" off (reduced motion) and the switch off.
- [ ] **Step 4: Commit** `Animate the lip while Claude works, calls for you, or finishes`.

### Task 6: Docs, design passes, review

**Files:**
- Modify: `README.md` (behaviour section and acceptance checklist: rest, peek, open, Split, pull-in, hop, glow, pops, centre only, switch), `src-tauri/tauri.conf.json` + `Cargo.toml` version only if the owner asks for a release.

- [ ] **Step 1:** README update.
- [ ] **Step 2: Design passes** on the live notch: `ecc:make-interfaces-feel-better`, `impeccable` (polish/harden), `ecc:accessibility` + `design:accessibility-review` (owner runs Narrator: lip label, pop announcements), `design:design-critique`, `unslop-anything follow-up` with screenshots of every state (rest, peek, open, working, needs you, finished, prayer, stale, logged out, no Claude, full, taskbar). Target 24/24; fix what is below 4.
- [ ] **Step 3:** `taste-skill` `lint.mjs src/`, antislop Delivery Gate report.
- [ ] **Step 4:** Final whole-branch review (`superpowers:requesting-code-review` + `ecc:typescript-reviewer` for JS, `ecc:rust-reviewer` for Rust), fix pass, `cargo test` + `node --test tests/` green.
- [ ] **Step 5: Commit** docs; ask the owner to merge and push.
