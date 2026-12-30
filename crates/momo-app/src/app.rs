use crate::animation::{blend, smooth, Motion};
use crate::smart;
use crate::theme::{self, Action};
use crate::tray::{spawn_tray, TrayCommand, TrayHandle};
use crate::{
    mascot::{self, Charge, History, Mood},
    platform,
};
use eframe::egui::{
    self, Color32, CornerRadius, Margin, Pos2, RichText, Stroke, Vec2, ViewportCommand,
};
use momo_core::config::{FullscreenBehavior as Full, HideBehavior, PeekStyle, SmartMode};
use momo_core::profiles::{self, ProfileEntry, ProfilesStore};
use momo_core::{config::UiMode, Persona, RawSnapshot};
use momo_core::{
    launch_system_monitor, save_config, CompactItem, EngineConfig, MemoryUnit, MomoEngine,
    PopupGroup, Visibility,
};
use std::collections::HashSet;
use std::sync::atomic::{AtomicIsize, Ordering};
use std::sync::Arc;
use std::{sync::atomic::AtomicBool, time::Duration};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ViewMode {
    Compact,
    Popup,
    Settings,
}

fn update_media<T>(media: &mut Option<T>, visible: bool, wanted: bool, start: impl FnOnce() -> T) {
    if visible && wanted {
        media.get_or_insert_with(start);
    } else {
        *media = None;
    }
}

fn banner_eligible(view: ViewMode, covered: bool, charge: &Charge, now: f64) -> bool {
    view == ViewMode::Compact && (covered || !charge.active(now))
}

#[test]
fn charging_pop_preserves_fullscreen_banners() {
    let mut charge = Charge::default();
    charge.update(false, 0.0);
    assert!(charge.update(true, 1.0));
    assert!(!banner_eligible(ViewMode::Compact, false, &charge, 2.0));
    assert!(banner_eligible(ViewMode::Compact, true, &charge, 2.0));
    assert!(banner_eligible(ViewMode::Compact, false, &charge, 3.5));
    assert!(!banner_eligible(ViewMode::Popup, false, &charge, 3.5));
}

#[test]
fn phase9_hide_disconnects_media_until_restore() {
    let (tx, rx) = std::sync::mpsc::channel::<()>();
    let mut worker = Some(tx);
    update_media(&mut worker, true, true, || panic!("duplicate worker"));
    update_media(&mut worker, false, true, || panic!("hidden worker"));
    assert_eq!(
        rx.try_recv(),
        Err(std::sync::mpsc::TryRecvError::Disconnected)
    );
    update_media(&mut worker, true, true, || std::sync::mpsc::channel().0);
    assert!(worker.is_some());
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SettingsTab {
    Visibility,
    General,
    System,
    Metrics,
    Thresholds,
    Profiles,
    Style,
}

fn card(ui: &mut egui::Ui, title: &str, color: Color32, body: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::NONE
        .fill(theme::SURFACE)
        .corner_radius(16)
        .inner_margin(Margin::symmetric(14, 10))
        .show(ui, |ui| {
            ui.set_width(ui.available_width().max(1.));
            ui.spacing_mut().item_spacing.y = 4.;
            if !title.is_empty() {
                ui.label(RichText::new(title).font(theme::heading(13.)).color(color));
                ui.add_space(1.);
            }
            body(ui);
        });
}
fn toggle(ui: &mut egui::Ui, value: &mut bool, text: &str) -> bool {
    let (r, res) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), 24.), egui::Sense::click());
    if res.clicked() {
        *value = !*value;
    }
    res.widget_info(|| {
        egui::WidgetInfo::selected(egui::WidgetType::Checkbox, ui.is_enabled(), *value, text)
    });
    let t = ui.ctx().animate_bool_with_time(res.id, *value, 0.16);
    let track =
        egui::Rect::from_center_size(r.right_center() - Vec2::new(18., 0.), Vec2::new(36., 20.));
    let p = ui.painter();
    if res.hovered() || res.has_focus() {
        p.rect_filled(
            r.expand2(Vec2::new(5., 1.)),
            7.,
            Color32::from_white_alpha(13),
        );
    }
    p.text(
        r.left_center(),
        egui::Align2::LEFT_CENTER,
        text,
        egui::FontId::proportional(14.),
        theme::TEXT,
    );
    p.rect_filled(
        track,
        10.,
        Color32::from_rgb(65, 65, 81).lerp_to_gamma(theme::PINK, t),
    );
    p.circle_filled(
        track.center() + Vec2::new((t - 0.5) * 16., 0.),
        7.,
        theme::TEXT.lerp_to_gamma(theme::BG, t),
    );
    res.on_hover_cursor(egui::CursorIcon::PointingHand)
        .clicked()
}

const GROUP_META: &[(&str, &str, &[&str])] = &[
    (
        "cpu",
        "CPU",
        &["usage", "freq", "temp", "load1", "load5", "load15", "core"],
    ),
    ("ram", "RAM", &["percentage", "used", "temp"]),
    ("swap", "Swap", &["percent", "used"]),
    ("temp", "System Temp", &["system", "coolant"]),
    ("gpu", "GPU", &["usage", "vram", "temp", "freq", "power"]),
    ("bat", "Battery", &["percentage", "power", "health"]),
    (
        "net",
        "Network",
        &["down", "up", "totalDown", "totalUp", "signal", "ip"],
    ),
    ("disk", "Disk", &["read", "write", "usage", "space", "temp"]),
    ("fan", "Fan", &["speed"]),
    ("uptime", "Uptime", &["uptime"]),
];

fn parse_hex_color(s: &str, fallback: Color32) -> Color32 {
    let trimmed = s.trim().trim_start_matches('#');
    if trimmed.len() == 6 && trimmed.is_ascii() {
        if let (Ok(r), Ok(g), Ok(b)) = (
            u8::from_str_radix(&trimmed[0..2], 16),
            u8::from_str_radix(&trimmed[2..4], 16),
            u8::from_str_radix(&trimmed[4..6], 16),
        ) {
            return Color32::from_rgb(r, g, b);
        }
    }
    fallback
}

fn vis_label(v: Visibility) -> &'static str {
    match v {
        Visibility::Both => "Bar + Popup",
        Visibility::Panel => "Bar only",
        Visibility::Popup => "Popup only",
        Visibility::Disabled => "Disabled",
    }
}

pub struct MomoApp {
    engine: Arc<MomoEngine>,
    config: EngineConfig,
    profiles: ProfilesStore,
    tray: TrayHandle,
    #[cfg(windows)]
    hwnd: isize,
    #[cfg(target_os = "linux")]
    plasma: platform::plasma::Active,
    next_cover: f64,
    covered: bool,
    suppressed: bool,
    visibility: crate::visibility::Visibility,
    edge_reveal: bool,
    bypass: bool,
    #[cfg(target_os = "linux")]
    banner_layer: bool,
    confirm_quit: bool,
    dirty: Arc<AtomicBool>,
    raw: RawSnapshot,
    history: History,
    insight: crate::insight::Insight,
    charge: Charge,
    pinned: bool,
    hover_since: Option<f64>,
    hover_open: bool,
    hover_blocked: bool,
    focused: bool,
    screen: Option<egui::Rect>,
    next_screen: f64,
    scale: f32,
    position: Option<Pos2>,
    face_mood: Mood,
    title: theme::Title,
    companion: crate::companion::Companion,
    idle: crate::idle::Idle,
    motion: Motion,
    previous_frame: Option<f64>,
    last_card: ViewMode,
    prior: [Option<f64>; 4],
    sample_at: f64,
    previous_second: u64,
    mix: f32,
    last_values: Vec<(String, String, Color32)>,
    clock: String,
    clock_tick: u64,
    hide_after_init: bool,
    frames_rendered: u32,
    needs_onscreen_pos: bool,
    view: ViewMode,
    settings_tab: SettingsTab,
    settings_height: f32,
    visible: bool,
    feed: Option<crate::notices::Feed>,
    banner: crate::notices::Banner,
    #[cfg(target_os = "linux")]
    above_watch: Option<platform::AboveWatch>,
    level_pending: bool,
    expanded_groups: HashSet<String>,
    compact_items: Vec<CompactItem>,
    popup_groups: Vec<PopupGroup>,
    new_profile_name: String,
    music_since: Option<f64>,
    beat: crate::animation::Spring,
    music_pill: bool,
    media: Option<crate::media::Media>,
    timer: crate::focus::Focus,
    alarm_until: f64,
    page_index: usize,
    page_position: f32,
    page_tick: f64,
    page_heights: [f32; 3],
    last_resize: Option<(u32, u32)>,
    login: std::io::Result<bool>,
    status_msg: Option<String>,
}

fn extract_win32_hwnd(cc: &eframe::CreationContext<'_>) -> isize {
    #[cfg(windows)]
    {
        use raw_window_handle::{HasWindowHandle, RawWindowHandle};
        if let Ok(wh) = cc.window_handle() {
            if let RawWindowHandle::Win32(h) = wh.as_raw() {
                return h.hwnd.get();
            }
        }
        0
    }
    #[cfg(not(windows))]
    {
        let _ = cc;
        0
    }
}

