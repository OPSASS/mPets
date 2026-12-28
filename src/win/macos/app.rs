use std::cell::{Cell, RefCell};
use std::ffi::{c_void, CString};
use std::ptr::null_mut;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use objc2::rc::autoreleasepool;
use objc2::runtime::{AnyClass, AnyObject, AnyProtocol, Bool, ClassBuilder, Sel};
use objc2::{class, msg_send, sel};

use super::ffi::*;
use super::{cursor, resize_zone, Ev, EvKind, Item, WinKind, HICON, HWND, RECT};

pub(super) type Id = *mut AnyObject;

/// An autoreleased NSString.
pub(super) fn nsstring(s: &str) -> Id {
    let c = CString::new(s.replace('\0', "")).unwrap_or_default();
    unsafe { msg_send![class!(NSString), stringWithUTF8String: c.as_ptr()] }
}

/// A Rust string from an NSString.
pub(super) fn from_nsstring(s: Id) -> String {
    if s.is_null() {
        return String::new();
    }
    let p: *const std::ffi::c_char = unsafe { msg_send![s, UTF8String] };
    if p.is_null() {
        return String::new();
    }
    unsafe { std::ffi::CStr::from_ptr(p) }.to_string_lossy().into_owned()
}

/// The shared NSApplication, set up on first use as an accessory app (no Dock icon, no menu bar).
/// AppKit may only be used on the main thread. Elsewhere, as in tests, windows are kept
/// without a native window: they draw into their buffer and nothing shows.
pub(super) fn on_main() -> bool {
    unsafe { pthread_main_np() != 0 }
}

/// The shared NSApplication, or nil off the main thread.
pub(super) fn app() -> Id {
    if !on_main() {
        return null_mut();
    }
    static ONCE: std::sync::Once = std::sync::Once::new();
    let app: Id = unsafe { msg_send![class!(NSApplication), sharedApplication] };
    ONCE.call_once(|| unsafe {
        // Holding a letter repeats it: the accent popup needs a real text field to pick into.
        let off: Id = msg_send![class!(NSNumber), numberWithBool: Bool::NO];
        let defaults: Id = msg_send![class!(NSDictionary), dictionaryWithObject: off, forKey: nsstring("ApplePressAndHoldEnabled")];
        let store: Id = msg_send![class!(NSUserDefaults), standardUserDefaults];
        let _: () = msg_send![store, registerDefaults: defaults];
        let _: Bool = msg_send![app, setActivationPolicy: 1isize];
        let _: () = msg_send![app, finishLaunching];
    });
    app
}

/// Frame of the primary screen in Cocoa points and its backing scale.
pub(super) fn screen0() -> (CGRect, f64) {
    unsafe {
        let screens: Id = msg_send![class!(NSScreen), screens];
        let first: Id = if screens.is_null() { null_mut() } else { msg_send![screens, firstObject] };
        if first.is_null() {
            return (CGRect::new(0.0, 0.0, 1440.0, 900.0), 2.0);
        }
        let frame: CGRect = msg_send![first, frame];
        let scale: f64 = msg_send![first, backingScaleFactor];
        (frame, if scale > 0.0 { scale } else { 1.0 })
    }
}

/// The app works in pixels of the primary screen, top-left origin (Quartz points times the scale).
pub(super) fn scale() -> f64 {
    screen0().1
}

/// A Cocoa screen rectangle (points, bottom-left origin) for an app rectangle in pixels.
pub(super) fn to_cocoa(x: i32, y: i32, w: i32, h: i32) -> CGRect {
    let (f, s) = screen0();
    let (pw, ph) = (w as f64 / s, h as f64 / s);
    CGRect::new(x as f64 / s, f.size.height - y as f64 / s - ph, pw, ph)
}

/// An app rectangle in pixels for a Cocoa screen rectangle.
pub(super) fn from_cocoa(r: CGRect) -> RECT {
    let (f, s) = screen0();
    let top = f.size.height - (r.origin.y + r.size.height);
    RECT {
        left: (r.origin.x * s).round() as i32,
        top: (top * s).round() as i32,
        right: ((r.origin.x + r.size.width) * s).round() as i32,
        bottom: ((top + r.size.height) * s).round() as i32,
    }
}

extern "C" fn yes(_: *mut AnyObject, _: Sel) -> Bool {
    Bool::YES
}

extern "C" fn no(_: *mut AnyObject, _: Sel) -> Bool {
    Bool::NO
}

extern "C" fn yes_for(_: *mut AnyObject, _: Sel, _: *mut AnyObject) -> Bool {
    Bool::YES
}

extern "C" fn tray_clicked(_: *mut AnyObject, _: Sel, _: *mut AnyObject) {
    let ev: Id = unsafe { msg_send![app(), currentEvent] };
    let (kind, flags): (usize, usize) = if ev.is_null() { (0, 0) } else { unsafe { (msg_send![ev, type], msg_send![ev, modifierFlags]) } };
    let menu = kind == 4 || kind == 3 || flags & (1 << 18) != 0;
    push(if menu { EvKind::TrayMenu } else { EvKind::TrayClick }, TRAY_OWNER.with(|o| o.get()));
}

extern "C" fn menu_picked(_: *mut AnyObject, _: Sel, sender: *mut AnyObject) {
    let tag: isize = unsafe { msg_send![sender, tag] };
    PICKED.with(|p| p.set(tag as u32));
}

fn define(name: &std::ffi::CStr, sup: &AnyClass, f: impl FnOnce(&mut ClassBuilder)) -> &'static AnyClass {
    if let Some(c) = AnyClass::get(name) {
        return c;
    }
    let mut b = ClassBuilder::new(name, sup).expect("class name taken");
    f(&mut b);
    b.register()
}

/// Panels that never become key: the pet and overlays do not take focus when clicked.
fn panel_class() -> &'static AnyClass {
    define(c"MPetsPanel", class!(NSPanel), |b| unsafe {
        b.add_method(sel!(canBecomeKeyWindow), no as extern "C" fn(_, _) -> _);
        b.add_method(sel!(canBecomeMainWindow), no as extern "C" fn(_, _) -> _);
    })
}

/// Borderless windows that may take keyboard focus (menus and dialogs).
fn window_class() -> &'static AnyClass {
    define(c"MPetsWindow", class!(NSWindow), |b| unsafe {
        b.add_method(sel!(canBecomeKeyWindow), yes as extern "C" fn(_, _) -> _);
        b.add_method(sel!(canBecomeMainWindow), yes as extern "C" fn(_, _) -> _);
    })
}

