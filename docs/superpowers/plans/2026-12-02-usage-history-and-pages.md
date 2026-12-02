# Usage history and panel pages Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Page names (Usage, Prayer, Sessions) in the open panel, and a Usage page with a week sentence and one bar per day of the current week.

**Architecture:** A new pure Rust module `history.rs` keeps one week % per local day in `history.json`, and turns it into a `HistoryView` (bars + sentence) that rides on the existing `ViewModel`. The webview groups the panel into pages, chooses the page with a pure `pages.js` (tested with `node --test`), and draws the chart as inline SVG.

**Tech Stack:** Tauri 2, Rust (chrono, serde), plain HTML/CSS/JS. No new dependencies.

**Spec:** `docs/superpowers/specs/2026-12-02-usage-history-and-pages-design.md`

## Global Constraints

- No new Claude call, login, token or cookie; history saves only readings the app already has.
- Nothing leaves the PC; `history.json` sits next to `alerts.json`.
- No motion that runs by itself; the chart is still. Idle CPU unchanged (about 0.5% of a core).
- Existing tokens only (`src/tokens.css`); panel width 340 px; copy in sentence case, no em dashes.
- Even pace = 100 / 7 per day, label "even pace 14%/day"; bar scale top = max(largest bar, 20).
- Sentence texts exactly: "Your week has just started." / "At this pace the week runs out {Day} around {HH:MM}." / "At this pace the week ends near {N}%. You'll last." / "Week used up. It resets {Day} {HH:MM}."
- A week reset within 10 minutes of the stored one is the same week; at most 8 day entries.
- Cargo runs on Windows through PowerShell (README); JS tests: `node --test tests/*.test.js`.

## Review Focus

- PC off for days: empty slots, and the next recorded bar holds the gap and says so ("+off"), never shown as a heavy day.
- Week reset arrives while the PC is on: the old week's bars vanish and today starts from the new week's % (not a negative bar).
- Claude's reset time jitters by a minute between readings: must not wipe the history.
- Clock or timezone change, or a reading with no week reset time (idle): no crash, no bogus bars (history block hidden).
- Only one page available (prayer off, task alerts off): no page-names row, the panel looks like one page.

---

### Task 1: history core (`history.rs`)

**Files:**
- Create: `src-tauri/src/history.rs` (module declared in `main.rs`)
- Test: in-file `#[cfg(test)] mod tests`

**Interfaces:**
- Consumes: `usage::Limit { used_pct: f64, resets_at: Option<DateTime<Utc>> }`, `pace::{elapsed_pct, runs_out_at, WEEK_WINDOW}`.
- Produces:
  - `#[derive(Serialize, Deserialize, Default, Clone, PartialEq, Debug)] pub struct History { pub week_resets_at: Option<DateTime<Utc>>, pub days: Vec<DayMark> }`
  - `pub struct DayMark { pub date: NaiveDate, pub week_pct: f64 }` (same derives)
  - `pub fn record(h: &mut History, week: &Limit, now: DateTime<Local>) -> bool` (true when changed)
  - `pub fn load(path: &Path) -> History`; `pub fn save(path: &Path, h: &History) -> io::Result<()>` (via `settings::write_atomic`)
  - `#[derive(Serialize, Clone, Debug, PartialEq)] pub struct DayBar { pub label: String, pub name: String, pub pct: Option<f64>, pub kind: &'static str /* "past" | "today" | "future" | "missing" */, pub with_off: bool }`
  - `#[derive(Serialize, Clone, Debug, PartialEq)] pub struct HistoryView { pub bars: Vec<DayBar>, pub peak: Option<usize>, pub top: f64, pub sentence: String, pub highlight: Option<String>, pub tone: &'static str /* "ok" | "alert" | "full" | "new" */ }`
  - `pub fn view(h: &History, week: &Limit, now: DateTime<Local>) -> Option<HistoryView>` (None when `week.resets_at` is None)

