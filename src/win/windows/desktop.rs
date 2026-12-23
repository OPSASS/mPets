use std::mem::{size_of, zeroed};

use windows_sys::Win32::Foundation::{BOOL, HWND, LPARAM, RECT};
use windows_sys::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS};
use windows_sys::Win32::Graphics::Gdi::{
    EnumDisplayMonitors, GetMonitorInfoW, MonitorFromWindow, HDC, HMONITOR, MONITORINFO, MONITOR_DEFAULTTONEAREST,
};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

fn rect0() -> RECT {
    RECT { left: 0, top: 0, right: 0, bottom: 0 }
}

fn frame_rect(hwnd: HWND) -> Option<RECT> {
    unsafe {
        let mut r = rect0();
        let hr = DwmGetWindowAttribute(
            hwnd,
            DWMWA_EXTENDED_FRAME_BOUNDS as u32,
            &mut r as *mut _ as *mut _,
            size_of::<RECT>() as u32,
        );
        if hr == 0 || GetWindowRect(hwnd, &mut r) != 0 { Some(r) } else { None }
    }
}

fn cloaked(hwnd: HWND) -> bool {
    let mut v: u32 = 0;
    unsafe {
        DwmGetWindowAttribute(hwnd, DWMWA_CLOAKED as u32, &mut v as *mut _ as *mut _, 4) == 0 && v != 0
    }
}

fn class_name(hwnd: HWND) -> String {
    let mut buf = [0u16; 64];
    let n = unsafe { GetClassNameW(hwnd, buf.as_mut_ptr(), buf.len() as i32) };
    String::from_utf16_lossy(&buf[..n.max(0) as usize])
}

fn is_shell(hwnd: HWND) -> bool {
    matches!(
        class_name(hwnd).as_str(),
        "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd"
    )
}

/// Frame of another program's window as it shows on screen. None if closed, hidden or minimized.
pub fn shown_window_rect(hwnd: usize) -> Option<RECT> {
    let h = hwnd as HWND;
    unsafe {
        if IsWindow(h) == 0 || IsWindowVisible(h) == 0 || IsIconic(h) != 0 || cloaked(h) {
            return None;
        }
    }
    frame_rect(h)
}

/// Bounds of all monitors together.
pub fn virtual_screen() -> RECT {
    unsafe {
        RECT {
            left: GetSystemMetrics(SM_XVIRTUALSCREEN),
            top: GetSystemMetrics(SM_YVIRTUALSCREEN),
            right: GetSystemMetrics(SM_XVIRTUALSCREEN) + GetSystemMetrics(SM_CXVIRTUALSCREEN),
            bottom: GetSystemMetrics(SM_YVIRTUALSCREEN) + GetSystemMetrics(SM_CYVIRTUALSCREEN),
        }
    }
}

unsafe extern "system" fn enum_monitors_cb(m: HMONITOR, _: HDC, _: *mut RECT, lp: LPARAM) -> BOOL {
    let list = unsafe { &mut *(lp as *mut Vec<(RECT, RECT)>) };
    let mut mi: MONITORINFO = unsafe { zeroed() };
    mi.cbSize = size_of::<MONITORINFO>() as u32;
    if unsafe { GetMonitorInfoW(m, &mut mi) } != 0 {
        list.push((mi.rcMonitor, mi.rcWork));
    }
    1
}

/// Each monitor as (whole screen, work area without the taskbar).
pub fn monitors() -> Vec<(RECT, RECT)> {
    let mut mons = Vec::new();
    unsafe { EnumDisplayMonitors(std::ptr::null_mut(), std::ptr::null(), Some(enum_monitors_cb), &mut mons as *mut _ as LPARAM) };
    mons
}

struct EnumCtx {
    own: usize,
    wins: Vec<(usize, RECT, bool)>,
}

unsafe extern "system" fn enum_windows_cb(hwnd: HWND, lp: LPARAM) -> BOOL {
    let ctx = unsafe { &mut *(lp as *mut EnumCtx) };
    if hwnd as usize == ctx.own {
        return 1;
    }
    unsafe {
        if IsWindowVisible(hwnd) == 0 || IsIconic(hwnd) != 0 || cloaked(hwnd) {
            return 1;
        }
        let ex = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
        if ex & WS_EX_TRANSPARENT != 0 || GetWindowTextLengthW(hwnd) == 0 || is_shell(hwnd) {
            return 1;
        }
        let Some(r) = frame_rect(hwnd) else { return 1 };
        if r.right - r.left < 120 || r.bottom - r.top < 60 {
            return 1;
        }
        // Tool windows still occlude but don't act as standing surfaces.
        ctx.wins.push((hwnd as usize, r, ex & WS_EX_TOOLWINDOW == 0));
    }
    1
}

/// Other programs' windows the pet can see, front to back: (window, frame, can stand on it).
/// `out` is cleared and refilled so its memory is reused.
pub fn desktop_windows(own: usize, out: &mut Vec<(usize, RECT, bool)>) {
    out.clear();
    let mut ctx = EnumCtx { own, wins: std::mem::take(out) };
    unsafe { EnumWindows(Some(enum_windows_cb), &mut ctx as *mut EnumCtx as LPARAM) };
    *out = ctx.wins;
}

/// Whether a fullscreen app (game, video...) is in front.
pub fn fullscreen_app_active(own: usize) -> bool {
    unsafe {
        let fg = GetForegroundWindow();
        if fg.is_null() || fg as usize == own || is_shell(fg) {
            return false;
        }
        // Maximized windows (even with an auto-hide taskbar) or windows with a title bar are not fullscreen.
        let style = GetWindowLongW(fg, GWL_STYLE) as u32;
        if IsZoomed(fg) != 0 || style & WS_CAPTION == WS_CAPTION {
            return false;
        }
        let mut r = rect0();
        if GetWindowRect(fg, &mut r) == 0 {
            return false;
        }
        let mut mi: MONITORINFO = zeroed();
        mi.cbSize = size_of::<MONITORINFO>() as u32;
        if GetMonitorInfoW(MonitorFromWindow(fg, MONITOR_DEFAULTTONEAREST), &mut mi) == 0 {
            return false;
        }
        let m = mi.rcMonitor;
        r.left <= m.left && r.top <= m.top && r.right >= m.right && r.bottom >= m.bottom
    }
}