/// The content view: takes the first click even when the app is not active, and is a text
/// input client so input methods (Vietnamese Telex and VNI, Chinese, ...) can type into the
/// app's text boxes.
fn view_class() -> &'static AnyClass {
    define(c"MPetsView", class!(NSView), |b| unsafe {
        b.add_method(sel!(acceptsFirstMouse:), yes_for as extern "C" fn(_, _, _) -> _);
        // Input methods only serve the first responder of the key window.
        b.add_method(sel!(acceptsFirstResponder), yes as extern "C" fn(_, _) -> _);
        if let Some(p) = AnyProtocol::get(c"NSTextInputClient") {
            b.add_protocol(p);
        }
        b.add_method(sel!(insertText:replacementRange:), insert_text as extern "C" fn(_, _, _, _));
        b.add_method(sel!(setMarkedText:selectedRange:replacementRange:), set_marked_text as extern "C" fn(_, _, _, _, _));
        b.add_method(sel!(unmarkText), unmark_text as extern "C" fn(_, _));
        b.add_method(sel!(hasMarkedText), has_marked_text as extern "C" fn(_, _) -> _);
        b.add_method(sel!(markedRange), marked_range as extern "C" fn(_, _) -> _);
        b.add_method(sel!(selectedRange), selected_range as extern "C" fn(_, _) -> _);
        b.add_method(sel!(validAttributesForMarkedText), valid_attributes as extern "C" fn(_, _) -> _);
        b.add_method(sel!(attributedSubstringForProposedRange:actualRange:), no_substring as extern "C" fn(_, _, _, _) -> _);
        b.add_method(sel!(characterIndexForPoint:), no_index as extern "C" fn(_, _, _) -> _);
        b.add_method(sel!(firstRectForCharacterRange:actualRange:), first_rect as extern "C" fn(_, _, _, _) -> _);
        b.add_method(sel!(doCommandBySelector:), do_command as extern "C" fn(_, _, _));
    })
}

thread_local!(static TYPED_TO: Cell<usize> = const { Cell::new(0) });
// UTF-16 units of the text an input method is still composing, already typed into the box:
// it is backspaced over when the composition changes or is committed.
thread_local!(static MARKED: Cell<usize> = const { Cell::new(0) });
thread_local!(static ANSWERED: Cell<bool> = const { Cell::new(false) });

/// The string of an NSString or NSAttributedString.
fn plain(s: Id) -> Id {
    if s.is_null() {
        return s;
    }
    let attributed: Bool = unsafe { msg_send![s, isKindOfClass: class!(NSAttributedString)] };
    if attributed.as_bool() {
        unsafe { msg_send![s, string] }
    } else {
        s
    }
}

/// Types the UTF-16 units of `s` into window `to`, returning how many.
fn type_units(s: Id, to: usize) -> usize {
    let s = plain(s);
    if s.is_null() {
        return 0;
    }
    let n: usize = unsafe { msg_send![s, length] };
    for i in 0..n {
        let u: u16 = unsafe { msg_send![s, characterAtIndex: i] };
        if !(0xF700..=0xF8FF).contains(&u) {
            push(EvKind::Char(u), to);
        }
    }
    n
}

/// Takes back the composing text typed so far.
fn erase_marked(to: usize) {
    for _ in 0..MARKED.with(|m| m.replace(0)) {
        push(EvKind::Char(0x08), to);
    }
}

extern "C" fn insert_text(_: *mut AnyObject, _: Sel, s: Id, _: NSRange) {
    ANSWERED.with(|a| a.set(true));
    let to = TYPED_TO.with(|t| t.get());
    if to != 0 {
        erase_marked(to);
        type_units(s, to);
    }
}

extern "C" fn set_marked_text(_: *mut AnyObject, _: Sel, s: Id, _: NSRange, _: NSRange) {
    ANSWERED.with(|a| a.set(true));
    let to = TYPED_TO.with(|t| t.get());
    if to != 0 {
        erase_marked(to);
        let n = type_units(s, to);
        MARKED.with(|m| m.set(n));
    }
}

extern "C" fn unmark_text(_: *mut AnyObject, _: Sel) {
    ANSWERED.with(|a| a.set(true));
    MARKED.with(|m| m.set(0));
}

extern "C" fn has_marked_text(_: *mut AnyObject, _: Sel) -> Bool {
    Bool::new(MARKED.with(|m| m.get()) > 0)
}

extern "C" fn marked_range(_: *mut AnyObject, _: Sel) -> NSRange {
    match MARKED.with(|m| m.get()) {
        0 => NSRange { location: NS_NOT_FOUND, length: 0 },
        n => NSRange { location: 0, length: n },
    }
}

extern "C" fn selected_range(_: *mut AnyObject, _: Sel) -> NSRange {
    NSRange { location: MARKED.with(|m| m.get()), length: 0 }
}

extern "C" fn valid_attributes(_: *mut AnyObject, _: Sel) -> Id {
    unsafe { msg_send![class!(NSArray), array] }
}

extern "C" fn no_substring(_: *mut AnyObject, _: Sel, _: NSRange, _: *mut NSRange) -> Id {
    null_mut()
}

extern "C" fn no_index(_: *mut AnyObject, _: Sel, _: CGPoint) -> usize {
    NS_NOT_FOUND
}

/// Where the input method shows its candidate list: under the window's bottom left corner.
extern "C" fn first_rect(this: *mut AnyObject, _: Sel, _: NSRange, _: *mut NSRange) -> CGRect {
    let w: Id = unsafe { msg_send![this, window] };
    if w.is_null() {
        return CGRect::default();
    }
    let f: CGRect = unsafe { msg_send![w, frame] };
    CGRect::new(f.origin.x, f.origin.y, 1.0, 1.0)
}

/// Keys the text system turns into editing commands rather than text.
extern "C" fn do_command(_: *mut AnyObject, _: Sel, cmd: Sel) {
    ANSWERED.with(|a| a.set(true));
    let to = TYPED_TO.with(|t| t.get());
    let u = if cmd == sel!(deleteBackward:) {
        0x08
    } else if cmd == sel!(insertNewline:) {
        0x0D
    } else if cmd == sel!(insertTab:) {
        0x09
    } else if cmd == sel!(cancelOperation:) {
        0x1B
    } else {
        return;
    };
    if to != 0 {
        push(EvKind::Char(u), to);
    }
}

/// Hands a key event to the input methods through the content view of window `to`, which
/// types the result into it; false when that window has no such view or nothing answered.
fn type_through_input_method(e: Id, to: usize) -> bool {
    unsafe {
        let w = to as Id;
        let ours: Bool = msg_send![w, isKindOfClass: window_class()];
        if !ours.as_bool() {
            return false;
        }
        let view: Id = msg_send![w, contentView];
        if view.is_null() {
            return false;
        }
        if TYPED_TO.with(|t| t.replace(to)) != to {
            MARKED.with(|m| m.set(0));
        }
        let composing = MARKED.with(|m| m.get()) > 0;
        ANSWERED.with(|a| a.set(false));
        let events: Id = msg_send![class!(NSArray), arrayWithObject: e];
        let _: () = msg_send![view, interpretKeyEvents: events];
        let repeat: Bool = msg_send![e, isARepeat];
        composing || repeat.as_bool() || ANSWERED.with(|a| a.get())
    }
}