- [ ] **Step 1: Write the failing tests** (names and the assertion each pins):
  - `record_overwrites_today`: two readings same day 40 then 45 → one entry, 45.
  - `record_new_week_starts_over`: stored reset Mon 09:00, reading reset next Mon 09:00 → days = [today only], `week_resets_at` = new.
  - `record_reset_jitter_is_same_week`: stored 09:00:00, reading 09:04 → entries kept.
  - `record_keeps_eight`: 10 days of entries → 8 newest kept.
  - `bars_are_day_differences`: entries Tue 6, Wed 15, Thu 33 (today Thu) → pcs Some(6), Some(9), Some(18); Thu kind "today"; later days "future" with pct None.
  - `missing_day_is_empty_and_next_says_off`: entries Tue 6, Thu 30 → Wed kind "missing", Thu pct Some(24) `with_off` true.
  - `negative_difference_clamps_to_zero`: Tue 20, Wed 18 → Wed Some(0.0).
  - `peak_is_largest_finished_day`: today excluded from `peak`.
  - `top_is_at_least_twenty`: all bars ≤ 5 → `top` 20.0.
  - `sentence_new_week`: elapsed < 12 h → "Your week has just started.", tone "new".
  - `sentence_lasts`: 49% at 61% elapsed → "At this pace the week ends near 80%. You'll last." highlight Some("80%"), tone "ok" (N = round(49 / 0.61), capped at 99).
  - `sentence_runs_out`: when `runs_out_at` is Some → starts "At this pace the week runs out " and ends with local "around HH:MM.", tone "alert".
  - `sentence_full`: 100% → "Week used up. It resets {Day} {HH:MM}.", tone "full".
  - `no_reset_time_no_view`: `resets_at` None → `view` None.
  - `load_corrupt_file_is_empty` and `save_load_round_trip`.

- [ ] **Step 2: Run to see them fail.** Run (PowerShell, README): `cargo test history::` — Expected: compile error / FAIL (module missing).

- [ ] **Step 3: Implement.** Day slots: local dates from `(resets_at - 7d)` to `resets_at`; a first slot shorter than 2 h merges into the next; labels `%a` ("Tue"), today "Today", `name` `%A` ("Tuesday"). Day value = its entry minus the previous recorded entry in this week (0 before the first), clamped ≥ 0; a past day with no entry → "missing", and the next recorded day gets `with_off`.

- [ ] **Step 4: Run.** `cargo test history::` — Expected: all pass. Then `cargo test` — Expected: all pass.

- [ ] **Step 5: Commit** "Keep one week % per day and turn it into bars and a sentence".

### Task 2: wire history into the app

**Files:**
- Modify: `src-tauri/src/app_state.rs` (Inner gets `history: History`, `history_path: PathBuf` = `history.json` beside `alerts.json`; `finish_refresh` records on `Fetched::Reading` and saves when `record` returns true; `view()` sets `vm.history`)
- Modify: `src-tauri/src/view.rs` (ViewModel gets `pub history: Option<HistoryView>`, None in `build`)
- Test: `app_state.rs` tests

**Interfaces:**
- Consumes: Task 1's `History`, `record`, `load`, `save`, `view`.
- Produces: `vm.history` in the `usage-updated` payload (JSON: `{ bars: [{label,name,pct,kind,with_off}], peak, top, sentence, highlight, tone }`).

- [ ] **Step 1: Failing test** `reading_is_recorded_and_viewed`: `finish_refresh(Fetched::Reading(r))` with week 40% and a reset → `view().history` is Some with today's bar Some(40.0) kind "today", and `history.json` exists in the state's folder.
- [ ] **Step 2: Failing test** `failed_fetch_records_nothing`: `Fetched::Failed` after nothing → `history.json` absent, `view().history` None.
- [ ] **Step 3: Run** `cargo test app_state::` — Expected: FAIL.
- [ ] **Step 4: Implement** as in Files.
- [ ] **Step 5: Run** `cargo test` — Expected: all pass. **Commit** "Record the week % on each reading and send the history to the notch".

### Task 3: pages

