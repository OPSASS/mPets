use std::ffi::c_void;
use std::net::{Ipv4Addr, UdpSocket};
use std::time::Duration;

use windows_sys::Win32::Networking::WinHttp::{
    WinHttpCloseHandle, WinHttpConnect, WinHttpOpen, WinHttpOpenRequest, WinHttpQueryHeaders, WinHttpReadData,
    WinHttpReceiveResponse, WinHttpSendRequest, WinHttpSetOption, WinHttpSetTimeouts, WinHttpWebSocketClose,
    WinHttpWebSocketCompleteUpgrade, WinHttpWebSocketReceive, WinHttpWebSocketSend, WinHttpWebSocketShutdown,
    WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, WINHTTP_FLAG_SECURE, WINHTTP_OPTION_UPGRADE_TO_WEB_SOCKET, WINHTTP_QUERY_FLAG_NUMBER,
    WINHTTP_QUERY_STATUS_CODE, WINHTTP_WEB_SOCKET_BINARY_FRAGMENT_BUFFER_TYPE, WINHTTP_WEB_SOCKET_BINARY_MESSAGE_BUFFER_TYPE,
    WINHTTP_WEB_SOCKET_CLOSE_BUFFER_TYPE, WINHTTP_WEB_SOCKET_SUCCESS_CLOSE_STATUS,
};
use windows_sys::Win32::Security::Cryptography::{
    BCryptDestroyKey, BCryptGenRandom, BCryptHash, BCryptImportKeyPair, BCryptVerifySignature, BCRYPT_ECCKEY_BLOB,
    BCRYPT_ECCPUBLIC_BLOB, BCRYPT_ECDSA_P256_ALG_HANDLE, BCRYPT_ECDSA_PUBLIC_P256_MAGIC, BCRYPT_KEY_HANDLE,
    BCRYPT_SHA256_ALG_HANDLE, BCRYPT_USE_SYSTEM_PREFERRED_RNG,
};

use super::wide;
use crate::win::{HttpErr, WsErr};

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

fn agent() -> Vec<u16> {
    wide(concat!("MPets/", env!("CARGO_PKG_VERSION")))
}

/// Status code of a request that has its response.
unsafe fn status(req: *mut c_void) -> u32 {
    let mut status = 0u32;
    let mut len = 4u32;
    unsafe {
        WinHttpQueryHeaders(
            req,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            std::ptr::null(),
            &mut status as *mut u32 as *mut _,
            &mut len,
            std::ptr::null_mut(),
        )
    };
    status
}

/// GET through WinHTTP (system proxy settings, redirects followed, no cached copy). Returns the
/// body of a 200 answer of at most `max` bytes.
pub fn http_get(secure: bool, host: &str, port: u16, path: &str, max: usize) -> Result<Vec<u8>, HttpErr> {
    let agent = agent();
    let (host_w, path_w, verb) = (wide(host), wide(path), wide("GET"));
    let headers = wide("Cache-Control: no-cache\r\n");
    // SAFETY: plain WinHTTP calls on handles owned by `Handle`; every buffer outlives its call.
    unsafe {
        let session = Handle(WinHttpOpen(agent.as_ptr(), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, std::ptr::null(), std::ptr::null(), 0));
        if session.0.is_null() {
            return Err(HttpErr::Offline("mở phiên"));
        }
        WinHttpSetTimeouts(session.0, 10_000, 10_000, 15_000, 30_000);
        let conn = Handle(WinHttpConnect(session.0, host_w.as_ptr(), port, 0));
        if conn.0.is_null() {
            return Err(HttpErr::Offline("kết nối"));
        }
        let flags = if secure { WINHTTP_FLAG_SECURE } else { 0 };
        let req = Handle(WinHttpOpenRequest(conn.0, verb.as_ptr(), path_w.as_ptr(), std::ptr::null(), std::ptr::null(), std::ptr::null(), flags));
        if req.0.is_null() {
            return Err(HttpErr::Offline("tạo yêu cầu"));
        }
        if WinHttpSendRequest(req.0, headers.as_ptr(), (headers.len() - 1) as u32, std::ptr::null(), 0, 0, 0) == 0
            || WinHttpReceiveResponse(req.0, std::ptr::null_mut()) == 0
        {
            return Err(HttpErr::Offline("gửi yêu cầu"));
        }
        match status(req.0) {
            200 => {}
            s => return Err(HttpErr::Status(s)),
        }
        let mut body = Vec::new();
        let mut buf = vec![0u8; 64 * 1024];
        loop {
            let mut got = 0u32;
            if WinHttpReadData(req.0, buf.as_mut_ptr() as *mut _, buf.len() as u32, &mut got) == 0 {
                return Err(HttpErr::Offline("tải dữ liệu"));
            }
            if got == 0 {
                break;
            }
            body.extend_from_slice(&buf[..got as usize]);
            if body.len() > max {
                return Err(HttpErr::TooBig);
            }
        }
        Ok(body)
    }
}

pub fn sha256(data: &[u8]) -> Option<[u8; 32]> {
    let mut out = [0u8; 32];
    // SAFETY: the SHA-256 pseudo-handle needs no setup; input and output buffers are valid.
    let st = unsafe { BCryptHash(BCRYPT_SHA256_ALG_HANDLE, std::ptr::null(), 0, data.as_ptr(), data.len() as u32, out.as_mut_ptr(), 32) };
    (st == 0).then_some(out)
}

