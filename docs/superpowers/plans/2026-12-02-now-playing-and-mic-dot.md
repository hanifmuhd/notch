# Now playing and mic/camera dot Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Notch 1.12.0: a Now playing section (album picture, song, artist, ⏮ ⏯ ⏭, a draggable time bar) on the PC page, and an amber/green mic/camera dot beside the lip with a Settings switch.

**Architecture:** `media.rs` reads Windows' current media session (WinRT `GlobalSystemMediaTransportControlsSessionManager`) inside the existing `pc_stats` tick, so it only runs while the PC page is open; a `media_control` command presses the buttons. `capture.rs` runs one thread that sleeps in `RegNotifyChangeKeyValue` on the ConsentStore key, rescans on change, stores the result in `AppState` and re-emits the view (the weather pattern), so the lip and the PC page render from `vm.capture`.

**Tech Stack:** Rust (Tauri 2, `windows` 0.62), plain HTML/CSS/JS webview, `node --test` for JS.

**Spec:** `docs/superpowers/specs/2026-12-02-now-playing-and-mic-dot-design.md`; picture `docs/design/pc-page/pc-page.png`.

## Global Constraints

- No new crates. Add only `windows` features: `Media_Control`, `Foundation`, `Win32_System_Registry`.
- Branch `build/now-playing` off main. cargo runs on Windows via powershell.exe with `CARGO_TARGET_DIR=C:\Users\hanif\code\notch-target` (scratchpad `ct.sh` / docs/MAINTAINING.md); `node --test tests/lip.test.js` stays green.
- Commit with `git add -A src-tauri src tests docs` so main.rs and tests are never left out.
- Nothing polls while nobody looks: media only from the PC page's 2 s tick; mic/camera only on registry change.
- Dot colours: mic = the amber glow token, camera = the battery-bar green token (`src/tokens.css`). Dots never animate.
- Copy (exact): section heading "Now playing · {app}"; row "Microphone in use · {names}", "Camera in use · {names}", both → "Microphone and camera in use · {names}"; Settings label "Mic and camera dot", hint "On the notch and the PC page while an app uses them."
- UI tasks use the design skills per ~/own/CLAUDE.md (antislop during, unslop-anything review/treat/review, accessibility, browser check at panel size) and send the owner a PNG via SendUserFile.
- Never read Claude tokens or cookies (unchanged owner rule).

## Review Focus

1. Player closed or tab closed while the PC page is open → the section hides on the next tick; no stale title stays.
2. Browser tab with media but no metadata (empty title) → section hidden, not an empty row with buttons.
3. Long title or artist → one line each with ellipsis; the 340 px panel never widens.
4. Settings switch off → dots and the PC page row go at once (next emit); on again → current state shows without waiting for a registry change.
5. Taskbar mode, peek and open panel → no dots (only top mode at rest).
6. App with a length but no seeking (likely Spotify app) → bar shows and moves but cannot be dragged; ← → do nothing.

---

### Task 1: media.rs and the media commands

**Files:**
- Create: `src-tauri/src/media.rs`
- Modify: `src-tauri/Cargo.toml` (features), `src-tauri/src/pc.rs` (`PcView.media`), `src-tauri/src/main.rs` (`mod media`, `pc_stats`, new `media_control` in the handler list)

**Interfaces:**
- Produces: `#[derive(Serialize, Debug, Clone, PartialEq, Default)] pub struct MediaView { pub title: String, pub artist: String, pub app: String, pub art: Option<String>, pub playing: bool, pub can_prev: bool, pub can_toggle: bool, pub can_next: bool, pub pos_ms: Option<u64>, pub len_ms: Option<u64>, pub can_seek: bool }`
- `pub fn view(title: &str, base: MediaView) -> Option<MediaView>` (None when title is blank after trim; otherwise `base` with the trimmed title)
- `pub fn position_ms(pos_ms: u64, since_update_ms: u64, playing: bool, len_ms: u64) -> u64` (adds the elapsed time only while playing; capped at `len_ms`)
- `pub fn art_url(bytes: &[u8]) -> Option<String>` (`data:image/png;base64,…` or `data:image/jpeg;base64,…` by magic bytes; None when empty, unknown, or over 512 KB; base64 by hand, no crate)
- `pub fn app_name(aumid: &str, display: Option<String>) -> String`
- `pub fn now() -> Option<MediaView>` (Windows; `None` elsewhere), `pub fn control(action: &str) -> Result<(), String>`, `pub fn seek(ms: u64) -> Result<(), String>`
- `PcView` gains `pub media: Option<media::MediaView>`; commands `media_control(action: String) -> Result<(), String>` (JS: `invoke('media_control', { action: 'prev'|'toggle'|'next' })`) and `media_seek(ms: u64) -> Result<(), String>`.

