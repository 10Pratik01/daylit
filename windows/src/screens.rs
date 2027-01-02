//! Notes, Me (settings) and the editor dialogs.
use crate::sync;
use crate::app::{upd, App, Editor};
use crate::dates;
use crate::model::*;
use crate::theme::{self, Theme, PRESETS};
use crate::today;
use crate::ui::*;
use egui::{vec2, Align, Layout, Sense, Stroke, Ui};

// MARK: Notes

pub fn notes(ui: &mut Ui, app: &mut App) {
    let t = app.theme;
    let mut search = app.input("note-search");
    let mut notes: Vec<Note> = app.data.notes.iter().filter(|n| !n.deleted).filter(|n| search.is_empty() || n.title.to_lowercase().contains(&search.to_lowercase()) || n.body.to_lowercase().contains(&search.to_lowercase())).cloned().collect();
    notes.sort_by(|a, b| (b.pinned, b.updated_at).cmp(&(a.pinned, a.updated_at)));
    let open_id = app.note_open.clone().filter(|id| app.data.notes.iter().any(|n| &n.id == id && !n.deleted)).or_else(|| notes.first().map(|n| n.id.clone()));
    let mut select = None;
    let mut create = false;
    let mut changes: Vec<(String, Box<dyn FnOnce(&mut Note)>)> = vec![];
    ui.horizontal_top(|ui| {
        ui.allocate_ui_with_layout(vec2(300.0, ui.available_height()), Layout::top_down(Align::Min), |ui| {
            card(ui, &t, "Notes", "📄", "", false, |ui| {
                ui.horizontal(|ui| {
                    ui.add(egui::TextEdit::singleline(&mut search).hint_text("Search notes").desired_width(ui.available_width() - 40.0));
                    if round_btn(ui, &t, "+", true, 30.0).on_hover_text("New note (Ctrl+N)").clicked() { create = true; }
                });
                egui::ScrollArea::vertical().auto_shrink([false, true]).max_height(ui.available_height().max(300.0)).show(ui, |ui| {
                    for n in &notes {
                        let sel = open_id.as_ref() == Some(&n.id);
                        let r = egui::Frame::new().fill(if sel { Theme::alpha(t.accent, 0.18) } else { t.faint() }).stroke(Stroke::new(1.0, if sel { Theme::alpha(t.accent, 0.5) } else { egui::Color32::TRANSPARENT }))
                            .corner_radius(12.0).inner_margin(10).show(ui, |ui| {
                                ui.set_min_width(ui.available_width());
                                ui.label(bold(format!("{}{}", if n.pinned { "📌 " } else { "" }, if n.title.is_empty() { "Untitled" } else { &n.title }), 13.0, t.text));
                                ui.label(body(if n.body.is_empty() { "No text".to_string() } else { n.body.chars().take(80).collect() }, 11.0, t.muted()));
                            }).response.interact(Sense::click());
                        if r.clicked() { select = Some(n.id.clone()); }
                        r.context_menu(|ui| {
                            if ui.button(if n.pinned { "Unpin" } else { "Pin" }).clicked() { changes.push((n.id.clone(), Box::new(|x: &mut Note| x.pinned = !x.pinned))); ui.close(); }
                            if ui.button("Delete").clicked() { changes.push((n.id.clone(), Box::new(|x: &mut Note| x.deleted = true))); ui.close(); }
                        });
                        ui.add_space(4.0);
                    }
                });
            });
        });
        ui.add_space(14.0);
        card(ui, &t, "", "", "", false, |ui| {
            ui.set_min_height(ui.available_height().max(500.0) - 40.0);
            match open_id.as_ref().and_then(|id| app.data.notes.iter().find(|n| &n.id == id)).cloned() {
                Some(n) => {
                    ui.horizontal(|ui| {
                        if let Some(v) = inline(ui, &n.title, "Title", egui::FontId::new(38.0, egui::FontFamily::Name("display".into())), t.text, ui.available_width() - 80.0) {
                            changes.push((n.id.clone(), Box::new(move |x: &mut Note| x.title = v)));
                        }
                        if ui.add(egui::Button::new(body(if n.pinned { "📌" } else { "📍" }, 15.0, if n.pinned { t.accent } else { t.muted() })).frame(false)).on_hover_text(if n.pinned { "Unpin" } else { "Pin" }).clicked() {
                            changes.push((n.id.clone(), Box::new(|x: &mut Note| x.pinned = !x.pinned)));
                        }
                        if ui.add(egui::Button::new(body("🗑", 15.0, t.muted())).frame(false)).on_hover_text("Delete note").clicked() {
                            changes.push((n.id.clone(), Box::new(|x: &mut Note| x.deleted = true)));
                        }
                    });
                    ui.label(mono(chrono::DateTime::from_timestamp_millis(n.created_at).map(|d| d.with_timezone(&chrono::Local).format("%A, %B %-d, %Y").to_string()).unwrap_or_default(), 10.0, t.muted()));
                    let mut b = n.body.clone();
                    if ui.add_sized([ui.available_width(), ui.available_height().max(300.0)], egui::TextEdit::multiline(&mut b).hint_text("Start writing…").frame(egui::Frame::NONE).font(egui::FontId::proportional(15.0))).changed() {
                        changes.push((n.id.clone(), Box::new(move |x: &mut Note| x.body = b)));
                    }
                }
                None => {
                    ui.vertical_centered(|ui| {
                        ui.add_space(120.0);
                        ui.label(body("📄", 34.0, t.muted()));
                        ui.label(bold("No notes yet", 15.0, t.text));
                        if accent_btn(ui, &t, "New note  +", true).clicked() { create = true; }
                    });
                }
            }
        });
    });
    if ui.input(|i| i.modifiers.command && i.key_pressed(egui::Key::N)) { create = true; }
    app.put_input("note-search", search);
    if let Some(id) = select { app.note_open = Some(id); }
    for (id, f) in changes { app.mutate(|d| upd(&mut d.notes, &id, f)); }
    if create { let n = Note::default(); app.note_open = Some(n.id.clone()); app.mutate(|d| d.notes.push(n)); }
}

