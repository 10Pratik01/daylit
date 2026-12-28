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

/// Event being dragged: the occurrence picked up, the day under the pointer then, its rect (relative to the grid) and the
/// pointer's travel so far (kept in egui memory between frames).
#[derive(Clone)]
struct EventDrag { item: PlanItem, day: String, from: String, rect: Rect, offset: egui::Vec2 }

/// Just dropped: the lifted copy glides from where it was let go to the block's new place, then the block takes over.
#[derive(Clone)]
struct Landing { id: String, item: PlanItem, day: String, from: Rect, to: Rect, t0: f64 }

/// A corner (or edge) handle being dragged: the item as it was, the pointer travel and the live preview.
#[derive(Clone)]
struct Resize { base: PlanItem, total: egui::Vec2, edge: bool, now: PlanItem }
impl Resize {
    /// Down/up: length in 15-minute steps. Right/left: last day (one-off items only).
    fn apply(&mut self, col_w: f32) {
        let mut n = self.base.clone();
        if let (Some(tm), false) = (self.base.time, self.edge) {
            let len = ((self.base.duration.unwrap_or(45) as f32 + self.total.y / HOUR_H * 60.0) / 15.0).round() as i32 * 15;
            n.duration = Some(len.clamp(15, 24 * 60 - tm));
        }
        if let (true, Some(start)) = (self.base.repeat_days.is_empty(), self.base.date.clone()) {
            let end = dates::add((self.total.x / col_w.max(1.0)).round() as i64, self.base.end_date.as_deref().unwrap_or(&start));
            n.end_date = (end > start).then_some(end);
        }
        self.now = n;
    }
}

/// Where each timed block sits (screen rects). A multi-day item is placed once, from its first shown day to its last.
fn timed_placed(d: &PlannerData, days: &[String], grid: Rect, col_w: f32) -> Vec<(PlanItem, String, Rect)> {
    let mut out = vec![];
    let mut seen = std::collections::HashSet::new();
    for (a, day) in days.iter().enumerate() {
        let items: Vec<PlanItem> = d.items_on(day).into_iter().filter(|i| i.time.is_some()).collect();
        let ln = lanes(&items);
        for it in items {
            if it.is_multi_day() && !seen.insert(it.id.clone()) { continue; }
            let b = if it.is_multi_day() { days.iter().rposition(|x| it.occurs(x)).unwrap_or(a).max(a) } else { a };
            let (lane, n) = ln.get(&it.id).copied().unwrap_or((0, 1));
            let w = (col_w - 6.0) / n as f32;
            let x = grid.min.x + a as f32 * col_w + 3.0 + lane as f32 * w;
            let right = if it.is_multi_day() { grid.min.x + (b + 1) as f32 * col_w - 3.0 } else { x + w - 3.0 };
            let top = grid.min.y + it.time.unwrap_or(0) as f32 / 60.0 * HOUR_H + 1.0;
            let h = (it.duration.unwrap_or(45) as f32 / 60.0 * HOUR_H - 3.0).max(26.0);
            out.push((it, day.clone(), Rect::from_min_max(Pos2::new(x, top), Pos2::new(right, top + h))));
        }
    }
    out
}

/// Untimed items as bars packed into rows; a multi-day bar spans its days.
fn all_day_placed(d: &PlannerData, days: &[String], origin: Pos2, col_w: f32) -> Vec<(PlanItem, String, Rect)> {
    let (mut out, mut row_ends) = (vec![], Vec::<usize>::new());
    let mut seen = std::collections::HashSet::new();
    for (i, day) in days.iter().enumerate() {
        for it in d.items_on(day).into_iter().filter(|x| x.time.is_none()) {
            if it.is_multi_day() && !seen.insert(it.id.clone()) { continue; }
            let b = if it.is_multi_day() { days.iter().rposition(|x| it.occurs(x)).unwrap_or(i).max(i) } else { i };
            let row = match row_ends.iter().position(|e| *e < i + 1) { Some(r) => r, None => { row_ends.push(0); row_ends.len() - 1 } };
            row_ends[row] = b + 1;
            let r = Rect::from_min_max(origin + vec2(i as f32 * col_w + 3.0, row as f32 * 27.0), origin + vec2((b + 1) as f32 * col_w - 3.0, row as f32 * 27.0 + 24.0));
            out.push((it, day.clone(), r));
        }
    }
    out
}

