//! Shared app state behind one mutex: last reading, alert memory, settings and the
//! single-flight flag. Pure logic only, so it is testable without Tauri.

use crate::alerts::{self, evaluate, AlertEvent, AlertState, Thresholds};
use crate::events::{HookEvent, Notice, Sessions};
use crate::settings::{self, Settings, SourcePref};
use crate::source::{detect_with, usage_command, wsl_running, RunError, Runner, Source, CLI_TIMEOUT};
use crate::usage::{looks_logged_out, parse_usage, UsageError, UsageReading};
use crate::view::{self, ViewModel};
use chrono::{DateTime, Local, Utc};
use std::io;
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard};

struct Inner {
    reading: Option<UsageReading>,
    last_ok: bool,
    /// Claude Code asked for /login on the latest check; cleared by the next good reading.
    logged_out: bool,
    /// Claude Code was found and asked but gave no reading: what it said (cleared by any other answer).
    problem: Option<String>,
    alerts: AlertState,
    alerts_path: PathBuf,
    /// One week % per day of the current week (usage history spec 5.1), kept in history.json.
    history: crate::history::History,
    history_path: PathBuf,
    /// Reset times of full limits, announced when they pass (back alert spec).
    back: crate::alerts::Back,
    /// Recent foreground changes (time, window), to find the window in front when a prompt was sent.
    fg_log: Vec<(DateTime<Utc>, isize)>,
    /// This session's tokens per project from Claude Code's logs (session by project design).
    tally: crate::tokens::Tally,
    /// The shares last shown, kept while a scan runs so the block does not flicker away.
    shown: Vec<crate::tokens::Share>,
    /// The WSL distro's Claude `projects` folder, once found, with the distro it belongs to.
    wsl_projects: Option<(String, PathBuf)>,
    /// When finding the WSL home last failed: it is tried again after half an hour, not every refresh.
    wsl_lookup_failed: Option<std::time::Instant>,
    /// The PC page's weather: the last forecast, and whether the last try failed.
    weather: Option<crate::weather::WeatherView>,
    weather_failed: bool,
    /// Apps using the microphone or camera now (capture thread).
    capture: Option<crate::capture::CaptureView>,
    weather_at: Option<std::time::Instant>,
    /// The window in front when each session's prompt was sent (jump spec): where it was typed.
    windows: std::collections::HashMap<String, isize>,
    /// Whether a noted window still exists (Win32 IsWindow; replaceable in tests).
    alive: fn(isize) -> bool,
    settings: Settings,
    settings_path: PathBuf,
    /// None = not looked for yet (never shown as "Claude not installed").
    source: Option<Source>,
    in_flight: bool,
    /// Set when a source change arrives mid-refresh; that refresh then runs once more.
    refresh_again: bool,
    /// Last window (HWND as isize) that had focus before the notch; 0 = none.
    prev_foreground: isize,
    /// Claude Code sessions that need you or finished (spec 5.2), from the hook events.
    sessions: Sessions,
    /// Cached JAKIM days for the chosen zone, and which prayer alerts already fired (saved).
    prayer_days: Vec<crate::prayer::Day>,
    prayer_fired: crate::prayer::Fired,
    prayer_fired_path: PathBuf,
}

pub struct AppState(Mutex<Inner>);

impl AppState {
    pub fn new(settings: Settings, settings_path: PathBuf) -> Self {
        let source = source_for(&settings.source);
        let alerts_path = settings_path.with_file_name("alerts.json");
        let history_path = settings_path.with_file_name("history.json");
        let prayer_fired_path = settings_path.with_file_name("prayer-fired.json");
        let prayer_fired = std::fs::read_to_string(&prayer_fired_path)
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default();
        AppState(Mutex::new(Inner {
            reading: None,
            last_ok: true,
            logged_out: false,
            problem: None,
            alerts: alerts::load(&alerts_path),
            alerts_path,
            history: crate::history::load(&history_path),
            history_path,
            back: Vec::new(),
            fg_log: Vec::new(),
            tally: crate::tokens::Tally::default(),
            shown: Vec::new(),
            wsl_projects: None,
            wsl_lookup_failed: None,
            weather: None,
            weather_failed: false,
            capture: None,
            weather_at: None,
            windows: std::collections::HashMap::new(),
            alive: window_alive,
            settings,
            settings_path,
            // Auto re-detects on the first refresh; explicit prefs resolve at once.
            source,
            in_flight: false,
            refresh_again: false,
            prev_foreground: 0,
            sessions: Sessions::default(),
            prayer_days: Vec::new(),
            prayer_fired,
            prayer_fired_path,
        }))
    }

    // A panic mid-refresh must not wedge the app, so a poisoned lock is still usable.
    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// True if the caller now owns the one refresh slot.
    pub fn try_start_refresh(&self) -> bool {
        let mut s = self.lock();
        !std::mem::replace(&mut s.in_flight, true)
    }

    /// A failed or logged-out fetch keeps the last reading and marks it stale.
    pub fn finish_refresh(&self, result: Fetched) -> Vec<AlertEvent> {
        let mut s = self.lock();
        s.last_ok = matches!(result, Fetched::Reading(_));
        s.problem = None;
        match result {
            Fetched::Reading(r) => {
                let inner = &mut *s;
                if crate::history::record(&mut inner.history, &r.week, r.fetched_at.with_timezone(&chrono::Local)) {
                    if let Err(e) = crate::history::save(&inner.history_path, &inner.history) {
                        eprintln!("history: save failed: {e}");
                    }
                }
                crate::alerts::track_back(&mut inner.back, &r, Utc::now());
                s.reading = Some(r);
                s.logged_out = false;
            }
            Fetched::LoggedOut => s.logged_out = true,
            Fetched::Broken(why) => s.problem = Some(why),
            Fetched::Failed => {}
        }
        s.in_flight = false;
        s.run_alerts()
    }