**Files:**
- Create: `src/pages.js` (loaded before `notch.js`, exports for node like `lip.js`), `tests/pages.test.js`
- Modify: `src/index.html` (a `role="tablist"` row of three `role="tab"` buttons above the views; the usage view's sections split into `data-page="usage" | "prayer" | "sessions"` containers), `src/notch.js`, `src/notch.css`

**Interfaces:**
- Produces:
  - `pagesOf(vm, tasksOn) -> string[]`: always `'usage'`; `'prayer'` when `vm.prayer`; `'sessions'` when `tasksOn === true` or `vm.sessions.length > 0`.
  - `pageFor({ pages, reason, last }) -> string`: `reason` `'prayer'` → `'prayer'` if present; `'needs'` → `'sessions'` if present; else `last` if present; else `'usage'`.

- [ ] **Step 1: Failing tests** in `tests/pages.test.js`: `pages_usage_only` (no prayer, tasks off, no rows → ['usage']); `pages_all` (→ ['usage','prayer','sessions']); `open_on_prayer_for_banner`; `open_on_sessions_when_needed`; `open_last_page`; `fallback_to_usage_when_last_gone` (last 'prayer', pages ['usage'] → 'usage').
- [ ] **Step 2: Run** `node --test tests/pages.test.js` — Expected: FAIL (module missing).
- [ ] **Step 3: Implement** `pages.js`; in `notch.js`: render the tabs from `pagesOf` (row hidden when one page), show only the current page's container, ← → and click switch, `aria-selected`, roving `tabindex`; `setOpen(true)` picks the page with `pageFor` (reason 'prayer' when a prayer flash or the moon is showing, 'needs' when `vm.needs > 0` or a new finished row); `last` remembered in memory; `fitPanel()` after a switch. CSS: names 12.5 px/600, current `--ink` with inset 2 px underline, others `--ink-faint`, visible `:focus-visible` ring.
- [ ] **Step 4: Run** `node --test tests/*.test.js` — Expected: pass. **Commit** "Split the open panel into Usage, Prayer and Sessions pages".

### Task 4: Usage page and chart

**Files:**
- Modify: `src/index.html`, `src/notch.js`, `src/notch.css`

**Interfaces:**
- Consumes: Task 2's `vm.history`, Task 3's page containers, the existing ring builder `ring(vm, size)` and the lines.

- [ ] **Step 1: Build** the Usage page: 64 px rings beside the two lines (the 136 px dial leaves the Usage page; the "Runs out around" line is dropped there because the sentence says it), then the history block (`hidden` when `vm.history` is null): sentence (`tone` → class: ok = ink with the highlight in `--week`, alert = `--alert`, full = `--danger`, new = `--ink-muted`), then the SVG built by `renderHistory(h)`:
  - 7 columns across 296 px, bars 28 px wide with 4 px rounded tops, height `pct / top` of 56 px, baseline y 96;
  - today at 55% fill opacity; "future" a dashed 28×18 box; "missing" nothing; `with_off` adds "+off" under the day name;
  - even-pace dashed line at `(100/7)/top`, label "even pace 14%/day" right-aligned;
  - the `peak` bar's % above it; day names below (today in `--ink`);
  - `aria-label` "Week used per day: Tuesday 6%, …, today 2% so far" (missing days "no reading");
  - each column a focusable hit area with a `title`/tooltip: "{name}: {pct}%" plus " (includes days the PC was off)".
- [ ] **Step 2: Verify live** (debug build, CDP, owner's settings backed up and restored): seed `history.json` with the Review Focus cases (gap day, new week), screenshot the Usage page, check `aria-label` text, keyboard ← → between pages, taskbar mode. Expected: matches option A in `docs/design/usage-history/options.png`.
- [ ] **Step 3: Run** `node --test tests/*.test.js` and `cargo test` — Expected: pass. **Commit** "Show the week's days on the Usage page".

### Task 5: docs, polish, final checks

**Files:**
- Modify: `README.md` (Using it: pages and the Usage page; Privacy: `history.json` holds one % per day of the current week; acceptance steps for pages and history)

- [ ] **Step 1:** README text. 
- [ ] **Step 2:** unslop-anything review of the Usage page screenshots + antislop gate; fix findings.
- [ ] **Step 3:** CPU idle and with the panel open (`cpu.ps1`), compare to 0.5% idle.
- [ ] **Step 4:** Full suites green; **Commit** "Describe pages and usage history".
