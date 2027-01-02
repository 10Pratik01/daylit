//! App state: the document for the active environment, mutations, saving and sync.
use crate::model::*;
use crate::parser::{self, Kind, Parsed};
use crate::store::{DeviceSettings, Store};
use crate::sync::{self, SyncResult, Syncer};
use crate::{dates, theme::Theme};
use std::collections::HashMap;
use std::time::{Duration, Instant};

/// What the hub says about this account's assistant (SPEC "Assistant").
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AssistantInfo { pub enabled: bool, pub has_key: bool, pub provider: Option<String>, pub model: Option<String> }

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Tab { Today, Week, Habits, Year, Notes, Me }

pub enum Editor { Item(PlanItem), Habit(Habit), Tracker(Tracker, bool) }

pub struct App {
    pub data: PlannerData,
    pub device: DeviceSettings,
    pub store: Store,
    pub syncer: Syncer,
    pub sync_status: String,
    pub tab: Tab,
    pub editor: Option<Editor>,
    pub inputs: HashMap<String, String>,   // text buffers for entry fields, by id
    pub flash: Option<(String, Instant)>,  // short feedback line
    pub week_start: String,
    pub note_open: Option<String>,
    /// Sign-in form (the password is cleared as soon as it is sent) and account-name edit buffer.
    pub login_user: String,
    pub login_pass: String,
    pub auth_error: String,
    pub signing_in: bool,
    pub name_buf: String,
    /// Week-calendar undo: each entry is an item as it was before a drag (SPEC). Local only, newest last.
    pub move_undo: Vec<PlanItem>,
    dirty_since: Option<Instant>,
    last_sync_try: Instant,
    /// Local changes the hub hasn't seen yet; without them a cheap change check replaces the full sync.
    pending_push: bool,
    pushing: bool,
    /// Claude assistant (Me → Claude): (enabled by admin, key saved), the conversation, and state.
    pub assistant: Option<AssistantInfo>,
    pub ai_models: Vec<sync::AIModel>,
    pub ai_provider_pick: String,
    pub chat: Vec<(String, String)>,
    pub chat_busy: bool,
    pub assistant_error: String,
    pub theme: Theme,
    /// Arrange mode (local, not synced): cards move only while it is on.
    pub arranging: bool,
    /// Last frame's card rects, relative to the Today grid origin (floating heights, drops, snapshots).
    pub card_rects: HashMap<String, egui::Rect>,
    pub card_drag: Option<(String, egui::Vec2)>,
    pub grid_width: f32,
    /// Looking back: the day Today shows (None = today), the Habits tab's week, the Year tab's year.
    pub view_day: Option<String>,
    pub habit_week: Option<String>,
    pub view_year: Option<i32>,
    /// Alarms ringing now (item, day), alarms snoozed until a time, and the moment alarms were last checked.
    pub ringing: Vec<(PlanItem, String)>,
    pub snoozed: Vec<(PlanItem, String, chrono::NaiveDateTime)>,
    alarm_checked: chrono::NaiveDateTime,
    /// When the next alarm rings, as last computed; None after any change (then it is computed again).
    next_alarm: Option<Option<chrono::NaiveDateTime>>,
}

impl App {
    pub fn new(store: Store) -> Self {
        let device = store.load_device();
        let data = store.load(device.env()).unwrap_or_else(|| { let d = seed(); let _ = store.save(&d, device.env()); d });
        let theme = Theme::from(&{ let mut p = data.prefs.clone(); if let Some(l) = &device.look { l.apply(&mut p); } p });
        let name_buf = device.display_name.clone();
        Self {
            data, device, store, syncer: Syncer::new(), sync_status: String::new(), tab: Tab::Today, editor: None,
            inputs: HashMap::new(), flash: None, week_start: dates::week_start(&dates::today()), note_open: None,
            login_user: String::new(), login_pass: String::new(), auth_error: String::new(), signing_in: false, name_buf, move_undo: vec![],
            dirty_since: None, last_sync_try: Instant::now() - Duration::from_secs(120), theme, pending_push: true, pushing: false,
            assistant: None, ai_models: vec![], ai_provider_pick: "gemini".into(), chat: vec![], chat_busy: false, assistant_error: String::new(),
            arranging: false, card_rects: HashMap::new(), card_drag: None, grid_width: 0.0, view_day: None, habit_week: None, view_year: None,
            ringing: vec![], snoozed: vec![], alarm_checked: chrono::Local::now().naive_local(), next_alarm: None,
        }
    }

