//! Desktop widgets: small always-on-top borderless windows (Windows has no third-party widget API for plain desktop apps).
use crate::app::App;
use crate::dates;
use crate::theme::Theme;
use crate::ui::*;
use egui::{vec2, Align, Layout, Sense, ViewportBuilder, ViewportCommand, ViewportId};

pub fn show(ctx: &egui::Context, app: &mut App) {
    for (slot, id) in app.device.widgets.clone().into_iter().enumerate() {
        let (title, size) = match id.as_str() { "today" => ("Today", [300.0, 230.0]), "water" => ("Water", [200.0, 200.0]), "habits" => ("Habits", [300.0, 230.0]), "habitgraph" => ("Habit graph", [360.0, 200.0]), _ => ("Up next", [300.0, 230.0]) };
        let builder = ViewportBuilder::default().with_title(format!("Daylit · {title}")).with_inner_size(size).with_always_on_top()
            .with_decorations(false).with_resizable(false).with_taskbar(false)
            .with_position([40.0 + slot as f32 * 320.0, 60.0]); // initial spot; the user drags it from there
        let mut close = false;
        ctx.show_viewport_immediate(ViewportId::from_hash_of(("widget", &id)), builder, |ui, _| {
            let t = app.theme;
            egui::CentralPanel::default().frame(egui::Frame::new().fill(t.bg).inner_margin(14)).show(ui, |ui| {
                // Drag anywhere on the background to move the window.
                let bg = ui.interact(ui.max_rect(), egui::Id::unique(("drag", &id)), Sense::drag());
                if bg.drag_started() { ui.ctx().send_viewport_cmd(ViewportCommand::StartDrag); }
                ui.horizontal(|ui| {
                    ui.label(caps(title, 10.0, Theme::alpha(t.text, 0.6)));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| if ui.add(egui::Button::new(body("×", 14.0, t.muted())).frame(false)).on_hover_text("Close widget").clicked() { close = true; });
                });
                match id.as_str() { "today" => today(ui, app), "water" => water(ui, app), "habits" => habits(ui, app), "habitgraph" => habit_graph(ui, app), _ => upnext(ui, app) }
            });
            if ui.ctx().input(|i| i.viewport().close_requested()) { close = true; }
        });
        if close { app.update_device(|d| d.widgets.retain(|w| *w != id)); }
    }
}

fn today(ui: &mut egui::Ui, app: &mut App) {
    let t = app.theme;
    let k = app.today();
    let now = chrono::Local::now();
    let frac = app.data.score_fraction(&k);
    ui.horizontal(|ui| {
        ui.label(display(now.format("%b").to_string().to_uppercase(), 44.0, t.text));
        ui.label(display(now.format("%-d").to_string(), 44.0, t.accent));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let (r, _) = ui.allocate_exact_size(vec2(52.0, 52.0), Sense::hover());
            ring_at(ui.painter(), &t, r, frac, 6.0);
            ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, format!("{}%", (frac * 100.0) as i32), egui::FontId::proportional(12.0), t.text);
        });
    });
    match app.data.next_up(&k, dates::minutes_now()) {
        Some(n) => { section(ui, &t, "Next up"); ui.label(bold(format!("{}{}", n.title, n.time.map(|x| format!(" · {}", dates::time_label(x))).unwrap_or_default()), 13.0, t.text)); }
        None => { ui.label(body(app.data.day_status(&k), 12.0, t.muted())); }
    }
    let top: Vec<_> = app.data.day(&k).top3.into_iter().filter(|s| !s.text.is_empty()).collect();
    for s in top { ui.label(body(format!("{} {}", if s.done { "●" } else { "○" }, s.text), 12.0, if s.done { t.muted() } else { t.text })); }
}

fn water(ui: &mut egui::Ui, app: &mut App) {
    let t = app.theme;
    let k = app.today();
    let goal = app.data.prefs.water_goal.max(1);
    let n = app.data.day(&k).water;
    big_number(ui, &t, &n.to_string(), &format!("/{goal}"), 44.0);
    bar(ui, &t, n as f32 / goal as f32, 6.0);
    ui.add_space(8.0);
    let mut set = None;
    ui.horizontal(|ui| {
        if round_btn(ui, &t, "−", false, 32.0).clicked() { set = Some(n - 1); }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| if round_btn(ui, &t, "+", true, 40.0).clicked() { set = Some(n + 1); });
    });
    if let Some(v) = set { app.update_day(&k, |d| d.water = v.clamp(0, 40)); }
}

