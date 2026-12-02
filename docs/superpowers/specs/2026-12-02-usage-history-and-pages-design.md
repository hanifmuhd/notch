# Usage history and panel pages: design

Status: draft for the owner's approval, 2026-12-02. Batch A of the feature list (Claude batch); this doc covers the first part: usage history and the page names it needs. The "back" alert, tokens per project and jump-to-session get their own short designs after this ships.

Picture: `docs/design/usage-history/options.png` (option A chosen; sample numbers).

## 1. Why

The owner wants to open the notch and see, at a glance:

- **Will I last until my week resets?** One sentence answers it.
- **Which days did I use the most?** One bar per day of the current week.

More features are coming (prayer extras, then Windows ones), so the open panel gets **pages** now, with the page names along the top, instead of growing taller.

## 2. Goals, non-goals, anti-goals

Goals
- A Usage page: small rings, the two limit lines, the sentence, and the 7-day bars.
- Page names at the top: Usage, Prayer, Sessions. Click a name or use ← → to switch.
- History survives restarts and costs nothing noticeable (CPU, disk).

Non-goals
- No history beyond the current week (last week is not kept or shown).
- No session (5-hour) history; only the week limit.
- No PC page yet (comes with batch C).

Anti-goals (a failure even if it works)
- Any new Claude call, login, token or cookie. History only saves what the notch already reads.
- Anything leaving the PC.
- A chart that lies: a day the PC was off must not look like a heavy day.
- Motion that runs on its own (the chart is still).

## 3. Constraints

- Owner rules: never read Claude tokens or cookies; low CPU (idle about 0.5% of a core); Windows only; local commits only, pushes and releases on request.
- Stack: Tauri 2, Rust backend, plain HTML/CSS/JS webview; no new dependencies.
- Visual world: existing tokens (`src/tokens.css`): black surface, cream ink, week blue `#9fb8ff`, amber alert, red full, Manrope. Panel stays 340 px wide.
- Design skills on build and before reporting: antislop (during), unslop-anything review, accessibility checks, real-webview screenshots.

## 4. Approaches (how history is kept)

1. **One number per day (chosen by the owner).** After each successful reading, save today's week % in a small file; bars are day-to-day differences; the sentence reuses the existing pace maths. Few hundred bytes; no measurable cost.
2. Every reading (every ~5 min). Allows a detailed line later, about 2,000 entries a week. The bars don't need it.
3. Rebuild from Claude Code's own logs. No new file, but they count tokens, not the week %, and they contain prompts. Rejected.

## 5. Design

### 5.1 Stored history (`src-tauri/src/history.rs`, file `history.json` next to `alerts.json`)

```json
{ "week_resets_at": "2026-12-08T01:00:00Z", "days": [ { "date": "2026-12-02", "week_pct": 49.0 } ] }
```

- `record(history, reading, now)`: called after every successful reading that has a week limit with a reset time. Stale or failed readings are not recorded.
  - If `week_resets_at` differs from the reading's week reset (by more than 10 minutes, to absorb Claude rounding the time), the week has reset: start a new history for the new week.
  - Otherwise set today's entry (local date) to the reading's `week_pct`; a later reading the same day overwrites it.
  - Keep at most 8 entries.
- Saved with the existing atomic write (`settings::write_atomic`); written only when the value changed. A missing or unreadable file starts empty (no error shown).

### 5.2 Bars (pure function, view)

