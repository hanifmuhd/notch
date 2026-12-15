# Lyrics at the notch Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Two timed lyric lines float under the resting notch while a song plays, never catching the pointer, from Noctis's Local API when Noctis plays and from LRCLIB for every other player.

**Architecture:** A new Rust module `lyrics.rs` (LRC parsing, LRCLIB lookup through curl, on-disk cache) and `noctis.rs` (plain HTTP to Noctis on 127.0.0.1). `media.rs` gets the play position back (Windows timeline, Linux MPRIS). One command `lyrics_now` answers the page every 2 s with the song, its position and a lines id; `lyrics_lines` gives the lines once per song (same pattern as `art_id`/`media_art`). The page picks the line from a local clock (`src/lyrics.js`, pure) and draws it in a `#lyrics` element that is never put in the hit rectangles, so clicks pass through.

**Tech Stack:** Rust (Tauri 2, windows 0.62 WinRT, zbus on Linux), plain JS, CSS, node:test.

**Spec:** `docs/superpowers/specs/2026-12-15-lyrics-at-the-notch-design.md`

## Global Constraints

- Branch `feature/lyrics` from `main` (52db570). Windows and Linux; nothing for the Mac branch.
- Settings: `lyrics_on: bool` default `false`; `lyrics_bg: u8` default `40`, clamped to 0..=90 and rounded to a step of 5.
- Settings copy, verbatim: group "Lyrics" (between PC and About); checkbox "Show lyrics at the notch"; slider "Background" with value "NN%"; hint "Lyrics come from Noctis when it plays, otherwise from LRCLIB, which gets the song's title and artist. The words never catch the pointer."
- Look: current line 14 px bold `--ink`; next line 12 px, cream at 80%; text shadow `0 1px 2px #000c, 0 0 10px #0009`; box `rgb(0 0 0 / bg%)`, radius 12 px, padding 5px 14px 6px; centred under the lip; "…" for long lines; max width 440 px. Mock: `docs/design/lyrics/floating.html`.
- Shown only when: lyrics on, notch at the top (`mode === 'top'`), panel closed, a song playing, timed lines found. Under the peek (moved down by the peek height) while the notch peeks or "Always show usage" is on.
- Network: only `https://lrclib.net/api/get` and `/api/search` with title, artist, album, duration; Noctis only on `127.0.0.1`. `-A ClaudeNotch` like the other curl calls.
- Cache: `lyrics-cache.json` in the app config folder, 400 songs max (oldest out), "none found" retried after 24 h.
- Reduced motion: no fade on line change.

## Review Focus

1. Noctis discovery file says `running: true` after a crash: connect is refused; must fall back to Windows/LRCLIB within ~300 ms, not stall the tick (Task 3 test `noctis_refused_is_none_fast`).
2. A title with `&`, `#`, quotes or non-ASCII (Malay, Japanese) must reach LRCLIB intact (Task 2 test `lrclib_args_encode_title`, uses `--data-urlencode`).
3. LRC with several stamps on one line (`[00:12.00][01:30.00]chorus`), offsets, metadata tags and blank lines (Task 2 `parse_lrc_*` tests).
4. Song changes while paused, or the same song replays: the local clock must reset on song change and stop while paused (Task 5 `clock_*` tests).
5. Seek forward/back on a trusted player: position follows the next 2 s reading, line goes back too (Task 5 `line_at_handles_seek_back`).

---

### Task 1: Live check of the data sources (no code kept)

**Files:** none committed (scratch scripts in the session scratchpad).

