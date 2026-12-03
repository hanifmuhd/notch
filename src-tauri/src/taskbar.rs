//! Taskbar mode (redesign spec 5.5): where the capsule can sit in the taskbar, and whether it
//! fits there at full size, as rings only, or not at all (then it shows at the top).

/// How the notch shows when "Show in: Taskbar" is chosen.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Fit {
    Full,
    Mini,
    Top,
}

/// `gap` is the free taskbar space between the last app button and the tray; widths and the
/// margin kept on each side are in the same (physical) px.
pub fn fit(gap: i32, full_w: i32, mini_w: i32, margin: i32) -> Fit {
    if gap >= full_w + 2 * margin {
        Fit::Full
    } else if gap >= mini_w + 2 * margin {
        Fit::Mini
    } else {
        Fit::Top
    }
}

/// The main taskbar as Windows reports it, in physical screen px.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Taskbar {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
    /// Right edge of the last app button (or of Start/Search when no app is pinned).
    pub apps_right: i32,
    /// Left edge of the tray (hidden icons, network, clock...).
    pub tray_left: i32,
    pub auto_hide: bool,
}

impl Taskbar {
    /// A horizontal taskbar along the bottom of its screen is the only kind taskbar mode uses
    /// (bottom half of `screen`, so it also holds for screens above or below the main one).
    pub fn usable(&self, screen: crate::placement::Rect) -> bool {
        !self.auto_hide && self.right - self.left > self.bottom - self.top && self.top > screen.y + screen.h / 2
    }
}

/// Right edge of the left-hand taskbar items, from UI Automation (class, automation id, left
/// edge, right edge). None unless Windows 11's XAML app buttons are present: on Windows 10 the buttons are
/// not reported this way, and guessing would put the capsule over app icons (spec 5.5).
pub fn apps_right(items: &[(String, String, i32, i32)], tray_left: i32) -> Option<i32> {
    if !items.iter().any(|(c, ..)| c == BUTTON) {
        return None;
    }
    items
        .iter()
        .filter(|(c, id, _, right)| (c == BUTTON || id == "StartButton" || id == "SearchButton") && *right <= tray_left)
        .map(|(.., right)| *right)
        .max()
}

const BUTTON: &str = "Taskbar.TaskListButtonAutomationPeer";

/// A second screen's taskbar has no tray window: its clock area starts at the leftmost item past
/// the app buttons (items as wide as half the bar are frames, not items), else at the bar's end.
pub fn right_group_left(items: &[(String, String, i32, i32)], apps_right: i32, bar: (i32, i32)) -> i32 {
    items
        .iter()
        .filter(|(c, _, left, right)| c != BUTTON && *left >= apps_right && right - left < (bar.1 - bar.0) / 2)
        .map(|(_, _, left, _)| *left)
        .min()
        .unwrap_or(bar.1)
}

/// A taskbar (left, top, right, bottom) belongs to the screen its middle is on.
pub fn on_screen(bar: (i32, i32, i32, i32), screen: crate::placement::Rect) -> bool {
    let (cx, cy) = ((bar.0 + bar.2) / 2, (bar.1 + bar.3) / 2);
    cx >= screen.x && cx < screen.x + screen.w && cy >= screen.y && cy < screen.y + screen.h
}

