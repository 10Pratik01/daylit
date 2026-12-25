//! Week: Mon–Sun hour grid, now-line, navigation, upcoming chips, natural-language add.
use crate::app::{App, Editor};
use crate::dates;
use crate::model::*;
use crate::theme::Theme;
use crate::ui::*;
use egui::{vec2, Align, Align2, FontId, Layout, Pos2, Rect, Sense, Stroke, Ui};
use std::collections::HashMap;

const HOUR_H: f32 = 52.0;
const GUTTER: f32 = 52.0;
pub const COLLISION: egui::Color32 = egui::Color32::from_rgb(0xFF, 0x45, 0x3A);

/// Event being dragged: id, the day it started on, pointer travel so far (kept in egui memory between frames).
#[derive(Clone)]
struct EventDrag { id: String, day: String, offset: egui::Vec2 }

pub fn show(ui: &mut Ui, app: &mut App) {
    let t = app.theme;
    let k = app.today();
    let days: Vec<String> = (0..7).map(|i| dates::add(i, &app.week_start)).collect();
    // In another week, weekday words resolve inside that week.
    let r = if days.contains(&k) { k.clone() } else { app.week_start.clone() };
    let mut buf = app.input("week");
    let (mut nav, mut add, mut edit, mut create): (Option<i64>, Option<String>, Option<PlanItem>, Option<(String, i32)>) = (None, None, None, None);
    let mut this_week = false;
    let mut undo = false;
    let mut moved: Option<(String, String, String, i32)> = None; // id, from day, to day, minutes
    let drag_id = egui::Id::unique("week-event-drag");
    let mut drag: Option<EventDrag> = ui.ctx().data(|m| m.get_temp(drag_id));
    // Ctrl+Z (⌘Z on a Mac) undoes the last move, unless a text field has focus (then it undoes typing).
    if !app.move_undo.is_empty() && !ui.ctx().egui_wants_keyboard_input() && ui.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::Z)) { undo = true; }
    let clashes_week: usize = days.iter().map(|d| app.data.collisions(d).len()).sum();
    let can_undo = !app.move_undo.is_empty();
    card(ui, &t, "", "", "", true, |ui| {
        ui.horizontal(|ui| {
            ui.label(display(range_title(&days), 46.0, t.text));
            ui.add_space(8.0);
            if round_btn(ui, &t, "‹", false, 32.0).on_hover_text("Previous week").clicked() { nav = Some(-7); }
            if chip(ui, &t, "This week").clicked() { this_week = true; }
            if round_btn(ui, &t, "›", false, 32.0).on_hover_text("Next week").clicked() { nav = Some(7); }
            if clashes_week > 0 {
                egui::Frame::new().fill(Theme::alpha(COLLISION, 0.16)).corner_radius(255.0).inner_margin(egui::Margin::symmetric(10, 5)).show(ui, |ui| {
                    ui.label(bold(format!("▲ {clashes_week} in collision"), 12.0, COLLISION));
                }).response.on_hover_text("Drag one of the red events to a free time");
            }
            if can_undo && ui.add(egui::Button::new(bold("↶ Undo", 12.0, t.text)).fill(Theme::alpha(t.accent, 0.18)).stroke(Stroke::new(1.0, Theme::alpha(t.accent, 0.5))).corner_radius(255.0))
                .on_hover_text("Undo the last move (Ctrl+Z)").clicked() { undo = true; }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.allocate_ui(vec2(380.0, 36.0), |ui| { if let Some(v) = entry(ui, &mut buf, "Type it like you would say it: dentist tue 4pm") { add = Some(v); } });
            });
        });
        upcoming(ui, app, &k, &mut edit);
        // Headers
        ui.horizontal(|ui| {
            ui.add_space(GUTTER);
            let w = (ui.available_width()) / 7.0;
            for d in &days {
                ui.allocate_ui_with_layout(vec2(w, 52.0), Layout::top_down(Align::Center), |ui| {
                    ui.label(mono(dates::WEEKDAY_SHORT[dates::weekday(d) as usize - 1].to_uppercase(), 10.0, t.muted()));
                    ui.label(display(dates::date(d).map(|x| x.format("%-d").to_string()).unwrap_or_default(), 30.0, if *d == k { t.accent } else { t.text }));
                });
            }
        });
        // Untimed
        let untimed: Vec<Vec<PlanItem>> = days.iter().map(|d| app.data.items_on(d).into_iter().filter(|i| i.time.is_none()).collect()).collect();
        if untimed.iter().any(|v| !v.is_empty()) {
            ui.horizontal(|ui| {
                ui.add_sized([GUTTER, 16.0], egui::Label::new(mono("all day", 9.0, t.muted())));
                let w = ui.available_width() / 7.0;
                for (i, list) in untimed.iter().enumerate() {
                    ui.allocate_ui_with_layout(vec2(w, 24.0 * list.len().max(1) as f32), Layout::top_down(Align::Min), |ui| {
                        ui.set_min_width(w);
                        for it in list {
                            let (rect, resp) = ui.allocate_exact_size(vec2(w - 6.0, 22.0), Sense::click());
                            event_block(ui, &t, rect, it, &days[i], true, false, false);
                            if resp.clicked() { edit = Some(it.clone()); }
                        }
                    });
                }
            });
        }
        ui.separator();
        let mut area = egui::ScrollArea::vertical().auto_shrink([false; 2]).id_salt("weekgrid");
        if ui.ctx().memory(|m| m.data.get_temp::<bool>(egui::Id::unique("week-scrolled")).is_none()) { area = area.vertical_scroll_offset(HOUR_H * 7.0); }
        area.show(ui, |ui| {
                ui.ctx().memory_mut(|m| m.data.insert_temp(egui::Id::unique("week-scrolled"), true));
                let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), HOUR_H * 24.0 + 8.0), Sense::hover());
                let p = ui.painter().clone();
                let grid = Rect::from_min_max(Pos2::new(rect.min.x + GUTTER, rect.min.y + 8.0), rect.max);
                let col_w = grid.width() / 7.0;
                for h in 0..24 {
                    let y = grid.min.y + h as f32 * HOUR_H;
                    p.text(Pos2::new(rect.min.x, y), Align2::LEFT_CENTER, dates::time_label(h * 60), FontId::monospace(10.0), t.muted());
                    p.line_segment([Pos2::new(grid.min.x, y), Pos2::new(grid.max.x, y)], Stroke::new(1.0, t.stroke()));
                }
                let mut ghost: Option<(Rect, PlanItem, String, i32)> = None; // rect, item, target day, minutes
                for (ci, d) in days.iter().enumerate() {
                    let col = Rect::from_min_size(Pos2::new(grid.min.x + ci as f32 * col_w, grid.min.y), vec2(col_w, HOUR_H * 24.0));
                    let clashes = app.data.collisions(d);
                    if *d == k { p.rect_filled(col, 0.0, Theme::alpha(t.accent, 0.07)); }
                    p.line_segment([col.left_top(), col.left_bottom()], Stroke::new(1.0, t.stroke()));
                    let bg = ui.interact(col, egui::Id::unique(("col", d)), Sense::click());
                    if bg.double_clicked() {
                        if let Some(pos) = bg.interact_pointer_pos() { create = Some((d.clone(), ((((pos.y - col.min.y) / HOUR_H) * 2.0) as i32).clamp(0, 47) * 30)); }
                    }
                    let items: Vec<PlanItem> = app.data.items_on(d).into_iter().filter(|i| i.time.is_some()).collect();
                    let lanes = lanes(&items);
                    for it in &items {
                        let (lane, n) = lanes.get(&it.id).copied().unwrap_or((0, 1));
                        let w = (col_w - 6.0) / n as f32;
                        let top = col.min.y + it.time.unwrap_or(0) as f32 / 60.0 * HOUR_H + 1.0;
                        let h = (it.duration.unwrap_or(45) as f32 / 60.0 * HOUR_H - 3.0).max(26.0);
                        let er = Rect::from_min_size(Pos2::new(col.min.x + 3.0 + lane as f32 * w, top), vec2(w - 3.0, h));
                        let resp = ui.interact(er, egui::Id::unique(("ev", &it.id, d)), Sense::click_and_drag());
                        let dragging = drag.as_ref().is_some_and(|x| x.id == it.id && x.day == *d);
                        event_block(ui, &t, er, it, d, h < 40.0, clashes.contains(&it.id), dragging);
                        if resp.clicked() { edit = Some(it.clone()); }
                        if resp.drag_started() { drag = Some(EventDrag { id: it.id.clone(), day: d.clone(), offset: egui::Vec2::ZERO }); }
                        if resp.dragged() { if let Some(x) = drag.as_mut().filter(|x| x.id == it.id) { x.offset += resp.drag_delta(); } }
                        if let Some(x) = drag.as_ref().filter(|x| x.id == it.id && x.day == *d) {
                            // Target: the column under the pointer; the start time from where the block's top now sits.
                            let px = ui.input(|i| i.pointer.latest_pos()).map_or(er.center().x, |p| p.x);
                            let ti = (((px - grid.min.x) / col_w).floor() as i64).clamp(0, 6) as usize;
                            let mins = ((er.min.y + x.offset.y - col.min.y) / HOUR_H * 60.0).round() as i32;
                            let snapped = it.moved(d, &days[ti], mins).time.unwrap_or(mins);
                            ghost = Some((er.translate(x.offset), it.clone(), days[ti].clone(), snapped));
                            if resp.drag_stopped() { moved = Some((it.id.clone(), d.clone(), days[ti].clone(), snapped)); drag = None; }
                        }
                        if !dragging { resp.on_hover_text(if clashes.contains(&it.id) { format!("{} — collides with another event. Drag it to a free time.", it.title) } else { it.title.clone() }); }
                    }
                    if *d == k {
                        let y = col.min.y + dates::minutes_now() as f32 / 60.0 * HOUR_H;
                        p.line_segment([Pos2::new(col.min.x, y), Pos2::new(col.max.x, y)], Stroke::new(2.0, t.accent));
                        p.circle_filled(Pos2::new(col.min.x, y), 4.5, t.accent);
                    }
                }
                if let Some((r, it, to, mins)) = ghost {
                    // Floating copy under the pointer plus the day/time it will land on.
                    let lp = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Tooltip, egui::Id::unique("week-ghost")));
                    lp.rect_filled(r.translate(vec2(0.0, 4.0)), 8.0, egui::Color32::from_black_alpha(70));
                    lp.rect_filled(r, 8.0, Theme::alpha(t.accent, 0.85));
                    lp.text(r.min + vec2(9.0, 6.0), Align2::LEFT_TOP, &it.title, FontId::new(12.0, egui::FontFamily::Name("bold".into())), t.on_accent());
                    let tag = format!("{} {}", dates::WEEKDAY_SHORT[dates::weekday(&to) as usize - 1], dates::time_label(mins));
                    let g = lp.layout_no_wrap(tag, FontId::monospace(10.0), t.on_accent());
                    let chip = Rect::from_min_size(r.min - vec2(0.0, 22.0), g.size() + vec2(14.0, 6.0));
                    lp.rect_filled(chip, 99.0, t.accent);
                    lp.galley(chip.min + vec2(7.0, 3.0), g, t.on_accent());
                    ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
                }
            });
    });
    ui.ctx().data_mut(|m| match &drag { Some(x) => { m.insert_temp(drag_id, x.clone()); } None => { m.remove::<EventDrag>(drag_id); } });
    if !ui.input(|i| i.pointer.any_down()) && drag.is_some() && moved.is_none() { ui.ctx().data_mut(|m| m.remove::<EventDrag>(drag_id)); }
    if let Some((id, from, to, mins)) = moved { app.move_item(&id, &from, &to, mins); }
    if undo { app.undo_move(); }
    app.put_input("week", buf);
    if let Some(n) = nav { app.week_start = dates::add(n, &app.week_start); }
    if this_week { app.week_start = dates::week_start(&k); }
    if let Some(v) = add { app.add_entry(&v, Some(&r), Some(&r), true); }
    if let Some(it) = edit { app.editor = Some(Editor::Item(it)); }
    if let Some((d, mins)) = create {
        let it = PlanItem { title: "New event".into(), date: Some(d), time: Some(mins), duration: Some(60), ..Default::default() };
        app.mutate(|x| x.items.push(it.clone()));
        app.editor = Some(Editor::Item(it));
    }
}

