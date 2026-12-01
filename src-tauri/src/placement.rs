//! Where the notch sits on a screen (spec 5.7): pure geometry, wired up in main.rs.

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

/// Top-left physical origin of a notch `width` physical px wide, centred on the monitor's top edge.
pub fn notch_origin(monitor: Rect, width: i32) -> (i32, i32) {
    (monitor.x + (monitor.w - width) / 2, monitor.y)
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

    const M0: Rect = Rect { x: 0, y: 0, w: 1920, h: 1080 };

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
