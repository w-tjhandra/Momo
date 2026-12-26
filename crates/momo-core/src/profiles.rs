use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProfileEntry {
    pub id: String,
    pub name: String,
    pub config: serde_json::Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProfilesStore {
    pub active_id: String,
    pub profiles: Vec<ProfileEntry>,
}

impl Default for ProfilesStore {
    fn default() -> Self {
        Self {
            active_id: "default".into(),
            profiles: vec![
                ProfileEntry {
                    id: "default".into(),
                    name: "Default".into(),
                    config: serde_json::json!({
                        "displayMode": "icons",
                        "updateInterval": 2000,
                        "cpuEnabled": true,
                        "ramEnabled": true,
                        "tempEnabled": true,
                        "gpuEnabled": true,
                        "batEnabled": true,
                        "netEnabled": true,
                        "diskEnabled": true
                    }),
                },
                ProfileEntry {
                    id: "minimal".into(),
                    name: "Minimal".into(),
                    config: serde_json::json!({
                        "displayMode": "icons",
                        "updateInterval": 3000,
                        "cpuEnabled": true,
                        "ramEnabled": true,
                        "tempEnabled": true,
                        "gpuEnabled": false,
                        "batEnabled": true,
                        "netEnabled": false,
                        "diskEnabled": false
                    }),
                },
                ProfileEntry {
                    id: "gaming".into(),
                    name: "Gaming".into(),
                    config: serde_json::json!({
                        "displayMode": "both",
                        "updateInterval": 1000,
                        "cpuEnabled": true,
                        "ramEnabled": true,
                        "tempEnabled": true,
                        "gpuEnabled": true,
                        "batEnabled": false,
                        "netEnabled": true,
                        "diskEnabled": true,
                        "enableThresholdColors": true
                    }),
                },
                ProfileEntry {
                    id: "battery".into(),
                    name: "Battery Saver".into(),
                    config: serde_json::json!({
                        "displayMode": "icons",
                        "updateInterval": 5000,
                        "cpuEnabled": true,
                        "ramEnabled": false,
                        "tempEnabled": false,
                        "gpuEnabled": false,
                        "batEnabled": true,
                        "netEnabled": false,
                        "diskEnabled": false
                    }),
                },
            ],
        }
    }
}

pub fn profiles_path() -> PathBuf {
    if let Ok(xdg) = std::env::var("XDG_CONFIG_HOME") {
        if !xdg.is_empty() {
            return PathBuf::from(xdg).join("momo").join("profiles.json");
        }
    }
    let home = std::env::var("HOME").unwrap_or_else(|_| "/tmp".into());
    PathBuf::from(home)
        .join(".config")
        .join("momo")
        .join("profiles.json")
}

pub fn load_profiles() -> ProfilesStore {
    let path = profiles_path();
    if let Ok(raw) = fs::read_to_string(&path) {
        if let Ok(store) = serde_json::from_str::<ProfilesStore>(&raw) {
            if !store.profiles.is_empty() {
                return store;
            }
        }
    }
    ProfilesStore::default()
}

pub fn load_profiles_json() -> String {
    serde_json::to_string(&load_profiles()).unwrap_or_else(|_| "{}".into())
}

pub fn save_profiles_json(json: &str) -> bool {
    if serde_json::from_str::<ProfilesStore>(json).is_err() {
        return false;
    }
    let path = profiles_path();
    if let Some(parent) = path.parent() {
        if fs::create_dir_all(parent).is_err() {
            return false;
        }
    }
    fs::write(&path, json).is_ok()
}
