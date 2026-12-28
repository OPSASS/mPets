use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver};

use crate::win;

/// Where new versions are published (`npm run release` in `cloud/`): `latest.json` and the executable.
const UPDATE_URL: &str = "https://mpets.pages.dev/update/";
/// The P-256 key releases are signed with: X then Y, in hex. Its private half stays with the publisher,
/// so a server that was broken into still cannot hand out another program.
const PUBLIC_KEY: &str = "81df8f3d035cd0eb4f327cca6e66fa2e3b4d3421065180203f7a45045b40cc9b9986be3533f9086c4c843d0393bc30761923702bf4afa65e5376b03481304885";
/// Command-line flag given to the new process after an update.
pub const UPDATED_FLAG: &str = "--updated";
/// The signed description of the newest release for this platform.
const MANIFEST: &str = if cfg!(windows) {
    "latest.json"
} else if cfg!(target_arch = "aarch64") {
    "latest-macos-arm64.json"
} else {
    "latest-macos-x64.json"
};
/// Downloads larger than this are refused.
const MAX_BYTES: usize = 64 << 20;

/// A newer release, as its signed `latest.json` describes it.
#[derive(Clone, Debug, PartialEq)]
pub struct Release {
    pub version: String,
    /// Where to download it by hand.
    pub page: String,
    /// What changed, as the publisher wrote it (may be empty).
    pub notes: String,
    sha: [u8; 32],
    size: usize,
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

/// What a release signature covers; the same text as `signedText` in `cloud/scripts/release.mjs`.
fn signed_text(version: &str, file: &str, sha: &str, size: &str) -> String {
    format!("MPETS-UPDATE\n{version}\n{file}\n{sha}\n{size}")
}

fn unhex(s: &str) -> Option<Vec<u8>> {
    let s = s.trim();
    if s.len() % 2 != 0 {
        return None;
    }
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(s.get(i..i + 2)?, 16).ok()).collect()
}

/// True if `sig` (r then s, 64 bytes) is an ECDSA P-256 signature of `hash` by the key `key_hex`.
fn verify(key_hex: &str, hash: &[u8; 32], sig: &[u8]) -> bool {
    let Some(xy) = unhex(key_hex).filter(|k| k.len() == 64) else { return false };
    if sig.len() != 64 {
        return false;
    }
    win::verify_p256(&xy, hash, sig)
}

/// Reads `latest.json`; None when a field is missing or the signature by `key_hex` does not hold.
fn parse_manifest(json: &str, key_hex: &str) -> Option<Release> {
    let get = |k: &str| json_strings(json, k).into_iter().next();
    let (version, file, sha, size, sig) = (get("version")?, get("file")?, get("sha256")?, get("size")?, get("sig")?);
    let plain = !file.is_empty() && file.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'));
    if !plain {
        return None;
    }
    let hash = sha256(signed_text(&version, &file, &sha, &size).as_bytes())?;
    if !verify(key_hex, &hash, &unhex(&sig)?) {
        return None;
    }
    let notes = get("notes").map(|n| n.chars().filter(|c| !c.is_control() || *c == '\n').take(300).collect()).unwrap_or_default();
    Some(Release { version, page: format!("{UPDATE_URL}{file}"), notes, sha: parse_sum(&sha)?, size: size.parse().ok()? })
}

/// The newest release if it is newer than this build.
fn fetch_latest() -> Result<Option<Release>, String> {
    let body = http_get(&format!("{UPDATE_URL}{MANIFEST}"))?;
    // A missing file is answered with the site's home page rather than a 404.
    if !body.trim_ascii_start().starts_with(b"{") {
        return Err("Chưa có bản phát hành nào.".into());
    }
    let json = String::from_utf8_lossy(&body);
    let rel = parse_manifest(&json, PUBLIC_KEY).ok_or("Thông tin bản mới không hợp lệ hoặc sai chữ ký, đã bỏ qua.")?;
    Ok(is_newer(&rel.version, env!("CARGO_PKG_VERSION")).then_some(rel))
}

pub(crate) use win::sha256;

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