impl MomoApp {
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        start_minimized: bool,
        force_floating: bool,
        mut config: EngineConfig,
    ) -> Self {
        // Ensure all known groups exist in order for the settings UI.
        for (gid, _, _) in GROUP_META {
            if !config.metric_order.iter().any(|k| k == gid) {
                config.metric_order.push((*gid).to_string());
            }
        }
        let profiles = profiles::load_profiles();
        let tray_profiles = profiles
            .profiles
            .iter()
            .map(|p| (p.id.clone(), p.name.clone()))
            .collect();

        let eframe_hwnd = Arc::new(AtomicIsize::new(extract_win32_hwnd(cc)));
        #[cfg(windows)]
        if config.widget_mode {
            platform::widget(eframe_hwnd.load(Ordering::Relaxed));
        }
        let tray = spawn_tray(cc.egui_ctx.clone(), tray_profiles, Arc::clone(&eframe_hwnd));
        if force_floating {
            config.ui_mode = UiMode::Floating;
        }

        let mut engine_raw = MomoEngine::new();
        engine_raw.configure(config.clone());
        engine_raw.set_popup_open(false);
        engine_raw.start();
        let engine = Arc::new(engine_raw);

        let ctx_cb = cc.egui_ctx.clone();
        let dirty = Arc::new(AtomicBool::new(true));
        let flag = dirty.clone();
        engine.set_callback(move || {
            flag.store(true, Ordering::Release);
            ctx_cb.request_repaint();
        });
        engine.refresh_now();

        let mut expanded_groups = HashSet::new();
        expanded_groups.insert("cpu".into());
        expanded_groups.insert("ram".into());
        expanded_groups.insert("gpu".into());

        theme::install(&cc.egui_ctx);
        let start_hidden = start_minimized;

        Self {
            engine,
            companion: Default::default(),
            idle: crate::idle::Idle::new(config.sleep_after_secs, &cc.egui_ctx),
            config,
            profiles,
            tray,
            #[cfg(windows)]
            hwnd: eframe_hwnd.load(Ordering::Relaxed),
            #[cfg(target_os = "linux")]
            plasma: platform::plasma::Active::start(cc.egui_ctx.clone()),
            next_cover: 0.,
            covered: false,
            suppressed: false,
            visibility: Default::default(),
            edge_reveal: false,
            bypass: false,
            #[cfg(target_os = "linux")]
            banner_layer: false,
            confirm_quit: false,
            dirty,
            raw: Default::default(),
            history: Default::default(),
            insight: Default::default(),
            charge: Default::default(),
            pinned: false,
            hover_since: None,
            hover_open: false,
            hover_blocked: false,
            focused: false,
            screen: None,
            next_screen: 0.,
            scale: 0.,
            position: None,
            face_mood: Mood::Chill,
            title: Default::default(),
            motion: Motion::default(),
            previous_frame: None,
            last_card: ViewMode::Popup,
            prior: [None; 4],
            sample_at: 0.,
            previous_second: 0,
            mix: 1.,
            last_values: Vec::new(),
            clock: String::new(),
            clock_tick: u64::MAX,
            hide_after_init: start_hidden,
            frames_rendered: 0,
            needs_onscreen_pos: start_hidden,
            view: ViewMode::Compact,
            settings_tab: SettingsTab::General,
            settings_height: 556.,
            visible: !start_hidden,
            feed: None,
            banner: Default::default(),
            #[cfg(target_os = "linux")]
            above_watch: platform::AboveWatch::new(cc),
            level_pending: true,
            expanded_groups,
            compact_items: Vec::new(),
            popup_groups: Vec::new(),
            new_profile_name: String::new(),
            music_since: None,
            beat: Default::default(),
            music_pill: false,
            media: None,
            timer: Default::default(),
            alarm_until: 0.,
            page_index: 0,
            page_position: 0.,
            page_tick: 0.,
            page_heights: [494., 352., 350.],
            last_resize: None,
            login: Ok(false),
            status_msg: None,
        }
    }

    fn apply_and_save_config(&mut self) {
        if let Err(err) = save_config(&self.config) {
            self.status_msg = Some(format!("Save error: {}", err));
        } else {
            self.status_msg = None;
        }
        self.engine.configure(self.config.clone());
    }

    fn set_view(&mut self, ctx: &egui::Context, next: ViewMode) {
        self.visibility.wake(ctx.input(|i| i.time));
        self.confirm_quit = false;
        self.banner.clear();
        self.hide_after_init = false;
        self.hover_open = false;
        self.hover_blocked = true;
        if next == ViewMode::Compact {
            self.pinned = false;
        }
        if next != ViewMode::Compact {
            self.last_card = next;
        }
        if next == ViewMode::Popup && self.view == ViewMode::Compact {
            self.page_index = if self.timer.active() {
                2
            } else {
                self.music_pill as usize
            };
            self.page_position = self.page_index as f32;
        }
        if next == ViewMode::Settings {
            self.login = crate::startup::enabled();
        }
        self.view = next;
        self.engine.set_popup_open(next == ViewMode::Popup);
        if !self.visible {
            self.visible = true;
            self.level_pending = true;
            self.needs_onscreen_pos = true;
            ctx.send_viewport_cmd(ViewportCommand::Visible(true));
        }
        if next != ViewMode::Compact {
            ctx.send_viewport_cmd(ViewportCommand::Focus);
        }
        ctx.request_repaint();
    }
    fn toggle_metric_pin(&mut self, metric_id: &str) {
        if let Some(pos) = self
            .config
            .pinned_metrics
            .iter()
            .position(|p| p == metric_id)
        {
            self.config.pinned_metrics.remove(pos);
        } else {
            self.config.pinned_metrics.push(metric_id.to_string());
        }
        self.apply_and_save_config();
    }

    fn activate_profile(&mut self, id: &str) {
        let Some(entry) = self.profiles.profiles.iter().find(|p| p.id == id).cloned() else {
            return;
        };
        if let Some(obj) = entry.config.as_object() {
            if let Some(v) = obj.get("updateInterval").and_then(|x| x.as_u64()) {
                self.config.update_interval_ms = v.clamp(500, 10_000);
            }
            if let Some(v) = obj.get("enableThresholdColors").and_then(|x| x.as_bool()) {
                self.config.enable_threshold_colors = v;
            }
            if let Some(v) = obj.get("mergeFamilyMetrics").and_then(|x| x.as_bool()) {
                self.config.merge_family_metrics = v;
            }
            if let Some(v) = obj.get("showSeparators").and_then(|x| x.as_bool()) {
                // Keep shared setting compatibility even when unused by compact text bar.
                let _ = v;
            }
            if let Some(v) = obj.get("memoryUnit").and_then(|x| x.as_str()) {
                self.config.memory_unit = if v == "gb" {
                    MemoryUnit::GB
                } else {
                    MemoryUnit::GiB
                };
            }
            for (gid, _, _) in GROUP_META {
                let key = format!("{}Enabled", gid);
                if let Some(enabled) = obj.get(&key).and_then(|x| x.as_bool()) {
                    if let Some(g) = self.config.groups.get_mut(*gid) {
                        g.enabled = enabled;
                    }
                }
            }
        }
        self.profiles.active_id = id.to_string();
        if let Ok(raw) = serde_json::to_string_pretty(&self.profiles) {
            let _ = profiles::save_profiles_json(&raw);
        }
        self.apply_and_save_config();
    }

    fn save_current_as_profile(&mut self, name: String) {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return;
        }
        let id = trimmed
            .to_lowercase()
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
            .collect::<String>();
        let mut map = serde_json::Map::new();
        map.insert(
            "updateInterval".into(),
            serde_json::json!(self.config.update_interval_ms),
        );
        map.insert(
            "enableThresholdColors".into(),
            serde_json::json!(self.config.enable_threshold_colors),
        );
        map.insert(
            "mergeFamilyMetrics".into(),
            serde_json::json!(self.config.merge_family_metrics),
        );
        map.insert(
            "memoryUnit".into(),
            serde_json::json!(match self.config.memory_unit {
                MemoryUnit::GiB => "gib",
                MemoryUnit::GB => "gb",
            }),
        );
        for (gid, _, _) in GROUP_META {
            if let Some(g) = self.config.groups.get(*gid) {
                map.insert(format!("{}Enabled", gid), serde_json::json!(g.enabled));
            }
        }

        if let Some(existing) = self.profiles.profiles.iter_mut().find(|p| p.id == id) {
            existing.name = trimmed.to_string();
            existing.config = serde_json::Value::Object(map);
        } else {
            self.profiles.profiles.push(ProfileEntry {
                id: id.clone(),
                name: trimmed.to_string(),
                config: serde_json::Value::Object(map),
            });
        }
        self.profiles.active_id = id;
        if let Ok(raw) = serde_json::to_string_pretty(&self.profiles) {
            let _ = profiles::save_profiles_json(&raw);
        }
        self.new_profile_name.clear();
        self.status_msg = Some(format!("Saved profile '{}'", trimmed));
    }

    fn process_tray(&mut self, ctx: &egui::Context) {
        while let Ok(cmd) = self.tray.rx.try_recv() {
            match cmd {
                TrayCommand::ToggleWindow => {
                    if self.visible {
                        self.visible = false;
                        self.engine.set_popup_open(false);
                        ctx.send_viewport_cmd(ViewportCommand::Visible(false));
                    } else {
                        self.set_view(ctx, ViewMode::Compact);
                    }
                }
                TrayCommand::TogglePopup => self.set_view(
                    ctx,
                    if self.visible && self.view == ViewMode::Popup {
                        ViewMode::Compact
                    } else {
                        ViewMode::Popup
                    },
                ),
                TrayCommand::OpenSettings => self.set_view(ctx, ViewMode::Settings),
                #[cfg(windows)]
                TrayCommand::ToggleMode => {
                    self.config.ui_mode = if self.config.ui_mode == UiMode::Floating {
                        UiMode::DynamicIsland
                    } else {
                        UiMode::Floating
                    };
                    self.apply_and_save_config();
                    self.set_view(ctx, ViewMode::Compact);
                }
                TrayCommand::ActivateProfile(id) => {
                    self.activate_profile(&id);
                    if !self.visible {
                        self.set_view(ctx, ViewMode::Compact);
                    }
                }
                #[cfg(target_os = "linux")]
                TrayCommand::OpenSystemMonitor => {
                    launch_system_monitor();
                }
            }
        }
    }
    fn collect(&mut self, now: f64) {
        if !self.dirty.swap(false, Ordering::Acquire) {
            return;
        }
        let Some((r, f)) = self.engine.snapshot() else {
            return;
        };
        let polled = |name| {
            self.config
                .should_poll_group(name, self.view == ViewMode::Popup)
        };
        self.last_values = self
            .pill_values()
            .iter()
            .map(|(name, v, col)| {
                (
                    name.to_string(),
                    v.to_string(),
                    parse_hex_color(col, Color32::WHITE),
                )
            })
            .collect();
        if let Some((sec, latest)) = self.history.0.back() {
            self.previous_second = *sec;
            self.prior = *latest;
        }
        self.sample_at = now;
        self.history.record(
            now as u64,
            [
                polled("cpu").then_some(r.cpu.usage_pct),
                (r.memory.ram_total_bytes > 0).then_some(r.memory.ram_pct),
                r.gpus.iter().filter_map(|g| g.usage_pct).reduce(f64::max),
                polled("net").then_some(r.network.up_bps + r.network.down_bps),
            ],
        );
        self.insight.sample(now, &r, &self.config);
        self.raw = r;
        self.compact_items = f.compact_items;
        if self.view == ViewMode::Popup {
            self.popup_groups = f.popup_groups;
        }
    }
    fn pill_values(&self) -> Vec<(&str, &str, &str)> {
        let mut values = Vec::new();
        for item in &self.compact_items {
            let group = item.key.split('.').next().unwrap_or("");
            let label = if item.label.is_empty() {
                group
            } else {
                &item.label
            };
            if item.segments.is_empty() {
                values.push((
                    label,
                    item.value.as_str(),
                    item.color.as_str(),
                    self.config.is_metric_pinned(&item.key)
                        || self.config.is_pinned_prefix(&item.key),
                ));
            } else {
                for seg in &item.segments {
                    values.push((
                        label,
                        &seg.text,
                        &seg.color,
                        self.config.is_metric_pinned(&seg.key),
                    ));
                }
            }
        }
        let pins = values.iter().any(|v| v.3);
        let mut seen = HashSet::new();
        let mut out = Vec::new();
        for (label, v, col, pin) in values {
            if (pins && pin) || (!pins && seen.insert(label)) {
                out.push((label, v, col));
            }
        }
        if !pins {
            out.truncate(3);
        }
        out
    }
    fn face(&self, ui: &mut egui::Ui, size: f32) {
        if self.config.show_mascot {
            let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), egui::Sense::hover());
            let now = ui.input(|i| i.time);
            let done = self.timer.done() && !self.banner.active(now);
            let time = if now < self.alarm_until { now } else { 0. };
            let mut center = if self.view == ViewMode::Compact
                && size == 32.
                && (rect.center().x > 60. || self.banner.active(ui.input(|i| i.time)))
            {
                rect.center()
            } else {
                Pos2::new(30. + 10. * self.motion.phase, 22. + 12. * self.motion.phase)
            };
            if done {
                center = rect.center();
                if self.config.persona != Persona::Minimal {
                    center.y -= 3. * (time as f32 * 11.).sin().abs();
                }
            }
            crate::persona::paint(
                ui.painter(),
                center,
                32. + 14. * self.motion.phase,
                self.config.persona,
                self.face_mood,
                &self.motion.face,
                self.music_since.map(|_| self.beat.x),
                ui.input(|i| i.time),
            );
            if done {
                crate::bell::paint(
                    ui.painter(),
                    center + Vec2::new(size * 0.34, size * 0.20),
                    size * 0.75,
                    time,
                );
            }
        }
    }
    fn compact(
        &mut self,
        ctx: &egui::Context,
        ui: &mut egui::Ui,
        pop: bool,
        bubble: Option<(&str, f32)>,
        baseline: f32,
        notice: bool,
    ) {
        ui.horizontal_centered(|ui| {
            ui.spacing_mut().item_spacing.x = 4.;
            if pop {
                ui.add_space(
                    ((ui.available_width()
                        - 200.
                        - (ctx.screen_rect().width() - baseline).max(0.))
                        / 2.)
                        .max(0.),
                );
            }
            self.face(ui, 32.);
            if self.timer.done() && !notice && !self.config.show_mascot {
                let (rect, _) = ui.allocate_exact_size(Vec2::splat(30.), egui::Sense::hover());
                let now = ui.input(|i| i.time);
                crate::bell::paint(
                    ui.painter(),
                    rect.center(),
                    30.,
                    if now < self.alarm_until { now } else { 0. },
                );
            }
            if notice {
                self.banner.paint(ui, ui.input(|i| i.time));
                return;
            }
            if self.timer.active() && !pop {
                self.timer.pill(ui);
                return;
            }
            if !pop && self.config.show_mascot && self.config.persona == Persona::Cute {
                self.companion
                    .hearts(ui.painter(), Pos2::new(30., 22.), ui.input(|i| i.time));
            }
            if let Some((text, opacity)) = bubble {
                let room = (ctx.screen_rect().width() - baseline)
                    .clamp(0., theme::measure(ctx, text, theme::heading(12.)).x + 26.);
                crate::companion::speech(ui, text, opacity, room);
            }
            ui.multiply_opacity(1. - smooth(self.motion.phase / 0.45));
            // Fade only the payload, leaving the face and shell anchored.
            if let Some(start) = self.music_since.filter(|_| !pop) {
                let phase = (ui.input(|i| i.time) - start) % 12.;
                let distance = phase.min((phase - 7.).abs()).min(12. - phase);
                ui.multiply_opacity(smooth((distance / 0.16) as f32));
            }
            if pop {
                let bat = &self.raw.battery;
                let power = bat
                    .power_w
                    .map(|w| format!("  ·  {:.1} W", w.abs()))
                    .unwrap_or_default();
                ui.label(
                    RichText::new(format!("Charging {:.0}%{power}", bat.capacity_pct))
                        .color(Color32::from_rgb(117, 239, 192))
                        .strong(),
                );
            } else if let Some(m) = self.media.as_ref().filter(|_| self.music_pill) {
                m.compact(ui);
            } else {
                let values = self.pill_values();
                if values.is_empty() {
                    ui.label("Momo");
                }
                for (idx, (label, value, color)) in values.iter().enumerate() {
                    if idx > 0 {
                        ui.add_space(8.);
                    }
                    ui.label(
                        RichText::new(*label)
                            .font(theme::heading(11.))
                            .color(theme::MUTED),
                    );
                    let prior = self
                        .last_values
                        .get(idx)
                        .filter(|(name, _, _)| name == label);
                    let color = parse_hex_color(color, Color32::WHITE);
                    let text = crate::animation::reading(
                        prior.map(|(_, v, _)| v.as_str()),
                        value,
                        self.mix,
                    );
                    let tint =
                        prior.map_or(color, |(_, _, old)| old.lerp_to_gamma(color, self.mix));
                    let font = theme::numeric(13.);
                    let desired = theme::slot(ctx, value);
                    let (rect, _) = ui.allocate_exact_size(desired, egui::Sense::hover());
                    let painter = ui.painter().with_clip_rect(rect.expand(1.));
                    let roll = prior.filter(|(_, old, _)| {
                        old != value && (value.ends_with('%') || value.ends_with("°C"))
                    });
                    let dy = if let Some((_, old, _)) = roll.filter(|_| self.mix < 0.5) {
                        let offset = self.mix * 2. * rect.height();
                        painter.text(
                            rect.right_center() - Vec2::new(0., offset),
                            egui::Align2::RIGHT_CENTER,
                            old,
                            font.clone(),
                            tint,
                        );
                        rect.height() - offset
                    } else {
                        0.
                    };
                    painter.text(
                        rect.right_center() + Vec2::new(0., dy),
                        egui::Align2::RIGHT_CENTER,
                        text,
                        font,
                        tint,
                    );
                }
                if self.config.show_clock {
                    let (line, _) =
                        ui.allocate_exact_size(Vec2::new(14., 15.), egui::Sense::hover());
                    ui.painter().vline(
                        line.center().x,
                        line.y_range(),
                        Stroke::new(1_f32, Color32::from_gray(66)),
                    );
                    ui.label(
                        RichText::new(&self.clock)
                            .font(theme::numeric(13.))
                            .color(theme::MUTED),
                    );
                }
            }
        });
        let resp = ui.interact(
            ctx.screen_rect(),
            ui.id().with("pill"),
            egui::Sense::click_and_drag(),
        );
        if resp.clicked() {
            if notice {
                self.banner.clear();
                self.hover_blocked = true;
                ctx.request_repaint();
                return;
            }
            if self.timer.done() {
                self.timer.reset();
                self.hover_blocked = true;
                ctx.request_repaint();
                return;
            }
            if !pop
                && self.config.show_mascot
                && self.config.persona == Persona::Cute
                && resp
                    .interact_pointer_pos()
                    .is_some_and(|p| p.distance(Pos2::new(30., 22.)) <= 17.)
            {
                self.companion.pet(ctx.input(|i| i.time));
                self.hover_blocked = true;
                ctx.request_repaint();
            } else {
                self.set_view(ctx, ViewMode::Popup);
            }
        } else if resp.secondary_clicked() {
            self.set_view(ctx, ViewMode::Settings);
        } else if resp.drag_started() && self.config.ui_mode == UiMode::Floating {
            ctx.send_viewport_cmd(ViewportCommand::StartDrag);
        }
    }
    fn charts(&mut self, ui: &mut egui::Ui) {
        let samples = &self.history.0;
        let Some((now, latest)) = samples.back() else {
            return;
        };
        ui.columns(4, |cols| {
            for (k, ui) in cols.iter_mut().enumerate() {
                let color = theme::CHART[k];
                let label = ["CPU", "RAM", "GPU", "NET"][k];
                let shown = blend(self.prior[k], latest[k], self.mix);
                let val = shown
                    .map(|n| {
                        if k == 3 {
                            format!("{}/s", momo_core::format::format_rate(n))
                        } else {
                            format!("{n:.0}%")
                        }
                    })
                    .unwrap_or_else(|| "—".into());
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 5.;
                    ui.label(RichText::new(label).font(theme::heading(11.)).color(color));
                    ui.label(
                        RichText::new(val)
                            .font(theme::numeric(13.))
                            .color(theme::TEXT),
                    );
                });
                let max = if k == 3 {
                    samples.iter().filter_map(|s| s.1[k]).fold(1., f64::max)
                } else {
                    100.
                };
                let (rect, _) = ui.allocate_exact_size(
                    Vec2::new(ui.available_width(), 31.),
                    egui::Sense::hover(),
                );
                let shift =
                    now.saturating_sub(self.previous_second).min(59) as f32 * (1. - self.mix);
                let mut last: Option<Pos2> = None;
                for (ts, vals) in samples {
                    if let Some(n) = if ts == now { shown } else { vals[k] } {
                        let point = egui::pos2(
                            rect.right()
                                - rect.width() * ((*now - *ts) as f32 - shift).max(0.) / 59.,
                            rect.bottom() - rect.height() * (n / max).clamp(0., 1.) as f32,
                        );
                        if let Some(prev) = last {
                            let mut mesh = egui::Mesh::default();
                            for pt in [prev, point] {
                                mesh.colored_vertex(pt, color.linear_multiply(0.32));
                                mesh.colored_vertex(
                                    egui::pos2(pt.x, rect.bottom()),
                                    Color32::TRANSPARENT,
                                );
                            }
                            mesh.add_triangle(0, 1, 2);
                            mesh.add_triangle(2, 1, 3);
                            ui.painter().add(mesh);
                            ui.painter()
                                .line_segment([prev, point], Stroke::new(1.5_f32, color));
                        }
                        last = Some(point);
                    } else {
                        last = None;
                    }
                }
                if let Some(pt) = last {
                    ui.painter().circle_filled(pt, 2., color);
                }
                ui.add(
                    egui::ProgressBar::new(self.motion.bar(
                        k,
                        latest[k].map(|v| (v / max) as f32),
                        self.motion.dt,
                    ))
                    .fill(color)
                    .desired_height(3.),
                );
            }
        });
    }
    fn render_popup(&mut self, ctx: &egui::Context, ui: &mut egui::Ui, mood: Mood) {
        ui.vertical(|ui| {
            ui.horizontal(|ui| {
                let start = ui.cursor().min;
                self.face(ui, 46.);
                ui.multiply_opacity(self.motion.fade(0.12));
                if self.config.show_mascot
                    && ui
                        .interact(
                            egui::Rect::from_min_size(start, Vec2::splat(46.)),
                            ui.id().with("face-collapse"),
                            egui::Sense::click(),
                        )
                        .clicked()
                {
                    self.set_view(ctx, ViewMode::Compact);
                }

                self.title
                    .update(mood, ui.input(|i| i.time), self.insight.load);
                let title = self.title.draw(ui);
                if title.drag_started() && self.config.ui_mode == UiMode::Floating {
                    ctx.send_viewport_cmd(ViewportCommand::StartDrag);
                }
                if title.clicked() {
                    self.set_view(ctx, ViewMode::Compact);
                }
                // Retract controls before the shrinking card can collide with the mood label.
                let room = ui.available_width();
                if room < 170. {
                    return;
                }
                ui.multiply_opacity(smooth((room - 170.) / 20.));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 5.;
                    if theme::button(ui, Action::Collapse, false) {
                        self.set_view(ctx, ViewMode::Compact);
                    }
                    if theme::button(ui, Action::Settings, false) {
                        self.set_view(ctx, ViewMode::Settings);
                    }
                    if theme::button(ui, Action::Monitor, false) {
                        launch_system_monitor();
                    }
                    if theme::button(ui, Action::Rescan, false) {
                        self.engine.rescan();
                    }
                    if theme::button(ui, Action::Pin, self.pinned) {
                        self.pinned = !self.pinned;
                    }
                });
            });
            ui.separator();
            let (nav, _) =
                ui.allocate_exact_size(Vec2::new(ui.available_width(), 30.), egui::Sense::hover());
            let mut next = self.page_index;
            if self.view == ViewMode::Popup
                && !ctx.memory(|m| m.any_popup_open())
                && !ctx.wants_keyboard_input()
            {
                if ctx.input(|i| i.key_pressed(egui::Key::ArrowLeft)) {
                    next = next.saturating_sub(1);
                }
                if ctx.input(|i| i.key_pressed(egui::Key::ArrowRight)) {
                    next = (next + 1).min(2);
                }
            }
            let labels = [
                "System",
                "Music",
                if self.timer.done() {
                    "Time’s up!"
                } else {
                    "Focus"
                },
            ];
            for (index, label) in labels.iter().enumerate() {
                let center = nav.center() + Vec2::new((index as f32 - 1.) * 102., 0.);
                let tab = egui::Rect::from_center_size(center, Vec2::new(98., 26.));
                let button = ui.interact(tab, ui.id().with(("tab", index)), egui::Sense::click());
                if button.clicked() {
                    next = index;
                }
                let active = self.page_index == index;
                let color = [theme::CHART[0], theme::PINK, theme::CHART[3]][index];
                if active || button.hovered() {
                    ui.painter().rect_filled(
                        tab,
                        13.,
                        color.linear_multiply(if active { 0.16 } else { 0.07 }),
                    );
                }
                ui.painter().text(
                    center,
                    egui::Align2::CENTER_CENTER,
                    label,
                    theme::heading(13.),
                    if active { color } else { theme::MUTED },
                );
            }
            for right in [false, true] {
                let sign = if right { 1. } else { -1. };
                let index = if right {
                    (self.page_index + 1).min(2)
                } else {
                    self.page_index.saturating_sub(1)
                };
                let active = index == self.page_index;
                let color = theme::TEXT;
                let label = labels[index];
                let c = Pos2::new(
                    if right {
                        nav.right() - 15.
                    } else {
                        nav.left() + 15.
                    },
                    nav.center().y,
                );
                let arrow = ui
                    .interact(
                        egui::Rect::from_center_size(c, Vec2::splat(30.)),
                        ui.id().with(("arrow", right)),
                        egui::Sense::click(),
                    )
                    .on_hover_text(label);
                if arrow.clicked() {
                    next = index;
                }
                ui.painter().add(egui::Shape::line(
                    vec![
                        c + Vec2::new(-sign * 2., -5.),
                        c + Vec2::new(sign * 3., 0.),
                        c + Vec2::new(-sign * 2., 5.),
                    ],
                    Stroke::new(
                        1.8_f32,
                        if arrow.hovered() {
                            color
                        } else if active {
                            Color32::from_gray(85)
                        } else {
                            theme::TEXT
                        },
                    ),
                ));
            }
            self.page_index = next;
            let now = ctx.input(|i| i.time);
            let elapsed = (now - self.page_tick).clamp(0., 0.05) as f32;
            self.page_tick = now;
            let target = next as f32;
            self.page_position +=
                (target - self.page_position).clamp(-elapsed / 0.24, elapsed / 0.24);
            let fraction = self.page_position.floor() + smooth(self.page_position.fract());
            if self.page_position != target {
                ctx.request_repaint();
            }
            let viewport = ui.available_rect_before_wrap();
            let top = ui.min_rect().top();
            for index in 0..3 {
                let offset = index as f32 - fraction;
                if offset.abs() >= 1. {
                    continue;
                }
                let rect = viewport.translate(Vec2::new(offset * (viewport.width() + 16.), 0.));
                let mut page = ui.new_child(
                    egui::UiBuilder::new()
                        .id_salt(("page", index))
                        .max_rect(rect),
                );
                page.set_clip_rect(ui.clip_rect().intersect(viewport));
                if self.page_position != target {
                    page.disable();
                }
                let overflow = if index == 2 {
                    self.timer.show(&mut page);
                    0.
                } else if index == 1 {
                    let previous = (self.config.show_lyrics, self.config.lyrics_offset_ms);
                    if self.config.smart_mode == SmartMode::Presentation {
                        page.label("Music hidden in Presentation mode.");
                    } else if let Some(media) = &self.media {
                        media.show(
                            &mut page,
                            &mut self.config.show_lyrics,
                            &mut self.config.lyrics_offset_ms,
                        );
                    }
                    if previous != (self.config.show_lyrics, self.config.lyrics_offset_ms) {
                        self.apply_and_save_config();
                    }
                    0.
                } else {
                    self.system_page(&mut page)
                };
                if self.view == ViewMode::Popup
                    && index == next
                    && (index != 0 || !self.popup_groups.is_empty())
                {
                    let height = (page.min_rect().bottom() - top + overflow + 26.).ceil();
                    if self.page_heights[index] != height {
                        self.page_heights[index] = height;
                        ctx.request_repaint();
                    }
                }
            }
        });
    }
    fn system_page(&mut self, ui: &mut egui::Ui) -> f32 {
        let charts = self.motion.fade(0.29);
        ui.add_space(6. * (1. - charts));
        ui.scope(|ui| {
            ui.multiply_opacity(charts);
            self.insight.draw(ui);
            self.charts(ui);
        });
        ui.multiply_opacity(self.motion.fade(0.47));
        ui.separator();

        // Reserve scrollbar space so the floating thumb never intercepts star clicks.
        ui.spacing_mut().scroll = egui::style::ScrollStyle::solid();
        let mut pin_toggle: Option<String> = None;
        let footer = if self.profiles.profiles.is_empty() {
            0.
        } else {
            ui.spacing().interact_size.y + ui.spacing().item_spacing.y + 2.
        };
        let sensors = egui::ScrollArea::vertical()
            .max_height((ui.available_height() - footer).max(60.))
            .show(ui, |ui| {
                for g in &self.popup_groups {
                    let expanded = self.expanded_groups.contains(&g.key);
                    let arrow = if expanded { "−" } else { "+" };
                    let agg_color = if g.aggregate_color.is_empty() {
                        Color32::from_gray(235)
                    } else {
                        parse_hex_color(&g.aggregate_color, Color32::from_gray(235))
                    };

                    let resp = ui.horizontal(|ui| {
                        let label = format!("{}  {}", arrow, g.group_label);
                        let btn = ui.add(
                            egui::Button::new(
                                RichText::new(label)
                                    .font(theme::heading(14.))
                                    .color(theme::TEXT),
                            )
                            .frame(false),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(
                                RichText::new(&g.aggregate_value)
                                    .font(theme::numeric(13.))
                                    .color(agg_color),
                            );
                        });
                        btn
                    });
                    if resp.inner.clicked() {
                        if expanded {
                            self.expanded_groups.remove(&g.key);
                        } else {
                            self.expanded_groups.insert(g.key.clone());
                        }
                    }

                    if expanded {
                        for item in &g.items {
                            ui.horizontal(|ui| {
                                ui.add_space(16.0);
                                ui.label(RichText::new(&item.label).size(13.).color(theme::MUTED));
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if item.pinnable {
                                            if theme::button(ui, Action::Star, item.pinned) {
                                                pin_toggle = Some(item.id.clone());
                                            }
                                        }
                                        let val_col = if item.color.is_empty() {
                                            Color32::from_gray(235)
                                        } else {
                                            parse_hex_color(&item.color, Color32::from_gray(235))
                                        };
                                        ui.label(
                                            RichText::new(&item.value)
                                                .font(theme::numeric(13.))
                                                .color(val_col),
                                        );
                                    },
                                );
                            });
                        }
                    }
                    ui.add_space(6.);
                }
            });

        if let Some(id) = pin_toggle {
            self.toggle_metric_pin(&id);
        }

        // Profile switcher footer
        ui.multiply_opacity(self.motion.fade(0.64));
        if !self.profiles.profiles.is_empty() {
            ui.horizontal(|ui| {
                ui.label(RichText::new("Profile:").size(12.0).color(Color32::GRAY));
                let active_name = self
                    .profiles
                    .profiles
                    .iter()
                    .find(|p| p.id == self.profiles.active_id)
                    .map(|p| p.name.clone())
                    .unwrap_or_else(|| "Default".into());
                let mut chosen: Option<String> = None;
                egui::ComboBox::from_id_salt("popup_profile_combo")
                    .selected_text(active_name)
                    .width(220.0)
                    .show_ui(ui, |ui| {
                        for p in &self.profiles.profiles {
                            if ui
                                .selectable_label(p.id == self.profiles.active_id, &p.name)
                                .clicked()
                            {
                                chosen = Some(p.id.clone());
                            }
                        }
                    });
                if let Some(id) = chosen {
                    self.activate_profile(&id);
                }
            });
        }
        // Restore the full content height when a short card grows again.
        (sensors.content_size.y - sensors.inner_rect.height()).max(0.)
    }

    fn discharging(&self) -> bool {
        let bat = &self.raw.battery;
        bat.present && bat.status.eq_ignore_ascii_case("Discharging")
    }
    fn fullscreen_choice(&self) -> Full {
        self.config
            .fullscreen_behavior
            .unwrap_or(if self.config.auto_hide_fullscreen {
                Full::Hidden
            } else {
                Full::Visible
            })
    }
    fn render_settings(&mut self, ctx: &egui::Context, ui: &mut egui::Ui) {
        let mut changed = false;

        ui.spacing_mut().item_spacing = Vec2::new(6., 7.);
        ui.horizontal(|ui| {
            self.face(ui, 46.);
            let title = ui.add(
                egui::Label::new(
                    RichText::new("Momo settings")
                        .font(theme::heading(21.))
                        .color(theme::TEXT),
                )
                .sense(egui::Sense::drag()),
            );
            ui.hyperlink_to(
                RichText::new(concat!("Support ", env!("CARGO_PKG_AUTHORS")))
                    .size(13.)
                    .color(theme::PINK),
                "https://yapp.ink/daemonode",
            )
            .on_hover_text("Support Momo’s creator on Yapp (opens in browser)");
            if self.config.ui_mode == UiMode::Floating && title.drag_started() {
                ctx.send_viewport_cmd(ViewportCommand::StartDrag);
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .add_sized(
                        [68., 30.],
                        egui::Button::new(
                            RichText::new("Done")
                                .font(theme::heading(14.))
                                .color(theme::BG),
                        )
                        .fill(theme::PINK)
                        .corner_radius(16),
                    )
                    .clicked()
                {
                    self.set_view(ctx, ViewMode::Compact);
                }
                let text = if self.confirm_quit {
                    "Confirm quit"
                } else {
                    "Quit Momo"
                };
                if ui
                    .add(
                        egui::Button::new(RichText::new(text).color(if self.confirm_quit {
                            Color32::LIGHT_RED
                        } else {
                            theme::MUTED
                        }))
                        .corner_radius(15)
                        .min_size(Vec2::new(82., 30.)),
                    )
                    .clicked()
                {
                    if self.confirm_quit {
                        ctx.send_viewport_cmd(ViewportCommand::Close);
                    } else {
                        self.confirm_quit = true;
                    }
                }
            });
        });
        egui::Frame::NONE
            .fill(theme::SURFACE)
            .corner_radius(18)
            .inner_margin(4)
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 2.;
                    let width = (ui.available_width() - 12.) / 7.;
                    for (tab, text) in [
                        (SettingsTab::General, "General"),
                        (SettingsTab::System, "System"),
                        (SettingsTab::Metrics, "Metrics"),
                        (SettingsTab::Thresholds, "Limits"),
                        (SettingsTab::Profiles, "Profiles"),
                        (SettingsTab::Style, "Style"),
                        (SettingsTab::Visibility, "Visibility"),
                    ] {
                        let active = self.settings_tab == tab;
                        let btn = egui::Button::new(
                            RichText::new(text)
                                .font(theme::heading(12.))
                                .color(if active { theme::PINK } else { theme::MUTED }),
                        )
                        .fill(if active {
                            Color32::from_rgb(65, 42, 58)
                        } else {
                            Color32::TRANSPARENT
                        })
                        .stroke(Stroke::NONE)
                        .corner_radius(15);
                        if ui.add_sized([width.max(1.), 29.], btn).clicked() {
                            self.settings_tab = tab;
                        }
                    }
                });
            });
        let top = ui.cursor().top();
        let scroll = egui::ScrollArea::vertical()
            .id_salt(self.settings_tab as u8)
            .auto_shrink([false, true])
            .max_height(
                (ui.available_height() - if self.status_msg.is_some() { 22. } else { 0. }).max(1.),
            )
            .show(ui, |ui| match self.settings_tab {
                SettingsTab::Visibility => {
                    card(ui, "Desktop", theme::CHART[0], |ui| {
                        ui.horizontal(|ui| {
                            for (v, label) in [
                                (HideBehavior::Always, "Always visible"),
                                (HideBehavior::Auto, "Auto hide"),
                                (HideBehavior::Avoid, "Avoid cursor"),
                            ] {
                                changed |= ui
                                    .selectable_value(&mut self.config.hide_behavior, v, label)
                                    .changed();
                            }
                        });
                        match self.config.hide_behavior {
                            HideBehavior::Auto => {
                                ui.horizontal(|ui| {
                                    ui.label("Hide after");
                                    changed |= ui
                                        .add(
                                            egui::Slider::new(
                                                &mut self.config.hide_delay_secs,
                                                1..=30,
                                            )
                                            .suffix(" s"),
                                        )
                                        .changed();
                                });
                            }
                            HideBehavior::Avoid => {
                                ui.small(
                                    "Approach the sides to tuck Momo away. Use the center to open.",
                                );
                            }
                            HideBehavior::Always => {
                                ui.small("Keep the full pill on screen.");
                            }
                        }
                        changed |= toggle(
                            ui,
                            &mut self.config.alt_bypass,
                            "Hold Alt for click-through",
                        );
                    });
                    card(ui, "Peek", theme::PINK, |ui| {
                        ui.horizontal(|ui| {
                            for (v, label) in [
                                (PeekStyle::Eyes, "Momo eyes"),
                                (PeekStyle::Bar, "Minimal bar"),
                            ] {
                                changed |= ui
                                    .selectable_value(&mut self.config.peek_style, v, label)
                                    .changed();
                            }
                        });
                        changed |= toggle(
                            ui,
                            &mut self.config.reveal_on_hover,
                            "Reveal on hover · 150 ms",
                        );
                        ui.small("Click the small pill to open. Pinned cards stay open.");
                    });
                    card(ui, "Fullscreen", theme::CHART[2], |ui| {
                        let mut choice = self.fullscreen_choice();
                        ui.horizontal(|ui| {
                            for (v, label) in [
                                (Full::Hidden, "Fully hidden"),
                                (Full::Peek, "Peek"),
                                (Full::Visible, "Always visible"),
                            ] {
                                if ui.selectable_value(&mut choice, v, label).changed() {
                                    self.config.fullscreen_behavior = Some(choice);
                                    self.config.auto_hide_fullscreen = choice != Full::Visible;
                                    changed = true;
                                }
                            }
                        });
                        ui.small(
                            "Auto, Gaming and Presentation override this setting and hide Momo.",
                        );
                    });
                }
                SettingsTab::General => {
                    card(ui, "Desktop", theme::CHART[0], |ui| {
                        ui.horizontal(|ui| {
                            ui.label("Position");
                            changed |= ui
                                .selectable_value(
                                    &mut self.config.ui_mode,
                                    UiMode::DynamicIsland,
                                    "Top center",
                                )
                                .changed();
                            changed |= ui
                                .selectable_value(
                                    &mut self.config.ui_mode,
                                    UiMode::Floating,
                                    "Floating",
                                )
                                .changed();
                        });
                        if toggle(
                            ui,
                            &mut self.config.widget_mode,
                            if cfg!(windows) {
                                "Widget mode · hide from taskbar after restart"
                            } else {
                                "Widget mode · hide from taskbar and Alt+Tab"
                            },
                        ) {
                            changed = true;
                            self.level_pending = true;
                        }
                        if toggle(ui, &mut self.config.always_on_top, "Always on top") {
                            changed = true;
                            self.level_pending = true;
                        }
                        match &self.login {
                            Ok(current) => {
                                let mut on = *current;
                                if toggle(ui, &mut on, "Start Momo at login") {
                                    self.status_msg = crate::startup::set(on)
                                        .err()
                                        .map(|e| format!("Startup: {e}"));
                                    self.login = crate::startup::enabled();
                                }
                            }
                            Err(e) => {
                                ui.small(format!("Startup: {e}"));
                            }
                        }
                    });
                    card(ui, "Notifications", theme::PINK, |ui| {
                        changed |= toggle(
                            ui,
                            &mut self.config.show_notifications,
                            "Show desktop notifications",
                        );
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(if smart::quiet(self.config.smart_mode) {
                                    "Paused by smart mode"
                                } else {
                                    self.feed
                                        .as_ref()
                                        .map_or("Off · message text stays hidden", |f| f.status)
                                })
                                .size(12.)
                                .color(theme::MUTED),
                            );
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if ui
                                        .add_enabled(
                                            !smart::quiet(self.config.smart_mode),
                                            egui::Button::new("Preview").small(),
                                        )
                                        .clicked()
                                    {
                                        self.set_view(ctx, ViewMode::Compact);
                                        self.banner.push("Momo preview", ctx.input(|i| i.time));
                                    }
                                },
                            );
                        });
                    });
                    card(ui, "Living Notch", theme::CHART[2], |ui| {
                        changed |= toggle(ui, &mut self.config.show_mascot, "Show Momo");
                        changed |= toggle(ui, &mut self.config.hover_to_expand, "Hover to expand");
                        changed |= toggle(ui, &mut self.config.show_clock, "Show clock");
                        changed |=
                            toggle(ui, &mut self.config.compact_music, "Music in compact pill");
                        if self.config.persona == Persona::Cute {
                            changed |=
                                toggle(ui, &mut self.config.speech_bubbles, "Speech bubbles");
                        }
                    });
                }
                SettingsTab::Style => {
                    card(ui, "Persona", theme::CHART[0], |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 8.;
                            let width = ((ui.available_width() - 16.) / 3.).max(1.);
                            let preview = crate::animation::Face::default();
                            for (kind, name, color) in [
                                (Persona::Cute, "Cute", theme::PINK),
                                (Persona::Cool, "Cool", theme::CHART[0]),
                                (Persona::Minimal, "Minimal", theme::CHART[2]),
                            ] {
                                let (rect, response) = ui.allocate_exact_size(
                                    Vec2::new(width, 96.),
                                    egui::Sense::click(),
                                );
                                if response.clicked() && self.config.persona != kind {
                                    self.config.persona = kind;
                                    changed = true;
                                }
                                let selected = self.config.persona == kind;
                                response.widget_info(|| {
                                    egui::WidgetInfo::selected(
                                        egui::WidgetType::RadioButton,
                                        true,
                                        selected,
                                        name,
                                    )
                                });
                                let p = ui.painter();
                                let highlight = response.hovered() || response.has_focus();
                                p.rect_filled(
                                    rect,
                                    12,
                                    if selected {
                                        theme::BG.lerp_to_gamma(color, 0.12)
                                    } else {
                                        theme::BG
                                    },
                                );
                                if selected || highlight {
                                    p.rect_stroke(
                                        rect,
                                        12,
                                        Stroke::new(if selected { 1.5_f32 } else { 0.8 }, color),
                                        egui::StrokeKind::Inside,
                                    );
                                }
                                if selected {
                                    p.circle_filled(
                                        rect.right_top() + Vec2::new(-12., 12.),
                                        3.,
                                        color,
                                    );
                                }
                                crate::persona::paint(
                                    p,
                                    rect.center() - Vec2::new(0., 13.),
                                    46.,
                                    kind,
                                    Mood::Chill,
                                    &preview,
                                    None,
                                    0.,
                                );
                                p.text(
                                    rect.center() + Vec2::new(0., 25.),
                                    egui::Align2::CENTER_CENTER,
                                    name,
                                    theme::heading(14.),
                                    if selected { color } else { theme::TEXT },
                                );
                            }
                        });
                        ui.add_space(5.);
                        ui.label(
                            RichText::new(if !self.config.show_mascot {
                                "Show Momo is off. Your choice is saved for later."
                            } else {
                                match self.config.persona {
                                    Persona::Cute => {
                                        "Playful expressions, pets and optional speech bubbles."
                                    }
                                    Persona::Cool => {
                                        "Reactive visor with status lights. No hearts or chatter."
                                    }
                                    Persona::Minimal => {
                                        "A quiet status indicator. No idle animation or chatter."
                                    }
                                }
                            })
                            .size(12.)
                            .color(theme::MUTED),
                        );
                        changed |= toggle(ui, &mut self.config.show_mascot, "Show Momo");
                    });
                }
                SettingsTab::System => {
                    card(ui, "Sensor polling", theme::CHART[0], |ui| {
                        changed |= toggle(
                            ui,
                            &mut self.config.battery_saver,
                            "Battery saver (rendering only)",
                        );
                        let mut interval = self.config.update_interval_ms;
                        ui.horizontal(|ui| {
                            ui.label("Update interval (ms):");
                            if ui
                                .add(egui::Slider::new(&mut interval, 500..=10_000).step_by(250.0))
                                .changed()
                            {
                                self.config.update_interval_ms = interval;
                                changed = true;
                            }
                        });

                        ui.horizontal(|ui| {
                            ui.label("Memory unit:");
                            if ui
                                .radio_value(
                                    &mut self.config.memory_unit,
                                    MemoryUnit::GiB,
                                    "GiB (1024)",
                                )
                                .changed()
                            {
                                changed = true;
                            }
                            if ui
                                .radio_value(
                                    &mut self.config.memory_unit,
                                    MemoryUnit::GB,
                                    "GB (1000)",
                                )
                                .changed()
                            {
                                changed = true;
                            }
                        });

                        changed |= ui
                            .checkbox(
                                &mut self.config.merge_family_metrics,
                                "Merge family metrics (e.g. CPU: 24% · 3.2GHz · 55°C)",
                            )
                            .changed();
                        changed |= ui
                            .checkbox(
                                &mut self.config.enable_threshold_colors,
                                "Enable warning/critical threshold colors",
                            )
                            .changed();
                        changed |= ui
                            .checkbox(
                                &mut self.config.allow_wake_suspended_gpu,
                                "Allow waking suspended NVIDIA dGPU (uses more battery)",
                            )
                            .changed();
                    });
                    ui.add_space(10.0);
                    ui.label(
                        RichText::new(format!(
                            "Config file: {}",
                            momo_core::config_path().display()
                        ))
                        .size(11.0)
                        .color(Color32::GRAY),
                    );
                }
                SettingsTab::Metrics => {
                    let mut move_op: Option<(usize, isize)> = None;
                    let order_snapshot = self.config.metric_order.clone();
                    for (idx, gid) in order_snapshot.iter().enumerate() {
                        let Some((_, title, subs)) = GROUP_META.iter().find(|(id, _, _)| id == gid)
                        else {
                            continue;
                        };
                        let g = self.config.groups.entry(gid.clone()).or_default();
                        card(ui, "", theme::PINK, |ui| {
                            ui.horizontal(|ui| {
                                changed |= ui.checkbox(&mut g.enabled, *title).changed();
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if ui.small_button("Down").clicked()
                                            && idx + 1 < order_snapshot.len()
                                        {
                                            move_op = Some((idx, 1));
                                        }
                                        if ui.small_button("Up").clicked() && idx > 0 {
                                            move_op = Some((idx, -1));
                                        }
                                        egui::ComboBox::from_id_salt(format!("vis_{}", gid))
                                            .selected_text(vis_label(g.visibility))
                                            .width(105.0)
                                            .show_ui(ui, |ui| {
                                                for v in [
                                                    Visibility::Both,
                                                    Visibility::Panel,
                                                    Visibility::Popup,
                                                    Visibility::Disabled,
                                                ] {
                                                    if ui
                                                        .selectable_value(
                                                            &mut g.visibility,
                                                            v,
                                                            vis_label(v),
                                                        )
                                                        .changed()
                                                    {
                                                        changed = true;
                                                    }
                                                }
                                            });
                                    },
                                );
                            });
                            if g.enabled {
                                ui.horizontal_wrapped(|ui| {
                                    for sub in *subs {
                                        let mut has = g.sub_metrics.iter().any(|s| s == sub);
                                        if ui.checkbox(&mut has, *sub).changed() {
                                            if has {
                                                g.sub_metrics.push((*sub).to_string());
                                            } else {
                                                g.sub_metrics.retain(|s| s != sub);
                                            }
                                            changed = true;
                                        }
                                    }
                                });
                            }
                        });
                    }
                    if let Some((idx, delta)) = move_op {
                        let target = (idx as isize + delta) as usize;
                        self.config.metric_order.swap(idx, target);
                        changed = true;
                    }
                }
                SettingsTab::Thresholds => {
                    card(ui, "Warning and critical levels", theme::CHART[3], |ui| {
                        let th = &mut self.config.thresholds;
                        ui.heading("CPU / RAM / GPU / Battery");
                        changed |= ui
                            .add(
                                egui::Slider::new(&mut th.cpu_warn, 10.0..=100.0)
                                    .text("CPU warn %"),
                            )
                            .changed();
                        changed |= ui
                            .add(
                                egui::Slider::new(&mut th.cpu_crit, 10.0..=100.0)
                                    .text("CPU crit %"),
                            )
                            .changed();
                        changed |= ui
                            .add(
                                egui::Slider::new(&mut th.temp_warn, 20.0..=110.0)
                                    .text("CPU temp warn °C"),
                            )
                            .changed();
                        changed |= ui
                            .add(
                                egui::Slider::new(&mut th.temp_crit, 20.0..=110.0)
                                    .text("CPU temp crit °C"),
                            )
                            .changed();
                        changed |= ui
                            .add(
                                egui::Slider::new(&mut th.ram_warn, 10.0..=100.0)
                                    .text("RAM warn %"),
                            )
                            .changed();
                        changed |= ui
                            .add(
                                egui::Slider::new(&mut th.ram_crit, 10.0..=100.0)
                                    .text("RAM crit %"),
                            )
                            .changed();
                        changed |= ui
                            .add(
                                egui::Slider::new(&mut th.gpu_warn, 10.0..=100.0)
                                    .text("GPU warn %"),
                            )
                            .changed();
                        changed |= ui
                            .add(
                                egui::Slider::new(&mut th.gpu_crit, 10.0..=100.0)
                                    .text("GPU crit %"),
                            )
                            .changed();
                        changed |= ui
                            .add(
                                egui::Slider::new(&mut th.gpu_temp_warn, 20.0..=110.0)
                                    .text("GPU temp warn °C"),
                            )
                            .changed();
                        changed |= ui
                            .add(
                                egui::Slider::new(&mut th.gpu_temp_crit, 20.0..=110.0)
                                    .text("GPU temp crit °C"),
                            )
                            .changed();
                        changed |= ui
                            .add(
                                egui::Slider::new(&mut th.bat_low_warn, 1.0..=100.0)
                                    .text("Battery low warn %"),
                            )
                            .changed();
                        changed |= ui
                            .add(
                                egui::Slider::new(&mut th.bat_low_crit, 1.0..=100.0)
                                    .text("Battery low crit %"),
                            )
                            .changed();
                    })
                }
                SettingsTab::Profiles => {
                    card(ui, "Smart mode", theme::CHART[0], |ui| {
                        let discharging = self.discharging();
                        changed |= smart::controls(ui, &mut self.config.smart_mode, discharging);
                    });
                    card(ui, "Saved profiles", theme::CHART[1], |ui| {
                        let mut activate_id: Option<String> = None;
                        for p in &self.profiles.profiles {
                            ui.horizontal(|ui| {
                                let active = p.id == self.profiles.active_id;
                                let (dot, _) =
                                    ui.allocate_exact_size(Vec2::splat(12.), egui::Sense::hover());
                                ui.painter().circle_filled(
                                    dot.center(),
                                    4.,
                                    if active {
                                        theme::PINK
                                    } else {
                                        Color32::from_gray(82)
                                    },
                                );
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(&p.name)
                                            .font(theme::heading(14.))
                                            .color(if active { theme::PINK } else { theme::TEXT }),
                                    )
                                    .truncate(),
                                );
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if ui.button("Apply").clicked() {
                                            activate_id = Some(p.id.clone());
                                        }
                                    },
                                );
                            });
                        }
                        if let Some(id) = activate_id {
                            self.activate_profile(&id);
                        }
                        ui.separator();
                        ui.label("Save current configuration as profile:");
                        ui.horizontal(|ui| {
                            ui.text_edit_singleline(&mut self.new_profile_name);
                            if ui.button("Save Profile").clicked() {
                                let name = self.new_profile_name.clone();
                                self.save_current_as_profile(name);
                            }
                        });
                    });
                }
            });

        if changed {
            self.apply_and_save_config();
        }
        if self.view == ViewMode::Settings && self.motion.phase >= 0.99 {
            let height =
                (top + scroll.content_size.y + if self.status_msg.is_some() { 37. } else { 15. })
                    .ceil()
                    .clamp(240., 620.);
            if self.settings_height != height {
                self.settings_height = height;
                ctx.request_repaint();
            }
        }
        if let Some(msg) = &self.status_msg {
            ui.label(RichText::new(msg).size(11.0).color(Color32::LIGHT_GREEN));
        }
    }
}