/// Receives the status item's clicks and the native menu's picks.
fn target() -> Id {
    thread_local!(static T: Cell<usize> = const { Cell::new(0) });
    T.with(|t| {
        if t.get() == 0 {
            let cls = define(c"MPetsTarget", class!(NSObject), |b| unsafe {
                b.add_method(sel!(trayClicked:), tray_clicked as extern "C" fn(_, _, _));
                b.add_method(sel!(menuPicked:), menu_picked as extern "C" fn(_, _, _));
            });
            let obj: Id = unsafe { msg_send![cls, new] };
            t.set(obj as usize);
        }
        t.get() as Id
    })
}

thread_local!(static EVENTS: RefCell<Vec<Ev>> = const { RefCell::new(Vec::new()) });
thread_local!(static WINDOWS: RefCell<Vec<*mut Inner>> = const { RefCell::new(Vec::new()) });
thread_local!(static GRIPS: RefCell<Vec<(usize, i32, Option<RECT>)>> = const { RefCell::new(Vec::new()) });
thread_local!(static CAPTURE: Cell<usize> = const { Cell::new(0) });
thread_local!(static LAST_MOVE: Cell<(f32, f32)> = const { Cell::new((0.0, 0.0)) });
thread_local!(static LAST_KEY: Cell<usize> = const { Cell::new(0) });
thread_local!(static RESIZE_CURSOR: Cell<bool> = const { Cell::new(false) });
thread_local!(static TRAY_OWNER: Cell<usize> = const { Cell::new(0) });
thread_local!(static PICKED: Cell<u32> = const { Cell::new(0) });
static QUIT: AtomicBool = AtomicBool::new(false);
const WAKE: i16 = 0x4D50;

pub(super) fn push(kind: EvKind, hwnd: usize) {
    EVENTS.with(|q| q.borrow_mut().push(Ev { kind, hwnd }));
}

pub fn take_events() -> Vec<Ev> {
    EVENTS.with(|q| std::mem::take(&mut *q.borrow_mut()))
}

/// Puts events back in the queue (taken out by a modal loop that does not handle them).
pub fn requeue(evs: Vec<Ev>) {
    EVENTS.with(|q| q.borrow_mut().extend(evs));
}

/// One of our windows, by its handle.
fn ours(hwnd: usize) -> Option<*mut Inner> {
    WINDOWS.with(|w| w.borrow().iter().copied().find(|&p| unsafe { (*p).hwnd } == hwnd))
}

pub(super) fn is_ours(hwnd: usize) -> bool {
    ours(hwnd).is_some()
}

pub fn set_resize_grip(hwnd: usize, px: i32) {
    set_grip(hwnd, px, None);
}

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

/// Shows the resize arrows while the cursor is on a resizing edge of one of our windows.
fn update_resize_cursor(c: (f32, f32)) {
    let zone = GRIPS.with(|g| {
        g.borrow().iter().find_map(|&(hwnd, grip, frame)| {
            let inner = ours(hwnd)?;
            let (x0, y0, w, h) = unsafe { ((*inner).x.get(), (*inner).y.get(), (*inner).w, (*inner).h) };
            let f = frame.unwrap_or(RECT { left: 0, top: 0, right: w, bottom: h });
            let (x, y) = (c.0 as i32 - x0 - f.left, c.1 as i32 - y0 - f.top);
            let (fw, fh) = (f.right - f.left, f.bottom - f.top);
            if x < 0 || y < 0 || x >= fw || y >= fh {
                return None;
            }
            let (l, r, t, b) = resize_zone(x, y, fw, fh, grip);
            (l || r || t || b).then_some((l || r, t || b))
        })
    });
    let on = zone.is_some();
    if on || RESIZE_CURSOR.with(|r| r.get()) {
        let cur: Id = unsafe {
            match zone {
                Some((true, false)) => msg_send![class!(NSCursor), resizeLeftRightCursor],
                Some((false, true)) => msg_send![class!(NSCursor), resizeUpDownCursor],
                Some(_) => msg_send![class!(NSCursor), crosshairCursor],
                None => msg_send![class!(NSCursor), arrowCursor],
            }
        };
        let _: () = unsafe { msg_send![cur, set] };
        RESIZE_CURSOR.with(|r| r.set(on));
    }
}

/// Windows virtual-key code for a macOS key code.
fn vk_of(code: u16) -> Option<u16> {
    const LETTERS: [(u16, u8); 26] = [
        (0, b'A'), (11, b'B'), (8, b'C'), (2, b'D'), (14, b'E'), (3, b'F'), (5, b'G'), (4, b'H'), (34, b'I'), (38, b'J'),
        (40, b'K'), (37, b'L'), (46, b'M'), (45, b'N'), (31, b'O'), (35, b'P'), (12, b'Q'), (15, b'R'), (1, b'S'), (17, b'T'),
        (32, b'U'), (9, b'V'), (13, b'W'), (7, b'X'), (16, b'Y'), (6, b'Z'),
    ];
    const DIGITS: [(u16, u8); 10] = [(29, b'0'), (18, b'1'), (19, b'2'), (20, b'3'), (21, b'4'), (23, b'5'), (22, b'6'), (26, b'7'), (28, b'8'), (25, b'9')];
    if let Some(&(_, v)) = LETTERS.iter().chain(DIGITS.iter()).find(|e| e.0 == code) {
        return Some(v as u16);
    }
    Some(match code {
        36 | 76 => 0x0D,
        48 => 0x09,
        49 => 0x20,
        51 => 0x08,
        53 => 0x1B,
        56 | 60 => 0x10,
        59 | 62 => 0x11,
        58 | 61 => 0x12,
        115 => 0x24,
        116 => 0x21,
        117 => 0x2E,
        119 => 0x23,
        121 => 0x22,
        123 => 0x25,
        124 => 0x27,
        125 => 0x28,
        126 => 0x26,
        _ => return None,
    })
}

/// Queues the typed characters of a key event as WM_CHAR-style UTF-16 units.
fn push_chars(e: Id, hwnd: usize) {
    let (flags, chars): (usize, Id) = unsafe { (msg_send![e, modifierFlags], msg_send![e, characters]) };
    if chars.is_null() {
        return;
    }
    let n: usize = unsafe { msg_send![chars, length] };
    let command = flags & (1 << 20) != 0;
    for i in 0..n {
        let u: u16 = unsafe { msg_send![chars, characterAtIndex: i] };
        let u = match u {
            0x7F => 0x08,
            0x03 => 0x0D,
            _ => u,
        };
        if command {
            if u == b'v' as u16 || u == b'V' as u16 {
                push(EvKind::Char(0x16), hwnd);
            }
            continue;
        }
        if (0xF700..=0xF8FF).contains(&u) {
            continue;
        }
        push(EvKind::Char(u), hwnd);
    }
}

