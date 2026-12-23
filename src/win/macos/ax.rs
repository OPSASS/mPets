use std::ffi::c_void;
use std::ptr::null;
use std::sync::atomic::{AtomicBool, Ordering};

use super::app;
use super::ffi::*;
use super::RECT;

/// A CF object released when dropped.
struct Cf(CFTypeRef);

impl Drop for Cf {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe { CFRelease(self.0) };
        }
    }
}

/// Whether MPets may read and move other programs' windows. With `ask`, the system asks the
/// person once per run to allow it in Privacy & Security > Accessibility.
pub(super) fn trusted(ask: bool) -> bool {
    static ASKED: AtomicBool = AtomicBool::new(false);
    unsafe {
        if AXIsProcessTrusted() != 0 {
            return true;
        }
        if ask && !ASKED.swap(true, Ordering::Relaxed) {
            let d = Cf(CFDictionaryCreate(
                null(),
                &kAXTrustedCheckOptionPrompt as *const CFStringRef as *const CFTypeRef,
                &kCFBooleanTrue as *const CFBooleanRef as *const CFTypeRef,
                1,
                &kCFTypeDictionaryKeyCallBacks,
                &kCFTypeDictionaryValueCallBacks,
            ));
            return AXIsProcessTrustedWithOptions(d.0) != 0;
        }
    }
    false
}

fn attr(el: AXUIElementRef, name: &str) -> Option<Cf> {
    let key = Cf(cfstr(name));
    let mut out: CFTypeRef = null();
    let st = unsafe { AXUIElementCopyAttributeValue(el, key.0, &mut out) };
    (st == 0 && !out.is_null()).then_some(Cf(out))
}

fn attr_str(el: AXUIElementRef, name: &str) -> String {
    attr(el, name).and_then(|v| from_cfstr(v.0)).unwrap_or_default()
}

/// An element's frame in Quartz points.
fn frame(el: AXUIElementRef) -> Option<CGRect> {
    let pos = attr(el, "AXPosition")?;
    let size = attr(el, "AXSize")?;
    let mut r = CGRect::default();
    unsafe {
        (AXValueGetValue(pos.0, kAXValueCGPointType, &mut r.origin as *mut CGPoint as *mut c_void) != 0
            && AXValueGetValue(size.0, kAXValueCGSizeType, &mut r.size as *mut CGSize as *mut c_void) != 0)
            .then_some(r)
    }
}

fn to_px(r: CGRect) -> RECT {
    let s = app::scale();
    RECT {
        left: (r.origin.x * s).round() as i32,
        top: (r.origin.y * s).round() as i32,
        right: ((r.origin.x + r.size.width) * s).round() as i32,
        bottom: ((r.origin.y + r.size.height) * s).round() as i32,
    }
}

/// The Accessibility element of another program's window, matched by its window number or,
/// failing that, by where it is.
fn window(pid: i32, id: u32, bounds: CGRect) -> Option<Cf> {
    type GetWindow = unsafe extern "C" fn(AXUIElementRef, *mut u32) -> i32;
    let get: Option<GetWindow> = unsafe {
        let p = dlsym(RTLD_DEFAULT, c"_AXUIElementGetWindow".as_ptr());
        (!p.is_null()).then(|| std::mem::transmute::<*mut c_void, GetWindow>(p))
    };
    let app = Cf(unsafe { AXUIElementCreateApplication(pid) });
    unsafe { AXUIElementSetMessagingTimeout(app.0, 0.3) };
    let list = attr(app.0, "AXWindows")?;
    let n = unsafe { CFArrayGetCount(list.0) };
    let mut near = None;
    for i in 0..n {
        let w = unsafe { CFArrayGetValueAtIndex(list.0, i) };
        if let Some(get) = get {
            let mut wid = 0u32;
            if unsafe { get(w, &mut wid) } == 0 && wid == id {
                unsafe { CFRetain(w) };
                return Some(Cf(w));
            }
        }
        let same = frame(w).is_some_and(|f| (f.origin.x - bounds.origin.x).abs() < 2.0 && (f.origin.y - bounds.origin.y).abs() < 2.0);
        if same && near.is_none() {
            near = Some(w);
        }
    }
    near.map(|w| {
        unsafe { CFRetain(w) };
        Cf(w)
    })
}

