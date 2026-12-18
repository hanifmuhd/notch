//! The beat glow (beat glow design): how hard the bass of what the speakers play hits, as a
//! level 0..=1 thirty times a second. Windows listens through WASAPI loopback of the default
//! speakers (never the microphone); nothing is kept.

/// Below this bass loudness (RMS) the glow stays dark, so hiss and treble never light it.
const FLOOR: f32 = 0.02;
const BASS_HZ: f32 = 150.0;

/// Bass loudness per 1/30 s window, against its recent mean and peak: a hit swells, a steady
/// hum settles, the dark between hits fades.
pub struct BeatMeter {
    a: f32,            // low-pass step for BASS_HZ
    lp: [f32; 2],      // two one-pole low-passes in a row, so treble falls away fast
    window: usize,     // frames per window
    frames: usize,     // frames in the window so far
    sum: f32,          // sum of squares in the window so far
    mean: f32,         // recent loudness (about 1/3 s)
    peak: f32,         // loudest lately, falling slowly
    last: f32,         // the last level, for the fade
    /// Follow how loud the whole sound is rather than the bass hits (Follows: Loudness).
    pub loud: bool,
    all: f32,          // sum of squares of the whole sound in the window
    loudest: f32,      // the loudest window lately, falling slowly
}

impl BeatMeter {
    pub fn new(sample_rate: u32) -> Self {
        let a = 1.0 - (-std::f32::consts::TAU * BASS_HZ / sample_rate as f32).exp();
        Self { a, lp: [0.0; 2], window: (sample_rate / 30).max(1) as usize, frames: 0, sum: 0.0, mean: 0.0, peak: FLOOR, last: 0.0, loud: false, all: 0.0, loudest: FLOOR }
    }

    /// Feeds interleaved samples; returns one level for each window finished.
    pub fn push(&mut self, interleaved: &[f32], channels: usize) -> Vec<f32> {
        let mut out = Vec::new();
        for frame in interleaved.chunks_exact(channels.max(1)) {
            let x = frame.iter().sum::<f32>() / frame.len() as f32;
            self.lp[0] += self.a * (x - self.lp[0]);
            self.lp[1] += self.a * (self.lp[0] - self.lp[1]);
            self.sum += self.lp[1] * self.lp[1];
            self.all += x * x;
            self.frames += 1;
            if self.frames == self.window {
                let n = self.window as f32;
                let (bass, all) = ((self.sum / n).sqrt(), (self.all / n).sqrt());
                out.push(if self.loud { self.loudness(all) } else { self.level(bass) });
                self.frames = 0;
                self.sum = 0.0;
                self.all = 0.0;
            }
        }
        out
    }

    /// Loudness: against the loudest moment lately; rises fast, falls over about 1/4 s.
    fn loudness(&mut self, rms: f32) -> f32 {
        self.loudest = (self.loudest * 0.997).max(rms).max(FLOOR);
        let target = if rms < FLOOR / 2.0 { 0.0 } else { (rms / self.loudest).min(1.0) };
        let step = if target > self.last { 0.6 } else { 0.15 };
        self.last += (target - self.last) * step;
        if self.last < 0.01 {
            self.last = 0.0;
        }
        self.last
    }

    fn level(&mut self, rms: f32) -> f32 {
        self.peak = (self.peak * 0.99).max(rms).max(FLOOR);
        let hit = if rms < FLOOR { 0.0 } else { ((rms - self.mean) / (self.peak - self.mean).max(FLOOR)).clamp(0.0, 1.0) };
        self.mean += 0.1 * (rms - self.mean);
        self.last = hit.max(self.last * 0.8); // fade between hits rather than drop
        if self.last < 0.01 {
            self.last = 0.0;
        }
        self.last
    }
}

use std::sync::atomic::{AtomicBool, Ordering};

static ALIVE: AtomicBool = AtomicBool::new(false);
static STOP: AtomicBool = AtomicBool::new(false);
/// Follows: Loudness. Read each window, so a change applies at once while listening.
static LOUD: AtomicBool = AtomicBool::new(false);

/// The level the glow shows: Loudness in 5% steps (it moves slowly), Beat full, half or off
/// (it moves on every hit, and each step costs a redraw of the whole window).
fn step(level: f32, loud: bool) -> f32 {
    let n = if loud { 20.0 } else { 2.0 };
    (level * n).round() / n
}