fn set_capture(hwnd: usize) {
    let old = CAPTURE.with(|c| c.replace(hwnd));
    if old != 0 && old != hwnd {
        push(EvKind::CaptureLost, old);
    }
    LAST_MOVE.with(|m| m.set(cursor()));
}

/// Sends the mouse to `hwnd` wherever it goes, until `release_mouse`.
pub fn capture_mouse(hwnd: usize) {
    set_capture(hwnd);
}

pub fn release_mouse(hwnd: usize) {
    if CAPTURE.with(|c| c.get()) == hwnd && hwnd != 0 {
        CAPTURE.with(|c| c.set(0));
        push(EvKind::CaptureLost, hwnd);
    }
}

/// Turns one NSEvent into app events; returns whether AppKit should still see it.
fn translate(e: Id) -> bool {
    let kind: usize = unsafe { msg_send![e, type] };
    let win: Id = unsafe { msg_send![e, window] };
    let hwnd = win as usize;
    let mine = is_ours(hwnd);
    match kind {
        1 if mine => {
            set_capture(hwnd);
            push(EvKind::LDown, hwnd);
        }
        2 => {
            let cap = CAPTURE.with(|c| c.get());
            let to = if cap != 0 { cap } else { hwnd };
            if is_ours(to) {
                push(EvKind::LUp, to);
            }
            if cap != 0 {
                CAPTURE.with(|c| c.set(0));
                push(EvKind::CaptureLost, cap);
            }
        }
        3 if mine => push(EvKind::RDown, hwnd),
        4 if mine => push(EvKind::RUp, hwnd),
        22 if mine => {
            let dy: f64 = unsafe { msg_send![e, scrollingDeltaY] };
            let precise: Bool = unsafe { msg_send![e, hasPreciseScrollingDeltas] };
            let notches = if precise.as_bool() { dy / 10.0 } else { dy };
            let d = (notches * 120.0).round().clamp(-32000.0, 32000.0) as i16;
            if d != 0 {
                push(EvKind::Wheel(d), hwnd);
            }
        }
        10 => {
            let key = LAST_KEY.with(|k| k.get());
            let to = if mine { hwnd } else { key };
            if to != 0 {
                let code: u16 = unsafe { msg_send![e, keyCode] };
                match vk_of(code) {
                    Some(0x1B) => push(EvKind::Escape, to),
                    Some(vk) => push(EvKind::KeyDown(vk), to),
                    None => {}
                }
                let flags: usize = unsafe { msg_send![e, modifierFlags] };
                let command = flags & (1 << 20) != 0;
                if command || !type_through_input_method(e, to) {
                    push_chars(e, to);
                }
            }
            return false;
        }
        11 => {
            let key = LAST_KEY.with(|k| k.get());
            let to = if mine { hwnd } else { key };
            if to != 0 {
                let code: u16 = unsafe { msg_send![e, keyCode] };
                if let Some(vk) = vk_of(code) {
                    push(EvKind::KeyUp(vk), to);
                }
            }
            return false;
        }
        15 => {
            let sub: i16 = unsafe { msg_send![e, subtype] };
            if sub == WAKE {
                let to: isize = unsafe { msg_send![e, data1] };
                push(EvKind::Wake, to as usize);
                return false;
            }
        }
        _ => {}
    }
    true
}

/// Lets clicks through the see-through pixels of each window, as layered windows do on Windows.
fn update_hit_testing(c: (f32, f32)) {
    let held = CAPTURE.with(|c| c.get());
    WINDOWS.with(|w| {
        for &p in w.borrow().iter() {
            let i = unsafe { &mut *p };
            let solid = if i.click_through || i.kind == WinKind::Overlay {
                false
            } else if held == i.hwnd {
                true
            } else {
                i.alpha_at(c.0 as i32 - i.x.get(), c.1 as i32 - i.y.get()) > 0
            };
            if i.ignoring == solid {
                i.ignoring = !solid;
                let _: () = unsafe { msg_send![i.win, setIgnoresMouseEvents: Bool::new(!solid)] };
            }
        }
    });
}

/// Queues Deactivate for one of our windows that stopped being the key window.
fn update_key_window() {
    let key: Id = unsafe { msg_send![app(), keyWindow] };
    let key = if is_ours(key as usize) { key as usize } else { 0 };
    let old = LAST_KEY.with(|k| k.replace(key));
    if old != 0 && old != key && is_ours(old) {
        push(EvKind::Deactivate, old);
    }
}

/// Drains pending events. Returns false once the app is told to quit.
pub fn pump() -> bool {
    let app = app();
    if app.is_null() {
        return !QUIT.load(Ordering::Relaxed);
    }
    autoreleasepool(|_| unsafe {
        let past: Id = msg_send![class!(NSDate), distantPast];
        let mode = nsstring("kCFRunLoopDefaultMode");
        loop {
            let e: Id = msg_send![app, nextEventMatchingMask: u64::MAX, untilDate: past, inMode: mode, dequeue: Bool::YES];
            if e.is_null() {
                break;
            }
            if translate(e) {
                let _: () = msg_send![app, sendEvent: e];
            }
        }
        let c = cursor();
        let cap = CAPTURE.with(|c| c.get());
        if cap != 0 && LAST_MOVE.with(|m| m.replace(c)) != c {
            push(EvKind::Move, cap);
        }
        update_hit_testing(c);
        update_resize_cursor(c);
        update_key_window();
    });
    !QUIT.load(Ordering::Relaxed)
}

/// Makes the next `pump` report the end (after a modal loop consumed it).
pub fn post_quit() {
    QUIT.store(true, Ordering::Relaxed);
}

/// Wakes the main loop from another thread.
pub fn post_wake(hwnd: usize) {
    autoreleasepool(|_| unsafe {
        let e: Id = msg_send![
            class!(NSEvent),
            otherEventWithType: 15usize,
            location: CGPoint::default(),
            modifierFlags: 0usize,
            timestamp: 0f64,
            windowNumber: 0isize,
            context: null_mut::<AnyObject>(),
            subtype: WAKE,
            data1: hwnd as isize,
            data2: 0isize
        ];
        let app: Id = msg_send![class!(NSApplication), sharedApplication];
        let _: () = msg_send![app, postEvent: e, atStart: Bool::NO];
    });
}

/// Sleeps until an event arrives or the timeout elapses.
pub struct Waiter;

impl Waiter {
    pub fn new() -> Self {
        Waiter
    }

