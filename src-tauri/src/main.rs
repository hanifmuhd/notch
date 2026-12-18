#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod beat;
mod duck;
mod alerts;
mod app_state;
mod capture;
mod events;
mod fullscreen;
mod history;
mod hit;
mod hooks;
mod lyrics;
#[cfg(target_os = "macos")]
mod macos;
mod media;
mod monitors;
mod noctis;
mod pace;
mod pc;
mod placement;
mod prayer;
mod prayer_zones;
mod settings;
mod sounds;
mod clip;
mod source;
mod taskbar;
mod tokens;
mod tray;
mod update;
mod usage;
mod weather;
mod view;

use alerts::AlertEvent;
use app_state::AppState;
use chrono::{DateTime, Local, Utc};
use serde::Serialize;
use settings::Settings;
use source::{Runner, SystemRunner};
use placement::{notch_origin, pick_monitor, taskbar_x, top_x, Rect};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::Duration;
use tauri_plugin_notification::NotificationExt;
use tauri::{AppHandle, Emitter, Manager, Monitor, PhysicalPosition, PhysicalSize, State, WindowEvent};
use view::ViewModel;

const SETTINGS_W: f64 = 640.0;
const SETTINGS_H: f64 = 460.0;
const REFRESH_EVERY: Duration = Duration::from_secs(300);
/// How often the refresh loop checks the wall clock; a plain 300 s sleep may not count suspend time.
const REFRESH_CHECK: Duration = Duration::from_secs(15);
/// The notch window never resizes (spec 4, approach A): room for the open panel, the pod and
/// the glow. CSS animates the shape inside; the pointer loop passes clicks through elsewhere.
const WINDOW: (f64, f64) = (860.0, 680.0); // 680: the layered Usage page is about 610 tall
const MONITOR_POLL: Duration = Duration::from_secs(2);
const EVENTS_POLL: Duration = Duration::from_secs(1);

/// Physical rect of the notch window and its scale, set by `place_window`, read by the pointer loop.
static WINDOW_RECT: Mutex<Option<(Rect, f64)>> = Mutex::new(None);
/// Where the notch shows right now (spec 5.5): top, or in the taskbar full or rings-only, plus
/// the taskbar it was measured from. Decided by `track_taskbar`.
static MODE: Mutex<(Mode, Option<taskbar::Taskbar>)> = Mutex::new((Mode::Top, None));

#[derive(Clone, Copy, PartialEq, Debug)]
enum Mode {
    Top,
    Taskbar,
    TaskbarMini,
}

impl Mode {
    fn name(self) -> &'static str {
        match self {
            Mode::Top => "top",
            Mode::Taskbar => "taskbar",
            Mode::TaskbarMini => "taskbar_mini",
        }
    }
}

/// Capsule widths and the gap kept to the icons and the tray, logical px.
const CAPSULE_FULL: f64 = 172.0; // fits "100%  4:59  bell 9  moon" (measured 170 px)
const CAPSULE_MINI: f64 = 44.0;
const CAPSULE_MARGIN: f64 = 8.0;

/// Rectangles of the visible shape, CSS px relative to the window (from the webview).
static HIT_RECTS: Mutex<Vec<hit::HitRect>> = Mutex::new(Vec::new());

/// Device name of the monitor `place_window` last put the notch on (what full screen is judged against).
static NOTCH_MONITOR: Mutex<Option<String>> = Mutex::new(None);
/// A full-screen app is on the notch's monitor, as of the last 1 s check.
static FULLSCREEN: AtomicBool = AtomicBool::new(false);
/// Whether the notch window is shown right now; the window starts visible.
static SHOWN: AtomicBool = AtomicBool::new(true);
/// "Let me move the notch": a drag is on, so the window keeps the mouse even off its shape.
static DRAGGING: AtomicBool = AtomicBool::new(false);
/// The shift (logical px) the last placement used, after the edge limits; a drag starts from it.
static PLACED_SHIFT: Mutex<i32> = Mutex::new(0);
/// Where a drag began and whether it began at the top (true) or in the taskbar.
static DRAG_BASE: Mutex<(i32, bool)> = Mutex::new((0, true));
/// Room kept between the moved notch and the screen's edge: half the open panel (380 px, --open-w) and 12.
const KEEP_FROM_EDGE: f64 = 202.0;
/// Wall-clock start of the latest refresh, automatic or manual.
static LAST_REFRESH_START: Mutex<DateTime<Utc>> = Mutex::new(DateTime::<Utc>::MIN_UTC);

#[derive(Serialize)]
struct ScreenInfo {
    id: String,
    label: String,
    primary: bool,
}

/// Shown even while the notch is hidden.
fn toast(app: &AppHandle, title: String, body: String) {
    if let Err(err) = app.notification().builder().title(title).body(body).show() {
        eprintln!("toast failed: {err}");
    }
}

/// One toast per event (spec 5.5).
fn on_alert(app: &AppHandle, events: Vec<AlertEvent>) {
    for e in &events {
        let (title, body) = view::toast_text(e, Local::now());
        toast(app, title, body);
    }
}

/// A full limit has reset: the toast, a pop with the notice, and the alert sound (back alert spec).
fn announce_back(app: &AppHandle, events: Vec<AlertEvent>) {
    let pop = events
        .iter()
        .map(|e| match e {
            AlertEvent::Back(alerts::LimitKind::Session) => "Session limit reset",
            _ => "Week limit reset",
        })
        .collect::<Vec<_>>()
        .join(" · ");
    emit_flash(app, announce(&events), Some(pop));
    let _ = app.emit("back", ());
    on_alert(app, events);
}

/// Titles of the events joined for screen readers, or None when there are none.
fn announce(events: &[AlertEvent]) -> Option<String> {
    let now = Local::now();
    let titles: Vec<String> = events.iter().map(|e| view::toast_text(e, now).0).collect();
    (!titles.is_empty()).then(|| titles.join(". "))
}

fn emit(app: &AppHandle, announce: Option<String>) -> ViewModel {
    emit_flash(app, announce, None)
}

/// `flash` is set only on the emit that carries a new session notice (spec 5.3).
fn emit_flash(app: &AppHandle, announce: Option<String>, flash: Option<String>) -> ViewModel {
    emit_with(app, announce, flash, None)
}

/// The one place a view goes out: `flash` (session notice) and `banner` (prayer) are set only on
/// the emit that carries them.
fn emit_with(app: &AppHandle, announce: Option<String>, flash: Option<String>, banner: Option<view::Banner>) -> ViewModel {
    if let Some(b) = &banner {
        *LAST_BANNER.lock().unwrap_or_else(|e| e.into_inner()) = Some((b.clone(), std::time::Instant::now()));
    }
    let mut vm = app.state::<AppState>().view(Local::now(), announce);
    vm.flash = flash;
    vm.banner = banner;
    vm.mode = mode().0.name();
    #[cfg(debug_assertions)]
    eprintln!("usage-updated {}", serde_json::to_string(&vm).unwrap_or_default());
    let _ = app.emit("usage-updated", &vm);
    tray::update(app, &vm);
    vm
}

/// True once `REFRESH_EVERY` of wall-clock time has passed since `last_start` (or the clock went back).
fn due(now: DateTime<Utc>, last_start: DateTime<Utc>) -> bool {
    now < last_start || (now - last_start).num_seconds() >= REFRESH_EVERY.as_secs() as i64
}

/// One refresh cycle; ignored while another is running. Runs again once if a source change
/// arrived meanwhile.
fn refresh(app: &AppHandle) {
    let state = app.state::<AppState>();
    if !state.try_start_refresh() {
        return;
    }
    *LAST_REFRESH_START.lock().unwrap_or_else(|e| e.into_inner()) = Utc::now();
    loop {
        emit(app, None);
        let before = state.snapshot().1;
        // A panic must still release the in-flight slot.
        let result = catch_unwind(AssertUnwindSafe(|| app_state::fetch(&state, &SystemRunner)))
            .unwrap_or(app_state::Fetched::Failed);
        // Auto moved from the Windows install to WSL: the task alerts hooks go with it.
        if matches!(before, Some(source::Source::Local)) && matches!(state.snapshot().1, Some(source::Source::Wsl { .. })) {
            move_hooks(app.clone(), before);
        }
        let events = state.finish_refresh(result);
        emit(app, announce(&events));
        on_alert(app, events);
        // This session by project, from Claude's own logs: after the numbers and alerts are out,
        // since the first read of a session's logs can take seconds over WSL.
        if catch_unwind(AssertUnwindSafe(|| state.scan_projects(&SystemRunner))).is_err() {
            eprintln!("tokens: the log read failed; the next refresh tries again");
        }
        emit(app, None);
        if !state.take_refresh_again() || !state.try_start_refresh() {
            break;
        }
        *LAST_REFRESH_START.lock().unwrap_or_else(|e| e.into_inner()) = Utc::now();
    }
}

/// The last prayer banner and when it went out: an alert due at start-up fires before the page
/// listens, so the page's first get_view picks it up instead.
static LAST_BANNER: Mutex<Option<(view::Banner, std::time::Instant)>> = Mutex::new(None);

/// The banner with the seconds it has left, or None once it is over.
fn still_showing(b: &view::Banner, elapsed: Duration) -> Option<view::Banner> {
    let left = u64::from(b.seconds).checked_sub(elapsed.as_secs()).filter(|&l| l > 0)?;
    Some(view::Banner { seconds: left as u32, ..b.clone() })
}