/// What an update replaces: the executable on Windows, the whole `MPets.app` on macOS.
fn installed_path() -> Result<PathBuf, String> {
    let exe = exe_path()?;
    if cfg!(windows) {
        return Ok(exe);
    }
    #[cfg(target_os = "macos")]
    let exe = win::original_path(&exe);
    exe.ancestors()
        .nth(3)
        .filter(|a| a.extension().is_some_and(|e| e == "app"))
        .map(Path::to_path_buf)
        .ok_or_else(|| "App không chạy từ MPets.app nên không tự cập nhật được. Hãy tải bản mới thủ công.".into())
}

fn old_path(p: &Path) -> PathBuf {
    p.with_extension("old")
}

fn remove_any(p: &Path) {
    let _ = std::fs::remove_file(p);
    let _ = std::fs::remove_dir_all(p);
}

/// Removes what the previous update left behind (it was still running then).
pub fn cleanup() {
    if let Ok(p) = installed_path() {
        remove_any(&old_path(&p));
        remove_any(&p.with_extension("new"));
    }
}

fn denied(e: std::io::Error) -> String {
    if cfg!(target_os = "macos") {
        format!("Không ghi được vào thư mục của app ({e}). Hãy kéo MPets vào thư mục Ứng dụng và bật MPets trong Cài đặt hệ thống > Quyền riêng tư & Bảo mật > Quản lý ứng dụng, hoặc tải bản mới thủ công.")
    } else {
        format!("Không ghi được vào thư mục của app ({e}). Hãy tải bản mới thủ công.")
    }
}

/// Downloads the new release, checks it against the signed size and SHA-256 and swaps it in.
/// A running program cannot be overwritten on Windows but it can be renamed, so the current one
/// becomes `.old`.
fn install(rel: &Release) -> Result<(), String> {
    let bytes = http_get(&rel.page)?;
    let kind_ok = if cfg!(windows) { bytes.starts_with(b"MZ") } else { bytes.starts_with(b"PK") };
    if !kind_ok {
        return Err("File tải về không đúng loại, đã huỷ cập nhật.".into());
    }
    if bytes.len() != rel.size || sha256(&bytes) != Some(rel.sha) {
        return Err("File tải về không khớp checksum, đã huỷ cập nhật.".into());
    }
    let target = installed_path()?;
    let new = target.with_extension("new");
    let old = old_path(&target);
    remove_any(&new);
    if cfg!(windows) {
        std::fs::write(&new, &bytes).map_err(denied)?;
    } else {
        unpack_app(&bytes, &new)?;
    }
    remove_any(&old);
    std::fs::rename(&target, &old).map_err(denied)?;
    if let Err(e) = std::fs::rename(&new, &target) {
        let _ = std::fs::rename(&old, &target);
        return Err(denied(e));
    }
    Ok(())
}

/// Unzips a release's `MPets.app` into `dest` with the system's `ditto`.
fn unpack_app(zip: &[u8], dest: &Path) -> Result<(), String> {
    let fail = || "Không giải nén được bản mới. Hãy tải bản mới thủ công.".to_string();
    let parent = dest.parent().ok_or_else(fail)?;
    let work = parent.join(".mpets-update");
    remove_any(&work);
    std::fs::create_dir_all(&work).map_err(denied)?;
    let file = work.join("update.zip");
    std::fs::write(&file, zip).map_err(|_| fail())?;
    let ok = std::process::Command::new("ditto").arg("-x").arg("-k").arg(&file).arg(&work).status().is_ok_and(|s| s.success());
    let app = work.join("MPets.app");
    let result = if ok && app.join("Contents").join("MacOS").join("mpets").exists() {
        std::fs::rename(&app, dest).map_err(denied)
    } else {
        Err(fail())
    };
    remove_any(&work);
    result
}

/// Starts the freshly installed version; it waits for this process to exit.
pub fn restart() {
    if cfg!(windows) {
        if let Ok(exe) = exe_path() {
            let _ = std::process::Command::new(exe).arg(UPDATED_FLAG).spawn();
        }
    } else if let Ok(app) = installed_path() {
        let _ = std::process::Command::new("open").arg("-n").arg(&app).arg("--args").arg(UPDATED_FLAG).spawn();
    }
}

