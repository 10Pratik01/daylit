#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")] // no console window in release builds

mod app;
mod dates;
mod history;
mod alarm;
mod logic;
mod model;
mod parser;
mod screens;
mod store;
mod sync;
mod theme;
mod today;
mod ui;
mod week;
mod widgets;
mod year;

use app::{App, Tab};
use theme::Theme;
use ui::*;

struct PlannerApp { app: App, applied: Option<(egui::Color32, egui::Color32, egui::Color32, egui::Color32)> }

impl eframe::App for PlannerApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let app = &mut self.app;
        app.tick();
        let t = app.theme;
        let ctx = ui.ctx().clone();
        let key = (t.bg, t.surface, t.text, t.accent);
        if self.applied != Some(key) { theme::apply_visuals(&ctx, &t); self.applied = Some(key); }
        // Keyboard: Ctrl+1..5 switch tabs.
        ctx.input(|i| for (n, tab) in [(egui::Key::Num1, Tab::Today), (egui::Key::Num2, Tab::Week), (egui::Key::Num3, Tab::Habits), (egui::Key::Num4, Tab::Year), (egui::Key::Num5, Tab::Notes), (egui::Key::Num6, Tab::Me)] {
            if i.modifiers.command && i.key_pressed(n) { app.tab = tab; }
        });

        egui::CentralPanel::default().frame(egui::Frame::new().fill(t.bg).inner_margin(egui::Margin { left: 22, right: 22, top: 14, bottom: 0 })).show(ui, |ui| {
            // Accent glow in the top-left corner.
            let r = ui.max_rect().expand(22.0);
            ui.painter().add(radial_glow(r.min, r.width().max(r.height()) * 0.75, Theme::alpha(t.accent, if t.is_light() { 0.22 } else { 0.38 })));
            ui.painter().add(radial_glow(r.max, r.width() * 0.5, Theme::alpha(t.accent, if t.is_light() { 0.08 } else { 0.14 })));
            header(ui, app);
            ui.add_space(12.0);
            match app.tab {
                Tab::Today => today::show(ui, app),
                Tab::Week => week::show(ui, app),
                Tab::Habits => history::habits(ui, app),
                Tab::Year => year::show(ui, app),
                Tab::Notes => screens::notes(ui, app),
                Tab::Me => screens::me(ui, app),
            }
        });
        screens::editors(&ctx, app);
        widgets::show(&ctx, app);
        let next_alarm = app.check_alarms();
        alarm::show(&ctx, app);
        // Clock, timers and background sync need periodic frames even when idle.
        // A pending save needs a frame soon after the 350 ms debounce, even if the mouse stops.
        let wait_ms = if app.is_dirty() { 400 } else if !app.ringing.is_empty() { 1_000 } else { 20_000 };   // network threads wake the UI themselves
        let wait = std::time::Duration::from_millis(wait_ms);
        ctx.request_repaint_after(next_alarm.map_or(wait, |n| n.min(wait)));
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) { self.app.save_now(); }
}

fn header(ui: &mut egui::Ui, app: &mut App) {
    let t = app.theme;
    let year = app.data.plan_year();
    ui.horizontal(|ui| {
        let (r, _) = ui.allocate_exact_size(egui::vec2(32.0, 32.0), egui::Sense::hover());
        ui.painter().rect_filled(r, 9.0, t.accent);
        ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, "✦", egui::FontId::proportional(18.0), t.on_accent());
        ui.label(display("DAYLIT", 24.0, t.text));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let now = chrono::Local::now();
            ui.vertical(|ui| {
                ui.with_layout(egui::Layout::top_down(egui::Align::Max), |ui| {
                    ui.label(mono(now.format("%-I:%M %p").to_string(), 12.0, t.text));
                    ui.label(mono(now.format("%a, %-d %b").to_string(), 10.0, t.muted()));
                });
            });
            if app.device.sync_enabled { ui.label(body(if app.sync_status == "Synced" { "☁✓" } else { "☁" }, 14.0, t.muted())).on_hover_text(&app.sync_status); }
            // Tab pill, centred in the remaining space.
            let tabs = [(Tab::Today, "☀ Today".to_string()), (Tab::Week, "🗓 Week".into()), (Tab::Habits, "✔ Habits".into()), (Tab::Year, format!("◎ {year}")), (Tab::Notes, "📄 Notes".into()), (Tab::Me, "👤 Me".into())];
            let pill_w = 470.0;
            let pad = ((ui.available_width() - pill_w) / 2.0 - 120.0).max(0.0);
            ui.add_space(pad);
            egui::Frame::new().fill(Theme::alpha(t.surface, 0.8)).stroke(egui::Stroke::new(1.0, t.stroke())).corner_radius(255.0).inner_margin(4).show(ui, |ui| {
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 2.0;
                    let clash = app.data.has_collision_in_week(&app.today());
                    for (tab, label) in tabs {
                        let sel = app.tab == tab;
                        let label = if tab == Tab::Week && clash { format!("{label} ▲") } else { label };
                        let (fg, bg) = if sel { if t.is_light() { (egui::Color32::WHITE, egui::Color32::BLACK) } else { (egui::Color32::BLACK, egui::Color32::WHITE) } } else { (Theme::alpha(t.text, 0.75), egui::Color32::TRANSPARENT) };
                        let text = if tab == Tab::Week && clash {
                            // Red ▲ after the label while this week has a collision.
                            let mut job = egui::text::LayoutJob::default();
                            let font = egui::FontId::new(12.5, egui::FontFamily::Name("bold".into()));
                            let (name, tri) = label.split_at(label.len() - "▲".len());
                            job.append(name, 0.0, egui::TextFormat::simple(font.clone(), fg));
                            job.append(tri, 0.0, egui::TextFormat::simple(font, egui::Color32::from_rgb(0xFF, 0x45, 0x3A)));
                            egui::WidgetText::from(job)
                        } else { bold(label, 12.5, fg).into() };
                        let b = ui.add(egui::Button::new(text).fill(bg).corner_radius(255.0).min_size(egui::vec2(84.0, 30.0)).stroke(egui::Stroke::NONE));
                        let b = if tab == Tab::Week && clash { b.on_hover_text("Collisions this week") } else { b };
                        if b.clicked() { app.tab = tab; }
                    }
                });
            });
        });
    });
}

fn main() -> eframe::Result {
    let opts = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_title("Daylit").with_inner_size([1380.0, 900.0]).with_min_inner_size([760.0, 560.0]),
        ..Default::default()
    };
    eframe::run_native("Daylit", opts, Box::new(|cc| {
        theme::install_fonts(&cc.egui_ctx);
        let mut app = App::new(store::Store::new());
        app.syncer.repaint = Some(cc.egui_ctx.clone());
        // `planner --tab week` opens on a tab (used by shortcuts).
        let args: Vec<String> = std::env::args().collect();
        if let Some(i) = args.iter().position(|a| a == "--tab") {
            app.tab = match args.get(i + 1).map(|s| s.as_str()) { Some("week") => Tab::Week, Some("year") => Tab::Year, Some("notes") => Tab::Notes, Some("me") => Tab::Me, _ => Tab::Today };
        }
        Ok(Box::new(PlannerApp { app, applied: None }))
    }))
}