#[tauri::command]
fn get_view(state: State<AppState>) -> ViewModel {
    let mut vm = state.view(Local::now(), None);
    vm.mode = mode().0.name();
    vm.banner = LAST_BANNER.lock().unwrap_or_else(|e| e.into_inner()).as_ref().and_then(|(b, at)| still_showing(b, at.elapsed()));
    vm
}

fn mode() -> (Mode, Option<taskbar::Taskbar>) {
    *MODE.lock().unwrap_or_else(|e| e.into_inner())
}

/// Decides top / taskbar / rings-only from the setting and a fresh taskbar measurement, and
/// re-places the window when that changes. Runs off the main thread (UI Automation is slow-ish).
fn update_mode(app: &AppHandle) {
    let settings = app.try_state::<AppState>().map(|s| s.settings());
    let want_taskbar = settings.as_ref().is_some_and(|s| s.show_in == settings::ShowIn::Taskbar);
    // the taskbar of the screen chosen in Show on (the main one when that screen is gone)
    let (list, scales) = screens(app);
    let chosen = (!list.is_empty()).then(|| pick_monitor(&list, settings.as_ref().and_then(|s| s.screen.as_deref())));
    let scale = chosen.map_or(1.0, |c| scales[list.iter().position(|s| std::ptr::eq(s, c)).unwrap_or(0)]);
    #[cfg(windows)]
    let measured = match chosen {
        Some(c) if want_taskbar => taskbar::measure(c.1).filter(|t| t.usable(c.1)),
        _ => None,
    };
    #[cfg(not(windows))]
    let measured: Option<taskbar::Taskbar> = None;
    let px = |v: f64| (v * scale).round() as i32;
    let next = match measured {
        Some(t) => match taskbar::fit(t.tray_left - t.apps_right, px(CAPSULE_FULL), px(CAPSULE_MINI), px(CAPSULE_MARGIN)) {
            taskbar::Fit::Full => Mode::Taskbar,
            taskbar::Fit::Mini => Mode::TaskbarMini,
            taskbar::Fit::Top => Mode::Top,
        },
        None => Mode::Top,
    };
    let changed = {
        let mut m = MODE.lock().unwrap_or_else(|e| e.into_inner());
        // any change of the bar (new app buttons too) re-places: a moved capsule must not sit on them
        let changed = m.0 != next || (next != Mode::Top && m.1 != measured);
        *m = (next, measured);
        changed
    };
    if changed {
        replace(app);
        emit(app, None);
    }
}

/// Every 2 s keeps the mode right as apps open and close (spec 5.5).
fn track_taskbar(app: AppHandle) {
    std::thread::spawn(move || loop {
        update_mode(&app);
        std::thread::sleep(Duration::from_secs(2));
    });
}

#[tauri::command]
fn refresh_now(app: AppHandle) {
    tauri::async_runtime::spawn_blocking(move || refresh(&app));
}

#[tauri::command]
fn get_settings(state: State<AppState>) -> Settings {
    state.settings()
}

#[tauri::command]
fn save_settings(app: AppHandle, state: State<AppState>, settings: Settings) -> Result<ViewModel, String> {
    let old_source = state.snapshot().1;
    let (source_changed, events) = state.save_settings(settings).map_err(|e| e.to_string())?;
    replace(&app);
    let handle = app.clone();
    std::thread::spawn(move || update_mode(&handle)); // Show in may have changed
    if let Some(kick) = PRAYER_KICK.get() {
        let _ = kick.send(()); // prayer on/off, zone or reminder may have changed
    }
    if let Some(kick) = PC_KICK.get() {
        let _ = kick.send(()); // weather on/off or the zone may have changed
    }
    let vm = emit(&app, announce(&events));
    // Both pages keep a copy of the settings; each reloads it after any save.
    let _ = app.emit("settings-changed", ());
    on_alert(&app, events);
    if source_changed {
        move_hooks(app.clone(), old_source);
        refresh_now(app);
    }
    Ok(vm)
}

/// Best effort, off the main thread: WSL calls take seconds.
fn move_hooks(app: AppHandle, old_source: Option<source::Source>) {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        let (s, _) = state.snapshot();
        // Auto is undetected right after a change, so look for the new install here.
        let new = source::detect_with(&SystemRunner, &s.source, s.start_wsl);
        let moved = hooks::move_hooks(old_source.as_ref(), new.as_ref(), s.start_wsl, &state.events_dir(), &SystemRunner);
        if let Err(e) = moved {
            eprintln!("hooks: move after source change failed: {}", e.message());
        }
    });
}

/// The Task alerts switch, read from Claude's settings.json (seconds over WSL, so off the main thread).
/// Once Claude is found, re-installs our hooks if they are on, so an install from an older
/// version gains new events (the PostToolUse heartbeat). Idempotent; foreign hooks stay.
fn refresh_hooks(app: AppHandle) {
    std::thread::spawn(move || {
        for _ in 0..120 {
            let (s, source) = app.state::<AppState>().snapshot();
            if let Some(src) = source.filter(|s| *s != source::Source::NotFound) {
                // A manual upgrade's uninstall (or a reinstall) took the hooks out and left this note.
                let marker = app.state::<AppState>().data_dir().join(hooks::REHOOK_MARKER);
                let rehook = marker.exists();
                let _ = std::fs::remove_file(&marker);
                if rehook || hooks::status(Some(&src), s.start_wsl, &SystemRunner).on {
                    let dir = app.state::<AppState>().events_dir();
                    if let Err(e) = hooks::set(Some(&src), s.start_wsl, true, &dir, &SystemRunner) {
                        eprintln!("hooks: refresh: {e}");
                    }
                }
                return;
            }
            std::thread::sleep(Duration::from_secs(5));
        }
    });
}

#[tauri::command]
async fn get_task_alerts(app: AppHandle) -> Result<hooks::TaskAlerts, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let (s, source) = app.state::<AppState>().snapshot();
        hooks::status(source.as_ref(), s.start_wsl, &SystemRunner)
    })
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
async fn set_task_alerts(app: AppHandle, on: bool) -> Result<hooks::TaskAlerts, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        let (s, source) = state.snapshot();
        let result = hooks::set(source.as_ref(), s.start_wsl, on, &state.events_dir(), &SystemRunner);
        if result.is_ok() {
            let _ = app.emit("settings-changed", ()); // the notch's sessions hint follows the switch
        }
        result
    })
    .await
    .map_err(|e| e.to_string())?
}

/// The panel was opened and closed again: finished sessions are seen (spec 5.2).
#[tauri::command]
fn sessions_seen(app: AppHandle, state: State<AppState>) -> ViewModel {
    state.sessions_seen();
    emit(&app, None)
}

/// Every second reads new hook event files into the session list (spec 5.2), then emits and
/// toasts with no state lock held. The first scan, at start, picks up files left from before.
fn track_events(app: AppHandle) {
    std::thread::spawn(move || {
        let mut first = true;
        loop {
            scan_events(&app, first);
            first = false;
            std::thread::sleep(EVENTS_POLL);
        }
    });
}

fn scan_events(app: &AppHandle, first: bool) {
    let state = app.state::<AppState>();
    let now = Utc::now();
    let taken = events::take_files(&state.events_dir(), first, now);
    let read_any = !taken.is_empty();
    let notices = state.apply_events(taken, now);
    if state.expire_sessions(now) || read_any {
        let flashes: Vec<&str> = notices.iter().map(|n| n.flash.as_str()).collect();
        let announce = (!flashes.is_empty()).then(|| flashes.join(". "));
        emit_flash(app, announce, flashes.last().map(|f| f.to_string()));
    }
    if notices.iter().any(|n| n.finished) {
        let _ = app.emit("finished", ()); // the page plays the finished bell (finished sound design)
    }
    for n in notices {
        session_toast(app, n);
    }
}

/// A session's notification. On Windows a click on it brings that session's window forward,
/// like Jump to it; with no window noted for the session it opens the notch, which shows Sessions.
fn session_toast(app: &AppHandle, n: events::Notice) {
    #[cfg(windows)]
    {
        let (handle, id) = (app.clone(), n.session.clone());
        let shown = tauri_winrt_notification::Toast::new(&app.config().identifier)
            .title(&n.title)
            .text1(&n.body)
            .on_activated(move |_| {
                let state = handle.state::<AppState>();
                match state.session_window(&id).filter(|h| app_state::window_alive(*h)) {
                    Some(h) => { bring_forward(h); }
                    None => open_notch(&handle),
                }
                Ok(())
            })
            .show();
        if shown.is_ok() {
            return;
        }
    }
    toast(app, n.title, n.body); // no click action here (Linux), or the toast above failed
}

#[tauri::command]
fn list_screens(app: AppHandle) -> Vec<ScreenInfo> {
    let mut monitors = app.available_monitors().unwrap_or_default();
    monitors.sort_by_key(|m| m.position().x);
    let primary = app.primary_monitor().ok().flatten().map(|m| *m.position());
    let friendly = monitors::friendly_names();
    let names: Vec<_> = monitors.iter().map(|m| m.name().and_then(|n| friendly.get(n)).cloned()).collect();
    let mains: Vec<_> = monitors.iter().map(|m| primary == Some(*m.position())).collect();
    monitors::labels(&names, &mains)
        .into_iter()
        .zip(monitors.iter().zip(mains))
        .map(|(label, (m, primary))| ScreenInfo { id: monitor_id(m), label, primary })
        .collect()
}

