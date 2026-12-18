use serde::{Deserialize, Deserializer, Serialize};
use std::io;
use std::path::Path;

/// Where the notch lives (redesign spec 5.5).
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug, Default)]
#[serde(rename_all = "lowercase")]
pub enum ShowIn {
    #[default]
    Top,
    Taskbar,
}

/// The built-in bells (src/sounds/<name>.ogg).
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug, Default)]
#[serde(rename_all = "lowercase")]
pub enum Bell {
    #[default]
    Chime,
    Ding,
    Soft,
    Double,
}

/// The glow's colour under the notch (glow colours): one of six swatches checked for visibility
/// over light and dark apps. The page maps each to its colour.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug, Default)]
#[serde(rename_all = "lowercase")]
pub enum Glow {
    #[default]
    Amber,
    Green,
    Teal,
    Blue,
    Purple,
    Pink,
}

/// What the music glow follows (beat glow design): the bass hits, or how loud the whole song is.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug, Default)]
#[serde(rename_all = "lowercase")]
pub enum GlowFollows {
    #[default]
    Beat,
    Loudness,
}

/// The lyrics' text size (lyrics size and colour design); Medium is the first look.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug, Default)]
#[serde(rename_all = "lowercase")]
pub enum LyricsSize {
    Small,
    #[default]
    Medium,
    Large,
}

/// The sung line's colour: white, or one of the glow colours.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug, Default)]
#[serde(rename_all = "lowercase")]
pub enum LyricsColor {
    #[default]
    White,
    Amber,
    Green,
    Teal,
    Blue,
    Purple,
    Pink,
}

/// The music glow's colour: the album cover's, or a fixed one (owner's choice).
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug, Default)]
#[serde(rename_all = "lowercase")]
pub enum MusicGlow {
    #[default]
    Album,
    White,
    Amber,
    Green,
    Teal,
    Blue,
    Purple,
    Pink,
}

fn green() -> Glow {
    Glow::Green
}

/// Like `or_default`, for the prayer glow, which defaults to green.
fn or_green<'de, D: Deserializer<'de>>(d: D) -> Result<Glow, D::Error> {
    Ok(Glow::deserialize(serde_json::Value::deserialize(d)?).unwrap_or_else(|_| green()))
}

/// What an alert plays: the chosen bell, the owner's own file, or nothing.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug, Default)]
#[serde(rename_all = "lowercase")]
pub enum SoundChoice {
    #[default]
    Bell,
    File,
    Off,
}

/// An unknown value resets only its own field instead of making the whole file unreadable.
fn or_default<'de, D: Deserializer<'de>, T: Deserialize<'de> + Default>(d: D) -> Result<T, D::Error> {
    Ok(T::deserialize(serde_json::Value::deserialize(d)?).unwrap_or_default())
}

