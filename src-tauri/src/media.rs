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
    /// For lyrics (lyrics design): the album, and where the song is and how long it is; the
    /// times are None when the player gives no length or its times are not trusted.
    pub album: String,
    pub pos_ms: Option<u64>,
    pub len_ms: Option<u64>,
}

/// Where the song is now: the player's last reported position plus the time since, while playing.
pub fn position_ms(pos_ms: u64, since_update_ms: u64, playing: bool, len_ms: u64) -> u64 {
    let pos = if playing { pos_ms.saturating_add(since_update_ms) } else { pos_ms };
    pos.min(len_ms)
}

/// Whether a player's times are the song's. The Apple Music web app (installed from Chrome or
/// Edge) sends the time of its whole queue as one stream, and a jump freezes it (2026-12-03).
pub fn timeline_trusted(aumid: &str, app: &str) -> bool {
    !(aumid.contains("_crx_") && app == "Apple Music")
}

/// MPRIS times are in µs; never negative.
#[cfg_attr(windows, allow(dead_code))] // Linux only, tested on both
pub fn micros_ms(us: i64) -> u64 {
    (us.max(0) / 1000) as u64
}

/// The view for a session, or None when it has no title (a page playing with no song details).
pub fn view(title: &str, base: MediaView) -> Option<MediaView> {
    let title = title.trim();
    (!title.is_empty()).then(|| MediaView { title: title.to_string(), ..base })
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

/// Presses a button of the current player: "prev", "toggle" or "next".
pub fn control(action: &str) -> Result<(), String> {
    if !matches!(action, "prev" | "toggle" | "next") {
        return Err("unknown action".into());
    }
    win::control(action)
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

    pub fn now() -> Option<MediaView> {
        let s = session().ok()?;
        let props = s.TryGetMediaPropertiesAsync().ok()?.join().ok()?;
        let info = s.GetPlaybackInfo().ok()?;
        let c = info.Controls().ok()?;
        let playing = info.PlaybackStatus().ok() == Some(Status::Playing);
        let aumid = s.SourceAppUserModelId().map(|h| h.to_string()).unwrap_or_default();
        let (title, artist) = (props.Title().ok()?.to_string(), props.Artist().map(|a| a.to_string()).unwrap_or_default());
        let app = app_name(&aumid, display_name(&aumid));
        let art_id = art_for(&aumid, &title, &artist, &props);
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
        let base = MediaView {
            artist,
            app,
            art_id,
            playing,
            can_prev: c.IsPreviousEnabled().unwrap_or(false),
            can_toggle: c.IsPlayPauseToggleEnabled().unwrap_or(false),
            can_next: c.IsNextEnabled().unwrap_or(false),
            album: props.AlbumTitle().map(|a| a.to_string()).unwrap_or_default(),
            pos_ms,
            len_ms,
            ..MediaView::default()
        };
        view(&title, base)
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

}

/// Which MPRIS player the notch follows: the first one playing, else the first one paused (like
/// Windows' current session). `players` holds (bus name, PlaybackStatus).
#[cfg_attr(windows, allow(dead_code))] // Linux only, tested on both
pub fn pick(players: &[(String, String)]) -> Option<&str> {
    ["Playing", "Paused"]
        .iter()
        .find_map(|want| players.iter().find(|(_, st)| st == want))
        .map(|(name, _)| name.as_str())
}

/// A player's MPRIS name for the page: Ubuntu's snap Firefox says "Mozilla firefox_firefox".
#[cfg_attr(windows, allow(dead_code))] // Linux only, tested on both
pub fn player_name(identity: &str) -> String {
    let base = identity.split('_').next().unwrap_or(identity).trim();
    base.split(' ')
        .map(|w| {
            let mut c = w.chars();
            c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default()
        })
        .collect::<Vec<String>>()
        .join(" ")
}

/// A `file://` album picture's path; browsers write the picture to a local file.
#[cfg_attr(windows, allow(dead_code))] // Linux only, tested on both
pub fn file_url_path(url: &str) -> Option<String> {
    let rest = url.strip_prefix("file://")?;
    let (mut out, b) = (Vec::new(), rest.as_bytes());
    let mut i = 0;
    while i < b.len() {
        let hex = |j: usize| b.get(j).and_then(|c| (*c as char).to_digit(16));
        match (b[i], hex(i + 1), hex(i + 2)) {
            (b'%', Some(h), Some(l)) => { out.push((h * 16 + l) as u8); i += 3; }
            (c, _, _) => { out.push(c); i += 1; }
        }
    }
    String::from_utf8(out).ok().filter(|p| p.starts_with('/'))
}

/// Linux: the MPRIS players on the session bus (Spotify, browsers, Rhythmbox...). Named like the
/// Windows module so the three callers above stay the same.
#[cfg(target_os = "linux")]
mod win {
    use super::*;
    use std::collections::HashMap;
    use std::sync::Mutex;
    use zbus::blocking::{fdo::DBusProxy, proxy::Builder, Connection, Proxy};
    use zbus::proxy::CacheProperties;
    use zbus::zvariant::OwnedValue;

    const PATH: &str = "/org/mpris/MediaPlayer2";
    const PLAYER: &str = "org.mpris.MediaPlayer2.Player";

    /// The session bus, opened once; None when there is none (then nothing ever plays).
    fn bus() -> Option<Connection> {
        static BUS: Mutex<Option<Connection>> = Mutex::new(None);
        let mut b = BUS.lock().unwrap_or_else(|e| e.into_inner());
        if b.is_none() {
            *b = Connection::session().ok();
        }
        b.clone()
    }

    fn proxy<'a>(c: &Connection, name: &'a str, iface: &'a str) -> Option<Proxy<'a>> {
        Builder::new(c).destination(name).ok()?.path(PATH).ok()?.interface(iface).ok()?
            .cache_properties(CacheProperties::No).build().ok()
    }

    /// The player to show and to press buttons on.
    fn current(c: &Connection) -> Option<String> {
        let names = DBusProxy::new(c).ok()?.list_names().ok()?;
        let players: Vec<(String, String)> = names
            .iter()
            .map(|n| n.to_string())
            .filter(|n| n.starts_with("org.mpris.MediaPlayer2."))
            .filter_map(|n| {
                let st: String = proxy(c, &n, PLAYER)?.get_property("PlaybackStatus").ok()?;
                Some((n, st))
            })
            .collect();
        pick(&players).map(String::from)
    }

    fn text(meta: &HashMap<String, OwnedValue>, key: &str) -> String {
        meta.get(key).and_then(|v| String::try_from(v.try_clone().ok()?).ok()).unwrap_or_default()
    }

    pub fn now() -> Option<MediaView> {
        let c = bus()?;
        let name = current(&c)?;
        let p = proxy(&c, &name, PLAYER)?;
        let meta: HashMap<String, OwnedValue> = p.get_property("Metadata").ok()?;
        let title = text(&meta, "xesam:title");
        let artist = meta
            .get("xesam:artist")
            .and_then(|v| Vec::<String>::try_from(v.try_clone().ok()?).ok())
            .map(|a| a.join(", "))
            .unwrap_or_default();
        let flag = |k: &str| p.get_property::<bool>(k).unwrap_or(false);
        let app = proxy(&c, &name, "org.mpris.MediaPlayer2")
            .and_then(|m| m.get_property::<String>("Identity").ok())
            .map(|i| player_name(&i))
            .unwrap_or_else(|| name.trim_start_matches("org.mpris.MediaPlayer2.").to_string());
        // mpris:length is an i64 by the spec, but some players send a u64
        let len_ms = meta
            .get("mpris:length")
            .and_then(|v| i64::try_from(v.try_clone().ok()?).ok().or_else(|| u64::try_from(v.try_clone().ok()?).ok().map(|u| u as i64)))
            .map(micros_ms)
            .filter(|&l| l > 0);
        let pos_ms = len_ms.and_then(|l| p.get_property::<i64>("Position").ok().map(|us| micros_ms(us).min(l)));
        let base = MediaView {
            art_id: art_for(&name, &title, &artist, &text(&meta, "mpris:artUrl")),
            artist,
            app,
            playing: p.get_property::<String>("PlaybackStatus").ok().as_deref() == Some("Playing"),
            can_prev: flag("CanGoPrevious"),
            can_toggle: flag("CanPause") || flag("CanPlay"),
            can_next: flag("CanGoNext"),
            album: text(&meta, "xesam:album"),
            pos_ms,
            len_ms,
            ..MediaView::default()
        };
        view(&title, base)
    }

    /// The last picture found: (song key, picture, its id), as on Windows.
    static ART: Mutex<Option<(String, String, u32)>> = Mutex::new(None);

    /// Any app can name a picture file, so only plain files are read, and no more than a picture.
    fn read_art_file(path: &str) -> Option<Vec<u8>> {
        use std::io::Read;
        std::fs::metadata(path).ok().filter(|m| m.is_file())?; // before open: opening a pipe waits forever
        let mut bytes = Vec::new();
        std::fs::File::open(path).ok()?.take(ART_MAX as u64 + 1).read_to_end(&mut bytes).ok()?;
        Some(bytes)
    }

    #[test]
    fn art_files_are_plain_and_capped() {
        assert_eq!(read_art_file("/dev/zero"), None);
        assert_eq!(read_art_file("/"), None);
        assert_eq!(read_art_file("/no/such/file"), None);
        let big = std::env::temp_dir().join("notch-art-test.bin");
        std::fs::write(&big, vec![0u8; ART_MAX * 2]).unwrap();
        assert_eq!(read_art_file(&big.to_string_lossy()).map(|b| b.len()), Some(ART_MAX + 1)); // then refused as too big
        let _ = std::fs::remove_file(big);
    }

    fn art_for(player: &str, title: &str, artist: &str, url: &str) -> u32 {
        let key = format!("{player}\n{title}\n{artist}\n{url}");
        let mut last = ART.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((_, _, id)) = last.as_ref().filter(|(k, _, _)| *k == key) {
            return *id;
        }
        let bytes = if let Some(path) = file_url_path(url) {
            read_art_file(&path)
        } else if url.starts_with("https://") {
            // A link that failed is not fetched again for this song, so a player cannot make Notch
            // send a request every tick (security audit, MPRIS art).
            static FAILED: Mutex<Option<String>> = Mutex::new(None);
            let mut failed = FAILED.lock().unwrap_or_else(|e| e.into_inner());
            if failed.as_deref() == Some(key.as_str()) {
                return 0;
            }
            // Spotify gives a web link: fetched with the system curl, https only, size-capped.
            let got = std::process::Command::new(crate::source::CURL)
                .args(["-fsSLg", "--proto", "=https", "--max-time", "5", "--max-filesize", &ART_MAX.to_string(), "--", url])
                .stdin(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .output()
                .ok()
                .filter(|o| o.status.success())
                .map(|o| o.stdout)
                .filter(|b| art_url(b).is_some()); // a page that is not a picture failed too
            if got.is_none() {
                *failed = Some(key.clone());
            }
            got
        } else {
            None
        };
        match bytes.and_then(|b| art_url(&b)) {
            Some(a) => {
                let id = last.as_ref().map_or(0, |l| l.2).wrapping_add(1).max(1);
                *last = Some((key, a, id));
                id
            }
            None => 0, // not remembered: the next tick tries again
        }
    }

    pub fn art() -> Option<String> {
        ART.lock().unwrap_or_else(|e| e.into_inner()).as_ref().map(|l| l.1.clone())
    }

    pub fn control(action: &str) -> Result<(), String> {
        let c = bus().ok_or("no session bus")?;
        let name = current(&c).ok_or("nothing is playing")?;
        let p = proxy(&c, &name, PLAYER).ok_or("the player went away")?;
        let method = match action {
            "prev" => "Previous",
            "next" => "Next",
            _ => "PlayPause",
        };
        p.call_method(method, &()).map(|_| ()).map_err(|e| e.to_string())
    }
}

#[cfg(not(any(windows, target_os = "linux")))]
mod win {
    use super::MediaView;
    pub fn now() -> Option<MediaView> { None }
    pub fn control(_: &str) -> Result<(), String> { Err("not on this system".into()) }
    pub fn art() -> Option<String> { None }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn position_moves_only_while_playing() {
        assert_eq!(position_ms(60_000, 1_500, true, 225_000), 61_500);
        assert_eq!(position_ms(60_000, 1_500, false, 225_000), 60_000);
        assert_eq!(position_ms(224_000, 5_000, true, 225_000), 225_000);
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
    fn linux_position_from_micros() {
        assert_eq!(micros_ms(61_500_000), 61_500);
        assert_eq!(micros_ms(-5), 0);
    }

    #[test]
    fn follows_the_playing_player_then_a_paused_one() {
        let p = |v: &[(&str, &str)]| v.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect::<Vec<_>>();
        assert_eq!(pick(&p(&[("a", "Paused"), ("b", "Playing")])), Some("b"));
        assert_eq!(pick(&p(&[("a", "Stopped"), ("b", "Paused")])), Some("b"));
        assert_eq!(pick(&p(&[("a", "Stopped")])), None);
    }

    #[test]
    fn player_names() {
        assert_eq!(player_name("Mozilla firefox_firefox"), "Mozilla Firefox");
        assert_eq!(player_name("Spotify"), "Spotify");
        assert_eq!(player_name("Google Chrome"), "Google Chrome");
    }

    #[test]
    fn file_art_urls() {
        assert_eq!(file_url_path("file:///tmp/firefox-mpris/a%20b.png").as_deref(), Some("/tmp/firefox-mpris/a b.png"));
        assert_eq!(file_url_path("https://i.scdn.co/image/x"), None);
        assert_eq!(file_url_path("file://host/x"), None);
    }

    #[test]
    fn blank_title_hides() {
        assert_eq!(view("  ", MediaView::default()), None);
    }

    #[test]
    fn title_is_trimmed() {
        assert_eq!(view(" Lagu Rindu ", MediaView::default()).unwrap().title, "Lagu Rindu");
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
    }

    #[test]
    fn unknown_action_errs() {
        assert!(control("stop").is_err());
    }
}
