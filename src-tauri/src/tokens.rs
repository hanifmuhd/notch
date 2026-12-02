//! "This session by project" (session by project design): each project's share of the tokens
//! Claude Code used in the current 5-hour session, read from Claude Code's own local logs. Only
//! the numbers are kept: nothing of the conversation is stored or sent.

use chrono::{DateTime, Utc};
use serde::Serialize;
use std::collections::{HashMap, HashSet};
use std::io;
use std::path::{Path, PathBuf};

/// One reply's token use, as Claude Code logged it.
#[derive(Debug, Clone, PartialEq)]
pub struct Use {
    pub id: String,
    /// The folder the reply ran in, as logged.
    pub cwd: String,
    pub project: String,
    pub at: DateTime<Utc>,
    pub tokens: u64,
}

#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct Share {
    pub name: String,
    pub pct: u32,
}

/// The current session's totals per project, and how far each log file has been read.
#[derive(Default, Debug)]
pub struct Tally {
    pub start: Option<DateTime<Utc>>,
    totals: HashMap<String, u64>,
    seen: HashSet<String>,
    offsets: HashMap<PathBuf, u64>,
    /// Each folder's project: the nearest folder above it with a `.git`, looked up once.
    roots: HashMap<String, String>,
    /// Which project folder each shown name belongs to, so two folders called "app" stay apart.
    named: HashMap<String, PathBuf>,
}

/// Within this, Claude's printed reset times are the same session (they drift by minutes).
const SAME_WINDOW_MINUTES: i64 = 10;
/// The session window Claude's limit uses.
const WINDOW_HOURS: i64 = 5;
/// Projects shown by name; the rest are "Others".
const TOP: usize = 4;

/// A reply's token use, or None for any other line. Lines without "usage" are skipped before
/// parsing, so the conversation itself is never even decoded for most lines.
pub fn parse_line(line: &str) -> Option<Use> {
    if !line.contains("\"usage\"") {
        return None;
    }
    let v: serde_json::Value = serde_json::from_str(line).ok()?;
    let msg = v.get("message")?;
    let u = msg.get("usage")?;
    let n = |k: &str| u.get(k).and_then(serde_json::Value::as_u64).unwrap_or(0);
    let tokens = n("input_tokens") + n("cache_creation_input_tokens") + n("cache_read_input_tokens") + n("output_tokens");
    let id = msg.get("id").or_else(|| v.get("requestId")).or_else(|| v.get("uuid"))?.as_str()?.to_string();
    let at = v.get("timestamp")?.as_str()?.parse::<DateTime<Utc>>().ok()?;
    let cwd = v.get("cwd").and_then(serde_json::Value::as_str).unwrap_or("").to_string();
    let project = folder_name(&cwd);
    Some(Use { id, cwd, project, at, tokens })
}

/// The last folder of a path, Linux or Windows.
fn folder_name(cwd: &str) -> String {
    cwd.rsplit(['/', '\\']).find(|s| !s.is_empty()).unwrap_or("Claude").to_string()
}

impl Tally {
    /// Sets the session window by its start; a different session (not just a drifted time) starts
    /// the tally over, files included. True when it started over.
    pub fn window(&mut self, start: DateTime<Utc>) -> bool {
        if self.start.is_some_and(|s| (s - start).num_minutes().abs() <= SAME_WINDOW_MINUTES) {
            return false;
        }
        *self = Tally { start: Some(start), ..Tally::default() };
        true
    }

    /// Counts a reply once, if it falls in the window.
    pub fn add(&mut self, u: Use) {
        let inside = self.start.is_some_and(|s| u.at >= s && u.at < s + chrono::Duration::hours(WINDOW_HOURS));
        if inside && self.seen.insert(u.id) {
            *self.totals.entry(u.project).or_default() += u.tokens;
        }
    }