    pub fn today(&self) -> String { dates::today() }
    /// The day the Today tab is showing (a past day while looking back).
    pub fn day(&self) -> String { let t = self.today(); self.view_day.clone().filter(|d| *d < t).unwrap_or(t) }

    // MARK: persistence

    pub fn mutate(&mut self, f: impl FnOnce(&mut PlannerData)) {
        f(&mut self.data);
        self.next_alarm = None;
        self.theme = Theme::from(&self.look_prefs());
        self.dirty_since.get_or_insert(Instant::now());
    }

    /// Called every frame: debounced save, periodic sync, apply sync results.
    pub fn is_dirty(&self) -> bool { self.dirty_since.is_some() }
    /// Alarms that came due since the last check start ringing. Returns how long until the next one (to wake the UI then).
    pub fn check_alarms(&mut self) -> Option<Duration> {
        let now = chrono::Local::now().naive_local();
        // Nothing changed and nothing is due yet: no need to scan the plan again (this runs every frame).
        let snooze_next = self.snoozed.iter().map(|s| s.2).min();
        if let Some(next) = self.next_alarm {
            let soonest = next.into_iter().chain(snooze_next).min();
            if soonest.is_none_or(|n| n > now) { self.alarm_checked = now; return soonest.and_then(|n| (n - now).to_std().ok()); }
        }
        for (it, day, _) in self.data.upcoming_alarms(self.alarm_checked, 1).into_iter().filter(|a| a.2 <= now) {
            if !self.ringing.iter().any(|(r, d)| r.id == it.id && *d == day) { self.ringing.push((it, day)); }
        }
        let (due, later): (Vec<_>, Vec<_>) = std::mem::take(&mut self.snoozed).into_iter().partition(|s| s.2 <= now);
        self.snoozed = later;
        self.ringing.extend(due.into_iter().map(|(it, d, _)| (it, d)));
        self.alarm_checked = now;
        let upcoming = self.data.upcoming_alarms(now, 14).first().map(|a| a.2);
        self.next_alarm = Some(upcoming);
        let next = upcoming.into_iter().chain(self.snoozed.iter().map(|s| s.2)).min()?;
        (next - now).to_std().ok()
    }

    /// Ringing alarm buttons: done (marks that day done), snooze 10 minutes, or dismiss.
    pub fn answer_alarm(&mut self, i: usize, action: &str) {
        if i >= self.ringing.len() { return; }
        let (it, day) = self.ringing.remove(i);
        match action {
            "done" => if self.data.items.iter().any(|x| x.id == it.id && !x.is_done(&day)) { self.toggle_item(&it.id, &day); },
            "snooze" => self.snoozed.push((it, day, chrono::Local::now().naive_local() + chrono::Duration::minutes(10))),
            _ => {}
        }
    }

