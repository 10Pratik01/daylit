//! Today: 13 built-in cards + custom tracker cards in a masonry grid.
use crate::app::{upd, App, Editor};
use crate::dates;
use crate::model::*;
use crate::parser::{self, Kind};
use crate::theme::Theme;
use crate::ui::*;
use chrono::{Datelike, Local, Timelike};
use egui::{vec2, Align, Align2, FontId, Layout, Pos2, Rect, Sense, Stroke, Ui};

pub const DEFAULTS: [&str; 15] = ["today", "dump", "top3", "plan", "water", "sleep", "move", "habits", "reading", "checkin", "list", "streaks", "oneline", "projects", "record"];
pub fn card_name(id: &str) -> &'static str {
    match id {
        "today" => "Today", "dump" => "Clear your head", "top3" => "Top 3", "plan" => "Today's plan", "water" => "Water", "sleep" => "Sleep",
        "move" => "Move", "habits" => "Habits", "reading" => "Reading", "checkin" => "Check-in", "list" => "The List", "streaks" => "Streaks",
        "oneline" => "One line a day", "projects" => "Projects", "record" => "Day record", _ => "Custom card",
    }
}
pub fn ordered(d: &PlannerData) -> Vec<String> {
    let all: Vec<String> = DEFAULTS.iter().map(|s| s.to_string()).chain(d.live_trackers().iter().map(|t| format!("tracker:{}", t.id))).collect();
    let mut out: Vec<String> = d.prefs.card_order.iter().filter(|x| all.contains(x)).cloned().collect();
    for a in &all { if !out.contains(a) { out.push(a.clone()); } }
    out
}

const GAP: f32 = 14.0;

pub fn show(ui: &mut Ui, app: &mut App) {
    let w = ui.available_width();
    let cols = if w >= 1300.0 { 4 } else if w >= 960.0 { 3 } else if w >= 620.0 { 2 } else { 1 };
    let items: Vec<(String, usize)> = ordered(&app.data).into_iter().filter(|c| !app.data.prefs.hidden_cards.contains(c))
        .map(|c| { let span = match c.as_str() { "today" => 2, "habits" | "oneline" if cols >= 3 => 2, _ => 1 }; (c, span) }).collect();
    crate::history::day_nav(ui, app);
    arrange_bar(ui, app);
    let mut all = items.clone();
    if !app.arranging { all.push(("add".into(), 1)); }
    egui::ScrollArea::vertical().auto_shrink([false; 2]).show(ui, |ui| {
        ui.add_space(2.0);
        let origin = ui.cursor().min;
        let gw = ui.available_width();
        app.grid_width = gw;
        let floating = app.data.prefs.layout_mode == "floating";
        let rects = if floating {
            // Heights come from the last frame; a change triggers one more frame below.
            let spec: Vec<(String, usize, f64)> = all.iter().map(|(id, s)| (id.clone(), *s, app.card_rects.get(id).map_or(200.0, |r| r.height() as f64))).collect();
            let spots = crate::logic::float_layout(&spec, &app.data.prefs.card_positions, gw as f64, cols, GAP as f64, None);
            let place: Vec<(String, Rect)> = all.iter().map(|(id, _)| {
                let s = spots[id];
                (id.clone(), Rect::from_min_size(Pos2::new(s.x as f32, s.y as f32), vec2(s.w as f32, s.h as f32)))
            }).collect();
            place_at(ui, &place, |ui, id| render_card(ui, app, id))
        } else {
            masonry(ui, cols, GAP, &all, |ui, id| render_card(ui, app, id))
        };
        let mut changed = false;
        for ((id, _), r) in all.iter().zip(&rects) {
            let rel = r.translate(-origin.to_vec2());
            if app.card_rects.get(id).is_none_or(|o| (o.height() - rel.height()).abs() > 0.5) { changed = true; }
            app.card_rects.insert(id.clone(), rel);
        }
        if changed && floating { ui.ctx().request_repaint(); }
        if app.arranging { arrange(ui, app, &items, &rects[..items.len()], origin, gw, cols); }
        ui.add_space(20.0);
    });
}

fn render_card(ui: &mut Ui, app: &mut App, id: &str) {
    match id {
        "today" => hero(ui, app), "dump" => dump(ui, app), "top3" => top3(ui, app), "plan" => plan(ui, app),
        "water" => water(ui, app), "sleep" => sleep(ui, app), "move" => move_card(ui, app), "habits" => habits(ui, app),
        "reading" => reading(ui, app), "checkin" => checkin(ui, app), "list" => list(ui, app), "streaks" => streaks(ui, app),
        "oneline" => oneline(ui, app), "projects" => projects(ui, app), "record" => crate::history::record_card(ui, app), "add" => add_tile(ui, app),
        other => { if let Some(tr) = app.data.live_trackers().into_iter().find(|t| format!("tracker:{}", t.id) == other).cloned() { tracker_card(ui, app, &tr); } }
    }
}

/// The small Arrange button; while arranging: Fixed / Floating, Reset, Done.
fn arrange_bar(ui: &mut Ui, app: &mut App) {
    let t = app.theme;
    let w = ui.available_width();
    ui.allocate_ui_with_layout(vec2(w, 28.0), Layout::right_to_left(Align::Center), |ui| {
        if !app.arranging {
            if ui.add(egui::Button::new(body("▦  Arrange", 12.0, t.muted())).fill(Theme::alpha(t.text, 0.07)).corner_radius(99.0))
                .on_hover_text("Rearrange the Today cards").clicked() { app.arranging = true; }
            return;
        }
        if accent_btn(ui, &t, "Done", true).clicked() { app.arranging = false; app.card_drag = None; }
        if ui.add(egui::Button::new(body("Reset", 12.0, t.muted())).frame(false)).on_hover_text("Back to the default layout").clicked() {
            app.update_prefs(|p| p.reset_layout());
        }
        let floating = app.data.prefs.layout_mode == "floating";
        if ui.selectable_label(floating, "Floating").clicked() && !floating {
            // Keep every card exactly where it is now.
            let stored = snapshot(app, app.grid_width.max(1.0));
            app.update_prefs(|p| { p.layout_mode = "floating".into(); p.card_positions = stored; });
        }
        if ui.selectable_label(!floating, "Fixed").clicked() && floating { app.update_prefs(|p| p.layout_mode = "fixed".into()); }
        ui.label(body(if floating { "Drag a card anywhere. Cards never overlap." } else { "Drop a card on another to swap places. The rest auto-arrange." }, 11.0, t.muted()));
    });
    ui.add_space(6.0);
}

