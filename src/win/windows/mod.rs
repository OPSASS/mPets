use std::cell::RefCell;
use std::mem::{size_of, zeroed};
use std::path::PathBuf;
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::LibraryLoader::{GetModuleFileNameW, GetModuleHandleW};
use windows_sys::Win32::System::Registry::{
    RegCloseKey, RegDeleteValueW, RegOpenKeyExW, RegSetValueExW, HKEY, HKEY_CURRENT_USER, KEY_SET_VALUE, REG_SZ,
};
use windows_sys::Win32::UI::HiDpi::GetDpiForSystem;
use windows_sys::Win32::UI::Shell::ShellExecuteW;
use windows_sys::Win32::System::SystemInformation::{GetLocalTime, GetTickCount};
use windows_sys::Win32::System::Threading::{
    CreateMutexW, CreateWaitableTimerExW, SetWaitableTimer, CREATE_WAITABLE_TIMER_HIGH_RESOLUTION, INFINITE,
    TIMER_ALL_ACCESS,
};
use windows_sys::Win32::UI::Controls::Dialogs::{
    GetOpenFileNameW, OFN_FILEMUSTEXIST, OFN_NOCHANGEDIR, OFN_PATHMUSTEXIST, OPENFILENAMEW,
};
use windows_sys::Win32::UI::HiDpi::GetDpiForWindow;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, GetCapture, GetLastInputInfo, ReleaseCapture, SetCapture, LASTINPUTINFO, VK_ESCAPE, VK_LBUTTON,
    VK_MBUTTON, VK_RBUTTON, VK_RETURN,
};
use windows_sys::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_INFO, NIF_MESSAGE, NIF_TIP, NIIF_INFO, NIM_ADD, NIM_DELETE, NIM_MODIFY, NOTIFYICONDATAW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

mod audio;
mod desktop;
mod net;
pub use audio::*;
pub use desktop::*;
pub use net::*;

pub use windows_sys::Win32::Foundation::{HWND, POINT, RECT, SIZE};
pub use windows_sys::Win32::Graphics::Gdi::{HDC, HFONT};
pub use windows_sys::Win32::UI::WindowsAndMessaging::HICON;

/// Makes the process per-monitor DPI aware, so every window works in real screen pixels.
pub fn dpi_aware() {
    unsafe {
        windows_sys::Win32::UI::HiDpi::SetProcessDpiAwarenessContext(
            windows_sys::Win32::UI::HiDpi::DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
        );
    }
}

/// Size of the primary screen in pixels.
#[cfg(test)]
pub fn screen_size() -> (i32, i32) {
    unsafe { (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN)) }
}

