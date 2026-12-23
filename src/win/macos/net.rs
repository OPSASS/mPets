use std::ffi::c_void;
use std::io::{ErrorKind, Read, Write};
use std::net::{TcpStream, ToSocketAddrs, UdpSocket};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use super::ffi::*;
use crate::win::{HttpErr, WsErr};

const AGENT: &str = concat!("MPets/", env!("CARGO_PKG_VERSION"));

/// GET through the system's curl (redirects followed, no cached copy). Returns the body of a
/// 200 answer of at most `max` bytes.
pub fn http_get(secure: bool, host: &str, port: u16, path: &str, max: usize) -> Result<Vec<u8>, HttpErr> {
    let url = format!("{}://{host}:{port}{path}", if secure { "https" } else { "http" });
    let out = std::process::Command::new("/usr/bin/curl")
        .args(["-sS", "-L", "--connect-timeout", "10", "-m", "300", "-H", "Cache-Control: no-cache", "-A", AGENT])
        .args(["--max-filesize", &max.to_string(), "-w", "%{http_code}", &url])
        .output()
        .map_err(|_| HttpErr::Offline("mở phiên"))?;
    // curl's code for a file over --max-filesize.
    if out.status.code() == Some(63) {
        return Err(HttpErr::TooBig);
    }
    let body = out.stdout;
    if body.len() < 3 {
        return Err(HttpErr::Offline("kết nối"));
    }
    let (data, code) = body.split_at(body.len() - 3);
    let code: u32 = std::str::from_utf8(code).ok().and_then(|c| c.parse().ok()).unwrap_or(0);
    match code {
        0 => Err(HttpErr::Offline("kết nối")),
        200 if data.len() > max => Err(HttpErr::TooBig),
        200 => Ok(data.to_vec()),
        s => Err(HttpErr::Status(s)),
    }
}

pub fn sha256(data: &[u8]) -> Option<[u8; 32]> {
    let mut out = [0u8; 32];
    unsafe { CC_SHA256(data.as_ptr() as *const c_void, data.len() as u32, out.as_mut_ptr()) };
    Some(out)
}

/// An ASN.1 DER INTEGER of a big-endian unsigned number.
fn der_int(x: &[u8]) -> Vec<u8> {
    let start = x.iter().position(|&b| b != 0).unwrap_or(x.len() - 1);
    let mut v = x[start..].to_vec();
    if v[0] & 0x80 != 0 {
        v.insert(0, 0);
    }
    let mut out = vec![0x02, v.len() as u8];
    out.extend(v);
    out
}

/// True if `sig` (r then s, 64 bytes) is an ECDSA P-256 signature of `hash` by the public key
/// whose x and y coordinates are `xy`.
pub fn verify_p256(xy: &[u8], hash: &[u8; 32], sig: &[u8]) -> bool {
    if xy.len() != 64 || sig.len() != 64 {
        return false;
    }
    let mut key_bytes = vec![0x04];
    key_bytes.extend_from_slice(xy);
    let (r, s) = (der_int(&sig[..32]), der_int(&sig[32..]));
    let mut der = vec![0x30, (r.len() + s.len()) as u8];
    der.extend(r);
    der.extend(s);
    unsafe {
        let keys = [kSecAttrKeyType, kSecAttrKeyClass];
        let vals = [kSecAttrKeyTypeECSECPrimeRandom, kSecAttrKeyClassPublic];
        let attrs = CFDictionaryCreate(std::ptr::null(), keys.as_ptr(), vals.as_ptr(), 2, &kCFTypeDictionaryKeyCallBacks, &kCFTypeDictionaryValueCallBacks);
        let data = CFDataCreate(std::ptr::null(), key_bytes.as_ptr(), key_bytes.len() as CFIndex);
        let mut err: CFErrorRef = std::ptr::null_mut();
        let key = SecKeyCreateWithData(data, attrs, &mut err);
        CFRelease(data);
        CFRelease(attrs);
        if key.is_null() {
            if !err.is_null() {
                CFRelease(err);
            }
            return false;
        }
        let digest = CFDataCreate(std::ptr::null(), hash.as_ptr(), 32);
        let sig_data = CFDataCreate(std::ptr::null(), der.as_ptr(), der.len() as CFIndex);
        let mut err: CFErrorRef = std::ptr::null_mut();
        let ok = SecKeyVerifySignature(key, kSecKeyAlgorithmECDSASignatureDigestX962SHA256, digest, sig_data, &mut err) != 0;
        if !err.is_null() {
            CFRelease(err);
        }
        CFRelease(digest);
        CFRelease(sig_data);
        CFRelease(key);
        ok
    }
}

