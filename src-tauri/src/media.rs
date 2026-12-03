//! Now playing (now playing design): Windows' current media session, the one its own media flyout
//! shows. Browsers feed it from web pages (YouTube Music, Spotify Web, Apple Music), installed web
//! apps included. Read only from the PC page's tick, so nothing runs while nobody looks.

use serde::Serialize;

#[derive(Serialize, Debug, Clone, PartialEq, Default)]
pub struct MediaView {
    pub title: String,
    pub artist: String,
    pub app: String,
    /// Which album picture: changes with the picture, 0 when there is none (the page shows a
    /// plain square). The picture itself comes from `art()`, so it is not resent every tick.
    pub art_id: u32,
    pub playing: bool,
    pub can_prev: bool,
    pub can_toggle: bool,
    pub can_next: bool,
    /// Where the song is and how long it is; both None when the app gives no length.
    pub pos_ms: Option<u64>,
    pub len_ms: Option<u64>,
    pub can_seek: bool,
}

/// The view for a session, or None when it has no title (a page playing with no song details).
pub fn view(title: &str, base: MediaView) -> Option<MediaView> {
    let title = title.trim();
    (!title.is_empty()).then(|| MediaView { title: title.to_string(), ..base })
}

/// Where the song is now: Windows' last reported position plus the time since, while playing.
pub fn position_ms(pos_ms: u64, since_update_ms: u64, playing: bool, len_ms: u64) -> u64 {
    let pos = if playing { pos_ms.saturating_add(since_update_ms) } else { pos_ms };
    pos.min(len_ms)
}

/// Pictures over this are skipped: the page gets a plain square instead.
const ART_MAX: usize = 512 * 1024;

/// The album picture as a `data:` URL, by its first bytes (PNG or JPEG only).
pub fn art_url(bytes: &[u8]) -> Option<String> {
    let mime = if bytes.starts_with(&[0x89, b'P', b'N', b'G']) {
        "image/png"
    } else if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        "image/jpeg"
    } else {
        return None;
    };
    (bytes.len() <= ART_MAX).then(|| format!("data:{mime};base64,{}", base64(bytes)))
}

fn base64(bytes: &[u8]) -> String {
    const A: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for c in bytes.chunks(3) {
        let n = (u32::from(c[0]) << 16) | (u32::from(*c.get(1).unwrap_or(&0)) << 8) | u32::from(*c.get(2).unwrap_or(&0));
        for i in 0..4 {
            out.push(if i <= c.len() { A[(n >> (18 - 6 * i) & 63) as usize] as char } else { '=' });
        }
    }
    out
}

/// The player's name: Windows' display name for its app id ("YouTube Music" for an installed web
/// app), else the id itself without folder and ".exe".
pub fn app_name(aumid: &str, display: Option<String>) -> String {
    if let Some(d) = display.filter(|d| !d.trim().is_empty()) {
        return d;
    }
    let base = aumid.rsplit('\\').next().unwrap_or(aumid);
    match base.len().checked_sub(4) {
        Some(i) if base.is_char_boundary(i) && base[i..].eq_ignore_ascii_case(".exe") => base[..i].to_string(),
        _ => base.to_string(),
    }
}

/// Whether a player's times can be shown. The Apple Music web app (installed from Chrome or Edge)
/// sends the time of its whole queue as one stream, not of the song, and a jump pauses it, so its
/// bar is hidden (owner's choice, 2026-12-03).
pub fn timeline_trusted(aumid: &str, app: &str) -> bool {
    !(aumid.contains("_crx_") && app == "Apple Music")
}

/// Presses a button of the current player: "prev", "toggle" or "next".
pub fn control(action: &str) -> Result<(), String> {
    if !matches!(action, "prev" | "toggle" | "next") {
        return Err("unknown action".into());
    }
    win::control(action)
}

/// The player's position for `ms` into the song: the page counts from the timeline's start.
pub fn seek_ticks(ms: u64, start_ticks: i64) -> i64 {
    start_ticks + ms as i64 * 10_000
}

