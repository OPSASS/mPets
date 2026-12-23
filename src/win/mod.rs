#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub use windows::*;

#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "macos")]
pub use macos::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(not(windows), allow(dead_code))]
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
    /// Key pressed or released, as a Windows virtual-key code on every platform.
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
    /// Mouse wheel turned (120 per notch, positive = away from the user).
    Wheel(i16),
}

#[derive(Debug, Clone, Copy)]
pub struct Ev {
    pub kind: EvKind,
    pub hwnd: usize,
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

pub enum Item<'a> {
    Cmd(u32, &'a str, bool),
    /// Greyed-out line of information.
    Info(String),
    Sub(&'a str, Vec<Item<'a>>),
    Sep,
}

/// Which edges a point (`x`, `y`) inside a `w` x `h` window is on: left, right, top, bottom.
/// The top edge counts only at the corners (the rest of it is for moving and buttons).
pub fn resize_zone(x: i32, y: i32, w: i32, h: i32, grip: i32) -> (bool, bool, bool, bool) {
    let (l, r, b) = (x < grip, x >= w - grip, y >= h - grip);
    (l, r, y < grip && (l || r), b)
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


/// Why an HTTP GET gave no body.
#[derive(Debug)]
pub enum HttpErr {
    /// No answer; the step that failed, for the message shown.
    Offline(&'static str),
    /// The server answered with this status instead of 200.
    Status(u32),
    TooBig,
}

/// Why a WebSocket did not open.
#[derive(Debug)]
pub enum WsErr {
    Offline,
    /// The server answered with this status instead of switching protocols.
    Status(u32),
}