    pub fn view(&self, now: DateTime<Local>, announce: Option<String>) -> ViewModel {
        let s = self.lock();
        let mut vm = view::build(s.reading.as_ref(), s.last_ok, s.source.as_ref(), &s.settings, s.logged_out, now);
        vm.announce = announce;
        vm.refreshing = s.in_flight;
        if vm.pill == view::PillState::NoData {
            vm.problem = s.problem.clone(); // with older numbers on screen they just go stale
        }
        vm.sessions = s.sessions.rows();
        for row in &mut vm.sessions {
            row.can_jump = s.windows.get(&row.id).is_some_and(|h| (s.alive)(*h));
        }
        vm.attention = s.sessions.attention();
        vm.needs = s.sessions.needs();
        vm.pod = s.sessions.pod();
        if s.reading.as_ref().is_some_and(|r| r.session.resets_at.is_some()) {
            vm.projects = (!s.shown.is_empty()).then(|| s.shown.clone());
        }
        if s.settings.weather_on {
            vm.weather = s.weather.clone();
            vm.weather_note = match (&s.weather, s.weather_failed) {
                (_, true) => Some("Weather unavailable. Will retry.".into()),
                (None, false) => Some("Loading weather…".into()),
                _ => None,
            };
        }
        if s.settings.capture_dot {
            vm.capture = s.capture.clone();
        }
        if !s.logged_out {
            vm.history = s.reading.as_ref().and_then(|r| crate::history::view(&s.history, &r.week, now));
        }
        if s.settings.prayer_on {
            let place = crate::prayer_zones::ZONES
                .iter()
                .find(|(c, _)| *c == s.settings.prayer_zone)
                .map_or(s.settings.prayer_zone.as_str(), |(_, p)| *p);
            vm.prayer = Some(view::prayer_view(&s.prayer_days, now, place, &s.settings.prayer_zone));
        }
        vm
    }

    pub fn settings(&self) -> Settings {
        self.lock().settings.clone()
    }

    /// Settings and source read together so one refresh sees a consistent pair.
    pub fn snapshot(&self) -> (Settings, Option<Source>) {
        let s = self.lock();
        (s.settings.clone(), s.source.clone())
    }

    /// Stores a detection result only if the source preference it was made for is still current.
    pub fn set_detected(&self, pref: &SourcePref, found: Option<Source>) -> bool {
        let mut s = self.lock();
        let current = s.settings.source == *pref;
        if current {
            s.source = found;
        }
        current
    }

    /// True once if a source change arrived while a refresh was running.
    pub fn take_refresh_again(&self) -> bool {
        std::mem::take(&mut self.lock().refresh_again)
    }

    /// Clamps, writes the file and swaps the settings under one lock, so saves cannot interleave.
    /// Returns whether the source preference changed, plus any alert the new thresholds fire.
    /// A drag moves the notch: kept in memory until the drag ends and saves.
    pub fn set_shift(&self, top: bool, shift: i32) {
        let mut s = self.lock();
        if top { s.settings.shift_top = shift } else { s.settings.shift_taskbar = shift }
    }

    pub fn save_settings(&self, new: Settings) -> io::Result<(bool, Vec<AlertEvent>)> {
        let mut new = settings::clamp(new);
        let mut s = self.lock();
        if (s.settings.movable && !new.movable) || s.settings.screen != new.screen {
            // off: back to the usual place for good; another screen: its own usual place
            (new.shift_top, new.shift_taskbar) = (0, 0);
        } else {
            // only a drag moves the notch: the settings window's copy may be older than the last drag
            (new.shift_top, new.shift_taskbar) = (s.settings.shift_top, s.settings.shift_taskbar);
        }
        settings::save(&s.settings_path, &new)?;
        let source_changed = s.settings.source != new.source;
        if source_changed {
            s.source = source_for(&new.source);
            // The running refresh may be using the old source; the caller's own
            // refresh_now would be dropped by single flight.
            s.refresh_again |= s.in_flight;
        }
        s.settings = new;
        Ok((source_changed, s.run_alerts()))
    }

    /// The folder the prayer months are cached in (beside settings.json).
    pub fn data_dir(&self) -> PathBuf {
        self.lock().settings_path.parent().map(PathBuf::from).unwrap_or_default()
    }

    pub fn set_prayer_days(&self, days: Vec<crate::prayer::Day>) {
        self.lock().prayer_days = days;
    }

    /// Prayer alerts due now (once each, saved so a restart does not repeat them).
    pub fn prayer_due(&self, now: DateTime<Utc>) -> Vec<crate::prayer::Alert> {
        let mut s = self.lock();
        if !s.settings.prayer_on {
            return Vec::new();
        }
        let remind = s.settings.prayer_remind;
        let Inner { prayer_days, prayer_fired, prayer_fired_path, .. } = &mut *s;
        let alerts = crate::prayer::due(prayer_days, now, remind, prayer_fired);
        if !alerts.is_empty() {
            if let Ok(json) = serde_json::to_string(prayer_fired) {
                if let Err(e) = settings::write_atomic(prayer_fired_path, &json) {
                    eprintln!("prayer: could not save fired alerts: {e}");
                }
            }
        }
        alerts
    }

    /// When the prayer thread should wake next (None: nothing scheduled in the cached days).
    pub fn prayer_wake(&self, now: DateTime<Utc>) -> Option<DateTime<Utc>> {
        let s = self.lock();
        crate::prayer::next_wake(&s.prayer_days, now, s.settings.prayer_remind)
    }

    /// Where the hooks drop event files: `events` beside settings.json.
    pub fn events_dir(&self) -> PathBuf {
        self.lock().settings_path.with_file_name("events")
    }

    /// Applies hook events as `events::take_files` returns them, read at `now`; returns the
    /// toasts to show.
    pub fn apply_events(&self, events: Vec<(HookEvent, DateTime<Utc>, bool)>, now: DateTime<Utc>) -> Vec<Notice> {
        let mut s = self.lock();
        let finished_on = s.settings.task_finished;
        // The window in front (never the notch) when the prompt was sent is where it was typed.
        // Replayed events at start (quiet) get none: who knows where they were typed.
        for (e, at, quiet) in &events {
            if e.kind == crate::events::Kind::Prompt && !quiet {
                let front = s.fg_log.iter().rev().find(|(t, _)| t <= at).map_or(s.prev_foreground, |(_, h)| *h);
                if front != 0 {
                    s.windows.insert(e.session_id.clone(), front);
                }
            }
        }
        let notices = events.into_iter().filter_map(|(e, at, quiet)| s.sessions.apply(e, at, now, quiet, finished_on)).collect();
        let inner = &mut *s;
        inner.windows.retain(|id, _| inner.sessions.knows(id));
        notices
    }