/// Visible cards' current spots as stored positions. `w` is the grid width.
fn snapshot(app: &App, gw: f32) -> std::collections::BTreeMap<String, CardPos> {
    app.card_rects.iter().filter(|(id, _)| *id != "add" && !app.data.prefs.hidden_cards.contains(id))
        .map(|(id, r)| (id.clone(), CardPos { x: (r.min.x / gw) as f64, y: r.min.y as f64 })).collect()
}

/// Arrange mode: each card is covered by a drag surface (it also takes clicks, so card buttons and fields stay untouched).
fn arrange(ui: &mut Ui, app: &mut App, items: &[(String, usize)], rects: &[Rect], origin: Pos2, gw: f32, cols: usize) {
    let t = app.theme;
    let floating = app.data.prefs.layout_mode == "floating";
    let pointer = ui.input(|i| i.pointer.latest_pos());
    let mut dropped: Option<(String, egui::Vec2)> = None;
    for ((id, _), r) in items.iter().zip(rects) {
        let resp = ui.interact(*r, egui::Id::unique(("arrange", id)), Sense::click_and_drag());
        ui.painter().rect_stroke(*r, t.corner, Stroke::new(1.5, Theme::alpha(t.accent, 0.55)), egui::StrokeKind::Inside);
        ui.painter().text(r.right_top() + vec2(-14.0, 14.0), Align2::RIGHT_TOP, "✥", FontId::proportional(14.0), t.accent);
        if resp.hovered() { ui.ctx().set_cursor_icon(egui::CursorIcon::Grab); }
        if resp.drag_started() { app.card_drag = Some((id.clone(), egui::Vec2::ZERO)); }
        if resp.dragged() { if let Some(d) = app.card_drag.as_mut().filter(|d| d.0 == *id) { d.1 += resp.drag_delta(); } }
        if resp.drag_stopped() { dropped = app.card_drag.take(); }
    }
    let target_at = |p: Pos2, not: &str| items.iter().zip(rects).find(|((i, _), r)| i != not && r.contains(p)).map(|((i, _), r)| (i.clone(), *r));
    if let Some((id, off)) = app.card_drag.clone() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
        if let Some(r) = items.iter().position(|(i, _)| *i == id).map(|i| rects[i]) {
            let painter = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Tooltip, egui::Id::unique("arrange-ghost")));
            let g = r.translate(off);
            painter.rect_filled(g, t.corner, Theme::alpha(t.accent, 0.16));
            painter.rect_stroke(g, t.corner, Stroke::new(2.0, t.accent), egui::StrokeKind::Inside);
            painter.text(g.center(), Align2::CENTER_CENTER, card_label(&app.data, &id).to_uppercase(), FontId::proportional(14.0), t.text);
            if !floating { if let Some((_, tr)) = pointer.and_then(|p| target_at(p, &id)) {
                ui.painter().rect_stroke(tr, t.corner, Stroke::new(3.0, t.accent), egui::StrokeKind::Outside);
            } }
        }
    }
    let Some((id, off)) = dropped else { return };
    if !floating {
        if let Some((target, _)) = pointer.and_then(|p| target_at(p, &id)) {
            let order = crate::logic::swap_card(&ordered(&app.data), &id, &target);
            app.update_prefs(|p| p.card_order = order);
        }
        return;
    }
    let Some(r) = items.iter().position(|(i, _)| *i == id).map(|i| rects[i]) else { return };
    let mut stored = snapshot(app, gw);
    let new_min = r.min + off - origin.to_vec2();
    stored.insert(id.clone(), CardPos { x: (new_min.x / gw) as f64, y: new_min.y.max(0.0) as f64 });
    let spec: Vec<(String, usize, f64)> = items.iter().zip(rects).map(|((i, s), r)| (i.clone(), *s, r.height() as f64)).collect();
    let spots = crate::logic::float_layout(&spec, &stored, gw as f64, cols, GAP as f64, Some(&id));
    let reading = crate::logic::reading_order(&spots);
    let order: Vec<String> = reading.iter().cloned().chain(ordered(&app.data).into_iter().filter(|c| !reading.contains(c))).collect();
    let positions = spots.iter().map(|(k, s)| (k.clone(), CardPos { x: s.x / gw as f64, y: s.y })).collect();
    app.update_prefs(|p| { p.card_positions = positions; p.card_order = order; });
}

fn card_label(d: &PlannerData, id: &str) -> String {
    match id.strip_prefix("tracker:") {
        Some(tid) => d.live_trackers().iter().find(|t| t.id == tid).map(|t| t.name.clone()).unwrap_or_else(|| "Custom card".into()),
        None => card_name(id).into(),
    }
}