- [ ] **Step 1: Write the failing tests** in `media.rs`:

```rust
#[test] fn blank_title_hides() { assert_eq!(view("  ", MediaView::default()), None); }
#[test] fn title_is_trimmed() { assert_eq!(view(" Lagu Rindu ", MediaView::default()).unwrap().title, "Lagu Rindu"); }
#[test] fn position_moves_only_while_playing() { assert_eq!(position_ms(60_000, 1_500, true, 225_000), 61_500); assert_eq!(position_ms(60_000, 1_500, false, 225_000), 60_000); assert_eq!(position_ms(224_000, 5_000, true, 225_000), 225_000); }
#[test] fn art_types() { assert!(art_url(&[0x89, b'P', b'N', b'G', 1]).unwrap().starts_with("data:image/png;base64,")); assert!(art_url(&[0xFF, 0xD8, 0xFF, 1]).unwrap().starts_with("data:image/jpeg;base64,")); assert_eq!(art_url(b"GIF89a"), None); assert_eq!(art_url(&vec![0xFF; 600_000]), None); }
#[test] fn art_base64() { assert_eq!(art_url(&[0xFF, 0xD8, 0xFF]).unwrap(), "data:image/jpeg;base64,/9j/"); }
#[test] fn display_name_wins() { assert_eq!(app_name("Chrome._crx_cinhimbnkkaeohfgghhklpknlkffjgod", Some("YouTube Music".into())), "YouTube Music"); }
#[test] fn exe_id_is_trimmed() { assert_eq!(app_name("Spotify.exe", None), "Spotify"); assert_eq!(app_name(r"C:\x\Foo.EXE", Some("".into())), "Foo"); }
#[test] fn unknown_action_errs() { assert!(control("stop").is_err()); }
```

- [ ] **Step 2: Run** `cargo test media` (Windows, via ct.sh). Expected: FAIL, module missing.
- [ ] **Step 3: Implement.** `app_name`: non-empty display name, else the id after the last `\`, `.exe` stripped case-insensitively. `now()`: `RequestAsync()?.get()?.GetCurrentSession()`, `TryGetMediaPropertiesAsync()?.get()?` (Title, Artist), `GetPlaybackInfo()?` (`PlaybackStatus == Playing`, `Controls()` IsPreviousEnabled / IsPlayPauseToggleEnabled / IsNextEnabled / IsPlaybackPositionEnabled), `GetTimelineProperties()?` (EndTime − StartTime as `len_ms`, `None` when ≤ 0; `pos_ms` via `position_ms` with `LastUpdatedTime` vs now); any error → None. Picture: `Thumbnail()?.OpenReadAsync()?.get()?` → `DataReader` bytes → `art_url`, cached in a `static Mutex<Option<(String, Option<String>)>>` keyed by app+title+artist so it is read once per song. `seek(ms)`: `TryChangePlaybackPositionAsync(ms * 10_000)` on the current session; `Err` when no session or the call returns false. Display name: `CoInitializeEx(MTA)` then `SHCreateItemFromParsingName("shell:AppsFolder\\{aumid}")` → `GetDisplayName(SIGDN_NORMALDISPLAY)`, cached by aumid in a `static Mutex<HashMap>`. `control()`: validate action first (`prev`→`TrySkipPreviousAsync`, `toggle`→`TryTogglePlayPauseAsync`, `next`→`TrySkipNextAsync`, else `Err("unknown action")`), then act on the current session. `pc_stats` sets `view.media = media::now();`. `media_control` is `#[tauri::command(async)]`.
- [ ] **Step 4: Run** `cargo test` — all pass, 0 warnings.
- [ ] **Step 5: Live check** (debug build, CDP `invoke('pc_stats')`): YouTube Music in a Chrome tab, the YouTube Music PWA, and the Spotify app (plus Spotify Web, Apple Music if installed) each return title/artist/picture and the right app name; `media_control` toggle pauses each; `media_seek(60000)` jumps to 1:00 where `can_seek`. Record per app: name, picture yes/no, length yes/no, seek yes/no.
- [ ] **Step 6: Commit** "Read and control Windows' current media session for the PC page".

### Task 2: Now playing on the PC page

**Files:**
- Modify: `src/index.html` (new first `pc__sec` `#pc-media` in the PC page), `src/notch.css`, `src/notch.js` (`renderPc`)

**Interfaces:**
- Consumes: `PcView.media`, commands `media_control`, `media_seek` (Task 1).

