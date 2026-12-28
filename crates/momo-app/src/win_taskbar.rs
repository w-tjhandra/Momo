use crate::tray::TrayCommand;
use eframe::egui;
use momo_core::CompactItem;
use std::sync::atomic::AtomicIsize;
use std::sync::mpsc::Sender;
use std::sync::Arc;

#[cfg(not(windows))]
pub fn wake_eframe_window(_hwnd: isize, ctx: &egui::Context) {
    ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
    ctx.request_repaint();
}

#[cfg(not(windows))]
pub fn close_eframe_window(_hwnd: isize, ctx: &egui::Context) {
    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
}

#[cfg(not(windows))]
#[derive(Clone, Default)]
pub struct TaskbarHandle;

#[cfg(not(windows))]
impl TaskbarHandle {
    pub fn update_items(&self, _items: Vec<CompactItem>) {}
    pub fn set_enabled(&self, _enabled: bool) {}
    #[allow(dead_code)]
    pub fn is_attached(&self) -> bool {
        false
    }
    pub fn popup_anchor_logical(&self, _popup_w: f32, _popup_h: f32) -> Option<(f32, f32)> {
        None
    }
    pub fn shutdown(&self) {}
}

#[cfg(not(windows))]
pub fn spawn_taskbar(
    _ctx: egui::Context,
    _tx: Sender<TrayCommand>,
    _eframe_hwnd: Arc<AtomicIsize>,
    _enabled: bool,
) -> TaskbarHandle {
    TaskbarHandle
}

