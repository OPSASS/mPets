use std::io::{Read, Write};
use std::net::{Ipv4Addr, Ipv6Addr, TcpListener, TcpStream};
use std::path::PathBuf;
use std::process::{Child, Command};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use crate::win::RECT;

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

/// Port of the page on this computer that holds the YouTube player. YouTube refuses an embed
/// opened on its own (error 153, no referrer), so the player sits in a page served from here.
fn player_port() -> Option<u16> {
    static PORT: OnceLock<Option<u16>> = OnceLock::new();
    *PORT.get_or_init(|| {
        let v4 = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).ok()?;
        let port = v4.local_addr().ok()?.port();
        let v6 = TcpListener::bind((Ipv6Addr::LOCALHOST, port)).ok();
        for l in std::iter::once(v4).chain(v6) {
            std::thread::spawn(move || {
                for s in l.incoming().flatten() {
                    serve_player(s, port);
                }
            });
        }
        Some(port)
    })
}

/// Answers `/yt/<video id>` with the player page.
fn serve_player(mut s: TcpStream, port: u16) {
    let _ = s.set_read_timeout(Some(Duration::from_secs(3)));
    let mut buf = [0u8; 2048];
    let n = s.read(&mut buf).unwrap_or(0);
    let req = String::from_utf8_lossy(&buf[..n]);
    let path = req.split_whitespace().nth(1).unwrap_or("");
    let id: String = path.strip_prefix("/yt/").unwrap_or("").chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_').take(20).collect();
    let (status, body) = if id.is_empty() { ("404 Not Found", String::new()) } else { ("200 OK", player_page(&id, port)) };
    let _ = write!(s, "HTTP/1.1 {status}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n{body}", body.len());
}