/// GET with the system's proxy settings, redirects followed, no cached copy. Returns the body
/// of a 200 answer. Plain http only for this computer, to try a local server.
pub(crate) fn http_get(url: &str) -> Result<Vec<u8>, String> {
    let (secure, rest) = match (url.strip_prefix("https://"), url.strip_prefix("http://")) {
        (Some(r), _) => (true, r),
        (_, Some(r)) if r.starts_with("127.0.0.1") || r.starts_with("localhost") => (false, r),
        _ => return Err("Chỉ hỗ trợ https.".into()),
    };
    let (authority, path) = rest.split_once('/').map(|(h, p)| (h, format!("/{p}"))).unwrap_or((rest, "/".into()));
    let (host, port) = match authority.rsplit_once(':') {
        Some((h, p)) => (h, p.parse::<u16>().map_err(|_| "Địa chỉ không hợp lệ.".to_string())?),
        None => (authority, if secure { 443 } else { 80 }),
    };
    win::http_get(secure, host, port, &path, MAX_BYTES).map_err(|e| match e {
        win::HttpErr::Offline(what) => format!("Không kết nối được tới máy chủ ({what})."),
        win::HttpErr::Status(404) => "Chưa có bản phát hành nào.".into(),
        win::HttpErr::Status(403 | 429) => "Máy chủ cập nhật tạm thời từ chối, thử lại sau.".into(),
        win::HttpErr::Status(s) => format!("Máy chủ cập nhật trả về lỗi {s}."),
        win::HttpErr::TooBig => "File tải về quá lớn.".into(),
    })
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

    /// Signed by a throwaway key with `cloud/scripts/release.mjs`'s scheme.
    const TEST_KEY: &str = "032d88d65732494594b49f05d8724dd58812ea82f7580af603b795509830d282a03c570f0d2558ce5b7720abdc07c0c2f9e88a144174badc009c6b7e1cfe09d1";
    const TEST_MANIFEST: &str = r#"{"version":"0.3.0","file":"mpets-0.3.0.exe","sha256":"ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad","size":"3","notes":"Sửa \"lỗi\"","sig":"3a77628be1f1841c0fd74bc21006e954c290969bde727e2ad3050870a7388fa28a09ebd571628c799573e174c7d8cd5ace5c6cb41a33c84a64116230f8c73fc4"}"#;

    #[test]
    fn reads_a_signed_release() {
        let r = parse_manifest(TEST_MANIFEST, TEST_KEY).unwrap();
        assert_eq!((r.version.as_str(), r.size), ("0.3.0", 3));
        assert_eq!(r.page, format!("{UPDATE_URL}mpets-0.3.0.exe"));
        assert_eq!(Some(r.sha), sha256(b"abc"));
        assert_eq!(r.notes, "Sửa \"lỗi\"");
    }

    #[test]
    fn refuses_a_release_that_was_changed_or_signed_by_another_key() {
        assert!(parse_manifest(TEST_MANIFEST, PUBLIC_KEY).is_none(), "another key");
        assert!(parse_manifest(&TEST_MANIFEST.replace("\"0.3.0\"", "\"9.9.9\""), TEST_KEY).is_none(), "version changed");
        assert!(parse_manifest(&TEST_MANIFEST.replace("ba7816bf", "aa7816bf"), TEST_KEY).is_none(), "checksum changed");
        assert!(parse_manifest(&TEST_MANIFEST.replace("\"3\"", "\"4\""), TEST_KEY).is_none(), "size changed");
        assert!(parse_manifest(&TEST_MANIFEST.replace("mpets-0.3.0.exe", "../x.exe"), TEST_KEY).is_none(), "path in the file name");
        assert!(parse_manifest(&TEST_MANIFEST.replace("\"sig\":\"3a", "\"sig\":\"4a"), TEST_KEY).is_none(), "signature changed");
    }

    /// The release on the update server reads, carries a valid signature and matches its file.
    #[test]
    #[ignore]
    fn the_published_release_is_signed() {
        let json = String::from_utf8(http_get(&format!("{UPDATE_URL}latest.json")).unwrap()).unwrap();
        let r = parse_manifest(&json, PUBLIC_KEY).expect("a release signed with PUBLIC_KEY");
        let exe = http_get(&r.page).unwrap();
        assert_eq!((exe.len(), sha256(&exe)), (r.size, Some(r.sha)));
    }

    #[test]
    fn sha256_matches_known_digest() {
        let d = sha256(b"abc").unwrap();
        let want = parse_sum("ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad  mpets.exe").unwrap();
        assert_eq!(d, want);
        assert!(parse_sum("xyz").is_none());
    }
}
