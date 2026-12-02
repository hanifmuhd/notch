//! The mic/camera dot (now playing design): which apps use the microphone or camera right now,
//! from Windows' own privacy list (CapabilityAccessManager ConsentStore). An app is using it while
//! its `LastUsedTimeStop` is 0. One thread sleeps until Windows says the list changed.

use serde::Serialize;

#[derive(Serialize, Debug, Clone, PartialEq, Default)]
pub struct CaptureView {
    pub mic: bool,
    pub cam: bool,
    /// "Microphone in use · Teams", "Camera in use · chrome", or both.
    pub text: String,
}

/// The app's name from its key: a desktop app's path ("C:#...#Teams.exe" -> "Teams"), or a
/// Store app's package ("Microsoft.WindowsCamera_8wekyb3d8bbwe" -> "WindowsCamera").
pub fn name_of(key: &str) -> String {
    if let Some(file) = key.rsplit('#').next().filter(|_| key.contains('#')) {
        let stem = file.len().checked_sub(4).filter(|&i| file.is_char_boundary(i) && file[i..].eq_ignore_ascii_case(".exe"));
        return stem.map_or(file, |i| &file[..i]).to_string();
    }
    let package = key.split('_').next().unwrap_or(key);
    package.rsplit('.').next().unwrap_or(package).to_string()
}

/// The name shown: the program's own description ("Google Chrome"), else the name from its key
/// with a capital first letter.
pub fn pick_name(description: Option<String>, key: &str) -> String {
    if let Some(d) = description.map(|d| d.trim().to_string()).filter(|d| !d.is_empty()) {
        return d;
    }
    let name = name_of(key);
    let mut c = name.chars();
    c.next().map_or(name.clone(), |f| f.to_uppercase().chain(c).collect())
}

/// The names of the apps using it now (stop time 0), sorted, each once; `name` turns a key into
/// the shown name.
pub fn in_use(entries: &[(String, u64)], name: impl Fn(&str) -> String) -> Vec<String> {
    let mut names: Vec<String> = entries.iter().filter(|(_, stop)| *stop == 0).map(|(k, _)| name(k)).collect();
    names.sort();
    names.dedup();
    names
}

/// What the dot and the PC page show, or None when nothing uses either.
pub fn view(mic: &[String], cam: &[String]) -> Option<CaptureView> {
    let what = match (mic.is_empty(), cam.is_empty()) {
        (true, true) => return None,
        (false, true) => "Microphone",
        (true, false) => "Camera",
        (false, false) => "Microphone and camera",
    };
    let mut names: Vec<&str> = Vec::new();
    for n in mic.iter().chain(cam) {
        if !names.contains(&n.as_str()) {
            names.push(n);
        }
    }
    Some(CaptureView { mic: !mic.is_empty(), cam: !cam.is_empty(), text: format!("{what} in use · {}", names.join(", ")) })
}

/// Starts the thread that tells `on_change` whenever the set of apps using either changes (and
/// once at the start). It sleeps in Windows' change wait, so it costs nothing while idle.
pub fn watch(on_change: impl Fn(Option<CaptureView>) + Send + 'static) {
    #[cfg(windows)]
    std::thread::spawn(move || win::run(on_change));
    #[cfg(not(windows))]
    let _ = on_change;
}

#[cfg(windows)]
mod win {
    use super::*;
    use windows::core::{HSTRING, PWSTR};
    use windows::Win32::System::Registry::{
        RegCloseKey, RegEnumKeyExW, RegGetValueW, RegNotifyChangeKeyValue, RegOpenKeyExW, HKEY, HKEY_CURRENT_USER, KEY_NOTIFY,
        KEY_READ, REG_NOTIFY_CHANGE_LAST_SET, REG_NOTIFY_CHANGE_NAME, RRF_RT_REG_QWORD,
    };

    const ROOT: &str = r"Software\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore";

    fn open(parent: HKEY, path: &str) -> Option<HKEY> {
        let mut key = HKEY::default();
        unsafe { RegOpenKeyExW(parent, &HSTRING::from(path), Some(0), KEY_READ | KEY_NOTIFY, &mut key) }.ok().ok()?;
        Some(key)
    }

    fn subkeys(key: HKEY) -> Vec<String> {
        let mut out = Vec::new();
        let mut buf = [0u16; 512];
        for i in 0.. {
            let mut len = buf.len() as u32;
            let r = unsafe { RegEnumKeyExW(key, i, Some(PWSTR(buf.as_mut_ptr())), &mut len, None, None, None, None) };
            if r.is_err() {
                break; // ERROR_NO_MORE_ITEMS
            }
            out.push(String::from_utf16_lossy(&buf[..len as usize]));
        }
        out
    }

    fn stop_time(key: HKEY, sub: &str) -> Option<u64> {
        let mut v = 0u64;
        let mut size = 8u32;
        unsafe {
            RegGetValueW(key, &HSTRING::from(sub), &HSTRING::from("LastUsedTimeStop"), RRF_RT_REG_QWORD, None, Some(&mut v as *mut u64 as *mut _), Some(&mut size))
        }
        .ok()
        .ok()?;
        Some(v)
    }

