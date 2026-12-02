# PC page (battery, CPU/RAM/network, weather): design

Status: approved in conversation by the owner, 2026-12-02. Batch C, first release (1.11.0). Now playing and the mic/camera dot follow in 1.12.0.
Picture: `docs/design/pc-page/pc-page.png` (sample values).

## Why
The notch already lives at the top of the screen; the owner wants the PC's own state there too, on a fourth page, without a login and without costing CPU when not looked at.

## Goals, non-goals, anti-goals
- Goals: a **PC** page with battery (%, bar, Charging / Plugged in / time left), CPU %, memory %, network down/up, and weather for the prayer zone's main town (now, high/low, chance of rain). A low-battery notification at 20%. Settings group **PC**: Weather (on), Low battery alert (on).
- Non-goals: history graphs, per-app usage, typed weather town, "time until full" (Windows does not report it).
- Anti-goals: measuring while nobody looks (CPU/RAM/network are sampled only while the PC page is open); sending anything but the town name; a page that shows stale or invented numbers.

## Approaches
1. **Windows' own APIs from Rust + Open-Meteo through curl (chosen).** GetSystemPowerStatus, GetSystemTimes, GlobalMemoryStatusEx, GetIfTable2; weather like the prayer download (curl, no key). No new crates.
2. A system-info crate (sysinfo): a dependency for four calls the windows crate already has. Rejected.
3. WMI from PowerShell: slow and spawns processes every 2 s. Rejected.

## Design
- `pc.rs`: `stats(prev)` returns battery, CPU % (difference of GetSystemTimes between samples), memory load %, network bytes/s (difference of summed in/out octets of up Ethernet/Wi-Fi interfaces). The page asks `pc_stats` every 2 s while the PC page is open; the first answer shows "…" until two samples exist.
- Battery text: on AC and charging "Charging", on AC full "Plugged in", on battery "{h}h {m}m left" when Windows knows it, else "On battery"; no battery: the section is hidden.
- `weather.rs`: town = first place of the prayer zone's list ("Gombak" for SGR01, "Kuala Lumpur" for WLY01). Geocode once per town (`geocoding-api.open-meteo.com`, country MY), then the forecast every 30 minutes (`api.open-meteo.com`: current temperature and weather code, today's max/min and rain chance, Malaysian time). Words from the WMO code (Clear, Partly cloudy, Cloudy, Fog, Drizzle, Rain, Showers, Thunderstorms). Failure: the section says "Weather unavailable. Will retry." Weather off: nothing is sent and the section is hidden.
- Low battery: on battery and at or below 20%, one notification ("Battery at 18%" / "Plug in soon."), armed again once charging or above 25%.
- Pages: PC is always present (after Sessions). Panel stays 340 px.

## Testing
- Unit: CPU % from two samples; network rate from two samples and a counter reset; battery text cases; WMO words; town from zone; forecast and geocode JSON parsing; low-battery arming; pages include PC.
- Live: PC page on the owner's laptop, numbers moving; CPU of the notch with the PC page closed (unchanged) and open.
