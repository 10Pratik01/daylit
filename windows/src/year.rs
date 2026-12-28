//! Year: word of the year, Plan with Claude, rate areas, life wheel, goals, year in days.
use crate::app::{upd, App};
use crate::dates;
use crate::logic::LIFE_AREAS;
use crate::model::*;
use crate::parser;
use crate::theme::Theme;
use crate::ui::*;
use egui::{vec2, Align2, FontId, Pos2, Rect, Sense, Stroke, Ui};

pub fn show(ui: &mut Ui, app: &mut App) {
    let w = ui.available_width();
    let cols = if w >= 1100.0 { 3 } else if w >= 700.0 { 2 } else { 1 };
    let items: Vec<(String, usize)> = vec![("word".into(), (cols - 1).max(1)), ("wheel".into(), 1), ("rate".into(), (cols - 1).max(1)), ("goals".into(), cols), ("grid".into(), cols)];
    egui::ScrollArea::vertical().auto_shrink([false; 2]).show(ui, |ui| {
        crate::history::year_header(ui, app);
        masonry(ui, cols, 14.0, &items, |ui, id| match id {
            "word" => word(ui, app), "wheel" => wheel(ui, app), "rate" => rate(ui, app), "goals" => goals(ui, app), _ => grid(ui, app),
        });
        ui.add_space(20.0);
    });
}

fn word(ui: &mut Ui, app: &mut App) {
    let t = app.theme;
    let y = app.view_year.unwrap_or_else(|| app.data.plan_year());
    let plan = app.data.year_plan(y);
    let (mut new_word, mut new_tag, mut copy) = (None, None, false);
    let copied = app.flash.as_ref().is_some_and(|(m, at)| m == "copied" && at.elapsed().as_secs() < 3);
    card(ui, &t, &format!("My word for {y}"), "◎", "", true, |ui| {
        new_word = inline(ui, &plan.word, "YOUR WORD", FontId::new(96.0, egui::FontFamily::Name("display".into())), t.text, ui.available_width());
        new_tag = inline(ui, &plan.tagline, "A line that says what it means to you", FontId::proportional(14.0), t.text, ui.available_width());
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            if accent_btn(ui, &t, if copied { "Copied — paste it into Claude" } else { "Plan with Claude  ⧉" }, true).clicked() { copy = true; }
            ui.label(body("Copies your word, wheel and goals. Paste it into Claude and it will ask you the rest.", 11.0, t.muted()));
        });
    });
    if let Some(v) = new_word { app.update_year(y, |p| p.word = v.to_uppercase()); }
    if let Some(v) = new_tag { app.update_year(y, |p| p.tagline = v); }
    if copy { ui.ctx().copy_text(claude_prompt(&app.data, y)); app.flash("copied"); }
}

pub fn claude_prompt(d: &PlannerData, y: i32) -> String {
    let p = d.year_plan(y);
    let ratings = LIFE_AREAS.iter().map(|a| format!("- {a}: {}/10", p.ratings.get(*a).map(|v| v.to_string()).unwrap_or("not rated".into()))).collect::<Vec<_>>().join("\n");
    let goals = d.goals.iter().filter(|g| !g.deleted && g.year == y)
        .map(|g| format!("- {}{}", g.title, g.steps.iter().map(|s| format!("\n  - [{}] {}", if s.done { "x" } else { " " }, s.title)).collect::<String>()))
        .collect::<Vec<_>>().join("\n");
    format!("Help me plan {y}. Ask me questions one at a time, then give me a simple plan I can put in my planner (habits with the days they count, weekly routines, and goals broken into small steps).\n\nMy word for {y}: {}{}\n\nHow I rate my life right now (1–10):\n{ratings}\n\nMy goals so far:\n{}",
        if p.word.is_empty() { "(not chosen yet — help me pick one)".to_string() } else { p.word.clone() },
        if p.tagline.is_empty() { String::new() } else { format!(" — {}", p.tagline) },
        if goals.is_empty() { "- none yet".to_string() } else { goals })
}