/// Reads the taskbar on `screen` with Win32 and UI Automation (spike S2, docs/spikes/taskbar-gap.md):
/// the main one, or a second screen's (Show on). None when anything is missing (e.g. Windows 10
/// layouts, a screen without a taskbar, or Explorer restarting).
#[cfg(windows)]
pub fn measure(screen: crate::placement::Rect) -> Option<Taskbar> {
    use windows::core::w;
    use windows::Win32::Foundation::RECT;
    use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED};
    use windows::Win32::UI::Accessibility::{CUIAutomation, IUIAutomation, TreeScope_Descendants};
    use windows::Win32::UI::Shell::{SHAppBarMessage, ABM_GETSTATE, ABS_AUTOHIDE, APPBARDATA};
    use windows::Win32::UI::WindowsAndMessaging::{FindWindowExW, GetWindowRect};
    unsafe {
        let rect_of = |h| {
            let mut r = RECT::default();
            GetWindowRect(h, &mut r).ok().map(|_| r)
        };
        // the main taskbar, else the second-screen taskbar whose middle is on this screen
        let mut found = None;
        for class in [w!("Shell_TrayWnd"), w!("Shell_SecondaryTrayWnd")] {
            let mut after = None;
            while let Ok(h) = FindWindowExW(None, after, class, None) {
                if let Some(r) = rect_of(h).filter(|r| on_screen((r.left, r.top, r.right, r.bottom), screen)) {
                    found = Some((h, r));
                    break;
                }
                after = Some(h);
            }
            if found.is_some() {
                break;
            }
        }
        let (tb, r) = found?;
        // only the main taskbar has the tray window; a second one is measured from its items below
        let tray = FindWindowExW(Some(tb), None, w!("TrayNotifyWnd"), None).ok().and_then(rect_of).map(|t| t.left);
        let mut abd = APPBARDATA { cbSize: std::mem::size_of::<APPBARDATA>() as u32, ..Default::default() };
        let auto_hide = (SHAppBarMessage(ABM_GETSTATE, &mut abd) as u32) & ABS_AUTOHIDE != 0;

        // Safe to call on every poll: a second init on the same thread just returns S_FALSE.
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let uia: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).ok()?;
        let root = uia.ElementFromHandle(tb).ok()?;
        let all = root.FindAll(TreeScope_Descendants, &uia.CreateTrueCondition().ok()?).ok()?;
        let mut items = Vec::new();
        for i in 0..all.Length().ok()? {
            let Ok(e) = all.GetElement(i) else { continue };
            let (Ok(class), Ok(id), Ok(b)) = (e.CurrentClassName(), e.CurrentAutomationId(), e.CurrentBoundingRectangle()) else { continue };
            items.push((class.to_string(), id.to_string(), b.left, b.right));
        }
        let apps_right = apps_right(&items, tray.unwrap_or(r.right))?;
        let tray_left = tray.unwrap_or_else(|| right_group_left(&items, apps_right, (r.left, r.right)));
        Some(Taskbar { left: r.left, top: r.top, right: r.right, bottom: r.bottom, apps_right, tray_left, auto_hide })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fit_decision() {
        assert_eq!(fit(804, 150, 44, 8), Fit::Full);
        assert_eq!(fit(166, 150, 44, 8), Fit::Full); // exactly full + 2 margins
        assert_eq!(fit(165, 150, 44, 8), Fit::Mini);
        assert_eq!(fit(60, 150, 44, 8), Fit::Mini); // exactly mini + 2 margins
        assert_eq!(fit(59, 150, 44, 8), Fit::Top);
        assert_eq!(fit(0, 150, 44, 8), Fit::Top);
        assert_eq!(fit(-40, 150, 44, 8), Fit::Top); // icons already past the tray
    }

    #[test]
    fn only_a_bottom_horizontal_visible_taskbar_is_usable() {
        let t = Taskbar { left: 0, top: 1032, right: 1920, bottom: 1080, apps_right: 865, tray_left: 1669, auto_hide: false };
        let main = crate::placement::Rect { x: 0, y: 0, w: 1920, h: 1080 };
        assert!(t.usable(main));
        assert!(!Taskbar { auto_hide: true, ..t }.usable(main));
        assert!(!Taskbar { top: 0, bottom: 48, ..t }.usable(main)); // at the top
        assert!(!Taskbar { right: 48, bottom: 1080, top: 0, ..t }.usable(main)); // vertical
        // a screen above the main one: negative y, bar along its bottom
        let above = crate::placement::Rect { x: 0, y: -1080, w: 1920, h: 1080 };
        assert!(Taskbar { top: -48, bottom: 0, ..t }.usable(above));
        // a screen below the main one with its bar at its top edge
        let below = crate::placement::Rect { x: 0, y: 1080, w: 1920, h: 1080 };
        assert!(!Taskbar { top: 1080, bottom: 1128, ..t }.usable(below));
    }

    #[cfg(windows)]
    #[test]
    #[ignore] // reads the real taskbar: cargo test print_taskbar -- --ignored --nocapture
    fn print_taskbar() {
        println!("{:?}", measure(crate::placement::Rect { x: 0, y: 0, w: 1920, h: 1080 }));
    }

    #[test]
    fn second_taskbar_clock_area_starts_after_the_apps() {
        let item = |class: &str, id: &str, left, right| (class.to_string(), id.to_string(), left, right);
        let bar = (1920, 3840);
        let items = [
            item("Taskbar.TaskbarFrameAutomationPeer", "TaskbarFrame", 1920, 3840), // the whole bar: not a group
            item("ToggleButton", "StartButton", 2300, 2340),
            item("Taskbar.TaskListButtonAutomationPeer", "a", 2340, 2380),
            item("ClockButton", "SystemTrayIcon", 3700, 3790),
            item("ShowDesktopButton", "", 3830, 3840),
        ];
        assert_eq!(right_group_left(&items, 2380, bar), 3700);
        // nothing on the right (no clock on that taskbar): the bar's own end
        assert_eq!(right_group_left(&items[..3], 2380, bar), 3840);
    }

    #[test]
    fn a_taskbar_belongs_to_the_screen_its_middle_is_on() {
        let m1 = crate::placement::Rect { x: 1920, y: 0, w: 1920, h: 1080 };
        assert!(on_screen((1920, 1032, 3840, 1080), m1));
        assert!(!on_screen((0, 1032, 1920, 1080), m1));
    }

    #[test]
    fn apps_right_needs_windows_11_buttons() {
        let item = |class: &str, id: &str, right| (class.to_string(), id.to_string(), right - 40, right);
        // Windows 11: app buttons found -> the last one's right edge.
        let w11 = [item("ToggleButton", "StartButton", 55), item("Taskbar.TaskListButtonAutomationPeer", "a", 205), item("Taskbar.TaskListButtonAutomationPeer", "b", 865)];
        assert_eq!(apps_right(&w11, 1669), Some(865));
        // A button past the tray is not counted.
        let past = [item("Taskbar.TaskListButtonAutomationPeer", "a", 865), item("Taskbar.TaskListButtonAutomationPeer", "x", 1700)];
        assert_eq!(apps_right(&past, 1669), Some(865));
        // Windows 10 (no XAML task-list buttons): unknown, so taskbar mode is not used.
        let w10 = [item("Start", "StartButton", 48), item("MSTaskListWClass", "", 900)];
        assert_eq!(apps_right(&w10, 1669), None);
    }
}
