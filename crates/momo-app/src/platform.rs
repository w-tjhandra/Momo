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
/// Client-relative physical pixels, even outside the window, and current Alt state.
#[cfg(windows)]
pub fn pointer_alt(hwnd: isize) -> Option<(eframe::egui::Pos2, bool)> {
    use windows_sys::Win32::{
        Foundation::POINT,
        Graphics::Gdi::ScreenToClient,
        UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_MENU},
    };
    let mut point = POINT { x: 0, y: 0 };
    unsafe {
        if hwnd == 0
            || GetCursorPos(&mut point) == 0
            || ScreenToClient(hwnd as HWND, &mut point) == 0
        {
            return None;
        }
        let alt = GetAsyncKeyState(VK_MENU as i32) < 0;
        Some((pos2(point.x as f32, point.y as f32), alt))
    }
}
#[cfg(windows)]
pub fn covered(own: isize) -> bool {
    let own = own as HWND;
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
// winit can send ABOVE before a window manager has mapped the window. Observe
// Momo's own mapping/state, and repair a lost hint without raising or focusing.
#[cfg(target_os = "linux")]
pub struct AboveWatch {
    conn: x11rb::rust_connection::RustConnection,
    window: u32,
    state: u32,
    above: u32,
    root: u32,
    active: u32,
    full: u32,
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
        use x11rb::connection::Connection;
        let (conn, index) = x11rb::connect(None).ok()?;
        let root = conn.setup().roots[index].root;
        let active = conn
            .intern_atom(false, b"_NET_ACTIVE_WINDOW")
            .ok()?
            .reply()
            .ok()?
            .atom;
        let full = conn
            .intern_atom(false, b"_NET_WM_STATE_FULLSCREEN")
            .ok()?
            .reply()
            .ok()?
            .atom;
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
            root,
            active,
            full,
        })
    }
    /// Window-relative physical pixels, even outside the window, and current Mod1 state.
    pub fn pointer_alt(&self) -> Option<(eframe::egui::Pos2, bool)> {
        use x11rb::protocol::xproto::{ConnectionExt, KeyButMask};
        let reply = self.conn.query_pointer(self.window).ok()?.reply().ok()?;
        reply.same_screen.then_some((
            pos2(reply.win_x as f32, reply.win_y as f32),
            u16::from(reply.mask) & u16::from(KeyButMask::MOD1) != 0,
        ))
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
    pub fn lost(&self, widget: bool) -> bool {
        use x11rb::{
            connection::Connection,
            protocol::{
                xproto::{AtomEnum, ConnectionExt},
                Event,
            },
        };
        let mut mapped = false;
        let mut changed = false;
        while let Ok(Some(event)) = self.conn.poll_for_event() {
            match event {
                Event::MapNotify(_) => {
                    mapped = true;
                    changed = true;
                }
                Event::PropertyNotify(p) if p.atom == self.state => changed = true,
                _ => {}
            }
        }
        if mapped {
            self.widget(widget);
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
#[cfg(windows)]
pub fn widget(hwnd: isize) {
    use windows_sys::Win32::UI::WindowsAndMessaging::*;
    if hwnd == 0 {
        return;
    }
    let h = hwnd as windows_sys::Win32::Foundation::HWND;
    unsafe {
        let flags = GetWindowLongW(h, GWL_EXSTYLE) as u32;
        SetWindowLongW(
            h,
            GWL_EXSTYLE,
            ((flags & !WS_EX_APPWINDOW) | WS_EX_TOOLWINDOW) as i32,
        );
        SetWindowPos(
            h,
            std::ptr::null_mut(),
            0,
            0,
            0,
            0,
            SWP_FRAMECHANGED | SWP_NOSIZE | SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE,
        );
    }
}

#[cfg(target_os = "linux")]
impl AboveWatch {
    // Mapped clients request state from the WM. Preserve the unrelated ABOVE flag.
    pub fn widget(&self, enabled: bool) -> Option<()> {
        use x11rb::{
            connection::Connection,
            protocol::xproto::{ClientMessageEvent, ConnectionExt, EventMask},
        };
        let root = self.conn.query_tree(self.window).ok()?.reply().ok()?.root;
        let atom = |s: &[u8]| Some(self.conn.intern_atom(false, s).ok()?.reply().ok()?.atom);
        let skip = [
            atom(b"_NET_WM_STATE_SKIP_TASKBAR")?,
            atom(b"_NET_WM_STATE_SKIP_PAGER")?,
        ];
        let msg = ClientMessageEvent::new(
            32,
            self.window,
            self.state,
            [enabled as u32, skip[0], skip[1], 1, 0],
        );
        self.conn
            .send_event(
                false,
                root,
                EventMask::SUBSTRUCTURE_NOTIFY | EventMask::SUBSTRUCTURE_REDIRECT,
                msg,
            )
            .ok()?
            .check()
            .ok()?;
        let switcher = atom(b"_KDE_NET_WM_STATE_SKIP_SWITCHER")?;
        let msg = ClientMessageEvent::new(
            32,
            self.window,
            self.state,
            [enabled as u32, switcher, 0, 1, 0],
        );
        self.conn
            .send_event(
                false,
                root,
                EventMask::SUBSTRUCTURE_NOTIFY | EventMask::SUBSTRUCTURE_REDIRECT,
                msg,
            )
            .ok()?
            .check()
            .ok()?;
        self.conn.flush().ok()
    }
}
#[cfg(target_os = "linux")]
#[path = "plasma.rs"]
pub mod plasma;

pub fn suppress(enabled: bool, covered: bool, banner: bool) -> bool {
    enabled && covered && !banner
}
#[cfg(any(target_os = "linux", test))]
fn on_display(window: Rect, display: Option<Rect>) -> bool {
    display.is_none_or(|d| window.contains(d.center()))
}
#[cfg(target_os = "linux")]
impl AboveWatch {
    pub fn fullscreen(&self, display: Option<Rect>, scale: f32) -> Option<bool> {
        use x11rb::protocol::xproto::{AtomEnum, ConnectionExt};
        let active = self
            .conn
            .get_property(false, self.root, self.active, AtomEnum::WINDOW, 0, 1)
            .ok()?
            .reply()
            .ok()?
            .value32()?
            .next()?;
        if active == 0 || active == self.window {
            return Some(false);
        }
        let flags = self
            .conn
            .get_property(false, active, self.state, AtomEnum::ATOM, 0, 64)
            .ok()?
            .reply()
            .ok()?;
        if !flags.value32()?.any(|f| f == self.full) {
            return Some(false);
        }
        let g = self.conn.get_geometry(active).ok()?.reply().ok()?;
        let pt = self
            .conn
            .translate_coordinates(active, self.root, 0, 0)
            .ok()?
            .reply()
            .ok()?;
        let rect = Rect::from_min_size(
            pos2(pt.dst_x as f32, pt.dst_y as f32) / scale,
            vec2(g.width as f32, g.height as f32) / scale,
        );
        Some(on_display(rect, display))
    }
    /// KWin chooses its fullscreen OSD layer at map time. Use it only for the
    /// transient banner; other X11 WMs use a non-activating unmanaged popup.
    pub fn banner_layer(&self, show: bool) -> Option<()> {
        use x11rb::{
            connection::Connection,
            protocol::xproto::{
                AtomEnum, ChangeWindowAttributesAux, ConfigureWindowAux, ConnectionExt, PropMode,
                StackMode,
            },
            wrapper::ConnectionExt as _,
        };
        let kde = std::env::var("XDG_CURRENT_DESKTOP")
            .unwrap_or_default()
            .split(':')
            .any(|v| v.eq_ignore_ascii_case("KDE"));
        let atom = |s: &[u8]| Some(self.conn.intern_atom(false, s).ok()?.reply().ok()?.atom);
        let key = atom(b"_NET_WM_WINDOW_TYPE")?;
        let kind = if !show {
            atom(b"_NET_WM_WINDOW_TYPE_NORMAL")?
        } else if kde {
            atom(b"_KDE_NET_WM_WINDOW_TYPE_ON_SCREEN_DISPLAY")?
        } else {
            atom(b"_NET_WM_WINDOW_TYPE_NOTIFICATION")?
        };
        self.conn.unmap_window(self.window).ok()?.check().ok()?;
        // Reparenting WMs withdraw the old frame asynchronously. Mapping a popup
        // inside that frame races its teardown and can leave the banner unmapped.
        if show && !kde {
            for _ in 0..20 {
                let parent = self
                    .conn
                    .query_tree(self.window)
                    .ok()
                    .and_then(|q| q.reply().ok())
                    .map(|q| q.parent);
                if parent.is_none_or(|id| id == self.root) {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(1));
            }
        }
        let _ = self.conn.change_property32(
            PropMode::REPLACE,
            self.window,
            key,
            AtomEnum::ATOM,
            &[kind],
        );
        if !kde {
            let _ = self.conn.change_window_attributes(
                self.window,
                &ChangeWindowAttributesAux::new().override_redirect(show as u32),
            );
        }
        self.conn.map_window(self.window).ok()?.check().ok()?;
        if show {
            let _ = self.conn.configure_window(
                self.window,
                &ConfigureWindowAux::new().stack_mode(StackMode::ABOVE),
            );
        }
        self.conn.flush().ok()
    }
    pub fn mask(&self, hidden: bool) {
        use x11rb::{
            connection::Connection,
            protocol::{
                shape::{ConnectionExt, SK, SO},
                xproto::ClipOrdering,
            },
        };
        if hidden {
            let _ = self.conn.shape_rectangles(
                SO::SET,
                SK::BOUNDING,
                ClipOrdering::UNSORTED,
                self.window,
                0,
                0,
                &[],
            );
        } else {
            let _ = self
                .conn
                .shape_mask(SO::SET, SK::BOUNDING, self.window, 0, 0, x11rb::NONE);
        }
        let _ = self.conn.flush();
    }
}

#[cfg(test)]
mod fullscreen_tests {
    use super::*;
    #[test]
    fn only_notices_interrupt_fullscreen() {
        assert!(suppress(true, true, false));
        assert!(!suppress(true, true, true));
        assert!(!suppress(false, true, false));
        assert!(!suppress(true, false, false));
    }
    #[test]
    fn active_monitor_only() {
        let r = Rect::from_min_size(pos2(0., 0.), vec2(1920., 1080.));
        assert!(on_display(r, Some(r)));
        assert!(!on_display(r.translate(vec2(1920., 0.)), Some(r)));
    }
}
