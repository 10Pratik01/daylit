//! Read-only queries over the document (shared by the main window and the desktop widgets).
use crate::dates;
use crate::model::*;
use std::collections::BTreeMap;

impl PlanItem {
    pub fn occurs(&self, k: &str) -> bool {
        if self.deleted { return false; }
        let Some(start) = &self.date else { return false };
        if self.repeat_days.is_empty() { return start == k; }
        k >= start.as_str() && self.repeat_days.contains(&dates::weekday(k))
    }
    pub fn is_done(&self, k: &str) -> bool { self.done_dates.iter().any(|d| d == k) }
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
    pub fn live_habits(&self) -> Vec<&Habit> { self.habits.iter().filter(|h| !h.deleted).collect() }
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
            n.date = Some(target.to_string());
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
}