fn add_tile(ui: &mut Ui, app: &mut App) {
    let t = app.theme;
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 96.0), Sense::click());
    let p = ui.painter();
    p.rect_stroke(rect, t.corner, Stroke::new(1.2, Theme::alpha(t.text, if resp.hovered() { 0.35 } else { 0.18 })), egui::StrokeKind::Inside);
    p.text(rect.center() - vec2(0.0, 14.0), Align2::CENTER_CENTER, "＋  Add a custom card", FontId::proportional(14.0), t.text);
    p.text(rect.center() + vec2(0.0, 12.0), Align2::CENTER_CENTER, "Checklist, counter, number or note — daily, weekly or monthly", FontId::proportional(11.0), t.muted());
    if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() { app.editor = Some(Editor::Tracker(Tracker::default(), true)); }
}

fn hero(ui: &mut Ui, app: &mut App) {
    let t = app.theme;
    let now = Local::now();
    let k = app.day();
    let d = &app.data;
    let frac = d.score_fraction(&k);
    let year = now.year();
    let days_left = dates::days_between(&k, &format!("{:04}-01-01", year + 1));
    let year_frac = now.ordinal() as f32 / if chrono::NaiveDate::from_ymd_opt(year, 12, 31).map(|x| x.ordinal()).unwrap_or(365) == 366 { 366.0 } else { 365.0 };
    let next = d.next_up(&k, dates::minutes_now());
    let greet = match now.hour() { 0..=11 => "Good morning", 12..=16 => "Good afternoon", _ => "Good evening" };
    let name = d.profile.name.clone();
    let status = next.map(|n| format!("Next up: {}{}", n.title, n.time.map(|x| format!(" at {}.", dates::time_label(x))).unwrap_or(".".into()))).unwrap_or_else(|| d.day_status(&k));
    card(ui, &t, "", "", "", true, |ui| {
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(caps(&now.format("%A").to_string(), 11.0, Theme::alpha(t.text, 0.7)));
                ui.horizontal(|ui| {
                    ui.label(display(now.format("%b").to_string().to_uppercase(), 96.0, t.text));
                    ui.label(display(now.day().to_string(), 96.0, t.accent));
                });
            });
            ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
                let (rect, _) = ui.allocate_exact_size(vec2(96.0, 96.0), Sense::hover());
                ring_at(ui.painter(), &t, rect, frac, 9.0);
                ui.painter().text(rect.center() - vec2(0.0, 6.0), Align2::CENTER_CENTER, format!("{}%", (frac * 100.0).round() as i32), FontId::new(28.0, egui::FontFamily::Name("display".into())), t.text);
                ui.painter().text(rect.center() + vec2(0.0, 16.0), Align2::CENTER_CENTER, "today", FontId::monospace(9.0), t.muted());
            });
        });
        ui.label(bold(format!("{greet}{}", if name.is_empty() { ".".into() } else { format!(", {name}.") }), 18.0, t.text));
        ui.label(body(status, 13.0, Theme::alpha(t.text, 0.7)));
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.label(mono(format!("{days_left} days to {}", year + 1), 10.0, Theme::alpha(t.text, 0.65)));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| ui.label(mono(now.format("%B %Y").to_string(), 10.0, Theme::alpha(t.text, 0.65))));
        });
        bar(ui, &t, year_frac, 5.0);
    });
}

fn dump(ui: &mut Ui, app: &mut App) {
    let t = app.theme;
    let mut draft = app.input("dump");
    let mut sort = false;
    card(ui, &t, "Clear your head", "🧠", "one thought per line", false, |ui| {
        ui.add(egui::TextEdit::multiline(&mut draft).hint_text("dentist tue 4pm\ngym every mon wed fri 7am\nbuy flowers").desired_rows(4).desired_width(f32::INFINITY).margin(vec2(10.0, 8.0)));
        ui.horizontal_wrapped(|ui| {
            for ex in ["call Mom sat 10am", "gym every mon wed fri 7am", "buy flowers"] {
                if chip(ui, &t, ex).clicked() { if !draft.is_empty() && !draft.ends_with('\n') { draft.push('\n'); } draft.push_str(ex); }
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let enabled = !draft.trim().is_empty();
                if ui.add_enabled_ui(enabled, |ui| accent_btn(ui, &t, "Sort it  →", true)).inner.clicked() { sort = true; }
            });
        });
        if ui.input(|i| i.modifiers.command && i.key_pressed(egui::Key::Enter)) && !draft.trim().is_empty() { sort = true; }
        if let Some((msg, at)) = &app.flash { if at.elapsed().as_secs() < 4 { ui.label(body(msg, 12.0, t.accent)); } }
    });
    if sort {
        let (mut plan, mut list) = (0, 0);
        for line in draft.lines() { if let Some(p) = app.add_entry(line, None, None, false) { if p.kind == Kind::Item { plan += 1 } else { list += 1 } } }
        draft.clear();
        app.flash(format!("Sorted: {plan} into your plan, {list} into The List."));
    }
    app.put_input("dump", draft);
}

fn top3(ui: &mut Ui, app: &mut App) {
    let t = app.theme;
    let k = app.day();
    let slots = app.data.day(&k).top3;
    let filled: Vec<_> = slots.iter().filter(|s| !s.text.is_empty()).collect();
    let trailing = format!("{}/{}", filled.iter().filter(|s| s.done).count(), filled.len().max(3));
    let mut changes: Vec<(usize, Option<String>, bool)> = vec![];
    card(ui, &t, "Top 3", "🚩", &trailing, false, |ui| {
        for i in 0..3 {
            let s = slots.get(i).cloned().unwrap_or_default();
            ui.horizontal(|ui| {
                let toggled = ui.add_enabled_ui(!s.text.is_empty(), |ui| check(ui, &t, s.done, 20.0)).inner.clicked();
                let edited = inline(ui, &s.text, &format!("Priority {}", i + 1), FontId::proportional(15.0), if s.done { t.muted() } else { t.text }, ui.available_width());
                if toggled || edited.is_some() { changes.push((i, edited, toggled)); }
            });
            if i < 2 { ui.separator(); }
        }
    });
    for (i, text, toggled) in changes {
        app.update_day(&k, |d| { if let Some(v) = text { d.top3[i].text = v; } if toggled { d.top3[i].done = !d.top3[i].done; } });
    }
}

