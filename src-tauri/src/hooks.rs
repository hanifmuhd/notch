//! Adds and removes the app's own Claude Code hooks in Claude's settings.json (spec 5.1).
//! Only hook objects whose command contains `MARKER` are ever touched.

use crate::settings::write_atomic;
use crate::source::{wsl_running, Runner, Source, CLI_TIMEOUT};
use serde::Serialize;
use serde_json::{json, Map, Value};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

pub const MARKER: &str = "claude-notch";
pub const EVENTS: [&str; 6] = ["Notification", "PermissionRequest", "Stop", "UserPromptSubmit", "SessionEnd", "PostToolUse"];
pub const HINT_NOT_FOUND: &str = "Install or find Claude Code first";
pub const HINT_START_WSL: &str = "Start WSL to change this";
const INVALID_JSON: &str = "Couldn't read Claude's settings.json, so nothing was changed";

#[derive(Debug, PartialEq)]
pub enum HookError {
    InvalidJson,
    Io(String),
}

impl HookError {
    /// Text for the Settings switch.
    pub fn message(&self) -> String {
        match self {
            HookError::InvalidJson => INVALID_JSON.to_string(),
            HookError::Io(e) => e.clone(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Target {
    Windows,
    Wsl { distro: String },
}

/// The Task alerts switch as Settings shows it.
#[derive(Serialize, Debug, PartialEq)]
pub struct TaskAlerts {
    pub on: bool,
    pub available: bool,
    pub hint: Option<String>,
}

/// One bash line that copies the hook's stdin into the events folder and always exits 0.
/// No mkdir: once the app's folder is gone, the hook does nothing.
pub fn hook_command(events_dir_in_shell: &str) -> String {
    let dir = events_dir_in_shell.replace('\'', r"'\''");
    format!(r#"d='{dir}'; [ -d "$d" ] && {{ f="$d/$(date +%s%N)-$$"; cat > "$f.tmp" && mv "$f.tmp" "$f.json"; }}; true # {MARKER}"#)
}

/// The hook for Claude Code in WSL: the bash line, run by Linux's shell.
pub fn bash_hook(dir_in_shell: &str) -> Value {
    json!({ "type": "command", "command": hook_command(dir_in_shell) })
}

/// The hook for Claude Code on Windows: runs Notch itself with no shell ("exec form"). Windows
/// Claude Code runs shell hooks in Git Bash, or in PowerShell when Git for Windows is missing,
/// where the bash line failed on every event. The exe path carries the marker.
pub fn exe_hook(exe: &str, win_events_dir: &str) -> Value {
    json!({ "type": "command", "command": exe, "args": ["--hook", win_events_dir] })
}

/// The hook fields `events::parse_event` reads; everything else is dropped by `run_hook`.
const KEPT_KEYS: [&str; 6] = ["session_id", "cwd", "hook_event_name", "notification_type", "message", "tool_name"];

/// `claude-notch.exe --hook <dir>`: copies the hook's stdin into the events folder, like the bash
/// line: only when the folder exists (the app is running), through a `.tmp` so a half-written
/// file is never read.
pub fn run_hook(dir: &Path, input: &mut dyn std::io::Read) -> io::Result<()> {
    if !dir.is_dir() {
        return Ok(());
    }
    let mut raw = Vec::new();
    std::io::Read::read_to_end(&mut std::io::Read::take(input, 16 << 20), &mut raw)?;
    // Only what the app reads goes on disk: never the prompt or tool input and output, which can
    // hold file contents and keys. A payload that is not JSON writes nothing.
    let Ok(Value::Object(all)) = serde_json::from_slice::<Value>(&raw) else { return Ok(()) };
    let kept: Map<String, Value> = all.into_iter().filter(|(k, _)| KEPT_KEYS.contains(&k.as_str())).collect();
    let text = serde_json::to_vec(&Value::Object(kept)).map_err(io::Error::other)?;
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos();
    let base = dir.join(format!("{nanos}-{}", std::process::id()));
    std::fs::write(base.with_extension("tmp"), &text)?;
    std::fs::rename(base.with_extension("tmp"), base.with_extension("json"))
}

/// False for a Mac app running from a temporary place: straight from the opened .dmg
/// (/Volumes) or from Downloads, which macOS runs from a random AppTranslocation copy. A hook
/// pointing there breaks once Notch closes.
pub fn hookable_exe(exe: &Path) -> bool {
    !exe.starts_with("/Volumes") && !exe.components().any(|c| c.as_os_str() == "AppTranslocation")
}

/// The hook object for a target.
pub fn hook_for(target: &Target, win_events_dir: &Path, runner: &dyn Runner) -> Result<Value, HookError> {
    match target {
        Target::Windows => {
            let exe = std::env::current_exe().map_err(|e| HookError::Io(format!("Couldn't find Notch's program: {e}")))?;
            if cfg!(target_os = "macos") && !hookable_exe(&exe) {
                return Err(HookError::Io("Move Notch to your Applications folder first, then turn task alerts on again.".into()));
            }
            Ok(exe_hook(&exe.to_string_lossy(), &win_events_dir.to_string_lossy()))
        }
        Target::Wsl { distro } => Ok(bash_hook(&wsl_events_dir(distro, win_events_dir, runner)?)),
    }
}

/// `claude-notch --unhook` (the uninstaller): takes Notch's hooks out of this system's Claude
/// settings and, on Windows, every WSL distro's, so none is left behind. One that fails does not
/// stop the rest; the first error is returned.
pub fn unhook(runner: &dyn Runner, marker: &Path) -> Result<(), HookError> {
    let distros = if cfg!(windows) { crate::source::list_distros(runner) } else { Vec::new() };
    let wsl = distros.into_iter().filter_map(|distro| settings_path(&Target::Wsl { distro }, runner).ok());
    let mut result = Ok(());
    for path in std::iter::once(settings_path(&Target::Windows, runner)?).chain(wsl) {
        let done = unhook_at(&path, marker);
        if result.is_ok() {
            result = done;
        }
    }
    result
}

/// The note `--unhook` leaves in the app's folder when it took hooks out. A manual upgrade runs
/// the old uninstaller first; the new version reads the note at start and turns them back on.
pub const REHOOK_MARKER: &str = "hooks-were-on";

pub fn unhook_at(settings: &Path, marker: &Path) -> Result<(), HookError> {
    let was_on = std::fs::read_to_string(settings).is_ok_and(|t| is_installed(&t));
    apply_at(settings, false, &Value::Null)?;
    if was_on {
        if let Some(dir) = marker.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let _ = std::fs::write(marker, b"");
    }
    // The copy kept before Notch's first edit can hold old settings (even keys): it goes too.
    let mut backup = settings.as_os_str().to_owned();
    backup.push(".notch-backup");
    let _ = std::fs::remove_file(backup);
    Ok(())
}

/// Only a JSON object is edited; anything else is refused as it is.
fn parse(json: &str) -> Result<Map<String, Value>, HookError> {
    match serde_json::from_str(json) {
        Ok(Value::Object(root)) => Ok(root),
        _ => Err(HookError::InvalidJson),
    }
}

fn pretty(root: Map<String, Value>) -> Result<String, HookError> {
    serde_json::to_string_pretty(&Value::Object(root)).map_err(|e| HookError::Io(e.to_string()))
}

/// Notch's own hook: the WSL bash line (marked, no args) or Notch's exe run with `--hook`.
fn ours(hook: &Value) -> bool {
    let marked = hook.get("command").and_then(Value::as_str).is_some_and(|c| c.contains(MARKER));
    match hook.get("args").and_then(Value::as_array) {
        None => marked,
        Some(args) => marked && args.first().and_then(Value::as_str) == Some("--hook"),
    }
}

/// Drops our hook objects and the groups this left empty. Returns the events whose arrays
/// this left empty, for `prune`; containers that were empty before are not ours to drop.
fn strip(hooks: &mut Map<String, Value>) -> Vec<String> {
    let mut emptied = vec![];
    for (event, groups) in hooks.iter_mut() {
        let Value::Array(groups) = groups else { continue };
        let before = groups.len();
        groups.retain_mut(|group| {
            let Some(Value::Array(list)) = group.get_mut("hooks") else { return true };
            let n = list.len();
            list.retain(|h| !ours(h));
            !(list.is_empty() && n > 0)
        });
        if groups.is_empty() && before > 0 {
            emptied.push(event.clone());
        }
    }
    emptied
}

/// Drops the emptied event arrays that are still empty, then `hooks` if that emptied it.
fn prune(root: &mut Map<String, Value>, emptied: &[String]) {
    let Some(Value::Object(hooks)) = root.get_mut("hooks") else { return };
    for event in emptied {
        if hooks.get(event).and_then(Value::as_array).is_some_and(Vec::is_empty) {
            hooks.shift_remove(event);
        }
    }
    if hooks.is_empty() && !emptied.is_empty() {
        root.shift_remove("hooks");
    }
}

/// Replaces any old entries of ours with one group per event; everything else stays in place.
pub fn install(json: &str, hook: &Value) -> Result<String, HookError> {
    let mut root = parse(json)?;
    let Value::Object(hooks) = root.entry("hooks").or_insert_with(|| json!({})) else {
        return Err(HookError::InvalidJson);
    };
    let emptied = strip(hooks);
    for event in EVENTS {
        let Value::Array(groups) = hooks.entry(event).or_insert_with(|| json!([])) else {
            return Err(HookError::InvalidJson);
        };
        groups.push(json!({ "hooks": [hook] }));
    }
    prune(&mut root, &emptied);
    pretty(root)
}

pub fn remove(json: &str) -> Result<String, HookError> {
    let mut root = parse(json)?;
    let emptied = match root.get_mut("hooks") {
        Some(Value::Object(hooks)) => strip(hooks),
        _ => vec![],
    };
    prune(&mut root, &emptied);
    pretty(root)
}

pub fn is_installed(json: &str) -> bool {
    let Ok(root) = parse(json) else { return false };
    root.get("hooks").and_then(Value::as_object).is_some_and(|hooks| {
        hooks
            .values()
            .filter_map(Value::as_array)
            .flatten()
            .filter_map(|group| group.get("hooks")?.as_array())
            .flatten()
            .any(ours)
    })
}

/// Which install the switch edits, or the hint for a disabled switch. A stopped distro is
/// never booted when Start WSL is off.
pub fn target_for(source: Option<&Source>, start_wsl: bool, runner: &dyn Runner) -> Result<Target, &'static str> {
    match source {
        None | Some(Source::NotFound) => Err(HINT_NOT_FOUND),
        Some(Source::Local) => Ok(Target::Windows),
        Some(Source::Wsl { distro }) if !start_wsl && !wsl_running(runner, distro) => Err(HINT_START_WSL),
        Some(Source::Wsl { distro }) => Ok(Target::Wsl { distro: distro.clone() }),
    }
}

pub fn settings_path(target: &Target, runner: &dyn Runner) -> Result<PathBuf, HookError> {
    let home = match target {
        Target::Windows => PathBuf::from(
            std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).ok_or_else(|| HookError::Io("Couldn't find your user folder".into()))?,
        ),
        Target::Wsl { distro } => {
            let out = runner
                .run("wsl.exe", &["-d", distro, "--", "bash", "-lc", r#"printf %s "$HOME""#], CLI_TIMEOUT)
                .unwrap_or_default();
            // A login shell may print a banner first; printf's output is the last line.
            let home = out.trim_end().lines().last().unwrap_or("");
            if !home.starts_with('/') {
                return Err(HookError::Io("Couldn't find your home folder in WSL".into()));
            }
            PathBuf::from(format!(r"\\wsl.localhost\{distro}{}", home.replace('/', "\\")))
        }
    };
    Ok(home.join(".claude").join("settings.json"))
}

/// The events folder as WSL sees it (`/mnt/c/...`), for the bash hook.
fn wsl_events_dir(distro: &str, win_dir: &Path, runner: &dyn Runner) -> Result<String, HookError> {
    // --exec skips the Linux shell, which would eat the backslashes.
    let out = runner
        .run("wsl.exe", &["-d", distro, "--exec", "wslpath", "-u", &win_dir.to_string_lossy()], CLI_TIMEOUT)
        .unwrap_or_default();
    let dir = out.trim();
    if !dir.starts_with('/') {
        return Err(HookError::Io("Couldn't reach WSL to set up task alerts".into()));
    }
    Ok(dir.to_string())
}

/// Turns the hooks on or off in the settings.json at `path`. A missing file counts as `{}`;
/// invalid JSON is left alone. The file as it was before the first edit is kept once in
/// `settings.json.notch-backup`.
pub fn apply_at(path: &Path, on: bool, hook: &Value) -> Result<(), HookError> {
    // Switch flips and a source-change move run on separate threads and share one `.tmp`.
    static EDIT: Mutex<()> = Mutex::new(());
    let _edit = EDIT.lock().unwrap_or_else(|e| e.into_inner());
    let io_err = |e: io::Error| HookError::Io(format!("Couldn't update Claude's settings.json: {e}"));
    let old = match std::fs::read_to_string(path) {
        Ok(text) => Some(text),
        Err(e) if e.kind() == io::ErrorKind::NotFound => None,
        Err(e) if e.kind() == io::ErrorKind::InvalidData => return Err(HookError::InvalidJson),
        Err(e) => return Err(io_err(e)),
    };
    let current = old.as_deref().unwrap_or("{}");
    let mut next = if on { install(current, hook)? } else { remove(current)? };
    if current.ends_with('\n') {
        next.push('\n');
    }
    // Off with nothing of ours must not reformat the owner's file.
    if next == current || (!on && !is_installed(current)) {
        return Ok(());
    }
    if let Some(text) = &old {
        let mut backup = path.as_os_str().to_owned();
        backup.push(".notch-backup");
        let backup = PathBuf::from(backup);
        if !backup.try_exists().map_err(io_err)? {
            write_atomic(&backup, text).map_err(io_err)?;
        }
    }
    write_atomic(path, &next).map_err(io_err)
}

pub fn apply(target: &Target, on: bool, win_events_dir: &Path, runner: &dyn Runner) -> Result<(), HookError> {
    let path = settings_path(target, runner)?;
    let hook = if on { hook_for(target, win_events_dir, runner)? } else { Value::Null };
    apply_at(&path, on, &hook)
}

/// Read from the file each time, so manual edits show truthfully.
fn installed(target: &Target, runner: &dyn Runner) -> bool {
    settings_path(target, runner)
        .ok()
        .and_then(|p| std::fs::read_to_string(p).ok())
        .is_some_and(|text| is_installed(&text))
}

pub fn status(source: Option<&Source>, start_wsl: bool, runner: &dyn Runner) -> TaskAlerts {
    match target_for(source, start_wsl, runner) {
        Err(hint) => TaskAlerts { on: false, available: false, hint: Some(hint.into()) },
        Ok(target) => TaskAlerts { on: installed(&target, runner), available: true, hint: None },
    }
}

/// Turns alerts on or off in the chosen Claude Code (its error is shown), then in every other one
/// on the PC, so alerts come from wherever Claude Code runs; one of those failing is skipped.
pub fn set(source: Option<&Source>, start_wsl: bool, on: bool, win_events_dir: &Path, runner: &dyn Runner) -> Result<TaskAlerts, String> {
    let target = target_for(source, start_wsl, runner)?;
    apply(&target, on, win_events_dir, runner).map_err(|e| e.message())?;
    for other in all_targets(runner).into_iter().filter(|t| *t != target) {
        let _ = apply(&other, on, win_events_dir, runner);
    }
    Ok(TaskAlerts { on, available: true, hint: None })
}

/// Every Claude Code on this PC: Windows' (or Linux's) and each running WSL distro's. A stopped
/// distro is never booted for this (Docker's would be too); Notch's next start picks it up, and
/// hooks once added stay.
pub fn all_targets(runner: &dyn Runner) -> Vec<Target> {
    let mut all = Vec::new();
    if crate::source::local_has_claude(runner) {
        all.push(Target::Windows);
    }
    if cfg!(windows) {
        for distro in crate::source::list_distros(runner) {
            if crate::source::wsl_running(runner, &distro) && crate::source::wsl_has_claude(runner, &distro) {
                all.push(Target::Wsl { distro });
            }
        }
    }
    all
}

/// After a source change: if alerts were on (the old install had our hooks), makes sure the new
/// one has them too. The old one keeps its hooks, since alerts come from every Claude Code.
pub fn move_hooks(old: Option<&Source>, new: Option<&Source>, start_wsl: bool, win_events_dir: &Path, runner: &dyn Runner) -> Result<(), HookError> {
    let (Ok(from), Ok(to)) = (target_for(old, start_wsl, runner), target_for(new, start_wsl, runner)) else { return Ok(()) };
    if to == from || !installed(&from, runner) {
        return Ok(());
    }
    apply(&to, true, win_events_dir, runner)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::source::RunError;
    use serde_json::Value;
    use std::cell::RefCell;
    use std::time::Duration;

    const CMD_TEXT: &str = "d='/x'; true # claude-notch";
    fn cmd() -> Value {
        serde_json::json!({ "type": "command", "command": CMD_TEXT })
    }

    fn parse(s: &str) -> Value {
        serde_json::from_str(s).unwrap()
    }

    #[test]
    fn windows_hook_runs_notch_itself_with_no_shell() {
        let h = exe_hook(r"C:\Users\a b\AppData\Local\Notch\claude-notch.exe", r"C:\Users\a b\AppData\Roaming\x\events");
        assert_eq!(
            h,
            serde_json::json!({"type": "command", "command": r"C:\Users\a b\AppData\Local\Notch\claude-notch.exe",
                "args": ["--hook", r"C:\Users\a b\AppData\Roaming\x\events"]})
        );
        assert!(ours(&h), "the exe path carries the marker");
        let on = install("{}", &h).unwrap();
        assert!(is_installed(&on));
        assert!(!is_installed(&remove(&on).unwrap()));
    }

    #[test]
    fn exe_hook_replaces_the_old_bash_hook() {
        let old = install("{}", &bash_hook("/c/Users/u/events")).unwrap();
        let new = install(&old, &exe_hook(r"C:\N\claude-notch.exe", r"C:\e")).unwrap();
        let v = parse(&new);
        let stop = v["hooks"]["Stop"].as_array().unwrap();
        assert_eq!(stop.len(), 1);
        assert_eq!(stop[0]["hooks"][0]["args"][0], "--hook");
    }

    #[test]
    fn run_hook_copies_stdin_into_an_existing_folder_only() {
        let dir = std::env::temp_dir().join(format!("notch-hook-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        run_hook(&dir, &mut &b"{\"session_id\":\"a\"}"[..]).unwrap();
        assert!(!dir.exists(), "no folder: nothing written, nothing made");
        std::fs::create_dir_all(&dir).unwrap();
        run_hook(&dir, &mut &b"{\"session_id\":\"a\"}"[..]).unwrap();
        let files: Vec<_> = std::fs::read_dir(&dir).unwrap().map(|e| e.unwrap().path()).collect();
        assert_eq!(files.len(), 1);
        assert!(files[0].extension().is_some_and(|e| e == "json"));
        assert_eq!(std::fs::read_to_string(&files[0]).unwrap(), "{\"session_id\":\"a\"}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn run_hook_keeps_only_what_notch_reads() {
        let dir = std::env::temp_dir().join(format!("notch-hook-keep-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let input = br#"{"session_id":"s","cwd":"C:\\p","hook_event_name":"PostToolUse","tool_name":"Bash","prompt":"my secret","tool_input":{"command":"cat .env"},"tool_response":"API_KEY=abc"}"#;
        run_hook(&dir, &mut &input[..]).unwrap();
        run_hook(&dir, &mut &b"not json"[..]).unwrap();
        let files: Vec<_> = std::fs::read_dir(&dir).unwrap().map(|e| e.unwrap().path()).collect();
        assert_eq!(files.len(), 1, "a payload that is not JSON writes nothing");
        let kept: Value = serde_json::from_str(&std::fs::read_to_string(&files[0]).unwrap()).unwrap();
        assert_eq!(kept, serde_json::json!({"session_id":"s","cwd":"C:\\p","hook_event_name":"PostToolUse","tool_name":"Bash"}));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn only_our_hooks_are_ours() {
        assert!(ours(&exe_hook(r"C:\N\claude-notch.exe", r"C:\e")));
        assert!(ours(&bash_hook("/e")));
        let mine = serde_json::json!({"type":"command","command":r"C:\dev\claude-notch\tool.exe","args":["--lint"]});
        assert!(!ours(&mine), "a user's own program under a claude-notch folder is not ours");
    }

    #[test]
    fn unhook_leaves_a_note_only_when_hooks_were_on() {
        let dir = std::env::temp_dir().join(format!("notch-unhook-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let (settings, marker) = (dir.join("settings.json"), dir.join("app").join(REHOOK_MARKER));
        std::fs::write(&settings, "{}").unwrap();
        unhook_at(&settings, &marker).unwrap();
        assert!(!marker.exists(), "nothing was on: no note");
        apply_at(&settings, true, &exe_hook(r"C:\N\claude-notch.exe", r"C:\e")).unwrap();
        unhook_at(&settings, &marker).unwrap();
        assert!(!is_installed(&std::fs::read_to_string(&settings).unwrap()));
        assert!(marker.exists(), "an upgrade's uninstall must let the new version turn them back on");
        assert!(!dir.join("settings.json.notch-backup").exists(), "the backup goes too");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn no_hooks_from_a_temporary_app_path() {
        assert!(!hookable_exe(Path::new("/private/var/folders/x/T/AppTranslocation/ABC/d/Notch.app/Contents/MacOS/claude-notch")));
        assert!(!hookable_exe(Path::new("/Volumes/Notch/Notch.app/Contents/MacOS/claude-notch")));
        assert!(hookable_exe(Path::new("/Applications/Notch.app/Contents/MacOS/claude-notch")));
        assert!(hookable_exe(Path::new("/usr/bin/claude-notch")));
    }

    #[test]
    fn hook_command_shape() {
        assert_eq!(
            hook_command("/mnt/c/U/events"),
            r#"d='/mnt/c/U/events'; [ -d "$d" ] && { f="$d/$(date +%s%N)-$$"; cat > "$f.tmp" && mv "$f.tmp" "$f.json"; }; true # claude-notch"#
        );
        // A quote in a user name must not break out of the single-quoted folder.
        assert!(hook_command("/c/Users/O'Brien").starts_with(r#"d='/c/Users/O'\''Brien'; "#));
    }

    #[test]
    fn install_into_empty_and_foreign() {
        let v = parse(&install("{}", &cmd()).unwrap());
        for e in EVENTS {
            assert_eq!(v["hooks"][e][0]["hooks"][0]["command"], CMD_TEXT);
            assert_eq!(v["hooks"][e][0]["hooks"][0]["type"], "command");
        }
        let foreign = r#"{"model":"x","hooks":{"Stop":[{"hooks":[{"type":"command","command":"orca"}]}]}}"#;
        let v = parse(&install(foreign, &cmd()).unwrap());
        assert_eq!(v["hooks"]["Stop"][0]["hooks"][0]["command"], "orca");
        assert_eq!(v["hooks"]["Stop"].as_array().unwrap().len(), 2);
        assert_eq!(v["model"], "x");
    }

    #[test]
    fn install_is_idempotent() {
        let a = install("{}", &cmd()).unwrap();
        assert_eq!(install(&a, &cmd()).unwrap(), a);
        assert_eq!(remove("{}").unwrap(), "{}");
    }

    #[test]
    fn new_folder_replaces_the_old_command() {
        let a = install("{}", &cmd()).unwrap();
        let v = parse(&install(&a, &serde_json::json!({ "type": "command", "command": "d='/y'; true # claude-notch" })).unwrap());
        for e in EVENTS {
            assert_eq!(v["hooks"][e].as_array().unwrap().len(), 1);
            assert_eq!(v["hooks"][e][0]["hooks"][0]["command"], "d='/y'; true # claude-notch");
        }
    }

    #[test]
    fn remove_keeps_foreign_matcher_group() {
        let start = r#"{"hooks":{"Notification":[{"matcher":"x","hooks":[{"type":"command","command":"orca"}]}]}}"#;
        let back = parse(&remove(&install(start, &cmd()).unwrap()).unwrap());
        assert_eq!(back, parse(start));
    }

    /// Same shape as a real settings.json with another tool's hooks (values made up).
    const REALISTIC: &str = r#"{
  "model": "opus",
  "hooks": {
    "SessionStart": [{ "hooks": [{ "type": "command", "command": "tool start", "timeout": 5 }] }],
    "UserPromptSubmit": [{ "hooks": [{ "type": "command", "command": "tool prompt", "timeout": 5 }] }],
    "Stop": [{ "hooks": [{ "type": "command", "command": "tool stop", "timeout": 5 }] }],
    "PreToolUse": [{ "matcher": "*", "hooks": [{ "type": "command", "command": "tool pre", "timeout": 5 }] }],
    "PermissionRequest": [{ "matcher": "*", "hooks": [{ "type": "command", "command": "tool perm", "timeout": 5 }] }],
    "SessionEnd": [{ "hooks": [{ "type": "command", "command": "tool end", "timeout": 5 }] }]
  },
  "enabledPlugins": { "b@m": true, "a@m": false },
  "theme": "dark",
  "ratio": 1.0
}"#;

    #[test]
    fn realistic_round_trip_keeps_everything_and_its_order() {
        let on = install(REALISTIC, &cmd()).unwrap();
        assert!(is_installed(&on));
        let v = parse(&on);
        assert_eq!(v["hooks"]["PermissionRequest"][0]["matcher"], "*");
        assert_eq!(v["hooks"]["Notification"][0]["hooks"][0]["command"], CMD_TEXT);
        let off = remove(&on).unwrap();
        assert!(!is_installed(&off));
        assert_eq!(off, serde_json::to_string_pretty(&parse(REALISTIC)).unwrap());
        let keys: Vec<_> = parse(&off).as_object().unwrap().keys().cloned().collect();
        assert_eq!(keys, ["model", "hooks", "enabledPlugins", "theme", "ratio"]);
        assert!(off.contains("\"ratio\": 1.0"));
    }

    #[test]
    fn our_hook_inside_a_foreign_group_goes_alone() {
        let start = r#"{"hooks":{"Stop":[{"hooks":[{"type":"command","command":"orca"},{"type":"command","command":"x # claude-notch"}]}]}}"#;
        let v = parse(&remove(start).unwrap());
        assert_eq!(v, parse(r#"{"hooks":{"Stop":[{"hooks":[{"type":"command","command":"orca"}]}]}}"#));
    }

    #[test]
    fn invalid_json_is_refused() {
        assert!(matches!(install("{nope", &cmd()), Err(HookError::InvalidJson)));
        assert!(!is_installed("{nope"));
        assert_eq!(remove("[1]"), Err(HookError::InvalidJson));
        assert_eq!(install(r#"{"hooks":[]}"#, &cmd()), Err(HookError::InvalidJson));
        assert_eq!(install(r#"{"hooks":{"Stop":{}}}"#, &cmd()), Err(HookError::InvalidJson));
    }


    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("notch-hooks-{}-{}", std::process::id(), name));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn apply_backs_up_once_and_round_trips() {
        let dir = scratch("apply");
        let path = dir.join("settings.json");
        let backup = dir.join("settings.json.notch-backup");
        std::fs::write(&path, REALISTIC).unwrap();
        apply_at(&path, true, &bash_hook("/mnt/c/events")).unwrap();
        assert_eq!(std::fs::read_to_string(&backup).unwrap(), REALISTIC);
        assert!(is_installed(&std::fs::read_to_string(&path).unwrap()));
        assert!(!dir.join("settings.json.tmp").exists());
        apply_at(&path, false, &bash_hook("")).unwrap();
        apply_at(&path, true, &bash_hook("/mnt/c/events")).unwrap();
        // The backup still holds the very first file.
        assert_eq!(std::fs::read_to_string(&backup).unwrap(), REALISTIC);
        apply_at(&path, false, &bash_hook("")).unwrap();
        assert_eq!(parse(&std::fs::read_to_string(&path).unwrap()), parse(REALISTIC));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn apply_on_missing_file_creates_it_and_off_leaves_nothing() {
        let dir = scratch("missing");
        let path = dir.join(".claude").join("settings.json");
        apply_at(&path, false, &bash_hook("")).unwrap();
        assert!(!path.exists());
        apply_at(&path, true, &bash_hook("/e")).unwrap();
        assert!(is_installed(&std::fs::read_to_string(&path).unwrap()));
        assert!(!dir.join(".claude").join("settings.json.notch-backup").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn apply_refuses_invalid_json_and_leaves_it_alone() {
        let dir = scratch("invalid");
        let path = dir.join("settings.json");
        std::fs::write(&path, "{nope").unwrap();
        assert_eq!(apply_at(&path, true, &bash_hook("/e")), Err(HookError::InvalidJson));
        assert_eq!(apply_at(&path, false, &bash_hook("")), Err(HookError::InvalidJson));
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "{nope");
        assert!(!dir.join("settings.json.notch-backup").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn on_then_off_gives_back_the_same_bytes() {
        let dir = scratch("bytes");
        let path = dir.join("settings.json");
        let start = "{\n  \"model\": \"x\",\n  \"hooks\": {\n    \"Stop\": [\n      {\n        \"hooks\": [\n          {\n            \"type\": \"command\",\n            \"command\": \"orca\"\n          }\n        ]\n      }\n    ]\n  }\n}\n";
        std::fs::write(&path, start).unwrap();
        apply_at(&path, true, &bash_hook("/e")).unwrap();
        let on = std::fs::read_to_string(&path).unwrap();
        assert!(on.ends_with("}\n"));
        apply_at(&path, true, &bash_hook("/e")).unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), on);
        apply_at(&path, false, &bash_hook("")).unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), start);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn parallel_switch_flips_never_break_the_file() {
        let dir = scratch("parallel");
        let path = dir.join("settings.json");
        std::fs::write(&path, REALISTIC).unwrap();
        let threads: Vec<_> = (0..8)
            .map(|t| {
                let path = path.clone();
                std::thread::spawn(move || (0..15).map(|i| apply_at(&path, (t + i) % 2 == 0, &bash_hook("/e"))).collect::<Vec<_>>())
            })
            .collect();
        for t in threads {
            for r in t.join().unwrap() {
                assert_eq!(r, Ok(()));
            }
        }
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(serde_json::from_str::<Value>(&text).is_ok());
        apply_at(&path, false, &bash_hook("")).unwrap();
        assert_eq!(parse(&std::fs::read_to_string(&path).unwrap()), parse(REALISTIC));
        apply_at(&path, true, &bash_hook("/e")).unwrap();
        assert!(is_installed(&std::fs::read_to_string(&path).unwrap()));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn off_without_our_hooks_does_not_rewrite_the_file() {
        let dir = scratch("untouched");
        let path = dir.join("settings.json");
        std::fs::write(&path, "{\"a\":1}").unwrap();
        apply_at(&path, false, &bash_hook("")).unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "{\"a\":1}");
        assert!(!dir.join("settings.json.notch-backup").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    struct FakeRunner {
        map: Vec<(&'static str, Result<String, RunError>)>,
        calls: RefCell<Vec<String>>,
    }

    impl FakeRunner {
        fn new(map: Vec<(&'static str, Result<String, RunError>)>) -> Self {
            FakeRunner { map, calls: RefCell::new(vec![]) }
        }
    }

    impl Runner for FakeRunner {
        fn run(&self, program: &str, args: &[&str], _t: Duration) -> Result<String, RunError> {
            let key = format!("{} {}", program, args.join(" "));
            self.calls.borrow_mut().push(key.clone());
            self.map.iter().find(|(k, _)| *k == key).map(|(_, v)| v.clone()).unwrap_or(Err(RunError::Spawn("unknown".into())))
        }
    }

    #[test]
    #[cfg(windows)] // WSL is Windows only
    fn alerts_go_to_every_claude_code_but_never_boot_a_stopped_distro() {
        let ok = |s: &str| Ok(s.to_string());
        let r = FakeRunner::new(vec![
            ("where.exe claude", ok("C:\\claude.exe")),
            ("wsl.exe -l -q", ok("Ubuntu\nDebian\nNoClaude\n")),
            ("wsl.exe -l --running -q", ok("Ubuntu\nNoClaude\n")),
            ("wsl.exe -d Ubuntu -- bash -lc command -v claude", ok("/usr/bin/claude")),
            ("wsl.exe -d Debian -- bash -lc command -v claude", ok("/usr/bin/claude")),
        ]);
        let wsl = |d: &str| Target::Wsl { distro: d.into() };
        assert_eq!(all_targets(&r), vec![Target::Windows, wsl("Ubuntu")]); // Debian is stopped
        assert!(!r.calls.borrow().iter().any(|c| c.contains("-d Debian")), "a stopped distro was booted");
    }

    #[test]
    fn target_and_hints() {
        let none = FakeRunner::new(vec![]);
        assert_eq!(target_for(None, true, &none), Err(HINT_NOT_FOUND));
        assert_eq!(target_for(Some(&Source::NotFound), true, &none), Err(HINT_NOT_FOUND));
        assert_eq!(target_for(Some(&Source::Local), false, &none), Ok(Target::Windows));
        let wsl = Source::Wsl { distro: "Ubuntu".into() };
        let stopped = FakeRunner::new(vec![("wsl.exe -l --running -q", Ok(String::new()))]);
        assert_eq!(target_for(Some(&wsl), false, &stopped), Err(HINT_START_WSL));
        assert!(stopped.calls.borrow().iter().all(|c| !c.contains(" -d ")));
        let running = FakeRunner::new(vec![("wsl.exe -l --running -q", Ok("Ubuntu\r\n".into()))]);
        assert_eq!(target_for(Some(&wsl), false, &running), Ok(Target::Wsl { distro: "Ubuntu".into() }));
        assert_eq!(target_for(Some(&wsl), true, &none), Ok(Target::Wsl { distro: "Ubuntu".into() }));
    }

    #[test]
    #[cfg(windows)] // \\wsl.localhost paths only exist on Windows
    fn wsl_paths_come_from_the_distro() {
        let t = Target::Wsl { distro: "Ubuntu".into() };
        let r = FakeRunner::new(vec![
            ("wsl.exe -d Ubuntu -- bash -lc printf %s \"$HOME\"", Ok("motd line\n/home/u".into())),
            (r"wsl.exe -d Ubuntu --exec wslpath -u C:\Users\u\events", Ok("/mnt/c/Users/u/events\n".into())),
        ]);
        assert_eq!(settings_path(&t, &r).unwrap(), PathBuf::from(r"\\wsl.localhost\Ubuntu\home\u\.claude\settings.json"));
        assert_eq!(wsl_events_dir("Ubuntu", Path::new(r"C:\Users\u\events"), &r).unwrap(), "/mnt/c/Users/u/events");
        let bad = FakeRunner::new(vec![("wsl.exe -d Ubuntu -- bash -lc printf %s \"$HOME\"", Ok(String::new()))]);
        assert!(matches!(settings_path(&t, &bad), Err(HookError::Io(_))));
        assert!(matches!(wsl_events_dir("Ubuntu", Path::new("C:\\e"), &bad), Err(HookError::Io(_))));
    }

    #[test]
    fn error_copy() {
        assert_eq!(HookError::InvalidJson.message(), INVALID_JSON);
    }

    #[test]
    fn reinstall_adds_post_tool_use() {
        // A v1.1 install: our five entries plus an Orca PostToolUse entry.
        let old_events = ["Notification", "PermissionRequest", "Stop", "UserPromptSubmit", "SessionEnd"];
        let mut v = serde_json::json!({"hooks": {"PostToolUse": [{"hooks": [{"type": "command", "command": "orca"}]}]}});
        for e in old_events {
            v["hooks"][e] = serde_json::json!([{"hooks": [{"type": "command", "command": CMD_TEXT}]}]);
        }
        let out: serde_json::Value = serde_json::from_str(&install(&v.to_string(), &cmd()).unwrap()).unwrap();
        assert_eq!(EVENTS.len(), 6);
        assert_eq!(EVENTS[5], "PostToolUse");
        let ours = |e: &str| out["hooks"][e].as_array().unwrap().iter().filter(|g| g["hooks"][0]["command"] == CMD_TEXT).count();
        for e in EVENTS {
            assert_eq!(ours(e), 1, "{e}");
        }
        assert_eq!(out["hooks"]["PostToolUse"][0]["hooks"][0]["command"], "orca");
    }
}