fn range_title(days: &[String]) -> String {
    let (a, b) = (dates::date(&days[0]).unwrap(), dates::date(&days[6]).unwrap());
    let right = if days[0][..7] == days[6][..7] { b.format("%-d").to_string() } else { b.format("%b %-d").to_string() };
    format!("{} – {}", a.format("%b %-d"), right).to_uppercase()
}

fn upcoming(ui: &mut Ui, app: &App, k: &str, edit: &mut Option<PlanItem>) {
    let t = app.theme;
    let now = dates::minutes_now();
    let mut chips: Vec<(String, PlanItem)> = vec![];
    let mut day = k.to_string();
    'outer: for _ in 0..21 {
        for it in app.data.items_on(&day) {
            if chips.len() >= 6 { break 'outer; }
            if it.is_done(&day) || chips.iter().any(|c| c.1.id == it.id) { continue; }
            if day == k && it.time.unwrap_or(24 * 60) < now { continue; }
            let when = if day == k { "today".to_string() } else { dates::WEEKDAY_SHORT[dates::weekday(&day) as usize - 1].to_lowercase() };
            chips.push((format!("{} {when}{}", it.title.to_lowercase(), it.time.map(|x| format!(" {}", dates::time_label(x))).unwrap_or_default()), it));
        }
        day = dates::add(1, &day);
    }
    ui.horizontal_wrapped(|ui| {
        if chips.is_empty() { chip(ui, &t, "Nothing coming up — add something above"); }
        for (text, it) in chips { if chip(ui, &t, &text).clicked() { *edit = Some(it); } }
    });
}

