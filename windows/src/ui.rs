//! Shared widgets in the planner style: cards, rings, checks, buttons, inputs, masonry.
use crate::theme::Theme;
use egui::{Align, Align2, Color32, FontFamily, FontId, Layout, Pos2, Rect, Response, RichText, Sense, Stroke, StrokeKind, Ui, UiBuilder, Vec2, vec2};

pub fn display(s: impl Into<String>, size: f32, c: Color32) -> RichText { RichText::new(s.into()).size(size).color(c).family(FontFamily::Name("display".into())) }
pub fn bold(s: impl Into<String>, size: f32, c: Color32) -> RichText { RichText::new(s.into()).size(size).color(c).family(FontFamily::Name("bold".into())) }
pub fn body(s: impl Into<String>, size: f32, c: Color32) -> RichText { RichText::new(s.into()).size(size).color(c) }
pub fn mono(s: impl Into<String>, size: f32, c: Color32) -> RichText { RichText::new(s.into()).size(size).color(c).family(FontFamily::Monospace) }
pub fn caps(s: &str, size: f32, c: Color32) -> RichText { mono(s.to_uppercase(), size, c).strong() }

/// Soft radial glow (alpha fades to zero at `radius`).
pub fn radial_glow(center: Pos2, radius: f32, color: Color32) -> egui::Shape {
    let mut mesh = egui::Mesh::default();
    let rings = 12;
    let seg = 64;
    mesh.colored_vertex(center, color);
    for r in 1..=rings {
        let f = r as f32 / rings as f32;
        let a = (1.0 - f).powf(1.8);
        let col = Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), (color.a() as f32 * a) as u8);
        for s in 0..seg {
            let ang = s as f32 / seg as f32 * std::f32::consts::TAU;
            mesh.colored_vertex(Pos2::new(center.x + ang.cos() * radius * f, center.y + ang.sin() * radius * f), col);
        }
    }
    for s in 0..seg as u32 { mesh.add_triangle(0, 1 + s, 1 + (s + 1) % seg as u32); }
    for r in 0..(rings - 1) as u32 {
        for s in 0..seg as u32 {
            let (a, b) = (1 + r * seg as u32 + s, 1 + r * seg as u32 + (s + 1) % seg as u32);
            let (c, d) = (a + seg as u32, b + seg as u32);
            mesh.add_triangle(a, b, c); mesh.add_triangle(b, d, c);
        }
    }
    egui::Shape::mesh(mesh)
}

/// Card with optional header: icon badge, spaced caps title, trailing text.
pub fn card<R>(ui: &mut Ui, t: &Theme, title: &str, icon: &str, trailing: &str, hero: bool, add: impl FnOnce(&mut Ui) -> R) -> R {
    let frame = egui::Frame::new()
        .fill(t.card_fill())
        .stroke(Stroke::new(1.0, if hero { Theme::alpha(t.accent, 0.35) } else { t.stroke() }))
        .corner_radius(t.corner)
        .inner_margin(16);
    let mut prepared = frame.begin(ui);
    let glow = prepared.content_ui.painter().add(egui::Shape::Noop);
    let inner = {
        let ui = &mut prepared.content_ui;
        ui.set_min_width(ui.available_width());
        ui.spacing_mut().item_spacing = vec2(8.0, 9.0);
        if !title.is_empty() {
            ui.horizontal(|ui| {
                icon_badge(ui, t, icon);
                ui.label(caps(title, 11.0, Theme::alpha(t.text, 0.85)));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| { ui.label(mono(trailing, 10.0, t.muted())); });
            });
        }
        add(ui)
    };
    let resp = prepared.end(ui);
    if hero { ui.painter().set(glow, gradient_rounded(resp.rect, t.corner, t.accent)); }
    inner
}

/// Diagonal accent glow (top-left strong → transparent) shaped like a rounded rect.
pub fn gradient_rounded(r: Rect, radius: f32, accent: Color32) -> egui::Shape {
    let rad = radius.min(r.width() / 2.0).min(r.height() / 2.0);
    let mut outline = vec![];
    for (cx, cy, a0) in [(r.max.x - rad, r.min.y + rad, -90.0f32), (r.max.x - rad, r.max.y - rad, 0.0), (r.min.x + rad, r.max.y - rad, 90.0), (r.min.x + rad, r.min.y + rad, 180.0)] {
        for i in 0..=8 { let a = (a0 + 90.0 * i as f32 / 8.0).to_radians(); outline.push(Pos2::new(cx + rad * a.cos(), cy + rad * a.sin())); }
    }
    let color = |p: Pos2| {
        let f = (((p.x - r.min.x) / r.width()) * 0.55 + ((p.y - r.min.y) / r.height()) * 0.45).clamp(0.0, 1.0);
        Theme::alpha(accent, 0.5 * (1.0 - f).powf(1.4))
    };
    let mut mesh = egui::Mesh::default();
    let c = r.center();
    mesh.colored_vertex(c, color(c));
    for p in &outline { mesh.colored_vertex(*p, color(*p)); }
    let n = outline.len() as u32;
    for i in 0..n { mesh.add_triangle(0, 1 + i, 1 + (i + 1) % n); }
    egui::Shape::mesh(mesh)
}

