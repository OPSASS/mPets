use std::ffi::c_void;
use std::time::Duration;

use windows_sys::Win32::Networking::WinHttp::{
    WinHttpCloseHandle, WinHttpConnect, WinHttpOpen, WinHttpOpenRequest, WinHttpQueryHeaders, WinHttpReceiveResponse, WinHttpSendRequest,
    WinHttpSetOption, WinHttpSetTimeouts, WinHttpWebSocketClose, WinHttpWebSocketCompleteUpgrade, WinHttpWebSocketReceive, WinHttpWebSocketSend,
    WinHttpWebSocketShutdown, WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, WINHTTP_FLAG_SECURE, WINHTTP_OPTION_UPGRADE_TO_WEB_SOCKET, WINHTTP_QUERY_FLAG_NUMBER,
    WINHTTP_QUERY_STATUS_CODE, WINHTTP_WEB_SOCKET_BINARY_FRAGMENT_BUFFER_TYPE, WINHTTP_WEB_SOCKET_BINARY_MESSAGE_BUFFER_TYPE,
    WINHTTP_WEB_SOCKET_CLOSE_BUFFER_TYPE, WINHTTP_WEB_SOCKET_SUCCESS_CLOSE_STATUS,
};

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

/// Closes a WinHTTP handle when dropped.
struct Handle(*mut c_void);

impl Drop for Handle {
    fn drop(&mut self) {
        if !self.0.is_null() {
            // SAFETY: the handle came from WinHTTP and is closed once.
            unsafe { WinHttpCloseHandle(self.0) };
        }
    }
}

impl Handle {
    fn take(mut self) -> *mut c_void {
        std::mem::replace(&mut self.0, std::ptr::null_mut())
    }
}

/// The parts of a `ws://` or `wss://` address.
#[derive(Debug, PartialEq)]
struct Url {
    secure: bool,
    host: String,
    port: u16,
    path: String,
}

fn parse(url: &str) -> Option<Url> {
    let url = url.trim();
    let (secure, rest) = if let Some(r) = url.strip_prefix("wss://").or_else(|| url.strip_prefix("https://")) {
        (true, r)
    } else {
        (false, url.strip_prefix("ws://").or_else(|| url.strip_prefix("http://"))?)
    };
    let (authority, path) = rest.split_once('/').map(|(a, p)| (a, format!("/{p}"))).unwrap_or((rest, "/".into()));
    let (host, port) = match authority.rsplit_once(':') {
        Some((h, p)) if !h.ends_with(']') || h.starts_with('[') => (h, p.parse().ok()?),
        _ => (authority, if secure { 443 } else { 80 }),
    };
    (!host.is_empty()).then(|| Url { secure, host: host.to_string(), port, path })
}

/// A WebSocket client over WinHTTP, so the system proxy and certificate store apply.
/// One thread may send while another receives, as WinHTTP allows.
pub struct Ws {
    session: *mut c_void,
    conn: *mut c_void,
    sock: *mut c_void,
}

// SAFETY: WinHTTP handles may be used from any thread; WinHTTP allows one send and one receive at once.
unsafe impl Send for Ws {}
unsafe impl Sync for Ws {}

impl Ws {
    /// Opens `url` (`ws://`, `wss://`, or their `http(s)://` forms). `wait` bounds connecting and each receive.
    pub fn connect(url: &str, wait: Duration) -> Result<Ws, String> {
        let u = parse(url).ok_or("Địa chỉ máy chủ phòng không hợp lệ.")?;
        let offline = || "Không kết nối được tới máy chủ phòng. Kiểm tra mạng Internet.".to_string();
        let agent = wide(concat!("MPets/", env!("CARGO_PKG_VERSION")));
        let (host, path, verb) = (wide(&u.host), wide(&u.path), wide("GET"));
        let ms = wait.as_millis().min(i32::MAX as u128) as i32;
        // SAFETY: plain WinHTTP calls on handles owned by `Handle`; every buffer outlives its call.
        unsafe {
            let session = Handle(WinHttpOpen(agent.as_ptr(), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, std::ptr::null(), std::ptr::null(), 0));
            if session.0.is_null() {
                return Err(offline());
            }
            WinHttpSetTimeouts(session.0, 10_000, 10_000, 15_000, ms);
            let conn = Handle(WinHttpConnect(session.0, host.as_ptr(), u.port, 0));
            if conn.0.is_null() {
                return Err(offline());
            }
            let flags = if u.secure { WINHTTP_FLAG_SECURE } else { 0 };
            let req = Handle(WinHttpOpenRequest(conn.0, verb.as_ptr(), path.as_ptr(), std::ptr::null(), std::ptr::null(), std::ptr::null(), flags));
            if req.0.is_null() || WinHttpSetOption(req.0, WINHTTP_OPTION_UPGRADE_TO_WEB_SOCKET, std::ptr::null(), 0) == 0 {
                return Err(offline());
            }
            WinHttpSetTimeouts(req.0, 10_000, 10_000, 15_000, ms);
            if WinHttpSendRequest(req.0, std::ptr::null(), 0, std::ptr::null(), 0, 0, 0) == 0 || WinHttpReceiveResponse(req.0, std::ptr::null_mut()) == 0 {
                return Err(offline());
            }
            let mut status = 0u32;
            let mut len = 4u32;
            WinHttpQueryHeaders(req.0, WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER, std::ptr::null(), &mut status as *mut u32 as *mut _, &mut len, std::ptr::null_mut());
            match status {
                101 => {}
                503 => return Err("Phòng đang bận, thử lại sau ít phút.".into()),
                404 => return Err("Máy chủ phòng không đúng hoặc mã phòng không hợp lệ.".into()),
                s => return Err(format!("Máy chủ phòng trả về lỗi {s}.")),
            }
            let sock = WinHttpWebSocketCompleteUpgrade(req.0, 0);
            if sock.is_null() {
                return Err(offline());
            }
            Ok(Ws { session: session.take(), conn: conn.take(), sock })
        }
    }