- [ ] **Step 1: Markup** per the picture approved with the owner: `<section class="pc__sec" id="pc-media" aria-labelledby="pc-media-k" hidden>` with `h2.pc__k#pc-media-k` ("Now playing · {app}"), a 56 px rounded picture `img#pc-media-art` (alt "", plain dark square when no `art`), title `b#pc-media-title`, artist `span#pc-media-artist`, a time row `span#pc-media-pos`, `<input type="range" id="pc-media-seek" step="5000" aria-label="Position">`, `span#pc-media-len` (hidden as a row when `len_ms` is null; `disabled` when `!can_seek`), and three `<button type="button">`s `#pc-prev` (aria-label "Previous"), `#pc-toggle` (aria-label "Pause"/"Play" by `playing`, icon pause/play, the filled white circle), `#pc-next` ("Next"); icons as `<symbol>`s in the existing sprite.
- [ ] **Step 2: renderPc** shows/hides `#pc-media` by `v.media`, fills text, sets `src` only when `art` changed, sets `disabled` from `can_*`; times as m:ss (h:mm:ss from an hour), `aria-valuetext` "1:23 of 3:45". While playing, a 1 s page timer moves the bar and time locally (cleared with the PC timer and when paused); each tick resyncs, except while the bar is being dragged (`input` shows the time under the thumb, `change` calls `invoke('media_seek', { ms })` then `tick`); title and artist one line each with ellipsis (`min-width:0` on the text column). Clicks call `invoke('media_control', {action}).then(tick)` so the page updates at once; `tick` must be reachable (lift it out of `syncPc`).
- [ ] **Step 3: Design pass**: antislop during, unslop-anything review → treat → review; focus ring visible, buttons ≥ 32 px hit area, disabled state readable, contrast AA. Long title check at 340 px (Review Focus 3); no picture, no length and no seek states.
- [ ] **Step 4: Verify in the real app** (CDP screenshot of the PC page playing and paused, plus a long title; drag the bar and use ← → in YouTube Music; CPU with music playing and the page open vs closed); `node --test tests/lip.test.js` green. SendUserFile the PNG to the owner.
- [ ] **Step 5: Commit** "Show now playing with the album picture, buttons and a draggable time bar on the PC page".

### Task 3: capture.rs, the setting and the view

**Files:**
- Create: `src-tauri/src/capture.rs`
- Modify: `src-tauri/src/settings.rs` (`capture_dot`, `or_on`, default true, tests), `src-tauri/src/app_state.rs` (field + setter + `vm.capture`), `src-tauri/src/view.rs` (`ViewModel.capture`), `src-tauri/src/main.rs` (`mod capture`, start the thread in setup next to `track_pc`)

**Interfaces:**
- Produces: `#[derive(Serialize, Debug, Clone, PartialEq, Default)] pub struct CaptureView { pub mic: bool, pub cam: bool, pub text: String }`
- `pub fn name_of(key: &str) -> String` — NonPackaged key `C:#Program Files#...#Teams.exe` → `"Teams"`; packaged `Microsoft.WindowsCamera_8wekyb3d8bbwe` → `"WindowsCamera"`.
- `pub fn in_use(entries: &[(String, u64)]) -> Vec<String>` — names (via `name_of`) whose stop time is 0, sorted, deduplicated.
- `pub fn view(mic: &[String], cam: &[String]) -> Option<CaptureView>` — None when both empty; `text` per the exact copy (names: mic's then cam's, deduplicated, joined ", ").
- `AppState::set_capture(&self, c: Option<CaptureView>) -> bool` (true when changed); `ViewModel.capture: Option<CaptureView>`, filled only when `settings.capture_dot`.
- `pub fn watch(on_change: impl Fn(Option<CaptureView>) + Send + 'static)` (spawns the thread; no-op off Windows).

- [ ] **Step 1: Write the failing tests:**

```rust
#[test] fn nonpackaged_name() { assert_eq!(name_of("C:#Program Files#Microsoft#Teams#Teams.exe"), "Teams"); }
#[test] fn packaged_name() { assert_eq!(name_of("Microsoft.WindowsCamera_8wekyb3d8bbwe"), "WindowsCamera"); }
#[test] fn only_running_apps() { assert_eq!(in_use(&[("a#Teams.exe".into(), 0), ("a#Discord.exe".into(), 1345), ("b#Teams.exe".into(), 0)]), vec!["Teams"]); }
#[test] fn texts() {
    assert_eq!(view(&[], &[]), None);
    assert_eq!(view(&["Teams".into()], &[]).unwrap().text, "Microphone in use · Teams");
    assert_eq!(view(&[], &["chrome".into()]).unwrap().text, "Camera in use · chrome");
    let both = view(&["Teams".into()], &["Teams".into(), "chrome".into()]).unwrap();
    assert!(both.mic && both.cam);
    assert_eq!(both.text, "Microphone and camera in use · Teams, chrome");
}
```