#[tauri::command]
async fn list_distros() -> Vec<String> {
    tauri::async_runtime::spawn_blocking(|| source::list_distros(&SystemRunner)).await.unwrap_or_default()
}

/// Stores the owner's sound file: raw bytes in the body, `kind` (needs|azan) and the
/// percent-encoded file `name` in headers (only its extension is used).
#[tauri::command]
fn save_sound(state: State<AppState>, request: tauri::ipc::Request) -> Result<(), String> {
    let tauri::ipc::InvokeBody::Raw(bytes) = request.body() else { return Err("Choose a sound file.".into()) };
    let header = |k: &str| request.headers().get(k).and_then(|v| v.to_str().ok()).unwrap_or("");
    let kind = sounds::Kind::parse(header("kind")).ok_or("unknown sound kind")?;
    sounds::save(&state.data_dir(), kind, header("name"), bytes)
}

#[tauri::command]
fn remove_sound(state: State<AppState>, kind: String) -> Result<(), String> {
    sounds::remove(&state.data_dir(), sounds::Kind::parse(&kind).ok_or("unknown sound kind")?);
    Ok(())
}

/// The owner's file for `kind`, as bytes for a blob URL in the page.
#[tauri::command]
fn read_sound(state: State<AppState>, kind: String) -> Result<tauri::ipc::Response, String> {
    let kind = sounds::Kind::parse(&kind).ok_or("unknown sound kind")?;
    let path = sounds::find(&state.data_dir(), kind).ok_or("no file")?;
    std::fs::read(path).map(tauri::ipc::Response::new).map_err(|e| e.to_string())
}

#[derive(Serialize)]
struct SoundFiles {
    needs: Option<String>,
    azan: Option<String>,
}

/// Which own files exist, by file name, for the Sounds settings.
#[tauri::command]
fn sound_files(state: State<AppState>) -> SoundFiles {
    let name = |k| sounds::find(&state.data_dir(), k).and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()));
    SoundFiles { needs: name(sounds::Kind::Needs), azan: name(sounds::Kind::Azan) }
}

/// Opens the settings window, or brings the open one to the front (settings window spec).
/// Async: creating a window inside a synchronous command can deadlock on Windows.
#[tauri::command]
async fn open_settings(app: AppHandle) -> Result<(), String> {
    show_settings(&app)
}

pub fn show_settings(app: &AppHandle) -> Result<(), String> {
    if let Some(w) = app.get_webview_window("settings") {
        let _ = w.unminimize();
        let _ = w.show();
        return w.set_focus().map_err(|e| e.to_string());
    }
    let w = tauri::WebviewWindowBuilder::new(app, "settings", tauri::WebviewUrl::App("settings.html".into()))
        .title("Notch settings")
        .inner_size(SETTINGS_W, SETTINGS_H)
        .min_inner_size(560.0, 400.0)
        .visible(false) // placed first, then shown
        .background_color(tauri::window::Color(0, 0, 0, 255))
        .theme(Some(tauri::Theme::Dark)) // a dark title bar, like the page
        .build()
        .map_err(|e| e.to_string())?;
    // In the middle of the screen the notch is on, where the owner is looking; `center()` picks
    // whichever screen Windows places a new window on.
    let screen = app.get_webview_window("notch").and_then(|n| n.current_monitor().ok().flatten());
    match (screen, w.outer_size()) {
        (Some(m), Ok(size)) => {
            let (at, room) = (m.position(), m.size());
            // GTK reports 0 x 0 until the window is shown: use the size asked for.
            let (sw, sh) = if size.width > 0 {
                (size.width as i32, size.height as i32)
            } else {
                ((SETTINGS_W * m.scale_factor()) as i32, (SETTINGS_H * m.scale_factor()) as i32)
            };
            let x = at.x + (room.width as i32 - sw) / 2;
            let y = at.y + (room.height as i32 - sh) / 2;
            let _ = w.set_position(PhysicalPosition::new(x, y));
        }
        _ => {
            let _ = w.center();
        }
    }
    w.show().map_err(|e| e.to_string())?;
    w.set_focus().map_err(|e| e.to_string())
}

/// The newer version on GitHub, if any; the page asks on start and every 6 hours.
#[tauri::command]
async fn check_update(app: AppHandle) -> Result<Option<String>, String> {
    tauri::async_runtime::spawn_blocking(move || find_update(&app)).await.map_err(|e| e.to_string())?
}

/// Asks GitHub, remembers the answer, and tells the owner once per new version.
fn find_update(app: &AppHandle) -> Result<Option<String>, String> {
    static TOLD: Mutex<Option<String>> = Mutex::new(None);
    let found = update::check(&SystemRunner)?;
    if let Some(v) = &found {
        let mut told = TOLD.lock().unwrap_or_else(|e| e.into_inner());
        if told.as_ref() != Some(v) {
            *told = Some(v.clone());
            toast(app, format!("Notch {v} is ready"), "Open the notch and click Update to install it.".into());
        }
    }
    Ok(found)
}

#[tauri::command]
async fn install_update(app: AppHandle) -> Result<(), String> {
    if cfg!(target_os = "macos") {
        return Err("Download the new Notch.dmg from GitHub.".into()); // no Mac updater yet
    }
    // Linux: root installs the file after the password prompt, so it waits in a folder only this
    // user can change, not in the shared /tmp. Windows' temp folder is already per user.
    #[cfg(target_os = "linux")]
    let dir = app.path().app_cache_dir().map_err(|e| e.to_string())?;
    #[cfg(not(target_os = "linux"))]
    let dir = std::env::temp_dir();
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    tauri::async_runtime::spawn_blocking(move || update::install(&SystemRunner, &dir))
        .await
        .map_err(|e| e.to_string())??;
    // Linux: apt has replaced the program; start the new one once this one has gone (one Notch at a time).
    #[cfg(target_os = "linux")]
    {
        std::process::Command::new("/bin/sh").args(["-c", "sleep 2; exec /usr/bin/claude-notch"]).spawn().map_err(|e| e.to_string())?;
        app.exit(0);
    }
    #[cfg(not(target_os = "linux"))]
    let _ = app;
    Ok(())
}

/// The only pages Settings may open: the page names one, so it can never open an address of its own.
fn link_url(which: &str) -> Option<&'static str> {
    match which {
        "help" => Some("https://github.com/hanifmuhd/notch/blob/main/docs/GUIDE.md"),
        "news" => Some("https://github.com/hanifmuhd/notch/releases"),
        _ => None,
    }
}

/// Opens the guide or the release notes in the default browser (About in Settings).
#[tauri::command]
fn open_link(which: String) -> Result<(), String> {
    let url = link_url(&which).ok_or("unknown link")?;
    #[cfg(windows)]
    let mut cmd = std::process::Command::new("explorer.exe");
    #[cfg(target_os = "macos")]
    let mut cmd = std::process::Command::new("open");
    #[cfg(all(unix, not(target_os = "macos")))]
    let mut cmd = std::process::Command::new("xdg-open");
    cmd.arg(url).env_remove("GDK_BACKEND"); // Notch's own XWayland setting; the browser picks its own
    let mut child = cmd.spawn().map_err(|e| e.to_string())?;
    std::thread::spawn(move || { let _ = child.wait(); }); // reap it
    Ok(())
}

/// Runs `program args` in its own console window, so the user sees it; when they close it, Notch
/// looks for Claude Code again (setup design). Nothing runs without the user's click.
fn run_in_window(app: AppHandle, program: &str, args: &[&str]) -> Result<(), String> {
    let mut cmd = std::process::Command::new(program);
    source::safe_start(&mut cmd); // the same guard as the usage reader: no claude from Notch's start folder
    cmd.args(args).env_remove("GDK_BACKEND"); // Notch's own XWayland setting; the terminal uses Wayland
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x10); // CREATE_NEW_CONSOLE
    }
    let mut child = cmd.spawn().map_err(|e| e.to_string())?;
    std::thread::spawn(move || {
        let _ = child.wait();
        refresh(&app);
    });
    Ok(())
}

/// Anthropic's official Linux installer, for WSL and Linux.
const INSTALL_SH: &str = "curl -fsSL https://claude.ai/install.sh | bash; echo; \
    echo 'Close this window, then press Log in to Claude Code in Notch.'; read -rp 'Press Enter to close this window.'";
const LOGIN_SH: &str = "claude auth login; echo; read -rp 'Press Enter to close this window.'";

/// Folders to look in for `claude` before PATH: Anthropic's installer's, and on the Mac
/// Homebrew's, which a Mac app's short PATH lacks.
fn extra_bins(home: &std::path::Path, mac: bool) -> Vec<std::path::PathBuf> {
    let mut bins = vec![home.join(".local").join("bin")];
    if mac {
        bins.extend(["/opt/homebrew/bin", "/usr/local/bin"].map(std::path::PathBuf::from));
    }
    bins
}

/// A bash script as a Terminal `.command` file, so no quoting passes through AppleScript.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))] // Mac only, tested everywhere
fn command_file(script: &str) -> String {
    format!("#!/bin/bash\n{script}\n")
}

