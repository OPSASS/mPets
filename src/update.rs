use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver};

use windows_sys::Win32::Networking::WinHttp::{
    WinHttpCloseHandle, WinHttpConnect, WinHttpOpen, WinHttpOpenRequest, WinHttpQueryHeaders, WinHttpReadData,
    WinHttpReceiveResponse, WinHttpSendRequest, WinHttpSetTimeouts, WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, WINHTTP_FLAG_SECURE,
    WINHTTP_QUERY_FLAG_NUMBER, WINHTTP_QUERY_STATUS_CODE,
};
use windows_sys::Win32::Security::Cryptography::{BCryptHash, BCRYPT_SHA256_ALG_HANDLE};

use crate::win;

/// GitHub repository whose Releases carry new versions.
pub const REPO: &str = "OPSASS/mPets";
/// Release assets the updater needs: the bare executable and its SHA-256 checksum.
const EXE_ASSET: &str = "mpets.exe";
const SUM_ASSET: &str = "mpets.exe.sha256";
/// Command-line flag given to the new process after an update.
pub const UPDATED_FLAG: &str = "--updated";
/// Downloads larger than this are refused.
const MAX_BYTES: usize = 64 << 20;

/// A newer release found on GitHub.
#[derive(Clone, Debug, PartialEq)]
pub struct Release {
    pub version: String,
    /// Release page, for the release notes.
    pub page: String,
    exe_url: String,
    sum_url: String,
}

pub enum Msg {
    /// The running version is the newest one.
    Latest,
    Found(Release),
    /// The new executable is in place; the app should start it and exit.
    Installed,
    Failed(String),
}

/// Checks for and installs new versions on a background thread; the UI polls `poll`.
pub struct Updater {
    rx: Option<Receiver<Msg>>,
    /// Newest release found by the last check.
    pub found: Option<Release>,
    pub installing: bool,
}

impl Updater {
    pub fn new() -> Self {
        Updater { rx: None, found: None, installing: false }
    }

    pub fn busy(&self) -> bool {
        self.rx.is_some()
    }

    /// Starts a check; `hwnd` is woken when the answer is ready.
    pub fn check(&mut self, hwnd: usize) {
        if self.busy() {
            return;
        }
        self.spawn(hwnd, || match fetch_latest() {
            Ok(Some(r)) => Msg::Found(r),
            Ok(None) => Msg::Latest,
            Err(e) => Msg::Failed(e),
        });
    }

    /// Downloads, verifies and swaps in the release found earlier.
    pub fn install(&mut self, hwnd: usize) {
        let Some(rel) = self.found.clone() else { return };
        if self.busy() {
            return;
        }
        self.installing = true;
        self.spawn(hwnd, move || match install(&rel) {
            Ok(()) => Msg::Installed,
            Err(e) => Msg::Failed(e),
        });
    }

    fn spawn(&mut self, hwnd: usize, job: impl FnOnce() -> Msg + Send + 'static) {
        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        std::thread::spawn(move || {
            let _ = tx.send(job());
            win::post_wake(hwnd);
        });
    }

    /// The finished job's result, if any.
    pub fn poll(&mut self) -> Option<Msg> {
        let msg = self.rx.as_ref()?.try_recv().ok()?;
        self.rx = None;
        self.installing = false;
        if let Msg::Found(r) = &msg {
            self.found = Some(r.clone());
        }
        Some(msg)
    }
}

/// Numeric parts of "v1.2.3"; None for pre-releases such as "1.3.0-beta".
fn parse_version(v: &str) -> Option<Vec<u64>> {
    let v = v.trim().trim_start_matches(['v', 'V']);
    v.split('.').map(|p| p.parse().ok()).collect()
}

/// True if `remote` is a newer stable version than `local`.
fn is_newer(remote: &str, local: &str) -> bool {
    match (parse_version(remote), parse_version(local)) {
        (Some(mut r), Some(mut l)) => {
            let n = r.len().max(l.len());
            r.resize(n, 0);
            l.resize(n, 0);
            r > l
        }
        _ => false,
    }
}

/// Every string value of `key` in a JSON document, in order (escapes decoded).
fn json_strings(json: &str, key: &str) -> Vec<String> {
    let pat = format!("\"{key}\"");
    let mut out = Vec::new();
    let mut rest = json;
    while let Some(i) = rest.find(&pat) {
        rest = &rest[i + pat.len()..];
        let after = rest.trim_start();
        let Some(after) = after.strip_prefix(':') else { continue };
        let Some(body) = after.trim_start().strip_prefix('"') else { continue };
        let mut s = String::new();
        let mut chars = body.chars();
        while let Some(c) = chars.next() {
            match c {
                '"' => break,
                '\\' => match chars.next() {
                    Some('n') => s.push('\n'),
                    Some('t') => s.push('\t'),
                    Some('u') => {
                        let hex: String = chars.by_ref().take(4).collect();
                        if let Some(ch) = u32::from_str_radix(&hex, 16).ok().and_then(char::from_u32) {
                            s.push(ch);
                        }
                    }
                    Some(other) => s.push(other),
                    None => break,
                },
                c => s.push(c),
            }
        }
        out.push(s);
    }
    out
}