impl eframe::App for MomoApp {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.0, 0.0, 0.0, 0.0]
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.process_tray(ctx);
        let instant = std::time::Instant::now();
        if self.timer.tick(instant) {
            if self.timer.sound {
                crate::chime::ring();
            }
            self.alarm_until = ctx.input(|i| i.time) + 9.;
            self.banner.clear();
        }
        if self.timer.running() {
            ctx.request_repaint_after(self.timer.remaining(instant));
        }
        if self.hide_after_init {
            self.frames_rendered += 1;
            if self.frames_rendered >= 2 {
                self.hide_after_init = false;
                ctx.send_viewport_cmd(ViewportCommand::Visible(false));
            } else {
                ctx.request_repaint();
            }
            return;
        }
        let start_media = || crate::media::Media::start(ctx.clone());
        if !self.visible {
            self.feed = None;
            self.banner.clear();
            update_media(&mut self.media, false, false, start_media);
            return;
        }
        #[cfg(target_os = "linux")]
        if self
            .above_watch
            .as_ref()
            .is_some_and(|w| w.lost(self.config.widget_mode))
            && self.config.always_on_top
        {
            self.level_pending = true;
        }
        if std::mem::take(&mut self.level_pending) {
            #[cfg(target_os = "linux")]
            if let Some(w) = &self.above_watch {
                w.widget(self.config.widget_mode);
            }
            let level = if self.config.always_on_top {
                egui::WindowLevel::AlwaysOnTop
            } else {
                egui::WindowLevel::Normal
            };
            ctx.send_viewport_cmd(ViewportCommand::WindowLevel(level));
        }
        let (now, hover, focus, escape) = ctx.input(|i| {
            (
                i.time,
                i.pointer
                    .hover_pos()
                    .is_some_and(|p| i.screen_rect().contains(p)),
                i.focused,
                i.key_pressed(egui::Key::Escape),
            )
        });
        let scale = ctx.pixels_per_point();
        if now >= self.next_screen || self.scale != scale {
            self.scale = scale;
            self.screen = platform::primary(scale);
            self.next_screen = now + 5.;
            self.position = None;
        }
        let was_covered = self.covered;
        let selected = self.config.smart_mode;
        let fullscreen = if selected == SmartMode::Auto || smart::quiet(selected) {
            Full::Hidden
        } else {
            self.fullscreen_choice()
        };
        let enabled = fullscreen != Full::Visible;
        if now >= self.next_cover {
            self.next_cover = now + 0.25;
            #[cfg(windows)]
            {
                self.covered = platform::covered(self.hwnd);
            }
            #[cfg(target_os = "linux")]
            {
                self.covered = self.plasma.covers(self.screen)
                    || self
                        .above_watch
                        .as_ref()
                        .and_then(|w| w.fullscreen(self.screen, self.scale))
                        .unwrap_or(false);
            }
        }
        ctx.request_repaint_after(Duration::from_millis(250));
        let passive = self.covered && enabled;
        let full_peek = self.covered && fullscreen == Full::Peek;
        if passive && self.view != ViewMode::Compact {
            self.set_view(ctx, ViewMode::Compact);
        }
        if was_covered != self.covered {
            self.visibility.wake(now);
        }
        if !passive || full_peek {
            self.collect(now);
        }
        let mode = smart::resolve(selected, self.covered, self.discharging());
        let quiet = smart::quiet(mode);
        if self.config.show_notifications && !quiet {
            self.feed
                .get_or_insert_with(|| crate::notices::Feed::start(ctx));
        } else if self.feed.take().is_some() || quiet {
            self.banner.clear();
        }
        if let Some(feed) = &mut self.feed {
            let eligible = (self.covered || !self.timer.done() || now >= self.alarm_until)
                && banner_eligible(self.view, self.covered, &self.charge, now);
            feed.poll(&mut self.banner, now, eligible);
        }
        let hide = platform::suppress(
            fullscreen == Full::Hidden,
            self.covered,
            self.banner.active(now),
        );
        let probe =
            self.config.alt_bypass || full_peek || self.config.hide_behavior == HideBehavior::Avoid;
        #[cfg(target_os = "linux")]
        let sample = if probe && !hide {
            self.above_watch.as_ref().and_then(|w| w.pointer_alt())
        } else {
            None
        };
        #[cfg(windows)]
        let sample = if probe && !hide {
            platform::pointer_alt(self.hwnd)
        } else {
            None
        };
        #[cfg(not(any(windows, target_os = "linux")))]
        let sample: Option<(Pos2, bool)> = None;
        let local = sample.map(|(p, _)| Pos2::new(p.x / scale, p.y / scale));
        let alt = self.config.alt_bypass && sample.is_some_and(|(_, alt)| alt);
        let hover = if passive || alt { false } else { hover };
        let pass = passive || alt;
        if alt || full_peek || self.config.hide_behavior == HideBehavior::Avoid {
            ctx.request_repaint_after(Duration::from_millis(50));
        }
        #[cfg(target_os = "linux")]
        if let Some(w) = &self.above_watch {
            // Keep the empty shape between banners; remap back only on fullscreen exit.
            let layer = passive && (!hide || self.banner_layer);
            if layer != self.banner_layer && w.banner_layer(layer).is_some() {
                self.banner_layer = layer;
                self.position = None;
                self.level_pending = true;
            }
        }
        // Never let a transient alert intercept clicks intended for a game.
        if self.bypass != pass || hide != self.suppressed {
            self.bypass = pass;
            ctx.send_viewport_cmd(ViewportCommand::MousePassthrough(pass));
        }
        if hide != self.suppressed {
            self.suppressed = hide;

            #[cfg(target_os = "linux")]
            if let Some(w) = &self.above_watch {
                w.mask(hide);
            }
            if !hide {
                self.level_pending = true;
            }
            ctx.request_repaint();
        }
        // Leave the event loop alive to receive banners without mapping or focusing a new window.
        let wants_media = mode != SmartMode::Presentation
            && (self.view == ViewMode::Popup
                || (self.view == ViewMode::Compact
                    && self.config.compact_music
                    && mode == SmartMode::Off));
        update_media(&mut self.media, !hide, wants_media, start_media);
        if hide {
            self.hover_since = None;
            return;
        }
        let dt = (now - self.previous_frame.replace(now).unwrap_or(now)).clamp(0., 0.08) as f32;
        self.mix = smooth((now - self.sample_at) as f32 / 0.32);
        if hover {
            self.hover_since.get_or_insert(now);
        } else {
            self.hover_since = None;
            self.hover_blocked = false;
        }
        if escape
            || (self.view == ViewMode::Popup
                && !self.pinned
                && ((self.focused && !focus) || (self.hover_open && !hover)))
        {
            self.set_view(ctx, ViewMode::Compact);
        } else if self.view == ViewMode::Compact
            && !self.visibility.peek
            && self.config.hide_behavior != HideBehavior::Avoid
            && hover
            && !passive
            && !self.banner.active(now)
            && !self.timer.done()
            && !quiet
            && mode != SmartMode::Work
            && self.config.hover_to_expand
            && !self.hover_blocked
            && !ctx.input(|i| i.pointer.any_down())
        {
            self.set_view(ctx, ViewMode::Popup);
            self.hover_open = true;
        }
        self.focused = focus;
        let bat = &self.raw.battery;
        let pop = !self.timer.done()
            && !passive
            && !self.banner.active(now)
            && !self.history.0.is_empty()
            && self.charge.update(
                bat.present && bat.status.eq_ignore_ascii_case("Charging"),
                now,
            );
        let base = mascot::classify(&self.raw, &self.config);
        let music = self.media.as_ref().and_then(crate::media::Media::music);
        if self.clock_tick != now as u64 {
            self.clock = platform::clock();
            self.clock_tick = now as u64;
        }
        let night = self.clock.get(..2).is_some_and(|h| h < "05" || h == "23");
        let compact = self.view == ViewMode::Compact;
        let animate_face = self.config.show_mascot && self.config.persona != Persona::Minimal;
        let cute = animate_face && self.config.persona == Persona::Cute;
        let resting = compact
            && animate_face
            && !hover
            && self.idle.check(
                now,
                #[cfg(target_os = "linux")]
                self.above_watch.as_ref(),
            );
        let pet = cute && self.companion.happy(now);
        let greeting = animate_face && compact && self.hover_since.is_some_and(|t| now - t < 0.65);
        let mood = crate::companion::resolve(
            base,
            resting,
            music.is_some(),
            pop,
            pet || greeting || self.timer.done(),
        );
        self.face_mood = mood;
        let mut bubble = None;
        if mode == SmartMode::Off && compact && cute && self.config.speech_bubbles {
            let signal = if mood == Mood::Happy { base } else { mood };
            self.companion.observe(now, signal, music.is_some(), night);
            bubble = self.companion.bubble(now);
        }
        let screen = self.screen.unwrap_or_else(|| {
            egui::Rect::from_min_size(
                Pos2::ZERO,
                ctx.input(|i| i.viewport().monitor_size)
                    .unwrap_or(Vec2::new(1280., 720.)),
            )
        });

        self.beat.step(music.unwrap_or_default(), dt, 24., 0.76);
        if music.is_some() {
            let since = self.music_since.get_or_insert(now);
            if self.view == ViewMode::Compact && hover && !pop && !self.timer.active() {
                if ctx.input(|i| i.pointer.button_clicked(egui::PointerButton::Middle)) {
                    *since = if self.music_pill { now - 7. } else { now };
                }
                if ctx.input(|i| i.raw_scroll_delta.y != 0.) {
                    *since = now - 0.2;
                    if let Some(media) = &self.media {
                        media.scroll(ctx);
                    }
                }
            }
            self.music_pill = (now - *since) % 12. < 7.;
        } else {
            self.music_since = None;
            self.music_pill = false;
        }
        let mut width = 30. + if self.config.show_mascot { 36. } else { 0. };
        if self.config.show_clock {
            width += 22. + theme::slot(ctx, "00:00").x;
        }
        for (i, (label, value, _)) in self.pill_values().into_iter().enumerate() {
            width += theme::measure(ctx, label, theme::heading(11.)).x
                + theme::slot(ctx, value).x
                + 4.
                + if i == 0 { 0. } else { 16. };
        }
        let pill = ((width / 4.).ceil() * 4.).max(if music.is_some() { 300. } else { 150. });

        let notice = compact && !pop && self.banner.active(now);
        if notice {
            bubble = None;
        }
        let baseline = if pop { pill.max(230.) + 64. } else { pill };
        let extra = bubble.map_or(0., |(text, alpha)| {
            (theme::measure(ctx, text, theme::heading(12.)).x + 26.) * alpha
        });
        if baseline + extra > screen.width() - 16. {
            bubble = None;
        }
        let mut target = match self.view {
            ViewMode::Compact if self.timer.active() && !notice && !pop => {
                bubble = None;
                if self.timer.done() {
                    Vec2::new(282., 56.)
                } else {
                    Vec2::new(if self.config.show_mascot { 194. } else { 158. }, 44.)
                }
            }
            ViewMode::Compact if notice => Vec2::new((pill + 54.).clamp(320., 490.), 64.),
            ViewMode::Compact => Vec2::new(
                baseline + if bubble.is_some() { extra } else { 0. },
                if pop { 54. } else { 44. },
            ),
            ViewMode::Popup => {
                let limit = (screen.height() * 0.8).clamp(494., 680.);
                Vec2::new(482., self.page_heights[self.page_index].min(limit))
            }
            ViewMode::Settings => Vec2::new(520., self.settings_height),
        }
        .min(screen.size() - Vec2::splat(16.));
        let (pointer, down) = ctx.input(|i| (i.pointer.hover_pos(), i.pointer.primary_down()));
        let bounds = ctx.screen_rect();
        let top_offset = ctx
            .input(|i| i.viewport().inner_rect)
            .map_or(0., |r| r.top() - screen.top());
        let centered = self.config.ui_mode == UiMode::DynamicIsland;
        let near = avoid_near(local, bounds, target, centered, top_offset);
        let over = if full_peek {
            local.is_some_and(|p| bounds.contains(p))
        } else {
            hover
        };
        let avoid = self.config.hide_behavior == HideBehavior::Avoid && !self.covered;
        // Hold the top edge throughout a reveal. Recomputing it from window-local
        // pointer Y would move the window back and forth under a stationary mouse.
        self.edge_reveal = compact && over && (self.visibility.peek || self.edge_reveal);
        let peek = self.visibility.update(
            now,
            crate::visibility::Input {
                delay: self.config.hide_delay_secs.clamp(1, 30) as f64,
                hover: over,
                reveal: self.config.reveal_on_hover,
                near,
                avoid,
                force: full_peek,
                keep: !compact
                    || notice
                    || pop
                    || self.timer.done()
                    || (!full_peek
                        && (self.covered || self.config.hide_behavior == HideBehavior::Always))
                    || (down && !self.visibility.peek),
            },
        );
        if peek {
            target = Vec2::new(64., 12.);
            bubble = None;
        }
        self.motion.advance(!compact, dt);
        let pressed = down && compact;
        let size = self
            .motion
            .resize(target, dt, pressed && !peek)
            .max(Vec2::new(64., 12.))
            .min(screen.size() - Vec2::splat(16.))
            .round();
        let moving = size != target.round()
            || self.motion.phase != if compact { 0. } else { 1. }
            || self.motion.press.x.abs() > 0.002;
        let origin = Pos2::new(30. + 10. * self.motion.phase, 22. + 12. * self.motion.phase);
        if animate_face {
            self.motion.face.dancing = music.is_some();
            self.motion.face.night = night;
            self.motion
                .face
                .tick(now, dt, pointer.map(|p| p - origin), mood, pressed);
        }
        let key = (size.x as u32, size.y as u32);
        if self.last_resize != Some(key) {
            self.last_resize = Some(key);
            ctx.send_viewport_cmd(ViewportCommand::InnerSize(size));
        }
        if self.config.ui_mode == UiMode::DynamicIsland || self.needs_onscreen_pos {
            let pos = Pos2::new(
                screen.center().x - size.x / 2.,
                screen.top()
                    + if self.edge_reveal {
                        0.
                    } else {
                        7. * ((size.y - 12.) / 32.).clamp(0., 1.)
                    },
            );
            if self.position != Some(pos) || self.needs_onscreen_pos {
                ctx.send_viewport_cmd(ViewportCommand::OuterPosition(pos));
                self.position = Some(pos);
            }
            self.needs_onscreen_pos = false;
        } else {
            self.position = None;
        }
        let alert = match base {
            Mood::Hot(true) | Mood::Low => Some(parse_hex_color(
                &self.config.critical_color,
                Color32::LIGHT_RED,
            )),
            Mood::Hot(false) => Some(parse_hex_color(&self.config.warning_color, Color32::GOLD)),
            _ => None,
        };
        let strength = self
            .motion
            .glow
            .step(if alert.is_some() { 1. } else { 0. }, dt, 16., 1.)
            .clamp(0., 1.);
        let pulse = 0.74 + 0.23 * (now as f32 * 4.).sin();
        let target_color = alert.unwrap_or(Color32::from_rgb(144, 186, 223));
        let accent = self
            .motion
            .accent
            .unwrap_or(target_color)
            .lerp_to_gamma(target_color, 1. - (-dt * 16.).exp());
        self.motion.accent = Some(accent);
        let amount = if self.view == ViewMode::Settings {
            0.
        } else {
            (strength * pulse + 0.28 * self.motion.press.x).clamp(0., 1.)
        };
        let stroke = Stroke::new(
            1. + amount,
            Color32::from_gray(51).lerp_to_gamma(accent, amount),
        );
        let phase = self.motion.phase;
        let radius = CornerRadius::same(
            (22. + 7. * (phase * std::f32::consts::PI).sin() + if pop && compact { 5. } else { 0. })
                as u8,
        );
        let show_bar = compact && (phase < 0.24 || size.y < 62.);
        if alt {
            return;
        }
        if compact && (peek || ctx.screen_rect().height() < 32.) {
            let rect = ctx.screen_rect();
            let p = ctx.layer_painter(egui::LayerId::background());
            p.rect_filled(rect, rect.height() * 0.5, theme::BG);
            let eyes = self.config.show_mascot && self.config.peek_style == PeekStyle::Eyes;
            crate::peek::paint(
                &p,
                rect,
                eyes,
                base,
                self.motion.face.shut,
                music,
                self.timer.progress(instant),
                now,
            );
            if !passive && ctx.input(|i| i.pointer.primary_pressed()) {
                self.set_view(ctx, ViewMode::Popup);
            }
            if !passive && ctx.input(|i| i.pointer.secondary_pressed()) {
                self.set_view(ctx, ViewMode::Settings);
            }
            if moving || over || music.is_some() {
                ctx.request_repaint_after(Duration::from_millis(16));
            } else if eyes {
                ctx.request_repaint_after(Duration::from_millis(
                    self.motion.face.wake_ms(now, 125),
                ));
            }
            return;
        }
        let frame = egui::Frame::NONE
            .fill(theme::BG)
            .stroke(stroke)
            .corner_radius(radius)
            .inner_margin(if show_bar {
                Margin::symmetric(13, 3)
            } else {
                Margin::symmetric(16, 10)
            });
        egui::CentralPanel::default().frame(frame).show(ctx, |ui| {
            if amount > 0.01 {
                let c = accent;
                ui.painter().rect_stroke(
                    ctx.screen_rect(),
                    radius,
                    Stroke::new(6_f32, c.linear_multiply(amount * 0.18)),
                    egui::StrokeKind::Inside,
                );
            }
            // Isolate child layout: oversized content must not grow the animated frame.
            let mut content =
                ui.new_child(egui::UiBuilder::new().max_rect(ui.available_rect_before_wrap()));
            let ui = &mut content;
            ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
            ui.set_clip_rect(ui.clip_rect().intersect(ctx.screen_rect().shrink(3.)));
            if show_bar {
                self.compact(ctx, ui, pop, bubble, baseline, notice);
            } else {
                if compact {
                    ui.disable();
                }
                ui.multiply_opacity(smooth((ctx.screen_rect().height() - 40.) / 32.));
                if self.last_card == ViewMode::Settings {
                    ui.multiply_opacity(self.motion.fade(0.19));
                    self.render_settings(ctx, ui);
                } else {
                    self.render_popup(ctx, ui, mood);
                }
            }
        });
        let ms = crate::animation::frame_ms(
            moving || hover || pet || bubble.is_some(),
            self.mix < 1.
                || pop
                || notice
                || (self.timer.done() && now < self.alarm_until)
                || alert.is_some()
                || (animate_face && self.motion.face.active),
            animate_face,
            self.config.battery_saver || smart::saver(mode),
        );
        let ms = if animate_face {
            self.motion.face.wake_ms(now, ms)
        } else {
            ms
        };
        ctx.request_repaint_after(Duration::from_millis(ms));
    }
}