    pub fn wait(&self, d: Duration) {
        if d.is_zero() {
            return;
        }
        let app = app();
        if app.is_null() {
            std::thread::sleep(d);
            return;
        }
        autoreleasepool(|_| unsafe {
            let until: Id = msg_send![class!(NSDate), dateWithTimeIntervalSinceNow: d.as_secs_f64()];
            let mode = nsstring("kCFRunLoopDefaultMode");
            let _: Id = msg_send![app, nextEventMatchingMask: u64::MAX, untilDate: until, inMode: mode, dequeue: Bool::NO];
        });
    }
}

/// Window levels. Bubbles share the pets' level and app windows sit over both, so a pet never
/// covers their buttons.
const PET_LEVEL: isize = 25;
const DIALOG_LEVEL: isize = 26;
const UNDER_PANELS: isize = 3;

fn level_of(kind: WinKind) -> isize {
    if kind == WinKind::Dialog { DIALOG_LEVEL } else { PET_LEVEL }
}

fn beneath_panel<T>(run: impl FnOnce() -> T) -> T {
    let lowered: Vec<(usize, isize)> = WINDOWS.with(|w| {
        let w = w.borrow();
        let all = w.iter().map(|&p| unsafe { &*p });
        all.filter(|i| i.kind == WinKind::Menu || i.level.get() == DIALOG_LEVEL).map(|i| (i.hwnd, i.level.get())).collect()
    });
    let set = |hwnd: usize, level: isize| {
        if let Some(p) = ours(hwnd) {
            let _: () = unsafe { msg_send![(*p).win, setLevel: level] };
        }
    };
    for &(hwnd, _) in &lowered {
        set(hwnd, UNDER_PANELS);
    }
    let out = run();
    for &(hwnd, level) in &lowered {
        set(hwnd, level);
    }
    out
}

/// What a window needs on the heap, where the event pump can find it.
struct Inner {
    /// The window's handle: the NSWindow, or the Inner itself without one.
    hwnd: usize,
    win: Id,
    layer: Id,
    ctx: CGContextRef,
    buf: Vec<u32>,
    w: i32,
    h: i32,
    x: Cell<i32>,
    y: Cell<i32>,
    kind: WinKind,
    level: Cell<isize>,
    shown: Cell<bool>,
    click_through: bool,
    ignoring: bool,
}

impl Inner {
    /// Puts the window in front of the others on its level. `WINDOWS` is kept bottom to top.
    fn raise(&self) {
        WINDOWS.with(|w| {
            let mut w = w.borrow_mut();
            if let Some(i) = w.iter().position(|&p| unsafe { (*p).hwnd } == self.hwnd) {
                let p = w.remove(i);
                w.push(p);
            }
        });
        let _: () = unsafe { msg_send![self.win, orderFrontRegardless] };
    }

    /// Shows the window at its own place in the stack. macOS would put it in front of
    /// everything, but the app counts on a window created later staying above.
    fn show(&self) {
        self.shown.set(true);
        let _: () = unsafe { msg_send![self.win, orderFrontRegardless] };
        let above: Vec<Id> = WINDOWS.with(|w| {
            let w = w.borrow();
            let over = w.iter().map(|&p| unsafe { &*p }).skip_while(|i| i.hwnd != self.hwnd).skip(1);
            over.filter(|i| i.shown.get() && i.level.get() == self.level.get()).map(|i| i.win).collect()
        });
        for win in above {
            let _: () = unsafe { msg_send![win, orderFrontRegardless] };
        }
    }

    fn hide(&self) {
        self.shown.set(false);
        let _: () = unsafe { msg_send![self.win, orderOut: null_mut::<AnyObject>()] };
    }

    /// The buffer as an image owning a copy of the pixels. `CGBitmapContextCreateImage` may
    /// share them with the context, and the app writes to and frees the buffer behind its back.
    fn image(&self) -> CGImageRef {
        let (w, h) = (self.w as usize, self.h as usize);
        unsafe {
            let data = CFDataCreate(std::ptr::null(), self.buf.as_ptr() as *const u8, (w * h * 4) as CFIndex);
            let provider = CGDataProviderCreateWithCFData(data);
            let cs = CGColorSpaceCreateDeviceRGB();
            let info = kCGImageAlphaPremultipliedFirst | kCGBitmapByteOrder32Little;
            let img = CGImageCreate(w, h, 8, 32, w * 4, cs, info, provider, std::ptr::null(), false, 0);
            CGColorSpaceRelease(cs);
            CGDataProviderRelease(provider);
            CFRelease(data);
            img
        }
    }

    fn alpha_at(&self, x: i32, y: i32) -> u32 {
        if x < 0 || y < 0 || x >= self.w || y >= self.h {
            return 0;
        }
        self.buf.get((y * self.w + x) as usize).map_or(0, |p| p >> 24)
    }
}

/// A bitmap context drawing into `buf` (premultiplied 0xAARRGGBB, top row first).
pub(super) fn bitmap_context(buf: &mut [u32], w: i32, h: i32) -> CGContextRef {
    unsafe {
        let cs = CGColorSpaceCreateDeviceRGB();
        let ctx = CGBitmapContextCreate(
            buf.as_mut_ptr() as *mut c_void,
            w as usize,
            h as usize,
            8,
            w as usize * 4,
            cs,
            kCGImageAlphaPremultipliedFirst | kCGBitmapByteOrder32Little,
        );
        CGColorSpaceRelease(cs);
        ctx
    }
}

/// A transparent, borderless window showing a premultiplied ARGB pixel buffer.
pub struct PetWindow {
    pub hwnd: HWND,
    pub w: i32,
    pub h: i32,
    inner: Box<Inner>,
}