// MARK: Me

pub fn me(ui: &mut Ui, app: &mut App) {
    let w = ui.available_width();
    let cols = if w >= 1100.0 { 3 } else if w >= 700.0 { 2 } else { 1 };
    let items: Vec<(String, usize)> = ["you", "look", "env", "claude", "layout", "goals", "trackers", "backup", "widgets"].iter().map(|s| (s.to_string(), 1)).collect();
    egui::ScrollArea::vertical().auto_shrink([false; 2]).show(ui, |ui| {
        masonry(ui, cols, 14.0, &items, |ui, id| match id {
            "you" => you(ui, app), "look" => look(ui, app), "env" => env(ui, app), "claude" => claude(ui, app), "layout" => layout(ui, app),
            "goals" => goal_prefs(ui, app), "trackers" => trackers(ui, app), "backup" => backup(ui, app), _ => widgets_card(ui, app),
        });
        ui.add_space(20.0);
    });
}

fn you(ui: &mut Ui, app: &mut App) {
    let t = app.theme;
    let name = app.data.profile.name.clone();
    let mut new = None;
    card(ui, &t, "You", "👤", "", false, |ui| {
        ui.label(body("Your name shows in the greeting.", 11.0, t.muted()));
        new = inline(ui, &name, "Your name", egui::FontId::new(34.0, egui::FontFamily::Name("display".into())), t.text, ui.available_width());
    });
    if let Some(v) = new { app.update_profile(|p| p.name = v); }
}

fn look(ui: &mut Ui, app: &mut App) {
    let t = app.theme;
    let p = app.look_prefs();
    let mut own = app.device.look.is_some();
    let mut pick: Option<&str> = None;
    let mut custom: Option<ThemeColors> = None;
    let (mut glass, mut corner) = (p.glass, p.corner);
    card(ui, &t, "Look", "🎨", "8 looks + custom", false, |ui| {
        ui.checkbox(&mut own, bold("Use a different look on this PC", 13.0, t.text));
        ui.label(body(if own { "Changes here stay on this PC. Your other devices keep their own look." } else { "Off: every signed-in device shares the same look." }, 11.0, t.muted()));
        ui.add_space(6.0);
        egui::Grid::new("themes").num_columns(4).spacing(vec2(8.0, 8.0)).show(ui, |ui| {
            for (i, pr) in PRESETS.iter().enumerate() {
                let sel = p.theme_id == pr.id;
                let w = (ui.available_width().max(240.0) - 24.0) / 4.0;
                let (rect, resp) = ui.allocate_exact_size(vec2(w.min(80.0), 58.0), Sense::click());
                let pa = ui.painter();
                let sw = egui::Rect::from_min_size(rect.min, vec2(rect.width(), 40.0));
                pa.rect_filled(sw, 9.0, theme::hex(pr.c[0]));
                pa.rect_filled(egui::Rect::from_min_size(sw.min + vec2(6.0, 6.0), vec2(sw.width() - 26.0, 28.0)), 5.0, theme::hex(pr.c[1]));
                pa.circle_filled(sw.right_bottom() - vec2(12.0, 12.0), 6.0, theme::hex(pr.c[3]));
                pa.rect_stroke(sw, 9.0, Stroke::new(if sel { 2.0 } else { 1.0 }, if sel { t.accent } else { t.stroke() }), egui::StrokeKind::Inside);
                pa.text(egui::pos2(rect.center().x, rect.max.y - 7.0), egui::Align2::CENTER_CENTER, pr.name, egui::FontId::proportional(10.5), if sel { t.text } else { t.muted() });
                if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() { pick = Some(pr.id); }
                if i % 4 == 3 { ui.end_row(); }
            }
        });
        ui.separator();
        section(ui, &t, "Custom colors");
        let c = theme::colors(&p);
        ui.horizontal(|ui| {
            for (key, label) in [("bg", "Background"), ("surface", "Cards"), ("text", "Text"), ("accent", "Accent")] {
                ui.vertical(|ui| {
                    let cur = match key { "bg" => &c.bg, "surface" => &c.surface, "text" => &c.text, _ => &c.accent };
                    let mut col = theme::hex(cur);
                    if ui.color_edit_button_srgba(&mut col).changed() {
                        let mut nc = c.clone();
                        let h = theme::to_hex(col);
                        match key { "bg" => nc.bg = h, "surface" => nc.surface = h, "text" => nc.text = h, _ => nc.accent = h }
                        custom = Some(nc);
                    }
                    ui.label(body(label, 10.0, t.muted()));
                });
            }
        });
        ui.horizontal(|ui| { ui.label(body("Glass", 13.0, t.text)); ui.add(egui::Slider::new(&mut glass, 0.0..=0.25).show_value(false)); });
        ui.horizontal(|ui| { ui.label(body("Corners", 13.0, t.text)); ui.add(egui::Slider::new(&mut corner, 4.0..=32.0).show_value(false)); });
    });
    if own != app.device.look.is_some() { app.set_own_look(own); }
    if let Some(id) = pick { app.update_look(|p| p.theme_id = id.into()); }
    if let Some(c) = custom { app.update_look(|p| { p.custom = Some(c); p.theme_id = "custom".into(); }); }
    if glass != p.glass || corner != p.corner { app.update_look(|p| { p.glass = glass; p.corner = corner; }); }
}

