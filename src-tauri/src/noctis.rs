//! Noctis (noctisapp.cc), the owner's music player, through its Local API (lyrics design): plain
//! HTTP on 127.0.0.1 only, with the token Noctis writes to its discovery file. Off unless the
//! user turns the API on in Noctis.

use crate::lyrics::Line;
use serde::Deserialize;
use std::io::{Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpStream};
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{Duration, Instant};

pub struct Api {
    pub port: u16,
    pub token: String,
}

/// `local-api.json` in Noctis's data folder (`NOCTIS_DATA_DIR` wins, as in Noctis).
pub fn discovery_path() -> Option<PathBuf> {
    let dir = match std::env::var_os("NOCTIS_DATA_DIR") {
        Some(d) => PathBuf::from(d),
        None if cfg!(windows) => PathBuf::from(std::env::var_os("APPDATA")?).join("Noctis"),
        None => std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))?
            .join("Noctis"),
    };
    Some(dir.join("local-api.json"))
}

/// The port and token, only while Noctis says the API runs (after a crash it may still say so:
/// the connection is then refused quickly).
pub fn read_api(json: &str) -> Option<Api> {
    #[derive(Deserialize)]
    struct File {
        running: bool,
        port: Option<u16>,
        token: Option<String>,
    }
    let f: File = serde_json::from_str(json).ok()?;
    let token = f.token.filter(|t| t.len() == 64 && t.chars().all(|c| c.is_ascii_hexdigit()))?;
    f.running.then_some(Api { port: f.port?, token })
}

/// A body bigger than this is not Noctis.
const BODY_MAX: u64 = 1 << 20;

/// Longest a whole request may take, so no process on that port can hold the lyrics tick.
const DEADLINE: Duration = Duration::from_millis(1500);

/// One GET to Noctis (one request per connection, as its API wants); the body only on 200. Stops
/// reading once the body's `Content-Length` has arrived, in case the connection stays open.
pub fn get(api: &Api, path: &str) -> Option<String> {
    let end = Instant::now() + DEADLINE;
    let addr = SocketAddr::from((Ipv4Addr::LOCALHOST, api.port));
    let mut s = TcpStream::connect_timeout(&addr, Duration::from_millis(300)).ok()?;
    s.set_write_timeout(Some(Duration::from_secs(1))).ok()?;
    let req = format!("GET /api/v1{path} HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nAuthorization: Bearer {}\r\nConnection: close\r\n\r\n", api.port, api.token);
    s.write_all(req.as_bytes()).ok()?;
    let mut raw = Vec::new();
    let mut buf = [0u8; 8192];
    loop {
        let left = end.checked_duration_since(Instant::now()).filter(|d| !d.is_zero())?;
        s.set_read_timeout(Some(left)).ok()?;
        let n = s.read(&mut buf).ok()?;
        raw.extend_from_slice(&buf[..n]);
        if raw.len() as u64 > BODY_MAX {
            return None;
        }
        if n == 0 || body_done(&raw) {
            break;
        }
    }
    let text = String::from_utf8(raw).ok()?;
    let (head, body) = text.split_once("\r\n\r\n")?;
    let status = head.lines().next()?;
    if status.split_whitespace().nth(1) != Some("200") || head.to_ascii_lowercase().contains("transfer-encoding: chunked") {
        return None;
    }
    Some(match content_length(head) {
        Some(n) => body.get(..n)?.to_string(),
        None => body.to_string(),
    })
}

fn content_length(head: &str) -> Option<usize> {
    head.lines().find_map(|l| {
        let (k, v) = l.split_once(':')?;
        k.trim().eq_ignore_ascii_case("content-length").then(|| v.trim().parse::<usize>().ok()).flatten()
    })
}

/// True once the headers and as many body bytes as `Content-Length` says have arrived.
fn body_done(raw: &[u8]) -> bool {
    let Some(at) = raw.windows(4).position(|w| w == b"\r\n\r\n") else { return false };
    let head = String::from_utf8_lossy(&raw[..at]);
    content_length(&head).is_some_and(|n| raw.len() >= at + 4 + n)
}

#[derive(Debug, Clone, PartialEq)]
pub struct NoctisNow {
    pub track_id: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub playing: bool,
    pub pos_ms: u64,
    pub len_ms: Option<u64>,
}