    /// A reply's project: the git project of the folder it ran in (Claude may `cd` into a
    /// subfolder), else that folder's name. `prefix` makes a WSL path reachable from Windows
    /// (`\\wsl.localhost\<distro>`); empty for Windows paths.
    pub fn project_of(&mut self, cwd: &str, prefix: &str) -> String {
        if let Some(p) = self.roots.get(cwd) {
            return p.clone();
        }
        let local = if prefix.is_empty() { PathBuf::from(cwd) } else { PathBuf::from(format!("{prefix}{}", cwd.replace('/', "\\"))) };
        let root = local.ancestors().take(8).find(|a| a.join(".git").exists()).map_or_else(|| local.clone(), Path::to_path_buf);
        let short = root.file_name().map_or_else(|| folder_name(cwd), |n| n.to_string_lossy().into_owned());
        // A second folder with a name already shown gets its parent's name in front: "home/app".
        let name = match self.named.get(&short) {
            Some(owner) if *owner != root => {
                let parent = root.parent().and_then(Path::file_name).map(|p| p.to_string_lossy().into_owned());
                parent.map_or_else(|| short.clone(), |p| format!("{p}/{short}"))
            }
            _ => short,
        };
        self.named.entry(name.clone()).or_insert(root);
        self.roots.insert(cwd.to_string(), name.clone());
        name
    }

    /// Reads a log from where the last read stopped, up to its last complete line (tests).
    #[cfg(test)]
    pub fn scan_file(&mut self, path: &Path) -> io::Result<()> {
        self.scan_file_in(path, "")
    }

    /// Reads a log from where the last read stopped, up to its last complete line.
    fn scan_file_in(&mut self, path: &Path, prefix: &str) -> io::Result<()> {
        use std::io::{BufRead, Seek, SeekFrom};
        let mut file = std::fs::File::open(path)?;
        let len = file.metadata()?.len();
        let mut at = self.offsets.get(path).copied().unwrap_or(0);
        if at > len {
            at = 0; // the file was replaced
        }
        file.seek(SeekFrom::Start(at))?;
        let mut reader = io::BufReader::new(file);
        let mut buf = Vec::new();
        loop {
            buf.clear();
            let n = reader.read_until(b'\n', &mut buf)?;
            if n == 0 || buf.last() != Some(&b'\n') {
                break; // end, or a line still being written: read it next time
            }
            at += n as u64;
            let Ok(text) = std::str::from_utf8(&buf) else { continue };
            if let Some(mut u) = parse_line(text) {
                if !u.cwd.is_empty() {
                    u.project = self.project_of(&u.cwd, prefix);
                }
                self.add(u);
            }
        }
        self.offsets.insert(path.to_path_buf(), at);
        Ok(())
    }

