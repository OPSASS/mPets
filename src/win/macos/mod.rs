use std::ffi::c_void;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::ptr::null_mut;

mod app;
mod audio;
mod ax;
mod desktop;
mod ffi;
mod net;

pub use app::*;
pub use audio::*;
pub use ax::element_at;
pub use desktop::*;
pub use net::*;

use super::{resize_zone, Ev, EvKind, Item, WinKind};
use ffi::*;

pub type HWND = *mut c_void;
/// A CoreGraphics bitmap context.
pub type HDC = *mut c_void;
/// A boxed `Font`.
pub type HFONT = *mut c_void;
/// A CGImage.
pub type HICON = *mut c_void;

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RECT {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

/// Starts the application object; macOS scales windows itself, so nothing else is needed.
pub fn dpi_aware() {
    app::app();
}

/// Size of the primary screen in pixels.
#[cfg(test)]
pub fn screen_size() -> (i32, i32) {
    let (f, s) = app::screen0();
    ((f.size.width * s) as i32, (f.size.height * s) as i32)
}

/// Presses and releases a key, for the live preview tests that close their windows.
#[cfg(test)]
pub fn tap_key(vk: u16) {
    let code = match vk {
        0x1B => 53,
        0x0D => 36,
        _ => return,
    };
    unsafe {
        for down in [true, false] {
            let e = CGEventCreateKeyboardEvent(null_mut(), code, down);
            CGEventPost(0, e);
            CFRelease(e);
        }
    }
}

/// The cursor in app pixels (primary screen pixels, top-left origin).
pub fn cursor() -> (f32, f32) {
    unsafe {
        let e = CGEventCreate(null_mut());
        if e.is_null() {
            return (0.0, 0.0);
        }
        let p = CGEventGetLocation(e);
        CFRelease(e);
        let s = app::scale();
        ((p.x * s) as f32, (p.y * s) as f32)
    }
}

/// Moves the real mouse pointer (the pet carrying it off).
pub fn set_cursor_pos(x: f32, y: f32) {
    let s = app::scale();
    unsafe {
        CGWarpMouseCursorPosition(CGPoint { x: x as f64 / s, y: y as f64 / s });
        CGAssociateMouseAndMouseCursorPosition(true);
    }
}

/// A CoreText font and whether it is drawn smoothed.
struct Font {
    ct: CTFontRef,
    smooth: bool,
}

fn boxed(ct: CTFontRef, smooth: bool) -> HFONT {
    Box::into_raw(Box::new(Font { ct, smooth })) as HFONT
}

/// UI font (the system font) of `px` pixels.
pub fn font(px: i32, bold: bool) -> HFONT {
    let kind = if bold { kCTFontUIFontEmphasizedSystem } else { kCTFontUIFontSystem };
    boxed(unsafe { CTFontCreateUIFontForLanguage(kind, px.max(1) as f64, std::ptr::null()) }, true)
}

/// Crisp font without smoothing, for pixel-art text (drawn small, then scaled up).
pub fn pixel_font(px: i32, bold: bool) -> HFONT {
    let name = cfstr(if bold { "Verdana-Bold" } else { "Verdana" });
    let ct = unsafe { CTFontCreateWithName(name, px.max(1) as f64, std::ptr::null()) };
    unsafe { CFRelease(name) };
    boxed(ct, false)
}

pub fn delete_font(f: HFONT) {
    if f.is_null() {
        return;
    }
    let f = unsafe { Box::from_raw(f as *mut Font) };
    unsafe { CFRelease(f.ct) };
}

/// A framesetter for `text` in `font` and color 0xRRGGBB; the caller releases it.
fn framesetter(font: HFONT, text: &str, rgb: u32) -> CTFramesetterRef {
    let f = unsafe { &*(font as *const Font) };
    unsafe {
        let s = cfstr(text);
        let c = |sh: u32| ((rgb >> sh) & 0xFF) as f64 / 255.0;
        let color = CGColorCreateSRGB(c(16), c(8), c(0), 1.0);
        let keys = [kCTFontAttributeName, kCTForegroundColorAttributeName];
        let vals = [f.ct as CFTypeRef, color as CFTypeRef];
        let attrs = CFDictionaryCreate(std::ptr::null(), keys.as_ptr(), vals.as_ptr(), 2, &kCFTypeDictionaryKeyCallBacks, &kCFTypeDictionaryValueCallBacks);
        let astr = CFAttributedStringCreate(std::ptr::null(), s, attrs);
        let fs = CTFramesetterCreateWithAttributedString(astr);
        CFRelease(astr);
        CFRelease(attrs);
        CGColorRelease(color);
        CFRelease(s);
        fs
    }
}

/// Size of wrapped `text` at most `max_w` px wide.
pub fn measure_text(_dc: HDC, font: HFONT, text: &str, max_w: i32) -> (i32, i32) {
    let fs = framesetter(font, if text.is_empty() { " " } else { text }, 0);
    let size = unsafe {
        let s = CTFramesetterSuggestFrameSizeWithConstraints(
            fs,
            CFRange { location: 0, length: 0 },
            std::ptr::null(),
            CGSize { width: max_w.max(1) as f64, height: f64::MAX },
            null_mut(),
        );
        CFRelease(fs);
        s
    };
    (size.width.ceil() as i32, size.height.ceil() as i32)
}

/// Draws wrapped text in `r` with color 0xRRGGBB.
pub fn draw_text(dc: HDC, font: HFONT, text: &str, r: RECT, rgb: u32) {
    if text.is_empty() || dc.is_null() || r.right <= r.left || r.bottom <= r.top {
        return;
    }
    let smooth = unsafe { (*(font as *const Font)).smooth };
    let fs = framesetter(font, text, rgb);
    unsafe {
        let h = CGBitmapContextGetHeight(dc) as f64;
        // CoreGraphics counts y from the bottom.
        let box_ = CGRect::new(r.left as f64, h - r.bottom as f64, (r.right - r.left) as f64, (r.bottom - r.top) as f64);
        let path = CGPathCreateWithRect(box_, std::ptr::null());
        let frame = CTFramesetterCreateFrame(fs, CFRange { location: 0, length: 0 }, path, std::ptr::null());
        CGContextSaveGState(dc);
        CGContextSetTextMatrix(dc, IDENTITY);
        CGContextSetShouldAntialias(dc, smooth);
        CGContextSetShouldSmoothFonts(dc, false);
        CTFrameDraw(frame, dc);
        CGContextRestoreGState(dc);
        CFRelease(frame);
        CGPathRelease(path);
        CFRelease(fs);
    }
}

/// Like `draw_text`, the text moved up by `dy` px and cut off at the edges of `r`.
pub fn draw_text_scrolled(dc: HDC, font: HFONT, text: &str, r: RECT, rgb: u32, dy: i32) {
    if dc.is_null() {
        return;
    }
    unsafe {
        let h = CGBitmapContextGetHeight(dc) as f64;
        CGContextSaveGState(dc);
        CGContextClipToRect(dc, CGRect::new(r.left as f64, h - r.bottom as f64, (r.right - r.left) as f64, (r.bottom - r.top) as f64));
        draw_text(dc, font, text, RECT { top: r.top - dy, bottom: r.bottom - dy + 100_000, ..r }, rgb);
        CGContextRestoreGState(dc);
    }
}

/// Off-screen 32bpp bitmap with its own context (text and pixels drawn before scaling up).
pub struct Dib {
    ctx: CGContextRef,
    buf: Vec<u32>,
    pub w: i32,
    pub h: i32,
}

impl Dib {
    pub fn new(w: i32, h: i32) -> Self {
        let (w, h) = (w.max(1), h.max(1));
        let mut buf = vec![0u32; (w * h) as usize];
        let ctx = app::bitmap_context(&mut buf, w, h);
        Dib { ctx, buf, w, h }
    }

    pub fn dc(&self) -> HDC {
        self.ctx
    }

    pub fn buffer(&mut self) -> &mut [u32] {
        let n = (self.w * self.h) as usize;
        &mut self.buf[..n]
    }
}

impl Drop for Dib {
    fn drop(&mut self) {
        if !self.ctx.is_null() {
            unsafe { CGContextRelease(self.ctx) };
        }
    }
}

/// Screen scale (pixels per point), for windows that are not created yet.
pub fn system_scale() -> f32 {
    app::scale() as f32
}

/// Primary screen area without the menu bar and the Dock.
pub fn work_area() -> RECT {
    use objc2::msg_send;
    objc2::rc::autoreleasepool(|_| unsafe {
        let screens: app::Id = msg_send![objc2::class!(NSScreen), screens];
        let first: app::Id = if screens.is_null() { null_mut() } else { msg_send![screens, firstObject] };
        if first.is_null() {
            return RECT { left: 0, top: 0, right: 1280, bottom: 720 };
        }
        let r: CGRect = msg_send![first, visibleFrame];
        app::from_cocoa(r)
    })
}

/// Puts text on the clipboard.
pub fn set_clipboard_text(text: &str) -> bool {
    let Ok(mut child) = std::process::Command::new("pbcopy").stdin(std::process::Stdio::piped()).spawn() else { return false };
    let ok = child.stdin.take().is_some_and(|mut i| i.write_all(text.as_bytes()).is_ok());
    child.wait().is_ok_and(|s| s.success()) && ok
}

/// Text on the clipboard, if any.
pub fn clipboard_text() -> Option<String> {
    let out = std::process::Command::new("pbpaste").output().ok()?;
    let s = String::from_utf8_lossy(&out.stdout).chars().take(4096).collect::<String>();
    (!s.is_empty()).then_some(s)
}

/// Shows a file selected in Finder.
pub fn reveal_file(path: &Path) {
    let _ = std::process::Command::new("open").arg("-R").arg(path).spawn();
}

/// Opens a URL in the default browser.
pub fn open_url(url: &str) {
    let _ = std::process::Command::new("open").arg(url).spawn();
}

/// Where an app really is when macOS runs it from a read-only copy: a downloaded app that was not
/// moved in Finder is started from a random `AppTranslocation` folder.
pub fn original_path(path: &Path) -> PathBuf {
    use std::os::unix::ffi::{OsStrExt, OsStringExt};
    if !path.to_string_lossy().contains("/AppTranslocation/") {
        return path.to_path_buf();
    }
    let bytes = path.as_os_str().as_bytes();
    unsafe {
        // Not in Apple's public headers, so it is looked up by name.
        let f = dlsym(RTLD_DEFAULT, c"SecTranslocateCreateOriginalPathForURL".as_ptr());
        if f.is_null() {
            return path.to_path_buf();
        }
        let original: unsafe extern "C" fn(CFTypeRef, *mut CFErrorRef) -> CFTypeRef = std::mem::transmute(f);
        let url = CFURLCreateFromFileSystemRepresentation(std::ptr::null(), bytes.as_ptr(), bytes.len() as CFIndex, 0);
        if url.is_null() {
            return path.to_path_buf();
        }
        let real = original(url, null_mut());
        CFRelease(url);
        if real.is_null() {
            return path.to_path_buf();
        }
        let mut buf = vec![0u8; 4096];
        let ok = CFURLGetFileSystemRepresentation(real, 1, buf.as_mut_ptr(), buf.len() as CFIndex) != 0;
        CFRelease(real);
        if !ok {
            return path.to_path_buf();
        }
        buf.truncate(buf.iter().position(|&b| b == 0).unwrap_or(0));
        PathBuf::from(std::ffi::OsString::from_vec(buf))
    }
}

fn launch_agent() -> Option<PathBuf> {
    std::env::var_os("HOME").map(|h| PathBuf::from(h).join("Library").join("LaunchAgents").join("vn.mpets.app.plist"))
}

/// Adds or removes MPets from the programs started at sign-in (current user only).
pub fn set_autostart(on: bool) {
    let Some(path) = launch_agent() else { return };
    if !on {
        let _ = std::fs::remove_file(path);
        return;
    }
    let Ok(exe) = std::env::current_exe() else { return };
    // Run from a quarantined download, macOS moves the app to a random read-only path each launch:
    // a sign-in item there would not start and macOS would announce a new one every time.
    if exe.to_string_lossy().contains("/AppTranslocation/") {
        return;
    }
    let esc = |s: &str| s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
    let plist = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n<plist version=\"1.0\">\n<dict>\n  <key>Label</key><string>vn.mpets.app</string>\n  <key>ProgramArguments</key><array><string>{}</string></array>\n  <key>RunAtLoad</key><true/>\n</dict>\n</plist>\n",
        esc(&exe.to_string_lossy())
    );
    // macOS announces every changed sign-in item, so an unchanged one is left alone.
    if std::fs::read_to_string(&path).is_ok_and(|old| old == plist) {
        return;
    }
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let _ = std::fs::write(path, plist);
}

