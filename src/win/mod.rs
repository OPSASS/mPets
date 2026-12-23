#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub use windows::*;

#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "macos")]
pub use macos::*;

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