/// True if `sig` (r then s, 64 bytes) is an ECDSA P-256 signature of `hash` by the public key
/// whose x and y coordinates are `xy`.
pub fn verify_p256(xy: &[u8], hash: &[u8; 32], sig: &[u8]) -> bool {
    if xy.len() != 64 || sig.len() != 64 {
        return false;
    }
    let head = BCRYPT_ECCKEY_BLOB { dwMagic: BCRYPT_ECDSA_PUBLIC_P256_MAGIC, cbKey: 32 };
    let mut blob = Vec::with_capacity(8 + 64);
    blob.extend_from_slice(&head.dwMagic.to_le_bytes());
    blob.extend_from_slice(&head.cbKey.to_le_bytes());
    blob.extend_from_slice(xy);
    let mut key: BCRYPT_KEY_HANDLE = std::ptr::null_mut();
    // SAFETY: the blob is a well-formed ECC public key blob; the key handle is destroyed below.
    unsafe {
        if BCryptImportKeyPair(BCRYPT_ECDSA_P256_ALG_HANDLE, std::ptr::null_mut(), BCRYPT_ECCPUBLIC_BLOB, &mut key, blob.as_ptr(), blob.len() as u32, 0) != 0 {
            return false;
        }
        let ok = BCryptVerifySignature(key, std::ptr::null(), hash.as_ptr(), 32, sig.as_ptr(), 64, 0) == 0;
        BCryptDestroyKey(key);
        ok
    }
}

/// Fills a buffer from the system's secure random generator; false if it failed.
pub fn random_bytes(buf: &mut [u8]) -> bool {
    // SAFETY: the buffer is valid for its length; the system RNG needs no algorithm handle.
    unsafe { BCryptGenRandom(std::ptr::null_mut(), buf.as_mut_ptr(), buf.len() as u32, BCRYPT_USE_SYSTEM_PREFERRED_RNG) == 0 }
}

/// A UDP socket on `port` that other sockets may bind too (SO_REUSEADDR).
pub fn shared_udp(port: u16) -> Option<UdpSocket> {
    use std::os::windows::io::FromRawSocket;
    use windows_sys::Win32::Networking::WinSock::{
        bind, closesocket, setsockopt, socket, AF_INET, INVALID_SOCKET, IPPROTO_UDP, SOCKADDR, SOCKADDR_IN, SOCK_DGRAM, SOL_SOCKET,
        SO_REUSEADDR,
    };
    // Creating a std socket first makes std start WinSock.
    drop(UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)));
    unsafe {
        let s = socket(AF_INET as i32, SOCK_DGRAM, IPPROTO_UDP);
        if s == INVALID_SOCKET {
            return None;
        }
        let on: i32 = 1;
        setsockopt(s, SOL_SOCKET, SO_REUSEADDR, (&on as *const i32).cast(), 4);
        let mut addr: SOCKADDR_IN = std::mem::zeroed();
        addr.sin_family = AF_INET;
        addr.sin_port = port.to_be();
        if bind(s, (&addr as *const SOCKADDR_IN).cast::<SOCKADDR>(), std::mem::size_of::<SOCKADDR_IN>() as i32) != 0 {
            closesocket(s);
            return None;
        }
        // SAFETY: `s` is a bound socket we own, handed over to the UdpSocket.
        Some(UdpSocket::from_raw_socket(s as u64))
    }
}

/// A WebSocket client over WinHTTP, so the system proxy and certificate store apply.
/// One thread may send while another receives, as WinHTTP allows.
pub struct WsConn {
    session: *mut c_void,
    conn: *mut c_void,
    sock: *mut c_void,
}

// SAFETY: WinHTTP handles may be used from any thread; WinHTTP allows one send and one receive at once.
unsafe impl Send for WsConn {}
unsafe impl Sync for WsConn {}

impl WsConn {
    /// Opens the WebSocket at `path` on `host`. `wait` bounds connecting and each receive.
    pub fn connect(secure: bool, host: &str, port: u16, path: &str, wait: Duration) -> Result<WsConn, WsErr> {
        let agent = agent();
        let (host, path, verb) = (wide(host), wide(path), wide("GET"));
        let ms = wait.as_millis().min(i32::MAX as u128) as i32;
        // SAFETY: plain WinHTTP calls on handles owned by `Handle`; every buffer outlives its call.
        unsafe {
            let session = Handle(WinHttpOpen(agent.as_ptr(), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, std::ptr::null(), std::ptr::null(), 0));
            if session.0.is_null() {
                return Err(WsErr::Offline);
            }
            WinHttpSetTimeouts(session.0, 10_000, 10_000, 15_000, ms);
            let conn = Handle(WinHttpConnect(session.0, host.as_ptr(), port, 0));
            if conn.0.is_null() {
                return Err(WsErr::Offline);
            }
            let flags = if secure { WINHTTP_FLAG_SECURE } else { 0 };
            let req = Handle(WinHttpOpenRequest(conn.0, verb.as_ptr(), path.as_ptr(), std::ptr::null(), std::ptr::null(), std::ptr::null(), flags));
            if req.0.is_null() || WinHttpSetOption(req.0, WINHTTP_OPTION_UPGRADE_TO_WEB_SOCKET, std::ptr::null(), 0) == 0 {
                return Err(WsErr::Offline);
            }
            WinHttpSetTimeouts(req.0, 10_000, 10_000, 15_000, ms);
            if WinHttpSendRequest(req.0, std::ptr::null(), 0, std::ptr::null(), 0, 0, 0) == 0 || WinHttpReceiveResponse(req.0, std::ptr::null_mut()) == 0 {
                return Err(WsErr::Offline);
            }
            match status(req.0) {
                101 => {}
                s => return Err(WsErr::Status(s)),
            }
            let sock = WinHttpWebSocketCompleteUpgrade(req.0, 0);
            if sock.is_null() {
                return Err(WsErr::Offline);
            }
            Ok(WsConn { session: session.take(), conn: conn.take(), sock })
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

impl Drop for WsConn {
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
