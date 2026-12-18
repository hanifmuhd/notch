# Beat Glow and Prayer Ducking Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** On Windows, the notch's glow follows the bass of the music playing (Settings > Lyrics, "Glow with the beat", off by default), and other apps drop to 20% volume while a prayer alert sound plays (Settings > Prayer, "Lower other sound during the alert", on by default).

**Architecture:** Two new Rust modules, each split into a pure, unit-tested part and a thin Windows part: `beat.rs` (a bass meter plus a WASAPI loopback thread that emits `beat` events) and `duck.rs` (restore rules plus per-app session volumes through `IAudioSessionManager2`). The page decides when to listen (setting on, panel closed, music playing) and when to duck (a prayer-time sound starts or stops); Rust does the audio.

**Tech Stack:** Rust (`windows` 0.62 crate, Tauri 2 commands and events), plain JS in `src/notch.js` and `src/settings.js`, CSS in `src/notch.css`, `node --test` for JS.

**Spec:** `docs/superpowers/specs/2026-12-18-beat-glow-and-prayer-ducking-design.md`

## Global Constraints

- Windows only. On Linux and the Mac both setting rows are hidden and both commands are no-ops returning `Ok`.
- `beat_glow` defaults to off; `prayer_duck` defaults to on (unreadable value falls back to on, like `capture_dot`).
- Loopback of the default render device only: never the microphone. No sound is stored or sent anywhere.
- Capture runs only while: `beat_glow` on, panel closed, Notch shown, music playing, reduced motion off.
- Other apps drop to 20% of their own volume over 0.3 s; they come back over 1 s when the alert sound ends. The main Windows volume is never touched; Notch's own processes (itself and its WebView2 children) are never lowered.
- Restore only a volume still at the value Notch set; restore on Quit; restore after 15 minutes at the latest.
- Nothing happens when the prayer sound is Off.
- Any other glow (Claude needs you, prayer) wins over the beat glow.
- Cost bar: with music playing and the beat glow on, Notch plus its `msedgewebview2` processes stay at or under 5% of one core more than with it off; otherwise stop and bring the numbers to the owner.
- Text no smaller than 11px. Copy in plain words, no em dashes.
- Windows cargo runs through `sh .superpowers/sdd/2026-12-15-lyrics-at-the-notch/cargo.sh test`.

## Review Focus

1. The alert sound never fires `ended` (file fails, page reloads, Notch crashes or is killed): volumes must not stay at 20% forever. Owned by Task 4 (15-minute cap, restore on Quit, restore when playback fails).
2. Notch's own azan lowered with everything else, because WebView2 plays it from a child process: the owner would hear the alert at 20%. Owned by Task 4 (`own_tree`).
3. Headphones plugged in or the default device changed while listening: the capture thread must end quietly and the next 2 s tick start it again on the new device. Owned by Task 2 (start is idempotent and a dead thread can be restarted).
4. Music paused or the panel opened while the glow is mid-swell: the glow must fade to nothing, not freeze at its last level. Owned by Task 3 (`--beat` reset to 0 when listening stops).
5. The owner changes Spotify's volume while it is lowered: Notch must not snap it back to the old level. Owned by Task 4 (`restore_to`).

---

### Task 1: Settings for both switches

**Files:**
- Modify: `src-tauri/src/settings.rs`, `src/settings.html`, `src/settings.js`

**Interfaces:**
- Produces: `Settings.beat_glow: bool` (default false) and `Settings.prayer_duck: bool` (default true, `#[serde(deserialize_with = "or_on")]`), seen by the page as `s.beat_glow` and `s.prayer_duck`.

- [ ] **Step 1: Write the failing test** in `settings.rs` tests:

```rust
#[test]
fn beat_glow_off_and_prayer_duck_on_by_default() {
    let d = Settings::default();
    assert_eq!((d.beat_glow, d.prayer_duck), (false, true));
    let old: Settings = serde_json::from_str("{}").unwrap(); // a settings file from 1.15
    assert_eq!((old.beat_glow, old.prayer_duck), (false, true));
    let bad: Settings = serde_json::from_str(r#"{"prayer_duck":"x"}"#).unwrap();
    assert!(bad.prayer_duck);
}
```