/// Starts (`on`) or stops listening. A second start while listening does nothing; one after the
/// listener died (headphones plugged in, device gone) starts it again on the new speakers.
pub fn listen(app: tauri::AppHandle, on: bool, loud: bool) {
    LOUD.store(loud, Ordering::SeqCst);
    if !on {
        STOP.store(true, Ordering::SeqCst);
        return;
    }
    STOP.store(false, Ordering::SeqCst);
    if ALIVE.swap(true, Ordering::SeqCst) {
        return;
    }
    std::thread::spawn(move || {
        use tauri::Emitter;
        // Each level sent redraws the whole window, so send few: see `step`, at most 20 a second
        // (Beat in 5% steps cost about 20% of a core; in three steps about a third of that).
        let mut sent = -1.0f32;
        let mut at = std::time::Instant::now();
        let r = capture(&STOP, |l| {
            let l = step(l, LOUD.load(Ordering::SeqCst));
            let due = at.elapsed() >= std::time::Duration::from_millis(50);
            if l != sent && (due || l == 0.0) {
                sent = l;
                at = std::time::Instant::now();
                let _ = app.emit_to("notch", "beat", l);
            }
        });
        if let Err(e) = r {
            eprintln!("beat: {e}");
        }
        ALIVE.store(false, Ordering::SeqCst);
        let _ = app.emit_to("notch", "beat", 0.0f32); // never leave the glow lit
    });
}

/// Feeds the default speakers' sound to a `BeatMeter` until `stop`; `level` gets each level,
/// and 0 once after 200 ms with nothing playing.
#[cfg(windows)]
fn capture(stop: &AtomicBool, mut level: impl FnMut(f32)) -> Result<(), String> {
    use windows::Win32::Media::Audio::*;
    use windows::Win32::System::Com::*;
    const RATE: u32 = 48_000;
    unsafe {
        let init = CoInitializeEx(None, COINIT_MULTITHREADED);
        let mut run = || -> windows::core::Result<()> {
            let en: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
            // The default speakers' id, so a switch (headphones) ends this listener; the page's
            // next ask starts one on the new speakers.
            let speakers = || -> windows::core::Result<(IMMDevice, String)> {
                let dev = en.GetDefaultAudioEndpoint(eRender, eConsole)?;
                let raw = dev.GetId()?;
                let id = raw.to_string().unwrap_or_default();
                CoTaskMemFree(Some(raw.0 as _));
                Ok((dev, id))
            };
            let (dev, first) = speakers()?;
            let client: IAudioClient = dev.Activate(CLSCTX_ALL, None)?;
            // Float stereo at 48 kHz whatever the speakers use: Windows converts.
            let fmt = WAVEFORMATEX { wFormatTag: 3 /* WAVE_FORMAT_IEEE_FLOAT */, nChannels: 2, nSamplesPerSec: RATE, nAvgBytesPerSec: RATE * 8, nBlockAlign: 8, wBitsPerSample: 32, cbSize: 0 };
            let flags = AUDCLNT_STREAMFLAGS_LOOPBACK | AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY;
            client.Initialize(AUDCLNT_SHAREMODE_SHARED, flags, 2_000_000, 0, &fmt, None)?; // 200 ms buffer
            let cap: IAudioCaptureClient = client.GetService()?;
            client.Start()?;
            let mut meter = BeatMeter::new(RATE);
            let mut quiet = std::time::Instant::now();
            let mut dark = true;
            let mut checked = std::time::Instant::now();
            while !stop.load(Ordering::SeqCst) {
                std::thread::sleep(std::time::Duration::from_millis(20));
                if checked.elapsed() >= std::time::Duration::from_secs(2) {
                    checked = std::time::Instant::now();
                    if speakers().map(|x| x.1).ok().as_deref() != Some(first.as_str()) {
                        break; // the speakers changed: stop, and the next ask listens to the new ones
                    }
                }
                meter.loud = LOUD.load(Ordering::SeqCst);
                while cap.GetNextPacketSize()? > 0 {
                    let (mut data, mut frames, mut bflags) = (std::ptr::null_mut(), 0u32, 0u32);
                    cap.GetBuffer(&mut data, &mut frames, &mut bflags, None, None)?;
                    let n = frames as usize * 2;
                    let levels = if bflags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0 || data.is_null() {
                        meter.push(&vec![0.0; n], 2)
                    } else {
                        meter.push(std::slice::from_raw_parts(data as *const f32, n), 2)
                    };
                    cap.ReleaseBuffer(frames)?;
                    quiet = std::time::Instant::now();
                    for l in levels {
                        dark = l == 0.0;
                        level(l);
                    }
                }
                if !dark && quiet.elapsed() >= std::time::Duration::from_millis(200) {
                    dark = true;
                    level(0.0);
                }
            }
            client.Stop()
        };
        let r = run().map_err(|e| e.to_string());
        if init.is_ok() {
            CoUninitialize();
        }
        r
    }
}

