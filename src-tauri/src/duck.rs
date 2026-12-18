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

use std::path::{Path, PathBuf};
use std::sync::{mpsc, Mutex, OnceLock};
use std::time::Duration;

/// One lowered app: its sound session (the same id when the app starts again), its volume
/// before, and the volume Notch set last.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Lowered {
    id: String,
    saved: f32,
    set: f32,
}

/// The app sound sessions on the default speakers: `(id, pid, volume, playing)`; and setting one.
pub trait Mixer {
    fn volumes(&mut self) -> Vec<(String, u32, f32, bool)>;
    fn set(&mut self, id: &str, v: f32) -> bool;
}

/// The apps to lower: playing now, heard (volume above 0), and not Notch's own.
pub fn pick(now: &[(String, u32, f32, bool)], ours: &HashSet<u32>) -> Vec<Lowered> {
    let mut out: Vec<Lowered> = Vec::new();
    for (id, pid, v, playing) in now {
        if *playing && *v > 0.0 && !ours.contains(pid) && !out.iter().any(|x| &x.id == id) {
            out.push(Lowered { id: id.clone(), saved: *v, set: *v });
        }
    }
    out
}

/// Moves each app to `to(app, k)` for k = 1/steps ..= 1 over `over`. One whose volume someone
/// else moved is dropped and left alone; one that is closed for now stays in `list`, unmoved.
fn ramp(m: &mut impl Mixer, list: &mut Vec<Lowered>, steps: u32, over: Duration, to: impl Fn(&Lowered, f32) -> f32) {
    for step in 1..=steps {
        let k = step as f32 / steps as f32;
        let now = m.volumes();
        list.retain_mut(|x| {
            let Some((_, _, cur, _)) = now.iter().find(|(id, ..)| *id == x.id) else { return true };
            if restore_to(x.saved, x.set, *cur).is_none() {
                return false;
            }
            let v = to(x, k).clamp(0.0, 1.0);
            if m.set(&x.id, v) {
                x.set = v;
            }
            true
        });
        if step < steps {
            std::thread::sleep(over / steps);
        }
    }
}

/// Gives each app its volume back; returns the ones still owed (closed for now).
pub fn give_back_with(m: &mut impl Mixer, mut list: Vec<Lowered>, steps: u32, over: Duration) -> Vec<Lowered> {
    let start: std::collections::HashMap<String, f32> = list.iter().map(|x| (x.id.clone(), x.set)).collect();
    ramp(m, &mut list, steps, over, |x, k| start[&x.id] + (x.saved - start[&x.id]) * k);
    list.retain(|x| (x.set - x.saved).abs() > 0.01);
    list
}

/// Keeps the lowered apps on disk, so a crash or a kill never leaves them quiet for good:
/// Windows remembers each app's own volume across restarts. An empty list removes the file.
pub fn save(path: &Path, list: &[Lowered]) {
    if list.is_empty() {
        let _ = std::fs::remove_file(path);
    } else if let Ok(json) = serde_json::to_string(list) {
        let _ = std::fs::write(path, json);
    }
}

pub fn load(path: &Path) -> Vec<Lowered> {
    std::fs::read_to_string(path).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}

#[derive(Default)]
struct State {
    active: Option<Vec<Lowered>>, // lowered for the alert playing now
    owed: Vec<Lowered>,           // from earlier alerts, closed when they ended
    gen: u64,                     // ducks started, for the 15-minute cap
}

static OP: Mutex<()> = Mutex::new(());
static STATE: Mutex<State> = Mutex::new(State { active: None, owed: Vec::new(), gen: 0 });
static FILE: OnceLock<PathBuf> = OnceLock::new();
static WORKER: OnceLock<Mutex<mpsc::Sender<bool>>> = OnceLock::new();

fn state() -> std::sync::MutexGuard<'static, State> {
    STATE.lock().unwrap_or_else(|e| e.into_inner())
}

fn persist(st: &State) {
    if let Some(f) = FILE.get() {
        let all: Vec<Lowered> = st.active.iter().flatten().chain(&st.owed).cloned().collect();
        save(f, &all);
    }
}