/// Moves the current player to `ms` from the song's start.
pub fn seek(ms: u64) -> Result<(), String> {
    win::seek(ms)
}

/// The current player, or None (nothing playing, or Windows could not say).
pub fn now() -> Option<MediaView> {
    win::now()
}

/// The picture of the last song that had one, as a `data:` URL.
pub fn art() -> Option<String> {
    win::art()
}

#[cfg(windows)]
mod win {
    use super::*;
    use std::collections::HashMap;
    use std::sync::Mutex;
    use windows::core::HSTRING;
    use windows::Media::Control::{
        GlobalSystemMediaTransportControlsSession as Session,
        GlobalSystemMediaTransportControlsSessionManager as Manager,
        GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status,
    };
    use windows::Storage::Streams::DataReader;

    fn session() -> windows::core::Result<Session> {
        Manager::RequestAsync()?.join()?.GetCurrentSession()
    }

    /// 100 ns ticks to ms, never negative.
    fn ms(ticks: i64) -> u64 {
        (ticks.max(0) / 10_000) as u64
    }

    /// Windows' clock (100 ns ticks since 1601), for "how long since the position was reported".
    fn now_ticks() -> i64 {
        let unix = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
        (unix.as_millis() as i64 + 11_644_473_600_000) * 10_000
    }

    pub fn now() -> Option<MediaView> {
        let s = session().ok()?;
        let props = s.TryGetMediaPropertiesAsync().ok()?.join().ok()?;
        let info = s.GetPlaybackInfo().ok()?;
        let c = info.Controls().ok()?;
        let playing = info.PlaybackStatus().ok() == Some(Status::Playing);
        let aumid = s.SourceAppUserModelId().map(|h| h.to_string()).unwrap_or_default();
        let (title, artist) = (props.Title().ok()?.to_string(), props.Artist().map(|a| a.to_string()).unwrap_or_default());
        let app = app_name(&aumid, display_name(&aumid));
        let (mut pos_ms, mut len_ms) = (None, None);
        if let Some(t) = s.GetTimelineProperties().ok().filter(|_| timeline_trusted(&aumid, &app)) {
            let start = t.StartTime().map(|d| d.Duration).unwrap_or(0);
            let len = ms(t.EndTime().map(|d| d.Duration).unwrap_or(0) - start);
            if len > 0 {
                let pos = ms(t.Position().map(|d| d.Duration).unwrap_or(0) - start);
                let since = ms(now_ticks() - t.LastUpdatedTime().map(|d| d.UniversalTime).unwrap_or_else(|_| now_ticks()));
                pos_ms = Some(position_ms(pos, since, playing, len));
                len_ms = Some(len);
            }
        }
        let art_id = art_for(&aumid, &title, &artist, &props);
        let base = MediaView {
            artist,
            app,
            art_id,
            playing,
            can_prev: c.IsPreviousEnabled().unwrap_or(false),
            can_toggle: c.IsPlayPauseToggleEnabled().unwrap_or(false),
            can_next: c.IsNextEnabled().unwrap_or(false),
            can_seek: len_ms.is_some() && c.IsPlaybackPositionEnabled().unwrap_or(false),
            pos_ms,
            len_ms,
            ..MediaView::default()
        };
        view(&title, base)
    }

    /// The last picture found: (song key, picture, its id). Ids start at 1; 0 means "no picture".
    static ART: Mutex<Option<(String, String, u32)>> = Mutex::new(None);