/// The YouTube player alone, its own buttons and links hidden under a cover that pauses and
/// plays the video on a click.
fn player_page(id: &str, port: u16) -> String {
    format!(
        r#"<!DOCTYPE html><html><head><meta charset="utf-8"><meta name="referrer" content="strict-origin-when-cross-origin"><title>MPets</title>
<style>html,body{{margin:0;height:100%;background:#000;overflow:hidden}}iframe{{position:absolute;inset:0;border:0;width:100%;height:100%}}#c{{position:absolute;inset:0;cursor:pointer}}</style></head>
<body><iframe id="p" src="https://www.youtube.com/embed/{id}?autoplay=1&playsinline=1&controls=0&disablekb=1&fs=0&rel=0&iv_load_policy=3&enablejsapi=1&origin=http://localhost:{port}" allow="autoplay; encrypted-media" referrerpolicy="strict-origin-when-cross-origin"></iframe><div id="c"></div>
<script>var on=true,p=document.getElementById('p');document.getElementById('c').onclick=function(){{on=!on;p.contentWindow.postMessage(JSON.stringify({{event:'command',func:on?'playVideo':'pauseVideo',args:[]}}),'*');}};</script></body></html>"#
    )
}

/// What the player window opens: YouTube through the page above, anything else as it is.
fn player_target(play: &str) -> String {
    match (play.strip_prefix("https://www.youtube.com/embed/"), player_port()) {
        (Some(rest), Some(port)) => format!("http://localhost:{port}/yt/{}", rest.split('?').next().unwrap_or("")),
        _ => play.to_string(),
    }
}

/// Height of the title bar the browser draws on an app window, in pixels (under the 40 px valance).
fn player_caption() -> i32 {
    let pt = if cfg!(windows) { 33.0 } else { 28.0 };
    (pt * win::system_scale()).round() as i32
}

/// The browser that plays the videos: Edge on Windows, a Chromium browser on macOS.
#[cfg(windows)]
fn edge_path() -> Option<PathBuf> {
    ["ProgramFiles(x86)", "ProgramFiles", "LocalAppData"]
        .iter()
        .filter_map(std::env::var_os)
        .map(|d| PathBuf::from(d).join("Microsoft\\Edge\\Application\\msedge.exe"))
        .find(|p| p.exists())
}

#[cfg(not(windows))]
fn edge_path() -> Option<PathBuf> {
    let home = std::env::var_os("HOME").map(|h| PathBuf::from(h).join("Applications"));
    let apps = [Some(PathBuf::from("/Applications")), home];
    let browsers = ["Google Chrome", "Microsoft Edge", "Brave Browser", "Chromium"];
    apps.iter().flatten().flat_map(|d| browsers.iter().map(move |b| d.join(format!("{b}.app/Contents/MacOS/{b}")))).find(|p| p.exists())
}

/// The picture size the theater starts with on a work area.
fn default_size(vertical: bool, area: RECT, k: f32) -> (i32, i32) {
    let (aw, ah) = (area.right - area.left, area.bottom - area.top);
    let (side, top, bottom) = ((34.0 * k) as i32, (40.0 * k) as i32, (18.0 * k) as i32);
    let (vw, vh) = if vertical {
        let h = ((ah as f32 * 0.62) as i32).min(ah - top - bottom);
        (h * 9 / 16, h)
    } else {
        let w = ((aw as f32 * 0.45) as i32).min((ah as f32 * 0.6 * 16.0 / 9.0) as i32).min(aw - 2 * side);
        (w, (w * 9 / 16).min(ah - top - bottom))
    };
    (vw.max((MIN_W * k) as i32), vh.max((MIN_H * k) as i32))
}

/// Where the player window starts, as browser arguments. On Windows it starts off the screen
/// until it is fitted into the frame. macOS keeps windows on the screen, so it starts right
/// over the picture, in points, which also serves when it may not be moved later.
fn start_place(video: RECT) -> [String; 2] {
    if cfg!(windows) {
        return [format!("--window-position={},{}", -32000, -32000), "--window-size=640,360".into()];
    }
    let s = win::system_scale();
    let pt = |v: i32| (v as f32 / s).round() as i32;
    let top = video.top - player_caption();
    [format!("--window-position={},{}", pt(video.left), pt(top)), format!("--window-size={},{}", pt(video.right - video.left), pt(video.bottom - top))]
}

/// Buttons on the theater's valance, right to left.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Btn {
    Close,
    Minimize,
}

/// What a click or drag on the theater means for the app.
pub enum Out {
    Nothing,
    Closed,
    /// The mini player is dragged; the app opens the trash bin under it.
    Drag(f32, f32),
    /// The mini player was let go here (into the trash bin = close).
    Drop(f32, f32),
}

/// The theater folded into a gramophone: the record spins, notes fly out of the horn and the
/// horn swells with each note. A click shows its buttons, holding and moving drags it.
struct Mini {
    win: PetWindow,
    pos: (i32, i32),
    t: f32,
    /// Grab offset and press point while the mouse is down.
    grab: Option<(f32, f32, f32, f32)>,
    drag: Option<(f32, f32)>,
    /// (x, y, age, phase) in k units.
    notes: Vec<(f32, f32, f32, f32)>,
    next_note: f32,
    /// Horn swell, 1 when a note leaves it.
    pulse: f32,
    /// Seconds the buttons stay shown.
    menu: f32,
}

/// Width of the band along the edges of the theater that resizes it.
const GRIP: f32 = 16.0;
/// Smallest picture the theater is resized to.
const MIN_W: f32 = 160.0;
const MIN_H: f32 = 90.0;

#[derive(Clone, Copy)]
enum Drag {
    Move { off: (f32, f32) },
    /// Press point, picture size and theater corner then, edges held (left, right, top, bottom).
    Resize { from: (f32, f32), size: (i32, i32), at: (i32, i32), edges: (bool, bool, bool, bool) },
}

const MINI_W: f32 = 128.0;
const MINI_H: f32 = 164.0;
/// Button centers: open the theater again, close.
const MINI_OPEN: (f32, f32) = (14.0, 14.0);
const MINI_CLOSE: (f32, f32) = (40.0, 14.0);
/// Horn mouth center, half axes, tilt.
const HORN: (f32, f32, f32, f32, f32) = (86.0, 46.0, 34.0, 27.0, -0.62);

/// A movie theater on the screen: curtains and a stage drawn by MPets around a borderless browser
/// window that plays the video. Each computer sizes, folds or closes its own theater.
pub struct Cinema {
    frame: PetWindow,
    player: Child,
    shown: Option<usize>,
    vertical: bool,
    area: RECT,
    k: f32,
    /// Picture size chosen by the user (None: the default for the screen).
    size: Option<(i32, i32)>,
    center: (i32, i32),
    /// Moving the theater (grab offset), or resizing it (press point, picture size then).
    drag: Option<Drag>,
    video: RECT,
    pos: (i32, i32),
    buttons: Vec<(Btn, RECT)>,
    started: Instant,
    mini: Option<Mini>,
    /// Seconds before the player window may be put back into the frame again.
    refit_t: f32,
    /// Browser windows open before the player started: an Edge already running on the player
    /// profile takes the link over and the started process quits, so the player is then the
    /// browser window that was not there before.
    before: Vec<usize>,
}

impl Cinema {
    /// Opens the theater for `url` in the middle of the work area `area`. None when there is no
    /// Edge to play in (the link then opens in the default browser).
    pub fn open(url: &str, area: RECT, k: f32) -> Option<Cinema> {
        let (play, vertical) = player_url(url);
        let profile = crate::config::data_dir().join("cinema");
        // A private player profile that never offers to translate the page.
        let prefs = profile.join("Default").join("Preferences");
        if !prefs.exists() {
            let _ = std::fs::create_dir_all(profile.join("Default"));
            let _ = std::fs::write(&prefs, r#"{"translate":{"enabled":false},"translate_blocked_languages":["en","vi","ru","fr","zh-CN","ja","ko"]}"#);
        }
        let (aw, ah) = (area.right - area.left, area.bottom - area.top);
        let center = (area.left + aw / 2, area.top + ah * 2 / 5);
        let (vw, vh) = default_size(vertical, area, k);
        let (side, top, bottom) = ((34.0 * k) as i32, (40.0 * k) as i32, (18.0 * k) as i32);
        let (x, y) = (center.0 - (vw + 2 * side) / 2 + side, center.1 - (vh + top + bottom) / 2 + top);
        let first = RECT { left: x, top: y, right: x + vw, bottom: y + vh };
        let before = win::browser_windows();
        let mut c = Cinema {
            frame: PetWindow::create(WinKind::Pet),
            player: Command::new(edge_path()?)
                .arg(format!("--app={}", player_target(&play)))
                .arg(format!("--user-data-dir={}", profile.display()))
                .args(start_place(first))
                .args(["--autoplay-policy=no-user-gesture-required", "--no-first-run", "--no-default-browser-check", "--disable-features=Translate,TranslateUI,msEdgeTranslate", "--disable-translate"])
                .spawn()
                .ok()?,
            shown: None,
            vertical,
            area,
            k,
            size: None,
            center,
            drag: None,
            video: RECT { left: 0, top: 0, right: 0, bottom: 0 },
            pos: (0, 0),
            buttons: Vec::new(),
            started: Instant::now(),
            mini: None,
            refit_t: 0.0,
            before,
        };
        win::set_resize_grip(c.frame.hwnd as usize, (GRIP * k) as i32);
        c.layout();
        Some(c)
    }

    /// Sizes the theater for the current scale around its center, redraws it and moves the player.
    fn layout(&mut self) {
        let k = self.k;
        let (side, top, bottom) = ((34.0 * k) as i32, (40.0 * k) as i32, (18.0 * k) as i32);
        let (vw, vh) = self.size.unwrap_or_else(|| default_size(self.vertical, self.area, k));
        let (vw, vh) = (vw.max((MIN_W * k) as i32), vh.max((MIN_H * k) as i32));
        self.size = Some((vw, vh));
        let (fw, fh) = (vw + 2 * side, vh + top + bottom);
        self.frame.resize(fw, fh);
        self.place();
        let cs = (22.0 * k) as i32;
        let gap = (6.0 * k) as i32;
        self.buttons = [Btn::Close, Btn::Minimize]
            .iter()
            .enumerate()
            .map(|(i, b)| {
                let right = fw - side - i as i32 * (cs + gap);
                (*b, RECT { left: right - cs, top: (top - cs) / 2, right, bottom: (top - cs) / 2 + cs })
            })
            .collect();
        self.draw(side, top, bottom);
        self.draw_grip();
        if self.mini.is_none() {
            self.frame.present(self.pos.0, self.pos.1);
            self.frame.keep_on_top();
            self.fit_player();
        }
    }

    /// Three short diagonal lines in the bottom-right corner: drag here to resize.
    fn draw_grip(&mut self) {
        let k = self.k;
        let (w, h) = (self.frame.w, self.frame.h);
        let buf = self.frame.buffer();
        let th = (1.5 * k).max(1.0);
        for i in 1..=3 {
            let d = i as f32 * 4.5 * k;
            for y in (h as f32 - d - 2.0 * k) as i32..h {
                for x in (w as f32 - d - 2.0 * k) as i32..w {
                    let (fx, fy) = ((w - 1 - x) as f32, (h - 1 - y) as f32);
                    if (fx + fy - d).abs() < th && x >= 0 && y >= 0 {
                        buf[(y * w + x) as usize] = 0xFFF2_C14E;
                    }
                }
            }
        }
    }

    /// Puts the theater around its center (the picture inside), without drawing it again.
    fn place(&mut self) {
        let k = self.k;
        let (side, top) = ((34.0 * k) as i32, (40.0 * k) as i32);
        let (fw, fh) = (self.frame.w, self.frame.h);
        let (x, y) = (self.center.0 - fw / 2, self.center.1 - fh / 2);
        self.pos = (x, y);
        let (vw, vh) = self.size.unwrap_or((fw - 2 * side, fh - top));
        self.video = RECT { left: x + side, top: y + top, right: x + side + vw, bottom: y + top + vh };
    }

    /// Puts the player window over the picture, its own title bar cut off.
    fn fit_player(&self) {
        if let Some(h) = self.shown {
            let v = self.video;
            win::place_topmost_cut(h, v.left, v.top, v.right - v.left, v.bottom - v.top, player_caption());
            // The valance stays in front and hides the player's title bar.
            self.frame.keep_on_top();
        }
    }

    /// Screen x of the middle of the picture, None while the theater is folded away.
    pub fn screen_x(&self) -> Option<f32> {
        self.mini.is_none().then_some((self.video.left + self.video.right) as f32 / 2.0)
    }

    pub fn owns(&self, hwnd: usize) -> bool {
        hwnd == self.frame.hwnd as usize || self.mini.as_ref().is_some_and(|m| m.win.hwnd as usize == hwnd)
    }

    pub fn dragging(&self) -> bool {
        self.mini.as_ref().is_some_and(|m| m.drag.is_some())
    }

    /// The mini player needs smooth frames.
    pub fn animating(&self) -> bool {
        self.mini.is_some()
    }

    /// Mouse on the theater or the mini player.
    pub fn event(&mut self, kind: crate::win::EvKind, c: (f32, f32)) -> Out {
        use crate::win::EvKind;
        if let Some(m) = &mut self.mini {
            let (x, y) = (c.0 - m.pos.0 as f32, c.1 - m.pos.1 as f32);
            let k = self.k;
            let on = |b: (f32, f32)| m.menu > 0.0 && (x - b.0 * k).powi(2) + (y - b.1 * k).powi(2) < (11.0 * k).powi(2);
            match kind {
                EvKind::LDown => m.grab = Some((x, y, c.0, c.1)),
                EvKind::Move => {
                    if let Some((ox, oy, sx, sy)) = m.grab {
                        if m.drag.is_none() && (c.0 - sx).hypot(c.1 - sy) > 4.0 * k {
                            m.drag = Some((ox, oy));
                        }
                    }
                    if let Some((ox, oy)) = m.drag {
                        m.pos = ((c.0 - ox) as i32, (c.1 - oy) as i32);
                        m.win.move_to(m.pos.0, m.pos.1);
                        return Out::Drag(c.0, c.1);
                    }
                }
                EvKind::LUp | EvKind::CaptureLost => {
                    m.grab = None;
                    if m.drag.take().is_some() {
                        return Out::Drop(c.0, c.1);
                    }
                    if kind == EvKind::LUp {
                        if on(MINI_CLOSE) {
                            return Out::Closed;
                        }
                        if on(MINI_OPEN) {
                            self.restore();
                            return Out::Nothing;
                        }
                        // A plain click shows or hides the buttons.
                        m.menu = if m.menu > 0.0 { 0.0 } else { 5.0 };
                        self.draw_mini();
                    }
                }
                _ => {}
            }
            return Out::Nothing;
        }
        let (x, y) = (c.0 as i32 - self.pos.0, c.1 as i32 - self.pos.1);
        let hit = self.buttons.iter().find(|(_, r)| x >= r.left && x < r.right && y >= r.top && y < r.bottom).map(|b| b.0);
        let k = self.k;
        match kind {
            EvKind::LDown if hit.is_none() => {
                let edges = win::resize_zone(x, y, self.frame.w, self.frame.h, (GRIP * k) as i32);
                let size = self.size.unwrap_or((0, 0));
                self.drag = Some(if edges.0 || edges.1 || edges.2 || edges.3 {
                    Drag::Resize { from: c, size, at: self.pos, edges }
                } else {
                    Drag::Move { off: (c.0 - self.center.0 as f32, c.1 - self.center.1 as f32) }
                });
            }
            EvKind::Move => match self.drag {
                Some(Drag::Move { off }) => {
                    self.center = ((c.0 - off.0) as i32, (c.1 - off.1) as i32);
                    self.place();
                    self.frame.move_to(self.pos.0, self.pos.1);
                    self.fit_player();
                }
                Some(Drag::Resize { from, size, at, edges: (l, r, t, b) }) => {
                    // The edges held follow the mouse, the others stay put.
                    let (dx, dy) = ((c.0 - from.0) as i32, (c.1 - from.1) as i32);
                    let (min_w, min_h) = ((MIN_W * k) as i32, (MIN_H * k) as i32);
                    let w = (size.0 + if r { dx } else if l { -dx } else { 0 }).max(min_w);
                    let h = (size.1 + if b { dy } else if t { -dy } else { 0 }).max(min_h);
                    let left = if l { at.0 + size.0 - w } else { at.0 };
                    let top = if t { at.1 + size.1 - h } else { at.1 };
                    self.size = Some((w, h));
                    self.layout_at(left, top);
                }
                None => {}
            },
            EvKind::LUp | EvKind::CaptureLost => {
                if self.drag.take().is_some() || kind != EvKind::LUp {
                    return Out::Nothing;
                }
                match hit {
                    Some(Btn::Close) => return Out::Closed,
                    Some(Btn::Minimize) => self.minimize(),
                    _ => {}
                }
            }
            _ => {}
        }
        Out::Nothing
    }

    /// Sizes the theater again with its top-left corner at (`left`, `top`).
    fn layout_at(&mut self, left: i32, top: i32) {
        let k = self.k;
        let (side, valance, bottom) = ((34.0 * k) as i32, (40.0 * k) as i32, (18.0 * k) as i32);
        let (vw, vh) = self.size.unwrap_or((0, 0));
        let (vw, vh) = (vw.max((MIN_W * k) as i32), vh.max((MIN_H * k) as i32));
        let (fw, fh) = (vw + 2 * side, vh + valance + bottom);
        self.center = (left + fw / 2, top + fh / 2);
        self.layout();
    }

    /// Folds the theater into the record player; the sound keeps playing.
    fn minimize(&mut self) {
        let k = self.k;
        let mut win = PetWindow::create(WinKind::Pet);
        win.resize((MINI_W * k) as i32, (MINI_H * k) as i32);
        let pos = (self.area.right - (MINI_W * k + 24.0 * k) as i32, self.area.bottom - (MINI_H * k + 90.0 * k) as i32);
        self.mini = Some(Mini { win, pos, t: 0.0, grab: None, drag: None, notes: Vec::new(), next_note: 0.3, pulse: 0.0, menu: 0.0 });
        self.frame.set_visible(false);
        if let Some(h) = self.shown {
            win::show_window(h, false);
        }
        self.draw_mini();
    }

    fn restore(&mut self) {
        self.mini = None;
        self.frame.set_visible(true);
        if let Some(h) = self.shown {
            win::show_window(h, true);
        }
        self.layout();
    }

    /// The player window when another Edge process took the link: a browser window that came up
    /// after the start titled like the player page, or with `any`, the first new one.
    fn handed_over(&self, any: bool) -> Option<usize> {
        let fresh: Vec<usize> = win::browser_windows().into_iter().filter(|h| !self.before.contains(h)).collect();
        fresh.iter().copied().find(|&h| win::window_title(h) == "MPets").or_else(|| fresh.first().copied().filter(|_| any))
    }

    /// Puts the player into the frame once its window shows up, animates the mini player;
    /// false when the show is over.
    pub fn tick(&mut self, dt: f32) -> bool {
        self.refit_t -= dt;
        let running = matches!(self.player.try_wait(), Ok(None));
        match self.shown {
            None => {
                let own = if running { win::windows_of(self.player.id()).first().copied() } else { None };
                if let Some(h) = own.or_else(|| self.handed_over(!running)) {
                    self.shown = Some(h);
                    if self.mini.is_some() {
                        win::show_window(h, false);
                    } else {
                        self.fit_player();
                        self.frame.keep_on_top();
                    }
                } else if self.started.elapsed() > Duration::from_secs(20) {
                    return false;
                }
            }
            Some(h) => {
                if self.mini.is_none() {
                    // Edge puts its window back where it likes when shown again: back into the frame.
                    let (v, cut) = (self.video, player_caption());
                    let r = win::visible_rect(h);
                    // A pixel off is rounding between points and pixels on macOS, not a move.
                    let off = [r.left - v.left, r.top - (v.top - cut), r.right - v.right, r.bottom - v.bottom];
                    if off.iter().any(|d| d.abs() > 1) {
                        if self.refit_t <= 0.0 {
                            self.refit_t = 0.25;
                            self.fit_player();
                        }
                    } else if win::is_above(h, self.frame.hwnd as usize) {
                        // The player came forward (a click on it, shown again): the valance goes
                        // back on top to hide its title bar.
                        self.frame.keep_on_top();
                    }
                }
                // The player window was closed by the user.
                if !win::window_alive(h) {
                    return false;
                }
            }
        }
        if let Some(m) = &mut self.mini {
            m.t += dt;
            m.menu = (m.menu - dt).max(0.0);
            m.pulse = (m.pulse - dt * 2.5).max(0.0);
            m.next_note -= dt;
            if m.next_note <= 0.0 {
                // Uneven beat so it feels like a tune.
                m.next_note = [0.45, 0.3, 0.6, 0.35][(m.t * 3.0) as usize % 4];
                m.pulse = 1.0;
                let throat = horn_point(0.55, 0.0);
                m.notes.push((throat.0, throat.1, 0.0, m.t * 1.7));
            }
            for n in &mut m.notes {
                n.2 += dt;
                // Out through the horn mouth, then drifting up.
                let (dx, dy) = (HORN.4.cos(), HORN.4.sin());
                let out = (1.0 - n.2 * 1.5).max(0.0);
                n.0 += (dx * 46.0 * out + 10.0) * dt + (n.2 * 5.0 + n.3).sin() * 14.0 * dt;
                n.1 += (dy * 46.0 * out - 26.0 * (1.0 - out)) * dt;
            }
            m.notes.retain(|n| n.2 < 2.6);
            self.draw_mini();
        }
        true
    }

    fn draw_mini(&mut self) {
        let k = self.k;
        let Some(m) = &mut self.mini else { return };
        let (w, h) = (m.win.w, m.win.h);
        let buf = m.win.buffer();
        buf.fill(0);
        let mut px = |x: f32, y: f32, c: u32, a: f32| {
            let (x, y) = (x as i32, y as i32);
            if x >= 0 && y >= 0 && x < w && y < h && a > 0.0 {
                let a = a.min(1.0);
                let d = &mut buf[(y * w + x) as usize];
                let mix = |s: u32| ((((c >> s) & 0xFF) as f32 * a) + ((*d >> s) & 0xFF) as f32 * (1.0 - a)) as u32;
                let da = ((*d >> 24) as f32 * (1.0 - a) + 255.0 * a) as u32;
                *d = da << 24 | mix(16) << 16 | mix(8) << 8 | mix(0);
            }
        };
        // Filled ellipse (center, half axes, tilt) in k units, antialiased at the edge.
        let oval = |px: &mut dyn FnMut(f32, f32, u32, f32), cx: f32, cy: f32, a: f32, b: f32, tilt: f32, c: u32, al: f32| {
            let (cx, cy, a, b) = (cx * k, cy * k, a * k, b * k);
            let r = a.max(b) + 1.0;
            let (cs, sn) = (tilt.cos(), tilt.sin());
            for y in (cy - r) as i32..=(cy + r) as i32 {
                for x in (cx - r) as i32..=(cx + r) as i32 {
                    let (dx, dy) = (x as f32 + 0.5 - cx, y as f32 + 0.5 - cy);
                    let (u, v) = (dx * cs + dy * sn, -dx * sn + dy * cs);
                    let q = ((u / a).powi(2) + (v / b).powi(2)).sqrt();
                    let cov = ((1.0 - q) * a.min(b) + 0.5).clamp(0.0, 1.0);
                    if cov > 0.0 {
                        px(x as f32, y as f32, c, cov * al);
                    }
                }
            }
        };
        // Convex quad in k units.
        let quad = |px: &mut dyn FnMut(f32, f32, u32, f32), p: [(f32, f32); 4], c: u32| {
            let p = p.map(|(x, y)| (x * k, y * k));
            let (x0, x1) = (p.iter().map(|q| q.0).fold(f32::MAX, f32::min), p.iter().map(|q| q.0).fold(f32::MIN, f32::max));
            let (y0, y1) = (p.iter().map(|q| q.1).fold(f32::MAX, f32::min), p.iter().map(|q| q.1).fold(f32::MIN, f32::max));
            for y in y0 as i32..=y1 as i32 {
                for x in x0 as i32..=x1 as i32 {
                    let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
                    let side = |i: usize| {
                        let (a, b) = (p[i], p[(i + 1) % 4]);
                        (b.0 - a.0) * (fy - a.1) - (b.1 - a.1) * (fx - a.0)
                    };
                    let inside = (0..4).all(|i| side(i) >= 0.0) || (0..4).all(|i| side(i) <= 0.0);
                    if inside {
                        px(fx, fy, c, 1.0);
                    }
                }
            }
        };
        let swell = 1.0 + 0.09 * m.pulse * m.pulse;
        // Cabinet: base, front, top.
        quad(&mut px, [(6.0, 146.0), (122.0, 146.0), (118.0, 154.0), (10.0, 154.0)], 0xFF6E_3311);
        for fx in [16.0, 104.0] {
            quad(&mut px, [(fx, 154.0), (fx + 9.0, 154.0), (fx + 9.0, 160.0), (fx, 160.0)], 0xFF4A_220B);
        }
        quad(&mut px, [(10.0, 146.0), (118.0, 146.0), (116.0, 120.0), (12.0, 120.0)], 0xFFC0_6A2A);
        quad(&mut px, [(18.0, 138.0), (110.0, 138.0), (110.0, 126.0), (18.0, 126.0)], 0xFF9A_4E1C);
        quad(&mut px, [(20.0, 136.0), (108.0, 136.0), (108.0, 128.0), (20.0, 128.0)], 0xFFB0_5C22);
        // Little spirals on the front panel.
        for i in 0..5 {
            let cx = 30.0 + i as f32 * 17.0;
            for j in 0..28 {
                let a = j as f32 * 0.45;
                let r = 1.0 + j as f32 * 0.13;
                px((cx + a.cos() * r) * k, (132.0 + a.sin() * r * 0.8) * k, 0xFF6E_3311, 1.0);
            }
        }
        quad(&mut px, [(8.0, 120.0), (120.0, 120.0), (112.0, 108.0), (16.0, 108.0)], 0xFFD7_7A34);
        quad(&mut px, [(8.0, 122.0), (120.0, 122.0), (120.0, 120.0), (8.0, 120.0)], 0xFF8A_4317);
        // Crank on the right side, turning.
        let crank = m.t * 3.0;
        let (hx, hy) = (124.0, 128.0 + crank.sin() * 5.0);
        for i in 0..=10 {
            let t = i as f32 / 10.0;
            oval(&mut px, 117.0 + (hx - 117.0) * t, 128.0 + (hy - 128.0) * t, 1.3, 1.3, 0.0, 0xFF3A_3540, 1.0);
        }
        oval(&mut px, hx, hy + 2.0, 2.2, 3.2, 0.0, 0xFFF4_B42A, 1.0);
        // Spinning record in perspective.
        let (rx, ry) = (62.0, 108.0);
        oval(&mut px, rx, ry + 1.5, 42.0, 11.0, 0.0, 0xFF00_0000, 0.25);
        oval(&mut px, rx, ry, 41.0, 10.5, 0.0, 0xFF1B_1820, 1.0);
        for g in [34.0, 27.0, 20.0] {
            for i in 0..200 {
                let a = i as f32 / 200.0 * std::f32::consts::TAU;
                px((rx + a.cos() * g) * k, (ry + a.sin() * g * 0.256) * k, 0xFF3A_3540, 0.9);
            }
        }
        let spin = m.t * 3.5;
        for side in [0.0, std::f32::consts::PI] {
            for i in 0..24 {
                let a = spin + side + i as f32 * 0.02;
                for g in [24.0, 31.0, 37.0] {
                    px((rx + a.cos() * g) * k, (ry + a.sin() * g * 0.256) * k, 0xFFB8_B0C4, 0.8);
                }
            }
        }
        oval(&mut px, rx, ry, 10.0, 2.8, 0.0, 0xFFE0_452E, 1.0);
        oval(&mut px, rx + spin.cos() * 6.0, ry + spin.sin() * 1.5, 1.4, 0.8, 0.0, 0xFFFF_F3E3, 1.0);
        oval(&mut px, rx, ry, 1.4, 0.7, 0.0, 0xFF1B_1820, 1.0);
        // Neck from the sound box on the record up to the horn, growing wider.
        let throat = horn_point(0.55, 0.0);
        let (p0, p1) = ((34.0, 104.0), (22.0, 66.0));
        for i in 0..=80 {
            let t = i as f32 / 80.0;
            let x = (1.0 - t).powi(2) * p0.0 + 2.0 * (1.0 - t) * t * p1.0 + t * t * throat.0;
            let y = (1.0 - t).powi(2) * p0.1 + 2.0 * (1.0 - t) * t * p1.1 + t * t * throat.1;
            let r = (3.0 + t * 9.0) * if t > 0.6 { swell } else { 1.0 };
            oval(&mut px, x, y, r + 1.4, r + 1.4, 0.0, 0xFFC9_661A, 1.0);
        }
        for i in 0..=80 {
            let t = i as f32 / 80.0;
            let x = (1.0 - t).powi(2) * p0.0 + 2.0 * (1.0 - t) * t * p1.0 + t * t * throat.0;
            let y = (1.0 - t).powi(2) * p0.1 + 2.0 * (1.0 - t) * t * p1.1 + t * t * throat.1;
            let r = (3.0 + t * 9.0) * if t > 0.6 { swell } else { 1.0 };
            oval(&mut px, x - 0.6, y - 0.6, r, r, 0.0, 0xFFF4_B42A, 1.0);
        }
        // Sound box on the record.
        oval(&mut px, 34.0, 104.0, 5.5, 5.5, 0.0, 0xFFC9_661A, 1.0);
        oval(&mut px, 34.0, 104.0, 3.8, 3.8, 0.0, 0xFFFF_E08A, 1.0);
        // Horn mouth, swelling with each note.
        let (hx, hy, ha, hb, tilt) = HORN;
        oval(&mut px, hx + 1.0, hy + 2.5, ha * swell, hb * swell, tilt, 0xFF00_0000, 0.18);
        oval(&mut px, hx, hy, ha * swell, hb * swell, tilt, 0xFFD9_661E, 1.0);
        oval(&mut px, hx, hy, (ha - 4.5) * swell, (hb - 4.5) * swell, tilt, 0xFFFD_B82C, 1.0);
        let inner = horn_point(0.32, 0.0);
        oval(&mut px, inner.0, inner.1, 11.0 * swell, 8.5 * swell, tilt, 0xFFE5_7A24, 1.0);
        for i in 0..8 {
            let a = i as f32 / 8.0 * std::f32::consts::TAU + 0.3;
            for j in 0..30 {
                let f = 0.45 + j as f32 / 30.0 * 0.4;
                let (x, y) = horn_point_at(a, f * swell, inner);
                px(x * k, y * k, 0xFFFF_DA7A, 0.9);
            }
        }
        oval(&mut px, hx - 14.0, hy - 13.0, 5.0, 2.2, tilt, 0xFFFF_F1C2, 0.8);
        // Notes flying out of the horn.
        for &(nx, ny, age, phase) in &m.notes {
            let a = (age * 4.0).min(1.0) * (1.0 - (age - 1.8).max(0.0) / 0.8);
            let c = [0xFF8E_6BD9u32, 0xFF5A_A9E6, 0xFFFF_4D6D, 0xFF3F_9E52][(phase * 3.0) as usize % 4];
            let s = 0.8 + 0.4 * (age * 2.0).min(1.0);
            let double = (phase * 7.0) as i32 % 2 == 0;
            oval(&mut px, nx, ny, 3.2 * s, 2.5 * s, -0.4, c, a);
            for i in 0..(10.0 * s * k) as i32 {
                for t in 0..(1.4 * k).max(1.0) as i32 {
                    px((nx + 2.6 * s) * k + t as f32, ny * k - i as f32, c, a);
                    if double {
                        px((nx + 2.6 * s + 7.0) * k + t as f32, (ny - 2.0) * k - i as f32, c, a);
                    }
                }
            }
            if double {
                oval(&mut px, nx + 7.0, ny - 2.0, 3.2 * s, 2.5 * s, -0.4, c, a);
                for i in 0..(7.0 * k) as i32 {
                    for t in 0..(2.0 * k) as i32 {
                        px((nx + 2.6 * s) * k + i as f32, (ny - 10.0 * s) * k - i as f32 * 2.0 / 7.0 + t as f32, c, a);
                    }
                }
            } else {
                for i in 0..(5.0 * k) as i32 {
                    px((nx + 3.5 * s) * k + i as f32 * 0.6, (ny - 10.0 * s) * k + i as f32, c, a);
                }
            }
        }
        // Buttons, only after a click: open the theater again, close.
        if m.menu > 0.0 {
            let al = (m.menu * 3.0).min(1.0);
            for ((bx, by), close) in [(MINI_OPEN, false), (MINI_CLOSE, true)] {
                oval(&mut px, bx, by + 1.5, 10.5, 10.5, 0.0, 0xFF00_0000, 0.25 * al);
                oval(&mut px, bx, by, 10.5, 10.5, 0.0, 0xFFFF_FFFF, al);
                oval(&mut px, bx, by, 8.3, 8.3, 0.0, if close { 0xFFFF_4D6D } else { 0xFF3F_9E52 }, al);
                let (x, y, s) = (bx * k, by * k, 4.0 * k);
                for i in 0..=(2.0 * s) as i32 {
                    let t = i as f32 - s;
                    for th in 0..(1.6 * k).max(1.0) as i32 {
                        let o = th as f32;
                        if close {
                            px(x + t, y + t + o, 0xFFFF_FFFF, al);
                            px(x + t, y - t + o, 0xFFFF_FFFF, al);
                        } else {
                            px(x + t, y - s + o, 0xFFFF_FFFF, al);
                            px(x + t, y + s - o, 0xFFFF_FFFF, al);
                            px(x - s + o, y + t, 0xFFFF_FFFF, al);
                            px(x + s - o, y + t, 0xFFFF_FFFF, al);
                        }
                    }
                }
            }
        }
        let pos = m.pos;
        m.win.present(pos.0, pos.1);
    }

    fn draw(&mut self, side: i32, top: i32, bottom: i32) {
        let k = self.k;
        let (w, h) = (self.frame.w, self.frame.h);
        let buttons = self.buttons.clone();
        let buf = self.frame.buffer();
        buf.fill(0);
        let mut put = |x: i32, y: i32, c: u32| {
            if x >= 0 && y >= 0 && x < w && y < h {
                buf[(y * w + x) as usize] = 0xFF00_0000 | c;
            }
        };
        let fold = (8.0 * k).max(4.0) as i32;
        // Side curtains with folds.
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
        let plank = ((24.0 * k) as i32).max(1);
        for y in h - bottom..h {
            for x in 0..w {
                let grain = if (x / plank + y) % 7 == 0 { 0x6B4423 } else { 0x8B5A2B };
                put(x, y, if y < h - bottom + (3.0 * k) as i32 { 0xC08A4E } else { grain });
            }
        }
        // Buttons: smaller, bigger, fold into the record player, close.
        for (b, r) in &buttons {
            let (cx, cy, rad) = ((r.left + r.right) as f32 / 2.0, (r.top + r.bottom) as f32 / 2.0, (r.right - r.left) as f32 / 2.0);
            let th = 1.6 * k;
            for y in r.top..r.bottom {
                for x in r.left..r.right {
                    let (dx, dy) = (x as f32 + 0.5 - cx, y as f32 + 0.5 - cy);
                    let d = (dx * dx + dy * dy).sqrt();
                    if d > rad {
                        continue;
                    }
                    let inner = d < rad * 0.55;
                    let ink = match b {
                        Btn::Close => inner && ((dx - dy).abs() < th || (dx + dy).abs() < th),
                        Btn::Minimize => inner && (dy - rad * 0.3).abs() < th * 0.7 && dx.abs() < rad * 0.45,
                    };
                    put(x, y, if d > rad - 1.5 * k { gold } else if ink { 0x2B2233 } else { 0xFFF3E3 });
                }
            }
        }
        let font = win::font((17.0 * k) as i32, true);
        let label = "RẠP PHIM MPETS";
        let (tw, th) = win::measure_text(self.frame.dc(), font, label, 1000);
        let (tx, ty) = (side + (2.0 * k) as i32, (top - th) / 2 - (2.0 * k) as i32);
        if tx + tw < buttons.last().map_or(w, |b| b.1.left) {
            win::draw_text(self.frame.dc(), font, label, RECT { left: tx, top: ty, right: tx + tw + 1, bottom: ty + th + 1 }, gold);
        }
        win::delete_font(font);
        // GDI clears the alpha of the text pixels: everything on the valance is opaque.
        let buf = self.frame.buffer();
        for c in &mut buf[..(top * w) as usize] {
            *c |= 0xFF00_0000;
        }
    }
}

impl Drop for Cinema {
    fn drop(&mut self) {
        win::set_resize_grip(self.frame.hwnd as usize, 0);
        if let Some(h) = self.shown {
            win::close_window(h);
        }
        let _ = self.player.kill();
        let _ = self.player.wait();
    }
}

/// A note that someone in the room wants to show a video, with a tick to watch and a cross to skip.
pub struct Invite {
    win: PetWindow,
    pub url: String,
    pos: (i32, i32),
    k: f32,
    pub until: f64,
}

#[allow(clippy::too_many_arguments)]
impl Invite {
    pub fn new(who: &str, url: &str, change: bool, trusted: bool, near: (f32, f32), area: RECT, k: f32, until: f64) -> Invite {
        let line1 = format!("{who} muốn {} video", if change { "đổi sang" } else { "mở" });
        let host = url.split("://").nth(1).unwrap_or(url).split('/').next().unwrap_or("").to_string();
        let site = if trusted { host } else { format!("Link lạ, cẩn thận: {host}") };
        let mut inv = Invite::card(&line1, &site, if trusted { 0x6B6377 } else { 0xD0304A }, near, area, k, until);
        inv.url = url.to_string();
        inv
    }

    /// A note with two lines of text (the second in `color2`), a tick and a cross, above `near`.
    pub fn card(line1: &str, site: &str, color2: u32, near: (f32, f32), area: RECT, k: f32, until: f64) -> Invite {
        let font = win::font((13.0 * k) as i32, true);
        let small = win::font((11.0 * k) as i32, false);
        let mut win = PetWindow::create(WinKind::Pet);
        win.resize(4, 4);
        let (w1, h1) = win::measure_text(win.dc(), font, line1, 2000);
        let (w2, h2) = win::measure_text(win.dc(), small, site, 2000);
        let pad = (10.0 * k) as i32;
        let btn = (24.0 * k) as i32;
        let (w, h) = (w1.max(w2) + 3 * pad + 2 * btn + pad / 2, (h1 + h2 + 2 * pad).max(btn + 2 * pad));
        win.resize(w, h);
        let r = 10.0 * k;
        {
            let buf = win.buffer();
            for y in 0..h {
                for x in 0..w {
                    let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
                    let qx = (fx - w as f32 / 2.0).abs() - (w as f32 / 2.0 - r);
                    let qy = (fy - h as f32 / 2.0).abs() - (h as f32 / 2.0 - r);
                    let d = qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - r;
                    if d < -2.0 * k {
                        buf[(y * w + x) as usize] = 0xFFFF_FFFF;
                    } else if d < 0.0 {
                        buf[(y * w + x) as usize] = 0xFF2B_2233;
                    }
                }
            }
            for (i, color) in [(0, 0xFF3F_9E52u32), (1, 0xFFFF_4D6D)] {
                let cx = (w - pad - btn / 2 - i * (btn + pad / 2)) as f32;
                let cy = h as f32 / 2.0;
                let rad = btn as f32 / 2.0;
                for y in 0..h {
                    for x in 0..w {
                        let (dx, dy) = (x as f32 + 0.5 - cx, y as f32 + 0.5 - cy);
                        let d = (dx * dx + dy * dy).sqrt();
                        if d <= rad {
                            let th = 1.8 * k;
                            let ink = if i == 1 {
                                d < rad * 0.55 && ((dx - dy).abs() < th || (dx + dy).abs() < th)
                            } else {
                                // Tick: short stroke down-right, long stroke up-right.
                                let s = rad * 0.5;
                                let on_a = dx > -s && dx < -s * 0.2 && (dy - (dx + s) - 0.0).abs() < th;
                                let on_b = dx >= -s * 0.25 && dx < s && (dy - (s * 0.75 - (dx + s * 0.25) * 1.2)).abs() < th;
                                on_a || on_b
                            };
                            buf[(y * w + x) as usize] = if ink { 0xFFFF_FFFF } else { color };
                        }
                    }
                }
            }
        }
        win::draw_text(win.dc(), font, line1, RECT { left: pad, top: pad, right: pad + w1 + 1, bottom: pad + h1 + 1 }, 0x2B2233);
        win::draw_text(win.dc(), small, site, RECT { left: pad, top: pad + h1, right: pad + w2 + 1, bottom: pad + h1 + h2 + 1 }, color2);
        for c in win.buffer().iter_mut() {
            if *c != 0 {
                *c |= 0xFF00_0000;
            }
        }
        win::delete_font(font);
        win::delete_font(small);
        let x = (near.0 as i32 - w / 2).clamp(area.left, area.right - w);
        let y = (near.1 as i32 - h - (10.0 * k) as i32).clamp(area.top, area.bottom - h);
        win.present(x, y);
        win.keep_on_top();
        Invite { win, url: String::new(), pos: (x, y), k, until }
    }

    pub fn hwnd(&self) -> usize {
        self.win.hwnd as usize
    }

    /// Some(true) for the tick, Some(false) for the cross.
    pub fn click(&self, c: (f32, f32)) -> Option<bool> {
        let k = self.k;
        let (pad, btn) = ((10.0 * k) as i32, (24.0 * k) as i32);
        let (x, y) = (c.0 - self.pos.0 as f32, c.1 - self.pos.1 as f32);
        [(0, true), (1, false)].iter().find_map(|&(i, yes)| {
            let cx = (self.win.w - pad - btn / 2 - i * (btn + pad / 2)) as f32;
            let cy = self.win.h as f32 / 2.0;
            ((x - cx).powi(2) + (y - cy).powi(2) < (btn as f32 / 2.0).powi(2)).then_some(yes)
        })
    }
}

/// A point of the horn mouth along its axis: `f` from the throat (0) to the rim (1) side,
/// `side` across it, in k units.
fn horn_point(f: f32, side: f32) -> (f32, f32) {
    let (hx, hy, ha, hb, tilt) = HORN;
    let u = -ha + f * ha;
    let v = side * hb;
    (hx + u * tilt.cos() - v * tilt.sin(), hy + u * tilt.sin() + v * tilt.cos())
}

/// A point on a ray from `from` toward the horn rim at angle `a` (in the horn's frame).
fn horn_point_at(a: f32, f: f32, from: (f32, f32)) -> (f32, f32) {
    let (hx, hy, ha, hb, tilt) = HORN;
    let (u, v) = (a.cos() * ha, a.sin() * hb);
    let rim = (hx + u * tilt.cos() - v * tilt.sin(), hy + u * tilt.sin() + v * tilt.cos());
    (from.0 + (rim.0 - from.0) * f, from.1 + (rim.1 - from.1) * f)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Opens the theater on a plain page and saves a screenshot: `MPETS_PREVIEW=dir cargo test cinema_live -- --ignored`
    #[test]
    #[ignore]
    fn cinema_handoff() {
        crate::win::dpi_aware();
        // An Edge left running on the player profile (the app was killed with a theater open).
        let profile = crate::config::data_dir().join("cinema");
        let mut left = Command::new(edge_path().expect("edge")).arg("--app=about:blank").arg(format!("--user-data-dir={}", profile.display())).spawn().unwrap();
        std::thread::sleep(Duration::from_secs(4));
        let area = win::work_area();
        let mut c = Cinema::open("https://www.youtube.com/watch?v=dQw4w9WgXcQ", area, win::system_scale()).expect("edge");
        let t = Instant::now();
        while t.elapsed() < Duration::from_secs(10) {
            win::pump();
            assert!(c.tick(0.05), "the theater stays open after Edge hands the link over");
            std::thread::sleep(Duration::from_millis(50));
        }
        let h = c.shown.expect("player window found");
        assert_eq!(win::window_title(h), "MPets");
        let v = c.video;
        let r = win::visible_rect(h);
        assert_eq!((r.left, r.bottom), (v.left, v.bottom), "player sits in the frame");
        drop(c);
        let _ = left.kill();
    }

    #[test]
    #[ignore]
    fn cinema_live() {
        let dir = std::env::var("MPETS_PREVIEW").expect("MPETS_PREVIEW");
        crate::win::dpi_aware();
        let area = win::work_area();
        let shot = |name: &str| {
            if let Some(px) = crate::mischief::capture(area) {
                let (w, h) = ((area.right - area.left) as u32, (area.bottom - area.top) as u32);
                let img = image::RgbaImage::from_fn(w, h, |x, y| {
                    let c = px[(y * w + x) as usize];
                    image::Rgba([(c >> 16) as u8, (c >> 8) as u8, c as u8, 255])
                });
                image::imageops::thumbnail(&img, w / 2, h / 2).save(format!("{dir}/{name}.png")).unwrap();
            }
        };
        let k = win::system_scale();
        let mut c = Cinema::open("https://www.youtube.com/watch?v=dQw4w9WgXcQ", area, k).expect("edge");
        let run = |c: &mut Cinema, secs: u64| {
            let t = Instant::now();
            while t.elapsed() < Duration::from_secs(secs) {
                win::pump();
                assert!(c.tick(0.05));
                std::thread::sleep(Duration::from_millis(50));
            }
        };
        run(&mut c, 10);
        assert!(c.shown.is_some(), "player window found");
        c.size = c.size.map(|(w, h)| (w * 4 / 5, h * 4 / 5));
        c.layout();
        run(&mut c, 1);
        shot("cinema");
        use crate::win::EvKind;
        let grab = (c.pos.0 as f32 + 60.0, c.pos.1 as f32 + 10.0);
        c.event(EvKind::LDown, grab);
        c.event(EvKind::Move, (grab.0 - 250.0, grab.1 + 120.0));
        c.event(EvKind::LUp, (grab.0 - 250.0, grab.1 + 120.0));
        let corner = ((c.pos.0 + c.frame.w - 3) as f32, (c.pos.1 + c.frame.h - 3) as f32);
        c.event(EvKind::LDown, corner);
        c.event(EvKind::Move, (corner.0 + 220.0, corner.1 + 60.0));
        c.event(EvKind::LUp, (corner.0 + 220.0, corner.1 + 60.0));
        run(&mut c, 1);
        shot("cinema_moved");
        c.minimize();
        run(&mut c, 2);
        shot("cinema_mini");
        c.restore();
        run(&mut c, 2);
        shot("cinema_restored");
        c.minimize();
        run(&mut c, 1);
        for (name, menu) in [("gramophone", 0.0), ("gramophone_menu", 5.0)] {
            let m = c.mini.as_mut().unwrap();
            m.menu = menu;
            c.draw_mini();
            let m = c.mini.as_mut().unwrap();
            let (w, h) = (m.win.w as u32, m.win.h as u32);
            let buf = m.win.buffer().to_vec();
            let img = image::RgbaImage::from_fn(w, h, |x, y| {
                let c = buf[(y * w + x) as usize];
                let a = (c >> 24) as f32 / 255.0;
                let mix = |s: u32| (((c >> s) & 0xFF) as f32 + 235.0 * (1.0 - a)) as u8;
                image::Rgba([mix(16), mix(8), mix(0), 255])
            });
            img.save(format!("{dir}/{name}.png")).unwrap();
        }
        let inv = Invite::new("Mèo Mun", "https://www.youtube.com/watch?v=x", true, true, (800.0, 600.0), area, k, 0.0);
        run(&mut c, 1);
        shot("cinema_invite");
        drop(inv);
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
