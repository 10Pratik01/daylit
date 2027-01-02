//! Ringing alarms: an always-on-top window with the item, Done / Snooze 10 min / Dismiss, the Windows alarm sound
//! (repeated every few seconds) and a flashing taskbar button. Alarms ring while Daylit is running (it can be in the background).
use crate::app::App;
use crate::dates;
use crate::theme::Theme;
use crate::ui::*;
use egui::{ViewportBuilder, ViewportCommand, ViewportId};

pub fn show(ctx: &egui::Context, app: &mut App) {
    if app.ringing.is_empty() { return; }
    let t = app.theme;
    let beep_id = egui::Id::unique("alarm-beep");
    let now = ctx.input(|i| i.time);
    let last: f64 = ctx.data(|m| m.get_temp(beep_id)).unwrap_or(f64::NEG_INFINITY);
    if now - last > 4.0 {
        ctx.data_mut(|m| m.insert_temp(beep_id, now));
        play_sound();
        ctx.send_viewport_cmd_to(ViewportId::ROOT, ViewportCommand::RequestUserAttention(egui::UserAttentionType::Critical));
    }
    let builder = ViewportBuilder::default().with_title("Daylit · Alarm").with_inner_size([360.0, 96.0 + 64.0 * app.ringing.len().min(4) as f32])
        .with_always_on_top().with_resizable(false).with_minimize_button(false);
    let mut answer: Option<(usize, &'static str)> = None;
    ctx.show_viewport_immediate(ViewportId::from_hash_of("alarm"), builder, |ui, _| {
        egui::CentralPanel::default().frame(egui::Frame::new().fill(t.bg).inner_margin(16)).show(ui, |ui| {
            ui.label(caps("⏰ Alarm", 11.0, t.accent));
            ui.add_space(6.0);
            for (i, (it, day)) in app.ringing.iter().enumerate().take(4) {
                let when = match (it.time, it.alarm.unwrap_or(0)) {
                    (Some(tm), 0) => format!("Now · {}", dates::time_label(tm)),
                    (Some(tm), b) => format!("In {} min · {}", b, dates::time_label(tm)),
                    (None, _) => format!("Today · {day}"),
                };
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label(bold(&it.title, 15.0, t.text));
                        ui.label(mono(when, 10.0, t.muted()));
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button("Dismiss").clicked() { answer = Some((i, "dismiss")); }
                        if ui.button("Snooze 10 min").clicked() { answer = Some((i, "snooze")); }
                        if accent_btn(ui, &t, "Done", true).clicked() { answer = Some((i, "done")); }
                    });
                });
                ui.add_space(8.0);
            }
            if app.ringing.len() > 4 { ui.label(body(format!("+{} more", app.ringing.len() - 4), 11.0, Theme::alpha(t.text, 0.6))); }
        });
        // Closing the window dismisses everything that is ringing.
        if ui.ctx().input(|i| i.viewport().close_requested()) { answer = Some((usize::MAX, "dismiss-all")); }
    });
    match answer {
        Some((_, "dismiss-all")) => app.ringing.clear(),
        Some((i, a)) => app.answer_alarm(i, a),
        None => {}
    }
}

#[cfg(windows)]
fn play_sound() {
    use windows_sys::Win32::Media::Audio::{PlaySoundW, SND_ALIAS, SND_ASYNC};
    let alias: Vec<u16> = "SystemExclamation\0".encode_utf16().collect();
    unsafe { PlaySoundW(alias.as_ptr(), std::ptr::null_mut(), SND_ALIAS | SND_ASYNC); }
}
#[cfg(not(windows))]
fn play_sound() {}