fn rate(ui: &mut Ui, app: &mut App) {
    let t = app.theme;
    let y = app.view_year.unwrap_or_else(|| app.data.plan_year());
    let r = app.data.year_plan(y).ratings;
    let mut set: Option<(String, i32)> = None;
    card(ui, &t, "Rate each area, 1 to 10", "≡", "tap a bar", false, |ui| {
        ui.columns(2, |cols| {
            for (i, area) in LIFE_AREAS.iter().enumerate() {
                let ui = &mut cols[i / 4];
                let v = *r.get(*area).unwrap_or(&0);
                ui.horizontal(|ui| {
                    ui.label(bold(*area, 14.0, t.text));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| ui.label(display(if v == 0 { "–".into() } else { v.to_string() }, 24.0, t.text)));
                });
                let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 16.0), Sense::hover());
                let seg = (rect.width() - 27.0) / 10.0;
                for s in 1..=10 {
                    let sr = Rect::from_min_size(Pos2::new(rect.min.x + (s - 1) as f32 * (seg + 3.0), rect.min.y), vec2(seg, 16.0));
                    let resp = ui.interact(sr, egui::Id::unique(("rate", area, s)), Sense::click());
                    let bar = Rect::from_center_size(sr.center(), vec2(seg, 6.0));
                    ui.painter().rect_filled(bar, 3.0, if s <= v { t.accent } else if resp.hovered() { Theme::alpha(t.accent, 0.4) } else { Theme::alpha(t.text, 0.12) });
                    if resp.clicked() { set = Some((area.to_string(), if v == s { s - 1 } else { s })); }
                }
                ui.add_space(6.0);
            }
        });
    });
    if let Some((a, v)) = set { app.update_year(y, |p| { p.ratings.insert(a, v); }); }
}

fn wheel(ui: &mut Ui, app: &mut App) {
    let t = app.theme;
    let y = app.view_year.unwrap_or_else(|| app.data.plan_year());
    let r = app.data.year_plan(y).ratings;
    let rated: Vec<i32> = LIFE_AREAS.iter().filter_map(|a| r.get(*a).copied()).filter(|v| *v > 0).collect();
    let avg = if rated.is_empty() { String::new() } else { format!("avg {:.1}", rated.iter().sum::<i32>() as f32 / rated.len() as f32) };
    let lowest = LIFE_AREAS.iter().filter(|a| r.get(**a).copied().unwrap_or(0) > 0).min_by_key(|a| r.get(**a).copied().unwrap_or(0));
    card(ui, &t, "Life wheel", "✺", &avg, false, |ui| {
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 320.0), Sense::hover());
        let p = ui.painter();
        let c = rect.center();
        let radius = rect.width().min(rect.height()) / 2.0 - 36.0;
        let pt = |i: usize, f: f32| { let a = i as f32 / 8.0 * std::f32::consts::TAU - std::f32::consts::FRAC_PI_2; Pos2::new(c.x + a.cos() * radius * f, c.y + a.sin() * radius * f) };
        for f in [0.25, 0.5, 0.75, 1.0] { let mut pts: Vec<Pos2> = (0..8).map(|i| pt(i, f)).collect(); pts.push(pts[0]); p.add(egui::Shape::line(pts, Stroke::new(1.0, Theme::alpha(t.text, 0.12)))); }
        for i in 0..8 { p.line_segment([c, pt(i, 1.0)], Stroke::new(1.0, Theme::alpha(t.text, 0.08))); }
        let vals: Vec<f32> = LIFE_AREAS.iter().map(|a| r.get(*a).copied().unwrap_or(0) as f32 / 10.0).collect();
        let poly: Vec<Pos2> = (0..8).map(|i| pt(i, vals[i])).collect();
        // Fan from center: the radar polygon is star-shaped around the center, so this fills it correctly even when not convex.
        let mut mesh = egui::Mesh::default();
        mesh.colored_vertex(c, Theme::alpha(t.accent, 0.35));
        for q in &poly { mesh.colored_vertex(*q, Theme::alpha(t.accent, 0.35)); }
        for i in 0..8u32 { mesh.add_triangle(0, 1 + i, 1 + (i + 1) % 8); }
        p.add(egui::Shape::mesh(mesh));
        let mut outline = poly.clone(); outline.push(poly[0]);
        p.add(egui::Shape::line(outline, Stroke::new(2.0, t.accent)));
        for (i, q) in poly.iter().enumerate() {
            p.circle_filled(*q, 4.5, t.accent);
            p.circle_stroke(*q, 4.5, Stroke::new(1.5, Theme::alpha(t.text, 0.9)));
            p.text(pt(i, 1.18), Align2::CENTER_CENTER, LIFE_AREAS[i].to_uppercase(), FontId::monospace(10.0), t.muted());
        }
        match lowest {
            Some(a) => { ui.horizontal(|ui| { ui.spacing_mut().item_spacing.x = 0.0; ui.label(body("Lowest right now: ", 12.0, t.muted())); ui.label(bold(*a, 12.0, t.text)); ui.label(body(". Start there.", 12.0, t.muted())); }); }
            None => { ui.label(body("Rate each area to draw your wheel.", 12.0, t.muted())); }
        }
    });
}

