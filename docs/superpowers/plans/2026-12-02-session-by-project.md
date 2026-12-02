# Session by project Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans. Steps use checkbox (`- [ ]`) syntax.

**Goal:** "This session by project" on the Usage page from Claude Code's local logs.
**Architecture:** new `tokens.rs` (pure parsing and tally, plus an incremental file reader); `AppState` keeps a `Tally`; `refresh` scans after each reading; `ViewModel.projects`; a block in the Usage page.
**Spec:** `docs/superpowers/specs/2026-12-02-session-by-project-design.md`

## Global Constraints
- Numbers only kept; nothing sent; no new Claude command; no full re-read each refresh.
- Copy: heading "This session by project"; "Others".

## Review Focus
- Huge log files at start: first scan time and memory (stream lines, no whole-file string).
- A line written half-way when read: never counted twice or lost.
- WSL stopped with Start WSL off: no WSL access, Windows logs still counted.
- Claude's printed reset time drifting a minute: no tally reset.
- Same message logged on several lines: counted once.

### Task 1: tokens.rs
- [ ] Failing tests: `usage_line_is_parsed`, `other_lines_are_ignored`, `outside_window_not_counted`, `same_message_counted_once`, `partial_last_line_waits`, `shares_top_four_and_others`, `new_window_starts_over`.
- [ ] Implement `parse_line(&str) -> Option<Use { id, project, at, tokens }>`, `Tally { start, totals, seen, offsets }`, `Tally::scan_file(path, mtime)`, `Tally::shares() -> Vec<Share>`.
- [ ] `cargo test` green; commit.

### Task 2: wire + UI
- [ ] AppState tally, refresh scan (log dirs), `vm.projects`; Usage page block; README; live check; commit.