- [ ] **Step 2: Run it.** `sh .superpowers/sdd/2026-12-15-lyrics-at-the-notch/cargo.sh test beat_glow_off` → FAIL (no field).
- [ ] **Step 3: Add the two fields** next to `lyrics_color`, in `Default` and in the other full `Settings { .. }` literal in the tests (line ~367).
- [ ] **Step 4: Settings rows.** In `#g-lyrics`, right after the "Show lyrics at the notch" check, a `label.check` with `#s-beat-glow` "Glow with the beat" and hint `#s-beat-glow-hint`: "While music plays, the glow under the notch follows the beat. Notch listens to what your speakers play; nothing is recorded." It is not in the list of rows hidden while lyrics are off. In `#g-prayer`, after the Prayer time sound row, `#s-prayer-duck` "Lower other sound during the alert", hint "Music and videos drop to 20% while the prayer sound plays, then come back." with `data-prayer-only`. In `settings.js`: render both `checked` values, save on `change` like `capture_dot`, and hide both labels and hints in the non-Windows block at the top.
- [ ] **Step 5: Run** the cargo test → PASS; `node --test tests/*.test.js` → all pass.
- [ ] **Step 6: Commit** "Add the beat glow and quieter-music switches to Settings".

### Task 2: Bass meter and loopback listener

**Files:**
- Create: `src-tauri/src/beat.rs`
- Modify: `src-tauri/src/main.rs` (`mod beat;`, command `beat_listen`, register it), `src-tauri/Cargo.toml` (features `Win32_Media_Audio`, `Win32_Media_KernelStreaming`, `Win32_Media_Multimedia` as the compiler asks)

**Interfaces:**
- Produces: `pub struct BeatMeter` with `pub fn new(sample_rate: u32) -> Self` and `pub fn push(&mut self, interleaved: &[f32], channels: usize) -> Vec<f32>` (one level 0.0..=1.0 per finished 1/30 s window); `pub fn listen(app: AppHandle, on: bool)`; Tauri command `beat_listen(app, on: bool) -> Result<(), String>`; event `"beat"` with an `f32` payload.

- [ ] **Step 1: Write the failing tests** in `beat.rs` (helpers make 48 kHz stereo sine buffers):

```rust
#[test] fn silence_stays_dark() { /* 2 s of zeros: every level == 0.0 */ }
#[test] fn bass_hits_swell_and_fade() {
    // 60 Hz at 0.5 amplitude, 100 ms on / 400 ms off, 4 s:
    // the max level in each on-window >= 0.6; the last 100 ms of each off-window <= 0.2
}
#[test] fn treble_does_not_glow() { /* steady 5 kHz at 0.5 amplitude for 2 s: every level <= 0.1 */ }
#[test] fn a_steady_hum_settles() { /* steady 60 Hz at 0.5 for 3 s: every level after 2 s <= 0.3 */ }
```

- [ ] **Step 2: Run them.** `cargo.sh test beat::` → FAIL (no `BeatMeter`).
- [ ] **Step 3: Implement `BeatMeter`.** Mix to mono, one-pole low-pass around 150 Hz, RMS per 1/30 s window, then a level relative to a fast-rising, slowly falling peak and a short running mean, so hits stand out and a steady hum fades. Exact band and smoothing are the builder's (spec), within the four tests.
- [ ] **Step 4: Run** `cargo.sh test beat::` → PASS.
- [ ] **Step 5: The listener.** `listen(app, true)` starts one thread if none is alive (an `AtomicBool` running flag plus a generation counter, so a second `true` is a no-op and a thread that died can be started again); `listen(app, false)` asks it to stop. The thread: COM init (MTA), default render endpoint, `IAudioClient::Initialize(AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_LOOPBACK | AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY, ...)` asking for float32 stereo 48 kHz, `IAudioCaptureClient` polled every 10 ms; feed `BeatMeter`; emit `"beat"` only when the level moved by 0.02 or more, at most 30 times a second; with no packets for 200 ms emit `0.0` once. Any COM error ends the thread quietly (no panic, no toast). Non-Windows: `listen` does nothing. `beat_listen` calls `listen` and returns `Ok(())`.
- [ ] **Step 6: Live check (ignored test, Windows):** `#[test] #[ignore] fn loopback_opens_the_default_speakers()` starts the capture part without an app for 1 s and asserts it returned `Ok`. Run `cargo.sh test loopback_opens -- --ignored` → PASS.
- [ ] **Step 7: Run** the whole `cargo.sh test` → all pass. **Commit** "Measure the bass of what the speakers play, for the beat glow".