/// Runs a bash script in a new Terminal window on the Mac. Terminal does not say when the window
/// closes, so Notch finds the new state on its next refresh.
#[cfg(target_os = "macos")]
fn run_in_terminal(app: AppHandle, script: &str) -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt;
    let dir = app.path().app_cache_dir().map_err(|e| e.to_string())?;
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let file = dir.join("notch-terminal.command");
    std::fs::write(&file, command_file(script)).map_err(|e| e.to_string())?;
    std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o700)).map_err(|e| e.to_string())?;
    run_in_window(app.clone(), "/usr/bin/open", &["-a", "Terminal", &file.to_string_lossy()])?;
    // `open` returns at once: look again every 10 s for 3 minutes, so a login shows soon.
    std::thread::spawn(move || {
        for _ in 0..18 {
            std::thread::sleep(Duration::from_secs(10));
            refresh(&app);
        }
    });
    Ok(())
}

/// Runs a bash script in a new terminal window on Linux. Ubuntu 24.04 has gnome-terminal,
/// 26.04 Ptyxis. shortcut: a fixed list of terminals, add one if a desktop has none of them.
#[cfg(target_os = "linux")]
fn run_in_terminal(app: AppHandle, script: &str) -> Result<(), String> {
    // --wait: gnome-terminal's launcher returns at once otherwise, so Notch would look again too soon
    let terms: [(&str, &[&str]); 5] =
        [("gnome-terminal", &["--wait", "--"]), ("ptyxis", &["--"]), ("konsole", &["--nofork", "-e"]), ("xfce4-terminal", &["--disable-server", "-x"]), ("xterm", &["-e"])];
    for (term, flags) in terms {
        let args: Vec<&str> = flags.iter().copied().chain(["bash", "-lc", script]).collect();
        if run_in_window(app.clone(), term, &args).is_ok() {
            return Ok(());
        }
    }
    Err("Notch found no terminal app to open".into())
}

/// No Claude Code: Anthropic's official installer in a PowerShell window (owner's choice, setup
/// design), or a terminal on Linux.
#[tauri::command]
fn install_claude(app: AppHandle, state: State<AppState>) -> Result<(), String> {
    // Usage comes from WSL: install there, with the official Linux installer.
    if let Some(source::Source::Wsl { distro }) = state.snapshot().1 {
        return run_in_window(app, "wsl.exe", &["-d", &distro, "--", "bash", "-lc", INSTALL_SH]);
    }
    #[cfg(not(windows))]
    return run_in_terminal(app, INSTALL_SH);
    #[cfg(windows)]
    let script = "Write-Host 'Installing Claude Code with the official installer from claude.ai...'; \
        irm https://claude.ai/install.ps1 | iex; \
        Write-Host ''; Write-Host 'Close this window, then press Log in to Claude Code in Notch.'";
    #[cfg(windows)]
    run_in_window(app, "powershell.exe", &["-NoExit", "-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", script])
}

/// Logged out: `claude auth login` in a terminal; Claude Code opens the browser to sign in.
#[tauri::command]
fn login_claude(app: AppHandle, state: State<AppState>) -> Result<(), String> {
    match state.snapshot().1 {
        Some(source::Source::Wsl { distro }) => run_in_window(
            app,
            "wsl.exe",
            &["-d", &distro, "--", "bash", "-lc", LOGIN_SH],
        ),
        // cmd finds claude.exe and an npm claude.cmd alike (PowerShell would block claude.ps1).
        #[cfg(windows)]
        Some(source::Source::Local) => run_in_window(app, "cmd.exe", &["/d", "/k", "claude auth login && echo. && echo You can close this window."]),
        #[cfg(not(windows))]
        Some(source::Source::Local) => run_in_terminal(app, LOGIN_SH),
        _ => Err("Claude Code is not installed yet".into()),
    }
}

fn monitor_id(m: &Monitor) -> String {
    m.name().cloned().unwrap_or_else(|| format!("{},{}", m.position().x, m.position().y))
}

/// Monitors as (id, physical rect, primary), with their scale factors in the same order.
fn screens(app: &AppHandle) -> (Vec<(String, Rect, bool)>, Vec<f64>) {
    let primary = app.primary_monitor().ok().flatten().map(|m| *m.position());
    app.available_monitors()
        .unwrap_or_default()
        .iter()
        .map(|m| {
            let (p, s) = (m.position(), m.size());
            let rect = Rect { x: p.x, y: p.y, w: s.width as i32, h: s.height as i32 };
            // The Mac works in points (scale 1): its screens' physical px are each in their own scale.
            #[cfg(target_os = "macos")]
            return ((monitor_id(m), placement::to_points(rect, m.scale_factor()), primary == Some(*p)), 1.0);
            #[cfg(not(target_os = "macos"))]
            ((monitor_id(m), rect, primary == Some(*p)), m.scale_factor())
        })
        .unzip()
}

/// Puts the fixed-size notch window, centred, on the chosen screen (spec 5.7; centre only since the tiny notch).
/// A missing screen falls back to the primary one. The size is set in physical px of the
/// target monitor so a monitor with another scale does not leave a wrong-sized window.
fn place_window(app: &AppHandle) -> Result<(), String> {
    let (w, h) = WINDOW;
    let win = app.get_webview_window("notch").ok_or("notch window missing")?;
    let (list, scales) = screens(app);
    if list.is_empty() {
        return Err("no monitor".into());
    }
    let settings = app.try_state::<AppState>().map(|s| s.settings());
    let wanted = settings.as_ref().and_then(|s| s.screen.clone());
    let moved = settings.filter(|s| s.movable);
    let (current, bar) = mode();
    // Show on picks the screen for both: its top edge, or its taskbar.
    let picked = pick_monitor(&list, wanted.as_deref());
    let scale = scales[list.iter().position(|s| std::ptr::eq(s, picked)).unwrap_or(0)];
    *NOTCH_MONITOR.lock().unwrap_or_else(|e| e.into_inner()) = Some(picked.0.clone());
    let (pw, ph) = ((w * scale).round() as i32, (h * scale).round() as i32);
    let phys = |v: f64| (v * scale).round() as i32;
    let ((x, y), used) = match (current, bar) {
        // The capsule sits CAPSULE_MARGIN in from the window's bottom-right, so it ends that far left
        // of the tray and its working glow has room on every side; the panel grows up.
        // a bar measured on another screen (Show on just changed) waits for the next measure
        (Mode::Taskbar | Mode::TaskbarMini, Some(t)) if taskbar::on_screen((t.left, t.top, t.right, t.bottom), picked.1) => {
            let capsule = if current == Mode::Taskbar { CAPSULE_FULL } else { CAPSULE_MINI };
            let shift = moved.as_ref().map_or(0, |s| phys(f64::from(s.shift_taskbar)));
            let (x, used) = taskbar_x(t.tray_left, t.apps_right, pw, shift, phys(capsule + CAPSULE_MARGIN));
            ((x, t.bottom - ph), used)
        }
        _ => match &moved {
            Some(s) => {
                let (x, used) = top_x(picked.1, pw, phys(f64::from(s.shift_top)), phys(KEEP_FROM_EDGE));
                ((x, picked.1.y), used)
            }
            None => (notch_origin(picked.1, pw), 0),
        },
    };
    *PLACED_SHIFT.lock().unwrap_or_else(|e| e.into_inner()) = (f64::from(used) / scale).round() as i32;
    #[cfg(debug_assertions)]
    eprintln!("placed logical={w}x{h} physical={pw}x{ph} origin=({x},{y}) monitor={} scale={scale}", picked.0);
    #[cfg(not(target_os = "macos"))]
    let inner = {
        win.set_position(PhysicalPosition::new(x, y)).map_err(|e| e.to_string())?;
        win.set_size(PhysicalSize::new(pw as u32, ph as u32)).map_err(|e| e.to_string())?;
        // Hit-testing is relative to the webview, which can sit inside an invisible window frame.
        win.inner_position().map(|p| (p.x, p.y)).unwrap_or((x, y))
    };
    // The Mac: points, and the asked rect, since tao moves the window only after this returns
    // (no frame, so inner and outer are the same).
    #[cfg(target_os = "macos")]
    let inner = {
        win.set_position(tauri::LogicalPosition::new(x, y)).map_err(|e| e.to_string())?;
        win.set_size(tauri::LogicalSize::new(pw, ph)).map_err(|e| e.to_string())?;
        (x, y)
    };
    *WINDOW_RECT.lock().unwrap_or_else(|e| e.into_inner()) = Some((Rect { x: inner.0, y: inner.1, w: pw, h: ph }, scale));
    apply_z_order(app);
    Ok(())
}

/// Places the window again. Window calls are queued to the main thread, where they belong.
fn replace(app: &AppHandle) {
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || {
        let _ = place_window(&handle);
    });
}

/// JAKIM zones for the settings dropdown, as (code, places).
#[tauri::command]
fn get_zones() -> Vec<(&'static str, &'static str)> {
    prayer_zones::ZONES.to_vec()
}

/// Wakes the prayer thread now (prayer times turned on, zone or reminder changed).
static PRAYER_KICK: std::sync::OnceLock<std::sync::mpsc::Sender<()>> = std::sync::OnceLock::new();

/// "Now" for prayer timing. Debug builds can shift it with NOTCH_PRAYER_TEST_OFFSET_MIN to see an
/// alert without waiting for a real prayer time.
fn prayer_now() -> DateTime<Utc> {
    #[cfg(debug_assertions)]
    if let Some(min) = std::env::var("NOTCH_PRAYER_TEST_OFFSET_MIN").ok().and_then(|v| v.parse::<i64>().ok()) {
        return Utc::now() + chrono::Duration::minutes(min);
    }
    Utc::now()
}