fn goals(ui: &mut Ui, app: &mut App) {
    let t = app.theme;
    let y = app.view_year.unwrap_or_else(|| app.data.plan_year());
    let goals: Vec<Goal> = app.data.goals.iter().filter(|g| !g.deleted && g.year == y).cloned().collect();
    let mut changes: Vec<(String, Box<dyn FnOnce(&mut Goal)>)> = vec![];
    let mut new_goal = None;
    let mut buf = app.input("goal");
    let mut step_bufs: Vec<(String, String)> = goals.iter().map(|g| (g.id.clone(), app.input(&format!("step-{}", g.id)))).collect();
    card(ui, &t, &format!("Goals for {y}"), "⛰", &format!("{} goals", goals.len()), false, |ui| {
        if goals.is_empty() { ui.label(body("Break each goal into steps and tick them off.", 12.0, t.muted())); }
        let cols = ((ui.available_width() / 320.0) as usize).max(1);
        ui.columns(cols, |columns| {
            for (gi, g) in goals.iter().enumerate() {
                let ui = &mut columns[gi % cols];
                let done = g.steps.iter().filter(|s| s.done).count();
                egui::Frame::new().fill(t.faint()).stroke(Stroke::new(1.0, t.stroke())).corner_radius(14.0).inner_margin(12).show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    ui.horizontal(|ui| {
                        if let Some(v) = inline(ui, &g.title, "Goal", FontId::new(15.0, egui::FontFamily::Name("bold".into())), t.text, ui.available_width() - 70.0) {
                            changes.push((g.id.clone(), Box::new(move |x: &mut Goal| x.title = v)));
                        }
                        ui.label(mono(format!("{done}/{}", g.steps.len()), 10.0, t.muted()));
                        if ui.add(egui::Button::new(body("🗑", 12.0, t.muted())).frame(false)).on_hover_text("Delete goal").clicked() {
                            changes.push((g.id.clone(), Box::new(|x: &mut Goal| x.deleted = true)));
                        }
                    });
                    bar(ui, &t, if g.steps.is_empty() { 0.0 } else { done as f32 / g.steps.len() as f32 }, 4.0);
                    for s in &g.steps {
                        ui.horizontal(|ui| {
                            if check(ui, &t, s.done, 17.0).clicked() { let sid = s.id.clone(); changes.push((g.id.clone(), Box::new(move |x: &mut Goal| { if let Some(st) = x.steps.iter_mut().find(|st| st.id == sid) { st.done = !st.done; } }))); }
                            let mut l = body(&s.title, 13.0, if s.done { t.muted() } else { t.text });
                            if s.done { l = l.strikethrough(); }
                            ui.label(l);
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if ui.add(egui::Button::new(body("×", 12.0, t.muted())).frame(false)).clicked() { let sid = s.id.clone(); changes.push((g.id.clone(), Box::new(move |x: &mut Goal| x.steps.retain(|st| st.id != sid)))); }
                            });
                        });
                    }
                    let sb = &mut step_bufs[gi].1;
                    if let Some(v) = entry(ui, sb, "Add a step") { changes.push((g.id.clone(), Box::new(move |x: &mut Goal| x.steps.push(GoalStep { title: parser::capitalized(&v), ..Default::default() })))); }
                });
                ui.add_space(8.0);
            }
        });
        if let Some(v) = entry(ui, &mut buf, "New goal — e.g. Run a half marathon") { new_goal = Some(v); }
    });
    app.put_input("goal", buf);
    for (id, b) in step_bufs { app.put_input(&format!("step-{id}"), b); }
    for (id, f) in changes { app.mutate(|d| upd(&mut d.goals, &id, f)); }
    if let Some(v) = new_goal { app.mutate(|d| d.goals.push(Goal { year: y, title: parser::capitalized(&v), ..Default::default() })); }
}