pub fn icon_badge(ui: &mut Ui, t: &Theme, icon: &str) {
    let (rect, _) = ui.allocate_exact_size(vec2(26.0, 26.0), Sense::hover());
    let p = ui.painter();
    p.rect_filled(rect, 7.0, Theme::alpha(t.accent, 0.16));
    p.rect_stroke(rect, 7.0, Stroke::new(1.0, Theme::alpha(t.accent, 0.25)), StrokeKind::Inside);
    p.text(rect.center(), Align2::CENTER_CENTER, icon, FontId::proportional(13.0), t.accent);
}

fn arc_points(c: Pos2, r: f32, start: f32, sweep: f32) -> Vec<Pos2> {
    let n = ((sweep.abs() / std::f32::consts::TAU) * 96.0).ceil().max(2.0) as usize;
    (0..=n).map(|i| { let a = start + sweep * i as f32 / n as f32; Pos2::new(c.x + r * a.cos(), c.y + r * a.sin()) }).collect()
}

pub fn ring_at(p: &egui::Painter, t: &Theme, rect: Rect, progress: f32, width: f32) {
    let c = rect.center();
    let r = rect.width().min(rect.height()) / 2.0 - width / 2.0;
    p.circle_stroke(c, r, Stroke::new(width, t.faint()));
    let sweep = std::f32::consts::TAU * progress.clamp(0.001, 1.0);
    let pts = arc_points(c, r, -std::f32::consts::FRAC_PI_2, sweep);
    p.add(egui::Shape::line(pts.clone(), Stroke::new(width, t.accent)));
    // round caps
    p.circle_filled(pts[0], width / 2.0, t.accent);
    p.circle_filled(*pts.last().unwrap(), width / 2.0, t.accent);
}

pub fn check(ui: &mut Ui, t: &Theme, done: bool, size: f32) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(size + 6.0, size + 6.0), Sense::click());
    let p = ui.painter();
    let c = rect.center();
    if done {
        p.circle_filled(c, size / 2.0, t.accent);
        let s = size * 0.25;
        p.add(egui::Shape::line(vec![c + vec2(-s, 0.0), c + vec2(-s * 0.2, s * 0.8), c + vec2(s * 1.1, -s * 0.7)], Stroke::new(2.0, t.on_accent())));
    } else {
        p.circle_stroke(c, size / 2.0 - 0.75, Stroke::new(1.5, Theme::alpha(t.text, if resp.hovered() { 0.6 } else { 0.35 })));
    }
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

pub fn round_btn(ui: &mut Ui, t: &Theme, glyph: &str, filled: bool, size: f32) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(size, size), Sense::click());
    let p = ui.painter();
    let c = rect.center();
    let hov = resp.hovered();
    if filled { p.circle_filled(c, size / 2.0, if hov { Theme::alpha(t.accent, 0.85) } else { t.accent }); }
    else { p.circle_filled(c, size / 2.0, if hov { Theme::alpha(t.text, 0.14) } else { t.faint() }); p.circle_stroke(c, size / 2.0 - 0.5, Stroke::new(1.0, t.stroke())); }
    p.text(c, Align2::CENTER_CENTER, glyph, FontId::proportional(size * 0.5), if filled { t.on_accent() } else { t.text });
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

pub fn accent_btn(ui: &mut Ui, t: &Theme, text: &str, filled: bool) -> Response {
    let b = egui::Button::new(bold(text, 13.0, if filled { t.on_accent() } else { t.text }))
        .fill(if filled { t.accent } else { t.faint() })
        .stroke(Stroke::new(1.0, if filled { Color32::TRANSPARENT } else { t.stroke() }))
        .corner_radius(255.0)
        .min_size(vec2(0.0, 34.0));
    ui.add(b).on_hover_cursor(egui::CursorIcon::PointingHand)
}

pub fn wide_btn(ui: &mut Ui, t: &Theme, text: &str, filled: bool) -> Response {
    let b = egui::Button::new(bold(text, 14.0, if filled { t.on_accent() } else { t.text }))
        .fill(if filled { t.accent } else { t.faint() })
        .stroke(Stroke::new(1.0, if filled { Color32::TRANSPARENT } else { t.stroke() }))
        .corner_radius(12.0)
        .min_size(vec2(ui.available_width(), 36.0));
    ui.add(b)
}

pub fn chip(ui: &mut Ui, t: &Theme, text: &str) -> Response {
    let b = egui::Button::new(body(text, 11.5, t.muted())).fill(t.faint()).stroke(Stroke::new(1.0, t.stroke())).corner_radius(255.0);
    ui.add(b).on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Single-line entry; returns the text when Enter is pressed (and clears the buffer).
pub fn entry(ui: &mut Ui, buf: &mut String, hint: &str) -> Option<String> {
    let r = ui.add(egui::TextEdit::singleline(buf).hint_text(hint).desired_width(f32::INFINITY).margin(vec2(10.0, 8.0)));
    if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
        let v = buf.trim().to_string();
        buf.clear();
        if !v.is_empty() { r.request_focus(); return Some(v); }
    }
    None
}

