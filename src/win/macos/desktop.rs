use std::ffi::c_void;

use objc2::msg_send;
use objc2::rc::autoreleasepool;

use super::app::{self, from_cocoa, is_ours, own_number, own_rect, Id};
use super::ax;
use super::ffi::*;
use super::RECT;

/// One entry of the window server's window list.
struct WinInfo {
    id: u32,
    pid: i32,
    layer: i64,
    alpha: f64,
    on_screen: bool,
    /// Quartz points, top-left origin.
    bounds: CGRect,
    owner: String,
    name: String,
}

fn number(d: CFDictionaryRef, key: CFStringRef) -> Option<i64> {
    let v = unsafe { CFDictionaryGetValue(d, key) };
    if v.is_null() {
        return None;
    }
    let mut out = 0i64;
    (unsafe { CFNumberGetValue(v, kCFNumberSInt64Type, &mut out as *mut i64 as *mut c_void) } != 0).then_some(out)
}

fn float(d: CFDictionaryRef, key: CFStringRef) -> Option<f64> {
    let v = unsafe { CFDictionaryGetValue(d, key) };
    if v.is_null() {
        return None;
    }
    let mut out = 0f64;
    (unsafe { CFNumberGetValue(v, kCFNumberFloat64Type, &mut out as *mut f64 as *mut c_void) } != 0).then_some(out)
}

/// Windows front to back, as listed with `opt` relative to window `rel`.
fn list(opt: u32, rel: u32) -> Vec<WinInfo> {
    let mut out = Vec::new();
    unsafe {
        let arr = CGWindowListCopyWindowInfo(opt, rel);
        if arr.is_null() {
            return out;
        }
        for i in 0..CFArrayGetCount(arr) {
            let d = CFArrayGetValueAtIndex(arr, i);
            let mut bounds = CGRect::default();
            let b = CFDictionaryGetValue(d, kCGWindowBounds);
            if b.is_null() || !CGRectMakeWithDictionaryRepresentation(b, &mut bounds) {
                continue;
            }
            let on = CFDictionaryGetValue(d, kCGWindowIsOnscreen);
            out.push(WinInfo {
                id: number(d, kCGWindowNumber).unwrap_or(0) as u32,
                pid: number(d, kCGWindowOwnerPID).unwrap_or(0) as i32,
                layer: number(d, kCGWindowLayer).unwrap_or(0),
                alpha: float(d, kCGWindowAlpha).unwrap_or(1.0),
                on_screen: !on.is_null() && CFBooleanGetValue(on) != 0,
                bounds,
                owner: from_cfstr(CFDictionaryGetValue(d, kCGWindowOwnerName)).unwrap_or_default(),
                name: from_cfstr(CFDictionaryGetValue(d, kCGWindowName)).unwrap_or_default(),
            });
        }
        CFRelease(arr);
    }
    out
}

fn on_screen() -> Vec<WinInfo> {
    list(kCGWindowListOptionOnScreenOnly | kCGWindowListExcludeDesktopElements, kCGNullWindowID)
}

fn one(id: u32) -> Option<WinInfo> {
    list(kCGWindowListOptionIncludingWindow, id).into_iter().find(|w| w.id == id)
}

/// App pixels for Quartz points.
fn to_px(r: CGRect) -> RECT {
    let s = app::scale();
    RECT {
        left: (r.origin.x * s).round() as i32,
        top: (r.origin.y * s).round() as i32,
        right: ((r.origin.x + r.size.width) * s).round() as i32,
        bottom: ((r.origin.y + r.size.height) * s).round() as i32,
    }
}

fn my_pid() -> i32 {
    unsafe { getpid() }
}

/// An ordinary, visible window of another program.
fn normal(w: &WinInfo) -> bool {
    w.layer == 0 && w.alpha > 0.0 && w.pid != my_pid()
}

/// Frame of another program's window as it shows on screen. None if closed, hidden or minimized.
pub fn shown_window_rect(hwnd: usize) -> Option<RECT> {
    if let Some(r) = own_rect(hwnd) {
        return Some(r);
    }
    one(hwnd as u32).filter(|w| w.on_screen).map(|w| to_px(w.bounds))
}

/// Bounds of all monitors together.
pub fn virtual_screen() -> RECT {
    let mut ids = [0u32; 16];
    let mut n = 0u32;
    unsafe { CGGetActiveDisplayList(16, ids.as_mut_ptr(), &mut n) };
    let mut v: Option<RECT> = None;
    for &id in &ids[..n as usize] {
        let r = to_px(unsafe { CGDisplayBounds(id) });
        v = Some(match v {
            None => r,
            Some(a) => RECT { left: a.left.min(r.left), top: a.top.min(r.top), right: a.right.max(r.right), bottom: a.bottom.max(r.bottom) },
        });
    }
    v.unwrap_or_else(|| to_px(unsafe { CGDisplayBounds(CGMainDisplayID()) }))
}

/// Each monitor as (whole screen, work area without the menu bar and the Dock).
pub fn monitors() -> Vec<(RECT, RECT)> {
    autoreleasepool(|_| unsafe {
        let screens: Id = msg_send![objc2::class!(NSScreen), screens];
        if screens.is_null() {
            return Vec::new();
        }
        let n: usize = msg_send![screens, count];
        (0..n)
            .map(|i| {
                let s: Id = msg_send![screens, objectAtIndex: i];
                let full: CGRect = msg_send![s, frame];
                let work: CGRect = msg_send![s, visibleFrame];
                (from_cocoa(full), from_cocoa(work))
            })
            .collect()
    })
}