- The week runs from `resets_at - 7 days` to `resets_at`, split at local midnight into 7 or 8 day slots (the first and last may be part-days); shown as 7 bars by merging a tiny first slot (under 2 hours) into the next one. *(Builder's call within this rule.)*
- A day's bar = its `week_pct` minus the previous **recorded** day's `week_pct` (minus 0 for the first day of the week). Never negative (clamp to 0).
- A past day with no entry: an **empty slot** (no bar, no number). The next recorded day's bar then holds those days' use too and is marked "includes days the PC was off" (shown in its tooltip and the chart's text label; drawn the same blue but with a short gap label "+off" under the day name).
- Today: drawn at reduced opacity (the day isn't over); label "Today".
- Days still to come: an empty dashed box.
- The largest finished-day bar carries its number above it (direct label). No other numbers on bars.
- Even pace line: dashed at 100 / 7 ≈ 14.3% per day, labelled "even pace 14%/day".
- Bar heights share one scale whose top is `max(largest bar, 20%)`, so a quiet week doesn't look dramatic.

### 5.3 The sentence

- Week not yet 12 hours old: "Your week has just started." (no projection yet)
- `runs_out_at` (existing, `pace.rs`) gives a time before the reset: amber, "At this pace the week runs out {Day} around {HH:MM}."
- Otherwise: "At this pace the week ends near {N}%. You'll last.", where N = used % ÷ elapsed share, rounded, capped at 99. N in week blue.
- Week full (100%): red, "Week used up. It resets {Day} {HH:MM}."
- No numbers (logged out, no Claude): the history block is hidden; the page shows today's notice as now.

### 5.4 Pages

- Names along the top of the open panel: **Usage**, **Prayer** (only when prayer times are on), **Sessions** (only when Task alerts are on or a session row exists). With one page, the names row is hidden.
- Current name in ink with a 2 px underline; others in the faint ink; each name is a button (`role="tab"` in a `role="tablist"`, `aria-selected`), Tab reaches the row, ← → move between pages, Enter/Space selects. Visible focus ring.
- The page under the names swaps without animation (the panel resizes with its existing spring).
- Which page opens:
  - opened by a prayer banner or the moon: **Prayer**;
  - opened while a session needs you or a finished row is new: **Sessions**;
  - otherwise the page used last (in memory, not saved; first open after start: Usage).
- Footer (updated time, settings, refresh) stays on every page.
- Taskbar mode: the same pages; the panel still opens upward.

### 5.5 Usage page layout (option A)

```
 Usage   Prayer   Sessions
 (rings 64px)  ● Session 68%      in 2h 35m
               ● Week    49%      Mon 09:00
 ───────────────────────────────────────────
 At this pace the week ends near 82%. You'll last.
 ▁ ▂ █ ▅ ▁ ▁ ⬚        (even pace dashed)
 Tue Wed Thu Fri Sat Today Mon
 Updated 00:14                          ⚙ ⟳
```

The big 136 px dial moves off the Usage page in favour of the 64 px rings (the closed notch and the peek keep their rings). "Runs out around" moves into the sentence.

### 5.6 Accessibility and text

- The chart is an `svg` with `role="img"` and an `aria-label` that reads every day: "Week used per day: Tuesday 6%, Wednesday 9%, …, today 2% so far".
- Bars have a hover/focus tooltip with the day, its %, and "includes days the PC was off" when true (hit area: the whole day column).
- Contrast: axis text uses `--ink-muted` (passes 4.5:1 on black); bars use week blue (passes 3:1).
- Copy follows the existing voice: plain, sentence case, no em dashes.

## 6. Testing

- Rust unit tests (`history.rs`): same-day overwrite; new week clears; week reset rounding within 10 minutes is not a new week; bars as day differences; missing day gives an empty slot and marks the next bar; negative difference clamps to 0; sentence for each case in 5.3; file round-trip and a corrupt file starting empty.
- JS: the page-choice rule (5.4) as a pure function in its own small file with a `node --test` file, like `lip.js`.
- Live: debug build over CDP with a seeded `history.json`; screenshots of Usage, Prayer, Sessions pages, keyboard switching, taskbar mode; CPU idle unchanged.

## 7. Left to the builder

- Exact spacing within the existing tokens; the tooltip's look (reuse the panel's text styles).
- How the 7/8 slots merge at the edges, within 5.2.
- Whether the page-names row lives in `index.html` statically or is built in JS.