fn avoid_near(
    local: Option<Pos2>,
    bounds: egui::Rect,
    target: Vec2,
    centered: bool,
    top_offset: f32,
) -> bool {
    // Compare against the expanded footprint, not the shrinking window.
    // egui hover disappears when the pill shrinks, so only trust native samples.
    local.is_some_and(|p| {
        let x = if centered {
            p.x - bounds.center().x
        } else {
            p.x - 32.
        };
        let in_width = if centered {
            x.abs() <= target.x * 0.5 + 6.
        } else {
            p.x >= -6. && p.x <= target.x + 6.
        };
        let y = if centered { p.y + top_offset - 7. } else { p.y };
        in_width && x.abs() > 32. && (-7. ..=target.y + 6.).contains(&y)
    })
}

#[test]
fn avoid_keeps_full_pill_without_native_sample() {
    use crate::visibility::{Input, Visibility};
    let mut visibility = Visibility::default();
    let target = Vec2::new(200., 40.);
    let bounds = egui::Rect::from_min_size(Pos2::ZERO, target);
    let side = Some(Pos2::new(160., 20.));
    let mut update = |now, local, pointer: Option<Pos2>| {
        visibility.update(
            now,
            Input {
                avoid: true,
                hover: pointer.is_some(),
                near: avoid_near(local, bounds, target, true, 7.),
                ..Default::default()
            },
        )
    };
    assert!(update(0., side, None));
    assert!(!update(1., None, side));
    assert!(!update(2., None, None));
}
