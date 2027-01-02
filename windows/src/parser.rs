//! Natural-language entry ("dentist tue 4pm"). Rules/test vectors: shared/SPEC.md, shared/nlp-cases.json.
use crate::dates;
use regex::Regex;
use std::sync::LazyLock;

#[derive(Debug, Clone, PartialEq)]
pub enum Kind { Item, List }

#[derive(Debug, Clone, PartialEq)]
pub struct Parsed {
    pub kind: Kind, pub title: String, pub date: Option<String>, pub time: Option<i32>, pub duration: Option<i32>, pub repeat_days: Vec<u32>,
    /// "3 days" / "for 2 weeks": last day (a repeat stops after it)
    pub end_date: Option<String>,
    /// "alarm" / "alarm 10 min before": minutes before the start
    pub alarm: Option<i32>,
}

fn weekday_of(s: &str) -> Option<u32> {
    Some(match s {
        "mon" | "monday" => 1, "tue" | "tues" | "tuesday" => 2, "wed" | "weds" | "wednesday" => 3,
        "thu" | "thur" | "thurs" | "thursday" => 4, "fri" | "friday" => 5, "sat" | "saturday" => 6, "sun" | "sunday" => 7,
        _ => return None,
    })
}
fn month_of(s: &str) -> Option<u32> {
    Some(match s {
        "jan" | "january" => 1, "feb" | "february" => 2, "mar" | "march" => 3, "apr" | "april" => 4, "may" => 5,
        "jun" | "june" => 6, "jul" | "july" => 7, "aug" | "august" => 8, "sep" | "sept" | "september" => 9,
        "oct" | "october" => 10, "nov" | "november" => 11, "dec" | "december" => 12, _ => return None,
    })
}

static AMPM: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(\d{1,2})(?::(\d{2}))?(am|pm|a|p)$").unwrap());
static HM: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(\d{1,2})(?::(\d{2}))?$").unwrap());
static H24: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(\d{1,2}):(\d{2})$").unwrap());
static DUR_HM: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(\d+)h(\d{1,2})m?$").unwrap());
static DUR: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(\d+(?:\.\d+)?)(m|min|mins|minute|minutes|h|hr|hrs|hour|hours)$").unwrap());
static UNIT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(m|min|mins|minute|minutes|h|hr|hrs|hour|hours)$").unwrap());
static HYPHEN: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^(\d{1,2}(?::\d{2})?(?:am|pm|a|p)?)[-–—](\d{1,2}(?::\d{2})?(?:am|pm|a|p)?)$").unwrap());
static SPAN1: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(\d{1,3})-?(day|days|week|weeks)$").unwrap());
static ORD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(st|nd|rd|th)$").unwrap());

pub fn capitalized(s: &str) -> String {
    let t = s.trim();
    let mut c = t.chars();
    match c.next() { Some(f) => f.to_uppercase().collect::<String>() + c.as_str(), None => String::new() }
}

fn next_weekday(wd: u32, r: &str, allow_today: bool) -> String {
    let mut off = (wd as i64 - dates::weekday(r) as i64 + 7) % 7;
    if off == 0 && !allow_today { off = 7; }
    dates::add(off, r)
}
fn day_number(s: &str) -> Option<u32> { ORD.replace(s, "").parse::<u32>().ok().filter(|d| (1..=31).contains(d)) }
fn month_day(m: u32, d: u32, r: &str) -> String {
    let y: i32 = r.get(0..4).and_then(|s| s.parse().ok()).unwrap_or(2026);
    let k = format!("{y:04}-{m:02}-{d:02}");
    if k.as_str() < r { format!("{:04}-{m:02}-{d:02}", y + 1) } else { k }
}
fn ampm(h: &str, m: &str, suffix: &str) -> Option<i32> {
    let mut hh: i32 = h.parse().ok().filter(|h| (1..=12).contains(h))?;
    let mm: i32 = if m.is_empty() { 0 } else { m.parse().ok()? };
    if mm >= 60 { return None; }
    if hh == 12 { hh = 0; }
    Some((hh + if suffix.starts_with('p') { 12 } else { 0 }) * 60 + mm)
}
fn minutes(v: f64, unit: &str) -> i32 { if unit.starts_with('h') { (v * 60.0).round() as i32 } else { v.round() as i32 } }

