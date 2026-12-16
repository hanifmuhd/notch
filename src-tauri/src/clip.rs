//! Windows' clipboard history (the list Win+V shows), for the Clipboard page (clipboard design).
//! Notch stores none of it: the page reads the list while it is open.

use serde::Serialize;

/// Items the page shows, newest first.
pub const MAX: usize = 10;

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Clip {
    pub id: String,
    /// Empty for a picture.
    pub text: String,
    /// A picture (a screenshot, say): the page asks for its preview with `picture`.
    pub pic: bool,
    /// When it was copied, Unix ms; 0 when Windows gives no time.
    pub ms: i64,
}

/// A Windows time (100 ns ticks since 1601) as Unix ms.
pub fn unix_ms(ticks: i64) -> i64 {
    if ticks <= 0 { 0 } else { (ticks - 116_444_736_000_000_000) / 10_000 }
}

/// The preview's size: the picture shrunk (never grown) to fit `max_w` by `max_h`, keeping its shape.
pub fn fit(w: u32, h: u32, max_w: u32, max_h: u32) -> (u32, u32) {
    if w == 0 || h == 0 {
        return (0, 0);
    }
    let s = (f64::from(max_w) / f64::from(w)).min(f64::from(max_h) / f64::from(h)).min(1.0);
    (((f64::from(w) * s).round() as u32).max(1), ((f64::from(h) * s).round() as u32).max(1))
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
        let bitmap = StandardDataFormats::Bitmap().map_err(|e| e.to_string())?;
        let mut out = Vec::new();
        let mut seen = std::collections::HashSet::new();
        for item in items()? {
            let (Ok(id), Ok(c)) = (item.Id(), item.Content()) else { continue };
            let ms = item.Timestamp().map_or(0, |t| unix_ms(t.UniversalTime));
            if c.Contains(&text).unwrap_or(false) {
                if let Ok(t) = c.GetTextAsync().and_then(|a| a.join()) {
                    let t = preview(&t.to_string());
                    if !t.is_empty() && seen.insert(t.clone()) {
                        out.push(Clip { id: id.to_string(), text: t, pic: false, ms }); // the same text twice: once
                    }
                }
            } else if c.Contains(&bitmap).unwrap_or(false) {
                out.push(Clip { id: id.to_string(), text: String::new(), pic: true, ms });
            } // files and other kinds: not shown
            if out.len() == MAX {
                break;
            }
        }
        Ok(out)
    })
}

/// The history picture with `id` as a small PNG `data:` URL (at most 2x the page's 336 by 72),
/// made on request and kept nowhere.
#[cfg(windows)]
pub fn picture(id: String) -> Result<String, String> {
    on_sta(move || {
        use windows::Graphics::Imaging::{
            BitmapAlphaMode, BitmapDecoder, BitmapEncoder, BitmapPixelFormat, BitmapTransform, BitmapInterpolationMode,
            ColorManagementMode, ExifOrientationMode,
        };
        use windows::Storage::Streams::{DataReader, InMemoryRandomAccessStream};
        let e = |e: windows::core::Error| e.to_string();
        let item = items()?.into_iter().find(|i| i.Id().is_ok_and(|x| x.to_string() == id)).ok_or("gone")?;
        let src = item.Content().map_err(e)?.GetBitmapAsync().map_err(e)?.join().map_err(e)?;
        let stream = src.OpenReadAsync().map_err(e)?.join().map_err(e)?;
        let dec = BitmapDecoder::CreateAsync(&stream).map_err(e)?.join().map_err(e)?;
        let (w, h) = fit(dec.OrientedPixelWidth().map_err(e)?, dec.OrientedPixelHeight().map_err(e)?, 672, 144);
        if w == 0 {
            return Err("empty".into());
        }
        let t = BitmapTransform::new().map_err(e)?;
        t.SetScaledWidth(w).map_err(e)?;
        t.SetScaledHeight(h).map_err(e)?;
        t.SetInterpolationMode(BitmapInterpolationMode::Fant).map_err(e)?;
        let px = dec
            .GetPixelDataTransformedAsync(BitmapPixelFormat::Bgra8, BitmapAlphaMode::Premultiplied, &t, ExifOrientationMode::RespectExifOrientation, ColorManagementMode::DoNotColorManage)
            .map_err(e)?
            .join()
            .map_err(e)?
            .DetachPixelData()
            .map_err(e)?;
        let out = InMemoryRandomAccessStream::new().map_err(e)?;
        let enc = BitmapEncoder::CreateAsync(BitmapEncoder::PngEncoderId().map_err(e)?, &out).map_err(e)?.join().map_err(e)?;
        enc.SetPixelData(BitmapPixelFormat::Bgra8, BitmapAlphaMode::Premultiplied, w, h, 96.0, 96.0, &px).map_err(e)?;
        enc.FlushAsync().map_err(e)?.join().map_err(e)?;
        let size = out.Size().map_err(e)? as u32;
        let reader = DataReader::CreateDataReader(&out.GetInputStreamAt(0).map_err(e)?).map_err(e)?;
        let n = reader.LoadAsync(size).map_err(e)?.join().map_err(e)? as usize;
        let mut buf = vec![0u8; n];
        reader.ReadBytes(&mut buf).map_err(e)?;
        crate::media::art_url(&buf).ok_or_else(|| "too big".into())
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
    fn windows_time_becomes_unix_ms() {
        assert_eq!(super::unix_ms(116_444_736_000_000_000), 0); // 1 Jan 1970
        assert_eq!(super::unix_ms(133_800_000_000_000_000), 1_735_526_400_000); // 30 Dec 2024 02:40 UTC
        assert_eq!(super::unix_ms(0), 0); // no time given
    }

    #[test]
    fn fit_shrinks_keeping_shape_and_never_grows() {
        assert_eq!(super::fit(1920, 1080, 672, 144), (256, 144)); // a screenshot: height decides
        assert_eq!(super::fit(3000, 100, 672, 144), (672, 22)); // a wide strip: width decides
        assert_eq!(super::fit(40, 20, 672, 144), (40, 20)); // small already
        assert_eq!(super::fit(0, 10, 672, 144), (0, 0));
    }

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
            Ok(items) => {
                println!("LIVE: allowed, {} text, {} pictures", items.iter().filter(|c| !c.pic).count(), items.iter().filter(|c| c.pic).count());
                if let Some(p) = items.iter().find(|c| c.pic) {
                    match super::picture(p.id.clone()) {
                        Ok(url) => println!("LIVE: picture preview {} bytes as {}", url.len(), &url[..22]),
                        Err(e) => println!("LIVE: picture refused: {e}"),
                    }
                }
            }
            Err(e) => println!("LIVE: refused: {e}"),
        }
    }
}