/// Like `or_default`, for a switch that is on by default.
fn or_on<'de, D: Deserializer<'de>>(d: D) -> Result<bool, D::Error> {
    Ok(bool::deserialize(serde_json::Value::deserialize(d)?).unwrap_or(true))
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum SourcePref {
    Auto,
    Windows,
    Wsl { distro: String },
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Settings {
    pub session_threshold: u8,
    pub week_threshold: u8,
    pub screen: Option<String>,
    pub source: SourcePref,
    pub start_wsl: bool,
    pub show_notch: bool,
    /// Task alerts also show finished tasks (the Stop hook stays installed either way).
    pub task_finished: bool,
    pub show_in: ShowIn,
    /// "Let me move the notch": drag it sideways. Off puts it back in its usual place.
    pub movable: bool,
    /// How far it was moved, in logical px: from the screen's middle at the top, from the tray
    /// (0 or less) in the taskbar. Used only while `movable` is on.
    pub shift_top: i32,
    pub shift_taskbar: i32,
    /// At the top, keep the numbers showing instead of resting as a thin line (off by default).
    pub keep_peek: bool,
    /// Prayer times (prayer spec 5.4): off by default; JAKIM zone; reminder minutes 0/5/10/15.
    pub prayer_on: bool,
    pub prayer_zone: String,
    pub prayer_remind: u32,
    /// Sounds (settings window spec): the bell, and what needs-you and prayer alerts play.
    #[serde(deserialize_with = "or_default")]
    pub bell: Bell,
    #[serde(deserialize_with = "or_default")]
    pub needs_sound: SoundChoice,
    #[serde(deserialize_with = "or_default")]
    pub prayer_sound: SoundChoice,
    /// The bell when Claude finishes a reply of a minute or more (finished sound design); Bell or Off.
    #[serde(deserialize_with = "or_default")]
    pub finished_sound: SoundChoice,
    /// Split light and repeat glow blinks while the notch rests (tiny notch spec 4).
    #[serde(deserialize_with = "or_on")]
    pub animate: bool,
    /// Glow under the notch while Claude needs you or has no numbers, and after a prayer alert.
    #[serde(deserialize_with = "or_default")]
    pub claude_glow: Glow,
    #[serde(deserialize_with = "or_green")]
    pub prayer_glow: Glow,
    /// PC page (PC page design): weather for the prayer zone's town, and the low-battery alert.
    #[serde(deserialize_with = "or_on")]
    pub weather_on: bool,
    #[serde(deserialize_with = "or_on")]
    pub low_battery: bool,
    /// The mic/camera dot beside the lip and its line on the PC page (now playing design).
    #[serde(deserialize_with = "or_on")]
    pub capture_dot: bool,
    /// Lyrics at the notch (lyrics design): off by default, as it sends song names to LRCLIB.
    pub lyrics_on: bool,
    /// How dark the box behind the lyrics is, 0..=90 in steps of 5 (% black).
    pub lyrics_bg: u8,
    #[serde(deserialize_with = "or_default")]
    pub lyrics_size: LyricsSize,
    #[serde(deserialize_with = "or_default")]
    pub lyrics_color: LyricsColor,
    /// The glow follows the bass of the music playing (beat glow design); Windows only.
    pub beat_glow: bool,
    #[serde(deserialize_with = "or_default")]
    pub glow_follows: GlowFollows,
    #[serde(deserialize_with = "or_default")]
    pub music_glow: MusicGlow,
    /// Other apps drop to 20% while the prayer sound plays (beat glow design); Windows only.
    #[serde(deserialize_with = "or_on")]
    pub prayer_duck: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            session_threshold: 90,
            week_threshold: 90,
            screen: None,
            source: SourcePref::Auto,
            start_wsl: true,
            show_notch: true,
            task_finished: true,
            show_in: ShowIn::Top,
            movable: false,
            shift_top: 0,
            shift_taskbar: 0,
            keep_peek: false,
            prayer_on: false,
            prayer_zone: "WLY01".into(),
            prayer_remind: 10,
            bell: Bell::Chime,
            needs_sound: SoundChoice::Bell,
            prayer_sound: SoundChoice::Bell,
            finished_sound: SoundChoice::Bell,
            animate: true,
            claude_glow: Glow::Amber,
            prayer_glow: Glow::Green,
            weather_on: true,
            low_battery: true,
            capture_dot: true,
            lyrics_on: false,
            lyrics_bg: 65,
            lyrics_size: LyricsSize::Medium,
            lyrics_color: LyricsColor::White,
            beat_glow: false,
            glow_follows: GlowFollows::Beat,
            music_glow: MusicGlow::Album,
            prayer_duck: true,
        }
    }
}

/// Missing, unreadable, empty or corrupt files all fall back to defaults.
pub fn load(path: &Path) -> Settings {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|text| serde_json::from_str::<Settings>(&text).ok())
        .map(clamp)
        .unwrap_or_default()
}

/// Writes to `<path>.tmp` then renames over the target, so a crash never leaves a half-written file.
pub fn write_atomic(path: &Path, text: &str) -> io::Result<()> {
    write_bytes_atomic(path, text.as_bytes())
}