fn time_at(i: usize, low: &[String], used: &[bool]) -> Option<(i32, usize)> {
    if i >= low.len() || used[i] { return None; }
    let t = low[i].as_str();
    if t == "noon" { return Some((720, 1)); }
    if t == "midnight" { return Some((0, 1)); }
    if let Some(c) = AMPM.captures(t) {
        return ampm(&c[1], c.get(2).map_or("", |m| m.as_str()), &c[3]).map(|v| (v, 1));
    }
    if let Some(c) = HM.captures(t) {
        if i + 1 < low.len() && !used[i + 1] && ["am", "pm", "a.m.", "p.m."].contains(&low[i + 1].as_str()) {
            return ampm(&c[1], c.get(2).map_or("", |m| m.as_str()), &low[i + 1]).map(|v| (v, 2));
        }
    }
    if let Some(c) = H24.captures(t) {
        let (h, mm): (i32, i32) = (c[1].parse().ok()?, c[2].parse().ok()?);
        if h < 24 && mm < 60 { return Some((h * 60 + mm, 1)); }
    }
    None
}

/// A clock reading that may lack am/pm ("2", "2:30"); only used inside a range.
struct Clock { m: i32, h: i32, mm: i32, suffix: bool, colon: bool, n: usize }
impl Clock {
    fn ambiguous(&self) -> bool { !self.suffix && (1..=12).contains(&self.h) }
    fn both(&self) -> [i32; 2] { let v = (self.h % 12) * 60 + self.mm; [v, v + 720] }
}
fn clock_at(i: usize, low: &[String], used: &[bool]) -> Option<Clock> {
    if i >= low.len() || used[i] { return None; }
    let t = low[i].as_str();
    if let Some((m, n)) = time_at(i, low, used) { if !H24.is_match(t) { return Some(Clock { m, h: 0, mm: 0, suffix: true, colon: false, n }); } }
    let c = HM.captures(t)?;
    let (h, mm): (i32, i32) = (c[1].parse().ok()?, c.get(2).map_or(Some(0), |x| x.as_str().parse().ok())?);
    if h > 23 || mm > 59 { return None; }
    Some(Clock { m: h * 60 + mm, h, mm, suffix: false, colon: c.get(2).is_some(), n: 1 })
}
/// "2pm to 3:30pm", "2-3pm", "1:30 to 2:30" → (start, end, tokens). Missing am/pm: the end is the first such time after the
/// start, the start the last before the end; with neither, 1–6 o'clock means afternoon. Needs a colon, am/pm, noon or midnight
/// somewhere, so "pages 10 to 20" stays text.
fn range_at(i: usize, low: &[String], used: &[bool]) -> Option<(i32, i32, usize)> {
    let a = clock_at(i, low, used)?;
    let sep = i + a.n;
    if sep >= low.len() || used[sep] || !["to", "till", "til", "until", "-", "–", "—"].contains(&low[sep].as_str()) { return None; }
    let b = clock_at(sep + 1, low, used)?;
    if !(a.suffix || b.suffix || a.colon || b.colon) { return None; }
    let (start, end) = match (a.ambiguous(), b.ambiguous()) {
        (false, false) => (Some(a.m), Some(b.m)),
        (true, false) => (a.both().into_iter().filter(|v| *v < b.m).last(), Some(b.m)),
        _ => {
            let s = if a.ambiguous() { a.both()[if a.h <= 6 || a.h == 12 { 1 } else { 0 }] } else { a.m };
            (Some(s), b.both().into_iter().find(|v| *v > s))
        }
    };
    let (s, e) = (start?, end?);
    (e > s).then_some((s, e, a.n + 1 + b.n))
}
/// "3 days", "two weeks", "3-day" → (days, tokens). "a"/"an" only after "for" / "next" ("for a week").
fn span_at(i: usize, low: &[String], used: &[bool], after_for: bool) -> Option<(i64, usize)> {
    if i >= low.len() || used[i] { return None; }
    let t = low[i].as_str();
    if let Some(c) = SPAN1.captures(t) { let v: i64 = c[1].parse().ok()?; if v > 0 { return Some((v * if c[2].starts_with('w') { 7 } else { 1 }, 1)); } }
    let v: i64 = if t.chars().all(|c| c.is_ascii_digit()) && t.len() <= 3 { t.parse().ok()? } else if after_for || !matches!(t, "a" | "an") {
        match t { "a" | "an" | "one" => 1, "two" => 2, "three" => 3, "four" => 4, "five" => 5, "six" => 6, "seven" => 7, "eight" => 8, "nine" => 9, "ten" => 10, _ => return None }
    } else { return None };
    let u = low.get(i + 1).filter(|_| !used[i + 1])?;
    if v <= 0 || !["day", "days", "week", "weeks"].contains(&u.as_str()) { return None; }
    Some((v * if u.starts_with('w') { 7 } else { 1 }, 2))
}

