use std::path::PathBuf;
use std::process::{Child, Command};
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::RECT;

use crate::win::{self, PetWindow, WinKind};

/// Link to the player-only page of a video, and whether the video is vertical (shorts, TikTok).
pub fn player_url(url: &str) -> (String, bool) {
    let url = url.trim();
    let after = |key: &str| url.find(key).map(|i| &url[i + key.len()..]);
    let id = |s: &str| s.split(['?', '&', '/', '#']).next().unwrap_or("").chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_').collect::<String>();
    if url.contains("youtube.com") || url.contains("youtu.be") {
        let (v, vertical) = if let Some(s) = after("/shorts/") {
            (id(s), true)
        } else if let Some(s) = after("youtu.be/") {
            (id(s), false)
        } else if let Some(s) = after("v=") {
            (id(s), false)
        } else if let Some(s) = after("/embed/") {
            (id(s), false)
        } else {
            (String::new(), false)
        };
        if !v.is_empty() {
            return (format!("https://www.youtube.com/embed/{v}?autoplay=1"), vertical);
        }
    }
    if url.contains("tiktok.com") {
        if let Some(s) = after("/video/") {
            let v = id(s);
            if !v.is_empty() {
                return (format!("https://www.tiktok.com/player/v1/{v}?autoplay=1"), true);
            }
        }
        return (url.to_string(), true);
    }
    (url.to_string(), false)
}

fn edge_path() -> Option<PathBuf> {
    ["ProgramFiles(x86)", "ProgramFiles", "LocalAppData"]
        .iter()
        .filter_map(std::env::var_os)
        .map(|d| PathBuf::from(d).join("Microsoft\\Edge\\Application\\msedge.exe"))
        .find(|p| p.exists())
}

/// A movie theater on the screen: curtains and a stage drawn by MPets around a borderless browser
/// window that plays the video. Closing either one ends the show.
pub struct Cinema {
    frame: PetWindow,
    player: Child,
    shown: Option<usize>,
    video: RECT,
    pos: (i32, i32),
    close: RECT,
    started: Instant,
}

