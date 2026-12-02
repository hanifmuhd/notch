# Music page Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Move Now playing from the PC page to its own always-present Music page.

**Architecture:** `pagesOf` gains `'music'`; a `media_now` command replaces the media field of `pc_stats`; the page script polls `media_now` only while Music is open.

**Tech Stack:** Rust (Tauri 2), plain HTML/CSS/JS, `node --test`.

**Spec:** `docs/superpowers/specs/2026-12-02-music-page-design.md`

## Global Constraints
- Branch `build/now-playing` (same release, 1.12.0). Commit with `git add -A src-tauri src tests docs`.
- Copy (exact): tab "Music"; empty state "Nothing playing. Music from Spotify, Apple Music or YouTube Music shows here, from the app or from Chrome or Edge."
- No music check while the Music page is closed.
- UI checked with antislop (during), unslop-anything, a browser capture sent to the owner.

## Review Focus
1. Switching Music → PC → Music: the bar timer stops on PC and the song shows again at once on return.
2. Panel height follows the empty state and the player section (no clipped or empty space).
3. ← → on the time bar still jump; elsewhere they switch pages including Music.

---

### Task 1: Music page

**Files:** Modify `src/pages.js`, `tests/pages.test.js`, `src/index.html`, `src/notch.css`, `src/notch.js`, `src-tauri/src/media.rs` (none), `src-tauri/src/pc.rs`, `src-tauri/src/main.rs`, `docs/GUIDE.md`, `docs/MAINTAINING.md`.

**Interfaces:**
- `pagesOf(vm, tasksOn)` → `[..., 'music', 'pc']`.
- Command `media_now() -> Option<media::MediaView>` (async); `PcView` loses `media`.

- [ ] **Step 1: Failing tests** in `tests/pages.test.js`: `pagesOf(vm(), false)` deep-equals `['usage', 'music', 'pc']`; with prayer + tasks `['usage', 'prayer', 'sessions', 'music', 'pc']`; with a session row `['usage', 'sessions', 'music', 'pc']`; `pageFor({ pages: ['usage','music','pc'], reason: null, last: 'music' })` is `'music'`.
- [ ] **Step 2: Run** `node --test tests/*.test.js` — Expected: FAIL on the three pagesOf cases.
- [ ] **Step 3: Implement** pagesOf; tab `#tab-music` + `#page-music` (holding `#pc-media` and `p#music-none`); Rust `media_now`, `pc_stats` without media; page script `musicTick`/`syncMusic` mirroring `pcTick`/`syncPc`, `renderPc` no longer renders media, `keepFocus` falls back to `#tab-music`.
- [ ] **Step 4: Run** JS tests and `cargo test` — Expected: all pass, 0 warnings.
- [ ] **Step 5: Verify in the real app** (CDP): Music page with a fake player and empty; PC page without music; Review Focus 1-3; screenshot to owner; docs (GUIDE pages list and Music bullet, MAINTAINING step 63 says Music page).
- [ ] **Step 6: Commit** "Give now playing its own Music page".