    /// Clears finished sessions older than 30 min; true if any went.
    pub fn expire_sessions(&self, now: DateTime<Utc>) -> bool {
        self.lock().sessions.expire(now)
    }

    /// The panel was opened and closed again.
    pub fn sessions_seen(&self) {
        self.lock().sessions.seen()
    }

    /// Reads the new lines of Claude Code's logs into this session's tally: Windows' always, the
    /// WSL distro's when the source is WSL and it is running (or may be started).
    pub fn scan_projects(&self, runner: &dyn Runner) {
        let (settings, source) = self.snapshot();
        let mut dirs = Vec::new();
        if let Some(home) = std::env::var_os("USERPROFILE") {
            dirs.push(PathBuf::from(home).join(".claude").join("projects"));
        }
        if let Some(Source::Wsl { distro }) = &source {
            if settings.start_wsl || crate::source::wsl_running(runner, distro) {
                // Only this distro's folder: reading another's over \\wsl.localhost would start it.
                let known = self.lock().wsl_projects.clone().filter(|(d, _)| d == distro).map(|(_, p)| p);
                let resting = self.lock().wsl_lookup_failed.is_some_and(|t| t.elapsed() < std::time::Duration::from_secs(30 * 60));
                let found = known.or_else(|| {
                    if resting {
                        return None;
                    }
                    let target = crate::hooks::Target::Wsl { distro: distro.clone() };
                    let dir = crate::hooks::settings_path(&target, runner).ok().and_then(|p| Some(p.parent()?.join("projects")));
                    let mut s = self.lock();
                    match &dir {
                        Some(d) => s.wsl_projects = Some((distro.clone(), d.clone())),
                        None => s.wsl_lookup_failed = Some(std::time::Instant::now()),
                    }
                    dir
                });
                dirs.extend(found);
            }
        }
        self.scan_projects_in(&dirs);
    }

    /// The scan itself, over given `projects` folders; the lock is not held while files are read.
    pub fn scan_projects_in(&self, dirs: &[PathBuf]) {
        let reset = self.lock().reading.as_ref().and_then(|r| r.session.resets_at);
        let Some(reset) = reset else {
            let mut s = self.lock();
            s.tally = crate::tokens::Tally::default(); // idle: nothing to show
            s.shown.clear();
            return;
        };
        let mut tally = std::mem::take(&mut self.lock().tally);
        tally.window(reset - chrono::Duration::hours(5));
        for d in dirs {
            tally.scan_dir(d);
        }
        let mut s = self.lock();
        s.shown = tally.shares();
        s.tally = tally;
    }

    /// Stores what the capture thread found; true when it changed (the view goes out again).
    pub fn set_capture(&self, c: Option<crate::capture::CaptureView>) -> bool {
        let mut s = self.lock();
        let changed = s.capture != c;
        s.capture = c;
        changed
    }

    /// Stores a weather try for `town`: the forecast, or a failure. After a failure the last
    /// forecast stays only if it is for the same town and under two hours old.
    pub fn set_weather(&self, town: &str, w: Option<crate::weather::WeatherView>) {
        let mut s = self.lock();
        s.weather_failed = w.is_none();
        if w.is_some() {
            s.weather = w;
            s.weather_at = Some(std::time::Instant::now());
        } else {
            let young = s.weather_at.is_some_and(|t| t.elapsed() < std::time::Duration::from_secs(2 * 3600));
            if !young || s.weather.as_ref().is_some_and(|old| old.town != town) {
                s.weather = None;
            }
        }
    }

    /// The window noted for a session, if any.
    pub fn session_window(&self, id: &str) -> Option<isize> {
        self.lock().windows.get(id).copied()
    }

    /// Full limits whose reset time has come, each once.
    pub fn take_back_due(&self, now: DateTime<Utc>) -> Vec<AlertEvent> {
        crate::alerts::back_due(&mut self.lock().back, now)
    }

    pub fn prev_foreground(&self) -> isize {
        self.lock().prev_foreground
    }

    pub fn set_prev_foreground(&self, hwnd: isize) {
        self.note_foreground(hwnd, Utc::now());
    }

    /// Notes the window in front (never the notch) and when it got there.
    pub fn note_foreground(&self, hwnd: isize, at: DateTime<Utc>) {
        let mut s = self.lock();
        s.prev_foreground = hwnd;
        if s.fg_log.last().is_none_or(|(_, h)| *h != hwnd) {
            s.fg_log.push((at, hwnd));
            if s.fg_log.len() > 32 {
                s.fg_log.remove(0);
            }
        }
    }
}

impl Inner {
    fn run_alerts(&mut self) -> Vec<AlertEvent> {
        let Some(r) = &self.reading else { return vec![] };
        let t = Thresholds { session: self.settings.session_threshold, week: self.settings.week_threshold };
        let (state, events) = evaluate(&self.alerts, r, &t);
        if state != self.alerts {
            // Losing the memory only risks one repeat toast after a restart, so never fatal.
            if let Err(e) = alerts::save(&self.alerts_path, &state) {
                eprintln!("alerts: save failed: {e}");
            }
            self.alerts = state;
        }
        events
    }
}

/// Whether a window handle still names a window.
#[cfg(windows)]
pub fn window_alive(hwnd: isize) -> bool {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::IsWindow;
    hwnd != 0 && unsafe { IsWindow(Some(HWND(hwnd as *mut _))) }.as_bool()
}

#[cfg(not(windows))]
pub fn window_alive(_hwnd: isize) -> bool {
    false
}

/// Auto must probe (slow), so it starts undetected and the next refresh detects.
fn source_for(pref: &SourcePref) -> Option<Source> {
    match pref {
        SourcePref::Auto => None,
        SourcePref::Windows => Some(Source::Local),
        SourcePref::Wsl { distro } => Some(Source::Wsl { distro: distro.clone() }),
    }
}

