//! The PC page (PC page design): battery, CPU, memory and network from Windows itself. Sampled
//! only when the page asks (every 2 s while it is open), so nothing runs while nobody looks.

use serde::Serialize;

/// GetSystemTimes, in 100 ns units; kernel time includes idle time.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct CpuTimes {
    pub idle: u64,
    pub kernel: u64,
    pub user: u64,
}

#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct BatteryView {
    pub pct: u8,
    /// "Charging", "Plugged in", "2h 10m left", or "On battery".
    pub text: String,
    pub low: bool,
}

#[derive(Serialize, Debug, Clone, PartialEq, Default)]
pub struct PcView {
    pub battery: Option<BatteryView>,
    pub cpu: Option<u32>,
    pub memory: Option<u32>,
    /// Bytes per second over Ethernet and Wi-Fi.
    pub down: Option<f64>,
    pub up: Option<f64>,
}

/// Low battery (PC page design): at or below this, on battery.
pub const LOW_PCT: u8 = 20;

/// The busy share of the CPU between two samples, or None when no time passed.
pub fn cpu_pct(prev: CpuTimes, now: CpuTimes) -> Option<u32> {
    let total = (now.kernel + now.user).checked_sub(prev.kernel + prev.user)?;
    let idle = now.idle.checked_sub(prev.idle)?;
    if total == 0 {
        return None;
    }
    Some(((total.saturating_sub(idle)) as f64 * 100.0 / total as f64).round() as u32)
}

/// Bytes per second between two counter readings; None when a counter went back (an adapter
/// restarted) or no time passed, so the page never shows a spike or a negative.
pub fn rate(prev: u64, now: u64, secs: f64) -> Option<f64> {
    (secs > 0.0 && now >= prev).then(|| (now - prev) as f64 / secs)
}

/// The battery line, or None without a battery.
pub fn battery(ac: Option<bool>, charging: bool, pct: Option<u8>, secs_left: Option<u32>) -> Option<BatteryView> {
    let pct = pct?;
    let on_ac = ac == Some(true);
    let text = if on_ac && charging {
        "Charging".to_string()
    } else if on_ac {
        "Plugged in".to_string()
    } else if let Some(s) = secs_left {
        let (h, m) = (s / 3600, s % 3600 / 60);
        if h > 0 { format!("{h}h {m}m left") } else { format!("{m}m left") }
    } else {
        "On battery".to_string()
    };
    Some(BatteryView { pct, text, low: !on_ac && pct <= LOW_PCT })
}

/// Whether to tell the owner the battery is low: once when it gets low on battery, armed again
/// once it is plugged in or back above 25%.
pub fn low_battery_due(armed: &mut bool, b: Option<&BatteryView>) -> bool {
    let Some(b) = b else { return false };
    let on_battery = !matches!(b.text.as_str(), "Charging" | "Plugged in");
    if !on_battery || b.pct > LOW_PCT + 5 {
        *armed = true;
        return false;
    }
    let due = *armed && b.low;
    if due {
        *armed = false;
    }
    due
}

/// The battery now, for the low-battery check.
pub fn battery_now() -> Option<BatteryView> {
    read_battery()
}

/// One reading of the counters the rates are made from.
#[derive(Debug, Clone, Copy)]
pub struct Sample {
    pub at: std::time::Instant,
    pub cpu: Option<CpuTimes>,
    pub net: Option<(u64, u64)>,
}

/// Reads Windows now and makes the view against the previous sample (rates need two).
pub fn read(prev: Option<Sample>) -> (PcView, Sample) {
    let now = Sample { at: std::time::Instant::now(), cpu: read_cpu(), net: read_net() };
    let secs = prev.map_or(0.0, |p| now.at.duration_since(p.at).as_secs_f64());
    let cpu = prev.and_then(|p| Some(cpu_pct(p.cpu?, now.cpu?)?));
    let (down, up) = match (prev.and_then(|p| p.net), now.net) {
        (Some((pr, pt)), Some((r, t))) => (rate(pr, r, secs), rate(pt, t, secs)),
        _ => (None, None),
    };
    (PcView { battery: read_battery(), cpu, memory: read_memory(), down, up }, now)
}

#[cfg(windows)]
fn read_cpu() -> Option<CpuTimes> {
    use windows::Win32::Foundation::FILETIME;
    use windows::Win32::System::Threading::GetSystemTimes;
    let (mut idle, mut kernel, mut user) = (FILETIME::default(), FILETIME::default(), FILETIME::default());
    unsafe { GetSystemTimes(Some(&mut idle), Some(&mut kernel), Some(&mut user)) }.ok()?;
    let n = |f: FILETIME| (u64::from(f.dwHighDateTime) << 32) | u64::from(f.dwLowDateTime);
    Some(CpuTimes { idle: n(idle), kernel: n(kernel), user: n(user) })
}