fn env(ui: &mut Ui, app: &mut App) {
    let t = app.theme;
    let dev = app.device.clone();
    let (mut user, mut pass, mut name) = (std::mem::take(&mut app.login_user), std::mem::take(&mut app.login_pass), std::mem::take(&mut app.name_buf));
    let (mut mode, mut sign_in, mut sign_out, mut sync, mut rename) = (None, false, false, false, false);
    card(ui, &t, "Account & sync", "⟳", "", false, |ui| {
        ui.horizontal(|ui| {
            if ui.selectable_label(dev.mode == "separate", body("Separate", 13.0, t.text)).clicked() { mode = Some("separate"); }
            if ui.selectable_label(dev.mode == "combined", body("Combined", 13.0, t.text)).clicked() { mode = Some("combined"); }
        });
        ui.label(body(if dev.mode == "separate" { "This PC has its own planner (“windows”). The website can show it on its own." }
                      else { "This PC shares one planner with your Mac, phone and the website (“combined”), stored in your account's database." }, 11.0, t.muted()));
        ui.separator();
        if !dev.username.is_empty() {
            ui.label(body("Account name", 10.0, t.muted()));
            ui.horizontal(|ui| {
                let r = ui.add(egui::TextEdit::singleline(&mut name).hint_text("Account name").desired_width(220.0));
                let changed = !name.trim().is_empty() && name.trim() != dev.display_name;
                if changed && (ui.button("Save").clicked() || (r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)))) { rename = true; }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| { if ui.button("Sign out").clicked() { sign_out = true; } });
            });
            ui.label(mono(format!("@{} · doesn't need to be unique", dev.username), 10.0, t.muted()));
            ui.horizontal(|ui| {
                if accent_btn(ui, &t, "Sync now", true).clicked() { sync = true; }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.vertical(|ui| {
                        ui.label(body(&app.sync_status, 11.0, Theme::alpha(t.text, 0.8)));
                        if let Some(ls) = dev.last_sync { ui.label(body(format!("Last sync {}", chrono::DateTime::from_timestamp_millis(ls).map(|d| d.with_timezone(&chrono::Local).format("%H:%M").to_string()).unwrap_or_default()), 10.0, t.muted())); }
                    });
                });
            });
            ui.label(body("Works offline: changes stay on this PC and are sent when you're back online.", 10.0, t.muted()));
        } else {
            ui.label(body("Sign in to sync. Create your account on the website first.", 11.0, t.muted()));
            ui.add(egui::TextEdit::singleline(&mut user).hint_text("Username").desired_width(f32::INFINITY));
            let pr = ui.add(egui::TextEdit::singleline(&mut pass).password(true).hint_text("Password").desired_width(f32::INFINITY));
            if pr.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) { sign_in = true; }
            ui.horizontal(|ui| {
                let label = if app.signing_in { "Signing in…" } else { "Sign in" };
                if ui.add_enabled_ui(!app.signing_in && !user.trim().is_empty() && !pass.is_empty(), |ui| accent_btn(ui, &t, label, true)).inner.clicked() { sign_in = true; }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| ui.label(body("Off: everything stays on this PC.", 10.0, t.muted())));
            });
        }
        if !app.auth_error.is_empty() { ui.label(body(&app.auth_error, 11.0, egui::Color32::from_rgb(0xFF, 0x45, 0x3A))); }
    });
    (app.login_user, app.login_pass, app.name_buf) = (user, pass, name);
    if let Some(m) = mode { app.set_mode(m); }
    if sign_in && !app.signing_in { app.sign_in(); }
    if sign_out { app.sign_out(); }
    if sync { app.sync_now(); }
    if rename { let n = app.name_buf.trim().to_string(); app.set_account_name(&n); }
}

