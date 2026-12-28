//! Looking back: Today's day navigator and Day record, the Habits check grid, and the Year tab's year switcher + numbers.
use crate::app::{upd, App};
use crate::dates;
use crate::ui::*;
use egui::{vec2, Align, Layout, Sense, Stroke, Ui};

/// ‹ Yesterday · date · Next › · Back to today. Every Today card then reads and writes `app.day()`.
pub fn day_nav(ui: &mut Ui, app: &mut App) {
    let t = app.theme;
    let (real, k) = (app.today(), app.day());
    let past = k < real;
    let mut go: Option<String> = None;
    ui.horizontal(|ui| {
        if ui.button(if past { "‹ Previous" } else { "‹ Yesterday" }).clicked() { go = Some(dates::add(-1, &k)); }
        let label = if past { dates::date(&k).map(|d| d.format("%A, %b %-d").to_string()).unwrap_or(k.clone()) } else { "Today".into() };
        ui.label(bold(label, 15.0, t.text));
        if past {
            if ui.button("Next ›").clicked() { go = Some(dates::add(1, &k)); }
            if accent_btn(ui, &t, "Back to today", true).clicked() { go = Some(real.clone()); }
            ui.label(body("Looking back: changes are saved to this day.", 11.0, t.muted()));
        }
    });
    if let Some(x) = go { app.view_day = (x < real).then_some(x); }
    ui.add_space(6.0);
}

/// What was added and done on the day Today is showing.
pub fn record_card(ui: &mut Ui, app: &mut App) {
    let t = app.theme;
    let k = app.day();
    let r = app.data.record(&k);
    let l = &r.log;
    let mut facts: Vec<String> = vec![];
    if l.water > 0 { facts.push(format!("{} glasses of water", l.water)); }
    if let Some(s) = l.sleep { facts.push(format!("{s}h sleep")); }
    if !l.move_.is_empty() { facts.push(format!("{} min moving", l.move_.iter().sum::<i32>())); }
    if l.pages > 0 { facts.push(format!("{} pages read", l.pages)); }
    let trailing = if k == app.today() { "today so far".to_string() } else { dates::date(&k).map(|d| d.format("%b %-d").to_string()).unwrap_or_default() };
    card(ui, &t, "Day record", "🗂", &trailing, false, |ui| {
        let empty = facts.is_empty() && r.done.is_empty() && r.added_items.is_empty() && r.added_list.is_empty() && r.added_notes.is_empty();
        if empty { ui.label(body("Nothing recorded for this day yet.", 12.0, t.muted())); }
        if !facts.is_empty() { ui.label(body(facts.join(" · "), 12.0, t.text)); }
        for (title, xs) in [("Done", &r.done), ("Added to the plan", &r.added_items), ("Added to The List", &r.added_list), ("Notes written", &r.added_notes)] {
            if xs.is_empty() { continue; }
            ui.label(caps(title, 9.0, t.muted()));
            for x in xs { ui.label(body(format!("· {x}"), 12.0, t.text)); }
        }
        if !l.line.is_empty() { ui.label(caps("One line", 9.0, t.muted())); ui.label(body(&l.line, 12.0, t.text)); }
    });
}