/// A borderless window of `kind` with a layer-hosting content view.
fn make_window(kind: WinKind, frame: CGRect) -> (Id, Id) {
    if app().is_null() {
        return (null_mut(), null_mut());
    }
    unsafe {
        let (cls, style) = match kind {
            WinKind::Pet | WinKind::Overlay => (panel_class(), 1usize << 7),
            WinKind::Menu | WinKind::Dialog => (window_class(), 0usize),
        };
        let w: Id = msg_send![cls, alloc];
        let w: Id = msg_send![w, initWithContentRect: frame, styleMask: style, backing: 2usize, defer: Bool::NO];
        let _: () = msg_send![w, setReleasedWhenClosed: Bool::NO];
        let _: () = msg_send![w, setOpaque: Bool::NO];
        let clear: Id = msg_send![class!(NSColor), clearColor];
        let _: () = msg_send![w, setBackgroundColor: clear];
        let _: () = msg_send![w, setHasShadow: Bool::NO];
        let _: () = msg_send![w, setLevel: level_of(kind)];
        // All spaces, stationary in Mission Control, out of the window cycle, over full-screen apps.
        let behavior: usize = if kind == WinKind::Dialog { 1 | 1 << 8 } else { 1 | 1 << 4 | 1 << 6 | 1 << 8 };
        let _: () = msg_send![w, setCollectionBehavior: behavior];
        if kind == WinKind::Overlay {
            let _: () = msg_send![w, setIgnoresMouseEvents: Bool::YES];
            let _: () = msg_send![w, setSharingType: 0usize];
        } else {
            // Until this is set, macOS guesses from the drawn pixels which clicks a window gets.
            let _: () = msg_send![w, setIgnoresMouseEvents: Bool::NO];
        }
        if matches!(kind, WinKind::Pet | WinKind::Overlay) {
            let _: () = msg_send![w, setHidesOnDeactivate: Bool::NO];
        }
        let _: () = msg_send![w, setAcceptsMouseMovedEvents: Bool::YES];
        let view: Id = msg_send![view_class(), alloc];
        let view: Id = msg_send![view, initWithFrame: CGRect::new(0.0, 0.0, frame.size.width, frame.size.height)];
        let layer: Id = msg_send![class!(CALayer), layer];
        let _: () = msg_send![layer, setContentsScale: scale()];
        let _: () = msg_send![view, setLayer: layer];
        let _: () = msg_send![view, setWantsLayer: Bool::YES];
        let _: () = msg_send![w, setContentView: view];
        let _: Bool = msg_send![w, makeFirstResponder: view];
        let _: () = msg_send![view, release];
        (w, layer)
    }
}

impl PetWindow {
    pub fn create(kind: WinKind) -> Self {
        let (win, layer) = make_window(kind, CGRect::new(0.0, 0.0, 1.0, 1.0));
        let mut inner = Box::new(Inner {
            hwnd: win as usize,
            win,
            layer,
            ctx: null_mut(),
            buf: Vec::new(),
            w: 0,
            h: 0,
            x: Cell::new(0),
            y: Cell::new(0),
            kind,
            level: Cell::new(level_of(kind)),
            shown: Cell::new(false),
            click_through: kind == WinKind::Overlay,
            ignoring: kind == WinKind::Overlay,
        });
        let p: *mut Inner = &mut *inner;
        if win.is_null() {
            inner.hwnd = p as usize;
        }
        WINDOWS.with(|w| w.borrow_mut().push(p));
        PetWindow { hwnd: inner.hwnd as HWND, w: 0, h: 0, inner }
    }

    pub fn resize(&mut self, w: i32, h: i32) {
        let (w, h) = (w.max(1), h.max(1));
        let i = &mut *self.inner;
        if !i.ctx.is_null() {
            unsafe { CGContextRelease(i.ctx) };
        }
        i.buf = vec![0; (w * h) as usize];
        i.ctx = bitmap_context(&mut i.buf, w, h);
        i.w = w;
        i.h = h;
        self.w = w;
        self.h = h;
    }

    pub fn buffer(&mut self) -> &mut [u32] {
        &mut self.inner.buf
    }

    /// Pushes the buffer to the screen at (x, y).
    pub fn present(&mut self, x: i32, y: i32) {
        let i = &mut *self.inner;
        if i.ctx.is_null() {
            return;
        }
        autoreleasepool(|_| unsafe {
            let img = i.image();
            let frame = to_cocoa(x, y, i.w, i.h);
            // The layer is sized here, in one step with the window: left to itself it may ease
            // towards the new size or keep the 1x1 the window was made with.
            let _: () = msg_send![class!(CATransaction), begin];
            let _: () = msg_send![class!(CATransaction), setDisableActions: Bool::YES];
            let _: () = msg_send![i.win, setFrame: frame, display: Bool::NO];
            let _: () = msg_send![i.layer, setFrame: CGRect::new(0.0, 0.0, frame.size.width, frame.size.height)];
            let _: () = msg_send![i.layer, setContents: img as Id];
            let _: () = msg_send![class!(CATransaction), commit];
            CGImageRelease(img);
        });
        i.x.set(x);
        i.y.set(y);
        if !i.shown.get() {
            i.show();
        }
    }

    /// Moves without re-sending pixels.
    pub fn move_to(&self, x: i32, y: i32) {
        let i = &self.inner;
        i.x.set(x);
        i.y.set(y);
        let _: () = unsafe { msg_send![i.win, setFrame: to_cocoa(x, y, i.w.max(1), i.h.max(1)), display: Bool::NO] };
    }

    pub fn keep_on_top(&self) {
        if self.inner.shown.get() {
            self.inner.raise();
        }
    }

    pub fn set_visible(&mut self, v: bool) {
        if v {
            self.inner.show();
        } else {
            self.inner.hide();
        }
    }

    pub fn set_title(&self, title: &str) {
        autoreleasepool(|_| {
            let _: () = unsafe { msg_send![self.inner.win, setTitle: nsstring(title)] };
        });
    }

    pub fn activate(&self) {
        self.inner.shown.set(true);
        self.inner.raise();
        unsafe {
            let _: () = msg_send![app(), activateIgnoringOtherApps: Bool::YES];
            let _: () = msg_send![self.inner.win, makeKeyAndOrderFront: null_mut::<AnyObject>()];
        }
    }

    pub fn rect(&self) -> RECT {
        let i = &self.inner;
        RECT { left: i.x.get(), top: i.y.get(), right: i.x.get() + i.w, bottom: i.y.get() + i.h }
    }

    pub fn under_cursor(&self) -> bool {
        let c = cursor();
        self.inner.shown.get() && self.inner.alpha_at(c.0 as i32 - self.inner.x.get(), c.1 as i32 - self.inner.y.get()) > 0
    }

    /// The bitmap context of the window's buffer (for drawing text into it).
    pub fn dc(&self) -> super::HDC {
        self.inner.ctx
    }

    /// Lets clicks through (or catches them again) without recreating the window.
    pub fn set_click_through(&mut self, on: bool) {
        self.inner.click_through = on;
        if on && !self.inner.ignoring {
            self.inner.ignoring = true;
            let _: () = unsafe { msg_send![self.inner.win, setIgnoresMouseEvents: Bool::YES] };
        }
    }

    /// Scale factor of the screen (1.0 = one pixel per point).
    pub fn dpi_scale(&self) -> f32 {
        scale() as f32
    }
}

impl Drop for PetWindow {
    fn drop(&mut self) {
        let p: *mut Inner = &mut *self.inner;
        WINDOWS.with(|w| w.borrow_mut().retain(|&q| q != p));
        let hwnd = self.inner.hwnd;
        set_grip(hwnd, 0, None);
        release_mouse(hwnd);
        unsafe {
            if !self.inner.ctx.is_null() {
                CGContextRelease(self.inner.ctx);
            }
            let _: () = msg_send![self.inner.win, orderOut: null_mut::<AnyObject>()];
            let _: () = msg_send![self.inner.win, close];
            let _: () = msg_send![self.inner.win, release];
        }
    }
}