/// Assistant: the user's own Gemini (free) or Claude API key (stored encrypted on the hub), then a chat that can change the planner.
fn claude(ui: &mut Ui, app: &mut App) {
    let t = app.theme;
    if app.device.username.is_empty() {
        card(ui, &t, "Assistant", "✦", "", false, |ui| { ui.label(body("Sign in above to talk to your own AI (Gemini or Claude) about your planner. It can create projects, add tasks and move them along, and add plan items.", 11.0, t.muted())); });
        return;
    }
    if app.assistant.is_none() && !app.chat_busy && app.assistant_error.is_empty() { app.assistant_refresh(); }
    let mut key = app.input("claude-key");
    let mut msg = app.input("claude-msg");
    let (mut save, mut remove, mut send, mut pick_model) = (false, false, false, None);
    let status = app.assistant.clone();
    let who = sync::provider_name(status.as_ref().and_then(|s| s.provider.as_deref()));
    let title = if status.as_ref().is_some_and(|s| s.has_key) { who } else { "Assistant" };
    let mut provider = app.ai_provider_pick.clone();
    card(ui, &t, title, "✦", if app.chat_busy { "thinking…" } else { "" }, false, |ui| {
        match &status {
            None => { ui.label(body("Checking…", 11.0, t.muted())); }
            Some(s) if !s.enabled => { ui.label(body("The assistant is turned off on this Daylit server.", 11.0, t.muted())); }
            Some(s) if !s.has_key => {
                ui.horizontal(|ui| {
                    if ui.selectable_label(provider == "gemini", body("Gemini (free)", 13.0, t.text)).clicked() { provider = "gemini".into(); }
                    if ui.selectable_label(provider == "anthropic", body("Claude", 13.0, t.text)).clicked() { provider = "anthropic".into(); }
                });
                ui.label(body(if provider == "gemini" { "Create a free key at aistudio.google.com → Get API key. Free keys have daily limits; Flash models are the free ones." }
                              else { "Paste a Claude API key from console.anthropic.com → API keys (billed to your Claude account)." }, 11.0, t.muted()));
                let r = ui.add(egui::TextEdit::singleline(&mut key).password(true).hint_text(if provider == "gemini" { "AIza…" } else { "sk-ant-…" }).desired_width(f32::INFINITY));
                if (r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter))) || ui.add_enabled_ui(!app.chat_busy && !key.trim().is_empty(), |ui| accent_btn(ui, &t, "Save key", true)).inner.clicked() { save = true; }
                ui.label(body("The key is checked, then stored encrypted and used only for your chats.", 10.0, t.muted()));
            }
            Some(s) => {
                if s.provider.as_deref() == Some("gemini") && !app.ai_models.is_empty() {
                    let current = app.ai_models.iter().find(|m| Some(&m.id) == s.model.as_ref()).map(|m| m.label()).unwrap_or_else(|| s.model.clone().unwrap_or_default());
                    egui::ComboBox::from_label(body("Model", 11.0, t.muted())).selected_text(current).width(260.0).show_ui(ui, |ui| {
                        for m in &app.ai_models { if ui.selectable_label(Some(&m.id) == s.model.as_ref(), m.label()).clicked() { pick_model = Some(m.id.clone()); } }
                    });
                } else {
                    ui.label(body(if s.provider.as_deref() == Some("gemini") { s.model.clone().unwrap_or_default() } else { "Claude Opus 5.6".into() }, 10.0, t.muted()));
                }
                egui::ScrollArea::vertical().max_height(260.0).stick_to_bottom(true).show(ui, |ui| {
                    if app.chat.is_empty() { ui.label(body("Try: “Create a project Launch website with tasks: copy, design, build, test. I'm doing copy now.”", 11.0, t.muted())); }
                    for (role, text) in &app.chat {
                        let you = role == "user";
                        ui.label(caps(if you { "you" } else { who }, 9.0, if you { t.muted() } else { t.accent }));
                        ui.label(body(text, 13.0, t.text));
                        ui.add_space(6.0);
                    }
                });
                ui.horizontal(|ui| {
                    let r = ui.add(egui::TextEdit::singleline(&mut msg).hint_text(format!("Ask {who} to plan or update a project")).desired_width(ui.available_width() - 70.0));
                    if (r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter))) || ui.add_enabled_ui(!app.chat_busy, |ui| accent_btn(ui, &t, "Send", true)).inner.clicked() { send = true; }
                });
                if ui.add(egui::Button::new(body("Remove my key", 10.0, t.muted())).frame(false)).clicked() { remove = true; }
            }
        }
        if !app.assistant_error.is_empty() {
            ui.label(body(&app.assistant_error, 11.0, egui::Color32::from_rgb(0xFF, 0x45, 0x3A)));
            if ui.small_button("Try again").clicked() { app.assistant_error.clear(); app.assistant = None; }
        }
    });
    app.ai_provider_pick = provider;
    if save { let k = std::mem::take(&mut key); app.save_assistant_key(&k); }
    if remove { app.remove_assistant_key(); app.chat.clear(); }
    if let Some(id) = pick_model { app.set_assistant_model(&id); }
    if send && !msg.trim().is_empty() { let m = std::mem::take(&mut msg); app.ask(&m); }
    app.put_input("claude-key", key);
    app.put_input("claude-msg", msg);
}