- [ ] **Step 1:** On the owner's Windows PC, with a song playing in each of: Spotify app, YouTube Music tab, Apple Music web app, Noctis, run a PowerShell probe that prints `GetTimelineProperties()` (StartTime, EndTime, Position, LastUpdatedTime) for the current session twice 5 s apart. Expected: Spotify and YT Music position grows ~5 s; Apple Music web frozen or no EndTime; note whether Noctis appears as a Windows media session at all.
- [ ] **Step 2:** With Noctis Local API on, read `%APPDATA%\Noctis\local-api.json` and call `GET http://127.0.0.1:<port>/api/v1/now-playing` and `/api/v1/lyrics/current` with `Authorization: Bearer <token>`. Expected: `positionMs`, `durationMs`, `state`, and `lines[].startMs/text`. Record any field that differs from Task 3's interface and fix Task 3 before building it.
- [ ] **Step 3:** `curl -s -G -A ClaudeNotch --data-urlencode "track_name=<a song>" --data-urlencode "artist_name=<artist>" https://lrclib.net/api/get`. Expected: JSON with `syncedLyrics`.
- [ ] **Step 4:** Report results to the owner in two lines; stop if Spotify/YT Music have no usable timeline (spec timing assumption broken).

### Task 2: LRC parsing, LRCLIB lookup and cache (`lyrics.rs`)

**Files:**
- Create: `src-tauri/src/lyrics.rs` (module registered in `main.rs`)

**Interfaces:**
- Consumes: `crate::source::{Runner, CURL}`; `crate::settings::write_atomic`.
- Produces:
  - `#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)] pub struct Line { pub ms: u64, pub text: String }`
  - `pub fn parse_lrc(lrc: &str) -> Vec<Line>` — sorted by `ms`, blank-text lines kept as `""` (they mark instrumental gaps), metadata tags (`[ar:…]`, `[offset:…]` applied, others skipped).
  - `pub struct Song<'a> { pub title: &'a str, pub artist: &'a str, pub album: &'a str, pub len_ms: Option<u64> }`
  - `pub fn song_key(s: &Song) -> String` — lowercase trimmed `title\nartist\n<len in whole seconds or "">`.
  - `pub fn lrclib(runner: &dyn Runner, s: &Song) -> Option<Vec<Line>>` — `/api/get` first when `len_ms` is known, else or on miss `/api/search`, first result with non-empty `syncedLyrics`; `None` when nothing timed.
  - `pub struct Cache` with `pub fn load(path: &Path) -> Cache`, `pub fn get(&self, key: &str, now_s: i64) -> Option<Option<Vec<Line>>>` (outer None = not cached or a "none" older than 24 h), `pub fn put(&mut self, key: String, lines: Option<Vec<Line>>, now_s: i64)` (drops oldest past 400), `pub fn save(&self, path: &Path) -> io::Result<()>`.

- [ ] **Step 1: Write the failing tests** in `lyrics.rs` `mod tests`:
  - `parse_lrc_basic`: `"[00:01.50]a\n[00:03.00]b"` → `[Line{1500,"a"}, Line{3000,"b"}]`.
  - `parse_lrc_multi_stamp`: `"[00:12.00][01:30.00]chorus\n[00:20.00]v"` → ms 12000 chorus, 20000 v, 90000 chorus.
  - `parse_lrc_offset_and_tags`: `"[ar:X]\n[offset:500]\n[00:01.00]a"` → `[Line{500,"a"}]` (positive offset = earlier, LRC rule); `"[00:01.00]\n[00:02.00]b"` keeps `Line{1000,""}`.
  - `parse_lrc_three_digit_fraction`: `"[00:01.234]a"` → 1234.
  - `lrclib_args_encode_title`: fake runner records args; `Song{title:"Rock & Roll #1", artist:"Siti Nurhaliza", album:"", len_ms:Some(201_400)}` → first call args contain `-G`, `--data-urlencode`, `track_name=Rock & Roll #1`, `artist_name=Siti Nurhaliza`, `duration=201`, URL `https://lrclib.net/api/get`, `-A ClaudeNotch`; no `album_name` arg when album is empty.
  - `lrclib_falls_back_to_search`: get returns `{"syncedLyrics":null}`, search returns `[{"syncedLyrics":null},{"syncedLyrics":"[00:01.00]x"}]` → `Some([Line{1000,"x"}])`; second call URL `https://lrclib.net/api/search`.
  - `lrclib_without_length_searches_only`: `len_ms: None` → one call, to `/api/search`.
  - `cache_keeps_400_and_retries_none`: put 401 keys → first key gone; `put(k, None, 0)` then `get(k, 3600)` is `Some(None)`, `get(k, 86_401)` is `None`; save then load round-trips.