/// Captures a screen region (screen coordinates). Pixels are 0xAARRGGBB, alpha = 255.
/// The capture stays in RAM only and is never saved.
pub fn capture_screen(r: RECT) -> Option<Vec<u32>> {
    let (w, h) = (r.right - r.left, r.bottom - r.top);
    if w <= 0 || h <= 0 {
        return None;
    }
    unsafe {
        let screen = GetDC(null_mut());
        let mem = CreateCompatibleDC(screen);
        let bmi = bitmap_info(w, h);
        let mut bits = null_mut();
        let bmp = CreateDIBSection(mem, &bmi, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
        let old = SelectObject(mem, bmp);
        let ok = BitBlt(mem, 0, 0, w, h, screen, r.left, r.top, SRCCOPY) != 0;
        let out = if ok && !bits.is_null() {
            let src = std::slice::from_raw_parts(bits as *const u32, (w * h) as usize);
            Some(src.iter().map(|&c| c | 0xFF00_0000).collect())
        } else {
            None
        };
        SelectObject(mem, old);
        DeleteObject(bmp);
        DeleteDC(mem);
        ReleaseDC(null_mut(), screen);
        out
    }
}

/// Presses and releases a key, for the live preview tests that close their windows.
#[cfg(test)]
pub fn tap_key(vk: u16) {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{keybd_event, KEYEVENTF_KEYUP};
    unsafe {
        keybd_event(vk as u8, 0, 0, 0);
        keybd_event(vk as u8, 0, KEYEVENTF_KEYUP, 0);
    }
}

pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EvKind {
    LDown,
    LUp,
    Move,
    CaptureLost,
    RDown,
    RUp,
    TrayMenu,
    TrayClick,
    TaskbarCreated,
    Wake,
    Deactivate,
    Escape,
    KeyDown(u16),
    KeyUp(u16),
    /// WM_COMMAND from a child control: (control id, notification code).
    Command(u16, u16),
    /// Enter / Esc pressed in a text box (sent for its parent window).
    InputEnter,
    InputEsc,
    Close,
    /// A typed character (UTF-16 unit, WM_CHAR).
    Char(u16),
    /// Mouse wheel turned (WHEEL_DELTA = 120 per notch, positive = away from the user).
    Wheel(i16),
}

#[derive(Debug, Clone, Copy)]
pub struct Ev {
    pub kind: EvKind,
    pub hwnd: usize,
}

thread_local!(static EVENTS: RefCell<Vec<Ev>> = const { RefCell::new(Vec::new()) });
// Windows whose edges resize them: (window, width of the band along the edges, the part of the
// window those edges belong to when it is not all of it).
thread_local!(static GRIPS: RefCell<Vec<(usize, i32, Option<RECT>)>> = const { RefCell::new(Vec::new()) });

/// Shows resize arrows along the edges of `hwnd` (a band `px` wide; 0 stops it).
pub fn set_resize_grip(hwnd: usize, px: i32) {
    set_grip(hwnd, px, None);
}

/// `set_resize_grip` along the edges of `frame`, a part of a see-through window.
pub fn set_resize_frame(hwnd: usize, px: i32, frame: RECT) {
    set_grip(hwnd, px, Some(frame));
}

fn set_grip(hwnd: usize, px: i32, frame: Option<RECT>) {
    GRIPS.with(|g| {
        let mut g = g.borrow_mut();
        g.retain(|e| e.0 != hwnd);
        if px > 0 {
            g.push((hwnd, px, frame));
        }
    });
}

/// Which edges a point (`x`, `y`) inside a `w` x `h` window is on: left, right, top, bottom.
/// The top edge counts only at the corners (the rest of it is for moving and buttons).
pub fn resize_zone(x: i32, y: i32, w: i32, h: i32, grip: i32) -> (bool, bool, bool, bool) {
    let (l, r, b) = (x < grip, x >= w - grip, y >= h - grip);
    (l, r, y < grip && (l || r), b)
}

/// The resize arrow for the cursor over `hwnd`, if it is on a resizing edge.
fn resize_cursor(hwnd: HWND) -> Option<windows_sys::core::PCWSTR> {
    let (grip, frame) = GRIPS.with(|g| g.borrow().iter().find(|e| e.0 == hwnd as usize).map(|e| (e.1, e.2)))?;
    let (c, r) = (cursor(), window_rect(hwnd as usize));
    let f = frame.unwrap_or(RECT { left: 0, top: 0, right: r.right - r.left, bottom: r.bottom - r.top });
    let (x, y, w, h) = (c.0 as i32 - r.left - f.left, c.1 as i32 - r.top - f.top, f.right - f.left, f.bottom - f.top);
    if x < 0 || y < 0 || x >= w || y >= h {
        return None;
    }
    let (l, rt, t, b) = resize_zone(x, y, w, h, grip);
    match (l || rt, t || b) {
        (true, true) if (l && t) || (rt && b) => Some(IDC_SIZENWSE),
        (true, true) => Some(IDC_SIZENESW),
        (true, false) => Some(IDC_SIZEWE),
        (false, true) => Some(IDC_SIZENS),
        _ => None,
    }
}
// Text boxes whose Enter/Esc keys are reported as events instead of being typed.
thread_local!(static INPUTS: RefCell<Vec<usize>> = const { RefCell::new(Vec::new()) });

fn push(kind: EvKind, hwnd: HWND) {
    EVENTS.with(|q| q.borrow_mut().push(Ev { kind, hwnd: hwnd as usize }));
}

pub fn take_events() -> Vec<Ev> {
    EVENTS.with(|q| std::mem::take(&mut *q.borrow_mut()))
}

const WM_TRAY: u32 = WM_APP + 1;
const WM_WAKE: u32 = WM_APP + 2;
static TASKBAR_CREATED: AtomicU32 = AtomicU32::new(0);

/// Only queues events; the main loop handles them, so app state is never re-entered.
unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        match msg {
            WM_LBUTTONDOWN => {
                SetCapture(hwnd);
                push(EvKind::LDown, hwnd);
                0
            }
            WM_MOUSEMOVE => {
                if GetCapture() == hwnd {
                    push(EvKind::Move, hwnd);
                }
                0
            }
            WM_LBUTTONUP => {
                push(EvKind::LUp, hwnd);
                if GetCapture() == hwnd {
                    ReleaseCapture();
                }
                0
            }
            WM_CAPTURECHANGED => {
                push(EvKind::CaptureLost, hwnd);
                0
            }
            WM_RBUTTONDOWN => {
                push(EvKind::RDown, hwnd);
                0
            }
            WM_RBUTTONUP => {
                push(EvKind::RUp, hwnd);
                0
            }
            WM_MOUSEWHEEL => {
                push(EvKind::Wheel((wp >> 16) as u16 as i16), hwnd);
                0
            }
            WM_MOUSEACTIVATE => {
                let ex = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
                if ex & WS_EX_NOACTIVATE != 0 { MA_NOACTIVATE as LRESULT } else { MA_ACTIVATE as LRESULT }
            }
            WM_ACTIVATE => {
                if (wp & 0xFFFF) as u32 == WA_INACTIVE {
                    push(EvKind::Deactivate, hwnd);
                }
                0
            }
            WM_KEYDOWN => {
                if wp == VK_ESCAPE as usize {
                    push(EvKind::Escape, hwnd);
                } else {
                    push(EvKind::KeyDown(wp as u16), hwnd);
                }
                0
            }
            WM_KEYUP => {
                push(EvKind::KeyUp(wp as u16), hwnd);
                0
            }
            WM_CHAR => {
                push(EvKind::Char(wp as u16), hwnd);
                0
            }
            WM_TRAY => {
                match (lp as u32) & 0xFFFF {
                    WM_RBUTTONUP | WM_CONTEXTMENU => push(EvKind::TrayMenu, hwnd),
                    WM_LBUTTONUP => push(EvKind::TrayClick, hwnd),
                    _ => {}
                }
                0
            }
            WM_WAKE => {
                push(EvKind::Wake, hwnd);
                0
            }
            WM_COMMAND => {
                push(EvKind::Command((wp & 0xFFFF) as u16, ((wp >> 16) & 0xFFFF) as u16), hwnd);
                0
            }
            WM_CLOSE => {
                push(EvKind::Close, hwnd);
                0
            }
            _ if msg != 0 && msg == TASKBAR_CREATED.load(Ordering::Relaxed) => {
                push(EvKind::TaskbarCreated, hwnd);
                0
            }
            WM_SETCURSOR if (lp & 0xFFFF) as u32 == HTCLIENT => match resize_cursor(hwnd) {
                Some(id) => {
                    SetCursor(LoadCursorW(null_mut(), id));
                    1
                }
                None => DefWindowProcW(hwnd, msg, wp, lp),
            },
            _ => DefWindowProcW(hwnd, msg, wp, lp),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum WinKind {
    /// The pet: clickable, never takes focus.
    Pet,
    /// Props and UI patches: click-through and hidden from screen capture,
    /// so the app's own scans always see the real windows underneath.
    Overlay,
    /// Bubble menu: clickable and takes focus (closes when focus is lost).
    Menu,
    /// An app window (shop, settings): takes focus, has a taskbar button, stays on top.
    Dialog,
}

fn class_name() -> Vec<u16> {
    wide("MPetsWindow")
}

fn register_class() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| unsafe {
        let class = class_name();
        let wc = WNDCLASSW {
            style: 0,
            lpfnWndProc: Some(wndproc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: GetModuleHandleW(null()),
            hIcon: null_mut(),
            hCursor: LoadCursorW(null_mut(), IDC_HAND),
            hbrBackground: null_mut(),
            lpszMenuName: null(),
            lpszClassName: class.as_ptr(),
        };
        RegisterClassW(&wc);
        TASKBAR_CREATED.store(RegisterWindowMessageW(wide("TaskbarCreated").as_ptr()), Ordering::Relaxed);
    });
}

/// Per-pixel-alpha layered window backed by a 32bpp DIB.
pub struct PetWindow {
    pub hwnd: HWND,
    mem_dc: HDC,
    bmp: HBITMAP,
    old: HGDIOBJ,
    bits: *mut u32,
    pub w: i32,
    pub h: i32,
    shown: bool,
}

impl PetWindow {
    pub fn create(kind: WinKind) -> Self {
        register_class();
        unsafe {
            let mut ex = if kind == WinKind::Dialog { WS_EX_LAYERED | WS_EX_APPWINDOW | WS_EX_TOPMOST } else { WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW };
            if !matches!(kind, WinKind::Menu | WinKind::Dialog) {
                ex |= WS_EX_NOACTIVATE;
            }
            if kind == WinKind::Overlay {
                ex |= WS_EX_TRANSPARENT;
            }
            let class = class_name();
            let title = wide("MPets");
            let hwnd = CreateWindowExW(
                ex,
                class.as_ptr(),
                title.as_ptr(),
                WS_POPUP,
                0,
                0,
                1,
                1,
                null_mut(),
                null_mut(),
                GetModuleHandleW(null()),
                null(),
            );
            if kind == WinKind::Overlay {
                // Fails silently before Windows 10 2004; scans then just skip our own overlays.
                SetWindowDisplayAffinity(hwnd, WDA_EXCLUDEFROMCAPTURE);
            }
            let screen = GetDC(null_mut());
            let mem_dc = CreateCompatibleDC(screen);
            ReleaseDC(null_mut(), screen);
            PetWindow { hwnd, mem_dc, bmp: null_mut(), old: null_mut(), bits: null_mut(), w: 0, h: 0, shown: false }
        }
    }

    pub fn resize(&mut self, w: i32, h: i32) {
        let (w, h) = (w.max(1), h.max(1));
        unsafe {
            if !self.bmp.is_null() {
                SelectObject(self.mem_dc, self.old);
                DeleteObject(self.bmp);
            }
            let bmi = bitmap_info(w, h);
            let mut bits = null_mut();
            self.bmp = CreateDIBSection(self.mem_dc, &bmi, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
            self.old = SelectObject(self.mem_dc, self.bmp);
            self.bits = bits as *mut u32;
            self.w = w;
            self.h = h;
        }
    }

    pub fn buffer(&mut self) -> &mut [u32] {
        if self.bits.is_null() {
            return &mut [];
        }
        // SAFETY: the DIB section stays alive and sized w*h until the next resize/drop.
        unsafe { std::slice::from_raw_parts_mut(self.bits, (self.w * self.h) as usize) }
    }

    /// Pushes the buffer to the screen at (x, y).
    pub fn present(&mut self, x: i32, y: i32) {
        unsafe {
            let pos = POINT { x, y };
            let size = SIZE { cx: self.w, cy: self.h };
            let src = POINT { x: 0, y: 0 };
            let blend = BLENDFUNCTION {
                BlendOp: AC_SRC_OVER as u8,
                BlendFlags: 0,
                SourceConstantAlpha: 255,
                AlphaFormat: AC_SRC_ALPHA as u8,
            };
            UpdateLayeredWindow(self.hwnd, null_mut(), &pos, &size, self.mem_dc, &src, 0, &blend, ULW_ALPHA);
            if !self.shown {
                ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
                self.shown = true;
            }
        }
    }

    /// Moves without re-sending pixels.
    pub fn move_to(&self, x: i32, y: i32) {
        unsafe {
            SetWindowPos(self.hwnd, null_mut(), x, y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
        }
    }

    pub fn keep_on_top(&self) {
        unsafe {
            SetWindowPos(self.hwnd, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
        }
    }

    pub fn set_visible(&mut self, v: bool) {
        unsafe {
            ShowWindow(self.hwnd, if v { SW_SHOWNOACTIVATE } else { SW_HIDE });
        }
        self.shown = v;
    }

    /// Title shown on the taskbar button.
    pub fn set_title(&self, title: &str) {
        let t = wide(title);
        unsafe {
            SetWindowTextW(self.hwnd, t.as_ptr());
        }
    }

    pub fn activate(&self) {
        unsafe {
            SetForegroundWindow(self.hwnd);
        }
    }

    pub fn rect(&self) -> RECT {
        let mut r = RECT { left: 0, top: 0, right: 0, bottom: 0 };
        unsafe { GetWindowRect(self.hwnd, &mut r) };
        r
    }

    pub fn under_cursor(&self) -> bool {
        unsafe {
            let mut p = POINT { x: 0, y: 0 };
            GetCursorPos(&mut p);
            WindowFromPoint(p) == self.hwnd
        }
    }

    /// Memory DC holding the window's bitmap (for drawing text into it).
    pub fn dc(&self) -> HDC {
        self.mem_dc
    }

    /// Lets clicks through (or catches them again) without recreating the window.
    pub fn set_click_through(&mut self, on: bool) {
        unsafe {
            let ex = GetWindowLongW(self.hwnd, GWL_EXSTYLE) as u32;
            let new = if on { ex | WS_EX_TRANSPARENT } else { ex & !WS_EX_TRANSPARENT };
            if new != ex {
                SetWindowLongW(self.hwnd, GWL_EXSTYLE, new as i32);
            }
        }
    }

    /// Scale factor of the monitor the window is on (1.0 = 96 DPI).
    pub fn dpi_scale(&self) -> f32 {
        let d = unsafe { GetDpiForWindow(self.hwnd) };
        if d == 0 { 1.0 } else { d as f32 / 96.0 }
    }
}

impl Drop for PetWindow {
    fn drop(&mut self) {
        unsafe {
            if !self.bmp.is_null() {
                SelectObject(self.mem_dc, self.old);
                DeleteObject(self.bmp);
            }
            DeleteDC(self.mem_dc);
            DestroyWindow(self.hwnd);
        }
    }
}

fn bitmap_info(w: i32, h: i32) -> BITMAPINFO {
    let mut bmi: BITMAPINFO = unsafe { zeroed() };
    bmi.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
    bmi.bmiHeader.biWidth = w;
    bmi.bmiHeader.biHeight = -h; // top-down
    bmi.bmiHeader.biPlanes = 1;
    bmi.bmiHeader.biBitCount = 32;
    bmi.bmiHeader.biCompression = BI_RGB;
    bmi
}

pub fn cursor() -> (f32, f32) {
    let mut p = POINT { x: 0, y: 0 };
    unsafe { GetCursorPos(&mut p) };
    (p.x as f32, p.y as f32)
}

/// UI font (Segoe UI) of `px` pixels.
pub fn font(px: i32, bold: bool) -> HFONT {
    let face = wide("Segoe UI");
    unsafe {
        CreateFontW(
            -px,
            0,
            0,
            0,
            if bold { FW_SEMIBOLD as i32 } else { FW_NORMAL as i32 },
            0,
            0,
            0,
            DEFAULT_CHARSET as u32,
            0,
            0,
            CLEARTYPE_QUALITY as u32,
            0,
            face.as_ptr(),
        )
    }
}

/// Crisp font without smoothing, for pixel-art text (drawn small, then scaled up).
pub fn pixel_font(px: i32, bold: bool) -> HFONT {
    let face = wide("Tahoma");
    unsafe {
        CreateFontW(
            -px,
            0,
            0,
            0,
            if bold { FW_BOLD as i32 } else { FW_NORMAL as i32 },
            0,
            0,
            0,
            DEFAULT_CHARSET as u32,
            0,
            0,
            NONANTIALIASED_QUALITY as u32,
            0,
            face.as_ptr(),
        )
    }
}

/// Off-screen 32bpp bitmap with its own DC (text and pixels drawn before scaling up).
pub struct Dib {
    dc: HDC,
    bmp: HBITMAP,
    old: HGDIOBJ,
    bits: *mut u32,
    pub w: i32,
    pub h: i32,
}

impl Dib {
    pub fn new(w: i32, h: i32) -> Self {
        unsafe {
            let screen = GetDC(null_mut());
            let dc = CreateCompatibleDC(screen);
            ReleaseDC(null_mut(), screen);
            let bmi = bitmap_info(w, h);
            let mut bits = null_mut();
            let bmp = CreateDIBSection(dc, &bmi, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
            let old = SelectObject(dc, bmp);
            Dib { dc, bmp, old, bits: bits as *mut u32, w, h }
        }
    }

    pub fn dc(&self) -> HDC {
        self.dc
    }

    pub fn buffer(&mut self) -> &mut [u32] {
        // SAFETY: the DIB section lives as long as `self` and holds w*h pixels.
        unsafe { std::slice::from_raw_parts_mut(self.bits, (self.w * self.h) as usize) }
    }
}

impl Drop for Dib {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.old);
            DeleteObject(self.bmp);
            DeleteDC(self.dc);
        }
    }
}

/// Size of wrapped `text` at most `max_w` px wide.
pub fn measure_text(dc: HDC, font: HFONT, text: &str, max_w: i32) -> (i32, i32) {
    // DrawTextW may read the buffer even for zero length: always pass real, NUL-terminated text.
    let t = wide(if text.is_empty() { " " } else { text });
    let mut r = RECT { left: 0, top: 0, right: max_w, bottom: 0 };
    unsafe {
        let old = SelectObject(dc, font);
        DrawTextW(dc, t.as_ptr(), t.len() as i32 - 1, &mut r, DT_CALCRECT | DT_WORDBREAK | DT_NOPREFIX);
        SelectObject(dc, old);
    }
    (r.right - r.left, r.bottom - r.top)
}

/// Draws wrapped text in `r` with color 0xRRGGBB.
pub fn draw_text(dc: HDC, font: HFONT, text: &str, r: RECT, rgb: u32) {
    if text.is_empty() {
        return;
    }
    let t = wide(text);
    let mut r = r;
    unsafe {
        let old = SelectObject(dc, font);
        SetBkMode(dc, TRANSPARENT as i32);
        // COLORREF is 0x00BBGGRR.
        SetTextColor(dc, (rgb & 0xFF) << 16 | (rgb & 0xFF00) | (rgb >> 16) & 0xFF);
        DrawTextW(dc, t.as_ptr(), t.len() as i32 - 1, &mut r, DT_WORDBREAK | DT_NOPREFIX);
        SelectObject(dc, old);
    }
}

/// Like `draw_text`, the text moved up by `dy` px and cut off at the edges of `r`.
pub fn draw_text_scrolled(dc: HDC, font: HFONT, text: &str, r: RECT, rgb: u32, dy: i32) {
    unsafe {
        let saved = SaveDC(dc);
        IntersectClipRect(dc, r.left, r.top, r.right, r.bottom);
        draw_text(dc, font, text, RECT { top: r.top - dy, bottom: r.bottom - dy + 100_000, ..r }, rgb);
        RestoreDC(dc, saved);
    }
}

pub fn delete_font(f: HFONT) {
    unsafe { DeleteObject(f) };
}

/// System DPI scale (1.0 = 96 DPI), for windows that are not created yet.
pub fn system_scale() -> f32 {
    let d = unsafe { GetDpiForSystem() };
    if d == 0 { 1.0 } else { d as f32 / 96.0 }
}

/// Puts events back in the queue (taken out by a modal loop that does not handle them).
pub fn requeue(evs: Vec<Ev>) {
    EVENTS.with(|q| q.borrow_mut().extend(evs));
}

/// Primary monitor work area.
pub fn work_area() -> RECT {
    let mut r = RECT { left: 0, top: 0, right: 1280, bottom: 720 };
    unsafe { SystemParametersInfoW(SPI_GETWORKAREA, 0, &mut r as *mut RECT as *mut _, 0) };
    r
}

/// Moves the real mouse pointer (the pet carrying it off).
pub fn set_cursor_pos(x: f32, y: f32) {
    unsafe { windows_sys::Win32::UI::WindowsAndMessaging::SetCursorPos(x.round() as i32, y.round() as i32) };
}

/// Puts text on the clipboard (CF_UNICODETEXT).
pub fn set_clipboard_text(text: &str) -> bool {
    use windows_sys::Win32::System::DataExchange::{CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData};
    use windows_sys::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};
    let w = wide(text);
    unsafe {
        if OpenClipboard(null_mut()) == 0 {
            return false;
        }
        EmptyClipboard();
        let h = GlobalAlloc(GMEM_MOVEABLE, w.len() * 2);
        let mut ok = false;
        if !h.is_null() {
            let p = GlobalLock(h) as *mut u16;
            if !p.is_null() {
                std::ptr::copy_nonoverlapping(w.as_ptr(), p, w.len());
                GlobalUnlock(h);
                // SAFETY: on success the clipboard owns the memory.
                ok = !SetClipboardData(13, h as _).is_null();
            }
        }
        CloseClipboard();
        ok
    }
}

/// Text on the clipboard, if any.
pub fn clipboard_text() -> Option<String> {
    use windows_sys::Win32::System::DataExchange::{CloseClipboard, GetClipboardData, OpenClipboard};
    use windows_sys::Win32::System::Memory::{GlobalLock, GlobalUnlock};
    unsafe {
        if OpenClipboard(null_mut()) == 0 {
            return None;
        }
        let h = GetClipboardData(13);
        let mut out = None;
        if !h.is_null() {
            let p = GlobalLock(h) as *const u16;
            if !p.is_null() {
                let mut n = 0;
                while *p.add(n) != 0 && n < 4096 {
                    n += 1;
                }
                out = Some(String::from_utf16_lossy(std::slice::from_raw_parts(p, n)));
                GlobalUnlock(h);
            }
        }
        CloseClipboard();
        out
    }
}

/// Opens a web search for `query` in the default browser.
pub fn search_web(query: &str) {
    let mut q = String::new();
    for b in query.trim().bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => q.push(b as char),
            b' ' => q.push('+'),
            _ => q.push_str(&format!("%{b:02X}")),
        }
    }
    open_url(&format!("https://www.google.com/search?q={q}"));
}