fn duration_at(i: usize, low: &[String], used: &[bool]) -> Option<(i32, usize)> {
    if i >= low.len() || used[i] { return None; }
    let t = low[i].as_str();
    if let Some(c) = DUR_HM.captures(t) { return Some((c[1].parse::<i32>().ok()? * 60 + c[2].parse::<i32>().ok()?, 1)); }
    if let Some(c) = DUR.captures(t) { return Some((minutes(c[1].parse().ok()?, &c[2]), 1)); }
    if let Ok(v) = t.parse::<f64>() {
        if i + 1 < low.len() && !used[i + 1] && UNIT.is_match(&low[i + 1]) { return Some((minutes(v, &low[i + 1]), 2)); }
    }
    None
}

pub fn parse(input: &str, r: &str, default_date: Option<&str>) -> Option<Parsed> {
    // "2pm-3:30pm" / "2-3pm" → three tokens, so the range rule below sees them
    let raw: Vec<&str> = input.split_whitespace().flat_map(|w| match HYPHEN.captures(w) {
        Some(c) => { let (a, b) = (c.get(1).unwrap(), c.get(2).unwrap()); vec![&w[a.start()..a.end()], "-", &w[b.start()..b.end()]] }
        None => vec![w],
    }).collect();
    if raw.is_empty() { return None; }
    let low: Vec<String> = raw.iter().map(|s| s.to_lowercase().trim_matches(|c| ",.;!".contains(c)).to_string()).collect();
    let n = raw.len();
    let mut used = vec![false; n];
    let (mut date, mut time, mut duration): (Option<String>, Option<i32>, Option<i32>) = (None, None, None);
    let mut repeat: Vec<u32> = vec![];
    let mut tonight = false;
    let mut span: i64 = 0;
    let mut alarm: Option<i32> = None;
    let is_tmrw = |x: Option<String>| matches!(x.as_deref(), Some("tomorrow" | "tmrw" | "tmr"));

    fn take(used: &mut [bool], low: &[String], from: usize, to: usize) {
        for u in used.iter_mut().take(to + 1).skip(from) { *u = true; }
        if from > 0 && !used[from - 1] && ["at", "on", "from"].contains(&low[from - 1].as_str()) { used[from - 1] = true; }
    }
    let tok = |used: &[bool], i: usize| -> Option<String> { if i < n && !used[i] { Some(low[i].clone()) } else { None } };

    let mut i = 0;
    while i < n {
        let Some(t) = tok(&used, i) else { i += 1; continue };
        // alarm / reminder, optionally "alarm 10 min before", "remind me 15 min before"
        if t == "alarm" || t == "reminder" || (t == "remind" && tok(&used, i + 1).as_deref() == Some("me")) {
            let mut j = i + if t == "remind" { 2 } else { 1 };
            let mut before = 0;
            if let Some((m, len)) = duration_at(j, &low, &used) { if tok(&used, j + len).as_deref() == Some("before") { before = m; j += len + 1; } }
            alarm = Some(before); take(&mut used, &low, i, j - 1);
            if i > 0 && !used[i - 1] && matches!(low[i - 1].as_str(), "with" | "set") { used[i - 1] = true; }
            i = j; continue;
        }
        // "the day after tomorrow", "day after tomorrow", "next to next day" → in 2 days; "next day" → tomorrow
        let at = |k: usize| tok(&used, k);
        if t == "the" && at(i + 1).as_deref() == Some("day") && at(i + 2).as_deref() == Some("after") && is_tmrw(at(i + 3)) { date = Some(dates::add(2, r)); take(&mut used, &low, i, i + 3); i += 4; continue; }
        if t == "day" && at(i + 1).as_deref() == Some("after") && is_tmrw(at(i + 2)) { date = Some(dates::add(2, r)); take(&mut used, &low, i, i + 2); i += 3; continue; }
        if t == "next" && at(i + 1).as_deref() == Some("to") && at(i + 2).as_deref() == Some("next") && at(i + 3).as_deref() == Some("day") { date = Some(dates::add(2, r)); take(&mut used, &low, i, i + 3); i += 4; continue; }
        if t == "overmorrow" { date = Some(dates::add(2, r)); take(&mut used, &low, i, i); i += 1; continue; }
        if t == "next" && at(i + 1).as_deref() == Some("day") { date = Some(dates::add(1, r)); take(&mut used, &low, i, i + 1); i += 2; continue; }
        if t == "for" || t == "next" {
            if let Some((d, len)) = span_at(i + 1, &low, &used, true) { span = d; take(&mut used, &low, i, i + len); i += len + 1; continue; }
        }
        if let Some((d, len)) = span_at(i, &low, &used, false) { span = d; take(&mut used, &low, i, i + len - 1); i += len; continue; }
        // time ranges: "2pm to 3:30pm", "1:30 to 2:30"
        if let Some((a, b, len)) = range_at(i, &low, &used) { time = Some(a); duration = Some(b - a); take(&mut used, &low, i, i + len - 1); i += len; continue; }
        if t == "for" {
            if let Some((m, len)) = duration_at(i + 1, &low, &used) { duration = Some(m); take(&mut used, &low, i, i + len); i += len + 1; continue; }
        }
        if t == "every" {
            let mut j = i + 1;
            let mut days: Vec<u32> = vec![];
            while let Some(x) = tok(&used, j) {
                if let Some(wd) = weekday_of(&x) { days.push(wd) }
                else if x == "day" { days = (1..=7).collect() }
                else if x == "weekday" || x == "weekdays" { days.extend(1..=5) }
                else if x == "weekend" || x == "weekends" { days.extend([6, 7]) }
                else if x != "and" { break }
                j += 1;
            }
            if !days.is_empty() { days.sort(); days.dedup(); repeat = days; take(&mut used, &low, i, j - 1); i = j; continue; }
        }
        match t.as_str() {
            "daily" => { repeat = (1..=7).collect(); take(&mut used, &low, i, i); i += 1; continue; }
            "weekdays" => { repeat = (1..=5).collect(); take(&mut used, &low, i, i); i += 1; continue; }
            "weekends" => { repeat = vec![6, 7]; take(&mut used, &low, i, i); i += 1; continue; }
            _ => {}
        }
        if let Some((m, len)) = time_at(i, &low, &used) { time = Some(m); take(&mut used, &low, i, i + len - 1); i += len; continue; }
        match t.as_str() {
            "today" => { date = Some(r.into()); take(&mut used, &low, i, i); i += 1; continue; }
            "tonight" => { date = Some(r.into()); tonight = true; take(&mut used, &low, i, i); i += 1; continue; }
            "tomorrow" | "tmrw" | "tmr" => { date = Some(dates::add(1, r)); take(&mut used, &low, i, i); i += 1; continue; }
            _ => {}
        }
        if t == "next" {
            if let Some(wd) = tok(&used, i + 1).and_then(|x| weekday_of(&x)) { date = Some(next_weekday(wd, r, false)); take(&mut used, &low, i, i + 1); i += 2; continue; }
        }
        if let Some(wd) = weekday_of(&t) { date = Some(next_weekday(wd, r, true)); take(&mut used, &low, i, i); i += 1; continue; }
        if let Some(mo) = month_of(&t) {
            if let Some(d) = tok(&used, i + 1).and_then(|x| day_number(&x)) { date = Some(month_day(mo, d, r)); take(&mut used, &low, i, i + 1); i += 2; continue; }
            if i > 0 { if let Some(d) = tok(&used, i - 1).and_then(|x| day_number(&x)) { date = Some(month_day(mo, d, r)); take(&mut used, &low, i - 1, i); i += 1; continue; } }
        }
        i += 1;
    }

    if tonight && time.is_none() { time = Some(19 * 60); }
    if date.is_none() && time.is_none() && repeat.is_empty() && span == 0 && alarm.is_none() {
        return Some(Parsed { kind: Kind::List, title: capitalized(&input.split_whitespace().collect::<Vec<_>>().join(" ")), date: None, time: None, duration: None, repeat_days: vec![], end_date: None, alarm: None });
    }
    let title = capitalized(&raw.iter().enumerate().filter(|(i, _)| !used[*i]).map(|(_, s)| *s).collect::<Vec<_>>().join(" "));
    Some(Parsed {
        kind: Kind::Item, title: if title.is_empty() { "Untitled".into() } else { title },
        alarm,
        end_date: (span > 1).then(|| dates::add(span - 1, date.as_deref().unwrap_or(default_date.unwrap_or(r)))),
        date: Some(date.unwrap_or_else(|| default_date.unwrap_or(r).to_string())), time, duration, repeat_days: repeat,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    #[test]
    fn shared_vectors() {
        let v: Value = serde_json::from_str(include_str!("../../shared/nlp-cases.json")).unwrap();
        let r = v["ref"].as_str().unwrap();
        let cases = v["cases"].as_array().unwrap();
        assert!(cases.len() > 20);
        for c in cases {
            let input = c["input"].as_str().unwrap();
            let p = parse(input, r, c.get("defaultDate").and_then(|d| d.as_str()));
            let e = &c["expect"];
            if e.is_null() { assert!(p.is_none(), "{input}"); continue; }
            let p = p.unwrap_or_else(|| panic!("none for {input}"));
            assert_eq!(e["kind"].as_str().unwrap(), if p.kind == Kind::Item { "item" } else { "list" }, "{input}");
            assert_eq!(e["title"].as_str().unwrap(), p.title, "{input}");
            assert_eq!(e["date"].as_str().map(String::from), p.date, "{input}");
            assert_eq!(e["time"].as_i64().map(|x| x as i32), p.time, "{input}");
            assert_eq!(e["duration"].as_i64().map(|x| x as i32), p.duration, "{input}");
            assert_eq!(e.get("alarm").and_then(|x| x.as_i64()).map(|x| x as i32), p.alarm, "{input}");
            assert_eq!(e.get("endDate").and_then(|x| x.as_str()).map(String::from), p.end_date, "{input}");
            assert_eq!(e["repeatDays"].as_array().unwrap().iter().map(|x| x.as_u64().unwrap() as u32).collect::<Vec<_>>(), p.repeat_days, "{input}");
        }
    }
}
