//! The PC page (PC page design): battery, CPU, memory and network from Windows itself. Sampled
//! only when the page asks (every 2 s while it is open), so nothing runs while nobody looks.

use serde::Serialize;

/// GetSystemTimes (100 ns units) on Windows, /proc/stat (ticks) on Linux; kernel time includes idle time.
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
    // Only "low" when Windows says it is on battery: an unknown power state never alerts.
    Some(BatteryView { pct, text, low: ac == Some(false) && pct <= LOW_PCT })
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

/// One reading of the counters the rates are made from; the network per adapter (its LUID),
/// so an adapter that comes up between two samples does not count its whole lifetime at once.
#[derive(Debug, Clone)]
pub struct Sample {
    pub at: std::time::Instant,
    pub cpu: Option<CpuTimes>,
    pub net: Vec<(u64, u64, u64)>,
}

/// Received and sent bytes per second, summed over adapters in both samples whose counters went
/// forward; None when no time passed.
pub fn net_rate(prev: &[(u64, u64, u64)], now: &[(u64, u64, u64)], secs: f64) -> Option<(f64, f64)> {
    if secs <= 0.0 {
        return None;
    }
    let (mut rx, mut tx) = (0u64, 0u64);
    for (id, r, t) in now {
        if let Some((_, pr, pt)) = prev.iter().find(|(p, _, _)| p == id).filter(|(_, pr, pt)| r >= pr && t >= pt) {
            rx += r - pr;
            tx += t - pt;
        }
    }
    Some((rx as f64 / secs, tx as f64 / secs))
}

/// A previous sample this young makes a rate; an older one (the page was closed) does not, so a
/// reopened page shows "…" rather than an average over the time it was closed.
pub fn fresh(age: std::time::Duration) -> bool {
    age < std::time::Duration::from_secs(5)
}

