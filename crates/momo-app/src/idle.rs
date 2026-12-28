//! Observe only elapsed idle time, never key codes or pointer contents.
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};
pub struct Idle {
    threshold: u32,
    next: f64,
    asleep: bool,
    signal: Option<Arc<AtomicBool>>,
}
impl Idle {
    pub fn new(seconds: u32, ctx: &eframe::egui::Context) -> Self {
        let threshold = seconds.saturating_mul(1000);
        #[cfg(windows)]
        let signal = {
            let _ = ctx;
            None
        };
        #[cfg(target_os = "linux")]
        let mut signal = None;
        #[cfg(target_os = "linux")]
        if threshold > 0 && std::env::var_os("WAYLAND_DISPLAY").is_some() {
            // XWayland's idle timer may miss input to native Wayland windows.
            let shared = Arc::new(AtomicBool::new(false));
            signal = Some(shared.clone());
            let repaint = ctx.clone();
            std::thread::spawn(move || {
                let _ = wayland::listen(threshold, shared.clone(), repaint);
                shared.store(false, Ordering::Relaxed);
            });
        }
        Self {
            threshold,
            signal,
            next: 0.,
            asleep: false,
        }
    }
    pub fn check(
        &mut self,
        now: f64,
        #[cfg(target_os = "linux")] watch: Option<&crate::platform::AboveWatch>,
    ) -> bool {
        if self.threshold == 0 {
            return false;
        }
        if let Some(flag) = &self.signal {
            return flag.load(Ordering::Relaxed);
        }
        if now >= self.next {
            #[cfg(target_os = "linux")]
            let elapsed = watch.and_then(|w| w.idle_ms());
            #[cfg(windows)]
            let elapsed = {
                use windows_sys::Win32::{
                    System::SystemInformation::GetTickCount,
                    UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO},
                };
                let mut last = LASTINPUTINFO {
                    cbSize: std::mem::size_of::<LASTINPUTINFO>() as u32,
                    dwTime: 0,
                };
                // Both values are 32-bit session ticks; account for wraparound.
                unsafe {
                    (GetLastInputInfo(&mut last) != 0)
                        .then(|| GetTickCount().wrapping_sub(last.dwTime))
                }
            };
            self.asleep = elapsed.is_some_and(|v| v >= self.threshold);
            self.next = now + if self.asleep { 0.2 } else { 1. };
        }
        self.asleep
    }
}
#[cfg(target_os = "linux")]
mod wayland {
    use super::*;
    use wayland_client::{
        delegate_noop,
        globals::{registry_queue_init, GlobalListContents},
        protocol::{wl_registry, wl_seat},
        Connection, Dispatch, QueueHandle,
    };
    use wayland_protocols::ext::idle_notify::v1::client::{
        ext_idle_notification_v1::{Event, ExtIdleNotificationV1},
        ext_idle_notifier_v1::ExtIdleNotifierV1,
    };
    struct State(Arc<AtomicBool>, eframe::egui::Context);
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
    delegate_noop!(State: ignore wl_seat::WlSeat);
    delegate_noop!(State: ignore ExtIdleNotifierV1);
    impl Dispatch<ExtIdleNotificationV1, ()> for State {
        fn event(
            s: &mut Self,
            _: &ExtIdleNotificationV1,
            event: Event,
            _: &(),
            _: &Connection,
            _: &QueueHandle<Self>,
        ) {
            s.0.store(matches!(event, Event::Idled), Ordering::Relaxed);
            s.1.request_repaint();
        }
    }
    pub(super) fn listen(
        ms: u32,
        signal: Arc<AtomicBool>,
        ctx: eframe::egui::Context,
    ) -> Option<()> {
        let conn = Connection::connect_to_env().ok()?;
        let (globals, mut queue) = registry_queue_init::<State>(&conn).ok()?;
        let q = queue.handle();
        let seat = globals.bind::<wl_seat::WlSeat, _, _>(&q, 1..=1, ()).ok()?;
        let notifier = globals
            .bind::<ExtIdleNotifierV1, _, _>(&q, 1..=1, ())
            .ok()?;
        let _subscription = notifier.get_idle_notification(ms, &seat, &q, ());
        let mut state = State(signal, ctx);
        while queue.blocking_dispatch(&mut state).is_ok() {}
        Some(())
    }
}