/// Other programs' windows the pet can see, front to back: (window, frame, can stand on it).
/// `out` is cleared and refilled so its memory is reused.
pub fn desktop_windows(_own: usize, out: &mut Vec<(usize, RECT, bool)>) {
    out.clear();
    for w in on_screen() {
        if !normal(&w) {
            continue;
        }
        let r = to_px(w.bounds);
        if r.right - r.left < 120 || r.bottom - r.top < 60 {
            continue;
        }
        out.push((w.id as usize, r, true));
    }
}

/// Whether a fullscreen app (game, video...) is in front.
pub fn fullscreen_app_active(_own: usize) -> bool {
    let Some(front) = on_screen().into_iter().find(normal) else { return false };
    let mut ids = [0u32; 16];
    let mut n = 0u32;
    unsafe { CGGetActiveDisplayList(16, ids.as_mut_ptr(), &mut n) };
    ids[..n as usize].iter().any(|&id| {
        let d = unsafe { CGDisplayBounds(id) };
        let b = front.bounds;
        b.origin.x <= d.origin.x && b.origin.y <= d.origin.y && b.origin.x + b.size.width >= d.origin.x + d.size.width && b.origin.y + b.size.height >= d.origin.y + d.size.height
    })
}

/// The front window of another program.
pub fn foreign_foreground() -> Option<usize> {
    on_screen().into_iter().find(normal).map(|w| w.id as usize)
}

/// Captures a screen region (screen coordinates). Pixels are 0xAARRGGBB, alpha = 255.
/// The capture stays in RAM only and is never saved. None without the Screen Recording
/// permission, which is never asked for here.
pub fn capture_screen(r: RECT) -> Option<Vec<u32>> {
    let (w, h) = (r.right - r.left, r.bottom - r.top);
    if w <= 0 || h <= 0 || !unsafe { CGPreflightScreenCaptureAccess() } {
        return None;
    }
    let s = app::scale();
    let area = CGRect::new(r.left as f64 / s, r.top as f64 / s, w as f64 / s, h as f64 / s);
    unsafe {
        let img = CGWindowListCreateImage(area, kCGWindowListOptionOnScreenOnly, kCGNullWindowID, kCGWindowImageDefault);
        if img.is_null() {
            return None;
        }
        let mut buf = vec![0u32; (w * h) as usize];
        let ctx = app::bitmap_context(&mut buf, w, h);
        CGContextDrawImage(ctx, CGRect::new(0.0, 0.0, w as f64, h as f64), img);
        CGContextRelease(ctx);
        CGImageRelease(img);
        Some(buf.into_iter().map(|c| c | 0xFF00_0000).collect())
    }
}

/// Visible top-level windows of a process.
pub fn windows_of(pid: u32) -> Vec<usize> {
    on_screen().into_iter().filter(|w| w.pid as u32 == pid && w.layer == 0).map(|w| w.id as usize).collect()
}

/// Visible windows of Chromium browsers, where the cinema player runs.
pub fn browser_windows() -> Vec<usize> {
    on_screen()
        .into_iter()
        .filter(|w| w.layer == 0 && matches!(w.owner.as_str(), "Google Chrome" | "Microsoft Edge" | "Chromium" | "Brave Browser"))
        .map(|w| w.id as usize)
        .collect()
}

/// A window's title (empty without the Screen Recording permission for other programs).
pub fn window_title(hwnd: usize) -> String {
    if is_ours(hwnd) {
        return "MPets".into();
    }
    one(hwnd as u32).map(|w| w.name).unwrap_or_default()
}

/// The window still exists (shown or hidden).
pub fn window_alive(hwnd: usize) -> bool {
    is_ours(hwnd) || one(hwnd as u32).is_some()
}

/// Puts another program's window at (x, y, w, h) with its top `cut` pixels (the title bar) above
/// that, in front of other windows. Needs the Accessibility permission, which is asked for once.
pub fn place_topmost_cut(hwnd: usize, x: i32, y: i32, w: i32, h: i32, cut: i32) {
    if let Some(win) = one(hwnd as u32) {
        ax::place(win.pid, win.id, win.bounds, RECT { left: x, top: y - cut, right: x + w, bottom: y + h });
    }
}

/// Minimizes another program's window or brings it back.
pub(super) fn show_foreign(hwnd: usize, show: bool) {
    if let Some(win) = one(hwnd as u32) {
        ax::minimize(win.pid, win.id, win.bounds, !show);
    }
}

/// Asks another program's window to close.
pub(super) fn close_foreign(hwnd: usize) {
    if let Some(win) = one(hwnd as u32) {
        ax::close(win.pid, win.id, win.bounds);
    }
}

/// Where a window shows on the screen.
pub fn visible_rect(hwnd: usize) -> RECT {
    window_rect(hwnd)
}

/// Where any window is on the screen.
pub fn window_rect(hwnd: usize) -> RECT {
    own_rect(hwnd).or_else(|| one(hwnd as u32).map(|w| to_px(w.bounds))).unwrap_or_default()
}

/// Whether window `a` is in front of window `b`.
pub fn is_above(a: usize, b: usize) -> bool {
    let id = |h: usize| own_number(h).unwrap_or(h as u32);
    let (a, b) = (id(a), id(b));
    let all = list(kCGWindowListOptionOnScreenOnly, kCGNullWindowID);
    let pos = |id: u32| all.iter().position(|w| w.id == id);
    matches!((pos(a), pos(b)), (Some(x), Some(y)) if x < y)
}