pub fn lanes(items: &[PlanItem]) -> HashMap<String, (usize, usize)> {
    let mut sorted: Vec<&PlanItem> = items.iter().collect();
    sorted.sort_by_key(|i| i.time.unwrap_or(0));
    let mut result = HashMap::new();
    let mut cluster: Vec<(&PlanItem, usize)> = vec![];
    let mut ends: Vec<i32> = vec![];
    let mut cluster_end = -1;
    let flush = |cluster: &mut Vec<(&PlanItem, usize)>, ends: &mut Vec<i32>, result: &mut HashMap<String, (usize, usize)>| {
        let n = ends.len().max(1);
        for (it, lane) in cluster.drain(..) { result.insert(it.id.clone(), (lane, n)); }
        ends.clear();
    };
    for it in sorted {
        let s = it.time.unwrap_or(0);
        let e = s + it.duration.unwrap_or(45).max(30);
        if s >= cluster_end { flush(&mut cluster, &mut ends, &mut result); }
        if let Some(free) = ends.iter().position(|end| *end <= s) { ends[free] = e; cluster.push((it, free)); } else { ends.push(e); cluster.push((it, ends.len() - 1)); }
        cluster_end = cluster_end.max(e);
    }
    flush(&mut cluster, &mut ends, &mut result);
    result
}