fn layout(ui: &mut Ui, app: &mut App) {
    let t = app.theme;
    let order = today::ordered(&app.data);
    let hidden = app.data.prefs.hidden_cards.clone();
    let name = |id: &str| if let Some(tid) = id.strip_prefix("tracker:") { app.data.trackers.iter().find(|x| x.id == tid).map(|x| x.name.clone()).unwrap_or("Custom card".into()) } else { today::card_name(id).to_string() };
    let names: Vec<String> = order.iter().map(|id| name(id)).collect();
    let (mut swap, mut vis, mut reset) = (None, None, false);
    card(ui, &t, "Today layout", "▦", "show · hide · reorder", false, |ui| {
        for (i, id) in order.iter().enumerate() {
            ui.horizontal(|ui| {
                let mut shown = !hidden.contains(id);
                if ui.checkbox(&mut shown, body(&names[i], 13.0, if hidden.contains(id) { t.muted() } else { t.text })).changed() { vis = Some((id.clone(), shown)); }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.add_enabled(i + 1 < order.len(), egui::Button::new("▼").frame(false)).clicked() { swap = Some((i, i + 1)); }
                    if ui.add_enabled(i > 0, egui::Button::new("▲").frame(false)).clicked() { swap = Some((i, i - 1)); }
                });
            });
        }
        if ui.add(egui::Button::new(body("Reset layout", 11.0, t.accent)).frame(false)).clicked() { reset = true; }
    });
    if let Some((a, b)) = swap { let mut o = order.clone(); o.swap(a, b); app.update_prefs(|p| p.card_order = o); }
    if let Some((id, shown)) = vis { app.update_prefs(|p| { p.hidden_cards.retain(|x| *x != id); if !shown { p.hidden_cards.push(id); } }); }
    if reset { app.update_prefs(|p| p.reset_layout()); }
}

fn goal_prefs(ui: &mut Ui, app: &mut App) {
    let t = app.theme;
    let mut p = app.data.prefs.clone();
    let before = p.clone();
    let auto_year = { let mut q = app.data.clone(); q.prefs.plan_year = None; q.plan_year() };
    card(ui, &t, "Daily goals", "🎯", "", false, |ui| {
        egui::Grid::new("goals").num_columns(2).spacing(vec2(16.0, 8.0)).show(ui, |ui| {
            ui.label(body("Water", 13.0, t.text)); ui.add(egui::DragValue::new(&mut p.water_goal).range(1..=20).suffix(" glasses")); ui.end_row();
            ui.label(body("Sleep", 13.0, t.text)); ui.add(egui::DragValue::new(&mut p.sleep_goal).range(4.0..=12.0).speed(0.5).suffix(" h")); ui.end_row();
            ui.label(body("Move", 13.0, t.text)); ui.add(egui::DragValue::new(&mut p.move_goal).range(5..=240).speed(5).suffix(" min")); ui.end_row();
            ui.label(body("Reading", 13.0, t.text)); ui.add(egui::DragValue::new(&mut p.reading_goal).range(1..=200).suffix(" pages")); ui.end_row();
            ui.label(body("Plan year", 13.0, t.text));
            egui::ComboBox::from_id_salt("planyear").selected_text(p.plan_year.map(|y| y.to_string()).unwrap_or(format!("Automatic ({auto_year})"))).show_ui(ui, |ui| {
                ui.selectable_value(&mut p.plan_year, None, "Automatic");
                for y in (auto_year - 2)..=(auto_year + 1) { ui.selectable_value(&mut p.plan_year, Some(y), y.to_string()); }
            });
            ui.end_row();
        });
    });
    if p != before { app.update_prefs(|q| { q.water_goal = p.water_goal; q.sleep_goal = p.sleep_goal; q.move_goal = p.move_goal; q.reading_goal = p.reading_goal; q.plan_year = p.plan_year; }); }
}

