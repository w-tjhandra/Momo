use eframe::egui;
use std::sync::atomic::AtomicIsize;
#[cfg(target_os = "linux")]
use std::sync::mpsc::Sender;
use std::sync::mpsc::{self, Receiver};
use std::sync::Arc;

#[derive(Debug, Clone)]
pub enum TrayCommand {
    ToggleWindow,
    TogglePopup,
    OpenSettings,
    #[cfg(windows)]
    ToggleMode,
    ActivateProfile(String),
    #[cfg(target_os = "linux")]
    OpenSystemMonitor,
    Quit,
}

pub struct TrayHandle {
    pub rx: Receiver<TrayCommand>,
    #[cfg(target_os = "linux")]
    _linux_handle: Option<ksni::Handle<LinuxTray>>,
    #[cfg(windows)]
    _win_tray: Option<tray_icon::TrayIcon>,
}

#[cfg(target_os = "linux")]
struct LinuxTray {
    tx: Sender<TrayCommand>,
    ctx: egui::Context,
    profiles: Vec<(String, String)>,
}

#[cfg(target_os = "linux")]
impl LinuxTray {
    fn send(&self, cmd: TrayCommand) {
        let _ = self.tx.send(cmd);
        self.ctx.request_repaint();
    }
}

#[cfg(target_os = "linux")]
impl ksni::Tray for LinuxTray {
    fn id(&self) -> String {
        "momo-app".into()
    }

    fn title(&self) -> String {
        "Momo System Monitor".into()
    }

    fn icon_name(&self) -> String {
        "utilities-system-monitor".into()
    }

    fn activate(&mut self, _x: i32, _y: i32) {
        self.send(TrayCommand::TogglePopup);
    }

    fn menu(&self) -> Vec<ksni::MenuItem<Self>> {
        use ksni::menu::{StandardItem, SubMenu};
        use ksni::MenuItem;

        let mut items = vec![
            MenuItem::Standard(StandardItem {
                label: "Show / Hide Bar".into(),
                activate: Box::new(|this: &mut Self| this.send(TrayCommand::ToggleWindow)),
                ..Default::default()
            }),
            MenuItem::Standard(StandardItem {
                label: "Toggle Popup".into(),
                activate: Box::new(|this: &mut Self| this.send(TrayCommand::TogglePopup)),
                ..Default::default()
            }),
            MenuItem::Standard(StandardItem {
                label: "Settings".into(),
                activate: Box::new(|this: &mut Self| this.send(TrayCommand::OpenSettings)),
                ..Default::default()
            }),
            MenuItem::Separator,
        ];

        if !self.profiles.is_empty() {
            let submenu_items = self
                .profiles
                .iter()
                .map(|(id, name)| {
                    let id_clone = id.clone();
                    MenuItem::Standard(StandardItem {
                        label: name.clone(),
                        activate: Box::new(move |this: &mut Self| {
                            this.send(TrayCommand::ActivateProfile(id_clone.clone()));
                        }),
                        ..Default::default()
                    })
                })
                .collect();
            items.push(MenuItem::SubMenu(SubMenu {
                label: "Profiles".into(),
                submenu: submenu_items,
                ..Default::default()
            }));
            items.push(MenuItem::Separator);
        }

        items.push(MenuItem::Standard(StandardItem {
            label: "Open System Monitor".into(),
            activate: Box::new(|this: &mut Self| this.send(TrayCommand::OpenSystemMonitor)),
            ..Default::default()
        }));
        items.push(MenuItem::Standard(StandardItem {
            label: "Quit".into(),
            activate: Box::new(|this: &mut Self| this.send(TrayCommand::Quit)),
            ..Default::default()
        }));

        items
    }
}

#[cfg(target_os = "linux")]
pub fn spawn_tray(
    ctx: egui::Context,
    profiles: Vec<(String, String)>,
    _eframe_hwnd: Arc<AtomicIsize>,
) -> TrayHandle {
    let (tx, rx) = mpsc::channel();
    let tray = LinuxTray {
        tx: tx.clone(),
        ctx,
        profiles,
    };
    let service = ksni::TrayService::new(tray);
    let handle = service.handle();
    service.spawn();
    TrayHandle {
        rx,
        _linux_handle: Some(handle),
    }
}

#[cfg(windows)]
fn make_default_icon() -> Option<tray_icon::Icon> {
    let size = 16usize;
    let mut rgba = Vec::with_capacity(size * size * 4);
    for y in 0..size {
        for x in 0..size {
            let dx = x as f32 - 7.5;
            let dy = y as f32 - 7.5;
            let d = (dx * dx + dy * dy).sqrt();
            if d <= 6.5 {
                let inner = d <= 3.5;
                if inner {
                    rgba.extend_from_slice(&[56, 189, 248, 255]);
                } else {
                    rgba.extend_from_slice(&[30, 41, 59, 255]);
                }
            } else {
                rgba.extend_from_slice(&[0, 0, 0, 0]);
            }
        }
    }
    tray_icon::Icon::from_rgba(rgba, size as u32, size as u32).ok()
}

