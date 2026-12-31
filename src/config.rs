use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    pub show_cpu: bool,
    #[serde(default = "default_true")]
    pub show_gpu: bool,
    pub show_ram: bool,
    pub show_disk: bool,
    pub show_network: bool,
    #[serde(default = "default_true")]
    pub show_battery: bool,
    #[serde(default = "default_true")]
    pub show_clock: bool,
    #[serde(default)]
    pub light_mode: bool,
    pub refresh_ms: u64,
    pub bar_x: Option<f32>,
    pub bar_y: Option<f32>,
    pub always_on_top: bool,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            show_cpu: true,
            show_gpu: true,
            show_ram: true,
            show_disk: true,
            show_network: true,
            show_battery: true,
            show_clock: true,
            light_mode: false,
            refresh_ms: 1000,
            bar_x: None,
            bar_y: None,
            always_on_top: true,
        }
    }
}

impl AppConfig {
    fn path() -> Option<PathBuf> {
        let base = std::env::var_os("APPDATA").or_else(|| std::env::var_os("HOME"))?;
        Some(PathBuf::from(base).join("winstats").join("config.json"))
    }

    pub fn load() -> Self {
        let Some(path) = Self::path() else {
            return Self::default();
        };
        let Ok(raw) = fs::read_to_string(path) else {
            return Self::default();
        };
        serde_json::from_str(&raw).unwrap_or_default()
    }

    pub fn save(&self) {
        let Some(path) = Self::path() else {
            return;
        };
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        if let Ok(json) = serde_json::to_string_pretty(self) {
            let _ = fs::write(path, json);
        }
    }
}
