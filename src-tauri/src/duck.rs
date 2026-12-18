//! Quieter music during a prayer alert (beat glow design): every other app's own volume drops
//! to 20% while the prayer sound plays, then comes back. Windows only; the main volume and
//! Notch's own processes are never touched.

use std::collections::HashSet;

/// What the other apps drop to, as a share of their own volume (owner chose 20%).
pub const DUCK_TO: f32 = 0.2;
/// Never left lowered longer than this, even if the alert never says it ended.
pub const MAX_DUCK: std::time::Duration = std::time::Duration::from_secs(15 * 60);

/// The volume to give back to a session: what it was, but only while it still has the value
/// Notch set. One the owner moved while lowered stays where they put it.
pub fn restore_to(saved: f32, set: f32, now: f32) -> Option<f32> {
    ((now - set).abs() < 0.01).then_some(saved)
}

/// `root` and every process below it, from `(pid, parent_pid)` pairs: Notch and its WebView2
/// children, which play the alert itself.
pub fn own_tree(root: u32, parents: &[(u32, u32)]) -> HashSet<u32> {
    let mut tree = HashSet::from([root]);
    loop {
        let before = tree.len();
        for &(pid, parent) in parents {
            if pid != parent && tree.contains(&parent) {
                tree.insert(pid);
            }
        }
        if tree.len() == before {
            return tree;
        }
    }
}

use std::sync::Mutex;
use std::time::Duration;

/// One lowered session: its id, its volume before, and the volume Notch set last.
struct Lowered {
    id: String,
    saved: f32,
    set: f32,
}

/// One duck or restore at a time, in order.
static OP: Mutex<()> = Mutex::new(());
/// The sessions lowered now (None: nothing is) and how many ducks have started, for the cap.
static DUCKED: Mutex<(Option<Vec<Lowered>>, u64)> = Mutex::new((None, 0));

/// Lowers every other app over 0.3 s (`on`), or gives them back over 1 s. Runs on its own thread.
pub fn duck(on: bool) {
    std::thread::spawn(move || if on { lower() } else { give_back(20, Duration::from_secs(1)) });
}

/// Gives every lowered app back at once, for Quit.
pub fn restore_now() {
    give_back(1, Duration::ZERO);
}

fn lower() {
    let _op = OP.lock().unwrap_or_else(|e| e.into_inner());
    if DUCKED.lock().unwrap_or_else(|e| e.into_inner()).0.is_some() {
        return; // already lowered: keep the volumes saved the first time
    }
    let ours = own_tree(std::process::id(), &win::processes());
    let mut list: Vec<Lowered> = win::volumes()
        .into_iter()
        .filter(|(_, pid, v)| !ours.contains(pid) && *v > 0.0)
        .map(|(id, _, v)| Lowered { id, saved: v, set: v })
        .collect();
    ramp(&mut list, 10, Duration::from_millis(300), |x, k| x.saved * (1.0 - (1.0 - DUCK_TO) * k));
    let mut d = DUCKED.lock().unwrap_or_else(|e| e.into_inner());
    d.0 = Some(list);
    d.1 += 1;
    let gen = d.1;
    std::thread::spawn(move || {
        std::thread::sleep(MAX_DUCK);
        if DUCKED.lock().unwrap_or_else(|e| e.into_inner()).1 == gen {
            give_back(20, Duration::from_secs(1)); // the alert never said it ended
        }
    });
}

fn give_back(steps: u32, over: Duration) {
    let _op = OP.lock().unwrap_or_else(|e| e.into_inner());
    let Some(mut list) = DUCKED.lock().unwrap_or_else(|e| e.into_inner()).0.take() else { return };
    // Each step only moves a session still at the value Notch set (restore_to).
    let start: std::collections::HashMap<String, f32> = list.iter().map(|x| (x.id.clone(), x.set)).collect();
    ramp(&mut list, steps, over, |x, k| start[&x.id] + (x.saved - start[&x.id]) * k);
}

/// Moves each session to `to(session, k)` for k = 1/steps ..= 1 over `over`. A session that
/// vanished, or whose volume someone else moved, is dropped from `list` and left alone.
fn ramp(list: &mut Vec<Lowered>, steps: u32, over: Duration, to: impl Fn(&Lowered, f32) -> f32) {
    for step in 1..=steps {
        let k = step as f32 / steps as f32;
        let now = win::volumes();
        list.retain_mut(|x| {
            let Some((_, _, cur)) = now.iter().find(|(id, _, _)| *id == x.id) else { return false };
            if restore_to(x.saved, x.set, *cur).is_none() {
                return false;
            }
            let v = to(x, k).clamp(0.0, 1.0);
            if win::set_volume(&x.id, v) {
                x.set = v;
                true
            } else {
                false
            }
        });
        if step < steps {
            std::thread::sleep(over / steps);
        }
    }
}