/// At start: reads what a crashed or killed Notch left lowered, and gives it back.
pub fn init(config_dir: &Path) {
    let f = config_dir.join("ducked.json");
    state().owed = load(&f);
    let _ = FILE.set(f);
    duck(false);
}

/// Lowers every other playing app over 0.3 s (`on`), or gives them back over 1 s. Requests run
/// one by one in the order they came, on one thread.
pub fn duck(on: bool) {
    let tx = WORKER.get_or_init(|| {
        let (tx, rx) = mpsc::channel::<bool>();
        std::thread::spawn(move || loop {
            match rx.recv_timeout(Duration::from_secs(30)) {
                Ok(true) => lower(),
                Ok(false) => give_back(20, Duration::from_secs(1)),
                // An app closed during an alert gets its volume back once it is open again.
                Err(mpsc::RecvTimeoutError::Timeout) => {
                    let s = state();
                    if s.active.is_none() && !s.owed.is_empty() {
                        drop(s);
                        give_back(1, Duration::ZERO);
                    }
                }
                Err(mpsc::RecvTimeoutError::Disconnected) => return,
            }
        });
        Mutex::new(tx)
    });
    let _ = tx.lock().unwrap_or_else(|e| e.into_inner()).send(on);
}

/// Gives every lowered app back at once, for Quit.
pub fn restore_now() {
    give_back(1, Duration::ZERO);
}

fn lower() {
    let _op = OP.lock().unwrap_or_else(|e| e.into_inner());
    if state().active.is_some() {
        return; // already lowered: keep the volumes saved the first time
    }
    let mut m = win::Win;
    let owed = std::mem::take(&mut state().owed);
    let owed = give_back_with(&mut m, owed, 1, Duration::ZERO); // apps back from an earlier alert
    let ours = own_tree(std::process::id(), &win::processes());
    let mut list = pick(&m.volumes(), &ours);
    ramp(&mut m, &mut list, 10, Duration::from_millis(300), |x, k| x.saved * (1.0 - (1.0 - DUCK_TO) * k));
    let mut st = state();
    st.active = Some(list);
    st.owed = owed;
    st.gen += 1;
    persist(&st);
    let gen = st.gen;
    std::thread::spawn(move || {
        std::thread::sleep(MAX_DUCK);
        let s = state();
        if s.gen == gen && s.active.is_some() {
            drop(s);
            duck(false); // the alert never said it ended
        }
    });
}

fn give_back(steps: u32, over: Duration) {
    let _op = OP.lock().unwrap_or_else(|e| e.into_inner());
    let mut st = state();
    let mut all = st.active.take().unwrap_or_default();
    all.append(&mut st.owed);
    drop(st);
    let owed = if all.is_empty() { all } else { give_back_with(&mut win::Win, all, steps, over) };
    let mut st = state();
    st.owed = owed;
    persist(&st);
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
    fn each(mut f: impl FnMut(String, u32, bool, &ISimpleAudioVolume)) {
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
                    // The session id (no process id in it) stays the same when the app restarts.
                    let (Ok(pid), Ok(raw)) = (c2.GetProcessId(), c2.GetSessionIdentifier()) else { continue };
                    let id = raw.to_string().unwrap_or_default();
                    CoTaskMemFree(Some(raw.0 as _));
                    let playing = c2.GetState().is_ok_and(|s| s == AudioSessionStateActive);
                    if let Ok(v) = c2.cast::<ISimpleAudioVolume>() {
                        f(id, pid, playing, &v);
                    }
                }
                Ok(())
            })();
            if init.is_ok() {
                CoUninitialize();
            }
        }
    }

    pub struct Win;

    impl super::Mixer for Win {
        fn volumes(&mut self) -> Vec<(String, u32, f32, bool)> {
            let mut out = Vec::new();
            each(|id, pid, playing, v| {
                if let Ok(x) = unsafe { v.GetMasterVolume() } {
                    out.push((id, pid, x, playing));
                }
            });
            out
        }

        fn set(&mut self, id: &str, level: f32) -> bool {
            let mut done = false;
            each(|sid, _, _, v| {
                if sid == id {
                    done |= unsafe { v.SetMasterVolume(level, std::ptr::null()) }.is_ok();
                }
            });
            done
        }
    }
}