fn plan(ui: &mut Ui, app: &mut App) {
    let t = app.theme;
    let k = app.day();
    let items = app.data.items_on(&k);
    let next_id = app.data.next_up(&k, dates::minutes_now()).map(|i| i.id);
    let trailing = format!("{} of {}", items.iter().filter(|i| i.is_done(&k)).count(), items.len());
    let mut buf = app.input("plan");
    let (mut toggle, mut edit, mut add) = (None, None, None);
    card(ui, &t, "Today's plan", "📋", &trailing, false, |ui| {
        if items.is_empty() { ui.label(body("Your day is clear. Add something below — try “lunch with Sam 1pm”.", 12.0, t.muted())); }
        for (title, lo, hi) in [("Anytime", -2, -1), ("Morning", 0, 720), ("Afternoon", 720, 1020), ("Evening", 1020, 9999)] {
            let sec: Vec<_> = items.iter().filter(|i| { let m = i.time.unwrap_or(-2); m >= lo && m < hi }).collect();
            if sec.is_empty() { continue; }
            section(ui, &t, title);
            for it in sec {
                let done = it.is_done(&k);
                let r = ui.horizontal(|ui| {
                    ui.add_sized([56.0, 18.0], egui::Label::new(mono(it.time.map(dates::time_label).unwrap_or("—".into()), 10.0, t.muted())));
                    let (dot, _) = ui.allocate_exact_size(vec2(10.0, 18.0), Sense::hover());
                    if done { ui.painter().circle_filled(dot.center(), 4.0, Theme::alpha(t.text, 0.35)); }
                    else if Some(&it.id) == next_id.as_ref() { ui.painter().circle_filled(dot.center(), 4.0, t.accent); }
                    else { ui.painter().circle_stroke(dot.center(), 3.5, Stroke::new(1.5, t.accent)); }
                    ui.vertical(|ui| {
                        let mut title = bold(&it.title, 14.0, if done { t.muted() } else { t.text });
                        if done { title = title.strikethrough(); }
                        ui.label(title);
                        let sub: Vec<String> = [it.duration.map(dates::duration_label), (!it.repeat_days.is_empty()).then(|| "repeats".into()), Some(it.span_label()).filter(|s| !s.is_empty())].into_iter().flatten().collect();
                        if !sub.is_empty() { ui.label(body(sub.join(" · "), 11.0, t.muted())); }
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| if check(ui, &t, done, 20.0).clicked() { toggle = Some(it.id.clone()); });
                }).response;
                if r.interact(Sense::click()).double_clicked() { edit = Some(it.clone()); }
                r.context_menu(|ui| { if ui.button("Edit…").clicked() { edit = Some(it.clone()); ui.close(); } });
            }
        }
        if let Some(v) = entry(ui, &mut buf, "Add to today: lunch with Sam 1pm") { add = Some(v); }
    });
    app.put_input("plan", buf);
    if let Some(id) = toggle { app.toggle_item(&id, &k); }
    if let Some(it) = edit { app.editor = Some(Editor::Item(it)); }
    if let Some(v) = add { app.add_entry(&v, None, Some(&k), true); }
}

fn water(ui: &mut Ui, app: &mut App) {
    let t = app.theme;
    let k = app.day();
    let goal = app.data.prefs.water_goal.max(1);
    let n = app.data.day(&k).water;
    let mut set = None;
    card(ui, &t, "Water", "💧", &format!("goal {goal}"), false, |ui| {
        ui.horizontal(|ui| {
            let (rect, resp) = ui.allocate_exact_size(vec2(58.0, 96.0), Sense::click());
            let p = ui.painter();
            p.rect_filled(rect, 10.0, Theme::alpha(t.text, 0.06));
            let fill = (n as f32 / goal as f32).clamp(0.0, 1.0);
            if fill > 0.0 { p.rect_filled(Rect::from_min_max(Pos2::new(rect.min.x, rect.max.y - rect.height() * fill), rect.max), 10.0, t.accent); }
            p.rect_stroke(rect, 10.0, Stroke::new(1.5, Theme::alpha(t.text, 0.3)), egui::StrokeKind::Inside);
            if resp.on_hover_text("Add a glass").clicked() { set = Some(n + 1); }
            ui.add_space(8.0);
            ui.vertical(|ui| {
                big_number(ui, &t, &n.to_string(), &format!("/{goal}"), 48.0);
                dots(ui, &t, &(0..goal.min(12)).map(|i| Some(i < n)).collect::<Vec<_>>(), None);
                ui.horizontal(|ui| {
                    if round_btn(ui, &t, "−", false, 32.0).clicked() { set = Some(n - 1); }
                    if round_btn(ui, &t, "+", true, 32.0).clicked() { set = Some(n + 1); }
                });
            });
        });
    });
    if let Some(v) = set { app.update_day(&k, |d| d.water = v.clamp(0, 40)); }
}

/// Past 7 nights ending today, hours over each bar, a dashed line at the week's average; "before" = the 7 nights before.
fn sleep(ui: &mut Ui, app: &mut App) {
    let t = app.theme;
    let k = app.day();
    let d = &app.data;
    let v = d.day(&k).sleep;
    let goal = d.prefs.sleep_goal;
    let nights: Vec<(String, Option<f64>)> = (0..7).map(|i| { let day = dates::add(i - 6, &k); let h = d.day(&day).sleep; (day, h) }).collect();
    let avg = d.sleep_average(&k);
    let before = d.sleep_average(&dates::add(-7, &k));
    let trailing = match (avg, before) {
        (Some(a), Some(b)) => format!("week avg {a:.1}h · before {b:.1}h"),
        (Some(a), None) => format!("week avg {a:.1}h"),
        _ => "last night".into(),
    };
    let mut set = None;
    card(ui, &t, "Sleep", "🌙", &trailing, false, |ui| {
        ui.horizontal(|ui| {
            big_number(ui, &t, &v.map(|x| if x.fract() == 0.0 { format!("{}", x as i32) } else { format!("{x:.1}") }).unwrap_or("–".into()), "h", 48.0);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if round_btn(ui, &t, "+", true, 32.0).clicked() { set = Some(v.unwrap_or(goal - 0.5) + 0.5); }
                if round_btn(ui, &t, "−", false, 32.0).clicked() { set = Some(v.unwrap_or(goal) - 0.5); }
            });
        });
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 100.0), Sense::hover());
        let p = ui.painter();
        let bw = (rect.width() - 6.0 * 7.0) / 7.0;
        let (top, base) = (rect.min.y + 14.0, rect.min.y + 80.0);
        let y_of = |h: f64| base - (base - top) * (h.min(12.0) as f32 / 12.0);
        for (i, (day, h)) in nights.iter().enumerate() {
            let x = rect.min.x + i as f32 * (bw + 7.0);
            let hv = h.unwrap_or(0.0);
            let r = Rect::from_min_max(Pos2::new(x, y_of(hv).min(base - 6.0)), Pos2::new(x + bw, base));
            p.rect_filled(r, 5.0, if *day == k { t.accent } else { Theme::alpha(t.text, if hv > 0.0 { 0.28 } else { 0.08 }) });
            if let Some(h) = h { p.text(Pos2::new(x + bw / 2.0, r.min.y - 7.0), Align2::CENTER_CENTER, format!("{h:.1}"), FontId::monospace(9.0), t.muted()); }
            let wd = dates::weekday(day) as usize - 1;
            p.text(Pos2::new(x + bw / 2.0, rect.max.y - 7.0), Align2::CENTER_CENTER, &dates::WEEKDAY_SHORT[wd][..1], FontId::monospace(9.0), if *day == k { t.text } else { t.muted() });
        }
        if let Some(a) = avg {
            let y = y_of(a);
            let mut x = rect.min.x;
            while x < rect.max.x { p.line_segment([Pos2::new(x, y), Pos2::new((x + 5.0).min(rect.max.x), y)], Stroke::new(1.2, t.accent)); x += 9.0; }
        }
    });
    if let Some(x) = set { app.update_day(&k, |d| d.sleep = Some(x.clamp(0.0, 16.0))); }
}