/// Fills a buffer from the system's secure random generator; false if it failed.
pub fn random_bytes(buf: &mut [u8]) -> bool {
    buf.chunks_mut(256).all(|c| unsafe { getentropy(c.as_mut_ptr() as *mut c_void, c.len()) } == 0)
}

/// A UDP socket on `port` that other sockets may bind too (SO_REUSEADDR and SO_REUSEPORT).
pub fn shared_udp(port: u16) -> Option<UdpSocket> {
    use std::os::fd::FromRawFd;
    unsafe {
        let s = socket(AF_INET, SOCK_DGRAM, 0);
        if s < 0 {
            return None;
        }
        let on: i32 = 1;
        setsockopt(s, SOL_SOCKET, SO_REUSEADDR, (&on as *const i32).cast(), 4);
        setsockopt(s, SOL_SOCKET, SO_REUSEPORT, (&on as *const i32).cast(), 4);
        let addr = SockaddrIn { sin_len: 16, sin_family: AF_INET as u8, sin_port: port.to_be(), sin_addr: 0, sin_zero: [0; 8] };
        if bind(s, (&addr as *const SockaddrIn).cast(), 16) != 0 {
            close(s);
            return None;
        }
        // SAFETY: `s` is a bound socket we own, handed over to the UdpSocket.
        Some(UdpSocket::from_raw_fd(s))
    }
}

