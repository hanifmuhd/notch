//! Lyrics at the notch (lyrics design): timed lines from LRCLIB (lrclib.net, free, no key)
//! through curl, kept per song on disk. Only the title, artist, album and length leave the PC.

use crate::source::{Runner, CURL};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::io;
use std::path::Path;
use std::time::Duration;

/// One timed line: when it starts, in ms from the song's start. An empty text marks a pause.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Line {
    pub ms: u64,
    pub text: String,
}

/// `[mm:ss.xx]` or `[mm:ss]` in ms; None for tags such as `[ar:Name]`.
fn stamp(tag: &str) -> Option<u64> {
    let (m, s) = tag.split_once(':')?;
    let m: u64 = m.trim().parse().ok()?;
    let (whole, frac) = s.split_once('.').unwrap_or((s, ""));
    let whole: u64 = whole.trim().parse().ok()?;
    if whole >= 60 || !frac.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    // ".5" is 500 ms, ".50" 500, ".500" 500
    let frac_ms = format!("{frac:0<3}").get(..3)?.parse::<u64>().ok()?;
    Some((m * 60 + whole) * 1000 + frac_ms)
}

/// LRC text in timed lines, sorted. A line with several stamps repeats; `[offset:+n]` moves every
/// line n ms earlier (the LRC rule); other tags and untimed lines are skipped.
pub fn parse_lrc(lrc: &str) -> Vec<Line> {
    let mut offset: i64 = 0;
    let mut out = Vec::new();
    for raw in lrc.lines() {
        let mut rest = raw.trim();
        let mut stamps = Vec::new();
        while let Some(after) = rest.strip_prefix('[') {
            let Some((tag, tail)) = after.split_once(']') else { break };
            if let Some(ms) = stamp(tag) {
                stamps.push(ms);
            } else if let Some(v) = tag.strip_prefix("offset:") {
                offset = v.trim().parse().unwrap_or(0);
            }
            rest = tail;
        }
        let text = rest.trim();
        for ms in stamps {
            out.push(Line { ms: (ms as i64 - offset).max(0) as u64, text: text.to_string() });
        }
    }
    out.sort_by_key(|l| l.ms);
    out
}

/// What is asked of LRCLIB: the player's own words, and the length when the player gives it.
#[derive(Clone, Copy)]
pub struct Song<'a> {
    pub title: &'a str,
    pub artist: &'a str,
    pub album: &'a str,
    pub len_ms: Option<u64>,
}

/// The cache key: the same song from any player, whatever its capitals.
pub fn song_key(s: &Song) -> String {
    let len = s.len_ms.map(|ms| (ms / 1000).to_string()).unwrap_or_default();
    format!("{}\n{}\n{len}", s.title.trim().to_lowercase(), s.artist.trim().to_lowercase())
}

#[derive(Deserialize)]
struct Found {
    #[serde(rename = "syncedLyrics")]
    synced: Option<String>,
}

fn timed(found: Option<Found>) -> Option<Vec<Line>> {
    let lines = parse_lrc(&found?.synced?);
    (!lines.is_empty()).then_some(lines)
}

/// Timed lines for a song from LRCLIB: the exact match by length first, then a search by title
/// and artist (a player that gives no length, or a length LRCLIB does not have). Ok(None) when no
/// result has timed lines; Err when LRCLIB could not be reached, so the miss is not kept.
pub fn lrclib(runner: &dyn Runner, s: &Song) -> Result<Option<Vec<Line>>, ()> {
    let ask = |endpoint: &str, with_len: bool| -> Option<String> {
        let mut params = vec![format!("track_name={}", s.title.trim()), format!("artist_name={}", s.artist.trim())];
        if !s.album.trim().is_empty() {
            params.push(format!("album_name={}", s.album.trim()));
        }
        if let (true, Some(ms)) = (with_len, s.len_ms) {
            params.push(format!("duration={}", ms / 1000));
        }
        let url = format!("https://lrclib.net/api/{endpoint}");
        let mut args = vec!["-s", "-f", "-m", "10", "-A", "ClaudeNotch", "-G"];
        for p in &params {
            args.extend(["--data-urlencode", p.as_str()]);
        }
        args.push(&url);
        runner.run(CURL, &args, Duration::from_secs(12)).ok()
    };
    if s.len_ms.is_some() {
        // a song LRCLIB does not have answers 404, which curl -f reports as a failure: not an error here
        if let Some(lines) = ask("get", true).and_then(|b| timed(serde_json::from_str(&b).ok())) {
            return Ok(Some(lines));
        }
    }
    let list: Vec<Found> = serde_json::from_str(&ask("search", false).ok_or(())?).map_err(|_| ())?;
    Ok(list.into_iter().find_map(|f| timed(Some(f))))
}