/// Habits tab: habits down the side, the week's days across; a filled box = that habit done that day.
pub fn habits(ui: &mut Ui, app: &mut App) {
    let t = app.theme;
    let real = app.today();
    let start = app.habit_week.clone().unwrap_or_else(|| dates::week_start(&real));
    let days: Vec<String> = (0..7).map(|i| dates::add(i, &start)).collect();
    let hs: Vec<_> = app.data.live_habits().into_iter().cloned().collect();
    let reorder_id = egui::Id::unique("habit-reorder");
    let mut reorder: bool = ui.ctx().data(|m| m.get_temp(reorder_id)).unwrap_or(false);
    let mut shift: Option<(String, i64)> = None;
    let mut toggle: Option<(String, String)> = None;
    let mut week: Option<Option<String>> = None;
    egui::ScrollArea::vertical().auto_shrink([false; 2]).show(ui, |ui| {
        card(ui, &t, "Habit checks", "✔", "", false, |ui| {
            ui.horizontal(|ui| {
                if ui.button("‹").clicked() { week = Some(Some(dates::add(-7, &start))); }
                let f = |k: &str| dates::date(k).map(|d| d.format("%b %-d").to_string()).unwrap_or_default();
                ui.label(bold(format!("{} – {}", f(&days[0]), f(&days[6])), 14.0, t.text));
                if ui.add_enabled(app.habit_week.is_some(), egui::Button::new("›")).clicked() {
                    let n = dates::add(7, &start); week = Some((n < dates::week_start(&real)).then_some(n));
                }
                if app.habit_week.is_some() && accent_btn(ui, &t, "This week", true).clicked() { week = Some(None); }
                if hs.len() > 1 {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if accent_btn(ui, &t, if reorder { "✓ Done" } else { "⇅ Reorder" }, reorder).on_hover_text("Change the order of your habits").clicked() { reorder = !reorder; }
                    });
                }
            });
            if hs.is_empty() { ui.label(body("No habits yet. Add them on Today in the Habits card.", 12.0, t.muted())); return; }
            egui::Grid::new("habit-grid").spacing(vec2(8.0, 8.0)).show(ui, |ui| {
                ui.label("");
                for k in &days {
                    ui.vertical_centered(|ui| {
                        let c = if *k == real { t.accent } else { t.muted() };
                        ui.label(caps(dates::WEEKDAY_SHORT[dates::weekday(k) as usize - 1], 9.0, c));
                        ui.label(display(k[8..].trim_start_matches('0'), 20.0, c));
                    });
                }
                ui.end_row();
                for h in &hs {
                    ui.horizontal(|ui| {
                    if reorder {
                        let i = hs.iter().position(|x| x.id == h.id).unwrap_or(0);
                        ui.vertical(|ui| {
                            if ui.add_enabled(i > 0, egui::Button::new("▲").small()).on_hover_text(format!("Move {} up", h.name)).clicked() { shift = Some((h.id.clone(), -1)); }
                            if ui.add_enabled(i + 1 < hs.len(), egui::Button::new("▼").small()).on_hover_text(format!("Move {} down", h.name)).clicked() { shift = Some((h.id.clone(), 1)); }
                        });
                        ui.label(display((i + 1).to_string(), 22.0, t.accent));
                    }
                    ui.vertical(|ui| {
                        ui.label(bold(&h.name, 13.0, t.text));
                        let due = days.iter().filter(|k| h.is_due(k) && k.as_str() <= real.as_str()).count();
                        ui.label(body(format!("{}/{} this week", days.iter().filter(|k| h.done_on(k)).count(), due), 10.0, t.muted()));
                    });
                    });
                    for k in &days {
                        let (on, due, future) = (h.done_on(k), h.is_due(k), k.as_str() > real.as_str());
                        let (rect, resp) = ui.allocate_exact_size(vec2(40.0, 40.0), if future { Sense::hover() } else { Sense::click() });
                        let p = ui.painter();
                        let alpha = if future { 0.2 } else if due || on { 1.0 } else { 0.35 };
                        let fill = if on { t.accent } else { crate::theme::Theme::alpha(t.text, 0.08) };
                        p.rect_filled(rect, 9.0, fill.gamma_multiply(alpha));
                        p.rect_stroke(rect, 9.0, Stroke::new(if *k == real { 2.0 } else { 1.0 }, if *k == real { t.accent } else { crate::theme::Theme::alpha(t.text, 0.12) }), egui::StrokeKind::Inside);
                        if on { p.text(rect.center(), egui::Align2::CENTER_CENTER, "✓", egui::FontId::proportional(20.0), egui::Color32::WHITE); }
                        if resp.clicked() { toggle = Some((h.id.clone(), k.clone())); }
                    }
                    ui.end_row();
                }
            });
            ui.label(body(if reorder { "Use the arrows to rank your habits. The order is used everywhere, Today and widgets too." }
                          else { "Click a box to mark that habit done on that day. Faded boxes are days it isn't scheduled." }, 11.0, t.muted()));
        });
    });
    ui.ctx().data_mut(|m| m.insert_temp(reorder_id, reorder));
    if let Some((id, d)) = shift { app.move_habit(&id, d); }
    if let Some(w) = week { app.habit_week = w; }
    if let Some((id, k)) = toggle {
        app.mutate(|d| upd(&mut d.habits, &id, |h| { if let Some(i) = h.done_dates.iter().position(|x| *x == k) { h.done_dates.remove(i); } else { h.done_dates.push(k.clone()); } }));
    }
}

/// Year tab header: step to past years; for past and current years, that year in numbers.
pub fn year_header(ui: &mut Ui, app: &mut App) {
    let t = app.theme;
    let plan = app.data.plan_year();
    let y = app.view_year.unwrap_or(plan);
    let mut set: Option<Option<i32>> = None;
    ui.horizontal(|ui| {
        if ui.button(format!("‹ {}", y - 1)).clicked() { set = Some(Some(y - 1)); }
        ui.label(display(y.to_string(), 28.0, t.text));
        if y < plan && ui.button(format!("{} ›", y + 1)).clicked() { set = Some((y + 1 != plan).then_some(y + 1)); }
        if app.view_year.is_some() && accent_btn(ui, &t, &format!("Back to {plan}"), true).clicked() { set = Some(None); }
    });
    if let Some(s) = set { app.view_year = s; }
    let cur: i32 = app.today()[..4].parse().unwrap_or(y);
    if y <= cur {
        let s = app.data.year_stats(y, &app.today());
        let items = [(s.active_days.to_string(), "days logged"), (format!("{}%", (s.avg_score * 100.0).round()), "avg day score"), (s.habit_checks.to_string(), "habit check-ins"),
            (s.items_done.to_string(), "plan items done"), (s.avg_sleep.map(|v| format!("{v:.1}")).unwrap_or("–".into()), "avg sleep (h)"), (s.water.to_string(), "glasses of water"),
            (s.pages.to_string(), "pages read"), (s.move_min.to_string(), "minutes moving"), (s.lines.to_string(), "one-liners written"), (format!("{}/{}", s.goals_done, s.goals), "goals completed")];
        card(ui, &t, &format!("{y} in numbers"), "#", if y < cur { "the year that was" } else { "so far" }, false, |ui| {
            ui.with_layout(Layout::left_to_right(Align::Min).with_main_wrap(true), |ui| {
                for (v, l) in &items {
                    ui.allocate_ui(vec2(150.0, 56.0), |ui| { ui.vertical(|ui| { ui.label(display(v, 28.0, t.text)); ui.label(body(*l, 11.0, t.muted())); }); });
                }
            });
        });
        ui.add_space(10.0);
    }
}