### Task 3: The beat glow on the page

**Files:**
- Modify: `src/lip.js` (pure rule), `tests/lip.test.js` (create if missing), `src/notch.js`, `src/notch.css`

**Interfaces:**
- Consumes: `s.beat_glow` (Task 1), command `beat_listen` and event `"beat"` (Task 2), `media_now` result `m.playing`.
- Produces: `beatListen({ on, open, shown, reduced, playing })` → boolean in `src/lip.js`, exported with `lineOf` and `eventOf`.

- [ ] **Step 1: Write the failing test:**

```js
test('the beat glow listens only while it can be seen', () => {
  const base = { on: true, open: false, shown: true, reduced: false, playing: true };
  assert.equal(beatListen(base), true);
  for (const k of ['open', 'reduced']) assert.equal(beatListen({ ...base, [k]: true }), false);
  for (const k of ['on', 'shown', 'playing']) assert.equal(beatListen({ ...base, [k]: false }), false);
});
```

- [ ] **Step 2: Run** `node --test tests/lip.test.js` → FAIL. **Step 3: Implement** it. **Step 4: Run** → PASS.
- [ ] **Step 5: Wire the page.** `beatOn = !!s.beat_glow && IS_WIN` where settings are applied (near `lyricsOn`). The 2 s `musicTick` timer also runs while `beatOn && !isOpen` (so `playing` and the cover colour stay current while closed). After each media result and each open/close/settings change, compute `beatListen(...)`; on a change call `invoke('beat_listen', { on })`, and keep calling it with `true` on each tick while it should listen (restarts a dead thread, Review Focus 3). `listen('beat', e => notch.style.setProperty('--beat', e.payload))`; when listening stops set `--beat` to `0`. Where `renderMedia` sets or removes `--np-tint`, also set or remove `--beat-tint` on `notch`. In `setGlow`, add class `is-beat` only while listening and no other glow is on.
- [ ] **Step 6: CSS.** `.notch.is-beat .glow { opacity: var(--beat, 0); transition: opacity 90ms linear; }` with the box-shadow colour `var(--beat-tint, var(--ink))` in both the top and taskbar rules; opacity only, so frames are composited. Under `prefers-reduced-motion: reduce` the class never applies (Step 5 already passes `reduced`).
- [ ] **Step 7: Stand-in shot.** In the scratchpad UI harness add `beat` to `stub.js` (sets `--beat: 0.8` and `is-beat`) and shoot top and taskbar modes; the glow shows in the cover colour.
- [ ] **Step 8: Run** `node --test tests/*.test.js` → all pass. **Commit** "Let the notch glow with the beat of the music".

### Task 4: Quieter music during a prayer alert

**Files:**
- Create: `src-tauri/src/duck.rs`
- Modify: `src-tauri/src/main.rs` (`mod duck;`, command `duck(on: bool)`, restore in the `RunEvent::Exit` branch), `src-tauri/Cargo.toml` (feature `Win32_System_Diagnostics_ToolHelp`), `src/notch.js`

**Interfaces:**
- Consumes: `Settings.prayer_duck` (Task 1).
- Produces: `pub const DUCK_TO: f32 = 0.2`, `pub const MAX_DUCK: Duration = 15 min`; `pub fn restore_to(saved: f32, set: f32, now: f32) -> Option<f32>`; `pub fn own_tree(root: u32, parents: &[(u32, u32)]) -> HashSet<u32>` (pairs are `(pid, parent_pid)`); `pub fn duck(on: bool)`; `pub fn restore_now()`; Tauri command `duck(state, on: bool) -> Result<(), String>`.

