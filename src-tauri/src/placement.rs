//! Where the notch sits on a screen (spec 5.7): pure geometry, wired up in main.rs.

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

/// A screen rect in macOS points. On the Mac tao gives each screen's position and size in that
/// screen's own scale, so screens with different scales share no space until divided back.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))] // Mac only, tested everywhere
pub fn to_points(r: Rect, scale: f64) -> Rect {
    let p = |v: i32| (f64::from(v) / scale).round() as i32;
    Rect { x: p(r.x), y: p(r.y), w: p(r.w), h: p(r.h) }
}

/// Top-left physical origin of a notch `width` physical px wide, centred on the monitor's top edge.
pub fn notch_origin(monitor: Rect, width: i32) -> (i32, i32) {
    (monitor.x + (monitor.w - width) / 2, monitor.y)
}

/// With "Let me move the notch" on, at the top: the window's x when the notch's middle sits
/// `shift` px from the monitor's middle, kept `keep` px from either edge (room for the open
/// panel); and the shift that was used.
pub fn top_x(monitor: Rect, width: i32, shift: i32, keep: i32) -> (i32, i32) {
    let mid = monitor.x + monitor.w / 2;
    let (lo, hi) = ((monitor.x + keep).min(mid), (monitor.x + monitor.w - keep).max(mid));
    let at = mid.saturating_add(shift).clamp(lo, hi);
    (at - width / 2, at - mid)
}

/// In the taskbar: the window's x when its right edge sits `shift` px (0 or less) from the tray,
/// kept between the app buttons and the tray with `need` px for the capsule; and the shift used.
pub fn taskbar_x(tray_left: i32, apps_right: i32, width: i32, shift: i32, need: i32) -> (i32, i32) {
    let right = tray_left.saturating_add(shift).clamp((apps_right + need).min(tray_left), tray_left);
    (right - width, right - tray_left)
}

/// The wanted screen by id, else the primary one, else the first. `screens` must not be empty.
pub fn pick_monitor<'a>(screens: &'a [(String, Rect, bool)], wanted: Option<&str>) -> &'a (String, Rect, bool) {
    wanted
        .and_then(|w| screens.iter().find(|s| s.0 == w))
        .or_else(|| screens.iter().find(|s| s.2))
        .unwrap_or(&screens[0])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mac_screens_in_points() {
        // A Retina screen (scale 2) beside a 1080p one (scale 1): tao reports each in its own scale.
        assert_eq!(to_points(Rect { x: 0, y: 0, w: 3024, h: 1964 }, 2.0), Rect { x: 0, y: 0, w: 1512, h: 982 });
        assert_eq!(to_points(Rect { x: 1512, y: -200, w: 1920, h: 1080 }, 1.0), Rect { x: 1512, y: -200, w: 1920, h: 1080 });
    }

    const M0: Rect = Rect { x: 0, y: 0, w: 1920, h: 1080 };

    #[test]
    fn top_shift_moves_the_middle_and_stops_at_the_edges() {
        // window 860 wide; the notch is its middle; keep 180 px from each edge
        assert_eq!(top_x(M0, 860, 0, 180), (530, 0));
        assert_eq!(top_x(M0, 860, -300, 180), (230, -300));
        assert_eq!(top_x(M0, 860, -2000, 180), (180 - 430, 180 - 960)); // stops at the left
        assert_eq!(top_x(M0, 860, 2000, 180), (1740 - 430, 1740 - 960)); // and at the right
    }

    #[test]
    fn taskbar_shift_stays_between_apps_and_tray() {
        // tray at 1700, apps end at 1000, window 860, capsule needs 180
        assert_eq!(taskbar_x(1700, 1000, 860, 0, 180), (840, 0));
        assert_eq!(taskbar_x(1700, 1000, 860, -200, 180), (640, -200));
        assert_eq!(taskbar_x(1700, 1000, 860, -5000, 180), (1180 - 860, 1180 - 1700)); // not over the apps
        assert_eq!(taskbar_x(1700, 1000, 860, 300, 180), (840, 0)); // never past the tray
    }

    #[test]
    fn huge_shifts_do_not_overflow() {
        assert_eq!(top_x(M0, 860, i32::MAX, 180).1, 1740 - 960);
        assert_eq!(top_x(M0, 860, i32::MIN, 180).1, 180 - 960);
        assert_eq!(taskbar_x(1700, 1000, 860, i32::MIN, 180).1, 1180 - 1700);
    }

    #[test]
    fn centre_on_1920() {
        assert_eq!(notch_origin(M0, 220), (850, 0));
    }

    #[test]
    fn second_monitor_offset() {
        let m1 = Rect { x: 1920, y: 0, w: 1920, h: 1080 };
        assert_eq!(notch_origin(m1, 220), (2770, 0));
    }

    #[test]
    fn monitor_top_is_kept() {
        let m = Rect { x: 0, y: -1080, w: 1920, h: 1080 };
        assert_eq!(notch_origin(m, 220).1, -1080);
    }

    fn two() -> Vec<(String, Rect, bool)> {
        vec![
            ("A".into(), M0, true),
            ("B".into(), Rect { x: 1920, y: 0, w: 1280, h: 720 }, false),
        ]
    }

    #[test]
    fn wanted_screen_is_used() {
        assert_eq!(pick_monitor(&two(), Some("B")).0, "B");
    }

    #[test]
    fn missing_screen_falls_back_to_primary() {
        let mut s = two();
        s.reverse();
        assert_eq!(pick_monitor(&s, Some("gone")).0, "A");
        assert_eq!(pick_monitor(&s, None).0, "A");
    }

    #[test]
    fn no_primary_flag_falls_back_to_first() {
        let mut s = two();
        s[0].2 = false;
        assert_eq!(pick_monitor(&s, None).0, "A");
    }
}