/// Black, click-through window over the whole desktop with uniform transparency and an
/// elliptical hole (night mode). Purely visual: no screen brightness or system setting is changed.
pub struct DimWindow {
    win: Id,
    shape: Id,
    area: RECT,
    alpha: u8,
    hole: (i32, i32, i32, i32),
}

impl DimWindow {
    pub fn create(area: RECT) -> Self {
        let frame = to_cocoa(area.left, area.top, area.right - area.left, area.bottom - area.top);
        let (win, layer) = make_window(WinKind::Overlay, frame);
        unsafe {
            let _: () = msg_send![win, setLevel: 24isize];
            let _: () = msg_send![win, setAlphaValue: 0f64];
            let shape: Id = msg_send![class!(CAShapeLayer), layer];
            let _: () = msg_send![shape, setFrame: CGRect::new(0.0, 0.0, frame.size.width, frame.size.height)];
            let black = CGColorCreateSRGB(0.0, 0.0, 0.0, 1.0);
            let _: () = msg_send![shape, setFillColor: black as Id];
            CGColorRelease(black);
            let _: () = msg_send![shape, setFillRule: kCAFillRuleEvenOdd as Id];
            let _: () = msg_send![layer, addSublayer: shape];
            let _: () = msg_send![win, orderFrontRegardless];
            let mut d = DimWindow { win, shape, area, alpha: 0, hole: (1, 1, 1, 1) };
            d.set_hole(0, 0, 0, 0);
            d
        }
    }

    pub fn set_alpha(&mut self, a: u8) {
        if a != self.alpha {
            self.alpha = a;
            let _: () = unsafe { msg_send![self.win, setAlphaValue: a as f64 / 255.0] };
        }
    }

    /// Cuts an elliptical hole (screen coordinates) out of the dark layer.
    pub fn set_hole(&mut self, l: i32, t: i32, r: i32, b: i32) {
        if (l, t, r, b) == self.hole {
            return;
        }
        self.hole = (l, t, r, b);
        let s = scale();
        let a = self.area;
        let (w, h) = ((a.right - a.left) as f64 / s, (a.bottom - a.top) as f64 / s);
        unsafe {
            let path = CGPathCreateMutable();
            CGPathAddRect(path, std::ptr::null(), CGRect::new(0.0, 0.0, w, h));
            if r > l && b > t {
                let hole = CGRect::new((l - a.left) as f64 / s, (a.bottom - b) as f64 / s, (r - l) as f64 / s, (b - t) as f64 / s);
                CGPathAddEllipseInRect(path, std::ptr::null(), hole);
            }
            let _: () = msg_send![class!(CATransaction), begin];
            let _: () = msg_send![class!(CATransaction), setDisableActions: Bool::YES];
            let _: () = msg_send![self.shape, setPath: path as Id];
            let _: () = msg_send![class!(CATransaction), commit];
            CGPathRelease(path);
        }
    }

    pub fn raise(&self) {
        let _: () = unsafe { msg_send![self.win, orderFrontRegardless] };
    }
}

impl Drop for DimWindow {
    fn drop(&mut self) {
        unsafe {
            let _: () = msg_send![self.win, orderOut: null_mut::<AnyObject>()];
            let _: () = msg_send![self.win, close];
            let _: () = msg_send![self.win, release];
        }
    }
}

/// Shows (without taking focus) or hides one of our windows.
pub fn show_window(hwnd: usize, show: bool) {
    if let Some(p) = ours(hwnd) {
        let i = unsafe { &*p };
        if show {
            i.show();
        } else {
            i.hide();
        }
    } else {
        super::desktop::show_foreign(hwnd, show);
    }
}

/// Keeps `hwnd` above `owner`; it also moves and closes with it.
pub fn set_owner(hwnd: usize, owner: usize) {
    if let (Some(c), Some(o)) = (ours(hwnd), ours(owner)) {
        unsafe {
            let level = (*o).level.get();
            (*c).level.set(level);
            let _: () = msg_send![(*c).win, setLevel: level];
            let _: () = msg_send![(*o).win, addChildWindow: (*c).win, ordered: 1isize];
        }
    }
}

/// Asks one of our windows to close.
pub fn close_window(hwnd: usize) {
    if is_ours(hwnd) {
        push(EvKind::Close, hwnd);
    } else {
        super::desktop::close_foreign(hwnd);
    }
}

/// A 32x32 image from premultiplied ARGB pixels.
pub fn make_icon(px: &[u32]) -> HICON {
    let mut buf: Vec<u32> = px.iter().copied().take(32 * 32).collect();
    buf.resize(32 * 32, 0);
    unsafe {
        let ctx = bitmap_context(&mut buf, 32, 32);
        let img = CGBitmapContextCreateImage(ctx);
        CGContextRelease(ctx);
        img
    }
}

/// The icon in the menu bar, standing in for the notification area icon on Windows.
pub struct Tray {
    item: Id,
    icon: HICON,
}

fn ns_image(icon: HICON) -> Id {
    unsafe {
        let img: Id = msg_send![class!(NSImage), alloc];
        let img: Id = msg_send![img, initWithCGImage: icon as Id, size: CGSize { width: 18.0, height: 18.0 }];
        img
    }
}

impl Tray {
    pub fn new(hwnd: HWND, icon: HICON, tip: &str) -> Self {
        TRAY_OWNER.with(|o| o.set(hwnd as usize));
        if !on_main() {
            return Tray { item: null_mut(), icon };
        }
        autoreleasepool(|_| unsafe {
            let bar: Id = msg_send![class!(NSStatusBar), systemStatusBar];
            let item: Id = msg_send![bar, statusItemWithLength: -2f64];
            let _: Id = msg_send![item, retain];
            let button: Id = msg_send![item, button];
            if !button.is_null() {
                let img = ns_image(icon);
                let _: () = msg_send![button, setImage: img];
                let _: () = msg_send![img, release];
                let _: () = msg_send![button, setTarget: target()];
                let _: () = msg_send![button, setAction: sel!(trayClicked:)];
                let _: isize = msg_send![button, sendActionOn: (1u64 << 2) | (1u64 << 4)];
            }
            let mut t = Tray { item, icon };
            t.set_tip(tip);
            t
        })
    }

    pub fn add(&self) {}

    pub fn set_tip(&mut self, tip: &str) {
        autoreleasepool(|_| unsafe {
            let button: Id = msg_send![self.item, button];
            if !button.is_null() {
                let _: () = msg_send![button, setToolTip: nsstring(tip)];
            }
        });
    }