/// A "none found" is asked again after this long: lyrics get added to LRCLIB over time.
const RETRY_NONE_S: i64 = 86_400;
/// Songs kept, as Navi does; the oldest goes first.
const KEEP: usize = 400;

#[derive(Serialize, Deserialize, Clone)]
struct Entry {
    at: i64,
    lines: Option<Vec<Line>>,
}

/// Each song's lines (or "none found") with when they were fetched, in `lyrics-cache.json`.
#[derive(Serialize, Deserialize, Default)]
pub struct Cache(HashMap<String, Entry>);

impl Cache {
    /// A missing or broken file is an empty cache.
    pub fn load(path: &Path) -> Cache {
        std::fs::read_to_string(path).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
    }

    /// Some(lines or None) when known; None when not cached or a "none found" is old enough to ask again.
    pub fn get(&self, key: &str, now_s: i64) -> Option<Option<Vec<Line>>> {
        let e = self.0.get(key)?;
        (e.lines.is_some() || now_s - e.at < RETRY_NONE_S).then(|| e.lines.clone())
    }

    pub fn put(&mut self, key: String, lines: Option<Vec<Line>>, now_s: i64) {
        self.0.insert(key, Entry { at: now_s, lines });
        while self.0.len() > KEEP {
            let Some(oldest) = self.0.iter().min_by_key(|(_, e)| e.at).map(|(k, _)| k.clone()) else { break };
            self.0.remove(&oldest);
        }
    }

    pub fn save(&self, path: &Path) -> io::Result<()> {
        crate::settings::write_atomic(path, &serde_json::to_string(self).map_err(io::Error::other)?)
    }
}

/// The lines the page shows: the song they belong to and an id that changes with them, so the
/// page asks for them only when the id changes (like the album picture's `art_id`).
#[derive(Default)]
pub struct Current {
    song: String,
    pub lines: Vec<Line>,
    id: u32,
}

impl Current {
    /// Takes a song's lines (None: none found yet) and gives their id; 0 means no lines.
    pub fn set(&mut self, song: &str, lines: Option<Vec<Line>>) -> u32 {
        let Some(lines) = lines else {
            self.song.clear();
            self.lines.clear();
            return 0;
        };
        if self.id == 0 || self.song != song || self.lines != lines {
            self.id = self.id.wrapping_add(1).max(1);
            self.song = song.to_string();
            self.lines = lines;
        }
        self.id
    }
}

/// What the page needs every tick: the song, whether it plays, where it is when the player says
/// (None: the page counts from the song's start), and which lines go with it.
#[derive(Serialize, Debug)]
pub struct LyricsNow {
    pub song: String,
    pub playing: bool,
    pub pos_ms: Option<u64>,
    pub lines_id: u32,
    /// What Settings tells the owner: "found", "looking", "none", "offline" or "paused".
    pub status: &'static str,
}

static CURRENT: std::sync::Mutex<Option<Current>> = std::sync::Mutex::new(None);
static CACHE: std::sync::Mutex<Option<Cache>> = std::sync::Mutex::new(None);
static LOOKUPS: std::sync::Mutex<Option<Lookups>> = std::sync::Mutex::new(None);

/// A song's words owned, for a lookup that runs on its own thread.
#[derive(Clone)]
pub struct Owned {
    pub title: String,
    pub artist: String,
    pub album: String,
    pub len_ms: Option<u64>,
}

impl Owned {
    pub fn as_song(&self) -> Song<'_> {
        Song { title: &self.title, artist: &self.artist, album: &self.album, len_ms: self.len_ms }
    }
}

/// After LRCLIB could not be reached for a song, it is not asked again for this long, so an
/// offline PC (or an LRCLIB outage) does not start curl on every tick.
const BACKOFF_S: i64 = 60;

/// Which songs are being looked up now, and when a lookup last failed.
#[derive(Default)]
pub struct Lookups {
    running: std::collections::HashSet<String>,
    failed: HashMap<String, i64>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Begin {
    /// Start a lookup now.
    Now,
    Running,
    /// LRCLIB was not reached a moment ago; wait out the backoff.
    Failed,
}

impl Lookups {
    /// Whether a lookup for `key` starts now; one runs at a time, none right after a failure.
    pub fn begin(&mut self, key: &str, now_s: i64) -> Begin {
        if self.running.contains(key) {
            return Begin::Running;
        }
        if self.failed.get(key).is_some_and(|&at| now_s - at < BACKOFF_S) {
            return Begin::Failed;
        }
        self.failed.remove(key);
        self.running.insert(key.to_string());
        Begin::Now
    }