#[cfg(windows)]
pub fn spawn_tray(
    ctx: egui::Context,
    profiles: Vec<(String, String)>,
    eframe_hwnd: Arc<AtomicIsize>,
) -> TrayHandle {
    use crate::platform::{close_eframe_window, wake_eframe_window};
    use std::collections::HashMap;
    use std::sync::atomic::Ordering;
    use tray_icon::menu::{Menu, MenuEvent, MenuId, MenuItem, PredefinedMenuItem, Submenu};
    use tray_icon::{MouseButton, TrayIconBuilder, TrayIconEvent};

    let (tx, rx) = mpsc::channel();
    let menu = Menu::new();

    let item_toggle_win = MenuItem::new("Show / Hide Bar", true, None);
    let item_toggle_popup = MenuItem::new("Toggle Popup", true, None);
    let item_taskbar_mode = MenuItem::new("Toggle Island / Floating Mode", true, None);
    let item_settings = MenuItem::new("Settings", true, None);
    let item_sysmon = MenuItem::new("Open Task Manager", true, None);
    let item_quit = MenuItem::new("Quit", true, None);

    let mut profile_ids: HashMap<MenuId, String> = HashMap::new();
    let _ = menu.append(&item_toggle_win);
    let _ = menu.append(&item_toggle_popup);
    let _ = menu.append(&item_taskbar_mode);
    let _ = menu.append(&item_settings);
    let _ = menu.append(&PredefinedMenuItem::separator());

    if !profiles.is_empty() {
        let sub = Submenu::new("Profiles", true);
        for (id, name) in profiles {
            let p_item = MenuItem::new(&name, true, None);
            profile_ids.insert(p_item.id().clone(), id);
            let _ = sub.append(&p_item);
        }
        let _ = menu.append(&sub);
        let _ = menu.append(&PredefinedMenuItem::separator());
    }

    let _ = menu.append(&item_sysmon);
    let _ = menu.append(&item_quit);

    let id_win = item_toggle_win.id().clone();
    let id_popup = item_toggle_popup.id().clone();
    let id_taskbar = item_taskbar_mode.id().clone();
    let id_settings = item_settings.id().clone();
    let id_sysmon = item_sysmon.id().clone();
    let id_quit = item_quit.id().clone();

    let tx_menu = tx.clone();
    let ctx_menu = ctx.clone();
    let hwnd_menu = Arc::clone(&eframe_hwnd);
    MenuEvent::set_event_handler(Some(move |ev: MenuEvent| {
        if ev.id == id_sysmon {
            momo_core::launch_system_monitor();
            return;
        }
        if ev.id == id_quit {
            let _ = tx_menu.send(TrayCommand::Quit);
            close_eframe_window(hwnd_menu.load(Ordering::Relaxed), &ctx_menu);
            return;
        }

        let cmd = if ev.id == id_win {
            Some(TrayCommand::ToggleWindow)
        } else if ev.id == id_popup {
            Some(TrayCommand::TogglePopup)
        } else if ev.id == id_taskbar {
            Some(TrayCommand::ToggleMode)
        } else if ev.id == id_settings {
            Some(TrayCommand::OpenSettings)
        } else {
            profile_ids
                .get(&ev.id)
                .map(|p| TrayCommand::ActivateProfile(p.clone()))
        };
        if let Some(c) = cmd {
            let _ = tx_menu.send(c);
            wake_eframe_window(hwnd_menu.load(Ordering::Relaxed), &ctx_menu);
        }
    }));

    let tx_click = tx.clone();
    let ctx_click = ctx;
    let hwnd_click = eframe_hwnd;
    TrayIconEvent::set_event_handler(Some(move |ev: TrayIconEvent| {
        if let TrayIconEvent::Click {
            button: MouseButton::Left,
            button_state: tray_icon::MouseButtonState::Up,
            ..
        } = ev
        {
            let _ = tx_click.send(TrayCommand::TogglePopup);
            wake_eframe_window(hwnd_click.load(Ordering::Relaxed), &ctx_click);
        }
    }));

    let mut builder = TrayIconBuilder::new()
        .with_tooltip("Momo System Monitor")
        .with_menu(Box::new(menu));
    if let Some(icon) = make_default_icon() {
        builder = builder.with_icon(icon);
    }
    let tray = builder.build().ok();

    TrayHandle {
        rx,
        _win_tray: tray,
    }
}

#[cfg(not(any(target_os = "linux", target_os = "windows")))]
pub fn spawn_tray(
    _ctx: egui::Context,
    _profiles: Vec<(String, String)>,
    _eframe_hwnd: Arc<AtomicIsize>,
) -> TrayHandle {
    let (tx, rx) = mpsc::channel();
    TrayHandle { rx }
}