    /// A program's own name from its version info ("Google Chrome" for chrome.exe), if it has one.
    fn description(path: &str) -> Option<String> {
        use windows::Win32::Storage::FileSystem::{GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW};
        let path = HSTRING::from(path);
        unsafe {
            let size = GetFileVersionInfoSizeW(&path, None);
            if size == 0 {
                return None;
            }
            let mut data = vec![0u8; size as usize];
            GetFileVersionInfoW(&path, None, size, data.as_mut_ptr().cast()).ok()?;
            let (mut p, mut len) = (std::ptr::null_mut(), 0u32);
            // the first language and code page the file lists
            if !VerQueryValueW(data.as_ptr().cast(), &HSTRING::from(r"\VarFileInfo\Translation"), &mut p, &mut len).as_bool() || len < 4 {
                return None;
            }
            let lang = *(p as *const u16);
            let cp = *(p as *const u16).add(1);
            let key = format!(r"\StringFileInfo\{lang:04x}{cp:04x}\FileDescription");
            if !VerQueryValueW(data.as_ptr().cast(), &HSTRING::from(key), &mut p, &mut len).as_bool() || len == 0 {
                return None;
            }
            let chars = std::slice::from_raw_parts(p as *const u16, len as usize);
            Some(String::from_utf16_lossy(chars).trim_end_matches('\0').to_string())
        }
    }

    /// Every app listed for one capability ("microphone" or "webcam") with its stop time.
    fn scan(root: HKEY, capability: &str) -> Vec<String> {
        let Some(cap) = open(root, capability) else { return Vec::new() };
        let mut entries = Vec::new();
        for name in subkeys(cap) {
            if name == "NonPackaged" {
                if let Some(np) = open(cap, &name) {
                    entries.extend(subkeys(np).into_iter().filter_map(|n| Some((n.clone(), stop_time(np, &n)?))));
                    unsafe { let _ = RegCloseKey(np); }
                }
            } else if let Some(t) = stop_time(cap, &name) {
                entries.push((name, t));
            }
        }
        unsafe { let _ = RegCloseKey(cap); }
        in_use(&entries, |k| pick_name(k.contains('#').then(|| description(&k.replace('#', "\\"))).flatten(), k))
    }

    #[cfg(test)]
    pub fn describe_for_test(key: &str) -> Option<String> {
        description(&key.replace('#', "\\"))
    }

    pub fn run(on_change: impl Fn(Option<CaptureView>)) {
        use windows::Win32::System::Threading::{CreateEventW, WaitForSingleObject, INFINITE};
        let Some(root) = open(HKEY_CURRENT_USER, ROOT) else {
            eprintln!("capture: no ConsentStore key; the mic/camera dot stays off");
            return;
        };
        let Ok(changed) = (unsafe { CreateEventW(None, false, false, None) }) else {
            eprintln!("capture: no event; the mic/camera dot stays off");
            return;
        };
        let mut last: Option<Option<CaptureView>> = None;
        loop {
            // Ask to be told before reading, so a write that lands while we read wakes us again
            // (an app's start writes several values in a row). The thread never ends, so the
            // request stays valid.
            let filter = REG_NOTIFY_CHANGE_NAME | REG_NOTIFY_CHANGE_LAST_SET;
            let r = unsafe { RegNotifyChangeKeyValue(root, true, filter, Some(changed), true) };
            if r.is_err() {
                eprintln!("capture: change wait failed ({r:?}); the dot stops updating");
                return;
            }
            let now = view(&scan(root, "microphone"), &scan(root, "webcam"));
            if last.as_ref() != Some(&now) {
                on_change(now.clone());
                last = Some(now);
            }
            unsafe { WaitForSingleObject(changed, INFINITE) };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nonpackaged_name() {
        assert_eq!(name_of("C:#Program Files#Microsoft#Teams#Teams.exe"), "Teams");
    }

    #[test]
    fn packaged_name() {
        assert_eq!(name_of("Microsoft.WindowsCamera_8wekyb3d8bbwe"), "WindowsCamera");
    }

    #[test]
    fn only_running_apps() {
        let e = [("a#Teams.exe".to_string(), 0), ("a#Discord.exe".to_string(), 1345), ("b#Teams.exe".to_string(), 0)];
        assert_eq!(in_use(&e, name_of), vec!["Teams"]);
    }

    #[cfg(windows)]
    #[test]
    #[ignore] // reads the real privacy list: cargo test print_capture -- --ignored --nocapture
    fn print_capture() {
        #[cfg(windows)]
        println!("{}", pick_name(None, "x") + " / chrome: " + &in_use(&[(r"C:#Program Files#Google#Chrome#Application#chrome.exe".into(), 0)], |k| pick_name(win::describe_for_test(k), k)).join(","));
        let (tx, rx) = std::sync::mpsc::channel();
        watch(move |c| { let _ = tx.send(c); });
        println!("{:?}", rx.recv_timeout(std::time::Duration::from_secs(5)));
    }

    #[test]
    fn program_description_wins_else_capitalised() {
        assert_eq!(pick_name(Some("Google Chrome".into()), "C:#x#chrome.exe"), "Google Chrome");
        assert_eq!(pick_name(Some("  ".into()), "C:#x#msedge.exe"), "Msedge");
        assert_eq!(pick_name(None, "Microsoft.WindowsCamera_8wekyb3d8bbwe"), "WindowsCamera");
    }

    #[test]
    fn texts() {
        assert_eq!(view(&[], &[]), None);
        assert_eq!(view(&["Teams".into()], &[]).unwrap().text, "Microphone in use · Teams");
        assert_eq!(view(&[], &["chrome".into()]).unwrap().text, "Camera in use · chrome");
        let both = view(&["Teams".into()], &["Teams".into(), "chrome".into()]).unwrap();
        assert!(both.mic && both.cam);
        assert_eq!(both.text, "Microphone and camera in use · Teams, chrome");
    }
}