#[cfg(windows)]
mod win {
    use super::*;
    use std::ffi::c_void;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Mutex;
    use std::thread;
    use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM};
    use windows_sys::Win32::Graphics::Gdi::{
        CreateCompatibleDC, CreateDIBSection, CreateFontW, DeleteDC, DeleteObject, GetDC,
        GetTextExtentPoint32W, ReleaseDC, SelectObject, SetBkColor, SetBkMode, SetTextColor,
        TextOutW, AC_SRC_ALPHA, AC_SRC_OVER, ANTIALIASED_QUALITY, BITMAPINFO, BITMAPINFOHEADER,
        BI_RGB, BLENDFUNCTION, CLIP_DEFAULT_PRECIS, DEFAULT_CHARSET, DEFAULT_PITCH,
        DIB_RGB_COLORS, FF_SWISS, FW_NORMAL, FW_SEMIBOLD, HBITMAP, HDC, HFONT, OPAQUE,
        OUT_DEFAULT_PRECIS,
    };
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::System::Registry::{
        RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_DWORD,
    };
    use windows_sys::Win32::UI::HiDpi::GetDpiForWindow;
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
        TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, FindWindowExW,
        FindWindowW, GetForegroundWindow, GetMessageW, GetSystemMetrics, GetWindowLongPtrW,
        GetWindowRect, IsWindowVisible, KillTimer, LoadCursorW, PostMessageW, PostQuitMessage,
        RegisterClassExW, SetForegroundWindow, SetTimer, SetWindowLongPtrW, SetWindowPos,
        ShowWindow, TranslateMessage, UpdateLayeredWindow, CREATESTRUCTW, GWLP_USERDATA,
        HWND_TOPMOST, IDC_HAND, MSG, SM_CXSCREEN, SM_CYSCREEN, SWP_NOACTIVATE, SWP_SHOWWINDOW,
        SW_HIDE, SW_SHOW, SW_SHOWNA, ULW_ALPHA, WM_APP, WM_CLOSE, WM_DESTROY, WM_LBUTTONUP,
        WM_MOUSEMOVE, WM_NCCREATE, WM_NCDESTROY, WM_RBUTTONUP, WM_TIMER, WNDCLASSEXW,
        WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP, WS_VISIBLE,
    };

    const WM_MOUSELEAVE: u32 = 0x02A3;
    const WM_APP_UPDATE: u32 = WM_APP + 1;
    const WM_APP_QUIT: u32 = WM_APP + 2;
    const TIMER_MAINTENANCE: usize = 1;

    pub fn wake_eframe_window(hwnd: isize, ctx: &egui::Context) {
        if hwnd != 0 {
            unsafe {
                ShowWindow(hwnd as HWND, SW_SHOW);
                SetForegroundWindow(hwnd as HWND);
            }
        }
        ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
        ctx.request_repaint();
    }

    pub fn close_eframe_window(hwnd: isize, ctx: &egui::Context) {
        if hwnd != 0 {
            unsafe {
                ShowWindow(hwnd as HWND, SW_SHOW);
                PostMessageW(hwnd as HWND, WM_CLOSE, 0, 0);
            }
        }
        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
    }

    fn wide_null(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn parse_hex_rgb(s: &str) -> Option<(u8, u8, u8)> {
        let t = s.trim().trim_start_matches('#');
        if t.len() != 6 {
            return None;
        }
        Some((
            u8::from_str_radix(&t[0..2], 16).ok()?,
            u8::from_str_radix(&t[2..4], 16).ok()?,
            u8::from_str_radix(&t[4..6], 16).ok()?,
        ))
    }

    fn system_uses_light_theme() -> bool {
        let subkey = wide_null(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize");
        let value = wide_null("SystemUsesLightTheme");
        let mut data: u32 = 0;
        let mut size: u32 = std::mem::size_of::<u32>() as u32;
        let rc = unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                subkey.as_ptr(),
                value.as_ptr(),
                RRF_RT_REG_DWORD,
                std::ptr::null_mut(),
                &mut data as *mut u32 as *mut c_void,
                &mut size,
            )
        };
        if rc == 0 {
            data != 0
        } else {
            false
        }
    }

    unsafe fn is_fullscreen_active(shell_tray: HWND, own_hwnd: HWND, eframe_hwnd: HWND) -> bool {
        let fg = GetForegroundWindow();
        if fg.is_null() || fg == shell_tray || fg == own_hwnd || fg == eframe_hwnd {
            return false;
        }
        let mut fg_rect: RECT = std::mem::zeroed();
        if GetWindowRect(fg, &mut fg_rect) == 0 {
            return false;
        }
        let sw = GetSystemMetrics(SM_CXSCREEN);
        let sh = GetSystemMetrics(SM_CYSCREEN);
        if sw <= 0 || sh <= 0 {
            return false;
        }
        fg_rect.left <= 0 && fg_rect.top <= 0 && fg_rect.right >= sw && fg_rect.bottom >= sh
    }

    struct Shared {
        items: Mutex<Vec<CompactItem>>,
        enabled: AtomicBool,
        attached: AtomicBool,
        shutting_down: AtomicBool,
        hwnd: AtomicIsize,
        parent_tray: AtomicIsize,
        eframe_hwnd: Arc<AtomicIsize>,
        tx: Sender<TrayCommand>,
        ctx: egui::Context,
    }

    #[derive(Clone)]
    pub struct TaskbarHandle {
        shared: Arc<Shared>,
    }

    impl TaskbarHandle {
        pub fn update_items(&self, items: Vec<CompactItem>) {
            if let Ok(mut guard) = self.shared.items.lock() {
                *guard = items;
            }
            let hwnd = self.shared.hwnd.load(Ordering::Relaxed);
            if hwnd != 0 {
                unsafe {
                    PostMessageW(hwnd as HWND, WM_APP_UPDATE, 0, 0);
                }
            }
        }

        pub fn set_enabled(&self, enabled: bool) {
            self.shared.enabled.store(enabled, Ordering::Relaxed);
            let hwnd = self.shared.hwnd.load(Ordering::Relaxed);
            if hwnd != 0 {
                unsafe {
                    ShowWindow(hwnd as HWND, if enabled { SW_SHOWNA } else { SW_HIDE });
                    PostMessageW(hwnd as HWND, WM_APP_UPDATE, 0, 0);
                }
            }
        }

        #[allow(dead_code)]
        pub fn is_attached(&self) -> bool {
            self.shared.attached.load(Ordering::Relaxed)
        }

        pub fn popup_anchor_logical(&self, popup_w: f32, popup_h: f32) -> Option<(f32, f32)> {
            let hwnd = self.shared.hwnd.load(Ordering::Relaxed) as HWND;
            let tray = find_shell_tray();
            if tray.is_null() {
                return None;
            }

            unsafe {
                let mut tray_rect: RECT = std::mem::zeroed();
                if GetWindowRect(tray, &mut tray_rect) == 0 {
                    return None;
                }
                let dpi = GetDpiForWindow(tray).max(96) as f32;
                let scale = dpi / 96.0;

                let right_px = if !hwnd.is_null() && IsWindowVisible(hwnd) != 0 {
                    let mut r: RECT = std::mem::zeroed();
                    if GetWindowRect(hwnd, &mut r) != 0 {
                        r.right as f32
                    } else {
                        tray_rect.right as f32 - 12.0 * scale
                    }
                } else {
                    tray_rect.right as f32 - 12.0 * scale
                };

                let popup_w_px = popup_w * scale;
                let popup_h_px = popup_h * scale;
                let margin_px = 8.0 * scale;

                let x_px = (right_px - popup_w_px).max(tray_rect.left as f32 + margin_px);
                let y_px = (tray_rect.top as f32 - popup_h_px - margin_px).max(margin_px);

                Some((x_px / scale, y_px / scale))
            }
        }

        pub fn shutdown(&self) {
            self.shared.shutting_down.store(true, Ordering::Relaxed);
            let hwnd = self.shared.hwnd.load(Ordering::Relaxed);
            if hwnd != 0 {
                unsafe {
                    PostMessageW(hwnd as HWND, WM_APP_QUIT, 0, 0);
                }
            }
        }
    }

    struct TextRun {
        text: String,
        rgb: (u8, u8, u8),
        bold: bool,
    }

    struct WinState {
        shared: Arc<Shared>,
        hovered: bool,
        tracking_leave: bool,
        light_theme: bool,
        dpi: u32,
        font_normal: HFONT,
        font_bold: HFONT,
    }

    impl WinState {
        fn new(shared: Arc<Shared>, dpi: u32) -> Self {
            let light_theme = system_uses_light_theme();
            let (font_normal, font_bold) = create_fonts(dpi);
            Self {
                shared,
                hovered: false,
                tracking_leave: false,
                light_theme,
                dpi,
                font_normal,
                font_bold,
            }
        }

        fn ensure_fonts(&mut self, dpi: u32) {
            if dpi != self.dpi && dpi >= 72 {
                self.dpi = dpi;
                unsafe {
                    if !self.font_normal.is_null() {
                        DeleteObject(self.font_normal as *mut c_void);
                    }
                    if !self.font_bold.is_null() {
                        DeleteObject(self.font_bold as *mut c_void);
                    }
                }
                let (n, b) = create_fonts(dpi);
                self.font_normal = n;
                self.font_bold = b;
            }
        }

        fn build_runs(&self) -> Vec<TextRun> {
            let items = self
                .shared
                .items
                .lock()
                .map(|g| g.clone())
                .unwrap_or_default();

            let (val_rgb, lbl_rgb, sep_rgb) = if self.light_theme {
                ((24u8, 24u8, 27u8), (82u8, 82u8, 91u8), (150u8, 150u8, 160u8))
            } else {
                (
                    (243u8, 244u8, 246u8),
                    (180u8, 188u8, 200u8),
                    (110u8, 122u8, 140u8),
                )
            };

            if items.is_empty() {
                return vec![TextRun {
                    text: "Momo".into(),
                    rgb: val_rgb,
                    bold: true,
                }];
            }

            let mut runs = Vec::new();
            for (idx, item) in items.iter().enumerate() {
                if idx > 0 && !item.hide_separator {
                    runs.push(TextRun {
                        text: "  |  ".into(),
                        rgb: sep_rgb,
                        bold: false,
                    });
                }
                if !item.label.is_empty() {
                    runs.push(TextRun {
                        text: format!("{} ", item.label),
                        rgb: lbl_rgb,
                        bold: false,
                    });
                }
                if !item.segments.is_empty() {
                    for (sidx, seg) in item.segments.iter().enumerate() {
                        if sidx > 0 {
                            runs.push(TextRun {
                                text: " · ".into(),
                                rgb: sep_rgb,
                                bold: false,
                            });
                        }
                        let rgb = parse_hex_rgb(&seg.color).unwrap_or(val_rgb);
                        runs.push(TextRun {
                            text: seg.text.clone(),
                            rgb,
                            bold: true,
                        });
                    }
                } else {
                    let rgb = parse_hex_rgb(&item.color).unwrap_or(val_rgb);
                    runs.push(TextRun {
                        text: item.value.clone(),
                        rgb,
                        bold: true,
                    });
                }
            }
            runs
        }

        fn render(&mut self, hwnd: HWND) {
            if !self.shared.enabled.load(Ordering::Relaxed) {
                unsafe {
                    ShowWindow(hwnd, SW_HIDE);
                }
                return;
            }

            let tray = find_shell_tray();
            if tray.is_null() {
                self.shared.attached.store(false, Ordering::Relaxed);
                unsafe {
                    ShowWindow(hwnd, SW_HIDE);
                }
                return;
            }

            let eframe_hwnd = self.shared.eframe_hwnd.load(Ordering::Relaxed) as HWND;
            let mut tray_rect: RECT = unsafe { std::mem::zeroed() };
            let tray_visible = unsafe {
                IsWindowVisible(tray) != 0 && GetWindowRect(tray, &mut tray_rect) != 0
            };
            let bar_h = tray_rect.bottom - tray_rect.top;
            if !tray_visible
                || bar_h < 20
                || unsafe { is_fullscreen_active(tray, hwnd, eframe_hwnd) }
            {
                unsafe {
                    ShowWindow(hwnd, SW_HIDE);
                }
                return;
            }

            self.shared.parent_tray.store(tray as isize, Ordering::Relaxed);
            self.shared.attached.store(true, Ordering::Relaxed);

            let dpi = unsafe { GetDpiForWindow(tray).max(96) };
            self.ensure_fonts(dpi);
            self.light_theme = system_uses_light_theme();

            let scale = dpi as f32 / 96.0;
            let pad_x = (10.0 * scale).round() as i32;
            let right_margin = (6.0 * scale).round() as i32;

            let runs = self.build_runs();

            unsafe {
                let screen_dc = GetDC(std::ptr::null_mut());
                let mem_dc = CreateCompatibleDC(screen_dc);
                let mask_dc = CreateCompatibleDC(screen_dc);

                // Measure total text width.
                let mut text_w = 0i32;
                let mut max_text_h = 0i32;
                let mut widths: Vec<i32> = Vec::with_capacity(runs.len());
                for r in &runs {
                    let font = if r.bold {
                        self.font_bold
                    } else {
                        self.font_normal
                    };
                    let old = SelectObject(mem_dc, font as *mut c_void);
                    let w16: Vec<u16> = r.text.encode_utf16().collect();
                    let mut sz: SIZE = std::mem::zeroed();
                    if !w16.is_empty() {
                        GetTextExtentPoint32W(mem_dc, w16.as_ptr(), w16.len() as i32, &mut sz);
                    }
                    SelectObject(mem_dc, old);
                    widths.push(sz.cx);
                    text_w += sz.cx;
                    if sz.cy > max_text_h {
                        max_text_h = sz.cy;
                    }
                }

                // Anchor right edge left of TrayNotifyWnd (validate rect for Windows 11 compatibility).
                let notify = find_tray_notify(tray);
                let mut anchor_right = tray_rect.right - (250.0 * scale) as i32;
                if !notify.is_null() {
                    let mut nr: RECT = std::mem::zeroed();
                    if GetWindowRect(notify, &mut nr) != 0
                        && nr.right > nr.left
                        && nr.left > tray_rect.left + (180.0 * scale) as i32
                        && nr.left < tray_rect.right - (20.0 * scale) as i32
                    {
                        anchor_right = nr.left;
                    }
                }

                let total_w = (text_w + pad_x * 2).max((52.0 * scale) as i32);
                let max_avail = (anchor_right - right_margin - tray_rect.left - 8).max(48);
                let final_w = total_w.min(max_avail);
                let screen_x = (anchor_right - final_w - right_margin).max(tray_rect.left + 8);
                let screen_y = tray_rect.top;

                let (dib_bmp, dib_bits) = create_argb_dib(mem_dc, final_w, bar_h);
                let (mask_bmp, mask_bits) = create_argb_dib(mask_dc, final_w, bar_h);

                if !dib_bmp.is_null()
                    && !mask_bmp.is_null()
                    && !dib_bits.is_null()
                    && !mask_bits.is_null()
                {
                    let old_dib = SelectObject(mem_dc, dib_bmp as *mut c_void);
                    let old_mask = SelectObject(mask_dc, mask_bmp as *mut c_void);

                    let pixel_count = (final_w * bar_h) as usize;
                    let out_pixels =
                        std::slice::from_raw_parts_mut(dib_bits as *mut u32, pixel_count);
                    let mask_pixels =
                        std::slice::from_raw_parts_mut(mask_bits as *mut u32, pixel_count);

                    // Invisible alpha=1 background ensures click/hover hit-testing across the whole strip.
                    let bg_pixel: u32 = 0x0100_0000;
                    out_pixels.fill(bg_pixel);

                    // Subtle rounded hover pill matching Windows 10/11 taskbar feel.
                    if self.hovered {
                        let (ha, hr, hg, hb): (u8, u8, u8, u8) = if self.light_theme {
                            (22, 0, 0, 0)
                        } else {
                            (28, 255, 255, 255)
                        };
                        let pr = (hr as u32 * ha as u32) / 255;
                        let pg = (hg as u32 * ha as u32) / 255;
                        let pb = (hb as u32 * ha as u32) / 255;
                        let pill_px = ((ha as u32) << 24) | (pr << 16) | (pg << 8) | pb;
                        let pad_y = (4.0 * scale).round() as i32;
                        let r = (6.0 * scale).max(4.0);
                        let left = 1i32;
                        let right = (final_w - 2).max(left);
                        let top = pad_y.min(bar_h / 2 - 1).max(0);
                        let bottom = (bar_h - pad_y - 1).max(top);
                        for py in top..=bottom {
                            for px in left..=right {
                                let dx = if (px as f32) < left as f32 + r {
                                    (left as f32 + r) - px as f32
                                } else if (px as f32) > right as f32 - r {
                                    px as f32 - (right as f32 - r)
                                } else {
                                    0.0
                                };
                                let dy = if (py as f32) < top as f32 + r {
                                    (top as f32 + r) - py as f32
                                } else if (py as f32) > bottom as f32 - r {
                                    py as f32 - (bottom as f32 - r)
                                } else {
                                    0.0
                                };
                                if dx * dx + dy * dy <= r * r {
                                    out_pixels[py as usize * final_w as usize + px as usize] =
                                        pill_px;
                                }
                            }
                        }
                    }

                    // Draw each run into a coverage mask and composite premultiplied ARGB.
                    let text_y = ((bar_h - max_text_h) / 2).max(0);
                    let mut cur_x = pad_x;
                    SetBkMode(mask_dc, OPAQUE as i32);
                    SetBkColor(mask_dc, 0x0000_0000);
                    SetTextColor(mask_dc, 0x00FF_FFFF);

                    for (r, w) in runs.iter().zip(widths.iter()) {
                        if cur_x >= final_w {
                            break;
                        }
                        mask_pixels.fill(0);
                        let font = if r.bold {
                            self.font_bold
                        } else {
                            self.font_normal
                        };
                        let old_f = SelectObject(mask_dc, font as *mut c_void);
                        let w16: Vec<u16> = r.text.encode_utf16().collect();
                        if !w16.is_empty() {
                            TextOutW(mask_dc, cur_x, text_y, w16.as_ptr(), w16.len() as i32);
                        }
                        SelectObject(mask_dc, old_f);

                        let (sr, sg, sb) = (r.rgb.0 as u32, r.rgb.1 as u32, r.rgb.2 as u32);
                        let x0 = cur_x.max(0) as usize;
                        let x1 = (cur_x + *w + 2).min(final_w).max(0) as usize;
                        let y0 = text_y.max(0) as usize;
                        let y1 = (text_y + max_text_h + 2).min(bar_h).max(0) as usize;
                        let stride = final_w as usize;

                        for py in y0..y1 {
                            let row = py * stride;
                            for px in x0..x1 {
                                let m = mask_pixels[row + px];
                                let mr = (m >> 16) & 0xFF;
                                let mg = (m >> 8) & 0xFF;
                                let mb = m & 0xFF;
                                let cov = mr.max(mg).max(mb);
                                if cov == 0 {
                                    continue;
                                }
                                let dst = out_pixels[row + px];
                                let da = (dst >> 24) & 0xFF;
                                let dr = (dst >> 16) & 0xFF;
                                let dg = (dst >> 8) & 0xFF;
                                let db = dst & 0xFF;

                                let inv = 255 - cov;
                                let out_a = cov + (da * inv) / 255;
                                let out_r = (sr * cov) / 255 + (dr * inv) / 255;
                                let out_g = (sg * cov) / 255 + (dg * inv) / 255;
                                let out_b = (sb * cov) / 255 + (db * inv) / 255;
                                out_pixels[row + px] = (out_a.min(255) << 24)
                                    | (out_r.min(255) << 16)
                                    | (out_g.min(255) << 8)
                                    | out_b.min(255);
                            }
                        }

                        cur_x += *w;
                    }

                    let dst_pt = POINT {
                        x: screen_x,
                        y: screen_y,
                    };
                    let size = SIZE {
                        cx: final_w,
                        cy: bar_h,
                    };
                    let src_pt = POINT { x: 0, y: 0 };
                    let blend = BLENDFUNCTION {
                        BlendOp: AC_SRC_OVER as u8,
                        BlendFlags: 0,
                        SourceConstantAlpha: 255,
                        AlphaFormat: AC_SRC_ALPHA as u8,
                    };
                    UpdateLayeredWindow(
                        hwnd,
                        screen_dc,
                        &dst_pt,
                        &size,
                        mem_dc,
                        &src_pt,
                        0,
                        &blend,
                        ULW_ALPHA,
                    );

                    // Keep the layered overlay above Windows 11's XAML taskbar without stealing focus.
                    SetWindowPos(
                        hwnd,
                        HWND_TOPMOST,
                        screen_x,
                        screen_y,
                        final_w,
                        bar_h,
                        SWP_NOACTIVATE | SWP_SHOWWINDOW,
                    );

                    SelectObject(mask_dc, old_mask);
                    SelectObject(mem_dc, old_dib);
                }

                if !dib_bmp.is_null() {
                    DeleteObject(dib_bmp as *mut c_void);
                }
                if !mask_bmp.is_null() {
                    DeleteObject(mask_bmp as *mut c_void);
                }
                DeleteDC(mask_dc);
                DeleteDC(mem_dc);
                ReleaseDC(std::ptr::null_mut(), screen_dc);
            }
        }
    }

    impl Drop for WinState {
        fn drop(&mut self) {
            unsafe {
                if !self.font_normal.is_null() {
                    DeleteObject(self.font_normal as *mut c_void);
                }
                if !self.font_bold.is_null() {
                    DeleteObject(self.font_bold as *mut c_void);
                }
            }
        }
    }

    unsafe fn create_argb_dib(hdc: HDC, w: i32, h: i32) -> (HBITMAP, *mut c_void) {
        let mut bi: BITMAPINFO = std::mem::zeroed();
        bi.bmiHeader = BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w,
            biHeight: -h, // top-down
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB,
            biSizeImage: 0,
            biXPelsPerMeter: 0,
            biYPelsPerMeter: 0,
            biClrUsed: 0,
            biClrImportant: 0,
        };
        let mut bits: *mut c_void = std::ptr::null_mut();
        let bmp = CreateDIBSection(hdc, &bi, DIB_RGB_COLORS, &mut bits, std::ptr::null_mut(), 0);
        (bmp, bits)
    }

    fn create_fonts(dpi: u32) -> (HFONT, HFONT) {
        let height = -((9.5 * dpi as f32 / 72.0).round() as i32);
        let face = wide_null("Segoe UI");
        unsafe {
            let normal = CreateFontW(
                height,
                0,
                0,
                0,
                FW_NORMAL as i32,
                0,
                0,
                0,
                DEFAULT_CHARSET as u32,
                OUT_DEFAULT_PRECIS as u32,
                CLIP_DEFAULT_PRECIS as u32,
                ANTIALIASED_QUALITY as u32,
                (DEFAULT_PITCH | FF_SWISS) as u32,
                face.as_ptr(),
            );
            let bold = CreateFontW(
                height,
                0,
                0,
                0,
                FW_SEMIBOLD as i32,
                0,
                0,
                0,
                DEFAULT_CHARSET as u32,
                OUT_DEFAULT_PRECIS as u32,
                CLIP_DEFAULT_PRECIS as u32,
                ANTIALIASED_QUALITY as u32,
                (DEFAULT_PITCH | FF_SWISS) as u32,
                face.as_ptr(),
            );
            (normal, bold)
        }
    }

    fn find_shell_tray() -> HWND {
        let class_name = wide_null("Shell_TrayWnd");
        unsafe { FindWindowW(class_name.as_ptr(), std::ptr::null()) }
    }

    fn find_tray_notify(shell_tray: HWND) -> HWND {
        let class_name = wide_null("TrayNotifyWnd");
        unsafe {
            FindWindowExW(
                shell_tray,
                std::ptr::null_mut(),
                class_name.as_ptr(),
                std::ptr::null(),
            )
        }
    }

    unsafe extern "system" fn wnd_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        if msg == WM_NCCREATE {
            let cs = &*(lparam as *const CREATESTRUCTW);
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, cs.lpCreateParams as isize);
            return 1;
        }

        let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut WinState;
        if ptr.is_null() {
            return DefWindowProcW(hwnd, msg, wparam, lparam);
        }
        let state = &mut *ptr;

        match msg {
            WM_APP_UPDATE => {
                state.render(hwnd);
                0
            }
            WM_APP_QUIT => {
                DestroyWindow(hwnd);
                0
            }
            WM_TIMER => {
                state.render(hwnd);
                0
            }
            WM_MOUSEMOVE => {
                if !state.hovered {
                    state.hovered = true;
                    state.render(hwnd);
                }
                if !state.tracking_leave {
                    let mut tme = TRACKMOUSEEVENT {
                        cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                        dwFlags: TME_LEAVE,
                        hwndTrack: hwnd,
                        dwHoverTime: 0,
                    };
                    TrackMouseEvent(&mut tme);
                    state.tracking_leave = true;
                }
                0
            }
            WM_MOUSELEAVE => {
                state.tracking_leave = false;
                if state.hovered {
                    state.hovered = false;
                    state.render(hwnd);
                }
                0
            }
            WM_LBUTTONUP => {
                let _ = state.shared.tx.send(TrayCommand::TogglePopup);
                wake_eframe_window(
                    state.shared.eframe_hwnd.load(Ordering::Relaxed),
                    &state.shared.ctx,
                );
                0
            }
            WM_RBUTTONUP => {
                let _ = state.shared.tx.send(TrayCommand::OpenSettings);
                wake_eframe_window(
                    state.shared.eframe_hwnd.load(Ordering::Relaxed),
                    &state.shared.ctx,
                );
                0
            }
            WM_DESTROY => {
                KillTimer(hwnd, TIMER_MAINTENANCE);
                state.shared.hwnd.store(0, Ordering::Relaxed);
                state.shared.attached.store(false, Ordering::Relaxed);
                PostQuitMessage(0);
                0
            }
            WM_NCDESTROY => {
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
                drop(Box::from_raw(ptr));
                0
            }
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }

    pub fn spawn_taskbar(
        ctx: egui::Context,
        tx: Sender<TrayCommand>,
        eframe_hwnd: Arc<AtomicIsize>,
        enabled: bool,
    ) -> TaskbarHandle {
        let shared = Arc::new(Shared {
            items: Mutex::new(Vec::new()),
            enabled: AtomicBool::new(enabled),
            attached: AtomicBool::new(false),
            shutting_down: AtomicBool::new(false),
            hwnd: AtomicIsize::new(0),
            parent_tray: AtomicIsize::new(0),
            eframe_hwnd,
            tx,
            ctx,
        });

        let thread_shared = Arc::clone(&shared);
        let _ = thread::Builder::new()
            .name("momo-taskbar".into())
            .spawn(move || unsafe {
                let class_name = wide_null("MomoTaskbarOverlayClass");
                let title = wide_null("MomoTaskbar");
                let hinst = GetModuleHandleW(std::ptr::null());

                let wc = WNDCLASSEXW {
                    cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
                    style: 0,
                    lpfnWndProc: Some(wnd_proc),
                    cbClsExtra: 0,
                    cbWndExtra: 0,
                    hInstance: hinst,
                    hIcon: std::ptr::null_mut(),
                    hCursor: LoadCursorW(std::ptr::null_mut(), IDC_HAND),
                    hbrBackground: std::ptr::null_mut(),
                    lpszMenuName: std::ptr::null(),
                    lpszClassName: class_name.as_ptr(),
                    hIconSm: std::ptr::null_mut(),
                };
                RegisterClassExW(&wc);

                loop {
                    if thread_shared.shutting_down.load(Ordering::Relaxed) {
                        break;
                    }

                    let shell_tray = find_shell_tray();
                    let dpi = if !shell_tray.is_null() {
                        GetDpiForWindow(shell_tray).max(96)
                    } else {
                        96
                    };

                    let state = Box::new(WinState::new(Arc::clone(&thread_shared), dpi));
                    let state_ptr = Box::into_raw(state);

                    // Top-level layered popup docks cleanly above Windows 11's XAML taskbar.
                    let style = WS_POPUP
                        | if thread_shared.enabled.load(Ordering::Relaxed) {
                            WS_VISIBLE
                        } else {
                            0
                        };

                    let hwnd = CreateWindowExW(
                        WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE,
                        class_name.as_ptr(),
                        title.as_ptr(),
                        style,
                        0,
                        0,
                        120,
                        40,
                        std::ptr::null_mut(),
                        std::ptr::null_mut(),
                        hinst,
                        state_ptr as *mut c_void,
                    );

                    if hwnd.is_null() {
                        drop(Box::from_raw(state_ptr));
                        thread::sleep(std::time::Duration::from_millis(1000));
                        continue;
                    }

                    thread_shared.hwnd.store(hwnd as isize, Ordering::Relaxed);
                    SetTimer(hwnd, TIMER_MAINTENANCE, 400, None);
                    PostMessageW(hwnd, WM_APP_UPDATE, 0, 0);

                    let mut msg: MSG = std::mem::zeroed();
                    while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
                        TranslateMessage(&msg);
                        DispatchMessageW(&msg);
                    }

                    if thread_shared.shutting_down.load(Ordering::Relaxed) {
                        break;
                    }
                    thread::sleep(std::time::Duration::from_millis(800));
                }
            });

        TaskbarHandle { shared }
    }
}

#[cfg(windows)]
pub use win::{close_eframe_window, spawn_taskbar, wake_eframe_window, TaskbarHandle};