fn length_label(it: &PlanItem) -> String {
    let len = it.duration.unwrap_or(45);
    let l = if len >= 60 { format!("{}h{}", len / 60, if len % 60 > 0 { format!(" {}m", len % 60) } else { String::new() }) } else { format!("{len}m") };
    match (it.is_multi_day(), &it.end_date) { (true, Some(e)) => format!("{l} · until {}", dates::WEEKDAY_SHORT[dates::weekday(e) as usize - 1]), _ => l }
}

fn paint_grip(p: &egui::Painter, r: Rect, edge: bool, c: egui::Color32) {
    if edge { p.rect_filled(Rect::from_center_size(Pos2::new(r.max.x - 4.0, r.center().y), vec2(3.0, 12.0)), 1.5, c); return; }
    for k in [4.0, 8.0, 12.0] {
        p.line_segment([Pos2::new(r.max.x - 2.0, r.max.y - 2.0 - k), Pos2::new(r.max.x - 2.0 - k, r.max.y - 2.0)], Stroke::new(1.3, c));
    }
}

/// The lifted event: shadow, accent fill, title; `l` = how lifted (0…1).
fn paint_ghost(lp: &egui::Painter, t: &Theme, r: Rect, it: &PlanItem, l: f32) {
    let r = r.expand(3.0 * l);
    lp.rect_filled(r.translate(vec2(0.0, 2.0 + 8.0 * l)), 8.0, egui::Color32::from_black_alpha((40.0 + 60.0 * l) as u8));
    lp.rect_filled(r, 8.0, Theme::alpha(t.accent, 0.85));
    let clip = lp.with_clip_rect(r.shrink(2.0));
    clip.text(r.min + vec2(9.0, 6.0), Align2::LEFT_TOP, &it.title, FontId::new(12.0, egui::FontFamily::Name("bold".into())), t.on_accent());
}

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
    let (landing_id, resize_id) = (egui::Id::unique("week-landing"), egui::Id::unique("week-resize"));
    let mut landing: Option<Landing> = ui.ctx().data(|m| m.get_temp(landing_id));
    let mut resize: Option<Resize> = ui.ctx().data(|m| m.get_temp(resize_id));
    let mut resized: Option<PlanItem> = None;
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
        // Resizing shows the new size live: draw from a copy with the preview in it.
        let view: std::borrow::Cow<PlannerData> = match &resize {
            Some(r) => { let mut d = app.data.clone(); if let Some(i) = d.items.iter_mut().find(|i| i.id == r.now.id) { *i = r.now.clone(); } std::borrow::Cow::Owned(d) }
            None => std::borrow::Cow::Borrowed(&app.data),
        };
        // Untimed: one bar each, multi-day ones across their days
        if days.iter().any(|d| view.items_on(d).iter().any(|i| i.time.is_none())) {
            let full = ui.available_width();
            let col_w = (full - GUTTER) / 7.0;
            let origin = ui.cursor().min + vec2(GUTTER, 0.0);
            let bars = all_day_placed(&view, &days, origin, col_w);
            let h = bars.iter().map(|b| b.2.max.y).fold(origin.y, f32::max) - origin.y;
            let (area_r, _) = ui.allocate_exact_size(vec2(full, h + 4.0), Sense::hover());
            ui.painter().text(area_r.min, Align2::LEFT_TOP, "all day", FontId::monospace(9.0), t.muted());
            for (it, d, r) in &bars {
                event_block(ui, &t, *r, it, d, true, false, false);
                let br = ui.interact(*r, egui::Id::unique(("bar", &it.id, d)), Sense::click());
                if br.clicked() { edit = Some(it.clone()); }
                br.on_hover_text(if it.is_multi_day() { format!("{} · {}", it.title, it.span_label()) } else { it.title.clone() });
                if it.repeat_days.is_empty() {
                    let gr = Rect::from_min_max(Pos2::new(r.max.x - 10.0, r.min.y), r.max);
                    let g = ui.interact(gr, egui::Id::unique(("bar-grip", &it.id, d)), Sense::drag());
                    paint_grip(ui.painter(), gr, true, Theme::alpha(t.text, if g.hovered() || g.dragged() { 0.7 } else { 0.3 }));
                    if g.hovered() || g.dragged() { ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal); }
                    if g.drag_started() { let base = app.data.items.iter().find(|x| x.id == it.id).cloned().unwrap_or(it.clone()); resize = Some(Resize { now: base.clone(), base, total: egui::Vec2::ZERO, edge: true }); }
                    if g.dragged() { if let Some(rz) = resize.as_mut().filter(|z| z.base.id == it.id) { rz.total += g.drag_delta(); rz.apply(col_w); } }
                    if g.drag_stopped() { resized = resize.take().map(|z| z.now); }
                }
            }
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
                let mut clashes = HashMap::new();
                for (ci, d) in days.iter().enumerate() {
                    let col = Rect::from_min_size(Pos2::new(grid.min.x + ci as f32 * col_w, grid.min.y), vec2(col_w, HOUR_H * 24.0));
                    clashes.insert(d.clone(), view.collisions(d));
                    if *d == k { p.rect_filled(col, 0.0, Theme::alpha(t.accent, 0.07)); }
                    p.line_segment([col.left_top(), col.left_bottom()], Stroke::new(1.0, t.stroke()));
                    let bg = ui.interact(col, egui::Id::unique(("col", d)), Sense::click());
                    if bg.double_clicked() {
                        if let Some(pos) = bg.interact_pointer_pos() { create = Some((d.clone(), ((((pos.y - col.min.y) / HOUR_H) * 2.0) as i32).clamp(0, 47) * 30)); }
                    }
                    if *d == k {
                        let y = col.min.y + dates::minutes_now() as f32 / 60.0 * HOUR_H;
                        p.line_segment([Pos2::new(col.min.x, y), Pos2::new(col.max.x, y)], Stroke::new(2.0, t.accent));
                        p.circle_filled(Pos2::new(col.min.x, y), 4.5, t.accent);
                    }
                }
                let day_at = |x: f32| days[(((x - grid.min.x) / col_w).floor() as i64).clamp(0, 6) as usize].clone();
                let mut dropped = false;
                // every timed block in one layer, so a multi-day block can run across columns
                for (it, d, er) in timed_placed(&view, &days, grid, col_w) {
                    let multi = it.is_multi_day();
                    let clash = if multi { days.iter().any(|x| it.occurs(x) && clashes.get(x).is_some_and(|c| c.contains(&it.id))) } else { clashes.get(&d).is_some_and(|c| c.contains(&it.id)) };
                    let picked = drag.as_ref().is_some_and(|x| x.item.id == it.id && (x.day == d || multi));
                    // just dropped: hidden until the lifted copy has landed on it
                    if landing.as_ref().is_none_or(|l| l.id != it.id) { event_block(ui, &t, er, &it, &d, er.height() < 40.0, clash, picked); }
                    let resp = ui.interact(er, egui::Id::unique(("ev", &it.id, &d)), Sense::click_and_drag());
                    let gr = Rect::from_min_max(er.max - vec2(16.0, 16.0), er.max);
                    let g = ui.interact(gr, egui::Id::unique(("grip", &it.id, &d)), Sense::drag());
                    paint_grip(&p, gr, false, Theme::alpha(t.text, if g.hovered() || g.dragged() { 0.85 } else { 0.35 }));
                    if g.hovered() || g.dragged() { ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeNwSe); }
                    if g.drag_started() { let base = app.data.items.iter().find(|x| x.id == it.id).cloned().unwrap_or(it.clone()); resize = Some(Resize { now: base.clone(), base, total: egui::Vec2::ZERO, edge: false }); }
                    if g.dragged() { if let Some(rz) = resize.as_mut().filter(|z| z.base.id == it.id) { rz.total += g.drag_delta(); rz.apply(col_w); } }
                    if g.drag_stopped() { resized = resize.take().map(|z| z.now); }
                    if resize.as_ref().is_some_and(|z| z.base.id == it.id && !z.edge) {
                        let gl = p.layout_no_wrap(length_label(&resize.as_ref().unwrap().now), FontId::monospace(10.0), t.on_accent());
                        let chip = Rect::from_min_size(Pos2::new(er.max.x - gl.size().x - 14.0, er.max.y + 4.0), gl.size() + vec2(14.0, 6.0));
                        p.rect_filled(chip, 99.0, t.accent);
                        p.galley(chip.min + vec2(7.0, 3.0), gl, t.on_accent());
                    }
                    if resp.clicked() { edit = Some(it.clone()); }
                    if resp.drag_started() && landing.is_none() {
                        let from = ui.input(|i| i.pointer.press_origin()).map_or(d.clone(), |o| day_at(o.x));
                        drag = Some(EventDrag { item: it.clone(), day: d.clone(), from, rect: er.translate(-grid.min.to_vec2()), offset: egui::Vec2::ZERO });
                    }
                    if resp.dragged() { if let Some(x) = drag.as_mut().filter(|x| x.item.id == it.id) { x.offset += resp.drag_delta(); } }
                    if resp.drag_stopped() && drag.as_ref().is_some_and(|x| x.item.id == it.id) { dropped = true; }
                    if !picked && !g.hovered() { resp.on_hover_text(if clash { format!("{} — collides with another event. Drag it to a free time.", it.title) } else { it.title.clone() }); }
                }
                let lp = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Tooltip, egui::Id::unique("week-ghost")));
                let lift = ui.ctx().animate_bool_with_time(egui::Id::unique("week-lift"), drag.is_some(), 0.16);
                if let Some(x) = drag.clone() {
                    // Target: the column under the pointer; the start time from where the block's top now sits.
                    let r = x.rect.translate(grid.min.to_vec2()).translate(x.offset);
                    let to = ui.input(|i| i.pointer.latest_pos()).map_or(x.day.clone(), |p| day_at(p.x));
                    let mins = ((r.min.y - grid.min.y - 1.0) / HOUR_H * 60.0).round() as i32;
                    let mv = x.item.moved(&x.from, &to, mins);
                    let snapped = mv.time.unwrap_or(mins);
                    // dashed slot where it will land
                    let cols: Vec<usize> = (0..7).filter(|&i| if mv.is_multi_day() { mv.occurs(&days[i]) } else { days[i] == to }).collect();
                    if let (Some(&a), Some(&b)) = (cols.first(), cols.last()) {
                        let sr = Rect::from_min_size(Pos2::new(grid.min.x + a as f32 * col_w + 3.0, grid.min.y + snapped as f32 / 60.0 * HOUR_H + 1.0), vec2((b - a + 1) as f32 * col_w - 6.0, r.height()));
                        p.rect_filled(sr, 8.0, Theme::alpha(t.accent, 0.16));
                        let pts = vec![sr.left_top(), sr.right_top(), sr.right_bottom(), sr.left_bottom(), sr.left_top()];
                        p.extend(egui::Shape::dashed_line(&pts, Stroke::new(2.0, t.accent), 6.0, 4.0));
                    }
                    paint_ghost(&lp, &t, r, &x.item, lift);
                    let tag = if mv.is_multi_day() {
                        format!("{} → {} {}", dates::WEEKDAY_SHORT[dates::weekday(mv.date.as_deref().unwrap_or(&to)) as usize - 1], dates::WEEKDAY_SHORT[dates::weekday(mv.end_date.as_deref().unwrap_or(&to)) as usize - 1], dates::time_label(snapped))
                    } else { format!("{} {}", dates::WEEKDAY_SHORT[dates::weekday(&to) as usize - 1], dates::time_label(snapped)) };
                    let gl = lp.layout_no_wrap(tag, FontId::monospace(10.0), t.on_accent());
                    let chip = Rect::from_min_size(r.min - vec2(0.0, 24.0), gl.size() + vec2(14.0, 6.0));
                    lp.rect_filled(chip, 99.0, t.accent);
                    lp.galley(chip.min + vec2(7.0, 3.0), gl, t.on_accent());
                    ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
                    if dropped {
                        moved = Some((x.item.id.clone(), x.from.clone(), to.clone(), snapped));
                        // where the block will sit after the move: the copy glides there
                        let mut after = app.data.clone();
                        if let Some(i) = after.items.iter_mut().find(|i| i.id == mv.id) { *i = mv.clone(); }
                        let land_day = if mv.is_multi_day() { days.iter().find(|x| mv.occurs(x)).cloned() } else { Some(to.clone()).filter(|x| days.contains(x)) };
                        let dest = land_day.and_then(|ld| timed_placed(&after, &days, grid, col_w).into_iter().find(|(i, dd, _)| i.id == mv.id && *dd == ld));
                        if let Some((_, ld, dr)) = dest {
                            landing = Some(Landing { id: mv.id.clone(), item: mv.clone(), day: ld, from: r.translate(-grid.min.to_vec2()), to: dr.translate(-grid.min.to_vec2()), t0: ui.input(|i| i.time) });
                        }
                        drag = None;
                    }
                }
                if let Some(l) = landing.clone() {
                    let p01 = ((ui.input(|i| i.time) - l.t0) / 0.3).clamp(0.0, 1.0) as f32;
                    let e = 1.0 - (1.0 - p01).powi(3);
                    let lerp = |a: Pos2, b: Pos2| a + (b - a) * e;
                    let r = Rect::from_min_max(lerp(l.from.min, l.to.min), lerp(l.from.max, l.to.max)).translate(grid.min.to_vec2());
                    paint_ghost(&lp, &t, r, &l.item, 1.0 - e);
                    if p01 >= 1.0 { landing = None; } else { ui.ctx().request_repaint(); }
                    let _ = &l.day;
                }
            });
    });
    ui.ctx().data_mut(|m| {
        match &drag { Some(x) => { m.insert_temp(drag_id, x.clone()); } None => { m.remove::<EventDrag>(drag_id); } }
        match &landing { Some(x) => { m.insert_temp(landing_id, x.clone()); } None => { m.remove::<Landing>(landing_id); } }
        match &resize { Some(x) => { m.insert_temp(resize_id, x.clone()); } None => { m.remove::<Resize>(resize_id); } }
    });
    if !ui.input(|i| i.pointer.any_down()) && moved.is_none() {
        if drag.is_some() { ui.ctx().data_mut(|m| m.remove::<EventDrag>(drag_id)); }
        if let (Some(z), None) = (resize.take(), &resized) { resized = Some(z.now); ui.ctx().data_mut(|m| m.remove::<Resize>(resize_id)); }
    }
    if let Some(n) = resized { app.resize_item(&n.id, n.duration, n.end_date); }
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
        if let Some(tm) = it.time {
            let when = if it.is_multi_day() { format!("{}  {}", dates::time_label(tm), it.span_label()) } else { dates::time_label(tm) };
            clip.text(r.min + vec2(9.0, 22.0), Align2::LEFT_TOP, when, FontId::monospace(9.0), t.muted());
        }
        if collision { clip.text(r.min + vec2(64.0, 22.0), Align2::LEFT_TOP, "COLLISION", FontId::monospace(8.5), COLLISION); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn item(title: &str, date: &str, end: Option<&str>, time: Option<i32>) -> PlanItem {
        PlanItem { title: title.into(), date: Some(date.into()), end_date: end.map(Into::into), time, duration: Some(60), ..Default::default() }
    }
    #[test]
    fn multi_day_blocks_span_columns_and_resize_snaps() {
        let days: Vec<String> = (0..7).map(|i| dates::add(i, "2026-12-28")).collect();
        let mut d = PlannerData::default();
        d.items = vec![item("Conf", "2026-12-28", Some("2026-12-30"), Some(630)), item("Trip", "2026-12-31", Some("2027-01-02"), None), item("Errand", "2027-01-01", None, None)];
        let grid = Rect::from_min_size(Pos2::ZERO, vec2(700.0, HOUR_H * 24.0));
        let timed = timed_placed(&d, &days, grid, 100.0);
        assert_eq!(timed.len(), 1, "a multi-day item is placed once");
        assert_eq!((timed[0].2.min.x, timed[0].2.max.x), (3.0, 297.0), "Mon to Wed as one block");
        let bars = all_day_placed(&d, &days, Pos2::ZERO, 100.0);
        assert_eq!(bars.len(), 2);
        assert_eq!((bars[0].2.min.x, bars[0].2.max.x, bars[0].2.min.y), (303.0, 597.0, 0.0), "Thu to Sat bar");
        assert_eq!(bars[1].2.min.y, 27.0, "Errand on Fri goes under the trip");
        let base = item("Gym", "2026-12-29", None, Some(600));
        let mut r = Resize { now: base.clone(), base, total: vec2(160.0, HOUR_H * 0.6), edge: false };
        r.apply(100.0);
        assert_eq!(r.now.duration, Some(90), "60 + 36 min snaps to the nearest 15");
        assert_eq!(r.now.end_date.as_deref(), Some("2026-12-31"), "dragged 1.6 columns right: two more days");
        r.total = vec2(-300.0, -HOUR_H * 5.0);
        r.apply(100.0);
        assert_eq!((r.now.duration, r.now.end_date), (Some(15), None), "never shorter than 15 min or before its start");
    }
}
