# Now playing and mic/camera dot: design

Status: approved in conversation by the owner, 2026-12-02. Batch C, second release (1.12.0).
Picture: `docs/design/pc-page/pc-page.png` (sample values).

## Why
The owner plays music mostly from the browser (YouTube Music, Spotify Web), often installed as a web app (PWA), sometimes from the Spotify app. They want to see and control it from the notch, and to see at a glance when an app is using the microphone or camera.

## Goals, non-goals, anti-goals
- Goals: a **Now playing** section at the top of the PC page (title, artist, app name, ⏮ ⏯ ⏭) working for browser tabs, installed web apps and desktop apps alike; an amber (mic) / green (camera) dot right of the lip; a line on the PC page "Microphone in use · Teams"; Settings PC switch **Mic and camera dot** (default on).
- Non-goals: album art, seek bar, volume, picking between several players (Windows' current session is used, as in its own media flyout), the dot in taskbar mode (Windows shows its own mic icon by the clock there).
- Anti-goals: polling while nobody looks; animating the dot (CPU); sending anything off the PC.

## Approaches
1. **Windows' own sources (chosen).** Media: `GlobalSystemMediaTransportControlsSessionManager` (WinRT, `windows` crate feature `Media_Control`), which Chrome/Edge feed from the Media Session API for tabs and PWAs. Mic/camera: the CapabilityAccessManager ConsentStore registry (`HKCU\...\ConsentStore\microphone|webcam`, packaged apps and `NonPackaged\<path with #>`; in use while `LastUsedTimeStop` is 0), watched with `RegNotifyChangeKeyValue` (subtree) so it costs nothing while idle. No new crates.
2. Polling the registry every few seconds: simpler but constant wakeups. Rejected.
3. Browser extension for YouTube Music/Spotify Web: install step, browser-specific. Rejected.

## Design
- `media.rs`: `now()` returns `Option<MediaView { title, artist, app, playing, can_prev, can_toggle, can_next }>`; `control(action)` for prev/toggle/next. App name = Windows' display name for the session's AppUserModelId (`shell:AppsFolder\<aumid>` → "YouTube Music", "Spotify", "Google Chrome"); fallback the id trimmed of `.exe`. Asked from the existing PC page tick (2 s, only while the page is open); no session → section hidden; unsupported button → disabled.
- `capture.rs` (mic/camera): one thread blocks on `RegNotifyChangeKeyValue` (subtree) on the ConsentStore key, then rescans `microphone` and `webcam`: apps with `LastUsedTimeStop == 0`; name = file stem of the NonPackaged path ("Teams"), or for a packaged app the package name before `_`, last dot part ("WindowsCamera"). When the set changes it is stored in the app state and the view is emitted again (like weather). The thread sleeps in the wait (no CPU); with the switch off the view carries nothing.
- Lip: two 6 px dots (amber mic, green camera) 8 px right of the lip box, outside the hit area, steady. Top mode, at rest only (the peek and the panel cover that spot; the PC page row says it there).
- PC page row: "Microphone in use · Teams", "Camera in use · Chrome", or both; hidden when none.
- Settings: `capture_dot: bool` (default true) in the PC group, text "On the notch and the PC page while an app uses them."

## Testing
- Unit: AUMID/path to name; registry rescan result to view (mic only, cam only, both, none); media view mapping (missing artist, paused); settings default and round-trip.
- Live (owner PC): YouTube Music in a Chrome tab and as a PWA, Spotify app; ⏮⏯⏭ on each; mic dot with a call/voice recorder, camera dot with the Camera app; CPU with the PC page closed unchanged.

## Left to the builder
Dot exact colours from existing tokens (amber of the glow, green of the battery bar); copy for the disabled-button tooltips.