    pub fn done(&mut self, key: &str, reached: bool, now_s: i64) {
        self.running.remove(key);
        if !reached {
            self.failed.insert(key.to_string(), now_s);
        }
    }
}

/// Asks LRCLIB and keeps the answer in `cache` and its file; false when LRCLIB was not reached.
pub fn fetch_into(runner: &dyn Runner, cache: &std::sync::Mutex<Option<Cache>>, path: &Path, song: &Owned, now_s: i64) -> bool {
    let Ok(found) = lrclib(runner, &song.as_song()) else { return false };
    let mut cache = cache.lock().unwrap_or_else(|e| e.into_inner());
    let cache = cache.get_or_insert_with(|| Cache::load(path));
    cache.put(song_key(&song.as_song()), found, now_s);
    let _ = cache.save(path);
    true
}

/// A song's lines from the cache (`dir/lyrics-cache.json`). On a miss, and only when `ask` is
/// true, LRCLIB is asked on another thread so the tick answers at once; a later tick finds the
/// lines in the cache.
/// The status for a cache answer (`hit`) or, on a miss, for what the lookup did (None: not asked).
fn status(hit: Option<&Option<Vec<Line>>>, begin: Option<Begin>) -> &'static str {
    match (hit, begin) {
        (Some(Some(_)), _) => "found",
        (Some(None), _) => "none",
        (None, None) => "paused",
        (None, Some(Begin::Failed)) => "offline",
        (None, Some(_)) => "looking",
    }
}

fn lookup(dir: &Path, song: &Owned, ask: bool) -> (Option<Vec<Line>>, &'static str) {
    let key = song_key(&song.as_song());
    let path = dir.join("lyrics-cache.json");
    let now_s = chrono::Utc::now().timestamp();
    if let Some(hit) = CACHE.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_with(|| Cache::load(&path)).get(&key, now_s) {
        return (hit.clone(), status(Some(&hit), None));
    }
    if !ask {
        return (None, status(None, None));
    }
    let begin = LOOKUPS.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_with(Lookups::default).begin(&key, now_s);
    if begin == Begin::Now {
        let song = song.clone();
        std::thread::spawn(move || {
            let reached = fetch_into(&crate::source::SystemRunner, &CACHE, &path, &song, now_s);
            let end = chrono::Utc::now().timestamp();
            LOOKUPS.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_with(Lookups::default).done(&key, reached, end);
        });
    }
    (None, status(None, Some(begin)))
}

/// The playing song and its lyrics: Noctis when its Local API says it plays (its own lines and
/// exact position; LRCLIB only once Noctis has had its moment to find them), otherwise the player
/// Windows or MPRIS reports, with lines from LRCLIB. A paused song is only looked up in the cache,
/// so nothing is sent for a song nobody is playing.
pub fn now(dir: &Path) -> Option<LyricsNow> {
    let (song, playing, pos_ms, (lines, status)) = match crate::noctis::now().filter(|(n, _, _)| n.playing) {
        Some((n, lines, waiting)) => {
            let song = Owned { title: n.title, artist: n.artist, album: n.album, len_ms: n.len_ms };
            let found = match lines {
                Some(l) => (Some(l), "found"),
                // Noctis is still finding them: only the cache meanwhile.
                None if waiting => (lookup(dir, &song, false).0, "looking"),
                None => lookup(dir, &song, true),
            };
            (song, true, Some(n.pos_ms), found)
        }
        None => {
            let m = crate::media::now()?;
            let song = Owned { title: m.title, artist: m.artist, album: m.album, len_ms: m.len_ms };
            let lines = lookup(dir, &song, m.playing);
            (song, m.playing, m.pos_ms, lines)
        }
    };
    let key = song_key(&song.as_song());
    let status = if lines.is_some() { "found" } else { status };
    let lines_id = CURRENT.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_with(Current::default).set(&key, lines);
    Some(LyricsNow { song: key, playing, pos_ms, lines_id, status })
}