/// Projects (often created by the Claude assistant): progress, the current task; click a task to move it todo → doing → done.
fn projects(ui: &mut Ui, app: &mut App) {
    let t = app.theme;
    let live: Vec<Project> = app.data.projects.iter().filter(|p| !p.deleted).cloned().collect();
    let mut buf = app.input("project");
    let (mut cycle, mut add_task, mut remove, mut add) = (None, None, None, None);
    let mut task_bufs: Vec<(String, String)> = live.iter().map(|p| (p.id.clone(), app.input(&format!("ptask:{}", p.id)))).collect();
    card(ui, &t, "Projects", "◆", &format!("{} active", live.len()), false, |ui| {
        if live.is_empty() { ui.label(body("No projects yet. Add one below, or ask Claude in Me → Claude to plan one for you.", 13.0, t.muted())); }
        for (pi, pr) in live.iter().enumerate() {
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.label(bold(&pr.name, 15.0, t.text));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.add(egui::Button::new(body("Remove", 11.0, t.muted())).frame(false)).clicked() { remove = Some(pr.id.clone()); }
                    ui.label(mono(format!("{}/{} done", pr.done(), pr.tasks.len()), 10.0, t.muted()));
                });
            });
            bar(ui, &t, pr.progress(), 6.0);
            if let Some(c) = pr.current() { ui.label(body(format!("Now: {}", c.title), 12.0, t.accent)); }
            ui.horizontal_wrapped(|ui| {
                for task in &pr.tasks {
                    let (mark, color) = match task.status.as_str() { "done" => ("✓ ", t.muted()), "doing" => ("▶ ", t.accent), _ => ("○ ", t.text) };
                    let label = if task.status == "done" { body(format!("{mark}{}", task.title), 12.0, color).strikethrough() } else { body(format!("{mark}{}", task.title), 12.0, color) };
                    if ui.add(egui::Button::new(label).corner_radius(8.0)).on_hover_text("Click: todo → doing → done").clicked() { cycle = Some((pr.id.clone(), task.id.clone())); }
                }
            });
            if let Some(v) = entry(ui, &mut task_bufs[pi].1, "Add a task") { add_task = Some((pr.id.clone(), v)); }
            ui.add_space(6.0);
        }
        if let Some(v) = entry(ui, &mut buf, "New project name") { add = Some(v); }
    });
    app.put_input("project", buf);
    for (id, b) in task_bufs { app.put_input(&format!("ptask:{id}"), b); }
    if let Some(name) = add { app.mutate(|d| d.projects.push(Project { name, ..Default::default() })); }
    if let Some((pid, title)) = add_task { app.mutate(|d| upd(&mut d.projects, &pid, |p| p.tasks.push(ProjectTask { title, ..Default::default() }))); }
    if let Some(id) = remove { app.mutate(|d| upd(&mut d.projects, &id, |p| p.deleted = true)); }
    if let Some((pid, tid)) = cycle {
        app.mutate(|d| upd(&mut d.projects, &pid, |p| if let Some(x) = p.tasks.iter_mut().find(|x| x.id == tid) {
            x.status = match x.status.as_str() { "todo" => "doing", "doing" => "done", _ => "todo" }.into();
        }));
    }
}

