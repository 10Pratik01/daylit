//! Data document — mirrors shared/SPEC.md. Every field has a default so partial JSON decodes.
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

pub fn now_ms() -> i64 { chrono::Utc::now().timestamp_millis() }
pub fn new_id() -> String { uuid::Uuid::new_v4().to_string() }

pub trait Record { fn id(&self) -> &str; fn updated_at(&self) -> i64; fn touch(&mut self); }

macro_rules! record {
    ($t:ty) => {
        impl Record for $t { fn id(&self) -> &str { &self.id } fn updated_at(&self) -> i64 { self.updated_at } fn touch(&mut self) { self.updated_at = now_ms(); } }
    };
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct Profile { pub name: String, pub updated_at: i64 }

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct ThemeColors { pub bg: String, pub surface: String, pub text: String, pub accent: String }
impl Default for ThemeColors {
    fn default() -> Self { Self { bg: "#0B0B0C".into(), surface: "#1A1A1C".into(), text: "#F5F2EE".into(), accent: "#FF5A1F".into() } }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Prefs {
    pub theme_id: String,
    #[serde(skip_serializing_if = "Option::is_none")] pub custom: Option<ThemeColors>,
    pub glass: f64, pub corner: f64,
    pub water_goal: i32, pub sleep_goal: f64, pub move_goal: i32, pub reading_goal: i32, pub book: String,
    pub card_order: Vec<String>, pub hidden_cards: Vec<String>,
    /// "fixed" (auto-arranged by card_order) or "floating" (card_positions).
    pub layout_mode: String, pub card_positions: BTreeMap<String, CardPos>,
    #[serde(skip_serializing_if = "Option::is_none")] pub plan_year: Option<i32>,
    pub updated_at: i64,
}
impl Default for Prefs {
    fn default() -> Self {
        Self { theme_id: "ember".into(), custom: None, glass: 0.06, corner: 22.0, water_goal: 8, sleep_goal: 8.0, move_goal: 30,
               reading_goal: 20, book: String::new(), card_order: vec![], hidden_cards: vec![],
               layout_mode: "fixed".into(), card_positions: BTreeMap::new(), plan_year: None, updated_at: 0 }
    }
}
impl Prefs {
    /// Default layout: fixed, default order, nothing hidden, no floating spots.
    pub fn reset_layout(&mut self) { self.layout_mode = "fixed".into(); self.card_order.clear(); self.hidden_cards.clear(); self.card_positions.clear(); }
}

/// Floating card spot: x as a fraction of the Today width, y in points from the top.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Default)]
#[serde(default)]
pub struct CardPos { pub x: f64, pub y: f64 }

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct PlanItem {
    pub id: String, pub title: String,
    #[serde(skip_serializing_if = "Option::is_none")] pub date: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")] pub time: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")] pub duration: Option<i32>,
    pub repeat_days: Vec<u32>, pub done_dates: Vec<String>, pub updated_at: i64, pub deleted: bool,
    /// Last day (inclusive) for a multi-day item, or the day a repeat stops. None = single day / repeats forever.
    #[serde(skip_serializing_if = "Option::is_none")] pub end_date: Option<String>,
    /// When it was added (ms), for Today's Day record.
    #[serde(skip_serializing_if = "Option::is_none")] pub created_at: Option<i64>,
    /// minutes before the start to ring (v1.3); None = no alarm. No time → rings at 9:00
    #[serde(skip_serializing_if = "Option::is_none")] pub alarm: Option<i32>,
}
impl Default for PlanItem {
    fn default() -> Self { Self { id: new_id(), title: String::new(), date: None, time: None, duration: None, repeat_days: vec![], done_dates: vec![], updated_at: now_ms(), deleted: false, end_date: None, created_at: None, alarm: None } }
}
record!(PlanItem);

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct ListItem { pub id: String, pub title: String, pub done: bool, pub created_at: i64, pub updated_at: i64, pub deleted: bool }
impl Default for ListItem {
    fn default() -> Self { let t = now_ms(); Self { id: new_id(), title: String::new(), done: false, created_at: t, updated_at: t, deleted: false } }
}
record!(ListItem);

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(default)]
pub struct Top3Slot { pub text: String, pub done: bool }

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct DayLog {
    pub id: String, pub water: i32,
    #[serde(skip_serializing_if = "Option::is_none")] pub sleep: Option<f64>,
    #[serde(rename = "move")] pub move_: Vec<i32>,
    pub pages: i32,
    #[serde(skip_serializing_if = "Option::is_none")] pub mood: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")] pub energy: Option<i32>,
    pub line: String, pub top3: Vec<Top3Slot>, pub updated_at: i64,
}
impl Default for DayLog {
    fn default() -> Self { Self { id: String::new(), water: 0, sleep: None, move_: vec![], pages: 0, mood: None, energy: None, line: String::new(), top3: vec![Top3Slot::default(); 3], updated_at: 0 } }
}
impl DayLog { pub fn new(id: &str) -> Self { Self { id: id.into(), ..Default::default() } } }
record!(DayLog);

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Habit {
    pub id: String, pub name: String, pub days: Vec<u32>, pub done_dates: Vec<String>, pub updated_at: i64, pub deleted: bool,
    /// rank in the habit list (v1.2); None sorts by list position
    #[serde(skip_serializing_if = "Option::is_none")] pub order: Option<f64>,
}
impl Default for Habit {
    fn default() -> Self { Self { id: new_id(), name: String::new(), days: (1..=7).collect(), done_dates: vec![], updated_at: now_ms(), deleted: false, order: None } }
}
record!(Habit);

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Streak { pub id: String, pub name: String, pub start: String, pub updated_at: i64, pub deleted: bool }
impl Default for Streak {
    fn default() -> Self { Self { id: new_id(), name: String::new(), start: crate::dates::today(), updated_at: now_ms(), deleted: false } }
}
record!(Streak);

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct GoalStep { pub id: String, pub title: String, pub done: bool }
impl Default for GoalStep { fn default() -> Self { Self { id: new_id(), title: String::new(), done: false } } }

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Goal { pub id: String, pub year: i32, pub title: String, pub steps: Vec<GoalStep>, pub updated_at: i64, pub deleted: bool }
impl Default for Goal {
    fn default() -> Self { Self { id: new_id(), year: 2027, title: String::new(), steps: vec![], updated_at: now_ms(), deleted: false } }
}
record!(Goal);

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct YearPlan { pub id: String, pub word: String, pub tagline: String, pub ratings: BTreeMap<String, i32>, pub updated_at: i64 }
record!(YearPlan);

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Note { pub id: String, pub title: String, pub body: String, pub pinned: bool, pub created_at: i64, pub updated_at: i64, pub deleted: bool }
impl Default for Note {
    fn default() -> Self { let t = now_ms(); Self { id: new_id(), title: String::new(), body: String::new(), pinned: false, created_at: t, updated_at: t, deleted: false } }
}
record!(Note);

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(default)]
pub struct TrackerEntry { pub checks: Vec<usize>, pub value: f64, pub text: String }

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum TrackerPeriod { Day, #[default] Week, Month }

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum TrackerKind { #[default] Checklist, Counter, Number, Text }

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Tracker {
    pub id: String, pub name: String, pub period: TrackerPeriod, pub kind: TrackerKind, pub items: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")] pub goal: Option<f64>,
    pub unit: String, pub entries: BTreeMap<String, TrackerEntry>, pub updated_at: i64, pub deleted: bool,
}
impl Default for Tracker {
    fn default() -> Self {
        Self { id: new_id(), name: String::new(), period: TrackerPeriod::Week, kind: TrackerKind::Checklist, items: vec![], goal: None,
               unit: String::new(), entries: BTreeMap::new(), updated_at: now_ms(), deleted: false }
    }
}
record!(Tracker);

/// SPEC "Projects": tasks move todo → doing → done; progress = done / total; the current task is the first `doing`.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct ProjectTask { pub id: String, pub title: String, pub status: String }
impl Default for ProjectTask { fn default() -> Self { Self { id: new_id(), title: String::new(), status: "todo".into() } } }

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Project { pub id: String, pub name: String, pub notes: String, pub tasks: Vec<ProjectTask>, pub updated_at: i64, pub deleted: bool }
impl Default for Project {
    fn default() -> Self { Self { id: new_id(), name: String::new(), notes: String::new(), tasks: vec![], updated_at: now_ms(), deleted: false } }
}
record!(Project);
impl Project {
    pub fn done(&self) -> usize { self.tasks.iter().filter(|t| t.status == "done").count() }
    pub fn progress(&self) -> f32 { if self.tasks.is_empty() { 0.0 } else { self.done() as f32 / self.tasks.len() as f32 } }
    pub fn current(&self) -> Option<&ProjectTask> { self.tasks.iter().find(|t| t.status == "doing") }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct PlannerData {
    pub schema: i32, pub profile: Profile, pub prefs: Prefs,
    pub items: Vec<PlanItem>, pub list: Vec<ListItem>, pub days: Vec<DayLog>, pub habits: Vec<Habit>, pub streaks: Vec<Streak>,
    pub goals: Vec<Goal>, pub years: Vec<YearPlan>, pub notes: Vec<Note>, pub trackers: Vec<Tracker>,
    pub projects: Vec<Project>,
}
impl Default for PlannerData {
    fn default() -> Self {
        Self { schema: 1, profile: Profile::default(), prefs: Prefs::default(), items: vec![], list: vec![], days: vec![], habits: vec![],
               streaks: vec![], goals: vec![], years: vec![], notes: vec![], trackers: vec![], projects: vec![] }
    }
}

impl PlannerData {
    /// Tolerant load: unknown keys ignored, missing keys defaulted, a broken record is dropped instead of failing the file.
    pub fn load(text: &str) -> Result<Self, String> {
        let root: Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
        let obj = root.as_object().ok_or("not an object")?;
        fn arr<T: DeserializeOwned>(o: &serde_json::Map<String, Value>, k: &str) -> Vec<T> {
            o.get(k).and_then(|v| v.as_array()).map(|a| a.iter().filter_map(|x| serde_json::from_value(x.clone()).ok()).collect()).unwrap_or_default()
        }
        fn one<T: DeserializeOwned + Default>(o: &serde_json::Map<String, Value>, k: &str) -> T {
            o.get(k).and_then(|v| serde_json::from_value(v.clone()).ok()).unwrap_or_default()
        }
        Ok(Self {
            schema: 1, profile: one(obj, "profile"), prefs: one(obj, "prefs"),
            items: arr(obj, "items"), list: arr(obj, "list"),
            days: arr::<DayLog>(obj, "days").into_iter().filter(|d| !d.id.is_empty()).collect(),
            habits: arr(obj, "habits"), streaks: arr(obj, "streaks"), goals: arr(obj, "goals"),
            years: arr::<YearPlan>(obj, "years").into_iter().filter(|y| !y.id.is_empty()).collect(),
            notes: arr(obj, "notes"), trackers: arr(obj, "trackers"), projects: arr(obj, "projects"),
        })
    }
    pub fn encode(&self) -> String { serde_json::to_string(self).unwrap_or_else(|_| "{}".into()) }
    pub fn encode_pretty(&self) -> String { serde_json::to_string_pretty(self).unwrap_or_else(|_| "{}".into()) }
}

/// SPEC merge: per record last-write-wins, tie → incoming.
pub fn merge_records<T: Record + Clone>(local: &[T], incoming: &[T]) -> Vec<T> {
    let mut out: Vec<T> = local.to_vec();
    let mut index: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
    for (i, r) in local.iter().enumerate() { index.entry(r.id().to_string()).or_insert(i); }
    for r in incoming {
        match index.get(r.id()) {
            Some(&i) => { if r.updated_at() >= out[i].updated_at() { out[i] = r.clone(); } }
            None => { index.insert(r.id().to_string(), out.len()); out.push(r.clone()); }
        }
    }
    out
}

pub fn merge(a: &PlannerData, b: &PlannerData) -> PlannerData {
    PlannerData {
        schema: 1,
        profile: if b.profile.updated_at >= a.profile.updated_at { b.profile.clone() } else { a.profile.clone() },
        prefs: if b.prefs.updated_at >= a.prefs.updated_at { b.prefs.clone() } else { a.prefs.clone() },
        items: merge_records(&a.items, &b.items), list: merge_records(&a.list, &b.list), days: merge_records(&a.days, &b.days),
        habits: merge_records(&a.habits, &b.habits), streaks: merge_records(&a.streaks, &b.streaks), goals: merge_records(&a.goals, &b.goals),
        years: merge_records(&a.years, &b.years), notes: merge_records(&a.notes, &b.notes), trackers: merge_records(&a.trackers, &b.trackers),
        projects: merge_records(&a.projects, &b.projects),
    }
}

pub fn seed() -> PlannerData {
    PlannerData {
        habits: ["Move for 30 minutes", "Read before bed", "Phone down by 10", "Plan tomorrow"].iter().map(|n| Habit { name: n.to_string(), ..Default::default() }).collect(),
        ..Default::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn merge_last_write_wins() {
        let a = PlannerData { list: vec![ListItem { id: "1".into(), title: "old".into(), updated_at: 1, ..Default::default() }, ListItem { id: "2".into(), title: "only a".into(), updated_at: 1, ..Default::default() }], ..Default::default() };
        let b = PlannerData { list: vec![ListItem { id: "1".into(), title: "new".into(), updated_at: 2, ..Default::default() }, ListItem { id: "3".into(), title: "only b".into(), updated_at: 1, ..Default::default() }], ..Default::default() };
        assert_eq!(merge(&a, &b).list.iter().map(|x| x.title.as_str()).collect::<Vec<_>>(), ["new", "only a", "only b"]);
        assert_eq!(merge(&b, &a).list[0].title, "new");
    }
    #[test]
    fn lenient_load_and_swift_shape() {
        let json = r#"{"profile":{"name":"Alex"},"items":[{"id":"x","title":"Gym","date":"2026-12-15","repeatDays":[1,3]},{"id":5}],"extra":true,"prefs":{"themeId":"ocean"},
            "trackers":[{"id":"t","name":"Chores","period":"week","kind":"checklist","items":["A","B"],"entries":{"2026-W51":{"checks":[0],"value":0,"text":""}},"updatedAt":5}],
            "days":[{"id":"2026-12-15","water":3,"move":[10],"top3":[{"text":"x","done":true}],"updatedAt":1}]}"#;
        let d = PlannerData::load(json).unwrap();
        assert_eq!(d.profile.name, "Alex");
        assert_eq!(d.prefs.theme_id, "ocean");
        assert_eq!(d.prefs.water_goal, 8);
        assert_eq!(d.items.len(), 1);
        assert_eq!(d.items[0].time, None);
        assert_eq!(d.trackers[0].period, TrackerPeriod::Week);
        assert_eq!(d.days[0].move_, vec![10]);
        assert_eq!(PlannerData::load(&d.encode()).unwrap(), d);
    }
}