impl Cinema {
    /// Opens the theater for `url` in the middle of the work area `area`. None when there is no
    /// Edge to play in (the link then opens in the default browser).
    pub fn open(url: &str, area: RECT, k: f32) -> Option<Cinema> {
        let (play, vertical) = player_url(url);
        let (aw, ah) = (area.right - area.left, area.bottom - area.top);
        let (side, top, bottom) = ((34.0 * k) as i32, (40.0 * k) as i32, (18.0 * k) as i32);
        let (vw, vh) = if vertical {
            let h = (ah as f32 * 0.62) as i32;
            (h * 9 / 16, h)
        } else {
            let w = ((aw as f32 * 0.45) as i32).min((ah as f32 * 0.6 * 16.0 / 9.0) as i32);
            (w, w * 9 / 16 + (32.0 * k) as i32)
        };
        let (fw, fh) = (vw + 2 * side, vh + top + bottom);
        let pos = (area.left + (aw - fw) / 2, area.top + ((ah - fh) / 3).max(0));
        let video = RECT { left: pos.0 + side, top: pos.1 + top, right: pos.0 + side + vw, bottom: pos.1 + top + vh };
        let profile = crate::config::data_dir().join("cinema");
        // A private player profile that never offers to translate the page.
        let prefs = profile.join("Default").join("Preferences");
        if !prefs.exists() {
            let _ = std::fs::create_dir_all(profile.join("Default"));
            let _ = std::fs::write(&prefs, r#"{"translate":{"enabled":false},"translate_blocked_languages":["en","vi","ru","fr","zh-CN","ja","ko"]}"#);
        }
        let player = Command::new(edge_path()?)
            .arg(format!("--app={play}"))
            .arg(format!("--user-data-dir={}", profile.display()))
            .arg(format!("--window-position={},{}", video.left, video.top))
            .arg(format!("--window-size={vw},{vh}"))
            .args(["--autoplay-policy=no-user-gesture-required", "--no-first-run", "--no-default-browser-check", "--disable-features=Translate,TranslateUI,msEdgeTranslate", "--disable-translate"])
            .spawn()
            .ok()?;
        let mut frame = PetWindow::create(WinKind::Pet);
        frame.resize(fw, fh);
        let cs = (22.0 * k) as i32;
        let close = RECT { left: fw - side - cs, top: (top - cs) / 2, right: fw - side, bottom: (top - cs) / 2 + cs };
        let mut c = Cinema { frame, player, shown: None, video, pos, close, started: Instant::now() };
        c.draw(side, top, bottom, k);
        c.frame.present(pos.0, pos.1);
        Some(c)
    }

    pub fn hwnd(&self) -> usize {
        self.frame.hwnd as usize
    }

    /// True when (x, y) on screen is on the close button.
    pub fn on_close(&self, x: f32, y: f32) -> bool {
        let (x, y) = (x as i32 - self.pos.0, y as i32 - self.pos.1);
        x >= self.close.left && x < self.close.right && y >= self.close.top && y < self.close.bottom
    }

    /// Puts the player into the frame once its window shows up; false when the show is over.
    pub fn tick(&mut self) -> bool {
        if !matches!(self.player.try_wait(), Ok(None)) {
            return false;
        }
        if self.shown.is_none() {
            if let Some(&h) = win::windows_of(self.player.id()).first() {
                let v = self.video;
                win::place_topmost(h, v.left, v.top, v.right - v.left, v.bottom - v.top);
                self.frame.keep_on_top();
                self.shown = Some(h);
            } else if self.started.elapsed() > Duration::from_secs(20) {
                return false;
            }
        } else if let Some(h) = self.shown {
            // The player window was closed by the user.
            if !win::windows_of(self.player.id()).contains(&h) {
                return false;
            }
        }
        true
    }

    fn draw(&mut self, side: i32, top: i32, bottom: i32, k: f32) {
        let (w, h) = (self.frame.w, self.frame.h);
        let close = self.close;
        let buf = self.frame.buffer();
        buf.fill(0);
        let mut put = |x: i32, y: i32, c: u32| {
            if x >= 0 && y >= 0 && x < w && y < h {
                buf[(y * w + x) as usize] = 0xFF00_0000 | c;
            }
        };
        let fold = (8.0 * k).max(4.0) as i32;
        // Side curtains with folds, gathered a little toward the bottom.
        for y in 0..h - bottom {
            for x in 0..side {
                let f = (x % fold) as f32 / fold as f32;
                let shade = (f * std::f32::consts::PI).sin();
                let r = 150.0 + 70.0 * shade;
                let c = (r as u32) << 16 | ((24.0 + 20.0 * shade) as u32) << 8 | (40.0 + 20.0 * shade) as u32;
                put(x, y, c);
                put(w - 1 - x, y, c);
            }
        }
        // Valance with a gold trim and scallops.
        for y in 0..top {
            for x in 0..w {
                put(x, y, 0x8E1A2C);
            }
        }
        let gold = 0xF2C14E;
        for x in 0..w {
            for t in 0..(3.0 * k) as i32 {
                put(x, t, gold);
                put(x, top - 1 - t - (4.0 * k) as i32, gold);
            }
        }
        let sc = (14.0 * k) as i32;
        for x in 0..w {
            let dx = (x % sc) as f32 - sc as f32 / 2.0;
            let depth = ((sc as f32 / 2.0).powi(2) - dx * dx).max(0.0).sqrt() * 0.6;
            for t in 0..depth as i32 {
                put(x, top - (4.0 * k) as i32 + t, 0x8E1A2C);
            }
        }
        // Stage.
        for y in h - bottom..h {
            for x in 0..w {
                let grain = if (x / (int(24.0 * k)) + y) % 7 == 0 { 0x6B4423 } else { 0x8B5A2B };
                put(x, y, if y < h - bottom + (3.0 * k) as i32 { 0xC08A4E } else { grain });
            }
        }
        // Close button.
        let (cx, cy, r) = ((close.left + close.right) as f32 / 2.0, (close.top + close.bottom) as f32 / 2.0, (close.right - close.left) as f32 / 2.0);
        for y in close.top..close.bottom {
            for x in close.left..close.right {
                let (dx, dy) = (x as f32 + 0.5 - cx, y as f32 + 0.5 - cy);
                let d = (dx * dx + dy * dy).sqrt();
                if d <= r {
                    let on_x = (dx - dy).abs() < 1.6 * k || (dx + dy).abs() < 1.6 * k;
                    put(x, y, if d > r - 1.5 * k { gold } else if on_x && d < r * 0.55 { 0x2B2233 } else { 0xFFF3E3 });
                }
            }
        }
        let font = win::font((17.0 * k) as i32, true);
        let label = "RẠP PHIM MPETS";
        let (tw, th) = win::measure_text(self.frame.dc(), font, label, 1000);
        let (tx, ty) = ((w - tw) / 2, (top - th) / 2 - (2.0 * k) as i32);
        win::draw_text(self.frame.dc(), font, label, RECT { left: tx, top: ty, right: tx + tw + 1, bottom: ty + th + 1 }, gold);
        win::delete_font(font);
        // GDI clears the alpha of the text pixels: everything on the valance is opaque.
        let buf = self.frame.buffer();
        for c in &mut buf[..(top * w) as usize] {
            *c |= 0xFF00_0000;
        }
    }
}

fn int(v: f32) -> i32 {
    (v as i32).max(1)
}

impl Drop for Cinema {
    fn drop(&mut self) {
        if let Some(h) = self.shown {
            win::close_window(h);
        }
        let _ = self.player.kill();
        let _ = self.player.wait();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Opens the theater on a plain page and saves a screenshot: `MPETS_PREVIEW=dir cargo test cinema_live -- --ignored`
    #[test]
    #[ignore]
    fn cinema_live() {
        let dir = std::env::var("MPETS_PREVIEW").expect("MPETS_PREVIEW");
        unsafe {
            windows_sys::Win32::UI::HiDpi::SetProcessDpiAwarenessContext(windows_sys::Win32::UI::HiDpi::DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        }
        let area = win::work_area();
        let mut c = Cinema::open("https://example.com", area, win::system_scale()).expect("edge");
        let t = Instant::now();
        while t.elapsed() < Duration::from_secs(8) {
            win::pump();
            assert!(c.tick());
            std::thread::sleep(Duration::from_millis(50));
        }
        assert!(c.shown.is_some(), "player window found");
        if let Some(px) = crate::mischief::capture(area) {
            let (w, h) = ((area.right - area.left) as u32, (area.bottom - area.top) as u32);
            let img = image::RgbaImage::from_fn(w, h, |x, y| {
                let c = px[(y * w + x) as usize];
                image::Rgba([(c >> 16) as u8, (c >> 8) as u8, c as u8, 255])
            });
            image::imageops::thumbnail(&img, w / 2, h / 2).save(format!("{dir}/cinema.png")).unwrap();
        }
    }

    #[test]
    fn links_become_player_pages() {
        assert_eq!(player_url("https://www.youtube.com/watch?v=dQw4w9WgXcQ&t=3"), ("https://www.youtube.com/embed/dQw4w9WgXcQ?autoplay=1".into(), false));
        assert_eq!(player_url("https://youtu.be/dQw4w9WgXcQ?si=x"), ("https://www.youtube.com/embed/dQw4w9WgXcQ?autoplay=1".into(), false));
        assert_eq!(player_url("https://youtube.com/shorts/abc_DEF-1"), ("https://www.youtube.com/embed/abc_DEF-1?autoplay=1".into(), true));
        assert_eq!(player_url("https://www.tiktok.com/@a/video/7312345678901234567?lang=vi"), ("https://www.tiktok.com/player/v1/7312345678901234567?autoplay=1".into(), true));
        assert_eq!(player_url("https://vimeo.com/123").1, false);
    }
}
