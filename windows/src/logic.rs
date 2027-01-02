//! Read-only queries over the document (shared by the main window and the desktop widgets).
use crate::dates;
use crate::model::*;
use std::collections::BTreeMap;

impl PlanItem {
    pub fn occurs(&self, k: &str) -> bool {
        if self.deleted { return false; }
        let Some(start) = &self.date else { return false };
        if let Some(end) = &self.end_date { if k > end.as_str() { return false; } }
        if self.repeat_days.is_empty() { return if self.end_date.is_some() { k >= start.as_str() } else { start == k }; }
        k >= start.as_str() && self.repeat_days.contains(&dates::weekday(k))
    }
    pub fn is_done(&self, k: &str) -> bool { self.done_dates.iter().any(|d| d == k) }
    /// A one-off item that lasts more than one day: drawn as one block across its days.
    pub fn is_multi_day(&self) -> bool {
        self.repeat_days.is_empty() && matches!((&self.date, &self.end_date), (Some(a), Some(b)) if b > a)
    }
    /// "Dec 28 → Dec 30" for multi-day items, "until Jan 5" for repeats that stop; empty otherwise.
    pub fn span_label(&self) -> String {
        let (Some(s), Some(e)) = (&self.date, &self.end_date) else { return String::new() };
        if s == e { return String::new(); }
        let f = |k: &str| dates::date(k).map(|d| d.format("%b %-d").to_string()).unwrap_or_else(|| k.to_string());
        if self.repeat_days.is_empty() { format!("{} → {}", f(s), f(e)) } else { format!("until {}", f(e)) }
    }
}

impl Habit {
    pub fn is_due(&self, k: &str) -> bool { !self.deleted && self.days.contains(&dates::weekday(k)) }
    pub fn done_on(&self, k: &str) -> bool { self.done_dates.iter().any(|d| d == k) }
    pub fn streak(&self, today: &str) -> i32 {
        let done: std::collections::HashSet<&str> = self.done_dates.iter().map(|s| s.as_str()).collect();
        let mut k = if done.contains(today) { today.to_string() } else { dates::add(-1, today) };
        let mut n = 0;
        for _ in 0..1000 {
            if self.is_due(&k) { if !done.contains(k.as_str()) { break; } n += 1; }
            k = dates::add(-1, &k);
        }
        n
    }
}

pub const LIFE_AREAS: [&str; 8] = ["Body", "Mind", "Work", "Money", "Love", "Family", "Fun", "Growth"];

impl PlannerData {
    pub fn day(&self, k: &str) -> DayLog { self.days.iter().find(|d| d.id == k).cloned().unwrap_or_else(|| DayLog::new(k)) }
    pub fn items_on(&self, k: &str) -> Vec<PlanItem> {
        let mut v: Vec<PlanItem> = self.items.iter().filter(|i| i.occurs(k)).cloned().collect();
        v.sort_by(|a, b| (a.time.is_some(), a.time.unwrap_or(0), &a.title).cmp(&(b.time.is_some(), b.time.unwrap_or(0), &b.title)));
        v
    }
    /// Live habits in the user's order (`order`, else list position).
    pub fn live_habits(&self) -> Vec<&Habit> {
        let mut v: Vec<(usize, &Habit)> = self.habits.iter().enumerate().filter(|(_, h)| !h.deleted).collect();
        v.sort_by(|a, b| a.1.order.unwrap_or(a.0 as f64).total_cmp(&b.1.order.unwrap_or(b.0 as f64)).then(a.0.cmp(&b.0)));
        v.into_iter().map(|(_, h)| h).collect()
    }
    /// Alarms due after `now` within `days` days: each item occurrence with an alarm, not done, ringing at its start minus
    /// `alarm` minutes (items without a time ring at 9:00). Sorted by when they ring.
    pub fn upcoming_alarms(&self, now: chrono::NaiveDateTime, days: i64) -> Vec<(PlanItem, String, chrono::NaiveDateTime)> {
        let today = now.date();
        let mut out = vec![];
        for n in -1..=days {   // -1: an alarm set well before a start just after midnight rings the evening before
            let day = today + chrono::Duration::days(n);
            let k = day.format("%Y-%m-%d").to_string();
            for it in self.items_on(&k) {
                let Some(before) = it.alarm else { continue };
                if it.is_done(&k) { continue; }
                let at = day.and_hms_opt(0, 0, 0).unwrap() + chrono::Duration::minutes((it.time.unwrap_or(9 * 60) - before) as i64);
                if at > now { out.push((it, k.clone(), at)); }
            }
        }
        out.sort_by_key(|a| a.2);
        out
    }