    /// Shows a system notification.
    pub fn notify(&self, title: &str, text: &str) {
        let q = |s: &str| s.replace('\\', "\\\\").replace('"', "\\\"");
        let script = format!("display notification \"{}\" with title \"{}\"", q(text), q(title));
        let _ = std::process::Command::new("osascript").arg("-e").arg(script).spawn();
    }

    pub fn set_icon(&mut self, icon: HICON) {
        autoreleasepool(|_| unsafe {
            let button: Id = msg_send![self.item, button];
            if !button.is_null() {
                let img = ns_image(icon);
                let _: () = msg_send![button, setImage: img];
                let _: () = msg_send![img, release];
            }
            CGImageRelease(self.icon);
        });
        self.icon = icon;
    }

    pub fn remove(&self) {
        unsafe {
            let bar: Id = msg_send![class!(NSStatusBar), systemStatusBar];
            let _: () = msg_send![bar, removeStatusItem: self.item];
        }
    }
}

fn build_menu(items: &[Item]) -> Id {
    unsafe {
        let menu: Id = msg_send![class!(NSMenu), alloc];
        let menu: Id = msg_send![menu, initWithTitle: nsstring("")];
        let _: () = msg_send![menu, setAutoenablesItems: Bool::NO];
        for it in items {
            let item: Id = match it {
                Item::Sep => {
                    let s: Id = msg_send![class!(NSMenuItem), separatorItem];
                    let _: Id = msg_send![s, retain];
                    s
                }
                Item::Info(text) => {
                    let i: Id = msg_send![class!(NSMenuItem), alloc];
                    let i: Id = msg_send![i, initWithTitle: nsstring(text), action: None::<Sel>, keyEquivalent: nsstring("")];
                    let _: () = msg_send![i, setEnabled: Bool::NO];
                    i
                }
                Item::Cmd(id, text, checked) => {
                    let i: Id = msg_send![class!(NSMenuItem), alloc];
                    let i: Id = msg_send![i, initWithTitle: nsstring(text), action: Some(sel!(menuPicked:)), keyEquivalent: nsstring("")];
                    let _: () = msg_send![i, setTarget: target()];
                    let _: () = msg_send![i, setTag: *id as isize];
                    let _: () = msg_send![i, setState: if *checked { 1isize } else { 0isize }];
                    i
                }
                Item::Sub(text, sub) => {
                    let i: Id = msg_send![class!(NSMenuItem), alloc];
                    let i: Id = msg_send![i, initWithTitle: nsstring(text), action: None::<Sel>, keyEquivalent: nsstring("")];
                    let m = build_menu(sub);
                    let _: () = msg_send![i, setSubmenu: m];
                    let _: () = msg_send![m, release];
                    i
                }
            };
            let _: () = msg_send![menu, addItem: item];
            let _: () = msg_send![item, release];
        }
        menu
    }
}

/// Native popup menu at the cursor; returns the command id (0 = cancelled).
pub fn popup_menu(_hwnd: HWND, items: &[Item]) -> u32 {
    PICKED.with(|p| p.set(0));
    if !on_main() {
        return 0;
    }
    autoreleasepool(|_| unsafe {
        let menu = build_menu(items);
        let c = cursor();
        let at = to_cocoa(c.0 as i32, c.1 as i32, 0, 0).origin;
        let _: () = msg_send![app(), activateIgnoringOtherApps: Bool::YES];
        let _: Bool = msg_send![menu, popUpMenuPositioningItem: null_mut::<AnyObject>(), atLocation: at, inView: null_mut::<AnyObject>()];
        let _: () = msg_send![menu, release];
    });
    PICKED.with(|p| p.get())
}

fn alert(text: &str, buttons: &[&str]) -> isize {
    if !on_main() {
        return 0;
    }
    autoreleasepool(|_| unsafe {
        let a: Id = msg_send![class!(NSAlert), alloc];
        let a: Id = msg_send![a, init];
        let _: () = msg_send![a, setMessageText: nsstring("MPets")];
        let _: () = msg_send![a, setInformativeText: nsstring(text)];
        for b in buttons {
            let _: Id = msg_send![a, addButtonWithTitle: nsstring(b)];
        }
        let _: () = msg_send![app(), activateIgnoringOtherApps: Bool::YES];
        let r: isize = beneath_panel(|| msg_send![a, runModal]);
        let _: () = msg_send![a, release];
        r
    })
}

pub fn message(_owner: HWND, text: &str) {
    alert(text, &["OK"]);
}

/// Yes/No question; true when the user picks Yes.
pub fn ask(_owner: HWND, text: &str) -> bool {
    alert(text, &["Có", "Không"]) == 1000
}

fn open_dialog(title: &str, types: &[&str]) -> Option<std::path::PathBuf> {
    if !on_main() {
        return None;
    }
    autoreleasepool(|_| unsafe {
        let panel: Id = msg_send![class!(NSOpenPanel), openPanel];
        let _: () = msg_send![panel, setMessage: nsstring(title)];
        let _: () = msg_send![panel, setCanChooseDirectories: Bool::NO];
        let _: () = msg_send![panel, setAllowsMultipleSelection: Bool::NO];
        let names: Vec<Id> = types.iter().map(|t| nsstring(t)).collect();
        let arr: Id = msg_send![class!(NSArray), arrayWithObjects: names.as_ptr(), count: names.len()];
        let _: () = msg_send![panel, setAllowedFileTypes: arr];
        let _: () = msg_send![app(), activateIgnoringOtherApps: Bool::YES];
        let r: isize = beneath_panel(|| msg_send![panel, runModal]);
        if r != 1 {
            return None;
        }
        let url: Id = msg_send![panel, URL];
        if url.is_null() {
            return None;
        }
        let path: Id = msg_send![url, path];
        Some(std::path::PathBuf::from(from_nsstring(path)))
    })
}

/// File picker for a WAV sound.
pub fn open_wav_dialog(_owner: HWND) -> Option<std::path::PathBuf> {
    open_dialog("Chọn file âm thanh WAV", &["wav"])
}

pub fn open_image_dialog(_owner: HWND) -> Option<std::path::PathBuf> {
    open_dialog("Chọn ảnh pet hoặc ảnh người toàn thân", &["png", "jpg", "jpeg", "webp", "bmp"])
}

/// Our window's frame, title and liveness for the window helpers in `desktop`.
pub(super) fn own_rect(hwnd: usize) -> Option<RECT> {
    ours(hwnd).map(|p| unsafe { RECT { left: (*p).x.get(), top: (*p).y.get(), right: (*p).x.get() + (*p).w, bottom: (*p).y.get() + (*p).h } })
}

/// The macOS window number of one of our windows, as CGWindowList knows it.
pub(super) fn own_number(hwnd: usize) -> Option<u32> {
    ours(hwnd).map(|p| unsafe {
        let n: isize = msg_send![(*p).win, windowNumber];
        n as u32
    })
}