/// Outcome of one usage check.
pub enum Fetched {
    Reading(UsageReading),
    LoggedOut,
    /// No reading: WSL is stopped and Start WSL is off, or Claude is not found yet.
    Failed,
    /// Claude Code was asked but gave no reading (an error, a timeout, no limits): why, in its words.
    Broken(String),
}

/// Runs the CLI (blocking, 6-9 s on WSL).
pub fn fetch(state: &AppState, runner: &dyn Runner) -> Fetched {
    let (settings, mut source) = state.snapshot();
    // Undetected and NotFound are both retried: Claude may have been installed or WSL started.
    if matches!(source, None | Some(Source::NotFound)) {
        let found = detect_with(runner, &settings.source, settings.start_wsl);
        if !state.set_detected(&settings.source, found.clone()) {
            return Fetched::Failed; // preference changed while detecting; refresh_again follows
        }
        source = found;
    }
    let Some(source) = source.filter(|s| *s != Source::NotFound) else { return Fetched::Failed };
    if let Source::Wsl { distro } = &source {
        if !settings.start_wsl && !wsl_running(runner, distro) {
            return Fetched::Failed;
        }
    }
    let (got, no_limits) = run_usage(runner, &source);
    // Auto with both installs: a Windows Claude Code that is not logged in, or answers without
    // limits, loses to a WSL one that gives numbers, which is then kept. A failed call (timeout,
    // network) is not a reason to switch. Only running distros are asked: no boot every refresh.
    let wrong_install = matches!(got, Fetched::LoggedOut) || no_limits;
    if wrong_install && settings.source == SourcePref::Auto && source == Source::Local {
        if let Some(wsl) = crate::source::detect_wsl(runner, false).filter(|w| *w != Source::NotFound) {
            let (again, _) = run_usage(runner, &wsl);
            if matches!(again, Fetched::Reading(_)) && state.set_detected(&settings.source, Some(wsl)) {
                return again;
            }
        }
    }
    got
}

/// True only when `claude auth status` clearly says not logged in.
fn logged_out_by_status(runner: &dyn Runner, source: &Source) -> bool {
    let (program, args) = crate::source::auth_status_command(source);
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    // It exits 1 when logged out, with the JSON still on stdout.
    let out = match runner.run(&program, &args, CLI_TIMEOUT) {
        Ok(out) | Err(RunError::Exit(_, _, out)) => out,
        Err(_) => return false,
    };
    serde_json::from_str::<serde_json::Value>(&out)
        .ok()
        .is_some_and(|v| v["loggedIn"] == false)
}

/// Asks one install for the usage. The flag: it answered, but without limits.
fn run_usage(runner: &dyn Runner, source: &Source) -> (Fetched, bool) {
    let (program, args) = usage_command(source);
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match runner.run(&program, &args, CLI_TIMEOUT) {
        Ok(raw) => match parse_usage(&raw, Utc::now()) {
            Ok(r) => (Fetched::Reading(r), false),
            Err(UsageError::LoggedOut) => (Fetched::LoggedOut, false),
            // A logged-out Claude Code answers with a cost summary and no limits, not "/login":
            // ask it (claude auth status) so the panel offers Log in instead of "No reading yet".
            Err(_) if logged_out_by_status(runner, source) => (Fetched::LoggedOut, false),
            Err(UsageError::MissingField(_)) => (Fetched::Broken(NO_LIMITS.into()), true),
            // not the answer we know (garbled, a changed format): show what it said
            Err(_) => (Fetched::Broken(reason(&RunError::Exit(0, String::new(), raw))), true),
        },
        Err(RunError::Exit(_, stderr, stdout))
            if looks_logged_out(&stderr) || parse_usage(&stdout, Utc::now()) == Err(UsageError::LoggedOut) =>
        {
            (Fetched::LoggedOut, false)
        }
        Err(e) => (Fetched::Broken(reason(&e)), false),
    }
}

const NO_LIMITS: &str = "Claude Code answered without your plan limits. They show for Pro and Max plans; updating Claude Code can also help.";