#[cfg(not(windows))]
fn capture(_stop: &AtomicBool, _level: impl FnMut(f32)) -> Result<(), String> {
    Ok(()) // Windows only for now (spec): nothing to listen to
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: u32 = 48_000;

    /// `secs` of stereo sine at `hz` and `amp`, switched on by `on(t)`.
    fn tone(hz: f32, amp: f32, secs: f32, on: impl Fn(f32) -> bool) -> Vec<f32> {
        let n = (secs * RATE as f32) as usize;
        let mut v = Vec::with_capacity(n * 2);
        for i in 0..n {
            let t = i as f32 / RATE as f32;
            let x = if on(t) { amp * (std::f32::consts::TAU * hz * t).sin() } else { 0.0 };
            v.extend([x, x]);
        }
        v
    }

    /// Levels with the time (s) each window ends.
    fn levels(samples: &[f32]) -> Vec<(f32, f32)> {
        let mut m = BeatMeter::new(RATE);
        // Fed in uneven pieces, like the capture packets.
        let mut out = Vec::new();
        for c in samples.chunks(2 * 441) {
            out.extend(m.push(c, 2));
        }
        out.into_iter().enumerate().map(|(i, l)| ((i + 1) as f32 / 30.0, l)).collect()
    }

    #[test]
    fn silence_stays_dark() {
        let l = levels(&vec![0.0; RATE as usize * 2 * 2]);
        assert_eq!(l.len(), 60);
        assert!(l.iter().all(|&(_, x)| x == 0.0));
    }

    #[test]
    fn bass_hits_swell_and_fade() {
        let on = |t: f32| t % 0.5 < 0.1;
        let l = levels(&tone(60.0, 0.5, 4.0, on));
        for beat in 0..8 {
            let start = beat as f32 * 0.5;
            let hit = l.iter().filter(|(t, _)| *t > start && *t <= start + 0.1 + 1e-3).map(|x| x.1).fold(0.0, f32::max);
            assert!(hit >= 0.6, "beat {beat}: {hit}");
            let tail = l.iter().filter(|(t, _)| *t > start + 0.4 + 1e-3 && *t <= start + 0.5 + 1e-3).map(|x| x.1).fold(0.0, f32::max);
            assert!(tail <= 0.2, "beat {beat} tail: {tail}");
        }
    }

    #[test]
    fn treble_does_not_glow() {
        let l = levels(&tone(5000.0, 0.5, 2.0, |_| true));
        assert!(l.iter().all(|&(_, x)| x <= 0.1), "{l:?}");
    }

    #[test]
    fn beat_shows_three_steps_and_loudness_twenty() {
        // Each step redraws the whole window: Beat is full, half or off (a flash, then a fade in two steps).
        let beat: Vec<f32> = [1.0, 0.8, 0.64, 0.41, 0.26, 0.21, 0.0].iter().map(|&l| step(l, false)).collect();
        assert_eq!(beat, [1.0, 1.0, 0.5, 0.5, 0.5, 0.0, 0.0]);
        assert_eq!(step(0.63, true), 0.65);
    }

    /// Loudness levels for `samples`, with the time (s) each window ends.
    fn loud(samples: &[f32]) -> Vec<(f32, f32)> {
        let mut m = BeatMeter::new(RATE);
        m.loud = true;
        let mut out = Vec::new();
        for c in samples.chunks(2 * 441) {
            out.extend(m.push(c, 2));
        }
        out.into_iter().enumerate().map(|(i, l)| ((i + 1) as f32 / 30.0, l)).collect()
    }

    #[test]
    fn loudness_stays_dark_in_silence() {
        assert!(loud(&vec![0.0; RATE as usize * 2]).iter().all(|&(_, x)| x == 0.0));
    }

    #[test]
    fn loudness_glows_with_a_voice_alone() {
        // A voice-like 220 Hz tone, no drums: Beat stays low (see a_steady_hum_settles), Loudness glows.
        let l = loud(&tone(220.0, 0.3, 3.0, |_| true));
        assert!(l.iter().filter(|(t, _)| *t > 0.5).all(|&(_, x)| x >= 0.8), "{l:?}");
    }

    #[test]
    fn a_quiet_verse_is_dimmer_than_the_chorus() {
        let mut s = tone(220.0, 0.4, 2.0, |_| true);
        s.extend(tone(220.0, 0.1, 2.0, |_| true));
        let l = loud(&s);
        assert!(l.iter().filter(|(t, _)| *t > 1.0 && *t <= 2.0).all(|&(_, x)| x >= 0.8));
        assert!(l.iter().filter(|(t, _)| *t > 3.0).all(|&(_, x)| x <= 0.5), "{l:?}");
    }

    #[test]
    fn loudness_fades_when_the_song_stops() {
        let l = loud(&tone(220.0, 0.3, 2.0, |t| t < 1.0));
        assert!(l.iter().filter(|(t, _)| *t > 1.5).all(|&(_, x)| x <= 0.2), "{l:?}");
    }

    /// Live, Windows: the default speakers can be opened for loopback.
    #[test]
    #[ignore]
    fn loopback_opens_the_default_speakers() {
        let stop = std::sync::Arc::new(AtomicBool::new(false));
        let s = stop.clone();
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_secs(1));
            s.store(true, Ordering::SeqCst);
        });
        assert_eq!(capture(&stop, |_| {}), Ok(()));
    }

    #[test]
    fn a_steady_hum_settles() {
        let l = levels(&tone(60.0, 0.5, 3.0, |_| true));
        assert!(l.iter().filter(|(t, _)| *t > 2.0).all(|&(_, x)| x <= 0.3), "{l:?}");
    }
}