fn event_block(ui: &Ui, t: &Theme, r: Rect, it: &PlanItem, day: &str, compact: bool, collision: bool, dragging: bool) {
    let p = ui.painter();
    let done = it.is_done(day);
    let one_off = it.repeat_days.is_empty();
    let fade = if dragging { 0.35 } else { 1.0 };
    p.rect_filled(r, 8.0, (if one_off && !done { Theme::alpha(t.accent, 0.22) } else { Theme::alpha(t.surface, 0.95) }).gamma_multiply(fade));
    if collision { p.rect_filled(r, 8.0, Theme::alpha(COLLISION, 0.16)); }
    p.rect_stroke(r, 8.0, if collision { Stroke::new(2.0, COLLISION) } else { Stroke::new(1.0, if one_off && !done { Theme::alpha(t.accent, 0.6) } else { t.stroke() }) }, egui::StrokeKind::Inside);
    p.rect_filled(Rect::from_min_size(r.min + vec2(1.0, 3.0), vec2(3.0, r.height() - 6.0)), 1.5,
        if done { Theme::alpha(t.text, 0.2) } else if one_off { t.accent } else { Theme::alpha(t.text, 0.45) });
    let clip = p.with_clip_rect(r.shrink(2.0));
    let color = if done { t.muted() } else { t.text };
    let title = if collision { format!("▲ {}", it.title) } else { it.title.clone() };
    let g = clip.layout_no_wrap(title, FontId::new(12.0, egui::FontFamily::Name("bold".into())), if collision { COLLISION } else { color });
    let pos = r.min + vec2(9.0, if compact { (r.height() - g.size().y) / 2.0 } else { 5.0 });
    if done { clip.line_segment([pos + vec2(0.0, g.size().y / 2.0), pos + vec2(g.size().x, g.size().y / 2.0)], Stroke::new(1.0, t.muted())); }
    clip.galley(pos, g, color);
    if !compact {
        if let Some(tm) = it.time { clip.text(r.min + vec2(9.0, 22.0), Align2::LEFT_TOP, dates::time_label(tm), FontId::monospace(9.0), t.muted()); }
        if collision { clip.text(r.min + vec2(64.0, 22.0), Align2::LEFT_TOP, "COLLISION", FontId::monospace(8.5), COLLISION); }
    }
}