pub fn write_bytes_atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".tmp");
    let tmp = std::path::PathBuf::from(tmp);
    #[cfg(unix)]
    {
        // Keep an existing file's permissions (an owner-only Claude settings.json stays owner-only);
        // a new file, such as the hooks' backup copy, is the owner's only.
        use std::io::Write;
        use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
        let mode = std::fs::metadata(path).map_or(0o600, |m| m.permissions().mode() & 0o777);
        let _ = std::fs::remove_file(&tmp); // a leftover keeps its own mode; start fresh
        let mut f = std::fs::OpenOptions::new().write(true).create_new(true).mode(mode).open(&tmp)?;
        f.set_permissions(std::fs::Permissions::from_mode(mode))?; // the umask cannot loosen or tighten it
        f.write_all(bytes)?;
    }
    #[cfg(not(unix))]
    std::fs::write(&tmp, bytes)?;
    std::fs::rename(&tmp, path)
}

pub fn save(path: &Path, s: &Settings) -> io::Result<()> {
    write_atomic(path, &serde_json::to_string_pretty(s).map_err(io::Error::other)?)
}

pub fn clamp(mut s: Settings) -> Settings {
    s.session_threshold = s.session_threshold.clamp(50, 99);
    s.week_threshold = s.week_threshold.clamp(50, 99);
    if ![0, 5, 10, 15].contains(&s.prayer_remind) {
        s.prayer_remind = 10;
    }
    if !crate::prayer_zones::ZONES.iter().any(|(code, _)| *code == s.prayer_zone) {
        s.prayer_zone = Settings::default().prayer_zone;
    }
    if !cfg!(windows) {
        s.show_in = ShowIn::Top; // Linux has no taskbar to sit in
    }
    s.lyrics_bg = ((s.lyrics_bg.min(90) + 2) / 5 * 5).min(90);
    s.shift_top = s.shift_top.clamp(-10_000, 10_000);
    s.shift_taskbar = s.shift_taskbar.clamp(-10_000, 10_000);
    // the name goes to `wsl.exe -d`: one that looks like an option is not a distro
    if matches!(&s.source, SourcePref::Wsl { distro } if distro.is_empty() || distro.starts_with('-') || distro.chars().any(char::is_control)) {
        s.source = SourcePref::Auto;
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[cfg(unix)]
    #[test]
    fn atomic_write_keeps_owner_only_and_makes_new_files_owner_only() {
        use std::os::unix::fs::PermissionsExt;
        let dir = std::env::temp_dir().join(format!("notch-mode-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let (old, new) = (dir.join("settings.json"), dir.join("settings.json.notch-backup"));
        fs::write(&old, "{}").unwrap();
        fs::set_permissions(&old, fs::Permissions::from_mode(0o600)).unwrap();
        write_bytes_atomic(&old, b"{\"a\":1}").unwrap();
        write_bytes_atomic(&new, b"{}").unwrap();
        let mode = |p: &Path| fs::metadata(p).unwrap().permissions().mode() & 0o777;
        assert_eq!((mode(&old), mode(&new)), (0o600, 0o600));
        assert_eq!(fs::read_to_string(&old).unwrap(), "{\"a\":1}");
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn lyrics_settings_default_off_65() {
        let d = Settings::default();
        assert!(!d.lyrics_on);
        assert_eq!(d.lyrics_bg, 65); // the lowest that passes AA for both lines over a white page
    }

    #[test]
    fn lyrics_bg_clamped() {
        let bg = |v| clamp(Settings { lyrics_bg: v, ..Settings::default() }).lyrics_bg;
        assert_eq!((bg(95), bg(255), bg(42), bg(43), bg(0), bg(90)), (90, 90, 40, 45, 0, 90));
    }

    #[test]
    fn clamp_keeps_shifts_and_distro_sane() {
        let s = clamp(Settings { shift_top: i32::MAX, shift_taskbar: i32::MIN, ..Settings::default() });
        assert_eq!((s.shift_top, s.shift_taskbar), (10_000, -10_000));
        // a distro name wsl.exe could read as an option falls back to Auto
        let s = clamp(Settings { source: SourcePref::Wsl { distro: "--exec".into() }, ..Settings::default() });
        assert_eq!(s.source, SourcePref::Auto);
        let s = clamp(Settings { source: SourcePref::Wsl { distro: "Ubuntu-24.04".into() }, ..Settings::default() });
        assert_eq!(s.source, SourcePref::Wsl { distro: "Ubuntu-24.04".into() });
    }
    use std::path::PathBuf;

    fn test_dir(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!(
            "notch-settings-test-{}-{}",
            std::process::id(),
            name
        ))
    }

    #[test]
    fn load_missing_returns_defaults() {
        let dir = test_dir("load_missing_returns_defaults");
        let _ = fs::remove_dir_all(&dir);
        assert_eq!(load(&dir.join("settings.json")), Settings::default());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn load_corrupt_returns_defaults() {
        let dir = test_dir("load_corrupt_returns_defaults");
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("settings.json");
        fs::write(&path, "{not json").unwrap();
        assert_eq!(load(&path), Settings::default());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn round_trip() {
        let dir = test_dir("round_trip");
        let path = dir.join("settings.json");
        let s = Settings {
            session_threshold: 75,
            week_threshold: 80,
            screen: Some("\\\\.\\DISPLAY2".into()),
            source: SourcePref::Wsl {
                distro: "Ubuntu".into(),
            },
            start_wsl: false,
            show_notch: false,
            task_finished: false,
            show_in: if cfg!(windows) { ShowIn::Taskbar } else { ShowIn::Top }, // Linux always loads Top
            movable: true,
            shift_top: -40,
            shift_taskbar: -10,
            keep_peek: true,
            prayer_on: true,
            prayer_zone: "SGR01".into(),
            prayer_remind: 5,
            bell: Bell::Soft,
            needs_sound: SoundChoice::Off,
            prayer_sound: SoundChoice::File,
            finished_sound: SoundChoice::Off,
            animate: false,
            claude_glow: Glow::Amber,
            prayer_glow: Glow::Green,
            weather_on: true,
            low_battery: true,
            capture_dot: false,
            lyrics_on: true,
            lyrics_bg: 65,
            lyrics_size: LyricsSize::Medium,
            lyrics_color: LyricsColor::White,
            beat_glow: false,
            glow_follows: GlowFollows::Beat,
            music_glow: MusicGlow::Album,
            prayer_duck: true,
        };
        save(&path, &s).unwrap();
        assert_eq!(load(&path), s);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn clamp_thresholds() {
        let low = clamp(Settings {
            session_threshold: 10,
            ..Settings::default()
        });
        assert_eq!(low.session_threshold, 50);
        let high = clamp(Settings {
            week_threshold: 100,
            ..Settings::default()
        });
        assert_eq!(high.week_threshold, 99);
    }

    #[test]
    fn unknown_fields_ignored() {
        let dir = test_dir("unknown_fields_ignored");
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("settings.json");
        fs::write(
            &path,
            r#"{"session_threshold":75,"week_threshold":80,"position":"left","screen":"DISPLAY1","source":{"kind":"wsl","distro":"Ubuntu"},"start_wsl":false,"old_key":1}"#,
        )
        .unwrap();
        let s = load(&path);
        assert_eq!(s.session_threshold, 75);
        assert_eq!(s.week_threshold, 80);
        assert_eq!(s.screen, Some("DISPLAY1".into()));
        assert_eq!(
            s.source,
            SourcePref::Wsl {
                distro: "Ubuntu".into()
            }
        );
        assert!(!s.start_wsl);
        assert!(s.show_notch);
        assert!(s.task_finished);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn old_position_is_ignored() {
        let dir = test_dir("old_position_is_ignored");
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("settings.json");
        fs::write(&path, r#"{"session_threshold":80,"position":"left","stay_behind":true}"#).unwrap();
        let s = load(&path);
        assert_eq!(s.session_threshold, 80);
        assert!(s.animate); // "stay_behind" from before 1.12.12 is ignored
        assert!(!s.keep_peek); // a file from before the switch rests as a line, as it did
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn animate_round_trips() {
        let dir = test_dir("animate_round_trips");
        let path = dir.join("settings.json");
        save(&path, &Settings { animate: false, ..Settings::default() }).unwrap();
        assert!(!load(&path).animate);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn finished_sound_defaults_to_bell() {
        assert_eq!(Settings::default().finished_sound, SoundChoice::Bell);
        let dir = test_dir("finished_sound");
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("settings.json");
        fs::write(&path, r#"{"session_threshold":75}"#).unwrap(); // a file from before this switch
        assert_eq!(load(&path).finished_sound, SoundChoice::Bell);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn pc_switches_default_on_and_round_trip() {
        let d = Settings::default();
        assert!(d.weather_on && d.low_battery && d.capture_dot);
        let dir = test_dir("pc");
        let path = dir.join("settings.json");
        save(&path, &Settings { weather_on: false, low_battery: false, capture_dot: false, ..Settings::default() }).unwrap();
        let s = load(&path);
        assert!(!s.weather_on && !s.low_battery && !s.capture_dot);
        fs::write(&path, r#"{"session_threshold":75}"#).unwrap(); // a file from before the PC page
        assert!(load(&path).weather_on && load(&path).capture_dot);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn music_glow_takes_the_album_colour_by_default() {
        assert_eq!(Settings::default().music_glow, MusicGlow::Album);
        let s: Settings = serde_json::from_str(r#"{"music_glow":"pink"}"#).unwrap();
        assert_eq!(s.music_glow, MusicGlow::Pink);
        let bad: Settings = serde_json::from_str(r#"{"music_glow":"x"}"#).unwrap();
        assert_eq!(bad.music_glow, MusicGlow::Album);
    }

    #[test]
    fn glow_follows_the_beat_by_default_and_falls_back() {
        assert_eq!(Settings::default().glow_follows, GlowFollows::Beat);
        let s: Settings = serde_json::from_str(r#"{"glow_follows":"loudness"}"#).unwrap();
        assert_eq!(s.glow_follows, GlowFollows::Loudness);
        let bad: Settings = serde_json::from_str(r#"{"glow_follows":"x"}"#).unwrap();
        assert_eq!(bad.glow_follows, GlowFollows::Beat);
    }

    #[test]
    fn beat_glow_off_and_prayer_duck_on_by_default() {
        let d = Settings::default();
        assert_eq!((d.beat_glow, d.prayer_duck), (false, true));
        let old: Settings = serde_json::from_str("{}").unwrap(); // a settings file from 1.15
        assert_eq!((old.beat_glow, old.prayer_duck), (false, true));
        let bad: Settings = serde_json::from_str(r#"{"prayer_duck":"x"}"#).unwrap();
        assert!(bad.prayer_duck);
    }

    #[test]
    fn lyrics_size_and_colour_default_round_trip_and_fall_back() {
        let d = Settings::default();
        assert_eq!((d.lyrics_size, d.lyrics_color), (LyricsSize::Medium, LyricsColor::White)); // today's look
        let dir = test_dir("lyrics-look");
        let path = dir.join("settings.json");
        save(&path, &Settings { lyrics_size: LyricsSize::Large, lyrics_color: LyricsColor::Teal, ..Settings::default() }).unwrap();
        let s = load(&path);
        assert_eq!((s.lyrics_size, s.lyrics_color), (LyricsSize::Large, LyricsColor::Teal));
        fs::write(&path, r#"{"lyrics_size":"huge","lyrics_color":"gold"}"#).unwrap(); // hand-edited file
        let s = load(&path);
        assert_eq!((s.lyrics_size, s.lyrics_color), (LyricsSize::Medium, LyricsColor::White));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn glow_colours_default_and_round_trip() {
        let d = Settings::default();
        assert_eq!((d.claude_glow, d.prayer_glow), (Glow::Amber, Glow::Green));
        let dir = test_dir("glow");
        let path = dir.join("settings.json");
        save(&path, &Settings { claude_glow: Glow::Teal, prayer_glow: Glow::Pink, ..Settings::default() }).unwrap();
        let s = load(&path);
        assert_eq!((s.claude_glow, s.prayer_glow), (Glow::Teal, Glow::Pink));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn unknown_glow_colour_keeps_the_rest() {
        let dir = test_dir("glow_bad");
        let path = dir.join("settings.json");
        fs::create_dir_all(&dir).unwrap();
        fs::write(&path, r#"{"session_threshold":75,"prayer_glow":"gold"}"#).unwrap();
        let s = load(&path);
        assert_eq!((s.session_threshold, s.prayer_glow), (75, Glow::Green));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn bad_animate_keeps_the_other_settings() {
        let dir = test_dir("bad_animate");
        let path = dir.join("settings.json");
        fs::create_dir_all(&dir).unwrap();
        fs::write(&path, r#"{"session_threshold":75,"animate":"yes"}"#).unwrap();
        let s = load(&path);
        assert_eq!(s.session_threshold, 75); // not reset with everything else
        assert!(s.animate); // the bad value falls back to the default, on
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn wsl_source_json_shape() {
        let json = serde_json::to_string(&SourcePref::Wsl {
            distro: "Ubuntu".into(),
        })
        .unwrap();
        assert_eq!(json, r#"{"kind":"wsl","distro":"Ubuntu"}"#);
    }

    #[test]
    fn load_clamps_out_of_range() {
        let dir = test_dir("load_clamps_out_of_range");
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("settings.json");
        fs::write(&path, r#"{"session_threshold":10}"#).unwrap();
        assert_eq!(load(&path).session_threshold, 50);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn old_settings_file_gets_new_defaults() {
        let dir = test_dir("old_file");
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("settings.json");
        fs::write(&path, r#"{"session_threshold":80,"week_threshold":90,"position":"right","screen":null,"source":{"kind":"auto"},"start_wsl":true,"show_notch":true,"task_finished":true}"#).unwrap();
        let s = load(&path);
        assert_eq!(s.session_threshold, 80);
        assert_eq!(s.show_in, ShowIn::Top);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    #[cfg(not(windows))]
    fn linux_always_shows_at_the_top() {
        assert_eq!(clamp(Settings { show_in: ShowIn::Taskbar, ..Settings::default() }).show_in, ShowIn::Top);
    }

    #[test]
    #[cfg(windows)] // taskbar mode is Windows only
    fn settings_round_trip_new_fields() {
        let dir = test_dir("new_fields");
        let path = dir.join("settings.json");
        let s = Settings { show_in: ShowIn::Taskbar, ..Settings::default() };
        save(&path, &s).unwrap();
        assert_eq!(load(&path), s);
        assert!(fs::read_to_string(&path).unwrap().contains("\"show_in\": \"taskbar\""));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn old_settings_get_prayer_defaults() {
        let dir = test_dir("prayer_defaults");
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("settings.json");
        fs::write(&path, r#"{"session_threshold":90,"show_in":"top","stay_behind":false}"#).unwrap();
        let s = load(&path);
        assert!(!s.prayer_on);
        assert_eq!(s.prayer_zone, "WLY01");
        assert_eq!(s.prayer_remind, 10);
        // Only Off / 5 / 10 / 15 are allowed.
        fs::write(&path, r#"{"prayer_remind":7}"#).unwrap();
        assert_eq!(load(&path).prayer_remind, 10);
        // A zone that is not in JAKIM's list falls back to the default.
        fs::write(&path, r#"{"prayer_zone":"XYZ99"}"#).unwrap();
        assert_eq!(load(&path).prayer_zone, "WLY01");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn sound_settings_default_and_tolerate_unknown_values() {
        let dir = test_dir("sounds");
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("settings.json");
        fs::write(&path, r#"{"session_threshold":80}"#).unwrap();
        let s = load(&path);
        assert_eq!((s.bell, s.needs_sound, s.prayer_sound), (Bell::Chime, SoundChoice::Bell, SoundChoice::Bell));
        // An unknown value resets only that field; the rest of the file still loads.
        fs::write(&path, r#"{"session_threshold":80,"needs_sound":"loud","bell":"gong"}"#).unwrap();
        let s = load(&path);
        assert_eq!((s.session_threshold, s.needs_sound, s.bell), (80, SoundChoice::Bell, Bell::Chime));
        let s = Settings { bell: Bell::Double, needs_sound: SoundChoice::Off, prayer_sound: SoundChoice::File, ..Settings::default() };
        save(&path, &s).unwrap();
        assert_eq!(load(&path), s);
        let _ = fs::remove_dir_all(&dir);
    }
}