/// Prayer times (prayer spec 5.1-5.3): keeps this and next month cached for the chosen zone
/// (download on a miss, at most once an hour), fires due alerts as a banner plus a notification,
/// and sleeps until the next prayer or reminder moment, at most 60 s at a time so sleep and clock
/// changes are noticed. Does nothing while prayer times are off.
fn track_prayer(app: AppHandle) {
    let (tx, rx) = std::sync::mpsc::channel::<()>();
    let _ = PRAYER_KICK.set(tx);
    std::thread::spawn(move || {
        let mut tried: Option<(String, DateTime<Utc>)> = None; // zone, last download attempt
        loop {
            let state = app.state::<AppState>();
            let s = state.settings();
            let mut wait = Duration::from_secs(60);
            if s.prayer_on {
                let now = prayer_now();
                let dir = state.data_dir();
                let mut days = prayer::load_days(&dir, &s.prayer_zone, now);
                // Before the download, so a new zone never shows with the old zone's times.
                state.set_prayer_days(days.clone());
                prayer::prune(&dir, &s.prayer_zone, &days, now);
                let missing = prayer::missing_months(&days, now);
                let retry_due = tried.as_ref().is_none_or(|(z, at)| *z != s.prayer_zone || now - *at >= chrono::Duration::hours(1));
                if !missing.is_empty() && retry_due {
                    tried = Some((s.prayer_zone.clone(), now));
                    for m in missing {
                        if let Some(body) = prayer::fetch_month(&SystemRunner, &s.prayer_zone, m) {
                            let _ = settings::write_atomic(&prayer::cache_path(&dir, &s.prayer_zone, m), &body);
                        }
                    }
                    days = prayer::load_days(&dir, &s.prayer_zone, now);
                    state.set_prayer_days(days);
                }
                let place = prayer_zones::ZONES.iter().find(|(c, _)| *c == s.prayer_zone).map_or("", |(_, p)| *p).to_string();
                let alerts = state.prayer_due(now);
                if alerts.is_empty() {
                    emit(&app, None); // keeps "in 58m" and the progress bar current
                }
                for a in alerts {
                    let (title, banner) = prayer_texts(&a);
                    toast(&app, title, format!("{} · {place}", banner.short.rsplit(" · ").next().unwrap_or("")));
                    emit_with(&app, Some(banner.text.clone()), None, Some(banner));
                }
                if let Some(next) = state.prayer_wake(now) {
                    let ms = (next - now).num_milliseconds().clamp(200, 60_000) as u64;
                    wait = Duration::from_millis(ms);
                }
            }
            let _ = rx.recv_timeout(wait);
        }
    });
}

/// Notification title and notch banner for one prayer alert (exact copy: plan Global Constraints).
fn prayer_texts(a: &prayer::Alert) -> (String, view::Banner) {
    use chrono_tz::Asia::Kuala_Lumpur;
    let hm = |t: DateTime<Utc>| t.with_timezone(&Kuala_Lumpur).format("%H:%M").to_string();
    match a {
        prayer::Alert::Time(p, t) => (
            format!("{} — It's time to pray", p.name()),
            view::Banner { text: format!("{} · It's time to pray · {}", p.name(), hm(*t)), short: format!("{} · {}", p.name(), hm(*t)), seconds: 60, kind: "time" },
        ),
        prayer::Alert::Remind(p, t, m) => (
            format!("{} in {m} min", p.name()),
            view::Banner { text: format!("{} in {m} min · {}", p.name(), hm(*t)), short: format!("{} · {}", p.name(), hm(*t)), seconds: 20, kind: "remind" },
        ),
    }
}

/// The webview reports where the visible shape is; only there does the window take the mouse.
/// On Linux the window's input shape is set to those rectangles instead: X11 cannot report the
/// pointer once it is over other apps' Wayland windows, but the webview gets mouseenter/leave.
#[tauri::command]
fn set_hit_rects(app: AppHandle, rects: Vec<hit::HitRect>) {
    #[cfg(target_os = "linux")]
    if let Some(Ok(win)) = app.get_webview_window("notch").map(|w| w.gtk_window()) {
        use gtk::prelude::WidgetExt;
        let region = gtk::cairo::Region::create();
        for r in &rects {
            let rect = gtk::cairo::RectangleInt::new(r.x.floor() as i32, r.y.floor() as i32, r.w.ceil() as i32, r.h.ceil() as i32);
            let _ = region.union_rectangle(&rect);
        }
        win.input_shape_combine_region(Some(&region));
    }
    #[cfg(not(target_os = "linux"))]
    let _ = app;
    *HIT_RECTS.lock().unwrap_or_else(|e| e.into_inner()) = rects;
}

/// Turns the window's mouse input on only while the pointer is over the shape, so clicks beside
/// it reach the app below (spec 4, approach A). Polls fast near the window, slowly elsewhere,
/// and tells the webview when the pointer enters or leaves (it gets no mouseleave once input
/// is ignored).
#[cfg(any(windows, target_os = "macos"))]
fn track_pointer(app: AppHandle) {
    #[cfg(windows)]
    use windows::Win32::{Foundation::POINT, UI::WindowsAndMessaging::GetCursorPos};
    std::thread::spawn(move || {
        let mut inside = false;
        loop {
            #[cfg(windows)]
            let (got, p) = {
                let mut p = POINT::default();
                (unsafe { GetCursorPos(&mut p) }.is_ok(), p)
            };
            // tao gives the pointer as points times the main screen's scale; the window rect is in points.
            #[cfg(target_os = "macos")]
            let (got, p) = match (app.cursor_position(), app.primary_monitor()) {
                (Ok(c), Ok(Some(m))) => {
                    let s = m.scale_factor();
                    (true, PhysicalPosition::new((c.x / s).round() as i32, (c.y / s).round() as i32))
                }
                _ => (false, PhysicalPosition::new(0, 0)),
            };
            let rect = *WINDOW_RECT.lock().unwrap_or_else(|e| e.into_inner());
            let (now_inside, near) = match (got, rect, SHOWN.load(Ordering::Relaxed)) {
                (true, Some((r, scale)), true) => {
                    let (lx, ly) = (f64::from(p.x - r.x) / scale, f64::from(p.y - r.y) / scale);
                    let rects = HIT_RECTS.lock().unwrap_or_else(|e| e.into_inner());
                    let near = p.x >= r.x - 40 && p.x < r.x + r.w + 40 && p.y >= r.y - 40 && p.y < r.y + r.h + 40;
                    (hit::hit(&rects, lx, ly) || DRAGGING.load(Ordering::Relaxed), near)
                }
                _ => (false, false),
            };
            if now_inside != inside {
                inside = now_inside;
                if let Some(w) = app.get_webview_window("notch") {
                    let _ = w.set_ignore_cursor_events(!inside);
                }
                let _ = app.emit("pointer", inside);
            }
            std::thread::sleep(Duration::from_millis(if near { 16 } else { 100 }));
        }
    });
}


/// "Let me move the notch": the page sends how far the pointer has moved since the drag began,
/// in logical px ("start", "move", "end"). Sideways only; `place_window` keeps it on screen.
/// Sync, so it runs on the main thread like every other window call.
#[tauri::command]
fn move_notch(app: AppHandle, state: State<AppState>, dx: f64, phase: String) -> Result<(), String> {
    let placed = || *PLACED_SHIFT.lock().unwrap_or_else(|e| e.into_inner());
    if phase != "move" {
        DRAGGING.store(false, Ordering::Relaxed); // first, so a failed placement cannot leave it on
    }
    if !state.settings().movable {
        return Ok(());
    }
    if phase == "start" {
        *DRAG_BASE.lock().unwrap_or_else(|e| e.into_inner()) = (placed(), mode().0 == Mode::Top);
        DRAGGING.store(true, Ordering::Relaxed);
        return Ok(());
    }
    let (base, top) = *DRAG_BASE.lock().unwrap_or_else(|e| e.into_inner());
    state.set_shift(top, base.saturating_add(dx.clamp(-10_000.0, 10_000.0).round() as i32));
    place_window(&app)?;
    if phase == "end" {
        state.set_shift(top, placed()); // what the edges allowed, so the next drag starts there
        state.save_settings(state.settings()).map_err(|e| e.to_string())?;
        let _ = app.emit("settings-changed", ()); // the settings window keeps a copy
    }
    Ok(())
}

/// Gives focus back to the window that had it before the notch was clicked.
#[tauri::command]
fn focus_previous(state: State<AppState>) {
    #[cfg(windows)]
    {
        use windows::Win32::Foundation::HWND;
        use windows::Win32::UI::WindowsAndMessaging::SetForegroundWindow;
        let prev = state.prev_foreground();
        if prev != 0 {
            // Best effort: Windows may refuse if we no longer own the foreground.
            let _ = unsafe { SetForegroundWindow(HWND(prev as *mut _)) };
        }
    }
    #[cfg(not(windows))]
    let _ = state;
}

/// Opens the panel from the keyboard or the tray: the notch takes the focus so the arrow keys and
/// Escape work, and the page opens it. Nothing happens while the notch is hidden (off or full screen).
pub fn open_notch(app: &AppHandle) {
    if !SHOWN.load(Ordering::Relaxed) {
        return;
    }
    let Some(w) = app.get_webview_window("notch") else { return };
    #[cfg(windows)]
    {
        // Remember the window in use now, not up to 500 ms ago, so Escape goes back to it.
        use windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow;
        let fg = unsafe { GetForegroundWindow() }.0 as isize;
        if w.hwnd().is_ok_and(|n| n.0 as isize != fg) && fg != 0 {
            app.state::<AppState>().set_prev_foreground(fg);
        }
    }
    let _ = w.set_focus();
    let _ = app.emit_to("notch", "open-notch", ());
}