fn grid(ui: &mut Ui, app: &mut App) {
    let t = app.theme;
    let k = app.today();
    let year: i32 = k[..4].parse().unwrap_or(2026);
    let start = dates::week_start(&format!("{year:04}-01-01"));
    let weeks = (dates::days_between(&start, &format!("{year:04}-12-31")) / 7 + 1) as usize;
    let scores: Vec<(String, f32)> = (0..weeks * 7).map(|i| { let d = dates::add(i as i64, &start); let s = if d <= k && d.starts_with(&year.to_string()) { app.data.score_fraction(&d) } else { 0.0 }; (d, s) }).collect();
    let logged = scores.iter().filter(|(_, s)| *s > 0.0).count();
    let hover_id = egui::Id::unique("grid-hover");
    let hovered: Option<String> = ui.ctx().memory(|m| m.data.get_temp(hover_id));
    let trailing = hovered.as_ref().and_then(|h| scores.iter().find(|(d, _)| d == h)).map(|(d, s)| format!("{d} · {}%", (s * 100.0) as i32)).unwrap_or(format!("{logged} logged"));
    card(ui, &t, &format!("{year} in days"), "▦", &trailing, false, |ui| {
        let gap = 3.0;
        let cell = ((ui.available_width() - gap * (weeks as f32 - 1.0)) / weeks as f32).min(18.0);
        let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), cell * 7.0 + gap * 6.0), Sense::hover());
        let p = ui.painter();
        let mut now_hover = None;
        for (i, (d, s)) in scores.iter().enumerate() {
            if !d.starts_with(&year.to_string()) { continue; }
            let (w, dd) = (i / 7, i % 7);
            let r = Rect::from_min_size(Pos2::new(rect.min.x + w as f32 * (cell + gap), rect.min.y + dd as f32 * (cell + gap)), vec2(cell, cell));
            let col = if *s > 0.0 { Theme::alpha(t.accent, 0.25 + 0.75 * s) } else { Theme::alpha(t.text, if d.as_str() > k.as_str() { 0.04 } else { 0.09 }) };
            p.rect_filled(r, 3.0, col);
            if *d == k { p.rect_stroke(r, 3.0, Stroke::new(1.5, t.text), egui::StrokeKind::Inside); }
            if resp.hovered() && ui.ctx().pointer_hover_pos().is_some_and(|pos| r.contains(pos)) { now_hover = Some(d.clone()); }
        }
        ui.ctx().memory_mut(|m| match now_hover { Some(h) => { m.data.insert_temp(hover_id, h); } None => m.data.remove::<String>(hover_id) });
    });
}