    pub fn tick(&mut self) {
        if let Some(t) = self.dirty_since { if t.elapsed() > Duration::from_millis(350) { self.save_now(); } }
        while let Ok(r) = self.syncer.rx.try_recv() {
            match r {
                SyncResult::Ok { env, data, display_name, version } => {
                    self.syncer.running = false;
                    self.pushing = false;
                    if env != self.device.env() { self.pending_push = true; continue; }   // switched environment mid-request
                    self.device.version = version;
                    let merged = merge(&self.data, &data);
                    if merged != self.data { self.data = merged; self.next_alarm = None; self.theme = Theme::from(&self.look_prefs()); let _ = self.store.save(&self.data, self.device.env()); }
                    self.device.last_sync = Some(now_ms());
                    if let Some(n) = display_name { if n != self.device.display_name { self.name_buf = n.clone(); self.device.display_name = n; } }
                    self.store.save_device(&self.device);
                    self.sync_status = "Synced".into();
                }
                SyncResult::Err(e) => { self.syncer.running = false; if self.pushing { self.pending_push = true; self.pushing = false; } self.sync_status = e; }
                SyncResult::Changes { env, changed } => {
                    self.syncer.running = false;
                    if env == self.device.env() && changed { self.sync_now(); } else if env == self.device.env() { self.sync_status = "Up to date".into(); }
                }
                SyncResult::Assistant(r) => {
                    self.chat_busy = false;
                    match r {
                        Ok(sync::AssistantReply::Status { enabled, has_key, provider, model, models }) => {
                            let prev = self.assistant.clone().unwrap_or_default();
                            let info = AssistantInfo { enabled, has_key, provider: if has_key { provider.or(prev.provider) } else { None }, model: if has_key { model.or(prev.model) } else { None } };
                            if let Some(m) = models { self.ai_models = m; } else if !has_key { self.ai_models.clear(); }
                            let want_models = info.has_key && info.provider.as_deref() == Some("gemini") && self.ai_models.is_empty();
                            self.assistant = Some(info); self.assistant_error.clear();
                            if want_models { self.assistant_call("GET", "/models", serde_json::Value::Null); }
                        }
                        Ok(sync::AssistantReply::Chat { env, reply, data }) => {
                            self.chat.push(("assistant".into(), reply));
                            if let (Some(d), true) = (data, env == self.device.env()) {
                                self.data = merge(&self.data, &d); self.next_alarm = None; self.theme = Theme::from(&self.look_prefs());
                                let _ = self.store.save(&self.data, self.device.env());
                            }
                        }
                        Err(e) => self.assistant_error = e,
                    }
                }
                SyncResult::SignedIn { server, token, username, display_name } => {
                    self.signing_in = false;
                    if let Err(e) = sync::set_token(&token) { self.auth_error = format!("Could not save the sign-in: {e}"); continue; }
                    self.auth_error.clear();
                    self.login_pass.clear();
                    self.name_buf = display_name.clone();
                    let _ = server;
                    self.update_device(|d| { d.sync_enabled = true; d.username = username; d.display_name = display_name; d.version = 0; });
                    self.pending_push = true;
                    self.sync_now();
                }
                SyncResult::AccountName(n) => { self.auth_error.clear(); self.name_buf = n.clone(); self.update_device(|d| d.display_name = n); }
                SyncResult::AuthErr(e) => { self.signing_in = false; self.auth_error = e; }
            }
        }
        // Offline-first: edits save locally at once. Every 60 s: push if we have changes, else one cheap change check.
        if self.device.sync_enabled && self.last_sync_try.elapsed() > Duration::from_secs(60) {
            if self.pending_push { self.sync_now(); } else { self.check_changes(); }
        }
    }

    pub fn save_now(&mut self) {
        self.dirty_since = None;
        if let Err(e) = self.store.save(&self.data, self.device.env()) { self.flash(format!("Could not save: {e}")); }
        // Push soon (2 s) after a change.
        self.pending_push = true;
        if self.device.sync_enabled { self.last_sync_try = Instant::now() - Duration::from_secs(58); }
    }

    pub fn sync_now(&mut self) {
        self.last_sync_try = Instant::now();
        if !self.device.sync_enabled { return; }
        let token = sync::get_token();
        if self.syncer.running { return; }
        match self.syncer.start(&sync::hub(), token, self.device.env(), &self.device.device_id, &self.data) {
            Ok(()) => { self.pushing = self.pending_push; self.pending_push = false; self.sync_status = "Syncing…".into(); }
            Err(e) => self.sync_status = e,
        }
    }

