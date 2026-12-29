//! KWin can report a native Wayland foreground window invisible to XWayland.
//! Keep only geometry and state flags, never titles or application names.
use eframe::egui::{self, pos2, vec2, Rect};
use std::sync::{Arc, Mutex};
use wayland_client::{
    globals::{registry_queue_init, GlobalListContents},
    protocol::wl_registry,
    Connection, Dispatch, Proxy, QueueHandle,
};
use wayland_protocols_plasma::plasma_window_management::client::{
    org_kde_plasma_window as win, org_kde_plasma_window_management as wm,
};

#[derive(Default, Clone)]
pub struct Active(Arc<Mutex<Option<(u32, Option<Rect>)>>>);
impl Active {
    pub fn start(ctx: egui::Context) -> Self {
        let active = Self::default();
        if std::env::var_os("WAYLAND_DISPLAY").is_some() {
            let shared = active.clone();
            std::thread::spawn(move || {
                let Ok(c) = Connection::connect_to_env() else {
                    return;
                };
                let Ok((globals, mut queue)) = registry_queue_init::<State>(&c) else {
                    return;
                };
                let Ok(_manager) = globals.bind::<wm::OrgKdePlasmaWindowManagement, _, _>(
                    &queue.handle(),
                    13..=16,
                    (),
                ) else {
                    return;
                };
                let mut state = State(shared, ctx);
                while queue.blocking_dispatch(&mut state).is_ok() {}
                *state.0 .0.lock().unwrap() = None;
                state.1.request_repaint();
            });
        }
        active
    }
    pub fn covers(&self, display: Option<Rect>) -> bool {
        self.0
            .lock()
            .unwrap()
            .is_some_and(|(_, rect)| rect.is_none_or(|r| super::on_display(r, display)))
    }
}
struct State(Active, egui::Context);
impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for State {
    fn event(
        _: &mut Self,
        _: &wl_registry::WlRegistry,
        _: wl_registry::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}
impl Dispatch<wm::OrgKdePlasmaWindowManagement, ()> for State {
    fn event(
        _: &mut Self,
        m: &wm::OrgKdePlasmaWindowManagement,
        e: wm::Event,
        _: &(),
        _: &Connection,
        q: &QueueHandle<Self>,
    ) {
        if let wm::Event::WindowWithUuid { uuid, .. } = e {
            m.get_window_by_uuid(uuid, q, Mutex::new(Window::default()));
        }
    }
}
#[derive(Default)]
struct Window {
    flags: u32,
    rect: Option<Rect>,
    own: bool,
}
impl Dispatch<win::OrgKdePlasmaWindow, Mutex<Window>> for State {
    fn event(
        s: &mut Self,
        w: &win::OrgKdePlasmaWindow,
        e: win::Event,
        data: &Mutex<Window>,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        let id = w.id().protocol_id();
        let mut data = data.lock().unwrap();
        match e {
            win::Event::StateChanged { flags } => data.flags = flags,
            win::Event::PidChanged { pid } => data.own = pid == std::process::id(),
            win::Event::Geometry {
                x,
                y,
                width,
                height,
            } => {
                data.rect = Some(Rect::from_min_size(
                    pos2(x as f32, y as f32),
                    vec2(width as f32, height as f32),
                ))
            }
            win::Event::Unmapped => {
                data.flags = 0;
                w.destroy();
            }
            _ => return,
        }
        let mut active = s.0 .0.lock().unwrap();
        let previous = *active;
        let mask = wm::State::Active as u32 | wm::State::Fullscreen as u32;
        if !data.own && data.flags & mask == mask {
            *active = Some((id, data.rect));
        } else if active.is_some_and(|v| v.0 == id) {
            *active = None;
        }
        if previous != *active {
            s.1.request_repaint();
        }
    }
}