Settings: extend the existing round-trip test so `capture_dot` defaults true, saves false, and a file without the field loads true. View: a test in app_state/view that `vm.capture` is None with `capture_dot` false even when state holds one.

- [ ] **Step 2: Run** `cargo test capture settings` — FAIL.
- [ ] **Step 3: Implement.** Thread: open `HKCU\Software\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore` (KEY_READ | KEY_NOTIFY); loop { scan; call `on_change` with the view; `RegNotifyChangeKeyValue(key, true, REG_NOTIFY_CHANGE_NAME | REG_NOTIFY_CHANGE_LAST_SET, None, false)` (blocks) }. Scan = for `microphone` and `webcam`: each direct subkey except `NonPackaged`, plus each subkey of `NonPackaged`, read QWORD `LastUsedTimeStop` (missing → skip). If the key cannot be opened, log once and end the thread. In main: `capture::watch(move |c| if app.state::<AppState>().set_capture(c) { emit(&app, None); })`. Settings change already re-emits, which covers Review Focus 4.
- [ ] **Step 4: Run** `cargo test` — all pass, 0 warnings.
- [ ] **Step 5: Live check** (debug build): Voice Recorder or a Discord call → `vm.capture.mic` true with its name in the `usage-updated` log; Camera app → `cam`; closing them → None. Kill a mic app from Task Manager while recording and note whether Windows clears it (Review: stuck dot risk; report, don't fix).
- [ ] **Step 6: Commit** "Track which apps use the microphone or camera, with a Settings switch".

### Task 4: the dots, the PC page row and the switch

**Files:**
- Modify: `src/index.html` (`<span class="cap" id="cap" aria-hidden="true"><i class="cap__mic"></i><i class="cap__cam"></i></span>` inside `.notch`, outside `.pill`; PC page row `p.pc__cap#pc-cap` after weather), `src/notch.css`, `src/notch.js`, `src/settings.html` (checkbox `#s-capture-dot` + hint after Low battery), `src/settings.js`

**Interfaces:**
- Consumes: `vm.capture`, `vm.mode`, setting `capture_dot` (Task 3).

- [ ] **Step 1: Dots**: 6 px circles, 4 px apart, left edge 8 px right of the lip box, vertically centred on the lip; visible only when `vm.mode === 'top'`, `.notch.is-rest`, and the matching flag is set; `pointer-events: none` and not added to `reportHits` (Review Focus 5). No transition beyond opacity, none with reduced motion.
- [ ] **Step 2: PC page row**: a 8 px amber (mic) or green (cam only) dot + `vm.capture.text`; hidden when `vm.capture` is null. The lip's `aria-label` (pill) gains ", microphone in use" / ", camera in use" so screen readers hear it.
- [ ] **Step 3: Settings switch** wired like `#s-low-battery` (`save({ capture_dot })`).
- [ ] **Step 4: Design pass**: antislop during, unslop-anything review → treat → review; dot visible over a light and a dark app (picture's three cases), contrast of the row text AA.
- [ ] **Step 5: Verify in the real app**: CDP screenshots of lip with mic, cam, both, over light and dark; PC page row; Settings PC group; switch off removes both at once. SendUserFile the PNGs.
- [ ] **Step 6: Commit** "Show the mic and camera dot beside the lip and on the PC page".

### Task 5: docs, CPU and review

**Files:**
- Modify: `docs/GUIDE.md` (PC bullet, Settings "PC" list, Privacy: mic/camera read locally from Windows' privacy list, nothing sent; media from Windows' media controls), `docs/MAINTAINING.md` (acceptance steps 63-65: now playing in tab/PWA/app with buttons; dot mic/cam/both and switch; taskbar mode no dot)

- [ ] **Step 1: Docs** as above, in the existing style.
- [ ] **Step 2: CPU** (notch-qa `cpu.ps1`, debug and release): PC page closed and idle before/after this branch — unchanged (±0.1 %); PC page open with music playing — report the number.
- [ ] **Step 3: Whole-branch review** by one fresh reviewer on the most capable model; fix Important findings; `cargo test` + `node --test tests/lip.test.js` green.
- [ ] **Step 4: Commit** "Document now playing and the mic/camera dot", then ask the owner before merge, version bump to 1.12.0 and release.