    /// Sends one binary message; false once the connection is gone.
    pub fn send(&self, data: &[u8]) -> bool {
        // SAFETY: `sock` stays open until drop; the buffer outlives the call.
        unsafe { WinHttpWebSocketSend(self.sock, WINHTTP_WEB_SOCKET_BINARY_MESSAGE_BUFFER_TYPE, data.as_ptr() as *const c_void, data.len() as u32) == 0 }
    }

    /// The next binary message (text messages are skipped); None when the connection closed,
    /// failed, went quiet for longer than the connect `wait`, or a message passed `max` bytes.
    pub fn recv(&self, max: usize) -> Option<Vec<u8>> {
        let mut msg = Vec::new();
        let mut buf = vec![0u8; 64 * 1024];
        loop {
            let mut got = 0u32;
            let mut kind = 0;
            // SAFETY: `sock` stays open until drop; `buf` is valid for its length.
            let err = unsafe { WinHttpWebSocketReceive(self.sock, buf.as_mut_ptr() as *mut c_void, buf.len() as u32, &mut got, &mut kind) };
            if err != 0 || kind == WINHTTP_WEB_SOCKET_CLOSE_BUFFER_TYPE {
                return None;
            }
            let binary = kind == WINHTTP_WEB_SOCKET_BINARY_MESSAGE_BUFFER_TYPE || kind == WINHTTP_WEB_SOCKET_BINARY_FRAGMENT_BUFFER_TYPE;
            if binary {
                msg.extend_from_slice(&buf[..got as usize]);
                if msg.len() > max {
                    return None;
                }
            }
            match kind {
                WINHTTP_WEB_SOCKET_BINARY_MESSAGE_BUFFER_TYPE => return Some(msg),
                WINHTTP_WEB_SOCKET_BINARY_FRAGMENT_BUFFER_TYPE => {}
                // The end of a text message: start over with the next one.
                _ if kind % 2 == 0 => msg.clear(),
                _ => {}
            }
        }
    }

    /// Tells the server we are leaving; a pending `recv` then ends when the server answers.
    pub fn shutdown(&self) {
        // SAFETY: `sock` stays open until drop.
        unsafe { WinHttpWebSocketShutdown(self.sock, WINHTTP_WEB_SOCKET_SUCCESS_CLOSE_STATUS as u16, std::ptr::null(), 0) };
    }
}

impl Drop for Ws {
    fn drop(&mut self) {
        // SAFETY: the handles came from WinHTTP and are closed once, the socket first.
        unsafe {
            WinHttpWebSocketClose(self.sock, WINHTTP_WEB_SOCKET_SUCCESS_CLOSE_STATUS as u16, std::ptr::null(), 0);
            WinHttpCloseHandle(self.sock);
            WinHttpCloseHandle(self.conn);
            WinHttpCloseHandle(self.session);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn room_server_addresses_are_read() {
        let u = parse("wss://rooms.example.dev/room/abc").unwrap();
        assert_eq!(u, Url { secure: true, host: "rooms.example.dev".into(), port: 443, path: "/room/abc".into() });
        let u = parse("ws://127.0.0.1:8787/room/x").unwrap();
        assert_eq!((u.secure, u.host.as_str(), u.port, u.path.as_str()), (false, "127.0.0.1", 8787, "/room/x"));
        assert_eq!(parse("https://a.b").unwrap().path, "/");
        assert!(parse("ftp://a.b").is_none());
        assert!(parse("ws://:80/").is_none());
    }
}
