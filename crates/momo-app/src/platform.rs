#[cfg(windows)]
use eframe::egui;
use eframe::egui::{pos2, vec2, Rect};

pub fn primary(scale: f32) -> Option<Rect> {
    #[cfg(target_os = "linux")]
    {
        use x11rb::{connection::Connection, protocol::randr::ConnectionExt};
        let (conn, index) = x11rb::connect(None).ok()?;
        let root = conn.setup().roots[index].root;
        let reply = conn.randr_get_monitors(root, true).ok()?.reply().ok()?;
        let m = reply
            .monitors
            .iter()
            .find(|m| m.primary)
            .or_else(|| reply.monitors.first())?;
        Some(Rect::from_min_size(
            pos2(m.x as f32 / scale, m.y as f32 / scale),
            vec2(m.width as f32, m.height as f32) / scale,
        ))
    }
    #[cfg(windows)]
    unsafe {
        Some(Rect::from_min_size(
            pos2(0., 0.),
            vec2(
                GetSystemMetrics(SM_CXSCREEN) as f32,
                GetSystemMetrics(SM_CYSCREEN) as f32,
            ) / scale,
        ))
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        None
    }
}

pub fn clock() -> String {
    #[cfg(target_os = "linux")]
    unsafe {
        let now = libc::time(std::ptr::null_mut());
        let mut tm = std::mem::zeroed();
        libc::localtime_r(&now, &mut tm);
        format!("{:02}:{:02}", tm.tm_hour, tm.tm_min)
    }
    #[cfg(windows)]
    unsafe {
        let mut t = std::mem::zeroed();
        windows_sys::Win32::System::SystemInformation::GetLocalTime(&mut t);
        format!("{:02}:{:02}", t.wHour, t.wMinute)
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        String::new()
    }
}
#[cfg(windows)]
use windows_sys::Win32::{
    Foundation::{HWND, RECT},
    UI::WindowsAndMessaging::*,
};
#[cfg(windows)]
pub fn wake_eframe_window(hwnd: isize, ctx: &egui::Context) {
    unsafe {
        if hwnd != 0 {
            ShowWindow(hwnd as HWND, SW_SHOW);
            SetForegroundWindow(hwnd as HWND);
        }
    }
    ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
    ctx.request_repaint();
}
#[cfg(windows)]
pub fn close_eframe_window(hwnd: isize, ctx: &egui::Context) {
    if hwnd != 0 {
        unsafe {
            PostMessageW(hwnd as HWND, WM_CLOSE, 0, 0);
        }
    }
    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
}

#[cfg(windows)]
fn covered(own: HWND) -> bool {
    unsafe {
        let fg = GetForegroundWindow();
        let mut r: RECT = std::mem::zeroed();
        if fg.is_null()
            || fg == own
            || fg == GetShellWindow()
            || fg == GetDesktopWindow()
            || IsIconic(fg) != 0
            || GetWindowRect(fg, &mut r) == 0
        {
            return false;
        }
        let mut name = [0u16; 64];
        let len = GetClassNameW(fg, name.as_mut_ptr(), 64);
        if matches!(
            String::from_utf16_lossy(&name[..len as usize]).as_str(),
            "Progman" | "WorkerW" | "Shell_TrayWnd"
        ) {
            return false;
        }
        r.left <= 0
            && r.top <= 0
            && r.right >= GetSystemMetrics(SM_CXSCREEN)
            && r.bottom >= GetSystemMetrics(SM_CYSCREEN)
            && (GetWindowLongW(fg, GWL_STYLE) as u32 & WS_CAPTION != WS_CAPTION)
    }
}
// Hidden windows cannot rely on redraw events for restoration.
#[cfg(windows)]
pub fn watch(hwnd: isize, ctx: egui::Context) -> std::sync::Arc<std::sync::atomic::AtomicBool> {
    use std::sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    };
    let enabled = Arc::new(AtomicBool::new(false));
    let weak = Arc::downgrade(&enabled);
    std::thread::spawn(move || {
        let mut hidden = false;
        loop {
            std::thread::sleep(std::time::Duration::from_millis(350));
            let Some(flag) = weak.upgrade() else { break };
            let h = hwnd as HWND;
            if !flag.load(Ordering::Acquire) {
                hidden = false;
                continue;
            }
            let hide = covered(h);
            if hide != hidden {
                unsafe {
                    ShowWindowAsync(h, if hide { SW_HIDE } else { SW_SHOWNOACTIVATE });
                }
                hidden = hide;
                if !hide {
                    ctx.request_repaint();
                }
            }
        }
    });
    enabled
}
// winit can send ABOVE before a window manager has mapped the window. Observe
// Momo's own mapping/state, and repair a lost hint without raising or focusing.
#[cfg(target_os = "linux")]
pub struct AboveWatch {
    conn: x11rb::rust_connection::RustConnection,
    window: u32,
    state: u32,
    above: u32,
}
#[cfg(target_os = "linux")]
impl AboveWatch {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Option<Self> {
        use raw_window_handle::{HasWindowHandle, RawWindowHandle};
        use x11rb::protocol::xproto::{ChangeWindowAttributesAux, ConnectionExt, EventMask};
        let window = match cc.window_handle().ok()?.as_raw() {
            RawWindowHandle::Xlib(h) => h.window as u32,
            RawWindowHandle::Xcb(h) => h.window.get(),
            _ => return None,
        };
        let (conn, _) = x11rb::connect(None).ok()?;
        let state = conn
            .intern_atom(false, b"_NET_WM_STATE")
            .ok()?
            .reply()
            .ok()?
            .atom;
        let above = conn
            .intern_atom(false, b"_NET_WM_STATE_ABOVE")
            .ok()?
            .reply()
            .ok()?
            .atom;
        conn.change_window_attributes(
            window,
            &ChangeWindowAttributesAux::new()
                .event_mask(EventMask::STRUCTURE_NOTIFY | EventMask::PROPERTY_CHANGE),
        )
        .ok()?
        .check()
        .ok()?;
        Some(Self {
            conn,
            window,
            state,
            above,
        })
    }
    pub fn idle_ms(&self) -> Option<u32> {
        use x11rb::protocol::screensaver::ConnectionExt;
        Some(
            self.conn
                .screensaver_query_info(self.window)
                .ok()?
                .reply()
                .ok()?
                .ms_since_user_input,
        )
    }
    pub fn lost(&self) -> bool {
        use x11rb::{
            connection::Connection,
            protocol::{
                xproto::{AtomEnum, ConnectionExt},
                Event,
            },
        };
        let mut changed = false;
        while let Ok(Some(event)) = self.conn.poll_for_event() {
            match event {
                Event::MapNotify(_) => changed = true,
                Event::PropertyNotify(p) if p.atom == self.state => changed = true,
                _ => {}
            }
        }
        if !changed {
            return false;
        }
        self.conn
            .get_property(false, self.window, self.state, AtomEnum::ATOM, 0, 64)
            .ok()
            .and_then(|q| q.reply().ok())
            .is_some_and(|reply| {
                !reply
                    .value32()
                    .is_some_and(|mut flags| flags.any(|atom| atom == self.above))
            })
    }
}