#[cfg(windows)]
fn read_memory() -> Option<u32> {
    use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    let mut m = MEMORYSTATUSEX { dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
    unsafe { GlobalMemoryStatusEx(&mut m) }.ok()?;
    Some(m.dwMemoryLoad)
}

/// Received and sent bytes summed over Ethernet and Wi-Fi adapters that are up.
#[cfg(windows)]
fn read_net() -> Option<(u64, u64)> {
    use windows::Win32::NetworkManagement::IpHelper::{FreeMibTable, GetIfTable2, MIB_IF_TABLE2};
    use windows::Win32::NetworkManagement::Ndis::IfOperStatusUp;
    const ETHERNET: u32 = 6;
    const WIFI: u32 = 71;
    let mut table: *mut MIB_IF_TABLE2 = std::ptr::null_mut();
    if unsafe { GetIfTable2(&mut table) }.is_err() || table.is_null() {
        return None;
    }
    let (mut rx, mut tx) = (0u64, 0u64);
    unsafe {
        let t = &*table;
        let rows = std::slice::from_raw_parts(t.Table.as_ptr(), t.NumEntries as usize);
        for r in rows {
            let hardware = r.InterfaceAndOperStatusFlags._bitfield & 1 == 1;
            if hardware && (r.Type == ETHERNET || r.Type == WIFI) && r.OperStatus == IfOperStatusUp {
                rx += r.InOctets;
                tx += r.OutOctets;
            }
        }
        FreeMibTable(table as *const _);
    }
    Some((rx, tx))
}

#[cfg(windows)]
fn read_battery() -> Option<BatteryView> {
    use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
    let mut p = SYSTEM_POWER_STATUS::default();
    unsafe { GetSystemPowerStatus(&mut p) }.ok()?;
    if p.BatteryFlag & 128 != 0 || p.BatteryLifePercent == 255 {
        return None; // no battery
    }
    let ac = match p.ACLineStatus { 0 => Some(false), 1 => Some(true), _ => None };
    let left = (p.BatteryLifeTime != u32::MAX).then_some(p.BatteryLifeTime);
    battery(ac, p.BatteryFlag & 8 != 0, Some(p.BatteryLifePercent), left)
}

#[cfg(not(windows))]
fn read_cpu() -> Option<CpuTimes> { None }
#[cfg(not(windows))]
fn read_memory() -> Option<u32> { None }
#[cfg(not(windows))]
fn read_net() -> Option<(u64, u64)> { None }
#[cfg(not(windows))]
fn read_battery() -> Option<BatteryView> { None }

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cpu_is_busy_share_between_samples() {
        let a = CpuTimes { idle: 1_000, kernel: 1_500, user: 500 };
        // 1000 more total, of which 750 idle: 25% busy
        let b = CpuTimes { idle: 1_750, kernel: 2_300, user: 700 };
        assert_eq!(cpu_pct(a, b), Some(25));
        assert_eq!(cpu_pct(a, a), None); // no time passed
    }

    #[test]
    fn network_rate_and_counter_reset() {
        assert_eq!(rate(1_000, 5_000, 2.0), Some(2_000.0));
        assert_eq!(rate(5_000, 1_000, 2.0), None); // the adapter restarted: no spike, no negative
        assert_eq!(rate(1_000, 5_000, 0.0), None);
    }

    #[test]
    fn low_battery_tells_once_until_charged() {
        let low = battery(Some(false), false, Some(19), None);
        let charging = battery(Some(true), true, Some(19), None);
        let mut armed = true;
        assert!(low_battery_due(&mut armed, low.as_ref()));
        assert!(!low_battery_due(&mut armed, battery(Some(false), false, Some(15), None).as_ref())); // once
        assert!(!low_battery_due(&mut armed, charging.as_ref())); // plugged in: armed again, no alert
        assert!(low_battery_due(&mut armed, low.as_ref()));
        assert!(!low_battery_due(&mut armed, None)); // no battery
    }

    #[test]
    fn battery_text_cases() {
        let t = |ac, ch, pct, left| battery(ac, ch, pct, left).map(|b| (b.pct, b.text, b.low));
        assert_eq!(t(Some(true), true, Some(84), None), Some((84, "Charging".into(), false)));
        assert_eq!(t(Some(true), false, Some(100), None), Some((100, "Plugged in".into(), false)));
        assert_eq!(t(Some(false), false, Some(57), Some(2 * 3600 + 10 * 60)), Some((57, "2h 10m left".into(), false)));
        assert_eq!(t(Some(false), false, Some(18), Some(25 * 60)), Some((18, "25m left".into(), true)));
        assert_eq!(t(Some(false), false, Some(40), None), Some((40, "On battery".into(), false)));
        assert_eq!(t(None, false, None, None), None); // no battery (a desktop)
    }
}