fn move_card(ui: &mut Ui, app: &mut App) {
    let t = app.theme;
    let k = app.day();
    let goal = app.data.prefs.move_goal.max(1);
    let mins: i32 = app.data.day(&k).move_.iter().sum();
    let mut act: Option<i32> = None; // Some(n) add, Some(0) undo
    card(ui, &t, "Move", "🚶", &format!("goal {goal} min"), false, |ui| {
        ui.horizontal(|ui| {
            let (rect, _) = ui.allocate_exact_size(vec2(96.0, 96.0), Sense::hover());
            ring_at(ui.painter(), &t, rect, mins as f32 / goal as f32, 9.0);
            ui.painter().text(rect.center() - vec2(0.0, 5.0), Align2::CENTER_CENTER, mins.to_string(), FontId::new(30.0, egui::FontFamily::Name("display".into())), t.text);
            ui.painter().text(rect.center() + vec2(0.0, 16.0), Align2::CENTER_CENTER, "min", FontId::monospace(9.0), t.muted());
            ui.add_space(10.0);
            ui.vertical(|ui| {
                if wide_btn(ui, &t, "+ 10", true).clicked() { act = Some(10); }
                if wide_btn(ui, &t, "+ 5", false).clicked() { act = Some(5); }
                ui.vertical_centered(|ui| if ui.add_enabled(mins > 0, egui::Button::new(body("Undo", 12.0, t.muted())).frame(false)).clicked() { act = Some(0); });
            });
        });
    });
    match act { Some(0) => app.update_day(&k, |d| { d.move_.pop(); }), Some(n) => app.update_day(&k, |d| d.move_.push(n)), None => {} }
}

fn habits(ui: &mut Ui, app: &mut App) {
    let t = app.theme;
    let k = app.day();
    let habits: Vec<Habit> = app.data.live_habits().into_iter().cloned().collect();
    let due: Vec<_> = habits.iter().filter(|h| h.is_due(&k)).collect();
    let trailing = format!("{}/{} today", due.iter().filter(|h| h.done_on(&k)).count(), due.len());
    let week: Vec<String> = (0..7).map(|i| dates::add(i, &dates::week_start(&k))).collect();
    let mut buf = app.input("habit");
    let (mut toggle, mut edit, mut add) = (None, None, None);
    card(ui, &t, "Habits", "🔁", &trailing, false, |ui| {
        for h in &habits {
            let r = ui.horizontal(|ui| {
                if check(ui, &t, h.done_on(&k), 20.0).clicked() { toggle = Some(h.id.clone()); }
                ui.vertical(|ui| {
                    ui.label(bold(&h.name, 14.0, if h.is_due(&k) { t.text } else { t.muted() }));
                    if h.days.len() < 7 { ui.label(body(h.days.iter().map(|d| dates::WEEKDAY_SHORT[*d as usize - 1]).collect::<Vec<_>>().join(" "), 11.0, t.muted())); }
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.add_sized([32.0, 16.0], egui::Label::new(mono(format!("{}d", h.streak(&k)), 10.0, t.muted())));
                    dots(ui, &t, &week.iter().map(|d| h.is_due(d).then(|| h.done_on(d))).collect::<Vec<_>>(), week.iter().position(|d| *d == k));
                });
            }).response;
            if r.interact(Sense::click()).double_clicked() { edit = Some(h.clone()); }
            r.context_menu(|ui| { if ui.button("Edit…").clicked() { edit = Some(h.clone()); ui.close(); } });
        }
        ui.label(body("Double-click a habit to choose the days it counts", 10.0, Theme::alpha(t.muted(), 0.7)));
        if let Some(v) = entry(ui, &mut buf, "New habit — e.g. Stretch 5 minutes") { add = Some(v); }
    });
    app.put_input("habit", buf);
    if let Some(id) = toggle { app.toggle_habit(&id, &k); }
    if let Some(h) = edit { app.editor = Some(Editor::Habit(h)); }
    if let Some(v) = add { app.mutate(|d| d.habits.push(Habit { name: parser::capitalized(&v), ..Default::default() })); }
}

fn reading(ui: &mut Ui, app: &mut App) {
    let t = app.theme;
    let k = app.day();
    let goal = app.data.prefs.reading_goal.max(1);
    let pages = app.data.day(&k).pages;
    let book = app.data.prefs.book.clone();
    let (mut set, mut new_book) = (None, None);
    card(ui, &t, "Reading", "📖", &format!("{goal} pages a day"), false, |ui| {
        new_book = inline(ui, &book, "What are you reading?", FontId::new(16.0, egui::FontFamily::Name("bold".into())), t.text, ui.available_width());
        big_number(ui, &t, &pages.to_string(), &format!("/{goal} pages"), 48.0);
        bar(ui, &t, pages as f32 / goal as f32, 5.0);
        ui.horizontal(|ui| {
            if round_btn(ui, &t, "−", false, 32.0).clicked() { set = Some(pages - 1); }
            if round_btn(ui, &t, "+", true, 32.0).clicked() { set = Some(pages + 1); }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if chip(ui, &t, "+10").clicked() { set = Some(pages + 10); }
                if chip(ui, &t, "+5").clicked() { set = Some(pages + 5); }
            });
        });
    });
    if let Some(b) = new_book { app.update_prefs(|p| p.book = b); }
    if let Some(v) = set { app.update_day(&k, |d| d.pages = v.clamp(0, 2000)); }
}