fn base64(data: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for c in data.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        for i in 0..4 {
            if i <= c.len() {
                out.push(T[(n >> (18 - 6 * i) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

/// SecureTransport reads through this: as many bytes as asked, or "would block" on a timeout.
unsafe extern "C" fn tls_read(conn: *const c_void, data: *mut c_void, len: *mut usize) -> OSStatus {
    let mut sock = unsafe { &*(conn as *const TcpStream) };
    let want = unsafe { *len };
    let buf = unsafe { std::slice::from_raw_parts_mut(data as *mut u8, want) };
    let mut got = 0;
    let status = loop {
        if got == want {
            break 0;
        }
        match sock.read(&mut buf[got..]) {
            Ok(0) => break errSSLClosedGraceful,
            Ok(n) => got += n,
            Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => break errSSLWouldBlock,
            Err(e) if e.kind() == ErrorKind::Interrupted => {}
            Err(_) => break errSSLClosedAbort,
        }
    };
    unsafe { *len = got };
    status
}

unsafe extern "C" fn tls_write(conn: *const c_void, data: *const c_void, len: *mut usize) -> OSStatus {
    let mut sock = unsafe { &*(conn as *const TcpStream) };
    let buf = unsafe { std::slice::from_raw_parts(data as *const u8, *len) };
    match sock.write_all(buf) {
        Ok(()) => 0,
        Err(_) => {
            unsafe { *len = 0 };
            errSSLClosedAbort
        }
    }
}

/// The connection under the WebSocket: plain TCP or TLS over it.
struct Conn {
    sock: Box<TcpStream>,
    tls: *mut c_void,
}

// SAFETY: the TLS context is only used under the connection's mutex.
unsafe impl Send for Conn {}

impl Conn {
    /// Some bytes, Ok(empty) on a read timeout, Err when the connection is gone.
    fn read_some(&mut self) -> Result<Vec<u8>, ()> {
        let mut buf = vec![0u8; 16 * 1024];
        if self.tls.is_null() {
            return match self.sock.read(&mut buf) {
                Ok(0) => Err(()),
                Ok(n) => Ok(buf[..n].to_vec()),
                Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut | ErrorKind::Interrupted) => Ok(Vec::new()),
                Err(_) => Err(()),
            };
        }
        let mut n = 0usize;
        let st = unsafe { SSLRead(self.tls, buf.as_mut_ptr() as *mut c_void, buf.len(), &mut n) };
        match st {
            s if s == 0 || s == errSSLWouldBlock => Ok(buf[..n].to_vec()),
            _ if n > 0 => Ok(buf[..n].to_vec()),
            _ => Err(()),
        }
    }

    fn write_all(&mut self, mut data: &[u8]) -> bool {
        if self.tls.is_null() {
            return self.sock.write_all(data).is_ok();
        }
        let deadline = Instant::now() + Duration::from_secs(15);
        while !data.is_empty() {
            let mut n = 0usize;
            let st = unsafe { SSLWrite(self.tls, data.as_ptr() as *const c_void, data.len(), &mut n) };
            if st != 0 && st != errSSLWouldBlock {
                return false;
            }
            data = &data[n..];
            if Instant::now() > deadline {
                return false;
            }
        }
        true
    }
}

impl Drop for Conn {
    fn drop(&mut self) {
        if !self.tls.is_null() {
            unsafe {
                SSLClose(self.tls);
                CFRelease(self.tls);
            }
        }
    }
}

/// A WebSocket client on a plain socket, with TLS from the system for `wss://`.
/// One thread may send while another receives.
pub struct WsConn {
    conn: Mutex<Conn>,
    rbuf: Mutex<Vec<u8>>,
    wait: Duration,
}

/// How long a receive holds the connection before letting a send through.
const SLICE: Duration = Duration::from_millis(100);

impl WsConn {
    /// Opens the WebSocket at `path` on `host`. `wait` bounds connecting and each receive.
    pub fn connect(secure: bool, host: &str, port: u16, path: &str, wait: Duration) -> Result<WsConn, WsErr> {
        let addr = (host, port).to_socket_addrs().ok().and_then(|mut a| a.next()).ok_or(WsErr::Offline)?;
        let sock = TcpStream::connect_timeout(&addr, Duration::from_secs(10)).map_err(|_| WsErr::Offline)?;
        let _ = sock.set_nodelay(true);
        let _ = sock.set_read_timeout(Some(SLICE));
        let _ = sock.set_write_timeout(Some(Duration::from_secs(15)));
        let mut conn = Conn { sock: Box::new(sock), tls: std::ptr::null_mut() };
        if secure {
            unsafe {
                let ctx = SSLCreateContext(std::ptr::null(), 1, 0);
                if ctx.is_null() {
                    return Err(WsErr::Offline);
                }
                conn.tls = ctx;
                SSLSetIOFuncs(ctx, tls_read, tls_write);
                SSLSetConnection(ctx, &*conn.sock as *const TcpStream as *const c_void);
                SSLSetPeerDomainName(ctx, host.as_ptr() as *const _, host.len());
                let deadline = Instant::now() + Duration::from_secs(15);
                loop {
                    match SSLHandshake(ctx) {
                        0 => break,
                        s if s == errSSLWouldBlock && Instant::now() < deadline => {}
                        _ => return Err(WsErr::Offline),
                    }
                }
            }
        }
        let mut key = [0u8; 16];
        random_bytes(&mut key);
        let host_hdr = if port == if secure { 443 } else { 80 } { host.to_string() } else { format!("{host}:{port}") };
        let req = format!(
            "GET {path} HTTP/1.1\r\nHost: {host_hdr}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: {}\r\nSec-WebSocket-Version: 13\r\nUser-Agent: {AGENT}\r\n\r\n",
            base64(&key)
        );
        if !conn.write_all(req.as_bytes()) {
            return Err(WsErr::Offline);
        }
        let mut head = Vec::new();
        let deadline = Instant::now() + Duration::from_secs(15);
        let end = loop {
            if let Some(i) = head.windows(4).position(|w| w == b"\r\n\r\n") {
                break i + 4;
            }
            if Instant::now() > deadline || head.len() > 16 * 1024 {
                return Err(WsErr::Offline);
            }
            head.extend(conn.read_some().map_err(|_| WsErr::Offline)?);
        };
        let line = String::from_utf8_lossy(&head[..end]).lines().next().unwrap_or_default().to_string();
        let status: u32 = line.split_whitespace().nth(1).and_then(|s| s.parse().ok()).unwrap_or(0);
        if status != 101 {
            return Err(if status == 0 { WsErr::Offline } else { WsErr::Status(status) });
        }
        let rest = head[end..].to_vec();
        Ok(WsConn { conn: Mutex::new(conn), rbuf: Mutex::new(rest), wait })
    }

    fn send_frame(&self, opcode: u8, data: &[u8]) -> bool {
        let mut f = vec![0x80 | opcode];
        let n = data.len();
        if n < 126 {
            f.push(0x80 | n as u8);
        } else if n < 65536 {
            f.push(0x80 | 126);
            f.extend_from_slice(&(n as u16).to_be_bytes());
        } else {
            f.push(0x80 | 127);
            f.extend_from_slice(&(n as u64).to_be_bytes());
        }
        let mut mask = [0u8; 4];
        random_bytes(&mut mask);
        f.extend_from_slice(&mask);
        f.extend(data.iter().enumerate().map(|(i, b)| b ^ mask[i % 4]));
        self.conn.lock().map(|mut c| c.write_all(&f)).unwrap_or(false)
    }

    /// Sends one binary message; false once the connection is gone.
    pub fn send(&self, data: &[u8]) -> bool {
        self.send_frame(0x2, data)
    }

    /// One whole frame from the front of `buf`: (fin, opcode, payload, bytes used).
    fn frame(buf: &[u8]) -> Option<(bool, u8, Vec<u8>, usize)> {
        if buf.len() < 2 {
            return None;
        }
        let (fin, op, masked) = (buf[0] & 0x80 != 0, buf[0] & 0x0F, buf[1] & 0x80 != 0);
        let (len, mut at) = match buf[1] & 0x7F {
            126 => (u16::from_be_bytes([*buf.get(2)?, *buf.get(3)?]) as usize, 4),
            127 => (u64::from_be_bytes(buf.get(2..10)?.try_into().ok()?) as usize, 10),
            n => (n as usize, 2),
        };
        let mask = if masked {
            let m: [u8; 4] = buf.get(at..at + 4)?.try_into().ok()?;
            at += 4;
            Some(m)
        } else {
            None
        };
        let body = buf.get(at..at + len)?;
        let payload = match mask {
            Some(m) => body.iter().enumerate().map(|(i, b)| b ^ m[i % 4]).collect(),
            None => body.to_vec(),
        };
        Some((fin, op, payload, at + len))
    }

    /// The next binary message (text messages are skipped); None when the connection closed,
    /// failed, went quiet for longer than the connect `wait`, or a message passed `max` bytes.
    pub fn recv(&self, max: usize) -> Option<Vec<u8>> {
        let mut msg = Vec::new();
        let mut binary = false;
        let mut quiet_since = Instant::now();
        loop {
            let next = {
                let mut rb = self.rbuf.lock().ok()?;
                match Self::frame(&rb) {
                    Some((fin, op, payload, used)) => {
                        rb.drain(..used);
                        Some((fin, op, payload))
                    }
                    None if rb.len() > max + 16 => return None,
                    None => None,
                }
            };
            if let Some((fin, op, payload)) = next {
                quiet_since = Instant::now();
                match op {
                    0x8 => return None,
                    0x9 => {
                        self.send_frame(0xA, &payload);
                    }
                    0xA => {}
                    0x0 | 0x1 | 0x2 => {
                        if op != 0 {
                            binary = op == 0x2;
                            msg.clear();
                        }
                        if binary {
                            msg.extend(payload);
                            if msg.len() > max {
                                return None;
                            }
                        }
                        if fin && binary {
                            return Some(msg);
                        }
                    }
                    _ => return None,
                }
                continue;
            }
            let got = self.conn.lock().ok()?.read_some().ok()?;
            if got.is_empty() {
                if quiet_since.elapsed() > self.wait {
                    return None;
                }
                continue;
            }
            quiet_since = Instant::now();
            self.rbuf.lock().ok()?.extend(got);
        }
    }

    /// Tells the server we are leaving; a pending `recv` then ends when the server answers.
    pub fn shutdown(&self) {
        self.send_frame(0x8, &1000u16.to_be_bytes());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frames_and_keys_are_encoded() {
        assert_eq!(base64(b"hello"), "aGVsbG8=");
        assert_eq!(base64(&[0u8; 16]).len(), 24);
        let (fin, op, p, used) = WsConn::frame(&[0x82, 3, 1, 2, 3, 9]).unwrap();
        assert!(fin && op == 2 && p == vec![1, 2, 3] && used == 5);
        assert!(WsConn::frame(&[0x82, 5, 1]).is_none());
        assert_eq!(der_int(&[0x80, 1]), vec![2, 3, 0, 0x80, 1]);
        assert_eq!(der_int(&[0, 0, 5]), vec![2, 1, 5]);
    }
}