/// Ctrl+Alt+N opens the notch from anywhere. A thread of its own owns the hotkey and its message
/// loop. If another app holds Ctrl+Alt+N, Notch goes without it; the tray's Open notch still works.
#[cfg(windows)]
fn register_hotkey(app: AppHandle) {
    use windows::Win32::UI::Input::KeyboardAndMouse::{RegisterHotKey, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT};
    use windows::Win32::UI::WindowsAndMessaging::{GetMessageW, MSG, WM_HOTKEY};
    std::thread::spawn(move || {
        if let Err(e) = unsafe { RegisterHotKey(None, 1, MOD_CONTROL | MOD_ALT | MOD_NOREPEAT, u32::from(b'N')) } {
            eprintln!("hotkey: Ctrl+Alt+N is taken: {e}");
            return;
        }
        let mut msg = MSG::default();
        while unsafe { GetMessageW(&mut msg, None, 0, 0) }.as_bool() {
            if msg.message == WM_HOTKEY {
                let h = app.clone();
                let _ = app.run_on_main_thread(move || open_notch(&h));
            }
        }
    });
}

/// Every 500 ms remembers the foreground window unless it is the notch itself.
#[cfg(windows)]
fn track_foreground(app: AppHandle) {
    use windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow;
    std::thread::spawn(move || loop {
        std::thread::sleep(Duration::from_millis(500));
        let Some(notch) = app.get_webview_window("notch").and_then(|w| w.hwnd().ok()) else {
            continue;
        };
        let fg = unsafe { GetForegroundWindow() }.0 as isize;
        if fg != 0 && fg != notch.0 as isize {
            app.state::<AppState>().set_prev_foreground(fg);
            // In the taskbar, clicking the taskbar raises it over the capsule: lift ours again.
            if mode().0 != Mode::Top {
                lift(notch);
            }
        }
    });
}

/// Puts the notch back on top of other topmost windows (the taskbar) without activating it.
#[cfg(windows)]
fn lift(hwnd: windows::Win32::Foundation::HWND) {
    use windows::Win32::UI::WindowsAndMessaging::{SetWindowPos, HWND_TOPMOST, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE};
    let _ = unsafe { SetWindowPos(hwnd, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE) };
}

/// True when the taskbar sits above `notch` in the window stack.
#[cfg(windows)]
fn taskbar_above(notch: windows::Win32::Foundation::HWND) -> bool {
    use windows::core::w;
    use windows::Win32::UI::WindowsAndMessaging::{FindWindowW, GetWindow, GW_HWNDPREV};
    let Ok(tb) = (unsafe { FindWindowW(w!("Shell_TrayWnd"), None) }) else { return false };
    let mut h = unsafe { GetWindow(notch, GW_HWNDPREV) };
    while let Ok(w) = h {
        if w == tb {
            return true;
        }
        h = unsafe { GetWindow(w, GW_HWNDPREV) };
    }
    false
}

/// In the taskbar, clicking the taskbar (e.g. Show desktop) raises it over the capsule, and it
/// raises itself again after the click with no event to hook. Checking every 50 ms and lifting
/// only when it is above keeps the capsule from vanishing for half a second.
#[cfg(windows)]
fn keep_above_taskbar(app: AppHandle) {
    std::thread::spawn(move || loop {
        std::thread::sleep(Duration::from_millis(if mode().0 == Mode::Top { 500 } else { 50 }));
        if mode().0 == Mode::Top {
            continue;
        }
        if let Some(h) = app.get_webview_window("notch").and_then(|w| w.hwnd().ok()) {
            if taskbar_above(h) {
                lift(h);
            }
        }
    });
}

/// Always on top ("Stay behind windows" was removed in 1.12.12; an old setting is ignored).
fn apply_z_order(app: &AppHandle) {
    if let Some(win) = app.get_webview_window("notch") {
        // Tauri's always-on-top is under the macOS menu bar and would undo the level set there.
        #[cfg(target_os = "macos")]
        macos::float_above_menu_bar(&win);
        #[cfg(not(target_os = "macos"))]
        let _ = win.set_always_on_top(true);
    }
}

/// Windows minimises the windows of a screen that goes away (Win+P "Second screen only",
/// unplugging, a login that switches screens). The notch has no taskbar button to come back from,
/// so while it should show it is restored, without taking the focus. True when it was minimised.
fn restore_if_minimized(app: &AppHandle) -> bool {
    #[cfg(windows)]
    {
        if !SHOWN.load(Ordering::Relaxed) {
            return false;
        }
        let Some(hwnd) = app.get_webview_window("notch").and_then(|w| w.hwnd().ok()) else {
            return false;
        };
        use windows::Win32::UI::WindowsAndMessaging::{IsIconic, ShowWindowAsync, SW_SHOWNOACTIVATE};
        if unsafe { IsIconic(hwnd) }.as_bool() {
            let _ = unsafe { ShowWindowAsync(hwnd, SW_SHOWNOACTIVATE) };
            return true;
        }
    }
    let _ = app;
    false
}

/// Shows or hides the notch to match `show_notch` and the full-screen state, only on a change.
/// ShowWindow(SW_SHOWNOACTIVATE) so showing never steals focus (spec 5.7); no lock is held here.
fn apply_visibility(app: &AppHandle) {
    let show_notch = app.try_state::<AppState>().is_none_or(|s| s.settings().show_notch);
    let fullscreen = FULLSCREEN.load(Ordering::Relaxed);
    let want = fullscreen::should_show(show_notch, fullscreen);
    if SHOWN.load(Ordering::Relaxed) == want {
        return;
    }
    #[cfg(windows)]
    {
        // Look the window up first: if that fails, SHOWN stays put and the next tick retries.
        let Some(hwnd) = app.get_webview_window("notch").and_then(|w| w.hwnd().ok()) else {
            return;
        };
        use windows::Win32::UI::WindowsAndMessaging::{ShowWindow, SW_HIDE, SW_SHOWNOACTIVATE};
        let _ = unsafe { ShowWindow(hwnd, if want { SW_SHOWNOACTIVATE } else { SW_HIDE }) };
    }
    #[cfg(not(windows))]
    {
        let Some(w) = app.get_webview_window("notch") else { return };
        let _ = if want { w.show() } else { w.hide() };
    }
    SHOWN.store(want, Ordering::Relaxed);
    let _ = app.emit("notch-shown", want); // a hidden notch stops its animations (WebView2 is not told)
    #[cfg(all(debug_assertions, windows))]
    eprintln!("notch visible={want} show_notch={show_notch} fullscreen={fullscreen} foreground_class={}", fullscreen::foreground_class());
}

/// Brings a session's window to the front, restoring it if minimised (jump spec). False only when
/// the window is gone. Called only from the owner's click, so the notch owns the foreground and
/// Windows lets it hand that over.
#[tauri::command]
fn jump_session(state: State<AppState>, id: String) -> bool {
    let Some(hwnd) = state.session_window(&id).filter(|h| app_state::window_alive(*h)) else { return false };
    bring_forward(hwnd)
}

/// Brings a window to the front, restored if minimised; true if it exists (Windows may still
/// decline to bring it forward).
fn bring_forward(hwnd: isize) -> bool {
    #[cfg(windows)]
    {
        use windows::Win32::Foundation::HWND;
        use windows::Win32::UI::WindowsAndMessaging::{IsIconic, SetForegroundWindow, ShowWindowAsync, SW_RESTORE};
        let w = HWND(hwnd as *mut _);
        unsafe {
            if IsIconic(w).as_bool() {
                let _ = ShowWindowAsync(w, SW_RESTORE); // async: a hung app cannot freeze the notch
            }
            let _ = SetForegroundWindow(w);
        }
        true // the window exists; Windows may still decline to bring it forward
    }
    #[cfg(not(windows))]
    {
        let _ = hwnd;
        false
    }
}

/// The PC page's numbers (PC page design); the page asks every 2 s while it is open, and the
/// rates come from the difference with the previous ask.
#[tauri::command(async)] // off the main thread: reading the adapters can take a few ms
fn pc_stats() -> pc::PcView {
    static PREV: Mutex<Option<pc::Sample>> = Mutex::new(None);
    let mut prev = PREV.lock().unwrap_or_else(|e| e.into_inner());
    let (view, now) = pc::read(prev.as_ref());
    *prev = Some(now);
    view
}

/// Quieter music during a prayer alert (beat glow design): the page lowers other apps when the
/// prayer sound starts (if Lower other sound is on) and gives them back when it stops.
#[tauri::command]
fn duck(state: State<AppState>, on: bool) {
    if !on || state.settings().prayer_duck {
        duck::duck(on);
    }
}

/// The beat glow (beat glow design): the page asks while it should glow, and again each tick.
#[tauri::command]
fn beat_listen(app: AppHandle, on: bool, loud: bool) {
    beat::listen(app, on, loud)
}

/// The Music page's player, asked every 2 s while that page is open (music page design).
#[tauri::command(async)]
fn media_now() -> Option<media::MediaView> {
    media::now()
}