/// Reads the "latest release" answer of the GitHub API.
fn parse_release(json: &str) -> Option<Release> {
    let version = json_strings(json, "tag_name").into_iter().next()?;
    // The release's own html_url comes before those of the author and assets.
    let page = json_strings(json, "html_url").into_iter().next().unwrap_or_default();
    let urls = json_strings(json, "browser_download_url");
    let asset = |name: &str| urls.iter().find(|u| u.rsplit('/').next() == Some(name)).cloned();
    Some(Release { version, page, exe_url: asset(EXE_ASSET)?, sum_url: asset(SUM_ASSET)? })
}

/// The newest release if it is newer than this build.
fn fetch_latest() -> Result<Option<Release>, String> {
    let body = http_get(&format!("https://api.github.com/repos/{REPO}/releases/latest"))?;
    let json = String::from_utf8_lossy(&body);
    let rel = parse_release(&json).ok_or("Bản phát hành mới nhất thiếu file mpets.exe hoặc mpets.exe.sha256.")?;
    Ok(is_newer(&rel.version, env!("CARGO_PKG_VERSION")).then_some(rel))
}

pub(crate) fn sha256(data: &[u8]) -> Option<[u8; 32]> {
    let mut out = [0u8; 32];
    // SAFETY: the SHA-256 pseudo-handle needs no setup; input and output buffers are valid.
    let st = unsafe { BCryptHash(BCRYPT_SHA256_ALG_HANDLE, std::ptr::null(), 0, data.as_ptr(), data.len() as u32, out.as_mut_ptr(), 32) };
    (st == 0).then_some(out)
}

/// First 64 hex digits of a checksum file ("<hash>  mpets.exe").
fn parse_sum(text: &str) -> Option<[u8; 32]> {
    let hex: String = text.trim().chars().take(64).collect();
    if hex.len() != 64 {
        return None;
    }
    let mut out = [0u8; 32];
    for (i, b) in out.iter_mut().enumerate() {
        *b = u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16).ok()?;
    }
    Some(out)
}

fn exe_path() -> Result<PathBuf, String> {
    std::env::current_exe().map_err(|e| format!("Không tìm thấy file chạy của app: {e}"))
}

fn old_path(exe: &Path) -> PathBuf {
    exe.with_extension("old")
}

/// Removes the executable left behind by the previous update (it was still running then).
pub fn cleanup() {
    if let Ok(exe) = exe_path() {
        let _ = std::fs::remove_file(old_path(&exe));
        let _ = std::fs::remove_file(exe.with_extension("new"));
    }
}

/// Downloads the new executable, checks its SHA-256 and swaps it in. A running exe cannot
/// be overwritten on Windows but it can be renamed, so the current one becomes `.old`.
fn install(rel: &Release) -> Result<(), String> {
    let sum = http_get(&rel.sum_url)?;
    let want = parse_sum(&String::from_utf8_lossy(&sum)).ok_or("File checksum không hợp lệ.")?;
    let exe_bytes = http_get(&rel.exe_url)?;
    if !exe_bytes.starts_with(b"MZ") {
        return Err("File tải về không phải chương trình Windows.".into());
    }
    if sha256(&exe_bytes) != Some(want) {
        return Err("File tải về không khớp checksum, đã huỷ cập nhật.".into());
    }
    let exe = exe_path()?;
    let new = exe.with_extension("new");
    let old = old_path(&exe);
    let denied = |e: std::io::Error| format!("Không ghi được vào thư mục của app ({e}). Hãy tải bản mới thủ công.");
    std::fs::write(&new, &exe_bytes).map_err(denied)?;
    let _ = std::fs::remove_file(&old);
    std::fs::rename(&exe, &old).map_err(denied)?;
    if let Err(e) = std::fs::rename(&new, &exe) {
        let _ = std::fs::rename(&old, &exe);
        return Err(denied(e));
    }
    Ok(())
}