/// Text bound to a model value: returns Some(new) when edited.
pub fn inline(ui: &mut Ui, value: &str, hint: &str, font: FontId, color: Color32, width: f32) -> Option<String> {
    let mut s = value.to_string();
    let r = ui.add(egui::TextEdit::singleline(&mut s).hint_text(RichText::new(hint).font(font.clone()).color(Theme::alpha(color, 0.35)))
        .font(font).text_color(color).frame(egui::Frame::NONE).desired_width(width));
    if r.changed() { Some(s) } else { None }
}

pub fn bar(ui: &mut Ui, t: &Theme, progress: f32, height: f32) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
    let p = ui.painter();
    p.rect_filled(rect, height / 2.0, Theme::alpha(t.text, 0.12));
    let w = (rect.width() * progress.clamp(0.0, 1.0)).max(height);
    p.rect_filled(Rect::from_min_size(rect.min, vec2(w, height)), height / 2.0, t.accent);
}

pub fn dots(ui: &mut Ui, t: &Theme, states: &[Option<bool>], highlight: Option<usize>) {
    let (rect, _) = ui.allocate_exact_size(vec2(states.len() as f32 * 10.0, 12.0), Sense::hover());
    let p = ui.painter();
    for (i, s) in states.iter().enumerate() {
        let c = Pos2::new(rect.min.x + 5.0 + i as f32 * 10.0, rect.center().y);
        let col = match s { Some(true) => t.accent, Some(false) => Theme::alpha(t.text, 0.18), None => Theme::alpha(t.text, 0.05) };
        p.circle_filled(c, 3.0, col);
        if Some(i) == highlight { p.circle_stroke(c, 5.0, Stroke::new(1.5, t.accent)); }
    }
}

pub fn big_number(ui: &mut Ui, t: &Theme, value: &str, unit: &str, size: f32) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 3.0;
        ui.label(display(value, size, t.text));
        if !unit.is_empty() { ui.add_space(2.0); ui.label(mono(unit, 13.0, t.muted())); }
    });
}

pub fn section(ui: &mut Ui, t: &Theme, s: &str) { ui.label(caps(s, 9.0, t.muted())); }

/// Masonry layout with column spans: each item is rendered into a child Ui at the lowest available spot.
/// Returns each item's on-screen rect.
pub fn masonry(ui: &mut Ui, columns: usize, gap: f32, items: &[(String, usize)], mut render: impl FnMut(&mut Ui, &str)) -> Vec<Rect> {
    let mut rects = Vec::with_capacity(items.len());
    let origin = ui.cursor().min;
    let avail = ui.available_width();
    let col_w = (avail - gap * (columns as f32 - 1.0)) / columns as f32;
    let mut heights = vec![0.0f32; columns];
    for (id, span) in items {
        let span = (*span).clamp(1, columns);
        let (mut best, mut top) = (0, f32::INFINITY);
        for c in 0..=(columns - span) {
            let h = heights[c..c + span].iter().cloned().fold(0.0, f32::max);
            if h < top - 0.5 { best = c; top = h; }
        }
        let w = col_w * span as f32 + gap * (span as f32 - 1.0);
        let rect = Rect::from_min_size(origin + vec2(best as f32 * (col_w + gap), top), vec2(w, 20_000.0));
        let mut child = ui.new_child(UiBuilder::new().max_rect(rect).layout(Layout::top_down(Align::Min)).id_salt(id));
        render(&mut child, id);
        let h = child.min_rect().height();
        rects.push(Rect::from_min_size(rect.min, vec2(w, h)));
        for c in best..best + span { heights[c] = top + h + gap; }
    }
    let total = heights.iter().cloned().fold(0.0, f32::max);
    ui.allocate_space(Vec2::new(avail, (total - gap).max(0.0)));
    rects
}

/// Renders each item into a child Ui at a given rect (relative to the cursor); returns the real on-screen rects.
pub fn place_at(ui: &mut Ui, spots: &[(String, Rect)], mut render: impl FnMut(&mut Ui, &str)) -> Vec<Rect> {
    let origin = ui.cursor().min;
    let avail = ui.available_width();
    let mut out = Vec::with_capacity(spots.len());
    let mut bottom = 0.0f32;
    for (id, r) in spots {
        let max = Rect::from_min_size(origin + r.min.to_vec2(), vec2(r.width(), 20_000.0));
        let mut child = ui.new_child(UiBuilder::new().max_rect(max).layout(Layout::top_down(Align::Min)).id_salt(id));
        render(&mut child, id);
        let real = Rect::from_min_size(max.min, vec2(r.width(), child.min_rect().height()));
        bottom = bottom.max(real.max.y - origin.y);
        out.push(real);
    }
    ui.allocate_space(Vec2::new(avail, bottom));
    out
}
