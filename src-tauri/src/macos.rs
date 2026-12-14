//! Mac-only window calls Tauri has no API for.

use objc2_app_kit::{NSWindow, NSWindowCollectionBehavior};

/// kCGStatusWindowLevel: one above the menu bar (kCGMainMenuWindowLevel 24). Tauri's
/// always-on-top level sits under the menu bar, so the notch would be hidden behind it.
const ABOVE_MENU_BAR: isize = 25;

/// Puts the notch over the menu bar on every desktop (Space). Not a full-screen auxiliary
/// window, so macOS leaves it out of full-screen apps: that is the full-screen hide.
/// Call on the main thread (Tauri's setup runs there).
pub fn float_above_menu_bar(win: &tauri::WebviewWindow) {
    let Ok(ptr) = win.ns_window() else { return };
    // SAFETY: Tauri hands out the live NSWindow of this webview window; we are on the main thread.
    let ns: &NSWindow = unsafe { &*ptr.cast::<NSWindow>() };
    #[allow(unused_unsafe)] // these setters are unsafe in some objc2-app-kit versions
    unsafe {
        ns.setLevel(ABOVE_MENU_BAR);
        ns.setCollectionBehavior(
            NSWindowCollectionBehavior::CanJoinAllSpaces
                | NSWindowCollectionBehavior::Stationary
                | NSWindowCollectionBehavior::IgnoresCycle,
        );
    }
}
