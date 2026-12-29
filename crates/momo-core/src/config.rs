use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Visibility {
    Both,
    Panel,
    Popup,
    Disabled,
}

impl Default for Visibility {
    fn default() -> Self {
        Visibility::Both
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MemoryUnit {
    GiB,
    GB,
}

impl Default for MemoryUnit {
    fn default() -> Self {
        MemoryUnit::GiB
    }
}

impl MemoryUnit {
    pub fn divisor(self) -> f64 {
        match self {
            MemoryUnit::GiB => 1024.0 * 1024.0 * 1024.0,
            MemoryUnit::GB => 1000.0 * 1000.0 * 1000.0,
        }
    }

    pub fn suffix(self) -> &'static str {
        match self {
            MemoryUnit::GiB => "GiB",
            MemoryUnit::GB => "GB",
        }
    }

    pub fn short_suffix(self) -> &'static str {
        match self {
            MemoryUnit::GiB => "G",
            MemoryUnit::GB => "G",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct GroupConfig {
    pub enabled: bool,
    pub visibility: Visibility,
    pub sub_metrics: Vec<String>,
    pub label: String,
    pub icon: String,
}

impl Default for GroupConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            visibility: Visibility::Both,
            sub_metrics: Vec::new(),
            label: String::new(),
            icon: String::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Thresholds {
    pub cpu_warn: f64,
    pub cpu_crit: f64,
    pub temp_warn: f64,
    pub temp_crit: f64,
    pub system_warn: f64,
    pub system_crit: f64,
    pub ram_warn: f64,
    pub ram_crit: f64,
    pub swap_warn: f64,
    pub swap_crit: f64,
    pub ram_temp_warn: f64,
    pub ram_temp_crit: f64,
    pub gpu_warn: f64,
    pub gpu_crit: f64,
    pub gpu_temp_warn: f64,
    pub gpu_temp_crit: f64,
    pub bat_low_warn: f64,
    pub bat_low_crit: f64,
    pub disk_warn: f64,
    pub disk_crit: f64,
    pub disk_temp_warn: f64,
    pub disk_temp_crit: f64,
}

impl Default for Thresholds {
    fn default() -> Self {
        Self {
            cpu_warn: 70.0,
            cpu_crit: 90.0,
            temp_warn: 60.0,
            temp_crit: 85.0,
            system_warn: 60.0,
            system_crit: 85.0,
            ram_warn: 70.0,
            ram_crit: 90.0,
            swap_warn: 70.0,
            swap_crit: 90.0,
            ram_temp_warn: 60.0,
            ram_temp_crit: 85.0,
            gpu_warn: 70.0,
            gpu_crit: 90.0,
            gpu_temp_warn: 65.0,
            gpu_temp_crit: 85.0,
            bat_low_warn: 25.0,
            bat_low_crit: 15.0,
            disk_warn: 80.0,
            disk_crit: 95.0,
            disk_temp_warn: 50.0,
            disk_temp_crit: 65.0,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum UiMode {
    #[default]
    #[serde(rename = "island")]
    DynamicIsland,
    #[serde(rename = "floating")]
    Floating,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase", from = "String")]
pub enum Persona {
    #[default]
    Cute,
    Cool,
    Minimal,
}

impl From<String> for Persona {
    fn from(name: String) -> Self {
        match name.as_str() {
            "cool" => Self::Cool,
            "minimal" => Self::Minimal,
            _ => Self::Cute,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SmartMode {
    Auto,
    Work,
    Gaming,
    Presentation,
    Battery,
    #[default]
    #[serde(other)]
    Off,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum HideBehavior {
    Always,
    Avoid,
    #[default]
    #[serde(other)]
    Auto,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PeekStyle {
    Bar,
    #[default]
    #[serde(other)]
    Eyes,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FullscreenBehavior {
    Hidden,
    Peek,
    Visible,
}

fn deserialize_fullscreen_behavior<'de, D>(
    deserializer: D,
) -> Result<Option<FullscreenBehavior>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    use serde::de::value::StringDeserializer;

    let name = Option::<String>::deserialize(deserializer)?;
    Ok(name.and_then(|s| {
        let value = StringDeserializer::<D::Error>::new(s);
        FullscreenBehavior::deserialize(value).ok()
    }))
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct EngineConfig {
    pub update_interval_ms: u64,
    pub battery_saver: bool,
    pub smart_mode: SmartMode,
    pub memory_unit: MemoryUnit,
    pub merge_family_metrics: bool,
    pub metric_order: Vec<String>,
    pub pinned_metrics: Vec<String>,
    pub groups: HashMap<String, GroupConfig>,
    pub gpu_labels: HashMap<String, String>,
    pub primary_temp_sensor: String,
    pub enable_threshold_colors: bool,
    pub warning_color: String,
    pub critical_color: String,
    pub thresholds: Thresholds,
    pub allow_wake_suspended_gpu: bool,
    pub ui_mode: UiMode,
    pub show_mascot: bool,
    pub persona: Persona,
    pub hover_to_expand: bool,
    pub show_clock: bool,
    pub compact_music: bool,
    pub always_on_top: bool,
    pub widget_mode: bool,
    pub show_notifications: bool,
    pub show_lyrics: bool,
    pub lyrics_offset_ms: i32,
    pub speech_bubbles: bool,
    pub sleep_after_secs: u32,
    pub hide_behavior: HideBehavior,
    pub hide_delay_secs: u32,
    pub reveal_on_hover: bool,
    pub peek_style: PeekStyle,
    pub alt_bypass: bool,
    pub auto_hide_fullscreen: bool,
    /// None keeps the legacy `auto_hide_fullscreen` preference in effect.
    #[serde(deserialize_with = "deserialize_fullscreen_behavior")]
    pub fullscreen_behavior: Option<FullscreenBehavior>,
}

impl Default for EngineConfig {
    fn default() -> Self {
        let mut groups = HashMap::new();
        groups.insert(
            "cpu".into(),
            GroupConfig {
                enabled: true,
                visibility: Visibility::Both,
                sub_metrics: vec!["usage".into(), "freq".into(), "temp".into()],
                label: "CPU".into(),
                icon: "cpu-symbolic".into(),
            },
        );
        groups.insert(
            "ram".into(),
            GroupConfig {
                enabled: true,
                visibility: Visibility::Both,
                sub_metrics: vec!["percentage".into()],
                label: "RAM".into(),
                icon: "memory-symbolic".into(),
            },
        );
        groups.insert(
            "swap".into(),
            GroupConfig {
                enabled: false,
                visibility: Visibility::Popup,
                sub_metrics: vec!["percent".into(), "used".into()],
                label: "SWAP".into(),
                icon: "memory-symbolic".into(),
            },
        );
        groups.insert(
            "temp".into(),
            GroupConfig {
                enabled: true,
                visibility: Visibility::Both,
                sub_metrics: vec!["system".into()],
                label: "TEMP".into(),
                icon: "temperature-symbolic".into(),
            },
        );
        groups.insert(
            "gpu".into(),
            GroupConfig {
                enabled: true,
                visibility: Visibility::Both,
                sub_metrics: vec!["usage".into(), "vram".into(), "temp".into()],
                label: "GPU".into(),
                icon: "gpu-symbolic".into(),
            },
        );
        groups.insert(
            "bat".into(),
            GroupConfig {
                enabled: true,
                visibility: Visibility::Both,
                sub_metrics: vec!["percentage".into(), "power".into()],
                label: "BAT".into(),
                icon: "battery-symbolic".into(),
            },
        );
        groups.insert(
            "net".into(),
            GroupConfig {
                enabled: true,
                visibility: Visibility::Both,
                sub_metrics: vec!["down".into(), "up".into()],
                label: "NET".into(),
                icon: "network-symbolic".into(),
            },
        );
        groups.insert(
            "disk".into(),
            GroupConfig {
                enabled: true,
                visibility: Visibility::Both,
                sub_metrics: vec!["read".into(), "write".into()],
                label: "DSK".into(),
                icon: "storage-symbolic".into(),
            },
        );
        groups.insert(
            "fan".into(),
            GroupConfig {
                enabled: true,
                visibility: Visibility::Popup,
                sub_metrics: vec!["speed".into()],
                label: "FAN".into(),
                icon: "fan-symbolic".into(),
            },
        );
        groups.insert(
            "uptime".into(),
            GroupConfig {
                enabled: true,
                visibility: Visibility::Popup,
                sub_metrics: vec!["uptime".into()],
                label: "UPTIME".into(),
                icon: "system-symbolic".into(),
            },
        );

        Self {
            update_interval_ms: 2000,
            battery_saver: false,
            smart_mode: SmartMode::default(),
            memory_unit: MemoryUnit::GiB,
            merge_family_metrics: true,
            metric_order: vec![
                "cpu".into(),
                "ram".into(),
                "swap".into(),
                "temp".into(),
                "gpu".into(),
                "bat".into(),
                "net".into(),
                "disk".into(),
                "fan".into(),
                "uptime".into(),
            ],
            pinned_metrics: Vec::new(),
            groups,
            gpu_labels: HashMap::new(),
            primary_temp_sensor: String::new(),
            enable_threshold_colors: false,
            warning_color: "#e5a50a".into(),
            critical_color: "#da4453".into(),
            thresholds: Thresholds::default(),
            allow_wake_suspended_gpu: false,
            ui_mode: UiMode::DynamicIsland,
            show_mascot: true,
            persona: Persona::default(),
            hover_to_expand: false,
            show_clock: true,
            compact_music: true,
            always_on_top: true,
            widget_mode: true,
            show_notifications: false,
            show_lyrics: true,
            lyrics_offset_ms: 0,
            speech_bubbles: true,
            sleep_after_secs: 90,
            hide_behavior: HideBehavior::default(),
            hide_delay_secs: 3,
            reveal_on_hover: true,
            peek_style: PeekStyle::default(),
            alt_bypass: true,
            auto_hide_fullscreen: true,
            fullscreen_behavior: None,
        }
    }
}

impl EngineConfig {
    pub fn clamped_interval_ms(&self) -> u64 {
        self.update_interval_ms.clamp(500, 10_000)
    }

    pub fn group(&self, id: &str) -> Option<&GroupConfig> {
        self.groups.get(id)
    }

    pub fn is_pinned_prefix(&self, group_id: &str) -> bool {
        let prefix = format!("{}.", group_id);
        self.pinned_metrics.iter().any(|p| p.starts_with(&prefix))
    }

    pub fn is_metric_pinned(&self, metric_id: &str) -> bool {
        self.pinned_metrics.iter().any(|p| p == metric_id)
    }

    pub fn should_show_in_panel(&self, group_id: &str) -> bool {
        if let Some(g) = self.groups.get(group_id) {
            if !g.enabled {
                return false;
            }
            matches!(g.visibility, Visibility::Both | Visibility::Panel)
        } else {
            false
        }
    }

    pub fn should_show_in_popup(&self, group_id: &str) -> bool {
        if let Some(g) = self.groups.get(group_id) {
            if !g.enabled {
                return false;
            }
            matches!(g.visibility, Visibility::Both | Visibility::Popup)
        } else {
            false
        }
    }

    /// True on-demand gating: if a sensor group is disabled, or popup-only while
    /// the popup is closed (and none of its sub-metrics are explicitly pinned),
    /// we perform zero syscalls for it.
    pub fn should_poll_group(&self, group_id: &str, popup_open: bool) -> bool {
        let Some(g) = self.groups.get(group_id) else {
            return false;
        };
        if !g.enabled || g.visibility == Visibility::Disabled {
            return false;
        }
        if self.is_pinned_prefix(group_id) {
            return true;
        }
        match g.visibility {
            Visibility::Both | Visibility::Panel => true,
            Visibility::Popup => popup_open,
            Visibility::Disabled => false,
        }
    }

    pub fn is_sub_enabled(&self, group_id: &str, sub: &str) -> bool {
        self.groups
            .get(group_id)
            .map(|g| g.sub_metrics.iter().any(|s| s == sub))
            .unwrap_or(false)
    }

    pub fn threshold_color_high(&self, value: f64, warn: f64, crit: f64) -> String {
        if !self.enable_threshold_colors {
            return String::new();
        }
        if value >= crit {
            self.critical_color.clone()
        } else if value >= warn {
            self.warning_color.clone()
        } else {
            String::new()
        }
    }

    pub fn threshold_color_low(&self, value: f64, warn: f64, crit: f64) -> String {
        if !self.enable_threshold_colors {
            return String::new();
        }
        if value <= crit {
            self.critical_color.clone()
        } else if value <= warn {
            self.warning_color.clone()
        } else {
            String::new()
        }
    }
}

/// Returns the platform-appropriate configuration directory for Momo.
/// - Windows: `%APPDATA%\Momo`
/// - Linux/Unix: `$XDG_CONFIG_HOME/momo` or `~/.config/momo`
pub fn config_dir() -> PathBuf {
    #[cfg(target_os = "windows")]
    {
        if let Ok(appdata) = std::env::var("APPDATA") {
            if !appdata.is_empty() {
                return PathBuf::from(appdata).join("Momo");
            }
        }
        if let Ok(profile) = std::env::var("USERPROFILE") {
            if !profile.is_empty() {
                return PathBuf::from(profile)
                    .join("AppData")
                    .join("Roaming")
                    .join("Momo");
            }
        }
        return PathBuf::from(".");
    }

    #[cfg(not(target_os = "windows"))]
    {
        if let Ok(xdg) = std::env::var("XDG_CONFIG_HOME") {
            if !xdg.is_empty() {
                return PathBuf::from(xdg).join("momo");
            }
        }
        if let Ok(home) = std::env::var("HOME") {
            if !home.is_empty() {
                return PathBuf::from(home).join(".config").join("momo");
            }
        }
        PathBuf::from("/tmp/momo")
    }
}

pub fn config_path() -> PathBuf {
    config_dir().join("config.json")
}

pub fn load_config_from(path: &std::path::Path) -> EngineConfig {
    fs::read_to_string(path)
        .ok()
        .and_then(|raw| serde_json::from_str::<EngineConfig>(&raw).ok())
        .unwrap_or_default()
}

pub fn load_config() -> EngineConfig {
    load_config_from(&config_path())
}

// Never truncate a previous backup or follow a pre-existing temporary symlink.
fn write_sibling(path: &std::path::Path, suffix: &str, data: &[u8]) -> std::io::Result<PathBuf> {
    use std::io::{ErrorKind, Write};
    for index in 0..1000 {
        let mut name = path.as_os_str().to_owned();
        name.push(suffix);
        if index != 0 {
            name.push(format!(".{index}"));
        }
        let target = PathBuf::from(name);
        let mut options = fs::OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut file = match options.open(&target) {
            Err(e) if e.kind() == ErrorKind::AlreadyExists => continue,
            result => result?,
        };
        if let Err(e) = file.write_all(data).and_then(|_| file.sync_all()) {
            drop(file);
            let _ = fs::remove_file(target);
            return Err(e);
        }
        return Ok(target);
    }
    Err(ErrorKind::AlreadyExists.into())
}

pub fn save_config_to(path: &std::path::Path, cfg: &EngineConfig) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("create config dir failed: {}", e))?;
    }
    let json =
        serde_json::to_string_pretty(cfg).map_err(|e| format!("serialize config failed: {}", e))?;

    // Loads stay read-only. Preserve even non-UTF8 bytes before replacing bad data.
    match fs::read(path) {
        Ok(bytes) if serde_json::from_slice::<EngineConfig>(&bytes).is_err() => {
            write_sibling(path, ".corrupt", &bytes)
                .map_err(|e| format!("backup corrupt config failed: {e}"))?;
        }
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
            return Err(format!("read existing config failed: {e}"));
        }
        _ => {}
    }
    let tmp_path = write_sibling(path, ".tmp", json.as_bytes())
        .map_err(|e| format!("stage config failed: {e}"))?;
    fs::rename(&tmp_path, path).map_err(|e| {
        let _ = fs::remove_file(&tmp_path);
        format!("replace config failed: {e}")
    })
}

pub fn save_config(cfg: &EngineConfig) -> Result<(), String> {
    save_config_to(&config_path(), cfg)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hide_settings_roundtrip_lowercase() {
        for (hide, peek, fullscreen) in [
            ("always", "eyes", "hidden"),
            ("auto", "bar", "peek"),
            ("avoid", "eyes", "visible"),
        ] {
            let input = serde_json::json!({
                "hide_behavior": hide, "hide_delay_secs": 7, "reveal_on_hover": false,
                "peek_style": peek, "alt_bypass": false, "fullscreen_behavior": fullscreen,
                "auto_hide_fullscreen": false
            });
            let cfg: EngineConfig = serde_json::from_value(input.clone()).unwrap();
            let saved = serde_json::to_value(cfg).unwrap();
            for (key, value) in input.as_object().unwrap() {
                assert_eq!(&saved[key], value, "{key}");
            }
        }
    }

    #[test]
    fn hide_defaults_preserve_legacy_fullscreen_for_missing_or_unknown_modes() {
        for raw in [
            r#"{"auto_hide_fullscreen":false}"#,
            r#"{"auto_hide_fullscreen":false,"fullscreen_behavior":"future"}"#,
            r#"{"auto_hide_fullscreen":false,"hide_behavior":"future","peek_style":"future"}"#,
        ] {
            let cfg: EngineConfig = serde_json::from_str(raw).unwrap();
            assert_eq!(cfg.hide_behavior, HideBehavior::Auto);
            assert_eq!(cfg.hide_delay_secs, 3);
            assert!(cfg.reveal_on_hover);
            assert_eq!(cfg.peek_style, PeekStyle::Eyes);
            assert!(cfg.alt_bypass);
            assert_eq!(cfg.fullscreen_behavior, None);
            assert!(!cfg.auto_hide_fullscreen);
            let saved = serde_json::to_string(&cfg).unwrap();
            let loaded: EngineConfig = serde_json::from_str(&saved).unwrap();
            assert_eq!(loaded.fullscreen_behavior, None);
            assert!(!loaded.auto_hide_fullscreen);
        }
    }

    #[test]
    fn smart_mode_roundtrips_lowercase() {
        for name in ["off", "auto", "work", "gaming", "presentation", "battery"] {
            let cfg: EngineConfig =
                serde_json::from_value(serde_json::json!({"smart_mode": name})).unwrap();
            assert_eq!(serde_json::to_value(cfg).unwrap()["smart_mode"], name);
        }
    }

    #[test]
    fn smart_mode_defaults_off_for_legacy_and_unknown_values() {
        for raw in [
            r#"{"update_interval_ms":750}"#,
            r#"{"smart_mode":"future","update_interval_ms":750}"#,
        ] {
            let cfg: EngineConfig = serde_json::from_str(raw).unwrap();
            assert_eq!(cfg.update_interval_ms, 750);
            assert_eq!(serde_json::to_value(cfg).unwrap()["smart_mode"], "off");
        }
    }

    #[test]
    fn unknown_persona_preserves_other_settings() {
        let cfg: EngineConfig = serde_json::from_str(
            r#"{"persona":"future","show_mascot":false,"update_interval_ms":750}"#,
        )
        .unwrap();
        assert_eq!(cfg.persona, crate::Persona::Cute);
        assert!(!cfg.show_mascot);
        assert_eq!(cfg.update_interval_ms, 750);
    }

    #[test]
    fn persona_roundtrips_with_mascot_hidden() {
        for name in ["cute", "cool", "minimal"] {
            let cfg: EngineConfig = serde_json::from_value(serde_json::json!({
                "persona": name, "show_mascot": false
            }))
            .unwrap();
            assert!(!cfg.show_mascot);
            assert_eq!(serde_json::to_value(cfg).unwrap()["persona"], name);
        }
    }

    #[test]
    fn phase9_recovery_keeps_original_bytes_and_existing_backups() {
        let dir = std::env::temp_dir().join(format!("momo-recovery-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let path = dir.join("config.json");
        let backup = dir.join("config.json.corrupt");
        fs::write(&backup, b"older").unwrap();
        fs::write(&path, b"{\xff").unwrap();
        let defaults = load_config_from(&path);
        assert_eq!(fs::read(&path).unwrap(), b"{\xff");
        save_config_to(&path, &defaults).unwrap();
        assert_eq!(fs::read(backup).unwrap(), b"older");
        assert_eq!(
            fs::read(dir.join("config.json.corrupt.1")).unwrap(),
            b"{\xff"
        );
        serde_json::from_slice::<EngineConfig>(&fs::read(path).unwrap()).unwrap();
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn phase9_saver_roundtrips_without_changing_polling() {
        let cfg: EngineConfig =
            serde_json::from_str(r#"{"battery_saver":true,"update_interval_ms":750}"#).unwrap();
        assert_eq!(cfg.clamped_interval_ms(), 750);
        assert_eq!(serde_json::to_value(cfg).unwrap()["battery_saver"], true);
    }

    #[test]
    fn test_on_demand_gating() {
        let cfg = EngineConfig::default();
        assert!(!cfg.should_poll_group("fan", false));
        assert!(cfg.should_poll_group("fan", true));
        assert!(!cfg.should_poll_group("swap", false));
        assert!(!cfg.should_poll_group("swap", true));
        assert!(cfg.should_poll_group("cpu", false));
    }

    #[test]
    fn test_pinned_forces_poll() {
        let mut cfg = EngineConfig::default();
        cfg.pinned_metrics.push("fan.fan1".into());
        assert!(cfg.should_poll_group("fan", false));
    }

    #[test]
    fn test_threshold_colors() {
        let mut cfg = EngineConfig::default();
        assert_eq!(cfg.threshold_color_high(95.0, 70.0, 90.0), "");
        cfg.enable_threshold_colors = true;
        assert_eq!(cfg.threshold_color_high(50.0, 70.0, 90.0), "");
        assert_eq!(cfg.threshold_color_high(75.0, 70.0, 90.0), "#e5a50a");
        assert_eq!(cfg.threshold_color_high(92.0, 70.0, 90.0), "#da4453");
        assert_eq!(cfg.threshold_color_low(10.0, 25.0, 15.0), "#da4453");
        assert_eq!(cfg.threshold_color_low(20.0, 25.0, 15.0), "#e5a50a");
        assert_eq!(cfg.threshold_color_low(60.0, 25.0, 15.0), "");
    }

    #[test]
    fn test_config_save_load_roundtrip() {
        let dir = std::env::temp_dir().join(format!("momo_cfg_test_{}", std::process::id()));
        let path = dir.join("config.json");
        let mut cfg = EngineConfig::default();
        cfg.update_interval_ms = 1234;
        cfg.enable_threshold_colors = true;
        cfg.memory_unit = MemoryUnit::GB;
        cfg.groups.get_mut("gpu").unwrap().enabled = false;

        save_config_to(&path, &cfg).expect("save_config_to failed");
        let loaded = load_config_from(&path);
        assert_eq!(loaded.update_interval_ms, 1234);
        assert!(loaded.enable_threshold_colors);
        assert_eq!(loaded.memory_unit, MemoryUnit::GB);
        assert!(!loaded.groups["gpu"].enabled);

        let _ = fs::remove_dir_all(&dir);
    }
}
#[test]
fn legacy_config_gets_island_defaults() {
    let c: EngineConfig =
        serde_json::from_str(r#"{"windows_taskbar_embed":true,"update_interval_ms":1234}"#)
            .unwrap();
    let j = serde_json::to_value(&c).unwrap();
    assert_eq!(j["ui_mode"], "island");
    assert_eq!(j["persona"], "cute");
    assert_eq!(j["show_mascot"], true);
    assert_eq!(j["show_clock"], true);
    assert_eq!(j["compact_music"], true);
    assert_eq!(j["always_on_top"], true);
    assert_eq!(j["widget_mode"], true);
    assert_eq!(j["show_notifications"], false);
    assert_eq!(j["show_lyrics"], true);
    assert_eq!(j["lyrics_offset_ms"], 0);
    assert_eq!(j["speech_bubbles"], true);
    assert_eq!(j["sleep_after_secs"], 90);
    assert_eq!(j["hover_to_expand"], false);
    assert_eq!(j["auto_hide_fullscreen"], true);
    assert_eq!(c.update_interval_ms, 1234);
}