    fn check_changes(&mut self) {
        self.last_sync_try = Instant::now();
        if let Err(e) = self.syncer.check_changes(&sync::hub(), sync::get_token(), self.device.env(), self.device.version) { self.sync_status = e; }
    }

    // MARK: Claude assistant

    fn assistant_call(&mut self, method: &str, path: &str, body: serde_json::Value) {
        let Some(t) = sync::get_token() else { self.assistant_error = "Sign in first (Me → Account)".into(); return };
        match self.syncer.assistant(&sync::hub(), &t, method, path, body, self.device.env().to_string()) {
            Ok(()) => { self.chat_busy = true; self.assistant_error.clear(); }
            Err(e) => self.assistant_error = e,
        }
    }
    pub fn assistant_refresh(&mut self) { self.assistant_call("GET", "", serde_json::Value::Null); }
    pub fn save_assistant_key(&mut self, key: &str) { let p = self.ai_provider_pick.clone(); self.assistant_call("PUT", "/key", serde_json::json!({ "apiKey": key.trim(), "provider": p })); }
    pub fn set_assistant_model(&mut self, id: &str) {
        if let Some(a) = self.assistant.as_mut() { a.model = Some(id.to_string()); }
        self.assistant_call("PUT", "/model", serde_json::json!({ "model": id }));
    }
    pub fn remove_assistant_key(&mut self) { self.assistant_call("DELETE", "/key", serde_json::Value::Null); }
    /// Sends the conversation; the hub runs Claude's tools on the planner and returns the changed planner.
    pub fn ask(&mut self, text: &str) {
        if text.trim().is_empty() || self.chat_busy { return; }
        if self.pending_push || self.is_dirty() { self.save_now(); self.sync_now(); }   // let Claude see the latest edits
        self.chat.push(("user".into(), text.trim().to_string()));
        let msgs: Vec<_> = self.chat.iter().rev().take(20).rev().map(|(r, c)| serde_json::json!({ "role": r, "text": c })).collect();
        self.assistant_call("POST", "/chat", serde_json::json!({ "env": self.device.env(), "today": self.today(), "messages": msgs }));
    }

    // MARK: account

    pub fn sign_in(&mut self) {
        let (user, pass) = (self.login_user.clone(), std::mem::take(&mut self.login_pass));
        match self.syncer.sign_in(&sync::hub(), &user, &pass) {
            Ok(()) => { self.signing_in = true; self.auth_error.clear(); }
            Err(e) => self.auth_error = e,
        }
    }

    /// Revokes this PC's token on the hub (best effort) and forgets it. Local data stays.
    pub fn sign_out(&mut self) {
        if let Some(t) = sync::get_token() { Syncer::logout(&sync::hub(), &t); }
        let _ = sync::set_token("");
        self.update_device(|d| { d.sync_enabled = false; d.username.clear(); d.display_name.clear(); d.version = 0; });
        self.assistant = None; self.chat.clear();
        self.sync_status.clear();
    }

    pub fn set_account_name(&mut self, name: &str) {
        let Some(t) = sync::get_token() else { self.auth_error = "Sign in first".into(); return };
        if let Err(e) = self.syncer.set_account_name(&sync::hub(), &t, name) { self.auth_error = e; }
    }

    // MARK: calendar moves

    pub fn move_item(&mut self, id: &str, day: &str, target: &str, minutes: i32) {
        let Some(old) = self.data.items.iter().find(|i| i.id == id).cloned() else { return };
        let new = old.moved(day, target, minutes);
        if new.date == old.date && new.time == old.time && new.repeat_days == old.repeat_days { return; }
        self.move_undo.push(old);
        if self.move_undo.len() > 50 { self.move_undo.remove(0); }
        self.mutate(|d| if let Some(i) = d.items.iter_mut().find(|i| i.id == id) { *i = new; });
    }