fn set_point(el: AXUIElementRef, name: &str, kind: u32, value: *const c_void) -> bool {
    let key = Cf(cfstr(name));
    let v = Cf(unsafe { AXValueCreate(kind, value) });
    !v.0.is_null() && unsafe { AXUIElementSetAttributeValue(el, key.0, v.0) } == 0
}

/// Moves and sizes another program's window to `r` (pixels) and brings it forward.
pub(super) fn place(pid: i32, id: u32, bounds: CGRect, r: RECT) -> bool {
    if !trusted(true) {
        return false;
    }
    let Some(w) = window(pid, id, bounds) else { return false };
    let s = app::scale();
    let pos = CGPoint { x: r.left as f64 / s, y: r.top as f64 / s };
    let size = CGSize { width: (r.right - r.left) as f64 / s, height: (r.bottom - r.top) as f64 / s };
    let moved = set_point(w.0, "AXPosition", kAXValueCGPointType, &pos as *const CGPoint as *const c_void);
    let sized = set_point(w.0, "AXSize", kAXValueCGSizeType, &size as *const CGSize as *const c_void);
    let raise = Cf(cfstr("AXRaise"));
    unsafe { AXUIElementPerformAction(w.0, raise.0) };
    moved && sized
}

/// Minimizes another program's window, or brings it back.
pub(super) fn minimize(pid: i32, id: u32, bounds: CGRect, on: bool) {
    if !trusted(false) {
        return;
    }
    if let Some(w) = window(pid, id, bounds) {
        let key = Cf(cfstr("AXMinimized"));
        let v = if on { unsafe { kCFBooleanTrue } } else { unsafe { kCFBooleanFalse } };
        unsafe { AXUIElementSetAttributeValue(w.0, key.0, v) };
    }
}

/// Presses the close button of another program's window.
pub(super) fn close(pid: i32, id: u32, bounds: CGRect) {
    if !trusted(false) {
        return;
    }
    if let Some(button) = window(pid, id, bounds).and_then(|w| attr(w.0, "AXCloseButton")) {
        let press = Cf(cfstr("AXPress"));
        unsafe { AXUIElementPerformAction(button.0, press.0) };
    }
}

/// The control of another program under a point, as Accessibility describes it.
pub struct AxHit {
    pub role: String,
    pub subrole: String,
    /// The control, in pixels.
    pub rect: RECT,
    /// Its window, in pixels.
    pub window: RECT,
}

/// What is under screen point (x, y) in pixels; None without the Accessibility permission (never
/// asked for here), over MPets itself, or when the program does not answer quickly.
pub fn element_at(x: i32, y: i32) -> Option<AxHit> {
    if !trusted(false) {
        return None;
    }
    let s = app::scale();
    let sys = Cf(unsafe { AXUIElementCreateSystemWide() });
    unsafe { AXUIElementSetMessagingTimeout(sys.0, 0.15) };
    let mut el: AXUIElementRef = null();
    if unsafe { AXUIElementCopyElementAtPosition(sys.0, (x as f64 / s) as f32, (y as f64 / s) as f32, &mut el) } != 0 || el.is_null() {
        return None;
    }
    let el = Cf(el);
    let mut pid = 0;
    unsafe { AXUIElementGetPid(el.0, &mut pid) };
    if pid == unsafe { getpid() } {
        return None;
    }
    let rect = to_px(frame(el.0)?);
    let window = attr(el.0, "AXWindow").and_then(|w| frame(w.0)).map(to_px).unwrap_or(rect);
    Some(AxHit { role: attr_str(el.0, "AXRole"), subrole: attr_str(el.0, "AXSubrole"), rect, window })
}