/// Starts the freshly installed executable; it waits for this process to exit.
pub fn restart() {
    if let Ok(exe) = exe_path() {
        let _ = std::process::Command::new(exe).arg(UPDATED_FLAG).spawn();
    }
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

/// Closes a WinHTTP handle when dropped.
struct Handle(*mut core::ffi::c_void);

impl Drop for Handle {
    fn drop(&mut self) {
        if !self.0.is_null() {
            // SAFETY: the handle came from WinHTTP and is closed once.
            unsafe { WinHttpCloseHandle(self.0) };
        }
    }
}

/// HTTPS GET through WinHTTP (system proxy settings, redirects followed). Returns the body of a 200 answer.
fn http_get(url: &str) -> Result<Vec<u8>, String> {
    let rest = url.strip_prefix("https://").ok_or("Chỉ hỗ trợ https.")?;
    let (host, path) = rest.split_once('/').map(|(h, p)| (h, format!("/{p}"))).unwrap_or((rest, "/".into()));
    let offline = |what: &str| format!("Không kết nối được tới máy chủ cập nhật ({what}).");
    let agent = wide(concat!("MPets/", env!("CARGO_PKG_VERSION")));
    let (host_w, path_w, verb) = (wide(host), wide(&path), wide("GET"));
    let headers = wide("Accept: application/vnd.github+json\r\n");
    // SAFETY: plain WinHTTP calls on handles owned by `Handle`; every buffer outlives its call.
    unsafe {
        let session = Handle(WinHttpOpen(agent.as_ptr(), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, std::ptr::null(), std::ptr::null(), 0));
        if session.0.is_null() {
            return Err(offline("mở phiên"));
        }
        WinHttpSetTimeouts(session.0, 10_000, 10_000, 15_000, 30_000);
        let conn = Handle(WinHttpConnect(session.0, host_w.as_ptr(), 443, 0));
        if conn.0.is_null() {
            return Err(offline("kết nối"));
        }
        let req = Handle(WinHttpOpenRequest(conn.0, verb.as_ptr(), path_w.as_ptr(), std::ptr::null(), std::ptr::null(), std::ptr::null(), WINHTTP_FLAG_SECURE));
        if req.0.is_null() {
            return Err(offline("tạo yêu cầu"));
        }
        if WinHttpSendRequest(req.0, headers.as_ptr(), (headers.len() - 1) as u32, std::ptr::null(), 0, 0, 0) == 0
            || WinHttpReceiveResponse(req.0, std::ptr::null_mut()) == 0
        {
            return Err(offline("gửi yêu cầu"));
        }
        let mut status = 0u32;
        let mut len = 4u32;
        WinHttpQueryHeaders(
            req.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            std::ptr::null(),
            &mut status as *mut u32 as *mut _,
            &mut len,
            std::ptr::null_mut(),
        );
        match status {
            200 => {}
            404 => return Err("Chưa có bản phát hành nào trên GitHub.".into()),
            403 | 429 => return Err("GitHub tạm thời giới hạn số lần kiểm tra, thử lại sau.".into()),
            s => return Err(format!("Máy chủ cập nhật trả về lỗi {s}.")),
        }
        let mut body = Vec::new();
        let mut buf = vec![0u8; 64 * 1024];
        loop {
            let mut got = 0u32;
            if WinHttpReadData(req.0, buf.as_mut_ptr() as *mut _, buf.len() as u32, &mut got) == 0 {
                return Err(offline("tải dữ liệu"));
            }
            if got == 0 {
                break;
            }
            body.extend_from_slice(&buf[..got as usize]);
            if body.len() > MAX_BYTES {
                return Err("File tải về quá lớn.".into());
            }
        }
        Ok(body)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compares_versions() {
        assert!(is_newer("v0.2.0", "0.1.9"));
        assert!(is_newer("1.0", "0.9.9"));
        assert!(is_newer("0.1.1", "0.1"));
        assert!(!is_newer("v0.1.0", "0.1.0"));
        assert!(!is_newer("0.0.9", "0.1.0"));
        assert!(!is_newer("0.3.0-beta", "0.1.0"), "pre-releases are skipped");
    }

    #[test]
    fn reads_the_github_release_answer() {
        let json = r#"{"url":"https://api.github.com/repos/OPSASS/mPets/releases/1",
            "html_url":"https://github.com/OPSASS/mPets/releases/tag/v0.2.0","tag_name":"v0.2.0",
            "author":{"login":"x","html_url":"https://github.com/x"},
            "assets":[
              {"name":"MPets-v0.2.0-win-x64.zip","browser_download_url":"https://github.com/OPSASS/mPets/releases/download/v0.2.0/MPets-v0.2.0-win-x64.zip"},
              {"name":"mpets.exe","browser_download_url":"https://github.com/OPSASS/mPets/releases/download/v0.2.0/mpets.exe"},
              {"name":"mpets.exe.sha256","browser_download_url":"https://github.com/OPSASS/mPets/releases/download/v0.2.0/mpets.exe.sha256"}],
            "body":"Fix \"bugs\"\nand âm thanh"}"#;
        let r = parse_release(json).unwrap();
        assert_eq!(r.version, "v0.2.0");
        assert_eq!(r.page, "https://github.com/OPSASS/mPets/releases/tag/v0.2.0");
        assert!(r.exe_url.ends_with("/v0.2.0/mpets.exe"));
        assert!(r.sum_url.ends_with("/mpets.exe.sha256"));
        assert_eq!(json_strings(json, "body"), vec!["Fix \"bugs\"\nand âm thanh".to_string()]);
        assert!(parse_release(&json.replace("mpets.exe.sha256", "other.txt")).is_none(), "no checksum, no update");
    }

    #[test]
    fn sha256_matches_known_digest() {
        let d = sha256(b"abc").unwrap();
        let want = parse_sum("ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad  mpets.exe").unwrap();
        assert_eq!(d, want);
        assert!(parse_sum("xyz").is_none());
    }
}