/// The Clipboard page's list, asked every 2 s while that page is open (clipboard design).
#[tauri::command(async)]
fn clip_history() -> Result<Vec<clip::Clip>, String> {
    #[cfg(windows)]
    return clip::history();
    #[cfg(not(windows))]
    Err("none".into())
}

/// A Clipboard page picture's small preview, asked once per picture while the page is open.
#[tauri::command(async)]
fn clip_picture(id: String) -> Result<String, String> {
    #[cfg(windows)]
    return clip::picture(id);
    #[cfg(not(windows))]
    {
        let _ = id;
        Err("none".into())
    }
}

/// Copies a Clipboard page item: it becomes what Ctrl+V pastes.
#[tauri::command(async)]
fn clip_copy(id: String) -> Result<(), String> {
    #[cfg(windows)]
    return clip::copy(id);
    #[cfg(not(windows))]
    {
        let _ = id;
        Err("none".into())
    }
}

/// The PC page's player buttons: "prev", "toggle" or "next" (now playing design).
#[tauri::command(async)]
fn media_control(action: String) -> Result<(), String> {
    media::control(&action)
}

/// The song and its lyric line, asked every 2 s while lyrics are on and the panel is closed
/// (lyrics design). None when lyrics are off or nothing plays.
#[tauri::command(async)]
fn lyrics_now(app: AppHandle, state: State<AppState>) -> Option<lyrics::LyricsNow> {
    if !state.settings().lyrics_on {
        return None;
    }
    let dir = app.path().app_config_dir().ok()?;
    lyrics::now(&dir)
}

/// The timed lines, asked by the page only when `lines_id` changes.
#[tauri::command(async)]
fn lyrics_lines() -> Vec<lyrics::Line> {
    lyrics::lines()
}

/// The album picture, asked by the page only when `art_id` changes.
#[tauri::command(async)]
fn media_art() -> Option<String> {
    media::art()
}

/// Wakes the PC thread now (weather turned on, or the prayer zone changed).
static PC_KICK: std::sync::OnceLock<std::sync::mpsc::Sender<()>> = std::sync::OnceLock::new();

/// The PC page's background work (PC page design): the low-battery alert every minute, and the
/// weather for the prayer zone's town every 30 minutes (5 after a failure). Nothing is sent with
/// weather off.
fn track_pc(app: AppHandle) {
    let (kick, woken) = std::sync::mpsc::channel::<()>();
    let _ = PC_KICK.set(kick);
    std::thread::spawn(move || {
        let mut armed = true;
        let mut coords: Option<(String, (String, (f64, f64)))> = None; // zone → (town, coordinates)
        let mut next_weather = std::time::Instant::now();
        let mut last_town = String::new();
        loop {
            let s = app.state::<AppState>().settings();
            if s.low_battery {
                if let Some(b) = pc::battery_now().filter(|b| pc::low_battery_due(&mut armed, Some(b))) {
                    toast(&app, format!("Battery at {}%", b.pct), "Plug in soon.".into());
                }
            }
            let zone = s.prayer_zone.clone();
            if s.weather_on && (zone != last_town || std::time::Instant::now() >= next_weather) {
                last_town = zone.clone();
                let places = prayer_zones::ZONES.iter().find(|(c, _)| *c == zone).map_or("Kuala Lumpur", |(_, p)| *p);
                // Best-effort revocation: the certificate is still checked, but Windows often cannot
                // reach Open-Meteo's revocation server (CRYPT_E_REVOCATION_OFFLINE), which failed every try.
                let run = |url: &str| {
                    let args = ["-s", "-f", "-m", "20", "-A", "Notch", "--ssl-revoke-best-effort", url];
                    SystemRunner.run(source::CURL, &args, Duration::from_secs(25)).ok()
                };
                // The zone's towns in turn, until one is found in the zone's own state.
                let found = coords.as_ref().filter(|(z, _)| *z == zone).map(|(_, c)| c.clone()).or_else(|| {
                    let states = weather::state_names(&zone);
                    let c = weather::towns_of(&zone, places).into_iter().take(4).find_map(|town| {
                        let at = weather::parse_geocode_in(&run(&weather::geocode_url(&town))?, states)?;
                        Some((town, at))
                    })?;
                    coords = Some((zone.clone(), c.clone()));
                    Some(c)
                });
                let town = found.as_ref().map_or_else(|| weather::town_of(places), |(t, _)| t.clone());
                let w = found.and_then(|(t, (lat, lon))| weather::parse_forecast(&t, &run(&weather::forecast_url(lat, lon))?));
                let ok = w.is_some();
                app.state::<AppState>().set_weather(&town, w);
                emit(&app, None);
                next_weather = std::time::Instant::now() + Duration::from_secs(if ok { 30 * 60 } else { 5 * 60 });
            }
            let _ = woken.recv_timeout(Duration::from_secs(60)); // or at once on a settings change
        }
    });
}

/// Whether the notch window is on screen now, for the page's start (it may miss the first event).
#[tauri::command]
fn notch_shown() -> bool {
    SHOWN.load(Ordering::Relaxed)
}

/// Turns on the GNOME helper that hides the notch in full screen, if it is installed. GNOME
/// loads it at once, or at the next login when it was installed during this one.
#[cfg(target_os = "linux")]
fn enable_gnome_helper() {
    let home = std::env::var_os("HOME").map(std::path::PathBuf::from).unwrap_or_default();
    let installed = [std::path::PathBuf::from("/usr/share"), home.join(".local/share")]
        .iter()
        .any(|d| d.join("gnome-shell/extensions").join(fullscreen::GNOME_HELPER).is_dir());
    let get = |key: &str| SystemRunner.run("gsettings", &["get", "org.gnome.shell", key], source::CLI_TIMEOUT);
    if let (true, Ok(on), Ok(off)) = (installed, get("enabled-extensions"), get("disabled-extensions")) {
        if let Some(list) = fullscreen::enable_helper(&on, &off) {
            let _ = SystemRunner.run("gsettings", &["set", "org.gnome.shell", "enabled-extensions", &list], source::CLI_TIMEOUT);
        }
    }
}

/// Every second checks for a full-screen app on the notch's monitor and applies the result.
/// On a single-monitor setup the D3D full-screen hint counts too (spec 5.6).
#[cfg(windows)]
fn track_fullscreen(app: AppHandle) {
    std::thread::spawn(move || loop {
        std::thread::sleep(Duration::from_secs(1));
        let device = NOTCH_MONITOR.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let hwnd = app.get_webview_window("notch").and_then(|w| w.hwnd().ok());
        if let (Some(device), Some(hwnd)) = (device, hwnd) {
            let single = app.available_monitors().is_ok_and(|m| m.len() == 1);
            let full = fullscreen::foreground_fullscreen_on(&device, hwnd.0 as isize)
                || (single && fullscreen::quns_d3d_fullscreen());
            FULLSCREEN.store(full, Ordering::Relaxed);
        }
        apply_visibility(&app);
    });
}

/// The events folder, for the crash hook below (set once the app knows where it lives).
static EVENTS_DIR: std::sync::OnceLock<std::path::PathBuf> = std::sync::OnceLock::new();

