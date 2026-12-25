//! 8 looks + custom colors, fonts, and egui visuals.
use crate::model::{Prefs, ThemeColors};
use egui::{Color32, FontData, FontDefinitions, FontFamily};
use std::sync::Arc;

pub struct Preset { pub id: &'static str, pub name: &'static str, pub c: [&'static str; 4] }
pub const PRESETS: [Preset; 8] = [
    Preset { id: "ember", name: "Ember", c: ["#0B0B0C", "#1A1A1C", "#F5F2EE", "#FF5A1F"] },
    Preset { id: "ocean", name: "Ocean", c: ["#060B12", "#111A24", "#EAF2FA", "#2EA8FF"] },
    Preset { id: "forest", name: "Forest", c: ["#070C09", "#121A15", "#ECF4EE", "#3DDC84"] },
    Preset { id: "violet", name: "Violet", c: ["#0A0812", "#17132A", "#F0ECFA", "#8B5CF6"] },
    Preset { id: "rose", name: "Rose", c: ["#0F080B", "#1E1217", "#FAEEF2", "#FF4D8D"] },
    Preset { id: "mono", name: "Mono", c: ["#000000", "#141414", "#FFFFFF", "#E6E6E6"] },
    Preset { id: "sand", name: "Sand", c: ["#F3EDE4", "#FFFDF9", "#1E1A16", "#E8590C"] },
    Preset { id: "paper", name: "Paper", c: ["#F5F6F8", "#FFFFFF", "#111418", "#2563EB"] },
];

pub fn colors(p: &Prefs) -> ThemeColors {
    if p.theme_id == "custom" { if let Some(c) = &p.custom { return c.clone(); } }
    let pr = PRESETS.iter().find(|x| x.id == p.theme_id).unwrap_or(&PRESETS[0]);
    ThemeColors { bg: pr.c[0].into(), surface: pr.c[1].into(), text: pr.c[2].into(), accent: pr.c[3].into() }
}

pub fn hex(s: &str) -> Color32 {
    let h = s.trim().trim_start_matches('#');
    let v = u32::from_str_radix(h, 16).unwrap_or(0);
    if h.len() == 3 { Color32::from_rgb((((v >> 8) & 0xF) * 17) as u8, (((v >> 4) & 0xF) * 17) as u8, ((v & 0xF) * 17) as u8) }
    else { Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8) }
}
pub fn to_hex(c: Color32) -> String { format!("#{:02X}{:02X}{:02X}", c.r(), c.g(), c.b()) }
fn lum(c: Color32) -> f32 { (0.2126 * c.r() as f32 + 0.7152 * c.g() as f32 + 0.0722 * c.b() as f32) / 255.0 }

#[derive(Clone, Copy)]
pub struct Theme { pub bg: Color32, pub surface: Color32, pub text: Color32, pub accent: Color32, pub glass: f32, pub corner: f32 }
impl Theme {
    pub fn from(p: &Prefs) -> Self {
        let c = colors(p);
        Self { bg: hex(&c.bg), surface: hex(&c.surface), text: hex(&c.text), accent: hex(&c.accent), glass: p.glass as f32, corner: p.corner as f32 }
    }
    pub fn is_light(&self) -> bool { lum(self.bg) > 0.5 }
    pub fn alpha(c: Color32, a: f32) -> Color32 { Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), (a.clamp(0.0, 1.0) * 255.0) as u8) }
    pub fn muted(&self) -> Color32 { Self::alpha(self.text, 0.55) }
    pub fn faint(&self) -> Color32 { Self::alpha(self.text, 0.08) }
    pub fn stroke(&self) -> Color32 { Self::alpha(self.text, if self.is_light() { 0.10 } else { 0.08 }) }
    pub fn on_accent(&self) -> Color32 { if lum(self.accent) > 0.6 { Color32::BLACK } else { Color32::WHITE } }
    pub fn card_fill(&self) -> Color32 { Self::alpha(self.surface, (0.92 - self.glass * 3.0).max(0.15)) }
}

/// Condensed headline / mono label fonts from the OS when present (Bahnschrift + Consolas on Windows), else egui defaults.
pub fn install_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    let try_load = |paths: &[&str]| paths.iter().find_map(|p| std::fs::read(p).ok());
    let display = try_load(&[r"C:\Windows\Fonts\bahnschrift.ttf", "/System/Library/Fonts/Supplemental/DIN Condensed Bold.ttf"]);
    let body = try_load(&[r"C:\Windows\Fonts\segoeui.ttf", "/System/Library/Fonts/Supplemental/Arial.ttf"]);
    let body_bold = try_load(&[r"C:\Windows\Fonts\segoeuib.ttf", "/System/Library/Fonts/Supplemental/Arial Bold.ttf"]);
    let mono = try_load(&[r"C:\Windows\Fonts\consola.ttf", "/System/Library/Fonts/Menlo.ttc"]);
    fn add(fonts: &mut FontDefinitions, name: &str, data: Option<Vec<u8>>, fam: FontFamily) {
        if let Some(d) = data {
            fonts.font_data.insert(name.into(), Arc::new(FontData::from_owned(d)));
            fonts.families.entry(fam).or_default().insert(0, name.into());
        }
    }
    add(&mut fonts, "body", body, FontFamily::Proportional);
    add(&mut fonts, "mono", mono, FontFamily::Monospace);
    let fallback = fonts.families[&FontFamily::Proportional].clone();
    add(&mut fonts, "display", display, FontFamily::Name("display".into()));
    add(&mut fonts, "bold", body_bold, FontFamily::Name("bold".into()));
    for fam in ["display", "bold"] { fonts.families.entry(FontFamily::Name(fam.into())).or_default().extend(fallback.clone()); }
    ctx.set_fonts(fonts);
}

pub fn apply_visuals(ctx: &egui::Context, t: &Theme) {
    let mut v = if t.is_light() { egui::Visuals::light() } else { egui::Visuals::dark() };
    v.panel_fill = t.bg;
    v.window_fill = t.surface;
    v.extreme_bg_color = Theme::alpha(t.text, 0.06);
    v.override_text_color = Some(t.text);
    v.selection.bg_fill = Theme::alpha(t.accent, 0.45);
    v.selection.stroke.color = t.accent;
    v.hyperlink_color = t.accent;
    v.widgets.inactive.weak_bg_fill = t.faint();
    v.widgets.inactive.bg_fill = t.faint();
    v.widgets.hovered.weak_bg_fill = Theme::alpha(t.text, 0.14);
    v.widgets.active.weak_bg_fill = Theme::alpha(t.accent, 0.4);
    v.widgets.noninteractive.bg_stroke.color = t.stroke();
    v.text_cursor.stroke.color = t.accent;
    ctx.set_visuals(v);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn hex_roundtrip() { assert_eq!(to_hex(hex("#FF5A1F")), "#FF5A1F"); assert_eq!(hex("#fff"), Color32::WHITE); }
}
