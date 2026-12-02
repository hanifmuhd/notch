//! Usage history (usage history spec 5.1-5.3): one week % per local day of the current week,
//! turned into one bar per day and a sentence on where the week ends.

use crate::pace::{elapsed_pct, runs_out_at, WEEK_WINDOW};
use crate::usage::Limit;
use chrono::{DateTime, Local, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use std::io;
use std::path::Path;

#[derive(Serialize, Deserialize, Default, Clone, PartialEq, Debug)]
pub struct History {
    pub week_resets_at: Option<DateTime<Utc>>,
    pub days: Vec<DayMark>,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct DayMark {
    pub date: NaiveDate,
    pub week_pct: f64,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct DayBar {
    /// "Tue", or "Today".
    pub label: String,
    /// "Tuesday", for the chart's spoken text and tooltip.
    pub name: String,
    /// Share of the week used that day; None for a missing or future day.
    pub pct: Option<f64>,
    /// "past" | "today" | "future" | "missing"
    pub kind: &'static str,
    /// Holds the use of earlier days that had no reading (the PC was off).
    pub with_off: bool,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct HistoryView {
    pub bars: Vec<DayBar>,
    /// Index of the largest finished day, which gets its number shown.
    pub peak: Option<usize>,
    /// The bars' scale top in %.
    pub top: f64,
    pub sentence: String,
    /// The part of the sentence drawn in the week colour.
    pub highlight: Option<String>,
    /// "ok" | "alert" | "full" | "new"
    pub tone: &'static str,
}

/// A reset this close to the stored one is the same week: Claude's printed time jitters.
const SAME_WEEK_MINUTES: i64 = 10;
const KEEP_DAYS: usize = 8;
/// A part-day at either end of the week shorter than this joins its neighbour.
const MIN_SLOT_HOURS: i64 = 2;
/// The bars' scale never tops out below this, so a quiet week does not look dramatic.
const MIN_TOP: f64 = 20.0;
/// Before this share of the week has passed (12 h), there is no pace to speak of.
const NEW_WEEK_PCT: f64 = 100.0 * 12.0 / 168.0;

/// Notes this reading as today's week %. Returns true when the history changed (so it is saved).
pub fn record(h: &mut History, week: &Limit, now: DateTime<Local>) -> bool {
    let Some(reset) = week.resets_at else { return false };
    let mut changed = false;
    let same = h.week_resets_at.is_some_and(|r| (r - reset).num_minutes().abs() <= SAME_WEEK_MINUTES);
    if !same {
        *h = History { week_resets_at: Some(reset), days: Vec::new() };
        changed = true;
    }
    let today = now.date_naive();
    match h.days.iter_mut().find(|d| d.date == today) {
        Some(d) if d.week_pct == week.used_pct => {}
        Some(d) => {
            d.week_pct = week.used_pct;
            changed = true;
        }
        None => {
            h.days.push(DayMark { date: today, week_pct: week.used_pct });
            h.days.sort_by_key(|d| d.date);
            changed = true;
        }
    }
    if h.days.len() > KEEP_DAYS {
        h.days.drain(..h.days.len() - KEEP_DAYS);
    }
    changed
}

/// The saved history; missing or unreadable starts empty.
pub fn load(path: &Path) -> History {
    std::fs::read_to_string(path).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

pub fn save(path: &Path, h: &History) -> io::Result<()> {
    crate::settings::write_atomic(path, &serde_json::to_string(h).map_err(io::Error::other)?)
}

/// The local dates the week's bars stand for: one per day from the week's start to its reset,
/// with a part-day under two hours at either end joined to its neighbour.
fn slots(start: DateTime<Local>, end: DateTime<Local>) -> Vec<NaiveDate> {
    let mut dates: Vec<NaiveDate> = start.date_naive().iter_days().take_while(|d| *d <= end.date_naive()).collect();
    let midnight = |d: NaiveDate| d.and_hms_opt(0, 0, 0).and_then(|t| t.and_local_timezone(Local).earliest());
    if dates.len() > 1 && midnight(dates[1]).is_some_and(|m| (m - start).num_hours() < MIN_SLOT_HOURS) {
        dates.remove(0);
    }
    if dates.len() > 1 && midnight(end.date_naive()).is_some_and(|m| (end - m).num_hours() < MIN_SLOT_HOURS) {
        dates.pop();
    }
    // A reset on the hour leaves two part-days (8 dates): the shorter joins its neighbour, so the
    // chart always has 7 bars and never names a day twice.
    if dates.len() == 8 {
        let first = midnight(dates[1]).map(|m| m - start);
        let last = midnight(dates[7]).map(|m| end - m);
        if first <= last { dates.remove(0); } else { dates.pop(); }
    }
    dates
}

/// The bars and the sentence for this week, or None without a reset time to place the week.
pub fn view(h: &History, week: &Limit, now: DateTime<Local>) -> Option<HistoryView> {
    let reset = week.resets_at?;
    let (start, end) = ((reset - WEEK_WINDOW).with_timezone(&Local), reset.with_timezone(&Local));
    let dates = slots(start, end);
    let today = now.date_naive();
    let same_week = h.week_resets_at.is_some_and(|r| (r - reset).num_minutes().abs() <= SAME_WEEK_MINUTES);
    let marks: &[DayMark] = if same_week { &h.days } else { &[] };

    let (mut prev, mut gap, mut bars) = (0.0, false, Vec::new());
    for (i, &d) in dates.iter().enumerate() {
        // A slot owns its date and any joined part-day: everything up to the next slot's date.
        let first = if i == 0 { NaiveDate::MIN } else { d };
        let last = dates.get(i + 1).map_or(NaiveDate::MAX, |n| n.pred_opt().unwrap_or(*n));
        let mark = marks.iter().filter(|m| m.date >= first && m.date <= last).last();
        let is_today = today >= first && today <= last;
        let (label, name) = (if is_today { "Today".to_string() } else { d.format("%a").to_string() }, d.format("%A").to_string());
        let bar = if !is_today && d > today {
            DayBar { label, name, pct: None, kind: "future", with_off: false }
        } else if let Some(m) = mark {
            let pct = (m.week_pct - prev).max(0.0);
            prev = m.week_pct;
            let bar = DayBar { label, name, pct: Some(pct), kind: if is_today { "today" } else { "past" }, with_off: gap };
            gap = false;
            bar
        } else {
            gap = true;
            DayBar { label, name, pct: None, kind: if is_today { "today" } else { "missing" }, with_off: false }
        };
        bars.push(bar);
    }

    let peak = bars
        .iter()
        .enumerate()
        .filter(|(_, b)| b.kind == "past" && !b.with_off) // a bar holding off days is not one heavy day
        .filter_map(|(i, b)| b.pct.filter(|p| *p > 0.0).map(|p| (i, p)))
        .max_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(i, _)| i);
    let top = bars.iter().filter_map(|b| b.pct).fold(MIN_TOP, f64::max);

    let now_utc = now.with_timezone(&Utc);
    let used = week.used_pct;
    let elapsed = elapsed_pct(WEEK_WINDOW, now_utc, reset);
    let (sentence, highlight, tone) = if used >= 100.0 {
        (format!("Week used up. It resets {} {}.", end.format("%a"), end.format("%H:%M")), None, "full")
    } else if elapsed < NEW_WEEK_PCT {
        ("Your week has just started.".to_string(), None, "new")
    } else if let Some(at) = runs_out_at(used, WEEK_WINDOW, now_utc, reset) {
        let at = at.with_timezone(&Local);
        (format!("At this pace the week runs out {} around {}.", at.format("%a"), at.format("%H:%M")), None, "alert")
    } else {
        let n = (used / (elapsed / 100.0)).round().clamp(0.0, 99.0) as u32;
        (format!("At this pace the week ends near {n}%. You'll last."), Some(format!("{n}%")), "ok")
    };
    Some(HistoryView { bars, peak, top, sentence, highlight, tone })
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{Duration, TimeZone};

    /// December 2026, local time. The 1st is a Tuesday.
    fn local(d: u32, h: u32, m: u32) -> DateTime<Local> {
        Local.with_ymd_and_hms(2026, 12, d, h, m, 0).unwrap()
    }
    fn date(d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 12, d).unwrap()
    }
    /// The week used in most tests: Tue 1 Dec 00:30 to Tue 8 Dec 00:30 (the last half hour folds into Monday).
    fn reset() -> DateTime<Utc> {
        local(8, 0, 30).with_timezone(&Utc)
    }
    fn week(pct: f64) -> Limit {
        Limit { used_pct: pct, resets_at: Some(reset()) }
    }
    fn hist(days: &[(u32, f64)]) -> History {
        History { week_resets_at: Some(reset()), days: days.iter().map(|&(d, p)| DayMark { date: date(d), week_pct: p }).collect() }
    }
    fn pcts(v: &HistoryView) -> Vec<Option<f64>> {
        v.bars.iter().map(|b| b.pct).collect()
    }

    #[test]
    fn record_overwrites_today() {
        let mut h = History::default();
        assert!(record(&mut h, &week(40.0), local(2, 10, 0)));
        assert!(record(&mut h, &week(45.0), local(2, 15, 0)));
        assert!(!record(&mut h, &week(45.0), local(2, 16, 0)));
        assert_eq!(h.days, vec![DayMark { date: date(2), week_pct: 45.0 }]);
    }

    #[test]
    fn record_new_week_starts_over() {
        let mut h = hist(&[(1, 10.0), (2, 30.0)]);
        let next = reset() + Duration::days(7);
        assert!(record(&mut h, &Limit { used_pct: 3.0, resets_at: Some(next) }, local(8, 9, 0)));
        assert_eq!(h.week_resets_at, Some(next));
        assert_eq!(h.days, vec![DayMark { date: date(8), week_pct: 3.0 }]);
    }

    #[test]
    fn record_reset_jitter_is_same_week() {
        let mut h = hist(&[(1, 10.0)]);
        record(&mut h, &Limit { used_pct: 20.0, resets_at: Some(reset() + Duration::minutes(4)) }, local(2, 9, 0));
        assert_eq!(h.days.len(), 2);
        assert_eq!(h.week_resets_at, Some(reset()));
    }

    #[test]
    fn record_keeps_eight() {
        let mut h = hist(&[(1, 1.0), (2, 2.0), (3, 3.0), (4, 4.0), (5, 5.0), (6, 6.0), (7, 7.0), (8, 8.0), (9, 9.0)]);
        record(&mut h, &week(10.0), local(10, 9, 0));
        assert_eq!(h.days.len(), 8);
        assert_eq!(h.days[0].date, date(3));
    }

    #[test]
    fn record_without_reset_time_does_nothing() {
        let mut h = History::default();
        assert!(!record(&mut h, &Limit { used_pct: 5.0, resets_at: None }, local(2, 9, 0)));
        assert_eq!(h, History::default());
    }

    #[test]
    fn bars_are_day_differences() {
        let v = view(&hist(&[(1, 6.0), (2, 15.0), (3, 33.0)]), &week(33.0), local(3, 14, 0)).unwrap();
        assert_eq!(v.bars.len(), 7); // Tue..Mon; the last half hour folds into Monday
        assert_eq!(pcts(&v)[..3], [Some(6.0), Some(9.0), Some(18.0)]);
        assert_eq!(v.bars[0].label, "Tue");
        assert_eq!(v.bars[0].name, "Tuesday");
        assert_eq!((v.bars[2].label.as_str(), v.bars[2].kind), ("Today", "today"));
        assert!(v.bars[3..].iter().all(|b| b.kind == "future" && b.pct.is_none()));
        assert_eq!(v.bars[6].label, "Mon");
    }

    #[test]
    fn missing_day_is_empty_and_next_says_off() {
        let v = view(&hist(&[(1, 6.0), (3, 30.0)]), &week(30.0), local(4, 9, 0)).unwrap();
        assert_eq!((v.bars[1].kind, v.bars[1].pct), ("missing", None));
        assert_eq!(v.bars[2].pct, Some(24.0));
        assert!(v.bars[2].with_off);
        assert!(!v.bars[0].with_off);
    }

    #[test]
    fn negative_difference_clamps_to_zero() {
        let v = view(&hist(&[(1, 20.0), (2, 18.0)]), &week(18.0), local(2, 9, 0)).unwrap();
        assert_eq!(v.bars[1].pct, Some(0.0));
    }

    #[test]
    fn peak_is_largest_finished_day() {
        let v = view(&hist(&[(1, 6.0), (2, 30.0), (3, 70.0)]), &week(70.0), local(3, 9, 0)).unwrap();
        assert_eq!(v.peak, Some(1)); // Wed 24 beats Tue 6; today's 40 is not finished
        assert_eq!(v.top, 40.0);
    }

    #[test]
    fn bar_after_missing_days_is_not_the_peak() {
        // Installed on Thursday: Tue and Wed have no reading, Thu's bar holds the whole week so far.
        let v = view(&hist(&[(3, 40.0)]), &week(45.0), local(4, 9, 0)).unwrap();
        assert!(v.bars[2].with_off);
        assert_eq!(v.peak, None);
    }

    #[test]
    fn a_week_always_has_seven_bars() {
        // Reset Sat 10:00 (on the hour, as Claude prints it): 8 dates, the shorter end joins its neighbour.
        let reset = local(5, 10, 0).with_timezone(&Utc);
        let h = History { week_resets_at: Some(reset), days: vec![DayMark { date: date(2), week_pct: 30.0 }] };
        let v = view(&h, &Limit { used_pct: 30.0, resets_at: Some(reset) }, local(2, 12, 0)).unwrap();
        let labels: Vec<&str> = v.bars.iter().map(|b| b.label.as_str()).collect();
        assert_eq!(labels, ["Sat", "Sun", "Mon", "Tue", "Today", "Thu", "Fri"]);
    }

    #[test]
    fn top_is_at_least_twenty() {
        let v = view(&hist(&[(1, 2.0), (2, 5.0)]), &week(5.0), local(2, 9, 0)).unwrap();
        assert_eq!(v.top, 20.0);
    }

    #[test]
    fn sentence_new_week() {
        let v = view(&hist(&[(1, 1.0)]), &week(1.0), local(1, 8, 0)).unwrap();
        assert_eq!((v.sentence.as_str(), v.tone), ("Your week has just started.", "new"));
    }

    #[test]
    fn sentence_lasts() {
        let now = (reset() - Duration::minutes(3931)).with_timezone(&Local); // 61% of the week passed
        let v = view(&hist(&[(1, 49.0)]), &week(49.0), now).unwrap();
        assert_eq!(v.sentence, "At this pace the week ends near 80%. You'll last.");
        assert_eq!((v.highlight.as_deref(), v.tone), (Some("80%"), "ok"));
    }

    #[test]
    fn sentence_runs_out() {
        let now = (reset() - Duration::hours(84)).with_timezone(&Local); // half the week passed
        let v = view(&hist(&[(1, 70.0)]), &week(70.0), now).unwrap();
        let at = runs_out_at(70.0, WEEK_WINDOW, now.with_timezone(&Utc), reset()).unwrap().with_timezone(&Local);
        assert_eq!(v.sentence, format!("At this pace the week runs out {} around {}.", at.format("%a"), at.format("%H:%M")));
        assert_eq!(v.tone, "alert");
    }

    #[test]
    fn sentence_full() {
        let v = view(&hist(&[(1, 100.0)]), &week(100.0), local(5, 9, 0)).unwrap();
        assert_eq!((v.sentence.as_str(), v.tone), ("Week used up. It resets Tue 00:30.", "full"));
    }

    #[test]
    fn no_reset_time_no_view() {
        assert_eq!(view(&hist(&[(1, 5.0)]), &Limit { used_pct: 5.0, resets_at: None }, local(2, 9, 0)), None);
    }

    #[test]
    fn load_corrupt_file_is_empty() {
        let dir = std::env::temp_dir().join(format!("notch-history-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("history.json");
        std::fs::write(&path, "not json").unwrap();
        assert_eq!(load(&path), History::default());
        assert_eq!(load(&dir.join("missing.json")), History::default());
        let h = hist(&[(1, 6.0), (2, 15.0)]);
        save(&path, &h).unwrap();
        assert_eq!(load(&path), h);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
