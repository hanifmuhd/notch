//! Windows' clipboard history (the list Win+V shows), for the Clipboard page (clipboard design).
//! Notch stores none of it: the page reads the list while it is open.

use serde::Serialize;

/// Items the page shows, newest first.
pub const MAX: usize = 10;

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Clip {
    pub id: String,
    pub text: String,
}

/// What the page shows of an item: trimmed, at most 300 characters.
pub fn preview(text: &str) -> String {
    let t = text.trim();
    match t.char_indices().nth(300) {
        Some((i, _)) => format!("{}…", &t[..i]),
        None => t.to_string(),
    }
}

/// Windows' clipboard works only from a single-threaded apartment: each call runs on a thread of
/// its own set up as one.
#[cfg(windows)]
fn on_sta<T: Send + 'static>(f: impl FnOnce() -> Result<T, String> + Send + 'static) -> Result<T, String> {
    std::thread::spawn(move || {
        use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED};
        let ok = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.is_ok();
        let r = f();
        if ok {
            unsafe { CoUninitialize() };
        }
        r
    })
    .join()
    .map_err(|_| "clipboard thread failed".to_string())?
}

#[cfg(windows)]
fn items() -> Result<Vec<windows::ApplicationModel::DataTransfer::ClipboardHistoryItem>, String> {
    use windows::ApplicationModel::DataTransfer::{Clipboard, ClipboardHistoryItemsResultStatus};
    let res = Clipboard::GetHistoryItemsAsync().and_then(|a| a.join()).map_err(|e| e.to_string())?;
    match res.Status().map_err(|e| e.to_string())? {
        ClipboardHistoryItemsResultStatus::Success => Ok(res.Items().map_err(|e| e.to_string())?.into_iter().collect()),
        ClipboardHistoryItemsResultStatus::ClipboardHistoryDisabled => Err("off".into()),
        _ => Err("denied".into()),
    }
}

/// The newest text items, or "off" (history turned off in Windows) or "denied".
#[cfg(windows)]
pub fn history() -> Result<Vec<Clip>, String> {
    on_sta(|| {
        use windows::ApplicationModel::DataTransfer::StandardDataFormats;
        let text = StandardDataFormats::Text().map_err(|e| e.to_string())?;
        let mut out = Vec::new();
        for item in items()? {
            let (Ok(id), Ok(c)) = (item.Id(), item.Content()) else { continue };
            if !c.Contains(&text).unwrap_or(false) {
                continue; // pictures and files: not in the first version
            }
            if let Ok(t) = c.GetTextAsync().and_then(|a| a.join()) {
                let t = preview(&t.to_string());
                if !t.is_empty() {
                    out.push(Clip { id: id.to_string(), text: t });
                }
            }
            if out.len() == MAX {
                break;
            }
        }
        Ok(out)
    })
}

/// Makes the history item with `id` the current clipboard content (as picking it in Win+V does).
#[cfg(windows)]
pub fn copy(id: String) -> Result<(), String> {
    on_sta(move || {
        use windows::ApplicationModel::DataTransfer::{Clipboard, SetHistoryItemAsContentStatus};
        let item = items()?.into_iter().find(|i| i.Id().is_ok_and(|x| x.to_string() == id)).ok_or("gone")?;
        match Clipboard::SetHistoryItemAsContent(&item).map_err(|e| e.to_string())? {
            SetHistoryItemAsContentStatus::Success => Ok(()),
            _ => Err("denied".into()),
        }
    })
}

#[cfg(test)]
mod tests {
    #[test]
    fn preview_trims_and_caps_at_300_characters() {
        assert_eq!(super::preview("  hello\n"), "hello");
        let long = "é".repeat(400);
        assert_eq!(super::preview(&long).chars().count(), 301); // 300 and the ellipsis
        assert!(super::preview(&long).ends_with('…'));
        assert_eq!(super::preview("   "), "");
    }

    /// Reads the real history: prints the outcome and a count, never the text.
    #[cfg(windows)]
    #[test]
    #[ignore]
    fn live_history_is_readable() {
        match super::history() {
            Ok(items) => println!("LIVE: allowed, {} text items", items.len()),
            Err(e) => println!("LIVE: refused: {e}"),
        }
    }
}