/// Reads Windows now and makes the view against the previous sample (rates need two).
pub fn read(prev: Option<&Sample>) -> (PcView, Sample) {
    let now = Sample { at: std::time::Instant::now(), cpu: read_cpu(), net: read_net() };
    let prev = prev.filter(|p| fresh(now.at.duration_since(p.at)));
    let secs = prev.map_or(0.0, |p| now.at.duration_since(p.at).as_secs_f64());
    let cpu = prev.and_then(|p| cpu_pct(p.cpu?, now.cpu?));
    let net = prev.and_then(|p| net_rate(&p.net, &now.net, secs));
    let view = PcView { battery: read_battery(), cpu, memory: read_memory(), down: net.map(|n| n.0), up: net.map(|n| n.1) };
    (view, now)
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

/// Received and sent bytes of each Ethernet and Wi-Fi adapter that is up, by LUID.
#[cfg(windows)]
fn read_net() -> Vec<(u64, u64, u64)> {
    use windows::Win32::NetworkManagement::IpHelper::{FreeMibTable, GetIfTable2, MIB_IF_TABLE2};
    use windows::Win32::NetworkManagement::Ndis::IfOperStatusUp;
    const ETHERNET: u32 = 6;
    const WIFI: u32 = 71;
    let mut table: *mut MIB_IF_TABLE2 = std::ptr::null_mut();
    if unsafe { GetIfTable2(&mut table) }.is_err() || table.is_null() {
        return Vec::new();
    }
    let mut out = Vec::new();
    unsafe {
        // The table's rows run past its declared one-element array: take them by raw pointer.
        let count = (*table).NumEntries as usize;
        let first = std::ptr::addr_of!((*table).Table).cast::<windows::Win32::NetworkManagement::IpHelper::MIB_IF_ROW2>();
        for r in std::slice::from_raw_parts(first, count) {
            // bit 0: a hardware adapter; bit 1: an NDIS filter on top of one (counted already)
            let real = r.InterfaceAndOperStatusFlags._bitfield & 0b11 == 0b01;
            if real && (r.Type == ETHERNET || r.Type == WIFI) && r.OperStatus == IfOperStatusUp {
                out.push((r.InterfaceLuid.Value, r.InOctets, r.OutOctets));
            }
        }
        FreeMibTable(table as *const _);
    }
    out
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

/// `/proc/stat`'s first line in Windows' terms: idle includes iowait, kernel includes idle.
#[cfg_attr(windows, allow(dead_code))] // Linux only, tested on both
pub fn parse_stat(text: &str) -> Option<CpuTimes> {
    let f: Vec<u64> = text.lines().next()?.strip_prefix("cpu ")?.split_whitespace().filter_map(|x| x.parse().ok()).collect();
    let at = |i: usize| f.get(i).copied().unwrap_or(0);
    let (user, nice, system, idle, iowait, irq, softirq, steal) = (at(0), at(1), at(2), at(3), at(4), at(5), at(6), at(7));
    (f.len() >= 4).then(|| CpuTimes { idle: idle + iowait, kernel: system + irq + softirq + steal + idle + iowait, user: user + nice })
}

/// Memory in use, %, from `/proc/meminfo` (total less what is available, cache included).
#[cfg_attr(windows, allow(dead_code))] // Linux only, tested on both
pub fn parse_meminfo(text: &str) -> Option<u32> {
    let kb = |key: &str| -> Option<u64> {
        text.lines().find_map(|l| l.strip_prefix(key)?.trim().trim_end_matches("kB").trim().parse().ok())
    };
    let (total, avail) = (kb("MemTotal:")?, kb("MemAvailable:")?);
    (total > 0).then(|| ((total.saturating_sub(avail)) as f64 * 100.0 / total as f64).round() as u32)
}

/// `/proc/net/dev` as (interface, received bytes, sent bytes).
#[cfg_attr(windows, allow(dead_code))] // Linux only, tested on both
pub fn parse_net_dev(text: &str) -> Vec<(String, u64, u64)> {
    text.lines()
        .filter_map(|l| {
            let (name, rest) = l.split_once(':')?;
            let f: Vec<u64> = rest.split_whitespace().filter_map(|x| x.parse().ok()).collect();
            Some((name.trim().to_string(), *f.first()?, *f.get(8)?))
        })
        .collect()
}

#[cfg(target_os = "linux")]
fn read_cpu() -> Option<CpuTimes> {
    parse_stat(&std::fs::read_to_string("/proc/stat").ok()?)
}

#[cfg(target_os = "linux")]
fn read_memory() -> Option<u32> {
    parse_meminfo(&std::fs::read_to_string("/proc/meminfo").ok()?)
}

/// Hardware adapters that are up (they have a device behind them; loopback, Docker and VPN
/// ones do not), keyed by their interface index.
#[cfg(target_os = "linux")]
fn read_net() -> Vec<(u64, u64, u64)> {
    let sys = std::path::Path::new("/sys/class/net");
    let read = |iface: &str, f: &str| std::fs::read_to_string(sys.join(iface).join(f)).unwrap_or_default();
    parse_net_dev(&std::fs::read_to_string("/proc/net/dev").unwrap_or_default())
        .into_iter()
        .filter(|(i, _, _)| sys.join(i).join("device").exists() && read(i, "operstate").trim() == "up")
        .filter_map(|(i, rx, tx)| Some((read(&i, "ifindex").trim().parse().ok()?, rx, tx)))
        .collect()
}

#[cfg(target_os = "linux")]
fn read_battery() -> Option<BatteryView> {
    let dir = std::path::Path::new("/sys/class/power_supply");
    let supplies: Vec<_> = std::fs::read_dir(dir).ok()?.flatten().map(|e| e.path()).collect();
    let read = |p: &std::path::Path, f: &str| std::fs::read_to_string(p.join(f)).map(|s| s.trim().to_string()).ok();
    let num = |p: &std::path::Path, f: &str| read(p, f).and_then(|s| s.parse::<u64>().ok());
    let bat = supplies.iter().find(|p| read(p, "type").as_deref() == Some("Battery") && read(p, "scope").as_deref() != Some("Device"))?;
    let ac = supplies.iter().find(|p| read(p, "type").as_deref() == Some("Mains")).and_then(|p| num(p, "online")).map(|o| o == 1);
    let status = read(bat, "status").unwrap_or_default();
    // energy (uWh / uW) or charge (uAh / uA): either way their ratio is hours left
    let left = match (num(bat, "energy_now").or(num(bat, "charge_now")), num(bat, "power_now").or(num(bat, "current_now"))) {
        (Some(n), Some(rate)) if status == "Discharging" && rate > 0 => Some((n * 3600 / rate) as u32),
        _ => None,
    };
    let ac = ac.or(match status.as_str() { "Discharging" => Some(false), "Charging" | "Full" => Some(true), _ => None });
    battery(ac, status == "Charging", num(bat, "capacity").map(|c| c.min(100) as u8), left)
}

#[cfg(not(any(windows, target_os = "linux")))]
fn read_cpu() -> Option<CpuTimes> { None }
#[cfg(not(any(windows, target_os = "linux")))]
fn read_memory() -> Option<u32> { None }
#[cfg(not(any(windows, target_os = "linux")))]
fn read_net() -> Vec<(u64, u64, u64)> { Vec::new() }
#[cfg(not(any(windows, target_os = "linux")))]
fn read_battery() -> Option<BatteryView> { None }

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn linux_proc_files() {
        let t = parse_stat("cpu  100 20 30 400 50 6 4 0 0 0\ncpu0 1 2 3 4\n").unwrap();
        assert_eq!(t, CpuTimes { idle: 450, kernel: 490, user: 120 });
        let later = CpuTimes { idle: 450 + 60, kernel: 490 + 70, user: 120 + 30 };
        assert_eq!(cpu_pct(t, later), Some(40)); // 100 of time, 60 idle
        assert_eq!(parse_stat("intr 1 2"), None);
        assert_eq!(parse_meminfo("MemTotal:  8000000 kB\nMemFree: 1 kB\nMemAvailable:  6000000 kB\n"), Some(25));
        assert_eq!(parse_meminfo("MemTotal: 0 kB\nMemAvailable: 0 kB"), None);
        let dev = "Inter-|   Receive\n face |bytes packets\n    lo: 500 5 0 0 0 0 0 0 500 5 0 0 0 0 0 0\n enp0s3: 1234 10 0 0 0 0 0 0 5678 9 0 0 0 0 0 0\n";
        assert_eq!(parse_net_dev(dev), vec![("lo".into(), 500, 500), ("enp0s3".into(), 1234, 5678)]);
    }

    #[test]
    fn cpu_is_busy_share_between_samples() {
        let a = CpuTimes { idle: 1_000, kernel: 1_500, user: 500 };
        // 1000 more total, of which 750 idle: 25% busy
        let b = CpuTimes { idle: 1_750, kernel: 2_300, user: 700 };
        assert_eq!(cpu_pct(a, b), Some(25));
        assert_eq!(cpu_pct(a, a), None); // no time passed
    }

    #[test]
    fn network_counts_only_adapters_in_both_samples() {
        let prev = [(1, 1_000, 100), (2, 5_000, 500)];
        // adapter 3 just came up with a lifetime of bytes; adapter 2 restarted (counter went back)
        let now = [(1, 3_000, 300), (2, 10, 10), (3, 9_000_000_000, 1_000_000)];
        assert_eq!(net_rate(&prev, &now, 2.0), Some((1_000.0, 100.0)));
        assert_eq!(net_rate(&prev, &now, 0.0), None);
    }

    #[test]
    fn unknown_power_is_never_low() {
        assert!(!battery(None, false, Some(10), None).unwrap().low); // Windows does not know if plugged in
    }

    #[test]
    fn an_old_sample_is_not_a_rate() {
        assert!(fresh(std::time::Duration::from_secs(2)));
        assert!(!fresh(std::time::Duration::from_secs(3600)));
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
