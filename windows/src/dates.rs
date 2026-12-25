//! "yyyy-MM-dd" day keys, ISO weeks, weekday math (Monday-first).
use chrono::{Datelike, Duration, Local, NaiveDate, Timelike};

pub fn today() -> String { Local::now().date_naive().to_string() }
pub fn date(k: &str) -> Option<NaiveDate> { NaiveDate::parse_from_str(k, "%Y-%m-%d").ok() }
pub fn weekday(k: &str) -> u32 { date(k).map(|d| d.weekday().number_from_monday()).unwrap_or(1) }
pub fn add(days: i64, k: &str) -> String { date(k).map(|d| (d + Duration::days(days)).to_string()).unwrap_or_else(|| k.to_string()) }
pub fn week_start(k: &str) -> String { add(-(weekday(k) as i64 - 1), k) }
pub fn week_key(k: &str) -> String { date(k).map(|d| { let w = d.iso_week(); format!("{:04}-W{:02}", w.year(), w.week()) }).unwrap_or_else(|| k.into()) }
pub fn month_key(k: &str) -> String { k.chars().take(7).collect() }
pub fn period_key(p: crate::model::TrackerPeriod, k: &str) -> String {
    use crate::model::TrackerPeriod::*;
    match p { Day => k.to_string(), Week => week_key(k), Month => month_key(k) }
}
pub fn days_between(a: &str, b: &str) -> i64 { match (date(a), date(b)) { (Some(x), Some(y)) => (y - x).num_days(), _ => 0 } }
pub fn minutes_now() -> i32 { let n = Local::now(); (n.hour() * 60 + n.minute()) as i32 }
pub fn time_label(m: i32) -> String {
    let (h, mm) = (m / 60, m % 60);
    let h12 = if h % 12 == 0 { 12 } else { h % 12 };
    let ap = if h < 12 { "am" } else { "pm" };
    if mm == 0 { format!("{h12}{ap}") } else { format!("{h12}:{mm:02}{ap}") }
}
pub fn duration_label(m: i32) -> String {
    if m < 60 { format!("{m} min") } else if m % 60 == 0 { format!("{}h", m / 60) } else { format!("{}h {}m", m / 60, m % 60) }
}
pub const WEEKDAY_SHORT: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn keys() {
        assert_eq!(weekday("2026-12-15"), 2);
        assert_eq!(week_start("2026-12-20"), "2026-12-14");
        assert_eq!(week_key("2026-12-15"), "2026-W51");
        assert_eq!(week_key("2027-01-01"), "2026-W53");
        assert_eq!(add(17, "2026-12-15"), "2027-01-01");
        assert_eq!(time_label(990), "4:30pm");
        assert_eq!(time_label(0), "12am");
    }
}