/// `/now-playing`; None when no track is loaded.
pub fn parse_now(body: &str) -> Option<NoctisNow> {
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Now {
        playing: bool,
        track_id: Option<String>,
        #[serde(default)]
        title: String,
        #[serde(default)]
        artists: Vec<String>,
        #[serde(default)]
        album: String,
        duration_ms: Option<u64>,
        #[serde(default)]
        position_ms: u64,
    }
    let n: Now = serde_json::from_str(body).ok()?;
    let track_id = n.track_id.filter(|t| !t.is_empty())?;
    Some(NoctisNow {
        track_id,
        title: n.title,
        artist: n.artists.join(", "),
        album: n.album,
        playing: n.playing,
        pos_ms: n.position_ms,
        len_ms: n.duration_ms.filter(|&d| d > 0),
    })
}

/// `/lyrics/current`: the timed lines, only when Noctis has synced lyrics for `track_id` (right
/// after a change it can still hold the last track's).
pub fn parse_lyrics(body: &str, track_id: &str) -> Option<Vec<Line>> {
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct L {
        start_ms: Option<u64>,
        #[serde(default)]
        text: String,
    }
    #[derive(Deserialize)]
    struct Lyrics {
        #[serde(rename = "trackId")]
        track_id: Option<String>,
        available: bool,
        #[serde(default)]
        synced: bool,
        #[serde(default)]
        lines: Vec<L>,
    }
    let l: Lyrics = serde_json::from_str(body).ok()?;
    let lines: Vec<Line> = l.lines.into_iter().filter_map(|x| Some(Line { ms: x.start_ms?, text: x.text.trim().to_string() })).collect();
    (l.available && l.synced && l.track_id.as_deref() == Some(track_id) && !lines.is_empty()).then_some(lines)
}

/// Noctis can find a track's lyrics a moment after it starts: a track without them is asked
/// again on each tick for this long.
const LATE_LYRICS: Duration = Duration::from_secs(10);

/// The last track and when it was first asked about.
static LAST: Mutex<Option<(String, Instant)>> = Mutex::new(None);

/// Noctis's track, its timed lines, and whether Noctis may still find them (its first 10 s);
/// None when the API is off, Noctis is closed or nothing is loaded. The lines are asked for on
/// every tick: Noctis can swap a song's lyrics for better ones while it plays.
pub fn now() -> Option<(NoctisNow, Option<Vec<Line>>, bool)> {
    now_from(&read_api(&std::fs::read_to_string(discovery_path()?).ok()?)?)
}