- [ ] **Step 2:** `cargo test lyrics` (Windows via powershell.exe on the `\\wsl.localhost` path, see MAINTAINING). Expected: FAIL, module/functions missing.
- [ ] **Step 3: Implement** the interface above. curl args: `-s -f -m 10 -A ClaudeNotch -G --data-urlencode track_name=… --data-urlencode artist_name=… [--data-urlencode album_name=…] [--data-urlencode duration=<secs>] <url>`; timeout 12 s. Cache file JSON: `{ "<key>": { "at": <unix s>, "lines": [..] | null } }`, insertion order by `at`.
- [ ] **Step 4:** `cargo test lyrics` → PASS.
- [ ] **Step 5:** Commit `Look up timed lyrics on LRCLIB and keep them per song`.

### Task 3: Noctis Local API client (`noctis.rs`)

**Files:**
- Create: `src-tauri/src/noctis.rs`

**Interfaces:**
- Consumes: `crate::lyrics::Line`.
- Produces:
  - `pub struct Api { pub port: u16, pub token: String }`
  - `pub fn discovery_path() -> Option<PathBuf>` — `%APPDATA%\Noctis\local-api.json` on Windows; `$XDG_CONFIG_HOME/Noctis` or `~/.config/Noctis` on Linux; `NOCTIS_DATA_DIR` overrides.
  - `pub fn read_api(json: &str) -> Option<Api>` — needs `running: true`, a `port`, a 64-hex `token`.
  - `pub struct NoctisNow { pub track_id: String, pub title: String, pub artist: String, pub playing: bool, pub pos_ms: u64, pub len_ms: Option<u64> }`
  - `pub fn get(api: &Api, path: &str) -> Option<String>` — `std::net::TcpStream::connect_timeout` to `127.0.0.1:port`, 300 ms connect, 1 s read; sends `GET /api/v1{path} HTTP/1.1`, `Host: 127.0.0.1`, `Authorization: Bearer <token>`, `Connection: close`; returns the body only on status 200; reads at most 1 MB.
  - `pub fn parse_now(body: &str) -> Option<NoctisNow>` — None when `track` is null; artist = `artists` joined ", ".
  - `pub fn parse_lyrics(body: &str) -> Option<Vec<Line>>` — Some only when `available && synced`, lines with non-null `startMs`.
  - `pub fn now() -> Option<(NoctisNow, Option<Vec<Line>>)>` — reads discovery, `/now-playing`; lyrics fetched by the caller only when the track id changed (keep last `(track_id, lines)` in a `Mutex` here; a track with `available:false` is asked again each tick for its first 10 s, since lyrics can arrive late).

- [ ] **Step 1: Write the failing tests:**
  - `read_api_needs_running_port_token` (running false → None; bad token length → None; good → port 9421).
  - `parse_now_playing` from a fixture with `state:"playing"`, `positionMs: 61500`, `durationMs: 225000`, `artists:["A","B"]` → playing true, pos 61500, artist "A, B"; `track: null` → None.
  - `parse_lyrics_synced_only` (synced false → None; two lines → 2 Lines; a line with `startMs:null` skipped).
  - `get_reads_body_from_local_server`: spawn `TcpListener` on 127.0.0.1:0 that checks the request has `Authorization: Bearer t…` and `Host: 127.0.0.1`, answers `HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\n{}` → `Some("{}")`; a 401 answer → None.
  - `noctis_refused_is_none_fast`: port from a bound-then-dropped listener → `get` returns None in < 500 ms.
- [ ] **Step 2:** `cargo test noctis` → FAIL.
- [ ] **Step 3: Implement.** Parse the status line and `Content-Length` if present, else read to close; ignore chunked (Noctis says it never sends it; treat as failure).
- [ ] **Step 4:** `cargo test noctis` → PASS.
- [ ] **Step 5:** Commit `Read the playing song and its lyrics from Noctis's Local API`.

### Task 4: Play position and album from the player (`media.rs`)

**Files:**
- Modify: `src-tauri/src/media.rs`