    /// The picture's id for this song, reading the picture once per song (same app, title and
    /// artist). The picture itself goes to the page through `art()` only when the id changes.
    fn art_for(aumid: &str, title: &str, artist: &str, props: &windows::Media::Control::GlobalSystemMediaTransportControlsSessionMediaProperties) -> u32 {
        let key = format!("{aumid}\n{title}\n{artist}");
        let mut last = ART.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((_, _, id)) = last.as_ref().filter(|(k, _, _)| *k == key) {
            return *id;
        }
        let art = (|| -> windows::core::Result<Option<String>> {
            let stream = props.Thumbnail()?.OpenReadAsync()?.join()?;
            let size = stream.Size()?;
            if size == 0 || size > ART_MAX as u64 {
                return Ok(None);
            }
            let reader = DataReader::CreateDataReader(&stream)?;
            let n = reader.LoadAsync(size as u32)?.join()? as usize;
            let mut buf = vec![0u8; n];
            reader.ReadBytes(&mut buf)?;
            Ok(art_url(&buf))
        })()
        .ok()
        .flatten();
        // Some players send the picture a moment after the song: no picture is not remembered, so
        // the next tick tries again.
        match art {
            Some(a) => {
                let id = last.as_ref().map_or(0, |l| l.2).wrapping_add(1).max(1);
                *last = Some((key, a, id));
                id
            }
            None => 0,
        }
    }

    #[cfg(test)]
    pub fn raw_timeline() -> String {
        let Ok(s) = session() else { return "no session".into() };
        let id = s.SourceAppUserModelId().map(|h| h.to_string()).unwrap_or_default();
        let Ok(t) = s.GetTimelineProperties() else { return format!("{id}: no timeline") };
        let d = |r: windows::core::Result<windows::Foundation::TimeSpan>| r.map(|x| x.Duration).unwrap_or(-1);
        format!(
            "{id}: start={} end={} min_seek={} max_seek={} pos={} updated_ago_ms={}",
            d(t.StartTime()), d(t.EndTime()), d(t.MinSeekTime()), d(t.MaxSeekTime()), d(t.Position()),
            (now_ticks() - t.LastUpdatedTime().map(|x| x.UniversalTime).unwrap_or(0)) / 10_000
        )
    }

    pub fn art() -> Option<String> {
        ART.lock().unwrap_or_else(|e| e.into_inner()).as_ref().map(|l| l.1.clone())
    }

    /// Windows' name for an app id, from the Start menu's app list; cached per id.
    fn display_name(aumid: &str) -> Option<String> {
        use windows::Win32::System::Com::{CoInitializeEx, CoTaskMemFree, COINIT_MULTITHREADED};
        use windows::Win32::UI::Shell::{IShellItem, SHCreateItemFromParsingName, SIGDN_NORMALDISPLAY};
        static NAMES: Mutex<Option<HashMap<String, Option<String>>>> = Mutex::new(None);
        let mut names = NAMES.lock().unwrap_or_else(|e| e.into_inner());
        let names = names.get_or_insert_with(HashMap::new);
        if let Some(n) = names.get(aumid) {
            return n.clone();
        }
        let name = unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED); // S_FALSE when this thread already is
            SHCreateItemFromParsingName::<_, _, IShellItem>(&HSTRING::from(format!("shell:AppsFolder\\{aumid}")), None)
                .and_then(|item| item.GetDisplayName(SIGDN_NORMALDISPLAY))
                .ok()
                .map(|p| {
                    let s = p.to_string().unwrap_or_default();
                    CoTaskMemFree(Some(p.0 as *const _));
                    s
                })
        };
        names.insert(aumid.to_string(), name.clone());
        name
    }

    pub fn control(action: &str) -> Result<(), String> {
        let s = session().map_err(|e| e.to_string())?;
        let op = match action {
            "prev" => s.TrySkipPreviousAsync(),
            "next" => s.TrySkipNextAsync(),
            _ => s.TryTogglePlayPauseAsync(),
        };
        match op.and_then(|o| o.join()) {
            Ok(true) => Ok(()),
            Ok(false) => Err("the player refused".into()),
            Err(e) => Err(e.to_string()),
        }
    }

    pub fn seek(ms: u64) -> Result<(), String> {
        let s = session().map_err(|e| e.to_string())?;
        let start = s.GetTimelineProperties().and_then(|t| t.StartTime()).map(|d| d.Duration).unwrap_or(0);
        match s.TryChangePlaybackPositionAsync(seek_ticks(ms, start)).and_then(|o| o.join()) {
            Ok(true) => Ok(()),
            Ok(false) => Err("the player refused".into()),
            Err(e) => Err(e.to_string()),
        }
    }
}