#[cfg(not(windows))]
mod win {
    // Windows only for now (spec): no sessions, so nothing is lowered.
    pub fn processes() -> Vec<(u32, u32)> {
        Vec::new()
    }
    pub struct Win;
    impl super::Mixer for Win {
        fn volumes(&mut self) -> Vec<(String, u32, f32, bool)> {
            Vec::new()
        }
        fn set(&mut self, _: &str, _: f32) -> bool {
            false
        }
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
        let before = win::Win.volumes();
        lower();
        let lowered = win::Win.volumes();
        give_back(20, Duration::from_secs(1));
        let after = win::Win.volumes();
        eprintln!("sessions: {}, playing: {}", before.len(), before.iter().filter(|x| x.3).count());
        for (id, _, v, _) in &before {
            if let Some(l) = lowered.iter().find(|x| &x.0 == id) {
                eprintln!("{v:.2} -> {:.2}", l.2);
            }
            if let Some(a) = after.iter().find(|x| &x.0 == id) {
                assert!((a.2 - v).abs() < 0.01, "{id}: {v} became {}", a.2);
            }
        }
    }

    /// A stand-in mixer: id -> (pid, volume, playing).
    #[derive(Default)]
    struct Fake(std::collections::BTreeMap<String, (u32, f32, bool)>);

    impl Mixer for Fake {
        fn volumes(&mut self) -> Vec<(String, u32, f32, bool)> {
            self.0.iter().map(|(id, &(p, v, a))| (id.clone(), p, v, a)).collect()
        }
        fn set(&mut self, id: &str, v: f32) -> bool {
            self.0.get_mut(id).map(|x| x.1 = v).is_some()
        }
    }

    fn low(id: &str, saved: f32, set: f32) -> Lowered {
        Lowered { id: id.into(), saved, set }
    }

    #[test]
    fn only_playing_apps_are_lowered() {
        let now = vec![("spotify".into(), 5, 0.8, true), ("teams".into(), 6, 1.0, false), ("notch".into(), 10, 1.0, true), ("muted".into(), 7, 0.0, true)];
        let ours = own_tree(10, &[]);
        assert_eq!(pick(&now, &ours), vec![low("spotify", 0.8, 0.8)]);
    }

    #[test]
    fn a_closed_app_stays_owed_and_a_moved_one_is_left_alone() {
        let mut m = Fake::default();
        m.0.insert("a".into(), (1, 0.16, true)); // still where Notch put it
        m.0.insert("c".into(), (3, 0.9, true)); // the owner turned it up during the alert
        let owed = give_back_with(&mut m, vec![low("a", 0.8, 0.16), low("b", 1.0, 0.2), low("c", 0.5, 0.1)], 4, Duration::ZERO);
        assert!((m.0["a"].1 - 0.8).abs() < 1e-6);
        assert!((m.0["c"].1 - 0.9).abs() < 1e-6);
        assert_eq!(owed, vec![low("b", 1.0, 0.2)]); // closed: given back when it opens again
        m.0.insert("b".into(), (2, 0.2, false)); // reopened at the 20% Windows kept
        assert!(give_back_with(&mut m, owed, 1, Duration::ZERO).is_empty());
        assert!((m.0["b"].1 - 1.0).abs() < 1e-6);
    }

    #[test]
    fn owed_volumes_survive_a_crash() {
        let f = std::env::temp_dir().join(format!("notch-duck-{}.json", std::process::id()));
        let list = vec![low("a", 0.8, 0.16)];
        save(&f, &list);
        assert_eq!(load(&f), list);
        save(&f, &[]);
        assert!(!f.exists());
        assert!(load(&f).is_empty());
    }

    #[test]
    fn lowered_is_a_fifth() {
        assert!((0.8f32 * DUCK_TO - 0.16).abs() < 1e-6);
    }
}