**Interfaces:**
- Produces: `MediaView` gains `pub album: String`, `pub pos_ms: Option<u64>`, `pub len_ms: Option<u64>` (None when the timeline is not trusted or absent). Restore from git `b595444^`: `pub fn position_ms(pos_ms: u64, since_update_ms: u64, playing: bool, len_ms: u64) -> u64` and `pub fn timeline_trusted(aumid: &str, app: &str) -> bool` with their tests (`position_moves_only_while_playing`, the `timeline_trusted` asserts).

- [ ] **Step 1:** Restore the two tests from `git show b595444^:src-tauri/src/media.rs`, plus `linux_position_from_micros` (MPRIS µs → ms: `position_ms(61_500_000/1000, …)`, length from `mpris:length` µs).
- [ ] **Step 2:** `cargo test media` → FAIL.
- [ ] **Step 3:** Restore the functions; Windows `now()` fills `album` (`AlbumTitle`), `pos_ms`/`len_ms` from `GetTimelineProperties` exactly as the removed code did (Position − StartTime, plus time since `LastUpdatedTime` while playing, capped at length); Linux `now()` reads `Position` (i64 µs) and `mpris:length` (i64/u64 µs) and `xesam:album`. The Music page ignores the new fields.
- [ ] **Step 4:** `cargo test media` → PASS on Windows; build on Linux in Docker at Task 8.
- [ ] **Step 5:** Commit `Read the play position again, for lyrics`.

### Task 5: `lyrics_now` command and the page's clock (`main.rs`, `src/lyrics.js`)

**Files:**
- Modify: `src-tauri/src/main.rs`, `src-tauri/src/settings.rs`
- Create: `src/lyrics.js`, `tests/lyrics.test.js`

**Interfaces:**
- Consumes: Tasks 2–4.
- Produces (Rust):
  - Settings fields `lyrics_on`, `lyrics_bg` (Global Constraints), with `clamp` rounding `lyrics_bg` to step 5 and capping at 90; tests `lyrics_settings_default_off_40` and `lyrics_bg_clamped` (95→90, 42→40, 43→45).
  - `#[derive(Serialize)] pub struct LyricsNow { pub song: String, pub playing: bool, pub pos_ms: Option<u64>, pub lines_id: u32 }` — `song` = `song_key`; `lines_id` 0 = no timed lyrics (yet).
  - `#[tauri::command(async)] fn lyrics_now(app) -> Option<LyricsNow>` — None when `lyrics_on` is false or nothing plays. Order: `noctis::now()` when it says playing (its lines, `pos_ms` Some); else `media::now()` → cache → `lyrics::lrclib` on miss (saved to cache). Ids bump when the song's lines change, as `art_id` does.
  - `#[tauri::command(async)] fn lyrics_lines() -> Vec<lyrics::Line>` — the lines for the current `lines_id`.
- Produces (JS, `src/lyrics.js`, CommonJS export like `pages.js`):
  - `lineAt(lines, ms) -> number` — index of the last line with `ms <= ms`, −1 before the first.
  - `clockNext(prev, answer, nowMs) -> { song, base, at, playing }` — new song or `pos_ms` given: `base = pos_ms ?? 0` on a new song, `pos_ms` when given; same song without `pos_ms`: keeps counting from `prev` (while playing), frozen while paused.
  - `clockMs(clock, nowMs) -> number` — `base + (playing ? nowMs - at : 0)`.

- [ ] **Step 1: Write the failing tests** — Rust settings tests above; JS `tests/lyrics.test.js`:
  - `line_at_basic` (`[{ms:1000},{ms:3000}]`: 500→−1, 1000→0, 2999→0, 3000→1, 99999→1).
  - `line_at_handles_seek_back` (clock from pos 60000 then answer pos 10000 → `lineAt` drops back).
  - `clock_counts_from_song_start_without_position` (new song, no pos, at t=0; `clockMs` at t=5000 → 5000).
  - `clock_freezes_while_paused` and `clock_resets_on_new_song`.
- [ ] **Step 2:** `cargo test settings` and `node --test tests/*.test.js` → FAIL.
- [ ] **Step 3: Implement**; register both commands in the `invoke_handler` list.
- [ ] **Step 4:** Both test runs → PASS (Windows Rust suite total, JS suite total).
- [ ] **Step 5:** Commit `Tell the notch which lyric line is playing`.