fn trackers(ui: &mut Ui, app: &mut App) {
    let t = app.theme;
    let list: Vec<Tracker> = app.data.live_trackers().into_iter().cloned().collect();
    let mut open = None;
    card(ui, &t, "Custom cards", "⊞", "", false, |ui| {
        ui.label(body("Make your own: e.g. a weekly checklist with two items, a daily counter, a monthly number.", 11.0, t.muted()));
        for tr in &list {
            ui.horizontal(|ui| {
                ui.label(bold(&tr.name, 13.0, t.text));
                ui.label(body(format!("{:?} · {}", tr.kind, match tr.period { TrackerPeriod::Day => "daily", TrackerPeriod::Week => "weekly", TrackerPeriod::Month => "monthly" }).to_lowercase(), 11.0, t.muted()));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| if ui.add(egui::Button::new(body("Edit", 11.0, t.accent)).frame(false)).clicked() { open = Some(Editor::Tracker(tr.clone(), false)); });
            });
        }
        if accent_btn(ui, &t, "New custom card  +", true).clicked() { open = Some(Editor::Tracker(Tracker::default(), true)); }
    });
    if open.is_some() { app.editor = open; }
}

fn backup(ui: &mut Ui, app: &mut App) {
    let t = app.theme;
    let (mut save, mut restore, mut erase) = (false, false, false);
    let pending: Option<PlannerData> = ui.ctx().memory(|m| m.data.get_temp::<String>(egui::Id::unique("pending-restore"))).and_then(|s| PlannerData::load(&s).ok());
    card(ui, &t, "Backup", "💾", "", false, |ui| {
        ui.label(body("Everything is saved on this PC. Save a backup file whenever you like.", 11.0, t.muted()));
        ui.horizontal(|ui| {
            if accent_btn(ui, &t, "Save backup", true).clicked() { save = true; }
            if accent_btn(ui, &t, "Restore…", false).clicked() { restore = true; }
        });
        if let Some((m, at)) = &app.flash { if at.elapsed().as_secs() < 5 && m != "copied" && !m.starts_with("Sorted") { ui.label(body(m, 11.0, t.accent)); } }
        if ui.add(egui::Button::new(body("Erase everything in this environment… (double-click)", 11.0, egui::Color32::from_rgb(229, 72, 77))).frame(false)).double_clicked() { erase = true; }
    });
    if let Some(p) = pending {
        egui::Window::new("Restore this backup?").collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).show(ui.ctx(), |ui| {
            ui.label("Merge keeps the newest version of each item. Replace overwrites this environment.");
            ui.horizontal(|ui| {
                if ui.button("Merge").clicked() { app.mutate(|d| *d = merge(d, &p)); app.flash("Backup merged."); ui.ctx().memory_mut(|m| m.data.remove::<String>(egui::Id::unique("pending-restore"))); }
                if ui.button("Replace everything").clicked() { app.replace_all(p.clone()); app.flash("Backup restored."); ui.ctx().memory_mut(|m| m.data.remove::<String>(egui::Id::unique("pending-restore"))); }
                if ui.button("Cancel").clicked() { ui.ctx().memory_mut(|m| m.data.remove::<String>(egui::Id::unique("pending-restore"))); }
            });
        });
    }
    if save {
        if let Some(path) = rfd::FileDialog::new().add_filter("JSON", &["json"]).set_file_name(format!("planner-backup-{}.json", app.today())).save_file() {
            match std::fs::write(&path, app.data.encode_pretty()) { Ok(()) => app.flash("Backup saved."), Err(e) => app.flash(format!("Could not save: {e}")) }
        }
    }
    if restore {
        if let Some(path) = rfd::FileDialog::new().add_filter("JSON", &["json"]).pick_file() {
            match std::fs::read_to_string(&path).map_err(|e| e.to_string()).and_then(|s| PlannerData::load(&s).map(|_| s)) {
                Ok(s) => { ui.ctx().memory_mut(|m| { m.data.insert_temp(egui::Id::unique("pending-restore"), s); }); }
                Err(_) => app.flash("That file isn't a planner backup."),
            }
        }
    }
    if erase { app.replace_all(seed()); app.flash("Erased."); }
}