    /// Resize from the corner handle: new length and/or last day. Undoable like a move.
    pub fn resize_item(&mut self, id: &str, duration: Option<i32>, end_date: Option<String>) {
        let Some(old) = self.data.items.iter().find(|i| i.id == id).cloned() else { return };
        if old.duration == duration && old.end_date == end_date { return; }
        self.move_undo.push(old);
        if self.move_undo.len() > 50 { self.move_undo.remove(0); }
        self.mutate(|d| if let Some(i) = d.items.iter_mut().find(|i| i.id == id) { i.duration = duration; i.end_date = end_date; i.updated_at = now_ms(); });
    }

    /// Move a habit up (-1) or down (+1); every habit gets its new rank so the order syncs.
    pub fn move_habit(&mut self, id: &str, delta: i64) {
        let mut ids: Vec<String> = self.data.live_habits().iter().map(|h| h.id.clone()).collect();
        let Some(i) = ids.iter().position(|x| x == id) else { return };
        let j = i as i64 + delta;
        if j < 0 || j >= ids.len() as i64 { return; }
        ids.swap(i, j as usize);
        let t = now_ms();
        self.mutate(|d| for h in d.habits.iter_mut() {
            if let Some(r) = ids.iter().position(|x| *x == h.id) { if h.order != Some(r as f64) { h.order = Some(r as f64); h.updated_at = t; } }
        });
    }

    pub fn undo_move(&mut self) {
        let Some(mut old) = self.move_undo.pop() else { return };
        old.updated_at = now_ms();   // newer than the move, so the undo also wins on other devices
        self.mutate(|d| if let Some(i) = d.items.iter_mut().find(|i| i.id == old.id) { *i = old; });
    }

    pub fn set_mode(&mut self, mode: &str) {
        if self.device.mode == mode { return; }
        self.save_now();
        self.device.mode = mode.into();
        self.store.save_device(&self.device);
        self.data = self.store.load(self.device.env()).unwrap_or_else(|| if mode == "combined" { PlannerData::default() } else { seed() });
        self.next_alarm = None;
        self.theme = Theme::from(&self.look_prefs());
        self.sync_now();
    }

    pub fn update_device(&mut self, f: impl FnOnce(&mut DeviceSettings)) { f(&mut self.device); self.store.save_device(&self.device); }

    pub fn replace_all(&mut self, mut d: PlannerData) {
        let t = now_ms();
        d.profile.updated_at = t; d.prefs.updated_at = t;
        d.items.iter_mut().for_each(|r| r.updated_at = t); d.list.iter_mut().for_each(|r| r.updated_at = t);
        d.days.iter_mut().for_each(|r| r.updated_at = t); d.habits.iter_mut().for_each(|r| r.updated_at = t);
        d.streaks.iter_mut().for_each(|r| r.updated_at = t); d.goals.iter_mut().for_each(|r| r.updated_at = t);
        d.years.iter_mut().for_each(|r| r.updated_at = t); d.notes.iter_mut().for_each(|r| r.updated_at = t);
        d.trackers.iter_mut().for_each(|r| r.updated_at = t); d.projects.iter_mut().for_each(|r| r.updated_at = t);
        self.data = d;
        self.next_alarm = None;
        self.theme = Theme::from(&self.look_prefs());
        self.save_now();
    }

    pub fn flash(&mut self, s: impl Into<String>) { self.flash = Some((s.into(), Instant::now())); }

    // MARK: typed helpers (each bumps updatedAt)