### Task 6: Floating lines on the notch (`index.html`, `notch.css`, `notch.js`)

**Files:**
- Modify: `src/index.html` (`<script src="lyrics.js" defer>` before `notch.js`; `<div class="lyrics" id="lyrics" aria-hidden="true" hidden><b></b><span></span></div>` beside `#glow`), `src/notch.css`, `src/notch.js`

**Interfaces:**
- Consumes: `lyrics_now`, `lyrics_lines`, `lineAt`, `clockNext`, `clockMs`; settings `lyrics_on`, `lyrics_bg` via `followSettings`.

- [ ] **Step 1:** CSS from Global Constraints: `.lyrics { position:absolute; top:16px; left:50%; transform:translateX(-50%); pointer-events:none; max-width:440px; background: rgb(0 0 0 / var(--lyrics-bg, .4)); … }`; `.notch.is-peek ~ .lyrics, .lyrics.is-low { top: 48px }` (32 px peek + 16 px); fade 200 ms on `opacity` only, none under `prefers-reduced-motion`.
- [ ] **Step 2:** JS: a `lyricsTimer` in `syncAsks()` runs `asker('lyrics_now', …)` every 2 s while `lyricsOn && shown && !isOpen && mode==='top'`; on `lines_id` change call `lyrics_lines`; schedule a `setTimeout` to the next line's `ms` (min 50 ms) to swap text; hide when answer is null, not playing, `lines_id === 0`, the current line is −1, or the panel opens. Never add `#lyrics` to `sendHits` rects. Set `--lyrics-bg` from `lyrics_bg / 100`.
- [ ] **Step 3:** Debug build on Windows, play a Spotify song: lines appear and change on time; hover over the words → the app below gets the hover/click (open a link under the words); hover the lip → peek opens and lines move below; open panel → lines hide; pause → hide; F11 full screen → hidden with the notch. Screenshot each for the owner.
- [ ] **Step 4:** Commit `Float the playing lyric lines under the notch`.

### Task 7: Settings > Lyrics group (`settings.html`, `settings.js`)

**Files:**
- Modify: `src/settings.html`, `src/settings.js`

- [ ] **Step 1:** Add nav button `data-group="lyrics"` between PC and About, section `#g-lyrics` with checkbox `#s-lyrics`, range `#s-lyrics-bg` (min 0, max 90, step 5) with `<output>`, and the hint, copy verbatim from Global Constraints; reuse the `.check`, `.setting`, `.range`, `.setting__hint` classes as the Alert levels group does.
- [ ] **Step 2:** `settings.js`: fill from `settings.lyrics_on`, `settings.lyrics_bg`; `save({ lyrics_on })` on change; slider updates the output on `input` and saves on `change`.
- [ ] **Step 3:** Run Settings, toggle and drag: the notch follows live (`settings-changed`), value survives restart. Keyboard: Tab reaches both, arrows move the slider, focus ring visible.
- [ ] **Step 4:** Commit `Add the Lyrics settings: on/off and background strength`.

### Task 8: Docs, Linux build, reviews

**Files:**
- Modify: `README.md` (privacy/network part: lrclib.net gets title, artist, album, length when Lyrics is on; Noctis read on 127.0.0.1 only), `docs/MAINTAINING.md` (acceptance steps: the Task 6 Step 3 list, plus Noctis and Apple Music web).

- [ ] **Step 1:** Write the docs lines.
- [ ] **Step 2:** Linux: Docker ubuntu:24.04 build of the branch (`cargo test`, `cargo tauri build --bundles deb`), per the memory note "Linux build without a VM". Expected: all Linux tests pass.
- [ ] **Step 3:** Code review (`superpowers:requesting-code-review`, `ecc:rust-reviewer`), `security-audit` focused on the new curl args, the Noctis token handling and the cache file; unslop-anything review of the floating lines and Settings group; fix findings.
- [ ] **Step 4:** Commit `Document lyrics: data sent, acceptance steps`. Merge and release are separate owner decisions.