fn main() {
    // Run by Claude Code's hooks and by the uninstaller: do the job and leave, no window, no notch.
    // args_os: a path that is not valid Unicode must not panic inside a hook.
    let args: Vec<std::ffi::OsString> = std::env::args_os().collect();
    match args.get(1).and_then(|a| a.to_str()) {
        Some("--hook") => {
            if let Some(dir) = args.get(2) {
                let _ = hooks::run_hook(std::path::Path::new(dir), &mut std::io::stdin());
            }
            return; // always exit 0: a hook must never get in Claude's way
        }
        Some("--unhook") => {
            // The app's own folder (tauri.conf.json identifier); no Tauri runs in this mode.
            let config = if cfg!(windows) {
                std::env::var_os("APPDATA").map(std::path::PathBuf::from)
            } else {
                std::env::var_os("XDG_CONFIG_HOME").map(std::path::PathBuf::from).or_else(|| Some(std::path::PathBuf::from(std::env::var_os("HOME")?).join(".config")))
            };
            let marker = config.unwrap_or_default()
                .join("com.hanifmuhd.claudenotch")
                .join(hooks::REHOOK_MARKER);
            if let Err(e) = hooks::unhook(&SystemRunner, &marker) {
                eprintln!("unhook: {}", e.message());
            }
            return;
        }
        _ => {}
    }
    // Ubuntu's Wayland ignores where a window asks to go; through XWayland the notch can sit
    // centred under the top bar. WebKit's DMA-BUF renderer draws nothing in VMs and on some GPUs.
    #[cfg(target_os = "linux")]
    for (k, v) in [("GDK_BACKEND", "x11"), ("WEBKIT_DISABLE_DMABUF_RENDERER", "1")] {
        if std::env::var_os(k).is_none() {
            std::env::set_var(k, v); // still single-threaded here
        }
    }
    // Anthropic's installer puts claude.exe here and adds it to PATH, but a Notch started before
    // the install keeps its old PATH: look here first, so a fresh install is found at once.
    if let Some(home) = std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }) {
        let bins = extra_bins(std::path::Path::new(&home), cfg!(target_os = "macos"));
        let old = std::env::var_os("PATH").unwrap_or_default();
        if let Ok(path) = std::env::join_paths(bins.into_iter().chain(std::env::split_paths(&old))) {
            std::env::set_var("PATH", path); // before any thread starts
        }
    }
    // A crash of the main thread ends the app like Quit does: drop the events folder so Claude's
    // hooks stop writing prompts and tool output to disk. Other threads' panics are survived, so
    // they keep it.
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        if std::thread::current().name() == Some("main") {
            if let Some(dir) = EVENTS_DIR.get() {
                let _ = std::fs::remove_dir_all(dir);
            }
        }
        default_hook(info);
    }));
    tauri::Builder::default()
        // Must be the first plugin. A second launch just exits; the running copy carries on.
        .plugin(tauri_plugin_single_instance::init(|_app, _args, _cwd| {}))
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_autostart::init(tauri_plugin_autostart::MacosLauncher::LaunchAgent, None))
        .on_window_event(|window, event| {
            if let (WindowEvent::ScaleFactorChanged { .. }, "notch") = (event, window.label()) {
                let app = window.app_handle().clone();
                std::thread::spawn(move || replace(&app));
            }
        })
        .invoke_handler(tauri::generate_handler![
            get_view,
            refresh_now,
            get_settings,
            save_settings,
            list_screens,
            set_hit_rects,
            get_zones,
            check_update,
            open_settings,
            open_link,
            clip_history,
            clip_copy,
            clip_picture,
            save_sound,
            remove_sound,
            read_sound,
            sound_files,
            install_update,
            focus_previous,
            notch_shown,
            jump_session,
            pc_stats,
            media_now,
            media_control,
            move_notch,
            media_art,
            lyrics_now,
            lyrics_lines,
            list_distros,
            install_claude,
            login_claude,
            get_task_alerts,
            set_task_alerts,
            sessions_seen,
            beat_listen,
            duck
        ])
        .setup(|app| {
            let path = app.path().app_config_dir()?.join("settings.json");
            duck::init(&app.path().app_config_dir()?); // gives back what a crash left quiet
            app.manage(AppState::new(settings::load(&path), path));
            // The hooks only write into an existing folder, so it must exist before they fire.
            if let Err(e) = std::fs::create_dir_all(app.state::<AppState>().events_dir()) {
                eprintln!("hooks: events folder: {e}");
            }
            let _ = EVENTS_DIR.set(app.state::<AppState>().events_dir());
            tray::build(app.handle())?;
            #[cfg(windows)]
            register_hotkey(app.handle().clone());
            track_events(app.handle().clone());
            track_prayer(app.handle().clone());
            track_pc(app.handle().clone());
            let handle = app.handle().clone();
            capture::watch(move |c| {
                if handle.state::<AppState>().set_capture(c) {
                    emit(&handle, None);
                }
            });
            refresh_hooks(app.handle().clone());
            apply_visibility(app.handle()); // show_notch=false must not flash the notch at launch
            #[cfg(debug_assertions)]
            if std::env::var_os("NOTCH_TEST_TOAST").is_some() {
                let now = Local::now();
                let sample = AlertEvent::Crossed(alerts::LimitKind::Session, 91.0, chrono::Utc::now() + chrono::Duration::minutes(90));
                let (title, body) = view::toast_text(&sample, now);
                let r = app.notification().builder().title(title).body(body).show();
                eprintln!("test toast show() -> {r:?}");
            }
            let handle = app.handle().clone();
            std::thread::spawn(move || loop {
                let last = *LAST_REFRESH_START.lock().unwrap_or_else(|e| e.into_inner());
                let back = handle.state::<AppState>().take_back_due(Utc::now());
                let came_back = !back.is_empty();
                if came_back {
                    announce_back(&handle, back);
                }
                // Refresh on its own thread, so a slow fetch over WSL never delays the next
                // check for a reset (refresh() runs one at a time by itself).
                if came_back || due(Utc::now(), last) {
                    let h = handle.clone();
                    std::thread::spawn(move || refresh(&h));
                }
                std::thread::sleep(REFRESH_CHECK);
            });
            // Places at start, then again whenever a monitor is plugged, unplugged or changed, or
            // when Windows minimised the notch.
            let handle = app.handle().clone();
            std::thread::spawn(move || {
                let mut seen = None;
                loop {
                    let now = screens(&handle);
                    if restore_if_minimized(&handle) || seen.as_ref() != Some(&now) {
                        replace(&handle);
                        seen = Some(now);
                    }
                    std::thread::sleep(MONITOR_POLL);
                }
            });
            #[cfg(windows)]
            {
                if let Some(w) = app.get_webview_window("notch") {
                    let _ = w.set_ignore_cursor_events(true); // until the pointer is over the shape
                }
                track_pointer(app.handle().clone());
                track_taskbar(app.handle().clone());
                keep_above_taskbar(app.handle().clone());
                track_foreground(app.handle().clone());
                track_fullscreen(app.handle().clone());
            }
            #[cfg(target_os = "linux")]
            {
                if let Some(w) = app.get_webview_window("notch") {
                    let _ = w.set_ignore_cursor_events(true); // until the page reports its shape
                }
                std::thread::spawn(enable_gnome_helper);
            }
            #[cfg(target_os = "macos")]
            {
                let _ = app.set_activation_policy(tauri::ActivationPolicy::Accessory); // menu bar icon, no Dock icon
                if let Some(w) = app.get_webview_window("notch") {
                    macos::float_above_menu_bar(&w);
                    let _ = w.set_ignore_cursor_events(true); // until the pointer is over the shape
                }
                track_pointer(app.handle().clone());
            }
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("error while building Notch")
        .run(|app, event| {
            // The hooks only write while this folder exists, so after Quit nothing of Claude's
            // (prompts, tool output) is left on disk. Start creates it again.
            if let tauri::RunEvent::Exit = event {
                duck::restore_now(); // never leave other apps quiet after Quit
                if let Some(state) = app.try_state::<AppState>() {
                    let _ = std::fs::remove_dir_all(state.events_dir());
                }
            }
        });
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    #[test]
    fn mac_also_looks_in_homebrew() {
        let h = Path::new("/Users/a");
        assert_eq!(super::extra_bins(h, false), vec![h.join(".local/bin")]);
        assert_eq!(
            super::extra_bins(h, true),
            vec![h.join(".local/bin"), "/opt/homebrew/bin".into(), "/usr/local/bin".into()]
        );
    }

    #[test]
    fn terminal_file_keeps_the_script_as_is() {
        let s = "echo 'hi'; read -rp 'Press Enter.'";
        assert_eq!(super::command_file(s), format!("#!/bin/bash\n{s}\n"));
    }

    use super::{due, prayer, prayer_texts, still_showing, view};
    use chrono::{Duration, Utc};

    #[test]
    fn open_link_knows_only_its_two_pages() {
        assert_eq!(super::link_url("help"), Some("https://github.com/hanifmuhd/notch/blob/main/docs/GUIDE.md"));
        assert_eq!(super::link_url("news"), Some("https://github.com/hanifmuhd/notch/releases"));
        assert_eq!(super::link_url("https://example.com"), None);
    }

    #[test]
    fn refresh_is_due_after_five_minutes_of_wall_clock() {
        let t = Utc::now();
        assert!(!due(t + Duration::seconds(299), t));
        assert!(due(t + Duration::seconds(300), t));
        assert!(due(t + Duration::hours(8), t)); // woke from sleep
        assert!(due(t - Duration::hours(1), t)); // clock moved back
        assert!(due(t, chrono::DateTime::<Utc>::MIN_UTC)); // never refreshed
    }

    #[test]
    fn prayer_alert_copy() {
        use chrono::TimeZone;
        let t = chrono_tz::Asia::Kuala_Lumpur.with_ymd_and_hms(2026, 11, 4, 18, 58, 0).unwrap().with_timezone(&Utc);
        let (title, b) = prayer_texts(&prayer::Alert::Time(prayer::Prayer::Maghrib, t));
        assert_eq!(title, "Maghrib — It's time to pray");
        assert_eq!((b.text.as_str(), b.short.as_str(), b.seconds), ("Maghrib · It's time to pray · 18:58", "Maghrib · 18:58", 60));
        let (title, b) = prayer_texts(&prayer::Alert::Remind(prayer::Prayer::Maghrib, t, 10));
        assert_eq!(title, "Maghrib in 10 min");
        assert_eq!((b.text.as_str(), b.seconds), ("Maghrib in 10 min · 18:58", 20));
    }

    #[test]
    fn banner_kind_is_time_or_remind() {
        use chrono::TimeZone;
        let t = chrono_tz::Asia::Kuala_Lumpur.with_ymd_and_hms(2026, 11, 4, 18, 58, 0).unwrap().with_timezone(&Utc);
        assert_eq!(prayer_texts(&prayer::Alert::Time(prayer::Prayer::Maghrib, t)).1.kind, "time");
        assert_eq!(prayer_texts(&prayer::Alert::Remind(prayer::Prayer::Maghrib, t, 10)).1.kind, "remind");
    }

    #[test]
    fn banner_fired_before_the_page_listens_is_still_shown() {
        let b = view::Banner { text: "Subuh in 10 min · 05:48".into(), short: "Subuh · 05:48".into(), seconds: 20, kind: "remind" };
        assert_eq!(still_showing(&b, std::time::Duration::from_millis(2500)).map(|x| x.seconds), Some(18));
        assert_eq!(still_showing(&b, std::time::Duration::from_secs(19)).map(|x| x.seconds), Some(1));
        assert!(still_showing(&b, std::time::Duration::from_secs(20)).is_none());
    }
}