/// Seconds since the last keyboard or mouse input anywhere in the system.
pub fn input_idle_secs() -> f32 {
    unsafe { CGEventSourceSecondsSinceLastEventType(kCGEventSourceStateHIDSystemState, kCGAnyInputEventType) as f32 }
}

fn now_tm() -> Tm {
    unsafe {
        let t = time(null_mut());
        let mut tm: Tm = std::mem::zeroed();
        localtime_r(&t, &mut tm);
        tm
    }
}

/// Local (hour, minute, day, month, weekday with 0 = Sunday).
pub fn local_time() -> (u32, u32, u32, u32, u32) {
    let t = now_tm();
    (t.tm_hour as u32, t.tm_min as u32, t.tm_mday as u32, t.tm_mon as u32 + 1, t.tm_wday as u32)
}

/// Local hour of the day, 0..23.
pub fn local_hour() -> u16 {
    now_tm().tm_hour as u16
}

/// True while any mouse button is held (the user may be dragging something).
pub fn mouse_busy() -> bool {
    (0..3).any(|b| unsafe { CGEventSourceButtonState(kCGEventSourceStateCombinedSessionState, b) })
}

/// Claims the app-wide lock. With `wait_secs` > 0 it keeps trying while another copy is
/// still closing (the old version right after an update).
pub fn single_instance(wait_secs: u32) -> bool {
    use std::os::fd::AsRawFd;
    let dir = crate::config::data_dir();
    let _ = std::fs::create_dir_all(&dir);
    let Ok(file) = std::fs::OpenOptions::new().create(true).truncate(false).write(true).open(dir.join(".lock")) else { return true };
    for _ in 0..=wait_secs * 4 {
        if unsafe { flock(file.as_raw_fd(), LOCK_EX | LOCK_NB) } == 0 {
            // The lock lasts as long as the file stays open: until the app exits.
            std::mem::forget(file);
            return true;
        }
        if wait_secs > 0 {
            std::thread::sleep(std::time::Duration::from_millis(250));
        }
    }
    false
}