fn checkin(ui: &mut Ui, app: &mut App) {
    let t = app.theme;
    let k = app.day();
    let day = app.data.day(&k);
    let (mut mood, mut energy) = (None, None);
    card(ui, &t, "Check-in", "❤", "10 seconds", false, |ui| {
        section(ui, &t, "Mood");
        ui.columns(5, |cols| {
            for (i, face) in ["😞", "🙁", "😐", "🙂", "😄"].iter().enumerate() {
                let v = i as i32 + 1;
                let sel = day.mood == Some(v);
                let b = egui::Button::new(egui::RichText::new(*face).size(20.0)).fill(if sel { Theme::alpha(t.accent, 0.3) } else { t.faint() })
                    .stroke(Stroke::new(1.0, if sel { t.accent } else { egui::Color32::TRANSPARENT })).corner_radius(10.0).min_size(vec2(cols[i].available_width(), 38.0));
                if cols[i].add(b).clicked() { mood = Some(if sel { None } else { Some(v) }); }
            }
        });
        section(ui, &t, "Energy");
        ui.columns(5, |cols| {
            for i in 1..=5 {
                let (rect, resp) = cols[i - 1].allocate_exact_size(vec2(cols[i - 1].available_width(), 32.0), Sense::click());
                let h = 10.0 + i as f32 * 4.0;
                cols[i - 1].painter().rect_filled(Rect::from_min_max(Pos2::new(rect.min.x, rect.max.y - h), rect.max), 5.0,
                    if i as i32 <= day.energy.unwrap_or(0) { t.accent } else { Theme::alpha(t.text, 0.12) });
                if resp.clicked() { energy = Some(if day.energy == Some(i as i32) { None } else { Some(i as i32) }); }
            }
        });
    });
    if let Some(m) = mood { app.update_day(&k, |d| d.mood = m); }
    if let Some(e) = energy { app.update_day(&k, |d| d.energy = e); }
}

fn list(ui: &mut Ui, app: &mut App) {
    let t = app.theme;
    let mut items: Vec<ListItem> = app.data.list.iter().filter(|x| !x.deleted).cloned().collect();
    items.sort_by_key(|x| (x.done, x.created_at));
    let open = items.iter().filter(|x| !x.done).count();
    let mut buf = app.input("list");
    let (mut toggle, mut delete, mut schedule, mut add, mut clear) = (None, None, None, None, false);
    card(ui, &t, "The List", "☰", &format!("{open} open"), false, |ui| {
        if items.is_empty() { ui.label(body("Things without a date land here.", 12.0, t.muted())); }
        for it in &items {
            let r = ui.horizontal(|ui| {
                if check(ui, &t, it.done, 20.0).clicked() { toggle = Some(it.id.clone()); }
                let mut l = body(&it.title, 14.0, if it.done { t.muted() } else { t.text });
                if it.done { l = l.strikethrough(); }
                ui.label(l);
            }).response;
            r.context_menu(|ui| {
                if ui.button("Schedule for today").clicked() { schedule = Some(it.clone()); ui.close(); }
                if ui.button("Delete").clicked() { delete = Some(it.id.clone()); ui.close(); }
            });
        }
        ui.horizontal(|ui| {
            if items.iter().any(|x| x.done) && ui.add(egui::Button::new(body("Clear done", 11.0, t.muted())).frame(false)).clicked() { clear = true; }
        });
        if let Some(v) = entry(ui, &mut buf, "Add to the list") { add = Some(v); }
    });
    app.put_input("list", buf);
    let k = app.day();
    if let Some(id) = toggle { app.mutate(|d| upd(&mut d.list, &id, |x| x.done = !x.done)); }
    if let Some(id) = delete { app.mutate(|d| upd(&mut d.list, &id, |x| x.deleted = true)); }
    if let Some(it) = schedule { app.mutate(|d| { d.items.push(PlanItem { title: it.title.clone(), date: Some(k.clone()), ..Default::default() }); upd(&mut d.list, &it.id, |x| x.deleted = true); }); }
    if let Some(v) = add { app.mutate(|d| d.list.push(ListItem { title: parser::capitalized(&v), ..Default::default() })); }
    if clear { app.mutate(|d| for x in d.list.iter_mut().filter(|x| x.done && !x.deleted) { x.deleted = true; x.touch(); }); }
}

fn streaks(ui: &mut Ui, app: &mut App) {
    let t = app.theme;
    let k = app.day();
    let streaks: Vec<Streak> = app.data.streaks.iter().filter(|s| !s.deleted).cloned().collect();
    let mut buf = app.input("streak");
    let (mut reset, mut delete, mut add) = (None, None, None);
    card(ui, &t, "Streaks", "🔥", "days since", false, |ui| {
        if streaks.is_empty() { ui.label(body("Count the days since you quit something.", 12.0, t.muted())); }
        for s in &streaks {
            let r = ui.horizontal(|ui| {
                ui.add_sized([46.0, 34.0], egui::Label::new(display(dates::days_between(&s.start, &k).max(0).to_string(), 34.0, t.accent)));
                ui.vertical(|ui| {
                    ui.label(bold(&s.name, 14.0, t.text));
                    ui.label(body(format!("since {}", dates::date(&s.start).map(|d| d.format("%b %-d").to_string()).unwrap_or(s.start.clone())), 11.0, t.muted()));
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if round_btn(ui, &t, "↺", false, 28.0).on_hover_text("Reset to today (right-click to delete)").double_clicked() { reset = Some(s.id.clone()); }
                });
            }).response;
            r.context_menu(|ui| {
                if ui.button("Reset to today").clicked() { reset = Some(s.id.clone()); ui.close(); }
                if ui.button("Delete").clicked() { delete = Some(s.id.clone()); ui.close(); }
            });
        }
        if !streaks.is_empty() { ui.label(body("Double-click ↺ to reset", 10.0, Theme::alpha(t.muted(), 0.7))); }
        if let Some(v) = entry(ui, &mut buf, "Quit something — e.g. No sugar") { add = Some(v); }
    });
    app.put_input("streak", buf);
    if let Some(id) = reset { let k2 = k.clone(); app.mutate(|d| upd(&mut d.streaks, &id, |x| x.start = k2)); }
    if let Some(id) = delete { app.mutate(|d| upd(&mut d.streaks, &id, |x| x.deleted = true)); }
    if let Some(v) = add { app.mutate(|d| d.streaks.push(Streak { name: parser::capitalized(&v), start: k.clone(), ..Default::default() })); }
}