/// What a failed call said, short enough for the panel: the first line of its error, or of its
/// JSON answer's "result".
fn reason(e: &RunError) -> String {
    let said = match e {
        // 124: WSL's own `timeout 55` stopped a hung claude
        RunError::Timeout | RunError::Exit(124, _, _) => return "Claude Code did not answer within a minute.".into(),
        RunError::Spawn(e) => format!("Could not start Claude Code: {e}"),
        RunError::Exit(code, stderr, stdout) => {
            let json = serde_json::from_str::<serde_json::Value>(stdout).ok();
            let result = json.as_ref().and_then(|v| v["result"].as_str()).unwrap_or(stdout);
            match [stderr.as_str(), result].iter().flat_map(|t| t.lines()).map(str::trim).find(|l| !l.is_empty()) {
                Some(line) => line.to_string(),
                None => format!("Claude Code stopped with code {code}."),
            }
        }
    };
    if said.chars().count() > 160 { said.chars().take(160).collect::<String>() + "…" } else { said }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::usage::Limit;
    use chrono::Duration;
    use std::cell::RefCell;
    use std::time::Duration as StdDuration;

    fn scratch_dir(name: &str) -> std::path::PathBuf {
        std::env::temp_dir().join(format!("notch-app-state-{}-{}", std::process::id(), name))
    }

    /// An AppState in its own folder (alerts.json lands there), removed on drop, so no test
    /// sees another's fired alerts even though tests run in parallel under one pid.
    struct TestState(AppState, std::path::PathBuf);

    impl std::ops::Deref for TestState {
        type Target = AppState;
        fn deref(&self) -> &AppState {
            &self.0
        }
    }

    impl Drop for TestState {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.1);
        }
    }

    fn test_state(settings: Settings) -> TestState {
        static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let dir = scratch_dir(&format!("t{}", N.fetch_add(1, std::sync::atomic::Ordering::Relaxed)));
        TestState(AppState::new(settings, dir.join("settings.json")), dir)
    }

    fn state() -> TestState {
        let s = test_state(Settings::default());
        s.lock().source = Some(Source::Local);
        s
    }

    fn reading(session: f64) -> UsageReading {
        let now = Utc::now();
        UsageReading {
            session: Limit { used_pct: session, resets_at: Some(now + Duration::hours(2)) },
            week: Limit { used_pct: 10.0, resets_at: Some(now + Duration::days(3)) },
            fetched_at: now,
        }
    }

    fn prompt(id: &str) -> (crate::events::HookEvent, DateTime<Utc>, bool) {
        use crate::events::{HookEvent, Kind};
        (HookEvent { session_id: id.into(), project: "own".into(), kind: Kind::Prompt }, Utc::now(), false)
    }

    #[test]
    fn capture_shows_only_with_the_switch_on() {
        let c = crate::capture::CaptureView { mic: true, cam: false, text: "Microphone in use · Teams".into() };
        let s = state();
        assert!(s.set_capture(Some(c.clone())));
        assert!(!s.set_capture(Some(c.clone())), "same set is not a change");
        assert_eq!(s.view(Local::now(), None).capture, Some(c.clone()));
        let off = test_state(Settings { capture_dot: false, ..Settings::default() });
        off.set_capture(Some(c));
        assert_eq!(off.view(Local::now(), None).capture, None);
    }

    #[test]
    fn prompt_notes_the_window_in_front() {
        let s = state();
        s.set_prev_foreground(42);
        s.lock().alive = |h| h == 42;
        s.apply_events(vec![prompt("a")], Utc::now());
        let rows = s.view(Local::now(), None).sessions;
        assert_eq!((rows[0].id.as_str(), rows[0].can_jump), ("a", true));
        assert_eq!(s.session_window("a"), Some(42));
    }

    #[test]
    fn window_is_the_one_in_front_when_the_prompt_was_sent() {
        use crate::events::{HookEvent, Kind};
        let s = state();
        let t0 = Utc::now() - Duration::seconds(10);
        s.note_foreground(41, t0); // the terminal, where the prompt was typed
        s.note_foreground(42, t0 + Duration::seconds(5)); // then a browser, before the file was read
        let ev = (HookEvent { session_id: "a".into(), project: "own".into(), kind: Kind::Prompt }, t0 + Duration::seconds(2), false);
        s.apply_events(vec![ev], Utc::now());
        assert_eq!(s.session_window("a"), Some(41));
    }

    #[test]
    fn row_cannot_jump_without_a_live_window() {
        let s = state();
        s.apply_events(vec![prompt("a")], Utc::now()); // nothing was in front yet
        assert!(!s.view(Local::now(), None).sessions[0].can_jump);
        s.set_prev_foreground(42);
        s.lock().alive = |_| false; // the window was closed
        s.apply_events(vec![prompt("b")], Utc::now());
        assert!(s.view(Local::now(), None).sessions.iter().all(|r| !r.can_jump));
    }

    #[test]
    fn window_note_goes_with_the_session() {
        use crate::events::{HookEvent, Kind};
        let s = state();
        s.set_prev_foreground(42);
        s.apply_events(vec![prompt("a")], Utc::now());
        s.apply_events(vec![(HookEvent { session_id: "a".into(), project: "own".into(), kind: Kind::End }, Utc::now(), false)], Utc::now());
        assert_eq!(s.session_window("a"), None);
    }

    #[test]
    fn session_by_project_comes_from_the_logs() {
        let s = state();
        let r = reading(40.0); // session resets in 2 h, so it began 3 h ago
        let at = (Utc::now() - Duration::minutes(30)).to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
        let logs = s.1.join("projects");
        std::fs::create_dir_all(logs.join("-home-hanif-own")).unwrap();
        let line = |id: &str, cwd: &str, out: u64| format!(r#"{{"cwd":"{cwd}","timestamp":"{at}","message":{{"id":"{id}","usage":{{"input_tokens":0,"output_tokens":{out}}}}}}}"#);
        // one log per session, as Claude writes them
        std::fs::write(logs.join("-home-hanif-own").join("a.jsonl"), format!("{}\n", line("m1", "/h/own", 300))).unwrap();
        std::fs::write(logs.join("-home-hanif-own").join("b.jsonl"), format!("{}\n", line("m2", "/h/sufiahub", 100))).unwrap();
        s.finish_refresh(Fetched::Reading(r));
        s.scan_projects_in(&[logs]);
        let p = s.view(Local::now(), None).projects.expect("shares");
        assert_eq!(p.iter().map(|x| (x.name.as_str(), x.pct)).collect::<Vec<_>>(), [("own", 75), ("sufiahub", 25)]);
    }

    #[test]
    fn idle_session_has_no_projects() {
        let s = state();
        let mut r = reading(0.0);
        r.session.resets_at = None;
        s.finish_refresh(Fetched::Reading(r));
        s.scan_projects_in(&[]);
        assert!(s.view(Local::now(), None).projects.is_none());
    }

    #[test]
    fn reading_is_recorded_and_viewed() {
        let s = state();
        s.finish_refresh(Fetched::Reading(reading(40.0))); // week 10%
        let h = s.view(Local::now(), None).history.expect("history view");
        let today = h.bars.iter().find(|b| b.kind == "today").expect("today's bar");
        assert_eq!(today.pct, Some(10.0));
        assert!(s.1.join("history.json").exists());
    }

    #[test]
    fn failed_fetch_records_nothing() {
        let s = state();
        s.finish_refresh(Fetched::Failed);
        assert!(s.view(Local::now(), None).history.is_none());
        assert!(!s.1.join("history.json").exists());
    }

    #[test]
    fn session_events_follow_the_task_finished_switch() {
        use crate::events::{HookEvent, Kind};
        let stop = || vec![(HookEvent { session_id: "a".into(), project: "own".into(), kind: Kind::Finished }, Utc::now(), false)];
        let off = test_state(Settings { task_finished: false, ..Settings::default() });
        assert!(off.apply_events(stop(), Utc::now()).is_empty());
        let on = state();
        assert_eq!(on.apply_events(stop(), Utc::now()).len(), 1);
        assert!(!on.expire_sessions(Utc::now()));
        on.sessions_seen();
        assert_eq!(on.lock().sessions.rows()[0].status, "idle"); // seen, but still open
    }

    #[test]
    fn single_flight() {
        let s = state();
        assert!(s.try_start_refresh());
        assert!(!s.try_start_refresh());
    }

    #[test]
    fn finish_clears_in_flight() {
        let s = state();
        assert!(s.try_start_refresh());
        s.finish_refresh(Fetched::Failed);
        assert!(s.try_start_refresh());
    }

    #[test]
    fn failed_refresh_keeps_last_reading() {
        let s = state();
        s.try_start_refresh();
        s.finish_refresh(Fetched::Reading(reading(40.0)));
        s.try_start_refresh();
        s.finish_refresh(Fetched::Failed);
        let vm = s.view(Local::now(), None);
        assert_eq!(vm.session.value_text, "40%");
        assert!(vm.updated_text.starts_with("As of"));
    }

    #[test]
    fn crossing_fires_once() {
        let s = state();
        s.try_start_refresh();
        assert_eq!(s.finish_refresh(Fetched::Reading(reading(95.0))).len(), 1);
        s.try_start_refresh();
        assert!(s.finish_refresh(Fetched::Reading(reading(96.0))).is_empty());
    }

    #[test]
    fn lowering_threshold_fires_on_last_reading_and_saves_clamped() {
        let dir = std::env::temp_dir().join(format!("notch-app-state-{}", std::process::id()));
        let path = dir.join("settings.json");
        let s = AppState::new(Settings::default(), path.clone());
        s.try_start_refresh();
        assert!(s.finish_refresh(Fetched::Reading(reading(60.0))).is_empty());
        let (changed, events) = s
            .save_settings(Settings { session_threshold: 10, ..Settings::default() })
            .unwrap();
        assert!(!changed);
        assert_eq!(events.len(), 1);
        assert_eq!(settings::load(&path).session_threshold, 50);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn source_pref_change_resets_source() {
        let dir = std::env::temp_dir().join(format!("notch-app-state-src-{}", std::process::id()));
        let s = AppState::new(Settings::default(), dir.join("settings.json"));
        let (changed, _) = s
            .save_settings(Settings { source: SourcePref::Windows, ..Settings::default() })
            .unwrap();
        assert!(changed);
        assert_eq!(s.snapshot().1, Some(Source::Local));
        let _ = std::fs::remove_dir_all(&dir);
    }

    struct FakeRunner {
        map: Vec<(&'static str, Result<String, RunError>)>,
        calls: RefCell<Vec<String>>,
    }

    impl Runner for FakeRunner {
        fn run(&self, program: &str, args: &[&str], _t: StdDuration) -> Result<String, RunError> {
            let key = format!("{} {}", program, args.join(" "));
            self.calls.borrow_mut().push(key.clone());
            self.map
                .iter()
                .find(|(k, _)| *k == key)
                .map(|(_, v)| v.clone())
                .unwrap_or(Err(RunError::Spawn("unknown".into())))
        }
    }

    // Claude Code on this computer: through cmd on Windows, directly on Linux.
    const WIN_USAGE: &str = if cfg!(windows) {
        "cmd.exe /d /c claude -p --settings {\"disableAllHooks\":true} --output-format json /usage"
    } else {
        "claude -p --settings {\"disableAllHooks\":true} --output-format json /usage"
    };
    const WIN_AUTH: &str = if cfg!(windows) { "cmd.exe /d /c claude auth status" } else { "claude auth status" };
    const FIND: &str = if cfg!(windows) { "where.exe claude" } else { "which claude" };

    fn no_claude_on_windows() -> Result<String, RunError> {
        Err(RunError::Exit(1, String::new(), String::new()))
    }

    fn no_distro_running() -> FakeRunner {
        FakeRunner {
            map: vec![(FIND, no_claude_on_windows()), ("wsl.exe -l --running -q", Ok(String::new()))],
            calls: RefCell::new(vec![]),
        }
    }

    #[test]
    fn exit_with_login_text_is_logged_out() {
        let r = FakeRunner {
            map: vec![(
                WIN_USAGE,
                Err(RunError::Exit(1, "Please run /login".into(), String::new())),
            )],
            calls: RefCell::new(vec![]),
        };
        let s = state();
        assert!(matches!(fetch(&s, &r), Fetched::LoggedOut));
    }

    #[test]
    fn exit_with_login_json_on_stdout_is_logged_out() {
        let out = r#"{"is_error":true,"result":"Invalid API key · Please run /login"}"#;
        let r = FakeRunner {
            map: vec![(
                WIN_USAGE,
                Err(RunError::Exit(1, String::new(), out.into())),
            )],
            calls: RefCell::new(vec![]),
        };
        assert!(matches!(fetch(&state(), &r), Fetched::LoggedOut));
        let other = RunError::Exit(1, "boom".into(), r#"{"is_error":true,"result":"rate limited"}"#.into());
        let r = FakeRunner { map: vec![(r.map[0].0, Err(other))], calls: RefCell::new(vec![]) };
        assert!(matches!(fetch(&state(), &r), Fetched::Broken(m) if m == "boom"));
    }

    #[test]
    fn logged_out_keeps_old_reading_until_a_reading_clears_it() {
        let s = state();
        s.try_start_refresh();
        s.finish_refresh(Fetched::Reading(reading(40.0)));
        s.try_start_refresh();
        s.finish_refresh(Fetched::LoggedOut);
        let vm = s.view(Local::now(), None);
        assert_eq!(vm.pill, crate::view::PillState::LoggedOut);
        assert_eq!(vm.session.value_text, "40%");
        // A plain failure does not hide the hint.
        s.try_start_refresh();
        s.finish_refresh(Fetched::Failed);
        assert_eq!(s.view(Local::now(), None).pill, crate::view::PillState::LoggedOut);
        s.try_start_refresh();
        s.finish_refresh(Fetched::Reading(reading(41.0)));
        assert_eq!(s.view(Local::now(), None).pill, crate::view::PillState::Normal);
    }

    const WSL_USAGE: &str = "wsl.exe -d Ubuntu -- bash -lc timeout 55 claude -p --settings '{\"disableAllHooks\":true}' --output-format json /usage";

    fn both_installs() -> FakeRunner {
        // A logged-out Windows Claude Code answers /usage with a cost summary, no limits.
        let win = r#"{"is_error":false,"result":"Total cost:            $0.0000\nUsage:                 0 input, 0 output"}"#;
        let wsl = serde_json::json!({"is_error": false, "result":
            "Current session: 10% used · resets Jan 2, 9am (UTC)\nCurrent week (all models): 20% used · resets Jan 5, 9am (UTC)"}).to_string();
        FakeRunner {
            map: vec![
                (FIND, Ok("C:\\x\\claude.exe\r\n".into())),
                (WIN_USAGE, Ok(win.into())),
                ("wsl.exe -l --running -q", Ok("Ubuntu\r\n".into())),
                ("wsl.exe -d Ubuntu -- bash -lc command -v claude", Ok("/home/u/.local/bin/claude\n".into())),
                (WSL_USAGE, Ok(wsl)),
            ],
            calls: RefCell::new(vec![]),
        }
    }

    #[test]
    fn auto_moves_to_wsl_when_windows_gives_no_limits() {
        let s = test_state(Settings::default());
        let r = both_installs();
        assert!(matches!(fetch(&s, &r), Fetched::Reading(_)));
        assert_eq!(s.snapshot().1, Some(Source::Wsl { distro: "Ubuntu".into() }));
        // remembered: the next refresh goes straight to WSL
        r.calls.borrow_mut().clear();
        assert!(matches!(fetch(&s, &r), Fetched::Reading(_)));
        assert_eq!(r.calls.borrow().as_slice(), [WSL_USAGE]);
    }

    #[test]
    fn a_logged_out_install_shows_log_in_not_no_reading() {
        // A logged-out Claude Code answers /usage with a cost summary, not "please /login".
        let mut r = both_installs();
        // claude auth status exits 1 when logged out, with the JSON on stdout
        r.map.push((WIN_AUTH, Err(RunError::Exit(1, String::new(), r#"{"loggedIn": false, "authMethod": "none"}"#.into()))));
        let s = test_state(Settings { source: SourcePref::Windows, ..Settings::default() });
        assert!(matches!(fetch(&s, &r), Fetched::LoggedOut));
        // logged in but still no limits stays a plain failure
        let mut r = both_installs();
        r.map.push((WIN_AUTH, Ok(r#"{"loggedIn": true}"#.into())));
        assert!(matches!(fetch(&s, &r), Fetched::Broken(m) if m.contains("without your plan limits")));
    }

    #[test]
    fn a_failed_windows_call_does_not_move_auto_to_wsl() {
        let mut r = both_installs();
        r.map.retain(|(k, _)| *k != WIN_USAGE);
        r.map.push((WIN_USAGE, Err(RunError::Timeout)));
        let s = test_state(Settings::default());
        assert!(matches!(fetch(&s, &r), Fetched::Broken(m) if m.contains("did not answer")));
        assert_eq!(s.snapshot().1, Some(Source::Local), "a timeout is not a reason to switch");
    }

    #[test]
    fn chosen_windows_never_moves() {
        let s = test_state(Settings { source: SourcePref::Windows, ..Settings::default() });
        assert!(matches!(fetch(&s, &both_installs()), Fetched::Broken(_)));
        assert_eq!(s.snapshot().1, Some(Source::Local));
    }

    #[test]
    fn a_stale_settings_window_save_keeps_the_dragged_spot() {
        let s = test_state(Settings { movable: true, ..Settings::default() });
        let stale = s.settings(); // the settings window's copy, from before the drag
        s.set_shift(true, -300);
        s.save_settings(Settings { animate: false, ..stale }).unwrap();
        assert_eq!(s.settings().shift_top, -300);
    }

    #[test]
    fn another_screen_starts_from_the_usual_spot() {
        let s = test_state(Settings { movable: true, screen: Some("A".into()), ..Settings::default() });
        s.set_shift(true, -300);
        s.save_settings(Settings { screen: Some("B".into()), ..s.settings() }).unwrap();
        assert_eq!(s.settings().shift_top, 0);
    }

    #[test]
    fn turning_moving_off_forgets_the_moved_spot() {
        let s = test_state(Settings { movable: true, shift_top: -300, shift_taskbar: -120, ..Settings::default() });
        s.save_settings(Settings { movable: false, ..s.settings() }).unwrap();
        let now = s.settings();
        assert_eq!((now.shift_top, now.shift_taskbar), (0, 0));
    }

    #[test]
    fn a_broken_install_tells_why_until_a_reading_comes() {
        let s = state();
        s.try_start_refresh();
        s.finish_refresh(Fetched::Broken("Claude Code on Windows requires git-bash".into()));
        let vm = s.view(Local::now(), None);
        assert_eq!(vm.pill, crate::view::PillState::NoData);
        assert_eq!(vm.problem.as_deref(), Some("Claude Code on Windows requires git-bash"));
        s.try_start_refresh();
        s.finish_refresh(Fetched::Reading(reading(40.0)));
        assert_eq!(s.view(Local::now(), None).problem, None);
        // with an older reading on screen the numbers just go stale; no problem notice
        s.try_start_refresh();
        s.finish_refresh(Fetched::Broken("boom".into()));
        assert_eq!(s.view(Local::now(), None).problem, None);
    }

    #[test]
    fn reason_takes_the_first_line_claude_gave() {
        assert_eq!(reason(&RunError::Exit(1, "\n  Error: needs git-bash\nmore".into(), String::new())), "Error: needs git-bash");
        assert_eq!(reason(&RunError::Exit(1, String::new(), r#"{"is_error":true,"result":"rate limited"}"#.into())), "rate limited");
        assert_eq!(reason(&RunError::Exit(3, String::new(), String::new())), "Claude Code stopped with code 3.");
        assert!(reason(&RunError::Exit(1, "x".repeat(400), String::new())).chars().count() <= 161);
        assert!(reason(&RunError::Timeout).contains("did not answer"));
        // WSL's own `timeout 55` kills a hung claude with code 124 and no output
        assert!(reason(&RunError::Exit(124, String::new(), String::new())).contains("did not answer"));
    }

    #[test]
    fn an_unreadable_answer_shows_what_it_said_not_no_limits() {
        let r = FakeRunner { map: vec![(WIN_USAGE, Ok("Error: something broke\nat line 2".into()))], calls: RefCell::new(vec![]) };
        let s = test_state(Settings { source: SourcePref::Windows, ..Settings::default() });
        assert!(matches!(fetch(&s, &r), Fetched::Broken(m) if m == "Error: something broke"));
    }

    #[test]
    fn fresh_auto_state_shows_no_data() {
        let s = test_state(Settings::default());
        assert_eq!(s.view(Local::now(), None).pill, crate::view::PillState::NoData);
    }

    #[test]
    #[cfg(windows)] // WSL only exists on Windows
    fn stopped_wsl_with_start_wsl_off_is_not_booted() {
        let r = no_distro_running();
        let s = test_state(Settings { start_wsl: false, ..Settings::default() });
        s.try_start_refresh();
        assert!(matches!(fetch(&s, &r), Fetched::Failed));
        s.finish_refresh(Fetched::Failed);
        assert!(r.calls.borrow().iter().all(|c| !c.contains(" -d ") && !c.contains("-l -q")));
        // Still undetected, so the pill says "No reading yet", not "Install Claude Code".
        assert_eq!(s.view(Local::now(), None).pill, crate::view::PillState::NoData);
        assert_eq!(s.snapshot().1, None);
    }

    #[test]
    fn explicit_wsl_stopped_with_start_wsl_off_goes_stale() {
        let r = no_distro_running();
        let settings = Settings {
            start_wsl: false,
            source: SourcePref::Wsl { distro: "Ubuntu".into() },
            ..Settings::default()
        };
        let s = test_state(settings);
        s.try_start_refresh();
        s.finish_refresh(Fetched::Reading(reading(40.0)));
        s.try_start_refresh();
        assert!(matches!(fetch(&s, &r), Fetched::Failed));
        s.finish_refresh(Fetched::Failed);
        assert!(r.calls.borrow().iter().all(|c| !c.contains(" -d ")));
        let vm = s.view(Local::now(), None);
        assert_eq!(vm.pill, crate::view::PillState::Stale);
        assert_eq!(vm.session.value_text, "40%");
    }

    #[test]
    fn source_change_mid_detect_not_overwritten() {
        let s = test_state(Settings::default());
        let (old, _) = s.snapshot();
        // Detection for Auto is running; the user switches to Windows meanwhile.
        s.save_settings(Settings { source: SourcePref::Windows, ..Settings::default() }).unwrap();
        assert!(!s.set_detected(&old.source, Some(Source::Wsl { distro: "Ubuntu".into() })));
        assert_eq!(s.snapshot().1, Some(Source::Local));
    }

    #[test]
    fn refresh_again_after_busy() {
        let dir = std::env::temp_dir().join(format!("notch-app-state-again-{}", std::process::id()));
        let s = AppState::new(Settings::default(), dir.join("settings.json"));
        assert!(s.try_start_refresh());
        s.save_settings(Settings { source: SourcePref::Windows, ..Settings::default() }).unwrap();
        s.finish_refresh(Fetched::Failed);
        assert!(s.take_refresh_again());
        assert!(!s.take_refresh_again());
        // With nothing running, the caller's own refresh_now handles it.
        s.save_settings(Settings { source: SourcePref::Auto, ..Settings::default() }).unwrap();
        assert!(!s.take_refresh_again());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn restart_does_not_refire() {
        let dir = scratch_dir("restart");
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join("settings.json");
        let r = reading(92.0);
        let first = AppState::new(Settings::default(), path.clone());
        first.try_start_refresh();
        assert_eq!(first.finish_refresh(Fetched::Reading(r.clone())).len(), 1);
        let second = AppState::new(Settings::default(), path);
        second.try_start_refresh();
        assert!(second.finish_refresh(Fetched::Reading(r)).is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn view_carries_sessions() {
        use crate::events::{HookEvent, Kind};
        let s = state();
        let ev = |id: &str, kind| (HookEvent { session_id: id.into(), project: "own".into(), kind }, Utc::now(), false);
        s.apply_events(vec![ev("a", Kind::NeedsYou("m".into())), ev("b", Kind::Finished)], Utc::now());
        let vm = s.view(Local::now(), None);
        assert_eq!(vm.attention, 2);
        assert_eq!(vm.needs, 1); // only the needs-you session waits for you
        assert_eq!(vm.sessions.len(), 2);
        assert_eq!(vm.sessions[0].status, "finished"); // newest first
        assert_eq!(vm.sessions[1].status, "needs_you");
        assert_eq!(vm.flash, None);
        assert_eq!(vm.pod.map(|p| p.status), Some("needs_you"));
    }

    #[test]
    fn prayer_alert_fires_once_across_restart() {
        use chrono::TimeZone;
        use chrono_tz::Asia::Kuala_Lumpur;
        let dir = scratch_dir("prayer-restart");
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join("settings.json");
        let on = Settings { prayer_on: true, prayer_remind: 0, ..Settings::default() };
        let days = crate::prayer::parse_month(include_str!("../tests/fixtures/jakim-WLY01.json")).unwrap();
        let maghrib = Kuala_Lumpur.with_ymd_and_hms(2026, 11, 4, 18, 58, 0).unwrap().with_timezone(&Utc);
        let first = AppState::new(on.clone(), path.clone());
        first.set_prayer_days(days.clone());
        assert_eq!(first.prayer_due(maghrib).len(), 1);
        let second = AppState::new(on, path);
        second.set_prayer_days(days);
        assert!(second.prayer_due(maghrib + chrono::Duration::seconds(30)).is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn prayer_section_only_when_on() {
        let s = state();
        assert!(s.view(Local::now(), None).prayer.is_none());
        let mut on = s.settings();
        on.prayer_on = true;
        s.save_settings(on).unwrap();
        let p = s.view(Local::now(), None).prayer.unwrap();
        assert!(p.unavailable); // no days loaded yet
        assert!(p.place.contains("Kuala Lumpur"));
    }
}