    /// Habit graph shade for a day, GitHub style: 0 = nothing done … 4 = every habit due that day done.
    pub fn habit_level(&self, k: &str) -> usize {
        let hs: Vec<&Habit> = self.habits.iter().filter(|h| !h.deleted).collect();   // no sort needed (called per graph square)
        let done = hs.iter().filter(|h| h.done_on(k)).count();
        if done == 0 { return 0; }
        let due = done.max(hs.iter().filter(|h| h.is_due(k)).count());
        ((done as f64 / due as f64 * 4.0).ceil() as usize).min(4)
    }
    pub fn live_trackers(&self) -> Vec<&Tracker> { self.trackers.iter().filter(|t| !t.deleted).collect() }
    pub fn score(&self, k: &str) -> (usize, usize) {
        let its = self.items_on(k);
        let day = self.day(k);
        let top: Vec<_> = day.top3.iter().filter(|s| !s.text.trim().is_empty()).collect();
        let hs: Vec<_> = self.live_habits().into_iter().filter(|h| h.is_due(k)).collect();
        let done = its.iter().filter(|i| i.is_done(k)).count() + top.iter().filter(|s| s.done).count() + hs.iter().filter(|h| h.done_on(k)).count();
        (done, its.len() + top.len() + hs.len())
    }
    pub fn score_fraction(&self, k: &str) -> f32 { let (d, t) = self.score(k); if t == 0 { 0.0 } else { d as f32 / t as f32 } }
    pub fn day_status(&self, k: &str) -> String {
        let its = self.items_on(k);
        if its.is_empty() { return "Nothing planned yet.".into(); }
        let open = its.iter().filter(|i| !i.is_done(k)).count();
        if open == 0 { "All done for today. Nice.".into() } else { format!("{open} still open today.") }
    }
    pub fn next_up(&self, k: &str, after: i32) -> Option<PlanItem> {
        self.items_on(k).into_iter().find(|i| !i.is_done(k) && i.time.unwrap_or(-1) >= after)
    }
    pub fn plan_year(&self) -> i32 {
        use chrono::Datelike;
        self.prefs.plan_year.unwrap_or_else(|| { let n = chrono::Local::now(); n.year() + if n.month() == 12 { 1 } else { 0 } })
    }
    pub fn year_plan(&self, y: i32) -> YearPlan {
        self.years.iter().find(|p| p.id == y.to_string()).cloned().unwrap_or(YearPlan { id: y.to_string(), ..Default::default() })
    }
    pub fn sleep_average(&self, k: &str) -> Option<f64> {
        let v: Vec<f64> = (0..7).filter_map(|i| self.day(&dates::add(-i, k)).sleep).collect();
        if v.is_empty() { None } else { Some(v.iter().sum::<f64>() / v.len() as f64) }
    }
}

// ---------- Week calendar (SPEC "Week calendar") ----------

impl PlanItem {
    /// Minutes covered on its date; None for all-day items.
    pub fn span(&self) -> Option<(i32, i32)> { self.time.map(|t| (t, t + self.duration.unwrap_or(45))) }

    /// The item after dragging its occurrence on `day` to `target` at `minutes` (snapped to 15, kept inside the day).
    pub fn moved(&self, day: &str, target: &str, minutes: i32) -> PlanItem {
        let mut n = self.clone();
        let length = self.duration.unwrap_or(45);
        let snapped = ((minutes as f64) / 15.0).round() as i32 * 15;
        n.time = Some(snapped.clamp(0, (24 * 60 - length).max(0)));
        if self.repeat_days.is_empty() {
            // a multi-day item moves as a whole: every date in its span shifts by the same number of days
            let delta = dates::days_between(day, target);
            n.date = Some(self.date.as_deref().map(|d| dates::add(delta, d)).unwrap_or_else(|| target.to_string()));
            n.end_date = self.end_date.as_deref().map(|d| dates::add(delta, d));
            for d in n.done_dates.iter_mut() { if d == day { *d = target.to_string(); } }
        } else if target != day {
            let (old, new) = (dates::weekday(day), dates::weekday(target));
            let mut days: Vec<u32> = self.repeat_days.iter().copied().filter(|d| *d != old).collect();
            if !days.contains(&new) { days.push(new); }
            days.sort();
            n.repeat_days = days;
            if let Some(start) = &self.date { if target < start.as_str() { n.date = Some(target.to_string()); } }
        }
        n.updated_at = now_ms();
        n
    }
}