fn oneline(ui: &mut Ui, app: &mut App) {
    let t = app.theme;
    let k = app.day();
    let line = app.data.day(&k).line;
    let mut past: Vec<DayLog> = app.data.days.iter().filter(|d| d.id < k && !d.line.is_empty()).cloned().collect();
    past.sort_by(|a, b| b.id.cmp(&a.id));
    let anniv: Vec<DayLog> = past.iter().filter(|d| d.id[5..] == k[5..]).cloned().collect();
    let written = past.len() + if line.is_empty() { 0 } else { 1 };
    let mut new_line = None;
    card(ui, &t, "One line a day", "✏", &format!("{written} written"), false, |ui| {
        let mut s = line.clone();
        let r = ui.add(egui::TextEdit::multiline(&mut s).hint_text("One line about today…").desired_rows(2).desired_width(f32::INFINITY).font(FontId::proportional(15.0)).margin(vec2(12.0, 10.0)));
        if r.changed() { new_line = Some(s); }
        for log in anniv.iter().chain(past.iter().filter(|p| !anniv.contains(p))).take(3) {
            let is_anniv = anniv.contains(log);
            ui.horizontal(|ui| {
                let label = if is_anniv { log.id[..4].to_string() } else { dates::date(&log.id).map(|d| d.format("%b %-d").to_string()).unwrap_or_default() };
                ui.add_sized([56.0, 16.0], egui::Label::new(mono(label, 10.0, if is_anniv { t.accent } else { t.muted() })));
                ui.label(body(&log.line, 13.0, Theme::alpha(t.text, 0.8)));
            });
        }
    });
    if let Some(v) = new_line { app.update_day(&k, |d| d.line = v); }
}

pub fn tracker_card(ui: &mut Ui, app: &mut App, tr: &Tracker) {
    let t = app.theme;
    let key = dates::period_key(tr.period, &app.day());
    let e = tr.entries.get(&key).cloned().unwrap_or_default();
    let period = match tr.period { TrackerPeriod::Day => "today", TrackerPeriod::Week => "this week", TrackerPeriod::Month => "this month" };
    let trailing = if tr.kind == TrackerKind::Checklist { format!("{}/{} {period}", e.checks.iter().filter(|c| **c < tr.items.len()).count(), tr.items.len()) } else { period.to_string() };
    let icon = match tr.kind { TrackerKind::Checklist => "☑", TrackerKind::Counter => "±", TrackerKind::Number => "#", TrackerKind::Text => "❝" };
    let fmt = |v: f64| if v.fract() == 0.0 { format!("{}", v as i64) } else { format!("{v:.1}") };
    let mut new_entry: Option<TrackerEntry> = None;
    let mut edit = false;
    card(ui, &t, &tr.name, icon, &trailing, false, |ui| {
        match tr.kind {
            TrackerKind::Checklist => {
                if tr.items.is_empty() { ui.label(body("No items yet — edit the card to add some.", 12.0, t.muted())); }
                for (i, item) in tr.items.iter().enumerate() {
                    let on = e.checks.contains(&i);
                    ui.horizontal(|ui| {
                        if check(ui, &t, on, 20.0).clicked() {
                            let mut en = e.clone();
                            if on { en.checks.retain(|c| *c != i) } else { en.checks.push(i) }
                            new_entry = Some(en);
                        }
                        let mut l = body(item, 14.0, if on { t.muted() } else { t.text });
                        if on { l = l.strikethrough(); }
                        ui.label(l);
                    });
                }
            }
            TrackerKind::Counter => {
                ui.horizontal(|ui| {
                    big_number(ui, &t, &fmt(e.value), &tr.goal.map(|g| format!("/{} {}", fmt(g), tr.unit)).unwrap_or(tr.unit.clone()), 44.0);
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if round_btn(ui, &t, "+", true, 32.0).clicked() { new_entry = Some(TrackerEntry { value: e.value + 1.0, ..e.clone() }); }
                        if round_btn(ui, &t, "−", false, 32.0).clicked() { new_entry = Some(TrackerEntry { value: (e.value - 1.0).max(0.0), ..e.clone() }); }
                    });
                });
                if let Some(g) = tr.goal.filter(|g| *g > 0.0) { bar(ui, &t, (e.value / g) as f32, 5.0); }
            }
            TrackerKind::Number => {
                ui.horizontal(|ui| {
                    let mut v = e.value;
                    if ui.add(egui::DragValue::new(&mut v).speed(0.1)).changed() { new_entry = Some(TrackerEntry { value: v, ..e.clone() }); }
                    ui.label(mono(&tr.unit, 13.0, t.muted()));
                });
                if let Some(g) = tr.goal.filter(|g| *g > 0.0) { bar(ui, &t, (e.value / g) as f32, 5.0); }
            }
            TrackerKind::Text => {
                let mut s = e.text.clone();
                if ui.add(egui::TextEdit::multiline(&mut s).hint_text("Write something…").desired_rows(2).desired_width(f32::INFINITY)).changed() {
                    new_entry = Some(TrackerEntry { text: s, ..e.clone() });
                }
            }
        }
        if ui.add(egui::Button::new(body("Edit card", 11.0, t.muted())).frame(false)).clicked() { edit = true; }
    });
    if let Some(en) = new_entry { let id = tr.id.clone(); app.mutate(|d| upd(&mut d.trackers, &id, |x| { x.entries.insert(key, en); })); }
    if edit { app.editor = Some(Editor::Tracker(tr.clone(), false)); }
}