fn habits(ui: &mut egui::Ui, app: &mut App) {
    let t = app.theme;
    let k = app.today();
    let due: Vec<_> = app.data.live_habits().into_iter().filter(|h| h.is_due(&k)).cloned().collect();
    if due.is_empty() { ui.label(body("No habits due today", 12.0, t.muted())); }
    let mut toggle = None;
    for h in due.iter().take(6) {
        ui.horizontal(|ui| {
            if check(ui, &t, h.done_on(&k), 16.0).clicked() { toggle = Some(h.id.clone()); }
            ui.label(bold(&h.name, 13.0, t.text));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| ui.label(mono(format!("{}d", h.streak(&k)), 10.0, t.muted())));
        });
    }
    if let Some(id) = toggle { app.toggle_habit(&id, &k); }
}

/// GitHub-style graph: weeks as columns, Monday…Sunday down; the brighter a day, the more habits done.
fn habit_graph(ui: &mut egui::Ui, app: &mut App) {
    let t = app.theme;
    let k = app.today();
    let weeks = 18;
    let first = dates::add(-7 * (weeks - 1), &dates::week_start(&k));
    let checks: usize = app.data.live_habits().iter().map(|h| h.done_dates.iter().filter(|d| d.as_str() >= first.as_str() && d.as_str() <= k.as_str()).count()).sum();
    ui.label(mono(format!("{checks} check-ins"), 10.0, t.muted()));
    let gap = 3.0;
    let side = ((ui.available_width() - gap * (weeks as f32 - 1.0)) / weeks as f32).min((ui.available_height() - 18.0 - gap * 6.0) / 7.0).max(4.0);
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), side * 7.0 + gap * 6.0), Sense::hover());
    let p = ui.painter();
    for w in 0..weeks {
        for r in 0..7 {
            let day = dates::add(w * 7 + r, &first);
            if day.as_str() > k.as_str() { continue; }
            let c = egui::Rect::from_min_size(rect.min + vec2(w as f32 * (side + gap), r as f32 * (side + gap)), vec2(side, side));
            p.rect_filled(c, side * 0.25, shade(&t, app.data.habit_level(&day)));
            if day == k { p.rect_stroke(c, side * 0.25, egui::Stroke::new(1.0, Theme::alpha(t.text, 0.7)), egui::StrokeKind::Inside); }
        }
    }
    ui.horizontal(|ui| {
        ui.label(mono("Less", 9.0, t.muted()));
        for l in 0..5 { let (r, _) = ui.allocate_exact_size(vec2(9.0, 9.0), Sense::hover()); ui.painter().rect_filled(r, 2.0, shade(&t, l)); }
        ui.label(mono("More", 9.0, t.muted()));
    });
}

fn shade(t: &Theme, l: usize) -> egui::Color32 { if l == 0 { Theme::alpha(t.text, 0.09) } else { Theme::alpha(t.accent, [0.3, 0.5, 0.75, 1.0][l.min(4) - 1]) } }

fn upnext(ui: &mut egui::Ui, app: &mut App) {
    let t = app.theme;
    let k = app.today();
    let now = dates::minutes_now();
    let tomorrow = dates::add(1, &k);
    let rows: Vec<(&str, crate::model::PlanItem)> = app.data.items_on(&k).into_iter().filter(|i| !i.is_done(&k) && i.time.is_none_or(|x| x >= now)).map(|i| ("Today", i))
        .chain(app.data.items_on(&tomorrow).into_iter().map(|i| ("Tomorrow", i))).take(6).collect();
    if rows.is_empty() { ui.label(body("Nothing coming up", 12.0, t.muted())); }
    let mut last = "";
    for (day, it) in &rows {
        if *day != last { ui.label(caps(day, 9.0, if *day == "Today" { t.accent } else { t.muted() })); last = day; }
        ui.horizontal(|ui| {
            ui.add_sized([54.0, 16.0], egui::Label::new(mono(it.time.map(dates::time_label).unwrap_or("any".into()), 10.0, t.muted())));
            ui.label(bold(&it.title, 13.0, t.text));
        });
    }
}