/// The lines of the last `now()`.
pub fn lines() -> Vec<Line> {
    CURRENT.lock().unwrap_or_else(|e| e.into_inner()).as_ref().map(|c| c.lines.clone()).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::source::{Runner, RunError};
    use std::cell::RefCell;

    fn l(ms: u64, text: &str) -> Line {
        Line { ms, text: text.into() }
    }

    #[test]
    fn parse_lrc_basic() {
        assert_eq!(parse_lrc("[00:01.50]a\n[00:03.00] b"), vec![l(1500, "a"), l(3000, "b")]);
    }

    #[test]
    fn parse_lrc_multi_stamp() {
        assert_eq!(parse_lrc("[00:12.00][01:30.00]chorus\n[00:20.00]v"), vec![l(12_000, "chorus"), l(20_000, "v"), l(90_000, "chorus")]);
    }

    #[test]
    fn parse_lrc_offset_and_tags() {
        assert_eq!(parse_lrc("[ar:X]\n[offset:500]\n[00:01.00]a"), vec![l(500, "a")]);
        assert_eq!(parse_lrc("[00:01.00]\n\n[00:02.00]b"), vec![l(1000, ""), l(2000, "b")]);
    }

    #[test]
    fn parse_lrc_three_digit_fraction() {
        assert_eq!(parse_lrc("[00:01.234]a\n[1:02]b"), vec![l(1234, "a"), l(62_000, "b")]);
    }

    /// Answers each call with the next reply, recording the arguments.
    struct Replies(RefCell<Vec<String>>, RefCell<Vec<Result<String, RunError>>>);
    impl Runner for Replies {
        fn run(&self, program: &str, args: &[&str], _t: std::time::Duration) -> Result<String, RunError> {
            self.0.borrow_mut().push(format!("{program} {}", args.join("|")));
            self.1.borrow_mut().remove(0)
        }
    }
    fn replies(r: &[&str]) -> Replies {
        Replies(RefCell::default(), RefCell::new(r.iter().map(|s| Ok(s.to_string())).collect()))
    }

    #[test]
    fn lrclib_args_encode_title() {
        let r = replies(&[r#"{"syncedLyrics":"[00:01.00]x"}"#]);
        let song = Song { title: "Rock & Roll #1", artist: "Siti Nurhaliza", album: "", len_ms: Some(201_400) };
        assert_eq!(lrclib(&r, &song), Ok(Some(vec![l(1000, "x")])));
        let call = r.0.borrow()[0].clone();
        assert_eq!(
            call,
            format!("{} -s|-f|-m|10|-A|ClaudeNotch|-G|--data-urlencode|track_name=Rock & Roll #1|--data-urlencode|artist_name=Siti Nurhaliza|--data-urlencode|duration=201|https://lrclib.net/api/get", crate::source::CURL)
        );
        let r = replies(&[r#"{"syncedLyrics":"[00:01.00]x"}"#]);
        let _ = lrclib(&r, &Song { album: "Live", ..song });
        assert!(r.0.borrow()[0].contains("|--data-urlencode|album_name=Live|"));
    }

    #[test]
    fn lrclib_falls_back_to_search() {
        let r = replies(&[r#"{"syncedLyrics":null}"#, r#"[{"syncedLyrics":null},{"syncedLyrics":"[00:01.00]x"}]"#]);
        let song = Song { title: "T", artist: "A", album: "", len_ms: Some(1000) };
        assert_eq!(lrclib(&r, &song), Ok(Some(vec![l(1000, "x")])));
        assert!(r.0.borrow()[1].ends_with("|https://lrclib.net/api/search"));
    }

    #[test]
    fn lrclib_miss_on_get_error_then_search() {
        let r = Replies(RefCell::default(), RefCell::new(vec![Err(RunError::Exit(22, String::new(), String::new())), Ok("[]".into())]));
        assert_eq!(lrclib(&r, &Song { title: "T", artist: "A", album: "", len_ms: Some(1000) }), Ok(None));
        assert_eq!(r.0.borrow().len(), 2);
    }

    #[test]
    fn lrclib_unreachable_is_not_none_found() {
        let r = Replies(RefCell::default(), RefCell::new(vec![Err(RunError::Exit(6, String::new(), String::new()))]));
        assert!(lrclib(&r, &Song { title: "T", artist: "A", album: "", len_ms: None }).is_err());
    }

    #[test]
    fn lookups_one_at_a_time_and_back_off_after_failure() {
        let mut q = Lookups::default();
        assert_eq!(q.begin("k", 0), Begin::Now);
        assert_ne!(q.begin("k", 1), Begin::Now); // still running
        q.done("k", false, 1);
        assert_ne!(q.begin("k", 30), Begin::Now); // failed a moment ago
        assert_eq!(q.begin("k", 62), Begin::Now);
        q.done("k", true, 62);
        assert_eq!(q.begin("k", 63), Begin::Now);
        assert_eq!(q.begin("other", 63), Begin::Now);
    }

    #[test]
    fn lookups_say_looking_then_offline_after_failure() {
        let mut q = Lookups::default();
        assert_eq!(q.begin("k", 0), Begin::Now);
        assert_eq!(q.begin("k", 1), Begin::Running);
        q.done("k", false, 1);
        assert_eq!(q.begin("k", 30), Begin::Failed);
        assert_eq!(q.begin("k", 62), Begin::Now);
    }

    #[test]
    fn status_names_what_settings_shows() {
        assert_eq!(status(Some(&Some(vec![l(0, "x")])), None), "found");
        assert_eq!(status(Some(&None), None), "none");
        assert_eq!(status(None, None), "paused");
        assert_eq!(status(None, Some(Begin::Now)), "looking");
        assert_eq!(status(None, Some(Begin::Running)), "looking");
        assert_eq!(status(None, Some(Begin::Failed)), "offline");
    }

    #[test]
    fn fetch_keeps_found_lines_and_skips_unreachable() {
        let dir = std::env::temp_dir().join(format!("notch-lyrics-fetch-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("lyrics-cache.json");
        let cache = std::sync::Mutex::new(None);
        let song = Owned { title: "T".into(), artist: "A".into(), album: String::new(), len_ms: None };
        assert!(fetch_into(&replies(&[r#"[{"syncedLyrics":"[00:01.00]x"}]"#]), &cache, &path, &song, 100));
        assert_eq!(Cache::load(&path).get(&song_key(&song.as_song()), 100), Some(Some(vec![l(1000, "x")])));
        let other = Owned { title: "U".into(), ..song };
        let down = Replies(RefCell::default(), RefCell::new(vec![Err(RunError::Timeout)]));
        assert!(!fetch_into(&down, &cache, &path, &other, 100));
        assert_eq!(Cache::load(&path).get(&song_key(&other.as_song()), 100), None);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn current_bumps_id_only_when_lines_change() {
        let mut c = Current::default();
        assert_eq!(c.set("s", None), 0);
        let a = c.set("s", Some(vec![l(0, "a")]));
        assert!(a > 0);
        assert_eq!(c.set("s", Some(vec![l(0, "a")])), a);
        let b = c.set("t", Some(vec![l(0, "a")]));
        assert!(b > a);
        assert_eq!(c.set("t", None), 0);
        assert_eq!(c.lines, Vec::<Line>::new());
    }

    #[test]
    fn lrclib_without_length_searches_only() {
        let r = replies(&[r#"[{"syncedLyrics":"[00:02.00]y"}]"#]);
        assert_eq!(lrclib(&r, &Song { title: "T", artist: "A", album: "", len_ms: None }), Ok(Some(vec![l(2000, "y")])));
        let calls = r.0.borrow();
        assert_eq!(calls.len(), 1);
        assert!(calls[0].ends_with("|https://lrclib.net/api/search") && !calls[0].contains("duration="));
    }

    #[test]
    fn song_key_ignores_case_and_partial_seconds() {
        let a = song_key(&Song { title: " Hello ", artist: "ADELE", album: "x", len_ms: Some(295_400) });
        assert_eq!(a, "hello\nadele\n295");
        assert_eq!(song_key(&Song { title: "Hello", artist: "Adele", album: "", len_ms: None }), "hello\nadele\n");
    }

    #[test]
    fn cache_keeps_400_and_retries_none() {
        let mut c = Cache::default();
        for i in 0..401 {
            c.put(format!("k{i}"), Some(vec![l(0, "a")]), i);
        }
        assert_eq!(c.get("k0", 500), None);
        assert_eq!(c.get("k400", 500), Some(Some(vec![l(0, "a")])));
        c.put("none".into(), None, 1000);
        assert_eq!(c.get("none", 1000 + 3600), Some(None));
        assert_eq!(c.get("none", 1000 + 86_401), None);
        let dir = std::env::temp_dir().join(format!("notch-lyrics-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("lyrics-cache.json");
        c.save(&path).unwrap();
        let back = Cache::load(&path);
        assert_eq!(back.get("k400", 500), Some(Some(vec![l(0, "a")])));
        assert_eq!(back.get("none", 1000), Some(None));
        assert_eq!(Cache::load(&dir.join("missing.json")).get("k400", 0), None);
        std::fs::remove_dir_all(&dir).ok();
    }
}