    /// Every `.jsonl` under a Claude `projects` folder changed since the window began.
    pub fn scan_dir(&mut self, dir: &Path) {
        let Some(start) = self.start else { return };
        let since: std::time::SystemTime = start.into();
        let fresh = |p: &Path| std::fs::metadata(p).and_then(|m| m.modified()).is_ok_and(|m| m >= since);
        let logs = |d: &Path| -> Vec<PathBuf> {
            std::fs::read_dir(d).map_or(Vec::new(), |rd| {
                rd.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "jsonl")).collect()
            })
        };
        // A WSL distro's logs hold Linux paths: reach them through the same \\wsl.localhost share.
        let text = dir.to_string_lossy();
        let prefix = text
            .strip_prefix(r"\\wsl.localhost\")
            .and_then(|rest| rest.split('\\').next())
            .map_or(String::new(), |distro| format!(r"\\wsl.localhost\{distro}"));
        let Ok(projects) = std::fs::read_dir(dir) else { return };
        for project in projects.flatten().map(|e| e.path()).filter(|p| p.is_dir()) {
            let mut files = logs(&project);
            // Claude's helper agents log under <session>/subagents/.
            if let Ok(entries) = std::fs::read_dir(&project) {
                for session in entries.flatten().map(|e| e.path()).filter(|p| p.is_dir()) {
                    files.extend(logs(&session.join("subagents")));
                }
            }
            for path in files.into_iter().filter(|p| fresh(p)) {
                if let Err(e) = self.scan_file_in(&path, &prefix) {
                    eprintln!("tokens: {}: {e}", path.display());
                }
            }
        }
    }

    /// Up to four projects by share, biggest first, then "Others"; whole percents summing to 100.
    pub fn shares(&self) -> Vec<Share> {
        let total: u64 = self.totals.values().sum();
        if total == 0 {
            return Vec::new();
        }
        let mut rows: Vec<(String, u64)> = self.totals.iter().map(|(k, v)| (k.clone(), *v)).collect();
        rows.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        if rows.len() > TOP {
            let rest: u64 = rows[TOP..].iter().map(|r| r.1).sum();
            rows.truncate(TOP);
            rows.push(("Others".into(), rest));
        }
        // Largest remainder, so the shown whole percents add up to 100.
        let exact: Vec<f64> = rows.iter().map(|r| r.1 as f64 * 100.0 / total as f64).collect();
        let mut pct: Vec<u32> = exact.iter().map(|e| e.floor() as u32).collect();
        let mut order: Vec<usize> = (0..rows.len()).collect();
        order.sort_by(|&a, &b| (exact[b] - exact[b].floor()).total_cmp(&(exact[a] - exact[a].floor())));
        for &i in order.iter().take((100 - pct.iter().sum::<u32>()) as usize) {
            pct[i] += 1;
        }
        rows.into_iter().zip(pct).map(|((name, _), pct)| Share { name, pct }).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{Duration, TimeZone};

    fn t(h: u32, m: u32) -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 12, 2, h, m, 0).unwrap()
    }
    fn line(id: &str, cwd: &str, at: DateTime<Utc>, out: u64) -> String {
        format!(
            r#"{{"type":"assistant","cwd":"{cwd}","timestamp":"{}","message":{{"id":"{id}","role":"assistant","content":[{{"type":"text","text":"a prompt or reply with \"usage\" in it"}}],"usage":{{"input_tokens":2,"cache_creation_input_tokens":100,"cache_read_input_tokens":1000,"output_tokens":{out}}}}}}}"#,
            at.to_rfc3339_opts(chrono::SecondsFormat::Millis, true)
        )
    }
    fn tally_at(start: DateTime<Utc>) -> Tally {
        let mut t = Tally::default();
        t.window(start);
        t
    }
    fn total(t: &Tally, project: &str) -> u64 {
        t.totals.get(project).copied().unwrap_or(0)
    }

    #[test]
    fn usage_line_is_parsed() {
        let u = parse_line(&line("m1", "/home/hanif/own/notch-project", t(10, 0), 98)).unwrap();
        assert_eq!(u, Use { id: "m1".into(), cwd: "/home/hanif/own/notch-project".into(), project: "notch-project".into(), at: t(10, 0), tokens: 1200 });
        let w = parse_line(&line("m2", r"C:\\Users\\hanif\\code\\notch", t(10, 0), 0)).unwrap();
        assert_eq!(w.project, "notch");
    }

    #[test]
    fn other_lines_are_ignored() {
        assert_eq!(parse_line(r#"{"type":"user","message":{"role":"user","content":"hi"}}"#), None);
        assert_eq!(parse_line("not json"), None);
        assert_eq!(parse_line(""), None);
    }

    #[test]
    fn outside_window_not_counted() {
        let mut tl = tally_at(t(10, 0));
        tl.add(parse_line(&line("m1", "/p/old", t(9, 59), 0)).unwrap());
        tl.add(parse_line(&line("m2", "/p/new", t(10, 1), 0)).unwrap());
        assert_eq!((total(&tl, "old"), total(&tl, "new")), (0, 1102));
    }

    #[test]
    fn same_message_counted_once() {
        let mut tl = tally_at(t(10, 0));
        for _ in 0..3 {
            tl.add(parse_line(&line("m1", "/p/a", t(10, 5), 0)).unwrap());
        }
        assert_eq!(total(&tl, "a"), 1102);
    }

    #[test]
    fn partial_last_line_waits() {
        let dir = std::env::temp_dir().join(format!("notch-tokens-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("s.jsonl");
        let full = line("m1", "/p/a", t(10, 5), 0);
        let half = line("m2", "/p/a", t(10, 6), 0);
        std::fs::write(&path, format!("{full}\n{}", &half[..40])).unwrap();
        let mut tl = tally_at(t(10, 0));
        tl.scan_file(&path).unwrap();
        assert_eq!(total(&tl, "a"), 1102);
        std::fs::write(&path, format!("{full}\n{half}\n")).unwrap(); // the writer finished the line
        tl.scan_file(&path).unwrap();
        tl.scan_file(&path).unwrap(); // nothing new
        assert_eq!(total(&tl, "a"), 2204);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A JSON-escaped path, for a test line's cwd.
    fn esc(p: &Path) -> String {
        p.to_string_lossy().replace('\\', "\\\\")
    }

    #[test]
    fn subagent_logs_are_read() {
        let dir = std::env::temp_dir().join(format!("notch-tokens-sub-{}", std::process::id()));
        let p = dir.join("-home-hanif-own");
        std::fs::create_dir_all(p.join("s1").join("subagents")).unwrap();
        // the files are written now, so the window is anchored to now (only fresh files are read)
        let start = Utc::now() - Duration::hours(1);
        std::fs::write(p.join("s1.jsonl"), format!("{}\n", line("m1", "/h/notch", start + Duration::minutes(5), 0))).unwrap();
        std::fs::write(p.join("s1").join("subagents").join("agent-a.jsonl"), format!("{}\n", line("m2", "/h/notch", start + Duration::minutes(6), 0))).unwrap();
        let mut tl = tally_at(start);
        tl.scan_dir(&dir);
        assert_eq!(total(&tl, "notch"), 2204);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_reply_counts_under_its_git_project() {
        let dir = std::env::temp_dir().join(format!("notch-tokens-git-{}", std::process::id()));
        let repo = dir.join("work").join("notch-project");
        std::fs::create_dir_all(repo.join(".git")).unwrap();
        std::fs::create_dir_all(repo.join("src")).unwrap();
        std::fs::create_dir_all(dir.join("loose").join("scratch")).unwrap();
        let mut tl = tally_at(t(10, 0));
        for (i, cwd) in [repo.clone(), repo.join("src"), dir.join("loose").join("scratch")].iter().enumerate() {
            let mut u = parse_line(&line(&format!("m{i}"), &esc(cwd), t(10, 5), 0)).unwrap();
            u.project = tl.project_of(&u.cwd, "");
            tl.add(u);
        }
        assert_eq!((total(&tl, "notch-project"), total(&tl, "src"), total(&tl, "scratch")), (2204, 0, 1102));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn same_named_projects_stay_apart() {
        let dir = std::env::temp_dir().join(format!("notch-tokens-same-{}", std::process::id()));
        for owner in ["work", "home"] {
            std::fs::create_dir_all(dir.join(owner).join("app").join(".git")).unwrap();
        }
        let mut tl = tally_at(t(10, 0));
        let first = tl.project_of(&dir.join("work").join("app").to_string_lossy(), "");
        let second = tl.project_of(&dir.join("home").join("app").to_string_lossy(), "");
        assert_eq!((first.as_str(), second.as_str()), ("app", "home/app"));
        // and each keeps its name
        assert_eq!(tl.project_of(&dir.join("work").join("app").join("src").to_string_lossy(), ""), "app");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn replies_after_the_window_are_not_counted() {
        let mut tl = tally_at(t(10, 0));
        tl.add(parse_line(&line("m1", "/p/a", t(15, 0), 0)).unwrap()); // the next session already
        assert_eq!(total(&tl, "a"), 0);
    }

    #[test]
    fn shares_top_four_and_others() {
        let mut tl = tally_at(t(10, 0));
        for (i, (p, out)) in [("a", 4898), ("b", 2898), ("c", 898), ("d", 398), ("e", 198), ("f", 98)].iter().enumerate() {
            tl.add(Use { id: format!("m{i}"), cwd: String::new(), project: (*p).into(), at: t(10, 1), tokens: out + 102 });
        }
        let s = tl.shares();
        let names: Vec<&str> = s.iter().map(|x| x.name.as_str()).collect();
        assert_eq!(names, ["a", "b", "c", "d", "Others"]);
        assert_eq!(s.iter().map(|x| x.pct).sum::<u32>(), 100);
        assert_eq!(s[0].pct, 50);
        assert!(tally_at(t(10, 0)).shares().is_empty());
    }

    #[test]
    fn new_window_starts_over() {
        let mut tl = tally_at(t(10, 0));
        tl.add(parse_line(&line("m1", "/p/a", t(10, 5), 0)).unwrap());
        assert!(!tl.window(t(10, 3))); // Claude's time drifts a few minutes: same session
        assert_eq!(total(&tl, "a"), 1102);
        assert!(tl.window(t(10, 0) + Duration::hours(5))); // the next session
        assert_eq!(total(&tl, "a"), 0);
    }
}