#[cfg(windows)]
mod win {
    use windows::core::Interface;
    use windows::Win32::Media::Audio::*;
    use windows::Win32::System::Com::*;
    use windows::Win32::System::Diagnostics::ToolHelp::*;

    /// `(pid, parent_pid)` of every process now.
    pub fn processes() -> Vec<(u32, u32)> {
        let mut out = Vec::new();
        unsafe {
            let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return out };
            let mut e = PROCESSENTRY32W { dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
            let mut ok = Process32FirstW(snap, &mut e).is_ok();
            while ok {
                out.push((e.th32ProcessID, e.th32ParentProcessID));
                ok = Process32NextW(snap, &mut e).is_ok();
            }
            let _ = windows::Win32::Foundation::CloseHandle(snap);
        }
        out
    }

    /// Calls `f` with each app's sound session on the default speakers (not system sounds).
    fn each(mut f: impl FnMut(String, u32, &ISimpleAudioVolume)) {
        unsafe {
            let init = CoInitializeEx(None, COINIT_MULTITHREADED);
            let _ = (|| -> windows::core::Result<()> {
                let en: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
                let mgr: IAudioSessionManager2 = en.GetDefaultAudioEndpoint(eRender, eConsole)?.Activate(CLSCTX_ALL, None)?;
                let list = mgr.GetSessionEnumerator()?;
                for i in 0..list.GetCount()? {
                    let c2: IAudioSessionControl2 = list.GetSession(i)?.cast()?;
                    if c2.IsSystemSoundsSession() == windows::Win32::Foundation::S_OK {
                        continue;
                    }
                    let (Ok(pid), Ok(raw)) = (c2.GetProcessId(), c2.GetSessionInstanceIdentifier()) else { continue };
                    let id = raw.to_string().unwrap_or_default();
                    CoTaskMemFree(Some(raw.0 as _));
                    if let Ok(v) = c2.cast::<ISimpleAudioVolume>() {
                        f(id, pid, &v);
                    }
                }
                Ok(())
            })();
            if init.is_ok() {
                CoUninitialize();
            }
        }
    }

    /// `(session id, pid, volume)` of every app's sound session now.
    pub fn volumes() -> Vec<(String, u32, f32)> {
        let mut out = Vec::new();
        each(|id, pid, v| {
            if let Ok(x) = unsafe { v.GetMasterVolume() } {
                out.push((id, pid, x));
            }
        });
        out
    }

    /// Sets one session's own volume; false if it is gone.
    pub fn set_volume(id: &str, level: f32) -> bool {
        let mut done = false;
        each(|sid, _, v| {
            if sid == id {
                done = unsafe { v.SetMasterVolume(level, std::ptr::null()) }.is_ok();
            }
        });
        done
    }
}

#[cfg(not(windows))]
mod win {
    // Windows only for now (spec): no sessions, so nothing is lowered.
    pub fn processes() -> Vec<(u32, u32)> {
        Vec::new()
    }
    pub fn volumes() -> Vec<(String, u32, f32)> {
        Vec::new()
    }
    pub fn set_volume(_: &str, _: f32) -> bool {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn restores_only_what_notch_set() {
        assert_eq!(restore_to(0.8, 0.16, 0.16), Some(0.8));
        assert_eq!(restore_to(0.8, 0.16, 0.5), None); // the owner moved it while lowered
    }

    #[test]
    fn own_webview_is_never_lowered() {
        let t = own_tree(10, &[(11, 10), (12, 11), (13, 12), (20, 1), (21, 20)]);
        assert_eq!(t, [10, 11, 12, 13].into_iter().collect());
    }

    /// Live, Windows, with some app playing: lowered then given back, nothing left at Notch's value.
    #[test]
    #[ignore]
    fn ducks_and_restores_live() {
        let before = win::volumes();
        lower();
        let lowered = win::volumes();
        give_back(20, Duration::from_secs(1));
        let after = win::volumes();
        eprintln!("sessions: {}", before.len());
        for (id, _, v) in &before {
            if let Some((_, _, l)) = lowered.iter().find(|x| &x.0 == id) {
                eprintln!("{v:.2} -> {l:.2}");
            }
            if let Some((_, _, a)) = after.iter().find(|x| &x.0 == id) {
                assert!((a - v).abs() < 0.01, "{id}: {v} became {a}");
            }
        }
    }

    #[test]
    fn lowered_is_a_fifth() {
        assert!((0.8f32 * DUCK_TO - 0.16).abs() < 1e-6);
    }
}