/// Shows a file selected in Explorer.
pub fn reveal_file(path: &std::path::Path) {
    let _ = std::process::Command::new("explorer").arg(format!("/select,{}", path.display())).spawn();
}

/// Opens a URL in the default browser.
pub fn open_url(url: &str) {
    let url = wide(url);
    let op = wide("open");
    unsafe { ShellExecuteW(null_mut(), op.as_ptr(), url.as_ptr(), null(), null(), SW_SHOWNORMAL) };
}

/// Adds or removes MPets from the programs started at sign-in (current user only).
pub fn set_autostart(on: bool) {
    let key = wide("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
    let name = wide("MPets");
    unsafe {
        let mut h: HKEY = null_mut();
        if RegOpenKeyExW(HKEY_CURRENT_USER, key.as_ptr(), 0, KEY_SET_VALUE, &mut h) != 0 {
            return;
        }
        if on {
            let mut buf = vec![0u16; 1024];
            let n = GetModuleFileNameW(null_mut(), buf.as_mut_ptr(), buf.len() as u32) as usize;
            if n > 0 {
                let path = format!("\"{}\"", String::from_utf16_lossy(&buf[..n]));
                let v = wide(&path);
                RegSetValueExW(h, name.as_ptr(), 0, REG_SZ, v.as_ptr() as *const u8, (v.len() * 2) as u32);
            }
        } else {
            RegDeleteValueW(h, name.as_ptr());
        }
        RegCloseKey(h);
    }
}

/// Seconds since the last keyboard or mouse input anywhere in the system.
pub fn input_idle_secs() -> f32 {
    unsafe {
        let mut li = LASTINPUTINFO { cbSize: size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
        if GetLastInputInfo(&mut li) == 0 {
            return 0.0;
        }
        GetTickCount().wrapping_sub(li.dwTime) as f32 / 1000.0
    }
}

/// Local (hour, minute, day, month, weekday with 0 = Sunday).
pub fn local_time() -> (u32, u32, u32, u32, u32) {
    let mut t: SYSTEMTIME = unsafe { zeroed() };
    unsafe { GetLocalTime(&mut t) };
    (t.wHour as u32, t.wMinute as u32, t.wDay as u32, t.wMonth as u32, t.wDayOfWeek as u32)
}

/// Local hour of the day, 0..23.
pub fn local_hour() -> u16 {
    let mut t: SYSTEMTIME = unsafe { zeroed() };
    unsafe { GetLocalTime(&mut t) };
    t.wHour
}

/// The foreground window, unless it is one of ours (bubble menu, game keys).
pub fn foreign_foreground() -> Option<usize> {
    unsafe {
        let fg = GetForegroundWindow();
        if fg.is_null() {
            return None;
        }
        let mut buf = [0u16; 64];
        let n = GetClassNameW(fg, buf.as_mut_ptr(), buf.len() as i32) as usize;
        let ours = wide("MPets");
        (!buf[..n].starts_with(&ours[..5])).then_some(fg as usize)
    }
}

unsafe extern "system" fn dim_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe { DefWindowProcW(hwnd, msg, wp, lp) }
}

/// Black, click-through window over the whole desktop with uniform transparency and an
/// elliptical hole (night mode). Purely visual: no screen brightness or system setting is changed.
pub struct DimWindow {
    hwnd: HWND,
    origin: (i32, i32),
    alpha: u8,
    hole: (i32, i32, i32, i32),
}

impl DimWindow {
    pub fn create(area: RECT) -> Self {
        static ONCE: std::sync::Once = std::sync::Once::new();
        let class = wide("MPetsDim");
        unsafe {
            ONCE.call_once(|| {
                let wc = WNDCLASSW {
                    style: 0,
                    lpfnWndProc: Some(dim_proc),
                    cbClsExtra: 0,
                    cbWndExtra: 0,
                    hInstance: GetModuleHandleW(null()),
                    hIcon: null_mut(),
                    hCursor: null_mut(),
                    hbrBackground: GetStockObject(BLACK_BRUSH) as HBRUSH,
                    lpszMenuName: null(),
                    lpszClassName: class.as_ptr(),
                };
                RegisterClassW(&wc);
            });
            let ex = WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
            let title = wide("MPets");
            let hwnd = CreateWindowExW(
                ex,
                class.as_ptr(),
                title.as_ptr(),
                WS_POPUP,
                area.left,
                area.top,
                area.right - area.left,
                area.bottom - area.top,
                null_mut(),
                null_mut(),
                GetModuleHandleW(null()),
                null(),
            );
            SetWindowDisplayAffinity(hwnd, WDA_EXCLUDEFROMCAPTURE);
            SetLayeredWindowAttributes(hwnd, 0, 0, LWA_ALPHA);
            ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            DimWindow { hwnd, origin: (area.left, area.top), alpha: 0, hole: (0, 0, 0, 0) }
        }
    }

    pub fn set_alpha(&mut self, a: u8) {
        if a != self.alpha {
            self.alpha = a;
            unsafe { SetLayeredWindowAttributes(self.hwnd, 0, a, LWA_ALPHA) };
        }
    }

    /// Cuts an elliptical hole (screen coordinates) out of the dark layer.
    pub fn set_hole(&mut self, l: i32, t: i32, r: i32, b: i32) {
        if (l, t, r, b) == self.hole {
            return;
        }
        self.hole = (l, t, r, b);
        unsafe {
            let mut wr = RECT { left: 0, top: 0, right: 0, bottom: 0 };
            GetWindowRect(self.hwnd, &mut wr);
            let (ox, oy) = self.origin;
            let full = CreateRectRgn(0, 0, wr.right - wr.left, wr.bottom - wr.top);
            let hole = CreateEllipticRgn(l - ox, t - oy, r - ox, b - oy);
            CombineRgn(full, full, hole, RGN_DIFF);
            DeleteObject(hole);
            // The system owns the region after SetWindowRgn.
            SetWindowRgn(self.hwnd, full, 1);
        }
    }

    pub fn raise(&self) {
        unsafe {
            SetWindowPos(self.hwnd, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
        }
    }
}

impl Drop for DimWindow {
    fn drop(&mut self) {
        unsafe { DestroyWindow(self.hwnd) };
    }
}

/// Sends the mouse to `hwnd` wherever it goes, until `release_mouse`.
pub fn capture_mouse(hwnd: usize) {
    unsafe { SetCapture(hwnd as HWND) };
}

pub fn release_mouse(hwnd: usize) {
    unsafe {
        if GetCapture() == hwnd as HWND {
            ReleaseCapture();
        }
    }
}

/// True while any mouse button is held (the user may be dragging something).
pub fn mouse_busy() -> bool {
    unsafe {
        [VK_LBUTTON, VK_RBUTTON, VK_MBUTTON].iter().any(|&k| (GetAsyncKeyState(k as i32) as u16) & 0x8000 != 0)
    }
}

/// 32x32 icon from premultiplied ARGB pixels.
pub fn make_icon(px: &[u32]) -> HICON {
    unsafe {
        let bmi = bitmap_info(32, 32);
        let mut bits = null_mut();
        let color = CreateDIBSection(null_mut(), &bmi, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
        std::ptr::copy_nonoverlapping(px.as_ptr(), bits as *mut u32, 32 * 32);
        let mask = CreateBitmap(32, 32, 1, 1, null());
        let info = ICONINFO { fIcon: 1, xHotspot: 0, yHotspot: 0, hbmMask: mask, hbmColor: color };
        let icon = CreateIconIndirect(&info);
        DeleteObject(color);
        DeleteObject(mask);
        icon
    }
}

pub struct Tray {
    nid: NOTIFYICONDATAW,
}

impl Tray {
    pub fn new(hwnd: HWND, icon: HICON, tip: &str) -> Self {
        let mut nid: NOTIFYICONDATAW = unsafe { zeroed() };
        nid.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
        nid.hWnd = hwnd;
        nid.uID = 1;
        nid.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP;
        nid.uCallbackMessage = WM_TRAY;
        nid.hIcon = icon;
        let mut t = Tray { nid };
        t.set_tip(tip);
        t.add();
        t
    }
    pub fn add(&self) {
        unsafe { Shell_NotifyIconW(NIM_ADD, &self.nid) };
    }
    pub fn set_tip(&mut self, tip: &str) {
        let w: Vec<u16> = tip.encode_utf16().take(127).collect();
        self.nid.szTip = [0; 128];
        self.nid.szTip[..w.len()].copy_from_slice(&w);
        unsafe { Shell_NotifyIconW(NIM_MODIFY, &self.nid) };
    }
    /// Shows a Windows notification from the tray icon.
    pub fn notify(&self, title: &str, text: &str) {
        let mut n = self.nid;
        n.uFlags = NIF_INFO;
        n.dwInfoFlags = NIIF_INFO;
        let t: Vec<u16> = title.encode_utf16().take(63).collect();
        n.szInfoTitle[..t.len()].copy_from_slice(&t);
        let b: Vec<u16> = text.encode_utf16().take(255).collect();
        n.szInfo[..b.len()].copy_from_slice(&b);
        unsafe { Shell_NotifyIconW(NIM_MODIFY, &n) };
    }
    pub fn set_icon(&mut self, icon: HICON) {
        let old = self.nid.hIcon;
        self.nid.hIcon = icon;
        unsafe {
            Shell_NotifyIconW(NIM_MODIFY, &self.nid);
            DestroyIcon(old);
        }
    }
    pub fn remove(&self) {
        unsafe { Shell_NotifyIconW(NIM_DELETE, &self.nid) };
    }
}

pub enum Item<'a> {
    Cmd(u32, &'a str, bool),
    /// Greyed-out line of information.
    Info(String),
    Sub(&'a str, Vec<Item<'a>>),
    Sep,
}

fn build_menu(items: &[Item]) -> HMENU {
    unsafe {
        let menu = CreatePopupMenu();
        for it in items {
            match it {
                Item::Sep => {
                    AppendMenuW(menu, MF_SEPARATOR, 0, null());
                }
                Item::Info(text) => {
                    let t = wide(text);
                    AppendMenuW(menu, MF_STRING | MF_GRAYED, 0, t.as_ptr());
                }
                Item::Cmd(id, text, checked) => {
                    let t = wide(text);
                    let flags = MF_STRING | if *checked { MF_CHECKED } else { MF_UNCHECKED };
                    AppendMenuW(menu, flags, *id as usize, t.as_ptr());
                }
                Item::Sub(text, sub) => {
                    let t = wide(text);
                    AppendMenuW(menu, MF_POPUP, build_menu(sub) as usize, t.as_ptr());
                }
            }
        }
        menu
    }
}

/// Native popup menu at the cursor; returns the command id (0 = cancelled).
pub fn popup_menu(hwnd: HWND, items: &[Item]) -> u32 {
    unsafe {
        let menu = build_menu(items);
        let mut p = POINT { x: 0, y: 0 };
        GetCursorPos(&mut p);
        SetForegroundWindow(hwnd);
        let cmd = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_NONOTIFY, p.x, p.y, 0, hwnd, null());
        PostMessageW(hwnd, WM_NULL, 0, 0);
        DestroyMenu(menu); // also destroys submenus
        cmd as u32
    }
}

/// File picker for a WAV sound.
pub fn open_wav_dialog(owner: HWND) -> Option<PathBuf> {
    let filter: Vec<u16> = "Âm thanh WAV (*.wav) *.wav  ".encode_utf16().collect();
    let title = wide("Chọn file âm thanh WAV");
    let mut file = vec![0u16; 1024];
    unsafe {
        let mut ofn: OPENFILENAMEW = zeroed();
        ofn.lStructSize = size_of::<OPENFILENAMEW>() as u32;
        ofn.hwndOwner = owner;
        ofn.lpstrFilter = filter.as_ptr();
        ofn.lpstrFile = file.as_mut_ptr();
        ofn.nMaxFile = file.len() as u32;
        ofn.lpstrTitle = title.as_ptr();
        ofn.Flags = OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR;
        if GetOpenFileNameW(&mut ofn) == 0 {
            return None;
        }
    }
    let n = file.iter().position(|&c| c == 0).unwrap_or(file.len());
    Some(PathBuf::from(String::from_utf16_lossy(&file[..n])))
}

pub fn open_image_dialog(owner: HWND) -> Option<PathBuf> {
    let filter: Vec<u16> = "Ảnh (*.png;*.jpg;*.jpeg;*.webp;*.bmp)\0*.png;*.jpg;*.jpeg;*.webp;*.bmp\0\0"
        .encode_utf16()
        .collect();
    let title = wide("Chọn ảnh pet hoặc ảnh người toàn thân");
    let mut file = vec![0u16; 1024];
    unsafe {
        let mut ofn: OPENFILENAMEW = zeroed();
        ofn.lStructSize = size_of::<OPENFILENAMEW>() as u32;
        ofn.hwndOwner = owner;
        ofn.lpstrFilter = filter.as_ptr();
        ofn.lpstrFile = file.as_mut_ptr();
        ofn.nMaxFile = file.len() as u32;
        ofn.lpstrTitle = title.as_ptr();
        ofn.Flags = OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR;
        if GetOpenFileNameW(&mut ofn) == 0 {
            return None;
        }
    }
    let n = file.iter().position(|&c| c == 0).unwrap_or(file.len());
    Some(PathBuf::from(String::from_utf16_lossy(&file[..n])))
}

pub fn message(owner: HWND, text: &str) {
    let t = wide(text);
    let c = wide("MPets");
    unsafe { MessageBoxW(owner, t.as_ptr(), c.as_ptr(), MB_OK | MB_ICONINFORMATION) };
}

/// Visible top-level windows of a process.
pub fn windows_of(pid: u32) -> Vec<usize> {
    unsafe extern "system" fn cb(h: HWND, lp: LPARAM) -> BOOL {
        // SAFETY: `lp` is the (pid, list) pair owned by `windows_of` for the duration of the call.
        let (pid, out) = unsafe { &mut *(lp as *mut (u32, Vec<usize>)) };
        let mut p = 0u32;
        unsafe { GetWindowThreadProcessId(h, &mut p) };
        if p == *pid && unsafe { IsWindowVisible(h) } != 0 && unsafe { GetWindow(h, GW_OWNER) }.is_null() {
            out.push(h as usize);
        }
        1
    }
    let mut ctx = (pid, Vec::new());
    unsafe { EnumWindows(Some(cb), &mut ctx as *mut (u32, Vec<usize>) as LPARAM) };
    ctx.1
}

/// Visible, unowned top-level windows of Chromium browsers (Edge, Chrome).
pub fn browser_windows() -> Vec<usize> {
    unsafe extern "system" fn cb(h: HWND, lp: LPARAM) -> BOOL {
        // SAFETY: `lp` is the list owned by `browser_windows` for the duration of the call.
        let out = unsafe { &mut *(lp as *mut Vec<usize>) };
        let mut class = [0u16; 64];
        let n = unsafe { GetClassNameW(h, class.as_mut_ptr(), class.len() as i32) } as usize;
        if String::from_utf16_lossy(&class[..n]) == "Chrome_WidgetWin_1" && unsafe { IsWindowVisible(h) } != 0 && unsafe { GetWindow(h, GW_OWNER) }.is_null() {
            out.push(h as usize);
        }
        1
    }
    let mut out = Vec::new();
    unsafe { EnumWindows(Some(cb), &mut out as *mut Vec<usize> as LPARAM) };
    out
}

pub fn window_title(hwnd: usize) -> String {
    let mut buf = [0u16; 256];
    let n = unsafe { GetWindowTextW(hwnd as HWND, buf.as_mut_ptr(), buf.len() as i32) }.max(0) as usize;
    String::from_utf16_lossy(&buf[..n])
}

/// The window still exists (shown or hidden).
pub fn window_alive(hwnd: usize) -> bool {
    unsafe { IsWindow(hwnd as HWND) != 0 }
}

/// Moves a window and keeps it above normal windows.
/// Places another program's window topmost so what it shows covers (x, y, w, h), its top `cut`
/// pixels (a title bar it draws itself) above `y` for a window of ours to cover them. Its
/// invisible borders are left outside.
pub fn place_topmost_cut(hwnd: usize, x: i32, y: i32, w: i32, h: i32, cut: i32) {
    let (r, v) = (window_rect(hwnd), visible_rect(hwnd));
    let (ml, mt, mr, mb) = (v.left - r.left, v.top - r.top, r.right - v.right, r.bottom - v.bottom);
    unsafe { SetWindowPos(hwnd as HWND, HWND_TOPMOST, x - ml, y - cut - mt, w + ml + mr, h + cut + mt + mb, SWP_NOACTIVATE) };
}

/// Where a window shows on the screen, without the invisible borders Windows adds around it.
pub fn visible_rect(hwnd: usize) -> RECT {
    let mut v = RECT { left: 0, top: 0, right: 0, bottom: 0 };
    let ok = unsafe {
        windows_sys::Win32::Graphics::Dwm::DwmGetWindowAttribute(
            hwnd as HWND,
            windows_sys::Win32::Graphics::Dwm::DWMWA_EXTENDED_FRAME_BOUNDS as u32,
            &mut v as *mut RECT as *mut _,
            std::mem::size_of::<RECT>() as u32,
        )
    } == 0;
    if ok && v.right > v.left { v } else { window_rect(hwnd) }
}

/// Where any window is on the screen.
pub fn window_rect(hwnd: usize) -> RECT {
    let mut r = RECT { left: 0, top: 0, right: 0, bottom: 0 };
    unsafe { GetWindowRect(hwnd as HWND, &mut r) };
    r
}

/// Whether window `a` is in front of window `b`.
pub fn is_above(a: usize, b: usize) -> bool {
    unsafe {
        let mut h = GetWindow(b as HWND, GW_HWNDPREV);
        for _ in 0..500 {
            if h.is_null() {
                return false;
            }
            if h as usize == a {
                return true;
            }
            h = GetWindow(h, GW_HWNDPREV);
        }
        false
    }
}


/// Shows (without taking focus) or hides a window.
pub fn show_window(hwnd: usize, show: bool) {
    unsafe { ShowWindow(hwnd as HWND, if show { SW_SHOWNOACTIVATE } else { SW_HIDE }) };
}

/// Keeps `hwnd` above `owner`; it is also destroyed with it.
pub fn set_owner(hwnd: usize, owner: usize) {
    unsafe { windows_sys::Win32::UI::WindowsAndMessaging::SetWindowLongPtrW(hwnd as HWND, windows_sys::Win32::UI::WindowsAndMessaging::GWLP_HWNDPARENT, owner as isize) };
}

/// Asks a window to close.
pub fn close_window(hwnd: usize) {
    unsafe { PostMessageW(hwnd as HWND, WM_CLOSE, 0, 0) };
}

/// Yes/No question; true when the user picks Yes.
pub fn ask(owner: HWND, text: &str) -> bool {
    let t = wide(text);
    let c = wide("MPets");
    unsafe { MessageBoxW(owner, t.as_ptr(), c.as_ptr(), MB_YESNO | MB_ICONQUESTION) == IDYES }
}

/// Wakes the main loop from another thread.
pub fn post_wake(hwnd: usize) {
    unsafe { PostMessageW(hwnd as HWND, WM_WAKE, 0, 0) };
}

/// Claims the app-wide mutex. With `wait_secs` > 0 it keeps trying while another copy is
/// still closing (the old version right after an update).
pub fn single_instance(wait_secs: u32) -> bool {
    let name = wide("Local\\MPets_SingleInstance");
    for _ in 0..=wait_secs * 4 {
        unsafe {
            let h = CreateMutexW(null(), 0, name.as_ptr());
            if !h.is_null() && GetLastError() != ERROR_ALREADY_EXISTS {
                return true;
            }
            // Our own handle would keep the mutex alive after the other copy exits.
            if !h.is_null() {
                CloseHandle(h);
            }
        }
        if wait_secs > 0 {
            std::thread::sleep(std::time::Duration::from_millis(250));
        }
    }
    false
}

/// Sleeps until a window message arrives or the timeout elapses (high-resolution timer).
pub struct Waiter {
    timer: HANDLE,
}

impl Waiter {
    pub fn new() -> Self {
        let timer = unsafe {
            CreateWaitableTimerExW(null(), null(), CREATE_WAITABLE_TIMER_HIGH_RESOLUTION, TIMER_ALL_ACCESS)
        };
        let timer = if timer.is_null() {
            unsafe { CreateWaitableTimerExW(null(), null(), 0, TIMER_ALL_ACCESS) }
        } else {
            timer
        };
        Waiter { timer }
    }

    pub fn wait(&self, d: Duration) {
        if d.is_zero() {
            return;
        }
        let due: i64 = -((d.as_nanos() / 100).max(1) as i64);
        unsafe {
            SetWaitableTimer(self.timer, &due, 0, None, null(), 0);
            MsgWaitForMultipleObjects(1, &self.timer, 0, INFINITE, QS_ALLINPUT);
        }
    }
}

/// Puts WM_QUIT back after a modal loop consumed it.
pub fn post_quit() {
    unsafe { PostQuitMessage(0) };
}

/// Drains pending messages. Returns false on WM_QUIT.
pub fn pump() -> bool {
    unsafe {
        let mut msg: MSG = zeroed();
        while PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) != 0 {
            if msg.message == WM_QUIT {
                return false;
            }
            if msg.message == WM_KEYDOWN && (msg.wParam == VK_RETURN as usize || msg.wParam == VK_ESCAPE as usize) {
                let watched = INPUTS.with(|v| v.borrow().contains(&(msg.hwnd as usize)));
                if watched {
                    let kind = if msg.wParam == VK_RETURN as usize { EvKind::InputEnter } else { EvKind::InputEsc };
                    push(kind, GetParent(msg.hwnd));
                    continue;
                }
            }
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    true
}