    pub fn update_day(&mut self, k: &str, f: impl FnOnce(&mut DayLog)) {
        self.mutate(|d| {
            let i = match d.days.iter().position(|x| x.id == k) { Some(i) => i, None => { d.days.push(DayLog::new(k)); d.days.len() - 1 } };
            let day = &mut d.days[i];
            while day.top3.len() < 3 { day.top3.push(Top3Slot::default()); }
            f(day); day.touch();
        });
    }
    /// Prefs as this device draws them: the shared look, or the device's own when it has one.
    pub fn look_prefs(&self) -> Prefs { let mut p = self.data.prefs.clone(); if let Some(l) = &self.device.look { l.apply(&mut p); } p }
    /// Look changes go to this device only when it has its own look, otherwise to the shared (synced) prefs.
    pub fn update_look(&mut self, f: impl FnOnce(&mut Prefs)) {
        if self.device.look.is_none() { self.update_prefs(f); return; }
        let mut p = self.look_prefs();
        f(&mut p);
        self.update_device(|d| d.look = Some(crate::store::DeviceLook::of(&p)));
        self.theme = Theme::from(&self.look_prefs());
    }
    pub fn set_own_look(&mut self, on: bool) {
        let l = on.then(|| crate::store::DeviceLook::of(&self.data.prefs));
        self.update_device(|d| d.look = l);
        self.theme = Theme::from(&self.look_prefs());
    }
    pub fn update_prefs(&mut self, f: impl FnOnce(&mut Prefs)) { self.mutate(|d| { f(&mut d.prefs); d.prefs.updated_at = now_ms(); }); }
    pub fn update_profile(&mut self, f: impl FnOnce(&mut Profile)) { self.mutate(|d| { f(&mut d.profile); d.profile.updated_at = now_ms(); }); }
    pub fn update_year(&mut self, y: i32, f: impl FnOnce(&mut YearPlan)) {
        self.mutate(|d| {
            let id = y.to_string();
            let i = match d.years.iter().position(|x| x.id == id) { Some(i) => i, None => { d.years.push(YearPlan { id, ..Default::default() }); d.years.len() - 1 } };
            f(&mut d.years[i]); d.years[i].touch();
        });
    }

    /// Natural-language add. `force_item` = quick-add contexts where everything becomes a plan item.
    pub fn add_entry(&mut self, text: &str, r: Option<&str>, default_date: Option<&str>, force_item: bool) -> Option<Parsed> {
        let today = self.today();
        let mut p = parser::parse(text, r.unwrap_or(&today), default_date)?;
        if force_item && p.kind == Kind::List { p.kind = Kind::Item; p.date = Some(default_date.unwrap_or(&today).to_string()); }
        let q = p.clone();
        self.mutate(|d| match q.kind {
            Kind::Item => d.items.push(PlanItem { title: q.title, date: q.date, end_date: q.end_date, alarm: q.alarm, time: q.time, duration: q.duration, repeat_days: q.repeat_days, created_at: Some(now_ms()), ..Default::default() }),
            Kind::List => d.list.push(ListItem { title: q.title, ..Default::default() }),
        });
        Some(p)
    }

    pub fn toggle_item(&mut self, id: &str, k: &str) {
        self.mutate(|d| if let Some(it) = d.items.iter_mut().find(|x| x.id == id) {
            if let Some(i) = it.done_dates.iter().position(|x| x == k) { it.done_dates.remove(i); } else { it.done_dates.push(k.into()); }
            it.touch();
        });
    }
    pub fn toggle_habit(&mut self, id: &str, k: &str) {
        self.mutate(|d| if let Some(h) = d.habits.iter_mut().find(|x| x.id == id) {
            if let Some(i) = h.done_dates.iter().position(|x| x == k) { h.done_dates.remove(i); } else { h.done_dates.push(k.into()); }
            h.touch();
        });
    }

    /// Take an entry buffer out of the map (put back with `put_input`).
    pub fn input(&mut self, id: &str) -> String { self.inputs.remove(id).unwrap_or_default() }
    pub fn put_input(&mut self, id: &str, v: String) { self.inputs.insert(id.into(), v); }
}