fn widgets_card(ui: &mut Ui, app: &mut App) {
    let t = app.theme;
    let mut toggles = vec![];
    card(ui, &t, "Desktop widgets", "🗗", "always on top", false, |ui| {
        ui.label(body("Small windows that stay on your desktop. Drag them anywhere; Water and Habits work right from the widget.", 11.0, t.muted()));
        for (id, label) in [("today", "Today"), ("water", "Water"), ("habits", "Habits"), ("habitgraph", "Habit graph"), ("upnext", "Up next")] {
            let mut on = app.device.widgets.iter().any(|w| w == id);
            if ui.checkbox(&mut on, body(label, 13.0, t.text)).changed() { toggles.push((id, on)); }
        }
    });
    for (id, on) in toggles { app.update_device(|d| { d.widgets.retain(|w| w != id); if on { d.widgets.push(id.into()); } }); }
}

// MARK: Editors (modal windows)

pub fn editors(ctx: &egui::Context, app: &mut App) {
    let Some(mut ed) = app.editor.take() else { return };
    let t = app.theme;
    let mut close = false;
    let title = match &ed { Editor::Item(_) => "Plan item", Editor::Habit(_) => "Habit", Editor::Tracker(_, new) => if *new { "New card" } else { "Edit card" } };
    let mut action: Option<Box<dyn FnOnce(&mut App)>> = None;
    egui::Window::new(title).collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).default_width(420.0)
        .frame(egui::Frame::new().fill(t.bg).stroke(egui::Stroke::new(1.0, t.stroke())).corner_radius(16.0).inner_margin(18).shadow(egui::Shadow { offset: [0, 8], blur: 32, spread: 0, color: egui::Color32::from_black_alpha(120) }))
        .show(ctx, |ui| {
            match &mut ed {
                Editor::Item(it) => {
                    ui.add(egui::TextEdit::singleline(&mut it.title).hint_text("Title").desired_width(f32::INFINITY));
                    let mut date = it.date.clone().unwrap_or_else(|| app.today());
                    ui.horizontal(|ui| { ui.label(if it.repeat_days.is_empty() { "Date" } else { "Starts" }); ui.add(egui::TextEdit::singleline(&mut date).desired_width(110.0)); ui.label(body("yyyy-mm-dd", 10.0, t.muted())); });
                    if dates::date(&date).is_some() { it.date = Some(date); }
                    let mut has_time = it.time.is_some();
                    ui.horizontal(|ui| {
                        ui.checkbox(&mut has_time, "At a time");
                        if has_time {
                            let mut m = it.time.unwrap_or(540);
                            let (mut h, mut mm) = (m / 60, m % 60);
                            ui.add(egui::DragValue::new(&mut h).range(0..=23).suffix(" h"));
                            ui.add(egui::DragValue::new(&mut mm).range(0..=59).speed(5).suffix(" m"));
                            m = h * 60 + mm; it.time = Some(m);
                            ui.label(body(dates::time_label(m), 12.0, t.muted()));
                        } else { it.time = None; }
                    });
                    let mut dur = it.duration.unwrap_or(0);
                    ui.horizontal(|ui| { ui.label("Duration"); ui.add(egui::DragValue::new(&mut dur).range(0..=720).speed(15).suffix(" min")); });
                    it.duration = (dur > 0).then_some(dur);
                    let mut until = it.end_date.clone().unwrap_or_default();
                    ui.horizontal(|ui| { ui.label(if it.repeat_days.is_empty() { "Until (more than one day)" } else { "Stop repeating on" }); ui.add(egui::TextEdit::singleline(&mut until).hint_text("yyyy-mm-dd").desired_width(110.0)); });
                    it.end_date = dates::date(&until).is_some().then_some(until).filter(|u| it.date.as_deref().is_some_and(|s| u.as_str() > s));
                    weekday_picker(ui, &t, &mut it.repeat_days, "Repeats on");
                    const ALARMS: [(&str, Option<i32>); 8] = [("Off", None), ("At the start", Some(0)), ("5 min before", Some(5)), ("10 min before", Some(10)),
                        ("15 min before", Some(15)), ("30 min before", Some(30)), ("1 hour before", Some(60)), ("1 day before", Some(1440))];
                    ui.horizontal(|ui| {
                        ui.label(if it.time.is_some() || it.alarm.is_none() { "⏰ Alarm" } else { "⏰ Alarm (rings at 9am)" });
                        egui::ComboBox::from_id_salt("alarm").selected_text(ALARMS.iter().find(|a| a.1 == it.alarm).map_or("Off", |a| a.0))
                            .show_ui(ui, |ui| for (label, v) in ALARMS { ui.selectable_value(&mut it.alarm, v, label); });
                    });
                    ui.horizontal(|ui| {
                        if ui.button(body("Delete", 13.0, egui::Color32::from_rgb(229, 72, 77))).clicked() { let id = it.id.clone(); action = Some(Box::new(move |a| a.mutate(|d| upd(&mut d.items, &id, |x| x.deleted = true)))); close = true; }
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if accent_btn(ui, &t, "Save", true).clicked() { let v = it.clone(); action = Some(Box::new(move |a| a.mutate(|d| upd(&mut d.items, &v.id.clone(), |x| { *x = PlanItem { title: if v.title.trim().is_empty() { "Untitled".into() } else { v.title.clone() }, ..v.clone() }; })))); close = true; }
                            if ui.button("Cancel").clicked() { close = true; }
                        });
                    });
                }
                Editor::Habit(h) => {
                    ui.add(egui::TextEdit::singleline(&mut h.name).hint_text("Name").desired_width(f32::INFINITY));
                    weekday_picker(ui, &t, &mut h.days, "Counts on");
                    ui.horizontal(|ui| {
                        if ui.button(body("Delete", 13.0, egui::Color32::from_rgb(229, 72, 77))).clicked() { let id = h.id.clone(); action = Some(Box::new(move |a| a.mutate(|d| upd(&mut d.habits, &id, |x| x.deleted = true)))); close = true; }
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if accent_btn(ui, &t, "Save", true).clicked() { let v = h.clone(); action = Some(Box::new(move |a| a.mutate(|d| upd(&mut d.habits, &v.id.clone(), |x| { x.name = v.name.clone(); x.days = v.days.clone(); })))); close = true; }
                            if ui.button("Cancel").clicked() { close = true; }
                        });
                    });
                }
                Editor::Tracker(tr, is_new) => {
                    ui.add(egui::TextEdit::singleline(&mut tr.name).hint_text("Name, e.g. Weekly chores").desired_width(f32::INFINITY));
                    ui.horizontal(|ui| { ui.label("Type"); for (k, l) in [(TrackerKind::Checklist, "Checklist"), (TrackerKind::Counter, "Counter"), (TrackerKind::Number, "Number"), (TrackerKind::Text, "Text")] { ui.selectable_value(&mut tr.kind, k, l); } });
                    ui.horizontal(|ui| { ui.label("Resets"); for (k, l) in [(TrackerPeriod::Day, "Every day"), (TrackerPeriod::Week, "Every week"), (TrackerPeriod::Month, "Every month")] { ui.selectable_value(&mut tr.period, k, l); } });
                    if tr.kind == TrackerKind::Checklist {
                        section(ui, &t, "Items");
                        let mut remove = None;
                        for (i, item) in tr.items.iter_mut().enumerate() {
                            ui.horizontal(|ui| { ui.add(egui::TextEdit::singleline(item).desired_width(300.0)); if ui.button("−").clicked() { remove = Some(i); } });
                        }
                        if let Some(i) = remove { tr.items.remove(i); }
                        let mut nb = app.input("tracker-item");
                        if let Some(v) = entry(ui, &mut nb, "Add item, press Enter") { tr.items.push(v); }
                        app.put_input("tracker-item", nb);
                    }
                    if matches!(tr.kind, TrackerKind::Counter | TrackerKind::Number) {
                        let mut g = tr.goal.unwrap_or(0.0);
                        ui.horizontal(|ui| { ui.label("Goal"); ui.add(egui::DragValue::new(&mut g).range(0.0..=100000.0)); ui.label("Unit"); ui.add(egui::TextEdit::singleline(&mut tr.unit).desired_width(80.0)); });
                        tr.goal = (g > 0.0).then_some(g);
                    }
                    ui.horizontal(|ui| {
                        if !*is_new && ui.button(body("Delete", 13.0, egui::Color32::from_rgb(229, 72, 77))).clicked() { let id = tr.id.clone(); action = Some(Box::new(move |a| a.mutate(|d| upd(&mut d.trackers, &id, |x| x.deleted = true)))); close = true; }
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if accent_btn(ui, &t, "Save", true).clicked() {
                                let mut v = tr.clone();
                                if v.name.trim().is_empty() { v.name = "My card".into(); }
                                v.updated_at = now_ms();
                                let new = *is_new;
                                action = Some(Box::new(move |a| a.mutate(|d| if new { d.trackers.push(v) } else { upd(&mut d.trackers, &v.id.clone(), |x| *x = v) })));
                                close = true;
                            }
                            if ui.button("Cancel").clicked() { close = true; }
                        });
                    });
                }
            }
        });
    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) { close = true; }
    if let Some(a) = action { a(app); }
    if !close { app.editor = Some(ed); }
}

fn weekday_picker(ui: &mut Ui, t: &Theme, days: &mut Vec<u32>, label: &str) {
    ui.horizontal(|ui| {
        ui.label(label);
        for d in 1..=7u32 {
            let on = days.contains(&d);
            let b = egui::Button::new(mono(&dates::WEEKDAY_SHORT[d as usize - 1][..2], 11.0, if on { t.on_accent() } else { t.text })).fill(if on { t.accent } else { t.faint() }).corner_radius(7.0).min_size(vec2(34.0, 26.0));
            if ui.add(b).clicked() { if on { days.retain(|x| *x != d) } else { days.push(d); days.sort(); } }
        }
    });
}