fn now_from(api: &Api) -> Option<(NoctisNow, Option<Vec<Line>>, bool)> {
    let n = parse_now(&get(api, "/now-playing")?)?;
    let first = {
        let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
        match last.as_ref().filter(|(id, _)| *id == n.track_id) {
            Some((_, at)) => *at,
            None => last.insert((n.track_id.clone(), Instant::now())).1,
        }
    };
    let lines = get(api, "/lyrics/current").and_then(|b| parse_lyrics(&b, &n.track_id));
    let waiting = lines.is_none() && first.elapsed() <= LATE_LYRICS;
    Some((n, lines, waiting))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;

    const TOKEN: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

    #[test]
    fn read_api_needs_running_port_token() {
        let ok = format!(r#"{{"apiVersion":1,"running":true,"port":9421,"token":"{TOKEN}","pid":1}}"#);
        let api = read_api(&ok).unwrap();
        assert_eq!((api.port, api.token.as_str()), (9421, TOKEN));
        assert!(read_api(&ok.replace("true", "false")).is_none());
        assert!(read_api(&ok.replace("9421", "null")).is_none());
        assert!(read_api(&ok.replace(TOKEN, "abc")).is_none());
        assert!(read_api(&ok.replace(TOKEN, &"z".repeat(64))).is_none());
        assert!(read_api("not json").is_none());
    }

    #[test]
    fn parse_now_playing() {
        let body = r#"{"state":"playing","playing":true,"track":{},"title":"Song","artists":["A","B"],"album":"Al","durationMs":225000,"positionMs":61500,"trackId":"t1"}"#;
        let n = parse_now(body).unwrap();
        assert_eq!(n, NoctisNow { track_id: "t1".into(), title: "Song".into(), artist: "A, B".into(), album: "Al".into(), playing: true, pos_ms: 61_500, len_ms: Some(225_000) });
        let paused = parse_now(&body.replace(r#""playing":true"#, r#""playing":false"#)).unwrap();
        assert!(!paused.playing);
        assert!(parse_now(r#"{"state":"stopped","playing":false,"track":null,"title":"","artists":[],"trackId":null}"#).is_none());
    }

    #[test]
    fn parse_lyrics_synced_only() {
        let two = r#"{"trackId":"t1","available":true,"synced":true,"lines":[{"startMs":1000,"endMs":2000,"text":"a","words":null},{"startMs":null,"text":"x"},{"startMs":2000,"text":"b"}]}"#;
        assert_eq!(parse_lyrics(two, "t1"), Some(vec![Line { ms: 1000, text: "a".into() }, Line { ms: 2000, text: "b".into() }]));
        assert_eq!(parse_lyrics(&two.replace(r#""synced":true"#, r#""synced":false"#), "t1"), None);
        assert_eq!(parse_lyrics(r#"{"trackId":"t1","available":false}"#, "t1"), None);
        assert_eq!(parse_lyrics(two, "t2"), None); // the last track's lines, still held a moment after a change
    }

    /// A one-request server on a free port; returns the port and the request it saw.
    fn serve(reply: &'static str) -> (u16, std::thread::JoinHandle<String>) {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = l.local_addr().unwrap().port();
        let h = std::thread::spawn(move || {
            let (mut s, _) = l.accept().unwrap();
            let mut buf = [0u8; 4096];
            let n = s.read(&mut buf).unwrap();
            s.write_all(reply.as_bytes()).unwrap();
            String::from_utf8_lossy(&buf[..n]).into_owned()
        });
        (port, h)
    }

    #[test]
    fn get_reads_body_from_local_server() {
        let (port, h) = serve("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: 2\r\nConnection: close\r\n\r\n{}");
        let api = Api { port, token: TOKEN.into() };
        assert_eq!(get(&api, "/status").as_deref(), Some("{}"));
        let req = h.join().unwrap();
        assert!(req.starts_with("GET /api/v1/status HTTP/1.1\r\n"));
        assert!(req.contains(&format!("\r\nHost: 127.0.0.1:{port}\r\n")));
        assert!(req.contains(&format!("\r\nAuthorization: Bearer {TOKEN}\r\n")));
        assert!(req.contains("\r\nConnection: close\r\n"));
    }

    #[test]
    fn get_stops_at_content_length() {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = l.local_addr().unwrap().port();
        let h = std::thread::spawn(move || {
            let (mut s, _) = l.accept().unwrap();
            let mut buf = [0u8; 4096];
            let _ = s.read(&mut buf).unwrap();
            s.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\n{}").unwrap();
            std::thread::sleep(std::time::Duration::from_millis(2500)); // keeps the connection open
        });
        let t = std::time::Instant::now();
        assert_eq!(get(&Api { port, token: TOKEN.into() }, "/status").as_deref(), Some("{}"));
        assert!(t.elapsed() < std::time::Duration::from_millis(600));
        h.join().unwrap();
    }

    #[test]
    fn get_refuses_non_200() {
        let (port, h) = serve("HTTP/1.1 401 Unauthorized\r\nContent-Length: 2\r\n\r\n{}");
        assert_eq!(get(&Api { port, token: TOKEN.into() }, "/status"), None);
        h.join().unwrap();
    }

    /// Answers each request in turn with one of `bodies` (200 OK, JSON).
    fn serve_many(bodies: Vec<&'static str>) -> (u16, std::thread::JoinHandle<()>) {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = l.local_addr().unwrap().port();
        let h = std::thread::spawn(move || {
            for body in bodies {
                let (mut s, _) = l.accept().unwrap();
                let mut buf = [0u8; 4096];
                let _ = s.read(&mut buf).unwrap();
                let reply = format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
                s.write_all(reply.as_bytes()).unwrap();
            }
        });
        (port, h)
    }

    #[test]
    fn replaced_lyrics_reach_the_notch() {
        // Noctis first gives one set of lines for the song, then swaps in better ones (owner's
        // "Sampaikan Ke Kawan": the notch kept the first set while Noctis showed the second).
        let now = r#"{"playing":true,"trackId":"song-1","title":"t","artists":["a"],"positionMs":5000}"#;
        let first = r#"{"trackId":"song-1","available":true,"synced":true,"lines":[{"startMs":1000,"text":"old"}]}"#;
        let second = r#"{"trackId":"song-1","available":true,"synced":true,"lines":[{"startMs":1000,"text":"new"}]}"#;
        let (port, h) = serve_many(vec![now, first, now, second]);
        let api = Api { port, token: TOKEN.into() };
        assert_eq!(now_from(&api).unwrap().1.unwrap()[0].text, "old");
        assert_eq!(now_from(&api).unwrap().1.unwrap()[0].text, "new");
        h.join().unwrap();
    }

    #[test]
    fn noctis_refused_is_none_fast() {
        let port = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port(); // dropped: nothing listens
        let t = std::time::Instant::now();
        assert_eq!(get(&Api { port, token: TOKEN.into() }, "/status"), None);
        assert!(t.elapsed() < std::time::Duration::from_millis(500));
    }
}
