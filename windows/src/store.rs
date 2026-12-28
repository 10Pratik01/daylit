//! One JSON file per environment + device.json, in %APPDATA%\Planner on Windows.
use crate::model::{new_id, PlannerData};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

/// Device-local settings (never synced).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct DeviceSettings {
    pub mode: String,               // "separate" | "combined"
    pub sync_enabled: bool,
    pub device_id: String,
    pub last_sync: Option<i64>,
    pub widgets: Vec<String>,       // open desktop widgets: today, water, habits, upnext
    /// Signed-in account. The password is never stored; the device token is in the OS credential store.
    pub username: String,
    pub display_name: String,
    /// The hub's version of the synced planner after our last sync (SPEC "Smart sync").
    pub version: i64,
    /// This device's own look (not synced); None = use the shared look in prefs.
    #[serde(skip_serializing_if = "Option::is_none")] pub look: Option<DeviceLook>,
}
impl Default for DeviceSettings {
    fn default() -> Self { Self { mode: "separate".into(), sync_enabled: false, device_id: new_id(), last_sync: None, widgets: vec![], username: String::new(), display_name: String::new(), version: 0, look: None } }
}

/// The look fields of Prefs, kept per device when "Use a different look on this device" is on.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct DeviceLook { pub theme_id: String, pub custom: Option<crate::model::ThemeColors>, pub glass: f64, pub corner: f64 }
impl Default for DeviceLook { fn default() -> Self { Self { theme_id: "ember".into(), custom: None, glass: 0.06, corner: 22.0 } } }
impl DeviceLook {
    pub fn of(p: &crate::model::Prefs) -> Self { Self { theme_id: p.theme_id.clone(), custom: p.custom.clone(), glass: p.glass, corner: p.corner } }
    pub fn apply(&self, p: &mut crate::model::Prefs) { p.theme_id = self.theme_id.clone(); p.custom = self.custom.clone(); p.glass = self.glass; p.corner = self.corner; }
}
impl DeviceSettings { pub fn env(&self) -> &'static str { if self.mode == "combined" { "combined" } else { "windows" } } }

pub struct Store { pub dir: PathBuf }

impl Store {
    pub fn new() -> Self {
        // Separate folder name off Windows so a dev build never touches the Mac app's files.
        let name = if cfg!(windows) { "Planner" } else { "Planner-Rust" };
        let dir = dirs::data_dir().unwrap_or_else(|| PathBuf::from(".")).join(name);
        let _ = fs::create_dir_all(&dir);
        Self { dir }
    }
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn at(dir: PathBuf) -> Self { let _ = fs::create_dir_all(&dir); Self { dir } }

    fn data_path(&self, env: &str) -> PathBuf { self.dir.join(format!("planner-{env}.json")) }
    fn device_path(&self) -> PathBuf { self.dir.join("device.json") }

    pub fn load_device(&self) -> DeviceSettings {
        match fs::read_to_string(self.device_path()).ok().and_then(|t| serde_json::from_str(&t).ok()) {
            Some(d) => d,
            None => { let d = DeviceSettings::default(); self.save_device(&d); d }
        }
    }
    pub fn save_device(&self, d: &DeviceSettings) { let _ = write_atomic(&self.device_path(), &serde_json::to_string(d).unwrap_or_default()); }

    pub fn load(&self, env: &str) -> Option<PlannerData> {
        fs::read_to_string(self.data_path(env)).ok().and_then(|t| PlannerData::load(&t).ok())
    }
    pub fn save(&self, d: &PlannerData, env: &str) -> std::io::Result<()> {
        let p = self.data_path(env);
        if p.exists() { let _ = fs::copy(&p, p.with_extension("json.bak")); } // one rolling backup
        write_atomic(&p, &d.encode())
    }
}

fn write_atomic(p: &PathBuf, text: &str) -> std::io::Result<()> {
    let tmp = p.with_extension("tmp");
    fs::write(&tmp, text)?;
    fs::rename(&tmp, p)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn roundtrip_and_device_defaults() {
        let dir = std::env::temp_dir().join(format!("planner-test-{}", new_id()));
        let s = Store::at(dir.clone());
        assert_eq!(s.load_device().env(), "windows");
        assert!(s.load("windows").is_none());
        let d = crate::model::seed();
        s.save(&d, "windows").unwrap();
        assert_eq!(s.load("windows").unwrap(), d);
        let _ = fs::remove_dir_all(dir);
    }
}