impl PlannerData {
    /// Ids of timed events on `k` that overlap another timed event that day.
    pub fn collisions(&self, k: &str) -> std::collections::HashSet<String> {
        let timed: Vec<(String, (i32, i32))> = self.items_on(k).into_iter().filter_map(|it| it.span().map(|s| (it.id.clone(), s))).collect();
        let mut out = std::collections::HashSet::new();
        for i in 0..timed.len() { for j in i + 1..timed.len() {
            let (a, b) = (timed[i].1, timed[j].1);
            if a.0 < b.1 && b.0 < a.1 { out.insert(timed[i].0.clone()); out.insert(timed[j].0.clone()); }
        } }
        out
    }
    /// Any collision in the Mon–Sun week containing `k` (drives the ▲ on the Week tab).
    pub fn has_collision_in_week(&self, k: &str) -> bool {
        let start = dates::week_start(k);
        (0..7).any(|i| !self.collisions(&dates::add(i, &start)).is_empty())
    }
}

/// Fixed layout (SPEC): dropping `id` on `target` exchanges their places.
pub fn swap_card(order: &[String], id: &str, target: &str) -> Vec<String> {
    let mut o = order.to_vec();
    if let (Some(a), Some(b)) = (o.iter().position(|x| x == id), o.iter().position(|x| x == target)) { o.swap(a, b); }
    o
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot { pub x: f64, pub y: f64, pub w: f64, pub h: f64 }

pub fn span_width(span: usize, w: f64, cols: usize, gap: f64) -> f64 {
    let col = (w - gap * (cols as f64 - 1.0)) / cols as f64;
    let s = span.clamp(1, cols) as f64;
    col * s + gap * (s - 1.0)
}

/// Floating layout (SPEC): stored spots, `first` placed first, the rest by y then x; each pushed down until nothing overlaps.
/// Cards without a spot take the highest free column slot. `items` are (id, span, height).
pub fn float_layout(items: &[(String, usize, f64)], stored: &BTreeMap<String, CardPos>, w: f64, cols: usize, gap: f64, first: Option<&str>) -> BTreeMap<String, Spot> {
    let mut placed: BTreeMap<String, Spot> = BTreeMap::new();
    let m = gap - 0.5; // closer than the gap counts as overlapping
    let settle = |placed: &BTreeMap<String, Spot>, mut r: Spot| {
        while let Some(hit) = placed.values().find(|o| !(r.x + r.w + m <= o.x || o.x + o.w + m <= r.x || r.y + r.h + m <= o.y || o.y + o.h + m <= r.y)) {
            r.y = hit.y + hit.h + gap;
        }
        r
    };
    let mut positioned: Vec<&(String, usize, f64)> = items.iter().filter(|i| stored.contains_key(&i.0)).collect();
    positioned.sort_by(|a, b| {
        let (pa, pb) = (stored[&a.0], stored[&b.0]);
        (Some(b.0.as_str()) == first).cmp(&(Some(a.0.as_str()) == first))
            .then(pa.y.total_cmp(&pb.y)).then(pa.x.total_cmp(&pb.x))
    });
    for (id, span, h) in positioned {
        let sw = span_width(*span, w, cols, gap);
        let p = stored[id];
        let r = settle(&placed, Spot { x: (p.x * w).clamp(0.0, (w - sw).max(0.0)), y: p.y.max(0.0), w: sw, h: *h });
        placed.insert(id.clone(), r);
    }
    let col = (w - gap * (cols as f64 - 1.0)) / cols as f64;
    for (id, span, h) in items.iter().filter(|i| !stored.contains_key(&i.0)) {
        let span = (*span).clamp(1, cols);
        let sw = span_width(span, w, cols, gap);
        let mut best: Option<Spot> = None;
        for c in 0..=(cols - span) {
            let r = settle(&placed, Spot { x: c as f64 * (col + gap), y: 0.0, w: sw, h: *h });
            if best.is_none_or(|b| r.y < b.y) { best = Some(r); }
        }
        placed.insert(id.clone(), best.unwrap());
    }
    placed
}

/// Reading order (top to bottom, then left to right).
pub fn reading_order(spots: &BTreeMap<String, Spot>) -> Vec<String> {
    let mut v: Vec<(&String, &Spot)> = spots.iter().collect();
    v.sort_by(|a, b| a.1.y.total_cmp(&b.1.y).then(a.1.x.total_cmp(&b.1.x)));
    v.into_iter().map(|(k, _)| k.clone()).collect()
}

/// Everything recorded on one day (Today's Day record) and a year in numbers (Year tab).
pub struct DayRecord { pub added_items: Vec<String>, pub added_list: Vec<String>, pub added_notes: Vec<String>, pub done: Vec<String>, pub log: DayLog }
#[derive(Default, Debug, PartialEq)]
pub struct YearStats { pub active_days: i32, pub avg_score: f64, pub habit_checks: usize, pub items_done: usize, pub water: i32, pub pages: i32, pub move_min: i32, pub lines: usize, pub avg_sleep: Option<f64>, pub goals_done: usize, pub goals: usize }
impl PlannerData {
    pub fn record(&self, k: &str) -> DayRecord {
        let on = |ms: Option<i64>| ms.and_then(chrono::DateTime::from_timestamp_millis).map(|d| d.with_timezone(&chrono::Local).date_naive().to_string() == k).unwrap_or(false);
        let mut done: Vec<String> = self.items_on(k).into_iter().filter(|i| i.is_done(k)).map(|i| i.title.clone()).collect();
        done.extend(self.habits.iter().filter(|h| !h.deleted && h.done_dates.iter().any(|d| d == k)).map(|h| format!("{} (habit)", h.name)));
        DayRecord {
            added_items: self.items.iter().filter(|i| !i.deleted && on(i.created_at)).map(|i| i.title.clone()).collect(),
            added_list: self.list.iter().filter(|i| !i.deleted && on(Some(i.created_at))).map(|i| i.title.clone()).collect(),
            added_notes: self.notes.iter().filter(|n| !n.deleted && on(Some(n.created_at))).map(|n| if n.title.is_empty() { "Untitled note".into() } else { n.title.clone() }).collect(),
            done, log: self.day(k),
        }
    }
    pub fn year_stats(&self, y: i32, today: &str) -> YearStats {
        let p = format!("{y}-");
        let ds: Vec<&DayLog> = self.days.iter().filter(|d| d.id.starts_with(&p) && d.id.as_str() <= today).collect();
        let sl: Vec<f64> = ds.iter().filter_map(|d| d.sleep).collect();
        let gs: Vec<&Goal> = self.goals.iter().filter(|g| !g.deleted && g.year == y).collect();
        let mut s = YearStats {
            habit_checks: self.habits.iter().filter(|h| !h.deleted).map(|h| h.done_dates.iter().filter(|d| d.starts_with(&p)).count()).sum(),
            items_done: self.items.iter().map(|i| i.done_dates.iter().filter(|d| d.starts_with(&p)).count()).sum(),
            water: ds.iter().map(|d| d.water).sum(), pages: ds.iter().map(|d| d.pages).sum(), move_min: ds.iter().map(|d| d.move_.iter().sum::<i32>()).sum(),
            lines: ds.iter().filter(|d| !d.line.trim().is_empty()).count(),
            avg_sleep: if sl.is_empty() { None } else { Some(sl.iter().sum::<f64>() / sl.len() as f64) },
            goals: gs.len(), goals_done: gs.iter().filter(|g| !g.steps.is_empty() && g.steps.iter().all(|s| s.done)).count(), ..Default::default()
        };
        let (mut k, mut total) = (format!("{y}-01-01"), 0.0f64);
        while k.starts_with(&p) && k.as_str() <= today { let f = self.score_fraction(&k) as f64; if f > 0.0 { s.active_days += 1; total += f; } k = dates::add(1, &k); }
        s.avg_score = if s.active_days > 0 { total / s.active_days as f64 } else { 0.0 };
        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn calendar_move_and_collisions() {
        // 2026-12-14 is a Monday.
        let one = PlanItem { id: "a".into(), title: "Dentist".into(), date: Some("2026-12-14".into()), time: Some(600), duration: Some(60), done_dates: vec!["2026-12-14".into()], ..Default::default() };
        let m = one.moved("2026-12-14", "2026-12-16", 847);
        assert_eq!((m.date.as_deref(), m.time, m.done_dates.clone()), (Some("2026-12-16"), Some(840), vec!["2026-12-16".to_string()]));
        assert_eq!(one.moved("2026-12-14", "2026-12-14", 1430).time, Some(1380));
        assert_eq!(one.moved("2026-12-14", "2026-12-14", -50).time, Some(0));
        let gym = PlanItem { id: "g".into(), title: "Gym".into(), date: Some("2026-12-14".into()), time: Some(420), repeat_days: vec![1, 3, 5], ..Default::default() };
        let g = gym.moved("2026-12-16", "2026-12-17", 480);
        assert_eq!((g.repeat_days.clone(), g.time, g.date.as_deref()), (vec![1, 4, 5], Some(480), Some("2026-12-14")));
        assert_eq!(gym.moved("2026-12-14", "2026-12-11", 420).date.as_deref(), Some("2026-12-11"));
        assert_eq!(gym.moved("2026-12-14", "2026-12-16", 420).repeat_days, vec![3, 5]);

        let item = |id: &str, time: Option<i32>, dur: Option<i32>| PlanItem { id: id.into(), title: id.into(), date: Some("2026-12-15".into()), time, duration: dur, ..Default::default() };
        let mut d = PlannerData { items: vec![item("x", Some(600), Some(60)), item("y", Some(630), None), item("z", Some(660), Some(30)), item("w", None, None)], ..Default::default() };
        let mut c: Vec<String> = d.collisions("2026-12-15").into_iter().collect(); c.sort();
        assert_eq!(c, ["x", "y", "z"]);
        d.items[1].time = Some(900);
        assert!(d.collisions("2026-12-15").is_empty());
        assert!(!d.has_collision_in_week("2026-12-17"));
        d.items[1].time = Some(610);
        assert!(d.has_collision_in_week("2026-12-20"));
        assert!(!d.has_collision_in_week("2026-12-21"));
    }

    #[test]
    fn card_swap() {
        let o: Vec<String> = ["a", "b", "c", "d"].iter().map(|s| s.to_string()).collect();
        assert_eq!(swap_card(&o, "a", "c"), ["c", "b", "a", "d"]);
        assert_eq!(swap_card(&o, "x", "b"), o);
    }
    #[test]
    fn floating_never_overlaps() {
        let items = vec![("a".to_string(), 1, 100.0), ("b".to_string(), 1, 80.0), ("c".to_string(), 2, 50.0)];
        let auto = float_layout(&items, &BTreeMap::new(), 210.0, 2, 10.0, None);
        assert_eq!(auto["a"], Spot { x: 0.0, y: 0.0, w: 100.0, h: 100.0 });
        assert_eq!(auto["b"], Spot { x: 110.0, y: 0.0, w: 100.0, h: 80.0 });
        assert_eq!(auto["c"], Spot { x: 0.0, y: 110.0, w: 210.0, h: 50.0 });
        let mut stored: BTreeMap<String, CardPos> = auto.iter().map(|(k, s)| (k.clone(), CardPos { x: s.x / 210.0, y: s.y })).collect();
        stored.insert("b".into(), CardPos { x: 0.0, y: 20.0 });
        let r = float_layout(&items, &stored, 210.0, 2, 10.0, Some("b"));
        assert_eq!((r["b"].x, r["b"].y), (0.0, 20.0));
        assert_eq!(r["a"].y, 110.0);
        let v: Vec<Spot> = r.values().cloned().collect();
        for i in 0..v.len() { for j in i + 1..v.len() {
            let (p, q) = (v[i], v[j]);
            assert!(p.x + p.w <= q.x || q.x + q.w <= p.x || p.y + p.h <= q.y || q.y + q.h <= p.y, "{p:?} {q:?}");
        } }
        let edge = float_layout(&items[..1], &BTreeMap::from([("a".to_string(), CardPos { x: 0.95, y: 0.0 })]), 210.0, 2, 10.0, None);
        assert_eq!(edge["a"].x + edge["a"].w, 210.0);
        assert_eq!(reading_order(&r), ["b", "a", "c"]);
    }
    #[test]
    fn occurrences_score_streak() {
        let d = PlannerData { items: vec![
            PlanItem { id: "a".into(), title: "Gym".into(), date: Some("2026-12-14".into()), time: Some(420), repeat_days: vec![1, 3, 5], ..Default::default() },
            PlanItem { id: "b".into(), title: "Dentist".into(), date: Some("2026-12-16".into()), time: Some(960), done_dates: vec!["2026-12-16".into()], ..Default::default() },
            PlanItem { id: "c".into(), title: "Gone".into(), date: Some("2026-12-16".into()), deleted: true, ..Default::default() },
        ], ..Default::default() };
        assert_eq!(d.items_on("2026-12-16").iter().map(|i| i.title.as_str()).collect::<Vec<_>>(), ["Gym", "Dentist"]);
        assert_eq!(d.score("2026-12-16"), (1, 2));
        assert_eq!(d.next_up("2026-12-16", 0).unwrap().title, "Gym");
        let h = Habit { name: "Read".into(), days: vec![1, 2, 3, 4, 5], done_dates: vec!["2026-12-11".into(), "2026-12-14".into(), "2026-12-15".into()], ..Default::default() };
        assert_eq!(h.streak("2026-12-15"), 3);
        assert_eq!(h.streak("2026-12-16"), 3);
    }

    #[test]
    fn multi_day_items_and_year_numbers() {
        use crate::model::*;
        let trip = PlanItem { date: Some("2026-12-28".into()), end_date: Some("2026-12-30".into()), ..Default::default() };
        assert_eq!(["2026-12-27", "2026-12-28", "2026-12-30", "2026-12-31"].map(|k| trip.occurs(k)), [false, true, true, false]);
        let gym = PlanItem { date: Some("2026-12-01".into()), end_date: Some("2026-12-31".into()), repeat_days: vec![1], ..Default::default() };
        assert!(gym.occurs("2026-12-28") && !gym.occurs("2027-01-04"));
        let m = trip.moved("2026-12-29", "2027-01-01", 600);
        assert_eq!((m.date.as_deref(), m.end_date.as_deref()), (Some("2026-12-31"), Some("2027-01-02")));
        let mut d = PlannerData::default();
        let mut a = DayLog::new("2025-03-01"); a.water = 8; a.sleep = Some(7.0); a.pages = 20;
        let mut b = DayLog::new("2025-03-02"); b.water = 4; b.sleep = Some(8.0);
        d.days = vec![a, b];
        d.habits = vec![Habit { name: "Run".into(), done_dates: vec!["2025-03-01".into(), "2025-03-02".into(), "2026-01-01".into()], ..Default::default() }];
        let s = d.year_stats(2025, "2026-12-28");
        assert_eq!((s.water, s.pages, s.habit_checks, s.avg_sleep), (12, 20, 2, Some(7.5)));
    }

    #[test]
    fn alarms_ring_before_the_start_and_skip_done_days() {
        let mut d = PlannerData::default();
        let mk = |t: &str, time: Option<i32>, alarm: Option<i32>| PlanItem { title: t.into(), date: Some("2026-12-15".into()), time, alarm, ..Default::default() };
        d.items = vec![mk("Dentist", Some(16 * 60), Some(10)), mk("Pills", None, Some(0)), mk("No alarm", Some(600), None)];
        let now = chrono::NaiveDate::from_ymd_opt(2026, 12, 15).unwrap().and_hms_opt(8, 0, 0).unwrap();
        let a = d.upcoming_alarms(now, 1);
        assert_eq!(a.iter().map(|x| (x.0.title.as_str(), x.2.format("%H:%M").to_string())).collect::<Vec<_>>(), vec![("Pills", "09:00".into()), ("Dentist", "15:50".into())]);
        d.items[0].done_dates = vec!["2026-12-15".into()];
        assert_eq!(d.upcoming_alarms(now, 1).len(), 1, "done that day: no alarm");
    }
}
