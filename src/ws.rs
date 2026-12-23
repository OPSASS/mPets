use std::time::Duration;

use crate::win::{self, WsErr};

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

/// A WebSocket client through the system's own network stack, so its proxy and certificates
/// apply. One thread may send while another receives.
pub struct Ws(win::WsConn);

impl Ws {
    /// Opens `url` (`ws://`, `wss://`, or their `http(s)://` forms). `wait` bounds connecting and each receive.
    pub fn connect(url: &str, wait: Duration) -> Result<Ws, String> {
        let u = parse(url).ok_or("Địa chỉ máy chủ phòng không hợp lệ.")?;
        win::WsConn::connect(u.secure, &u.host, u.port, &u.path, wait).map(Ws).map_err(|e| match e {
            WsErr::Offline => "Không kết nối được tới máy chủ phòng. Kiểm tra mạng Internet.".to_string(),
            WsErr::Status(503) => "Phòng đang bận, thử lại sau ít phút.".into(),
            WsErr::Status(404) => "Máy chủ phòng không đúng hoặc mã phòng không hợp lệ.".into(),
            WsErr::Status(s) => format!("Máy chủ phòng trả về lỗi {s}."),
        })
    }

    /// Sends one binary message; false once the connection is gone.
    pub fn send(&self, data: &[u8]) -> bool {
        self.0.send(data)
    }

    /// The next binary message (text messages are skipped); None when the connection closed,
    /// failed, went quiet for longer than the connect `wait`, or a message passed `max` bytes.
    pub fn recv(&self, max: usize) -> Option<Vec<u8>> {
        self.0.recv(max)
    }

    /// Tells the server we are leaving; a pending `recv` then ends when the server answers.
    pub fn shutdown(&self) {
        self.0.shutdown()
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