/// Find a record by id, apply `f`, bump updatedAt.
pub fn upd<T: Record>(v: &mut [T], id: &str, f: impl FnOnce(&mut T)) {
    if let Some(r) = v.iter_mut().find(|r| r.id() == id) { f(r); r.touch(); }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn app() -> (App, std::path::PathBuf) {
        let dir = std::env::temp_dir().join(format!("planner-app-{}", new_id()));
        (App::new(Store::at(dir.clone())), dir)
    }

    #[test]
    fn due_alarm_rings_once_and_snoozes() {
        let (mut a, dir) = app();
        let now = chrono::Local::now().naive_local();
        let minute = now.format("%H").to_string().parse::<i32>().unwrap() * 60 + now.format("%M").to_string().parse::<i32>().unwrap();
        a.mutate(|d| d.items.push(PlanItem { id: "al".into(), title: "Call".into(), date: Some(a_today()), time: Some(minute), alarm: Some(0), ..Default::default() }));
        a.alarm_checked = now - chrono::Duration::minutes(10);
        a.check_alarms();
        assert_eq!(a.ringing.len(), 1, "due this minute: rings");
        a.check_alarms();
        assert_eq!(a.ringing.len(), 1, "not twice");
        a.answer_alarm(0, "snooze");
        assert!(a.ringing.is_empty() && a.snoozed.len() == 1);
        let _ = std::fs::remove_dir_all(dir);
    }
    fn a_today() -> String { chrono::Local::now().format("%Y-%m-%d").to_string() }

    #[test]
    fn device_look_stays_on_this_device() {
        let (mut a, dir) = app();
        a.update_look(|p| p.theme_id = "ocean".into());
        assert_eq!(a.data.prefs.theme_id, "ocean");
        a.set_own_look(true);
        a.update_look(|p| { p.theme_id = "forest".into(); p.corner = 10.0; });
        assert_eq!(a.data.prefs.theme_id, "ocean", "own look: synced prefs untouched");
        assert_eq!(a.look_prefs().theme_id, "forest");
        assert_eq!(Store::at(dir.clone()).load_device().look.map(|l| l.corner), Some(10.0));
        a.set_own_look(false);
        assert_eq!(a.look_prefs().theme_id, "ocean");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn add_entry_routes_and_saves() {
        let (mut a, dir) = app();
        assert_eq!(a.data.habits.len(), 4);
        a.add_entry("dentist tue 4pm", None, None, false);
        a.add_entry("buy flowers", None, None, false);
        a.add_entry("walk", None, Some("2026-12-18"), true);
        a.save_now();
        let disk = a.store.load("windows").unwrap();
        assert_eq!(disk.items.iter().map(|i| i.title.as_str()).collect::<Vec<_>>(), ["Dentist", "Walk"]);
        assert_eq!(disk.items[1].date.as_deref(), Some("2026-12-18"));
        assert_eq!(disk.list[0].title, "Buy flowers");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn mode_switch_uses_separate_files() {
        let (mut a, dir) = app();
        a.mutate(|d| d.list.push(ListItem { title: "PC only".into(), ..Default::default() }));
        a.set_mode("combined");
        assert!(a.data.list.is_empty());
        a.mutate(|d| d.list.push(ListItem { title: "Shared".into(), ..Default::default() }));
        a.set_mode("separate");
        assert_eq!(a.data.list[0].title, "PC only");
        assert_eq!(a.store.load("combined").unwrap().list[0].title, "Shared");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn toggle_bumps_updated_at() {
        let (mut a, dir) = app();
        a.mutate(|d| d.items.push(PlanItem { id: "x".into(), date: Some("2026-12-15".into()), updated_at: 1, ..Default::default() }));
        a.toggle_item("x", "2026-12-15");
        let it = a.data.items.iter().find(|i| i.id == "x").unwrap();
        assert_eq!(it.done_dates, vec!["2026-12-15".to_string()]);
        assert!(it.updated_at > 1);
        let _ = std::fs::remove_dir_all(dir);
    }
}
