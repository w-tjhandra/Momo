use crate::tray::{spawn_tray, TrayCommand, TrayHandle};
use crate::win_taskbar::{spawn_taskbar, TaskbarHandle};
use eframe::egui::{
    self, Color32, CornerRadius, Margin, Pos2, RichText, Stroke, Vec2, ViewportCommand,
};
use momo_core::profiles::{self, ProfileEntry, ProfilesStore};
use momo_core::{
    launch_system_monitor, load_config, save_config, CompactItem, EngineConfig, MemoryUnit,
    MomoEngine, PopupGroup, Visibility,
};
use std::collections::HashSet;
use std::sync::atomic::{AtomicIsize, Ordering};
use std::sync::Arc;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ViewMode {
    Compact,
    Popup,
    Settings,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SettingsTab {
    General,
    Metrics,
    Thresholds,
    Profiles,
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
    if trimmed.len() == 6 {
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
    taskbar: TaskbarHandle,
    #[allow(dead_code)]
    eframe_hwnd: Arc<AtomicIsize>,
    taskbar_mode: bool,
    hide_after_init: bool,
    frames_rendered: u32,
    needs_onscreen_pos: bool,
    view: ViewMode,
    settings_tab: SettingsTab,
    visible: bool,
    always_on_top: bool,
    expanded_groups: HashSet<String>,
    compact_items: Vec<CompactItem>,
    popup_groups: Vec<PopupGroup>,
    new_profile_name: String,
    last_resize: Option<(u32, u32)>,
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
    ) -> Self {
        let mut config = load_config();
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
        let tray = spawn_tray(
            cc.egui_ctx.clone(),
            tray_profiles,
            Arc::clone(&eframe_hwnd),
        );
        let taskbar_mode = cfg!(windows) && !force_floating && config.windows_taskbar_embed;
        let taskbar = spawn_taskbar(
            cc.egui_ctx.clone(),
            tray.tx.clone(),
            Arc::clone(&eframe_hwnd),
            taskbar_mode,
        );

        let mut engine_raw = MomoEngine::new();
        engine_raw.configure(config.clone());
        engine_raw.set_popup_open(false);
        engine_raw.start();
        let engine = Arc::new(engine_raw);

        let ctx_cb = cc.egui_ctx.clone();
        let engine_weak = Arc::downgrade(&engine);
        let taskbar_cb = taskbar.clone();
        engine.set_callback(move || {
            if let Some(eng) = engine_weak.upgrade() {
                if let Ok(items) = serde_json::from_str::<Vec<CompactItem>>(&eng.compact_json()) {
                    taskbar_cb.update_items(items);
                }
            }
            ctx_cb.request_repaint();
        });
        engine.refresh_now();

        let mut expanded_groups = HashSet::new();
        expanded_groups.insert("cpu".into());
        expanded_groups.insert("ram".into());
        expanded_groups.insert("gpu".into());

        // Apply sleek dark translucent theme defaults.
        let mut visuals = egui::Visuals::dark();
        visuals.window_fill = Color32::from_rgba_unmultiplied(20, 24, 30, 232);
        visuals.panel_fill = Color32::from_rgba_unmultiplied(20, 24, 30, 232);
        visuals.widgets.noninteractive.bg_fill = Color32::from_rgba_unmultiplied(30, 35, 44, 220);
        cc.egui_ctx.set_visuals(visuals);

        let start_hidden = start_minimized || taskbar_mode;

        Self {
            engine,
            config,
            profiles,
            tray,
            taskbar,
            eframe_hwnd,
            taskbar_mode,
            hide_after_init: start_hidden,
            frames_rendered: 0,
            needs_onscreen_pos: start_hidden,
            view: ViewMode::Compact,
            settings_tab: SettingsTab::General,
            visible: !start_hidden,
            always_on_top: true,
            expanded_groups,
            compact_items: Vec::new(),
            popup_groups: Vec::new(),
            new_profile_name: String::new(),
            last_resize: None,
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
        if self.taskbar_mode && next == ViewMode::Compact {
            // In taskbar mode, returning from popup/settings hides the flyout window
            // because the live bar stays embedded above the Windows taskbar.
            self.view = ViewMode::Compact;
            self.engine.set_popup_open(false);
            self.visible = false;
            self.hide_after_init = false;
            ctx.send_viewport_cmd(ViewportCommand::Visible(false));
            self.last_resize = None;
            return;
        }

        self.hide_after_init = false;
        self.view = next;
        self.engine
            .set_popup_open(matches!(next, ViewMode::Popup));
        self.visible = true;
        if self.taskbar_mode {
            let (w, h) = match next {
                ViewMode::Popup => (360.0, 480.0),
                ViewMode::Settings => (500.0, 520.0),
                ViewMode::Compact => (460.0, 38.0),
            };
            ctx.send_viewport_cmd(ViewportCommand::InnerSize(Vec2::new(w, h)));
            if let Some((x, y)) = self.taskbar.popup_anchor_logical(w, h) {
                ctx.send_viewport_cmd(ViewportCommand::OuterPosition(Pos2::new(x, y)));
            } else if self.needs_onscreen_pos {
                ctx.send_viewport_cmd(ViewportCommand::OuterPosition(Pos2::new(120.0, 120.0)));
            }
            self.needs_onscreen_pos = false;
        } else if self.needs_onscreen_pos {
            ctx.send_viewport_cmd(ViewportCommand::OuterPosition(Pos2::new(120.0, 120.0)));
            self.needs_onscreen_pos = false;
        }
        ctx.send_viewport_cmd(ViewportCommand::Visible(true));
        ctx.send_viewport_cmd(ViewportCommand::Focus);
        self.last_resize = None;
    }

    fn set_taskbar_mode(&mut self, ctx: &egui::Context, enabled: bool) {
        if !cfg!(windows) {
            return;
        }
        self.config.windows_taskbar_embed = enabled;
        self.taskbar_mode = enabled;
        self.taskbar.set_enabled(enabled);
        if enabled {
            self.taskbar.update_items(self.compact_items.clone());
            if self.view == ViewMode::Compact {
                self.visible = false;
                ctx.send_viewport_cmd(ViewportCommand::Visible(false));
            }
        } else {
            self.set_view(ctx, ViewMode::Compact);
        }
        self.apply_and_save_config();
    }

    fn toggle_metric_pin(&mut self, metric_id: &str) {
        if let Some(pos) = self.config.pinned_metrics.iter().position(|p| p == metric_id) {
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
                    if self.taskbar_mode {
                        self.taskbar_mode = false;
                        self.config.windows_taskbar_embed = false;
                        self.taskbar.set_enabled(false);
                        self.apply_and_save_config();
                        self.set_view(ctx, ViewMode::Compact);
                    } else {
                        self.hide_after_init = false;
                        self.visible = !self.visible;
                        if self.visible && self.needs_onscreen_pos {
                            ctx.send_viewport_cmd(ViewportCommand::OuterPosition(Pos2::new(
                                120.0, 120.0,
                            )));
                            self.needs_onscreen_pos = false;
                        }
                        ctx.send_viewport_cmd(ViewportCommand::Visible(self.visible));
                        if self.visible {
                            ctx.send_viewport_cmd(ViewportCommand::Focus);
                        }
                    }
                }
                TrayCommand::TogglePopup => {
                    if self.visible && self.view == ViewMode::Popup {
                        self.set_view(ctx, ViewMode::Compact);
                    } else {
                        self.set_view(ctx, ViewMode::Popup);
                    }
                }
                TrayCommand::OpenSettings => {
                    self.set_view(ctx, ViewMode::Settings);
                }
                TrayCommand::ToggleTaskbarMode => {
                    let next = !self.taskbar_mode;
                    self.set_taskbar_mode(ctx, next);
                }
                TrayCommand::ActivateProfile(id) => {
                    self.activate_profile(&id);
                    if self.taskbar_mode && self.view == ViewMode::Compact && !self.visible {
                        ctx.send_viewport_cmd(ViewportCommand::Visible(false));
                    }
                }
                TrayCommand::OpenSystemMonitor => {
                    launch_system_monitor();
                }
                TrayCommand::Quit => {
                    self.taskbar.shutdown();
                    ctx.send_viewport_cmd(ViewportCommand::Close);
                }
            }
        }
    }

    fn pull_snapshots(&mut self) {
        if let Ok(items) = serde_json::from_str::<Vec<CompactItem>>(&self.engine.compact_json()) {
            self.compact_items = items;
        }
        if self.view == ViewMode::Popup {
            if let Ok(groups) = serde_json::from_str::<Vec<PopupGroup>>(&self.engine.popup_json()) {
                self.popup_groups = groups;
            }
        }
    }

    fn ensure_size(&mut self, ctx: &egui::Context, w: f32, h: f32) {
        let key = (w.round() as u32, h.round() as u32);
        if self.last_resize != Some(key) {
            self.last_resize = Some(key);
            ctx.send_viewport_cmd(ViewportCommand::InnerSize(Vec2::new(w, h)));
        }
    }

    fn render_compact_bar(&mut self, ctx: &egui::Context, ui: &mut egui::Ui) {
        let mut wanted_w = 180.0f32;
        ui.horizontal_centered(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;

            let drag_rect = ui
                .add(
                    egui::Label::new(
                        RichText::new("Momo")
                            .strong()
                            .size(12.5)
                            .color(Color32::from_rgb(125, 211, 252)),
                    )
                    .sense(egui::Sense::drag()),
                );
            if drag_rect.drag_started() {
                ctx.send_viewport_cmd(ViewportCommand::StartDrag);
            }

            if self.compact_items.is_empty() {
                ui.label(RichText::new("...").size(12.0).color(Color32::GRAY));
            } else {
                for (idx, item) in self.compact_items.iter().enumerate() {
                    if idx > 0 && !item.hide_separator {
                        ui.label(
                            RichText::new("|")
                                .size(11.0)
                                .color(Color32::from_gray(95)),
                        );
                    }
                    if !item.label.is_empty() {
                        ui.label(
                            RichText::new(format!("{}:", item.label))
                                .size(11.5)
                                .color(Color32::from_gray(180)),
                        );
                    }
                    if !item.segments.is_empty() {
                        for (sidx, seg) in item.segments.iter().enumerate() {
                            if sidx > 0 {
                                ui.label(
                                    RichText::new("·")
                                        .size(11.0)
                                        .color(Color32::from_gray(120)),
                                );
                            }
                            let col = if seg.color.is_empty() {
                                Color32::from_gray(238)
                            } else {
                                parse_hex_color(&seg.color, Color32::from_gray(238))
                            };
                            ui.label(
                                RichText::new(&seg.text)
                                    .monospace()
                                    .size(11.5)
                                    .color(col),
                            );
                        }
                    } else {
                        let col = if item.color.is_empty() {
                            Color32::from_gray(238)
                        } else {
                            parse_hex_color(&item.color, Color32::from_gray(238))
                        };
                        ui.label(
                            RichText::new(&item.value)
                                .monospace()
                                .size(11.5)
                                .color(col),
                        );
                    }
                }
            }

            ui.separator();

            if ui
                .small_button("▾")
                .on_hover_text("Open detailed popup")
                .clicked()
            {
                self.set_view(ctx, ViewMode::Popup);
            }
            if ui
                .small_button("⚙")
                .on_hover_text("Settings")
                .clicked()
            {
                self.set_view(ctx, ViewMode::Settings);
            }
            let pin_txt = if self.always_on_top { "●" } else { "○" };
            if ui
                .small_button(pin_txt)
                .on_hover_text("Toggle always-on-top")
                .clicked()
            {
                self.always_on_top = !self.always_on_top;
                let level = if self.always_on_top {
                    egui::WindowLevel::AlwaysOnTop
                } else {
                    egui::WindowLevel::Normal
                };
                ctx.send_viewport_cmd(ViewportCommand::WindowLevel(level));
            }
            if ui
                .small_button("×")
                .on_hover_text("Quit Momo")
                .clicked()
            {
                self.taskbar.shutdown();
                ctx.send_viewport_cmd(ViewportCommand::Close);
            }

            wanted_w = (ui.min_rect().width() + 22.0).clamp(240.0, 1200.0);
        });
        self.ensure_size(ctx, wanted_w, 38.0);
    }

    fn render_popup(&mut self, ctx: &egui::Context, ui: &mut egui::Ui) {
        self.ensure_size(ctx, 360.0, 480.0);
        ui.vertical(|ui| {
            // Header
            ui.horizontal(|ui| {
                let title = ui
                    .add(
                        egui::Label::new(
                            RichText::new("Momo")
                                .strong()
                                .size(15.0)
                                .color(Color32::from_rgb(125, 211, 252)),
                        )
                        .sense(egui::Sense::drag()),
                    );
                if title.drag_started() {
                    ctx.send_viewport_cmd(ViewportCommand::StartDrag);
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let back_label = if self.taskbar_mode { "Hide" } else { "▴ Bar" };
                    if ui.small_button(back_label).clicked() {
                        self.set_view(ctx, ViewMode::Compact);
                    }
                    if ui
                        .small_button("⚙")
                        .on_hover_text("Settings")
                        .clicked()
                    {
                        self.set_view(ctx, ViewMode::Settings);
                    }
                    if ui
                        .small_button("Monitor")
                        .on_hover_text("Open System Monitor / Task Manager")
                        .clicked()
                    {
                        launch_system_monitor();
                    }
                    if ui
                        .small_button("↻")
                        .on_hover_text("Rescan hardware sensors")
                        .clicked()
                    {
                        self.engine.rescan();
                    }
                });
            });

            ui.separator();

            // Accordion groups
            let mut pin_toggle: Option<String> = None;
            egui::ScrollArea::vertical()
                .max_height(390.0)
                .show(ui, |ui| {
                    for g in &self.popup_groups {
                        let expanded = self.expanded_groups.contains(&g.key);
                        let arrow = if expanded { "▾" } else { "▸" };
                        let agg_color = if g.aggregate_color.is_empty() {
                            Color32::from_gray(235)
                        } else {
                            parse_hex_color(&g.aggregate_color, Color32::from_gray(235))
                        };

                        let resp = ui.horizontal(|ui| {
                            let label = format!("{}  {}", arrow, g.group_label);
                            let btn = ui.add(
                                egui::Button::new(RichText::new(label).strong().size(13.0))
                                    .frame(false),
                            );
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    ui.label(
                                        RichText::new(&g.aggregate_value)
                                            .monospace()
                                            .color(agg_color),
                                    );
                                },
                            );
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
                                    ui.label(
                                        RichText::new(&item.label)
                                            .size(12.0)
                                            .color(Color32::from_gray(190)),
                                    );
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            if item.pinnable {
                                                let pin_char = if item.pinned { "★" } else { "☆" };
                                                if ui
                                                    .add(
                                                        egui::Button::new(
                                                            RichText::new(pin_char).size(11.5),
                                                        )
                                                        .frame(false),
                                                    )
                                                    .on_hover_text("Pin/unpin metric to compact bar")
                                                    .clicked()
                                                {
                                                    pin_toggle = Some(item.id.clone());
                                                }
                                            }
                                            let val_col = if item.color.is_empty() {
                                                Color32::from_gray(235)
                                            } else {
                                                parse_hex_color(
                                                    &item.color,
                                                    Color32::from_gray(235),
                                                )
                                            };
                                            ui.label(
                                                RichText::new(&item.value)
                                                    .monospace()
                                                    .size(12.0)
                                                    .color(val_col),
                                            );
                                        },
                                    );
                                });
                            }
                        }
                        ui.separator();
                    }
                });

            if let Some(id) = pin_toggle {
                self.toggle_metric_pin(&id);
            }

            // Profile switcher footer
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
        });
    }

    fn render_settings(&mut self, ctx: &egui::Context, ui: &mut egui::Ui) {
        self.ensure_size(ctx, 500.0, 520.0);
        let mut changed = false;

        ui.horizontal(|ui| {
            let title = ui
                .add(
                    egui::Label::new(
                        RichText::new("Momo Settings")
                            .strong()
                            .size(15.0)
                            .color(Color32::from_rgb(125, 211, 252)),
                    )
                    .sense(egui::Sense::drag()),
                );
            if title.drag_started() {
                ctx.send_viewport_cmd(ViewportCommand::StartDrag);
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.small_button("Done").clicked() {
                    self.set_view(ctx, ViewMode::Compact);
                }
            });
        });

        ui.separator();

        ui.horizontal(|ui| {
            ui.selectable_value(&mut self.settings_tab, SettingsTab::General, "General");
            ui.selectable_value(&mut self.settings_tab, SettingsTab::Metrics, "Metrics");
            ui.selectable_value(
                &mut self.settings_tab,
                SettingsTab::Thresholds,
                "Thresholds",
            );
            ui.selectable_value(&mut self.settings_tab, SettingsTab::Profiles, "Profiles");
        });

        ui.separator();

        egui::ScrollArea::vertical()
            .max_height(415.0)
            .show(ui, |ui| match self.settings_tab {
                SettingsTab::General => {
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
                            .radio_value(&mut self.config.memory_unit, MemoryUnit::GiB, "GiB (1024)")
                            .changed()
                        {
                            changed = true;
                        }
                        if ui
                            .radio_value(&mut self.config.memory_unit, MemoryUnit::GB, "GB (1000)")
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

                    #[cfg(windows)]
                    {
                        let mut embed = self.config.windows_taskbar_embed;
                        if ui
                            .checkbox(&mut embed, "Embed in Windows Taskbar (next to tray icons)")
                            .changed()
                        {
                            self.set_taskbar_mode(ctx, embed);
                        }
                    }

                    if ui
                        .checkbox(&mut self.always_on_top, "Always on top")
                        .changed()
                    {
                        let level = if self.always_on_top {
                            egui::WindowLevel::AlwaysOnTop
                        } else {
                            egui::WindowLevel::Normal
                        };
                        ctx.send_viewport_cmd(ViewportCommand::WindowLevel(level));
                    }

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
                        ui.group(|ui| {
                            ui.horizontal(|ui| {
                                changed |= ui.checkbox(&mut g.enabled, *title).changed();
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if ui.small_button("↓").clicked()
                                            && idx + 1 < order_snapshot.len()
                                        {
                                            move_op = Some((idx, 1));
                                        }
                                        if ui.small_button("↑").clicked() && idx > 0 {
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
                    let th = &mut self.config.thresholds;
                    ui.heading("CPU / RAM / GPU / Disk");
                    changed |= ui
                        .add(egui::Slider::new(&mut th.cpu_warn, 10.0..=100.0).text("CPU warn %"))
                        .changed();
                    changed |= ui
                        .add(egui::Slider::new(&mut th.cpu_crit, 10.0..=100.0).text("CPU crit %"))
                        .changed();
                    changed |= ui
                        .add(egui::Slider::new(&mut th.temp_warn, 20.0..=110.0).text("CPU temp warn °C"))
                        .changed();
                    changed |= ui
                        .add(egui::Slider::new(&mut th.temp_crit, 20.0..=110.0).text("CPU temp crit °C"))
                        .changed();
                    changed |= ui
                        .add(egui::Slider::new(&mut th.ram_warn, 10.0..=100.0).text("RAM warn %"))
                        .changed();
                    changed |= ui
                        .add(egui::Slider::new(&mut th.ram_crit, 10.0..=100.0).text("RAM crit %"))
                        .changed();
                    changed |= ui
                        .add(egui::Slider::new(&mut th.gpu_warn, 10.0..=100.0).text("GPU warn %"))
                        .changed();
                    changed |= ui
                        .add(egui::Slider::new(&mut th.gpu_crit, 10.0..=100.0).text("GPU crit %"))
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
                }
                SettingsTab::Profiles => {
                    let mut activate_id: Option<String> = None;
                    for p in &self.profiles.profiles {
                        ui.horizontal(|ui| {
                            let active = p.id == self.profiles.active_id;
                            let txt = if active {
                                format!("● {}", p.name)
                            } else {
                                format!("○ {}", p.name)
                            };
                            ui.label(RichText::new(txt).strong());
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
                }
            });

        if changed {
            self.apply_and_save_config();
        }
        if let Some(msg) = &self.status_msg {
            ui.label(RichText::new(msg).size(11.0).color(Color32::LIGHT_GREEN));
        }
    }
}

impl Drop for MomoApp {
    fn drop(&mut self) {
        self.taskbar.shutdown();
    }
}

impl eframe::App for MomoApp {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.0, 0.0, 0.0, 0.0]
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let _ = self.eframe_hwnd.load(Ordering::Relaxed);
        self.process_tray(ctx);
        self.pull_snapshots();

        if self.hide_after_init {
            self.frames_rendered = self.frames_rendered.saturating_add(1);
            if self.frames_rendered >= 2 {
                self.hide_after_init = false;
                self.visible = false;
                ctx.send_viewport_cmd(ViewportCommand::Visible(false));
            } else {
                ctx.request_repaint();
            }
        }

        let frame = egui::Frame::NONE
            .fill(Color32::from_rgba_unmultiplied(18, 22, 28, 232))
            .stroke(Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(148, 163, 184, 58)))
            .corner_radius(CornerRadius::same(if self.view == ViewMode::Compact {
                12
            } else {
                10
            }))
            .inner_margin(Margin::same(if self.view == ViewMode::Compact {
                8
            } else {
                12
            }));

        egui::CentralPanel::default().frame(frame).show(ctx, |ui| {
            match self.view {
                ViewMode::Compact => self.render_compact_bar(ctx, ui),
                ViewMode::Popup => self.render_popup(ctx, ui),
                ViewMode::Settings => self.render_settings(ctx, ui),
            }
        });
    }
}