#[cfg(not(windows))]
mod win {
    use super::MediaView;
    pub fn now() -> Option<MediaView> { None }
    pub fn control(_: &str) -> Result<(), String> { Err("Windows only".into()) }
    pub fn seek(_: u64) -> Result<(), String> { Err("Windows only".into()) }
    pub fn art() -> Option<String> { None }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blank_title_hides() {
        assert_eq!(view("  ", MediaView::default()), None);
    }

    #[test]
    fn title_is_trimmed() {
        assert_eq!(view(" Lagu Rindu ", MediaView::default()).unwrap().title, "Lagu Rindu");
    }

    #[test]
    fn position_moves_only_while_playing() {
        assert_eq!(position_ms(60_000, 1_500, true, 225_000), 61_500);
        assert_eq!(position_ms(60_000, 1_500, false, 225_000), 60_000);
        assert_eq!(position_ms(224_000, 5_000, true, 225_000), 225_000);
    }

    #[test]
    fn art_types() {
        assert!(art_url(&[0x89, b'P', b'N', b'G', 1]).unwrap().starts_with("data:image/png;base64,"));
        assert!(art_url(&[0xFF, 0xD8, 0xFF, 1]).unwrap().starts_with("data:image/jpeg;base64,"));
        assert_eq!(art_url(b"GIF89a"), None);
        assert_eq!(art_url(&[]), None);
        assert_eq!(art_url(&vec![0xFF; 600_000]), None);
    }

    #[test]
    fn art_base64() {
        assert_eq!(art_url(&[0xFF, 0xD8, 0xFF]).unwrap(), "data:image/jpeg;base64,/9j/");
        // padding: 4 bytes -> 8 chars with ==
        assert_eq!(art_url(&[0xFF, 0xD8, 0xFF, 0xE0]).unwrap(), "data:image/jpeg;base64,/9j/4A==");
    }

    #[test]
    fn seek_counts_from_the_timeline_start() {
        assert_eq!(seek_ticks(60_000, 0), 600_000_000);
        assert_eq!(seek_ticks(60_000, 50_000_000), 650_000_000);
    }

    #[test]
    fn apple_music_web_times_are_not_trusted() {
        assert!(!timeline_trusted("Chrome._crx_blgdilankhlgpdndahbehalgkh", "Apple Music"));
        assert!(!timeline_trusted("MSEdge._crx_abc", "Apple Music"));
        assert!(timeline_trusted("AppleInc.AppleMusicWin_nzyj5cx40ttqa!App", "Apple Music")); // the Store app
        assert!(timeline_trusted("Chrome._crx_cinhimbnkkaeohfgghhklpknlkffjgod", "YouTube Music"));
        assert!(timeline_trusted("Chrome", "Google Chrome"));
    }

    #[test]
    fn display_name_wins() {
        assert_eq!(app_name("Chrome._crx_cinhimbnkkaeohfgghhklpknlkffjgod", Some("YouTube Music".into())), "YouTube Music");
    }

    #[test]
    fn exe_id_is_trimmed() {
        assert_eq!(app_name("Spotify.exe", None), "Spotify");
        assert_eq!(app_name(r"C:\x\Foo.EXE", Some(String::new())), "Foo");
    }

    #[cfg(windows)]
    #[test]
    #[ignore] // reads the real player: cargo test print_now_playing -- --ignored --nocapture
    fn print_now_playing() {
        let v = now();
        println!("{v:?} art {:?} chars", art().map(|a| a.len()));
        println!("RAW {}", win::raw_timeline());
    }

    #[test]
    fn unknown_action_errs() {
        assert!(control("stop").is_err());
    }
}