- [ ] **Step 1: Write the failing tests:**

```rust
#[test] fn restores_only_what_notch_set() {
    assert_eq!(restore_to(0.8, 0.16, 0.16), Some(0.8));
    assert_eq!(restore_to(0.8, 0.16, 0.5), None); // the owner moved it while lowered
}
#[test] fn own_webview_is_never_lowered() {
    let t = own_tree(10, &[(11, 10), (12, 11), (13, 12), (20, 1), (21, 20)]);
    assert_eq!(t, [10, 11, 12, 13].into_iter().collect());
}
#[test] fn lowered_is_a_fifth() { assert!((0.8 * DUCK_TO - 0.16).abs() < 1e-6); }
```

- [ ] **Step 2: Run** `cargo.sh test duck::` → FAIL. **Step 3: Implement** the pure parts. **Step 4: Run** → PASS.
- [ ] **Step 5: The Windows part.** `duck(true)`: if already lowered, do nothing. Otherwise list processes with a ToolHelp snapshot, build `own_tree(GetCurrentProcessId(), ..)`, enumerate the default render device's sessions (`IAudioSessionManager2::GetSessionEnumerator`), skip the system-sounds session and every session whose pid is in the tree, save each remaining `ISimpleAudioVolume` level above 0, and ramp each to `level * DUCK_TO` over 0.3 s on a thread (about 10 steps). Start a 15-minute timer that calls `duck(false)`. `duck(false)`: ramp each saved session back over 1 s, each step only while `restore_to` says the volume is still Notch's; then forget them. `restore_now()`: the same without the ramp, for Quit. Sessions that vanished are skipped. Non-Windows: no-ops.
- [ ] **Step 6: The command** `duck(on)` returns `Ok(())` and does nothing when `on` and `!settings.prayer_duck`; `duck(false)` always restores. Call `duck::restore_now()` in the existing `RunEvent::Exit` branch.
- [ ] **Step 7: The page.** In `playAlert`, once `pick` is set and `kind === 'time'`, `invoke('duck', { on: true })`. In `stopSound`, when `playing.kind === 'time'`, `invoke('duck', { on: false })`. When the bell fallback also fails, call `stopSound()` (Review Focus 1).
- [ ] **Step 8: Live check (ignored test, Windows):** `#[test] #[ignore] fn ducks_and_restores_live()` calls `duck(true)`, waits 0.5 s, `duck(false)`, waits 1.5 s, and asserts no session was left at a level Notch set. Run with `-- --ignored` while some app plays sound → PASS.
- [ ] **Step 9: Run** the whole `cargo.sh test` and `node --test tests/*.test.js` → all pass. **Commit** "Lower other apps' sound while a prayer alert plays".

### Task 5: Cost check, docs and test install

**Files:**
- Modify: `docs/GUIDE.md` (Lyrics and Prayer sections), `docs/MAINTAINING.md` (steps 87 and 88)

- [ ] **Step 1: Build and install** the test installer (`cargo.sh tauri build`, copy to `C:\Users\hanif\code\notch-qa\lyrics\Notch-lyrics-test-setup.exe`, run `/S /UPDATE /R`, check the exe time and the process start time).
- [ ] **Step 2: Measure.** With music playing and the panel closed, sample CPU of `claude-notch` plus all `msedgewebview2` processes whose parent chain reaches it, over 30 s, once with Glow with the beat off and once on. Expected: the difference is at most 5% of one core. If more, stop and report the numbers to the owner (spec cost bar).
- [ ] **Step 3: Docs.** GUIDE: one paragraph each for "Glow with the beat" and "Lower other sound during the alert", with the 20% and the restore rules. MAINTAINING step 87: turn on Glow with the beat, play a song, close the panel: the glow pulses on the bass in the cover colour, stops on pause, yields to Claude's amber glow. Step 88: set the prayer sound to your own file, trigger a test alert while music plays: the music drops, the alert is clear, the music comes back after it; move the music app's volume during the alert and it stays where you put it.
- [ ] **Step 4: Commit** "Explain the beat glow and quieter music in the guide".
