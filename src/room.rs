use std::net::SocketAddr;
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::RECT;
use windows_sys::Win32::Graphics::Gdi::HFONT;

use crate::lan::{self, Finder, Found, Lobby, PublicRoom};
use crate::setup::{BG, GREEN, GREEN_D, INK, PINK, PINK_D, PINK_L, RED, SKY, SKY_D, SOFT, WHITE, YELLOW, YELLOW_D};
use crate::win::{self, Dib, EvKind, PetWindow, WinKind};

/// What the user picked in the room window.
pub enum Choice {
    Host,
    Join { addr: SocketAddr, pin: String },
    /// The VIP room's PIN with no room picked: join it wherever it is open, else open it here.
    Vip,
    /// An Internet room by its code, with its PIN or empty for a public room.
    Cloud { code: String, pin: String },
}

/// A room in the list: on the local network, or public on the Internet.
#[derive(Clone)]
enum Row {
    Lan(Found),
    Net(PublicRoom),
}

impl Row {
    fn label(&self) -> String {
        match self {
            Row::Lan(r) => format!("{} - {}/{} pet", r.name, r.count, lan::MAX_PETS),
            Row::Net(r) => format!("{} - {}/{} pet", r.name, r.count, lan::MAX_PETS),
        }
    }

    /// Shown at the right of the row: where the room is.
    fn place(&self) -> String {
        match self {
            Row::Lan(r) => r.addr.ip().to_string(),
            Row::Net(_) => "Internet".into(),
        }
    }

    fn same(&self, other: &Row) -> bool {
        match (self, other) {
            (Row::Lan(a), Row::Lan(b)) => a.addr == b.addr,
            (Row::Net(a), Row::Net(b)) => a.code == b.code,
            _ => false,
        }
    }
}

const W: i32 = 280;
const H: i32 = 262;
const FOCUS: u32 = 0x5AA9E6;
const HOST_BTN: (i32, i32, i32, i32) = (12, 46, 256, 24);
const LIST: (i32, i32, i32, i32) = (12, 96, 256, 72);
const ROW: i32 = 14;
const IP_BOX: (i32, i32, i32, i32) = (96, 176, 172, 15);
const PIN_BOX: (i32, i32, i32, i32) = (96, 196, 172, 15);
const JOIN_BTN: (i32, i32, i32, i32) = (168, 232, 100, 22);
const CLOSE: (i32, i32, i32, i32) = (W - 22, 7, 15, 15);

#[derive(Clone, Copy, PartialEq, Eq)]
enum Hit {
    Header,
    Close,
    Host,
    Room(usize),
    Ip,
    Pin,
    Join,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Focus {
    Ip,
    Pin,
}

fn inside((x, y, w, h): (i32, i32, i32, i32), px: i32, py: i32) -> bool {
    px >= x && py >= y && px < x + w && py < y + h
}

fn hit(x: i32, y: i32, rooms: usize) -> Option<Hit> {
    if inside(CLOSE, x, y) {
        return Some(Hit::Close);
    }
    if y < 38 {
        return Some(Hit::Header);
    }
    for (r, h) in [(HOST_BTN, Hit::Host), (IP_BOX, Hit::Ip), (PIN_BOX, Hit::Pin), (JOIN_BTN, Hit::Join)] {
        if inside(r, x, y) {
            return Some(h);
        }
    }
    if inside(LIST, x, y) {
        let i = ((y - LIST.1 - 2) / ROW) as usize;
        return (i < rooms).then_some(Hit::Room(i));
    }
    None
}

struct Ui {
    win: PetWindow,
    dib: Dib,
    p: i32,
    font: HFONT,
    bold: HFONT,
    big: HFONT,
}

impl Ui {
    fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, c: u32) {
        let px = self.dib.buffer();
        for yy in y.max(0)..(y + h).min(H) {
            for xx in x.max(0)..(x + w).min(W) {
                px[(yy * W + xx) as usize] = 0xFF00_0000 | c;
            }
        }
    }

    fn panel(&mut self, (x, y, w, h): (i32, i32, i32, i32), fill: u32, line: u32) {
        self.rect(x + 1, y, w - 2, h, line);
        self.rect(x, y + 1, w, h - 2, line);
        self.rect(x + 1, y + 1, w - 2, h - 2, fill);
    }

    fn button(&mut self, r: (i32, i32, i32, i32), hot: bool, on: bool, (fill, hot_fill, shade): (u32, u32, u32)) {
        let fill = if !on { 0xE8E0D8 } else if hot { hot_fill } else { fill };
        self.panel(r, fill, if on { INK } else { SOFT });
        self.rect(r.0 + 2, r.1 + r.3 - 3, r.2 - 4, 2, if on { shade } else { 0xD0C8C0 });
    }

    fn text(&self, s: &str, x: i32, y: i32, font: HFONT, color: u32) {
        win::draw_text(self.dib.dc(), font, s, RECT { left: x, top: y, right: W - 4, bottom: H }, color);
    }

    fn text_center(&self, s: &str, (x, y, w, h): (i32, i32, i32, i32), font: HFONT, color: u32) {
        let (tw, th) = win::measure_text(self.dib.dc(), font, s, 1000);
        self.text(s, x + (w - tw) / 2, y + (h - th) / 2, font, color);
    }

    #[allow(clippy::too_many_arguments)]
    fn draw(&mut self, rooms: &[Row], pick: Option<usize>, ip: &str, pin: &str, focus: Option<Focus>, caret: bool, hover: Option<Hit>, note: &str) {
        self.rect(0, 0, W, H, BG);
        self.rect(0, 0, W, 38, PINK);
        self.rect(0, 34, W, 4, PINK_D);
        for x in (0..W).step_by(8) {
            self.rect(x, 31, 4, 2, PINK_L);
        }
        self.panel(CLOSE, if hover == Some(Hit::Close) { RED } else { PINK_L }, INK);
        self.button(HOST_BTN, hover == Some(Hit::Host), true, (GREEN, 0x9EF0AA, GREEN_D));
        self.panel(LIST, SKY, INK);
        for i in 0..rooms.len().min(5) {
            let y = LIST.1 + 2 + i as i32 * ROW;
            if pick == Some(i) {
                self.rect(LIST.0 + 2, y, LIST.2 - 4, ROW, YELLOW);
            } else if hover == Some(Hit::Room(i)) {
                self.rect(LIST.0 + 2, y, LIST.2 - 4, ROW, SKY_D);
            }
        }
        for (r, f) in [(IP_BOX, Focus::Ip), (PIN_BOX, Focus::Pin)] {
            let on = focus == Some(f);
            self.panel(r, if on { 0xEEF7FF } else { WHITE }, if on { FOCUS } else { INK });
        }
        let public = matches!(pick.and_then(|i| rooms.get(i)), Some(Row::Net(_)));
        let code = lan::parse_addr(ip).is_none() && lan::read_code(ip).is_some();
        let can_join = public || (code && (pin.is_empty() || pin.len() == 6)) || (pin.len() == 6 && (pick.is_some() || lan::parse_addr(ip).is_some() || pin == lan::VIP_PIN));
        self.button(JOIN_BTN, hover == Some(Hit::Join), can_join, (YELLOW, 0xFFE590, YELLOW_D));

        self.text("Chơi qua mạng", 10, 2, self.big, WHITE);
        self.text("Phòng LAN và phòng công khai trên Internet", 10, 19, self.font, INK);
        self.text("×", W - 18, 6, self.bold, INK);
        self.text_center("TẠO PHÒNG MỚI", (HOST_BTN.0, HOST_BTN.1, HOST_BTN.2, HOST_BTN.3 - 2), self.bold, INK);
        self.text("Hoặc vào phòng đang mở:", 12, 80, self.font, INK);
        if rooms.is_empty() {
            self.text_center("Đang tìm phòng...", LIST, self.font, SOFT);
        }
        for (i, r) in rooms.iter().take(5).enumerate() {
            let y = LIST.1 + 3 + i as i32 * ROW;
            self.text(&r.label(), LIST.0 + 6, y, self.font, INK);
            let place = r.place();
            let (tw, _) = win::measure_text(self.dib.dc(), self.font, &place, 1000);
            self.text(&place, LIST.0 + LIST.2 - 6 - tw, y, self.font, if matches!(r, Row::Net(_)) { GREEN_D } else { SOFT });
        }
        self.text("IP / mã phòng:", 12, IP_BOX.1 + 2, self.font, INK);
        self.text("Mã PIN 6 số:", 12, PIN_BOX.1 + 2, self.font, INK);
        let shown = |s: &str, f: Focus| if focus == Some(f) && caret { format!("{s}|") } else { s.to_string() };
        self.text(&shown(ip, Focus::Ip), IP_BOX.0 + 4, IP_BOX.1 + 2, self.font, INK);
        self.text(&shown(pin, Focus::Pin), PIN_BOX.0 + 4, PIN_BOX.1 + 2, self.font, INK);
        self.text(note, 12, 216, self.font, SOFT);
        self.text_center("VÀO PHÒNG", (JOIN_BTN.0, JOIN_BTN.1, JOIN_BTN.2, JOIN_BTN.3 - 2), self.bold, if can_join { INK } else { SOFT });

        let p = self.p as usize;
        let (ww, wh) = (W as usize * p, H as usize * p);
        let low: Vec<u32> = self.dib.buffer().iter().map(|c| c | 0xFF00_0000).collect();
        let buf = self.win.buffer();
        for y in 0..wh {
            let src = &low[(y / p) * W as usize..];
            for (x, o) in buf[y * ww..(y + 1) * ww].iter_mut().enumerate() {
                *o = src[x / p];
            }
        }
    }
}

/// A character the IP or room code box takes: an IPv4/IPv6 address or an Internet room code.
fn ip_char(c: char) -> bool {
    c.is_ascii_lowercase() || c.is_ascii_digit() || ".:[]-".contains(c)
}

/// Shows the room window: open a room, join one found on the network (or by IP) with its PIN, or
/// join a public room of the Internet room `server`.
pub fn run(server: Option<String>) -> Option<Choice> {
    let p = crate::import::fit_scale(W, H);
    let area = win::work_area();
    let (mut wx, mut wy) = ((area.left + area.right - W * p) / 2, (area.top + area.bottom - H * p) / 2);
    let mut window = PetWindow::create(WinKind::Dialog);
    window.set_title("Chơi qua mạng");
    window.resize(W * p, H * p);
    let hwnd = window.hwnd as usize;
    let mut ui = Ui { win: window, dib: Dib::new(W, H), p, font: win::pixel_font(10, false), bold: win::pixel_font(11, true), big: win::pixel_font(15, true) };
    let finder = Finder::start();
    let lobby = server.as_deref().map(Lobby::start);
    let base_note = if finder.listening { "Windows hỏi quyền mạng thì chọn Cho phép." } else { "Không dò được phòng, hãy nhập IP." };
    let mut note = base_note.to_string();
    let (mut ip, mut pin) = (String::new(), String::new());
    let mut focus = Some(Focus::Pin);
    let mut pick: Option<usize> = None;
    let mut rooms: Vec<Row> = Vec::new();
    let mut others = Vec::new();
    let mut drag: Option<(f32, f32)> = None;
    let mut hover = None;
    let mut shown = false;
    let mut last_scan = Instant::now() - Duration::from_secs(2);
    let started = Instant::now();
    let mut caret_on = true;
    let mut dirty = true;
    let result = loop {
        if !win::pump() {
            win::post_quit();
            break None;
        }
        let c = win::cursor();
        let unit = |c: (f32, f32), wx: i32, wy: i32| ((c.0 as i32 - wx).div_euclid(p), (c.1 as i32 - wy).div_euclid(p));
        let mut done: Option<Option<Choice>> = None;
        let mut try_join = false;
        for ev in win::take_events() {
            if ev.hwnd != hwnd {
                others.push(ev);
                continue;
            }
            dirty = true;
            match ev.kind {
                EvKind::LDown => {
                    let (ux, uy) = unit(c, wx, wy);
                    match hit(ux, uy, rooms.len().min(5)) {
                        Some(Hit::Header) => drag = Some((c.0 - wx as f32, c.1 - wy as f32)),
                        Some(Hit::Close) => done = Some(None),
                        Some(Hit::Host) => done = Some(Some(Choice::Host)),
                        Some(Hit::Room(i)) => {
                            pick = Some(i);
                            ip.clear();
                            focus = Some(Focus::Pin);
                        }
                        Some(Hit::Ip) => {
                            focus = Some(Focus::Ip);
                            pick = None;
                        }
                        Some(Hit::Pin) => focus = Some(Focus::Pin),
                        Some(Hit::Join) => try_join = true,
                        None => {}
                    }
                }
                EvKind::Move => {
                    if let Some((ox, oy)) = drag {
                        wx = (c.0 - ox) as i32;
                        wy = (c.1 - oy) as i32;
                        ui.win.move_to(wx, wy);
                    }
                }
                EvKind::LUp | EvKind::CaptureLost => drag = None,
                EvKind::Escape | EvKind::Close => done = Some(None),
                EvKind::Char(0x0D) => try_join = true,
                EvKind::Char(0x09) => focus = Some(if focus == Some(Focus::Pin) { Focus::Ip } else { Focus::Pin }),
                EvKind::Char(0x16) => {
                    if let Some(t) = win::clipboard_text() {
                        match focus {
                            Some(Focus::Ip) => ip = t.trim().to_ascii_lowercase().chars().filter(|c| ip_char(*c)).take(45).collect(),
                            Some(Focus::Pin) => pin = t.chars().filter(char::is_ascii_digit).take(6).collect(),
                            None => {}
                        }
                    }
                }
                EvKind::Char(ch) => {
                    let s = match focus {
                        Some(Focus::Ip) => Some(&mut ip),
                        Some(Focus::Pin) => Some(&mut pin),
                        None => None,
                    };
                    if let (Some(s), Some(t)) = (s, char::from_u32(ch as u32)) {
                        if ch == 0x08 {
                            s.pop();
                        } else if focus == Some(Focus::Pin) && t.is_ascii_digit() && s.len() < 6 {
                            s.push(t);
                        } else if focus == Some(Focus::Ip) && ip_char(t.to_ascii_lowercase()) && s.len() < 45 {
                            s.push(t.to_ascii_lowercase());
                            pick = None;
                        }
                    }
                }
                _ => {}
            }
        }
        if let (true, Some(Row::Net(r))) = (try_join, pick.and_then(|i| rooms.get(i))) {
            done = Some(Some(Choice::Cloud { code: r.code.clone(), pin: String::new() }));
        } else if let (true, None, Some(code)) = (try_join, lan::parse_addr(&ip), lan::read_code(&ip)) {
            match pin.len() {
                0 | 6 => done = Some(Some(Choice::Cloud { code, pin: pin.clone() })),
                _ => note = "Nhập đủ 6 số mã PIN, phòng công khai thì để trống.".into(),
            }
        } else if try_join {
            let picked = pick.and_then(|i| match rooms.get(i) {
                Some(Row::Lan(r)) => Some(r.addr),
                _ => None,
            });
            match picked.or_else(|| lan::parse_addr(&ip)) {
                _ if pin.len() != 6 => note = "Nhập đủ 6 số mã PIN.".into(),
                Some(addr) => done = Some(Some(Choice::Join { addr, pin: pin.clone() })),
                None if pin == lan::VIP_PIN => done = Some(Some(Choice::Vip)),
                None if ip.is_empty() => note = "Chọn một phòng hoặc nhập IP.".into(),
                None => note = "IP phải thuộc mạng nội bộ, vd 192.168.1.5".into(),
            }
        }
        if let Some(r) = done {
            break r;
        }
        if last_scan.elapsed() > Duration::from_millis(700) {
            last_scan = Instant::now();
            let mut now: Vec<Row> = finder.rooms().into_iter().map(Row::Lan).collect();
            now.extend(lobby.iter().flat_map(Lobby::rooms).map(Row::Net));
            let picked = pick.and_then(|i| rooms.get(i)).cloned();
            if now.iter().map(|r| (r.label(), r.place())).ne(rooms.iter().map(|r| (r.label(), r.place()))) {
                rooms = now;
                pick = picked.and_then(|p| rooms.iter().position(|r| r.same(&p)));
                dirty = true;
            }
        }
        let (ux, uy) = unit(c, wx, wy);
        let h = hit(ux, uy, rooms.len().min(5)).filter(|h| *h != Hit::Header);
        if h != hover {
            hover = h;
            dirty = true;
        }
        let caret = (started.elapsed().as_millis() / 450) % 2 == 0;
        if caret != caret_on {
            caret_on = caret;
            dirty = true;
        }
        if dirty {
            dirty = false;
            ui.draw(&rooms, pick, &ip, &pin, focus, caret, hover, &note);
            ui.win.present(wx, wy);
            if !shown {
                shown = true;
                ui.win.activate();
            }
        }
        std::thread::sleep(Duration::from_millis(16));
    };
    drop(finder);
    drop(lobby);
    win::delete_font(ui.font);
    win::delete_font(ui.bold);
    win::delete_font(ui.big);
    drop(ui);
    win::requeue(others);
    result
}

#[cfg(test)]
mod live {
    use super::*;

    /// Opens the window for 2 s and saves a screenshot: `MPETS_PREVIEW=dir cargo test room_live -- --ignored`
    #[test]
    #[ignore]
    fn room_live() {
        let dir = std::env::var("MPETS_PREVIEW").expect("MPETS_PREVIEW");
        unsafe {
            windows_sys::Win32::UI::HiDpi::SetProcessDpiAwarenessContext(windows_sys::Win32::UI::HiDpi::DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        }
        let host = lan::Lan::host(lan::Member::new("Mèo Mun", "mèo", "vui"), 0).ok();
        // With MPETS_ROOMS set, a public Internet room shows in the list too.
        let server = lan::cloud_server("").filter(|_| std::env::var_os("MPETS_ROOMS").is_some());
        let public = server.as_ref().map(|s| lan::Lan::cloud(s, &lan::new_code(), "", true, lan::Member::new("Bé Thỏ", "thỏ", ""), 0));
        let shot = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(6500));
            let area = win::work_area();
            let p = crate::import::fit_scale(W, H);
            let (sw, sh) = (W * p, H * p);
            let (x, y) = ((area.left + area.right - sw) / 2, (area.top + area.bottom - sh) / 2);
            let r = RECT { left: x - 10, top: y - 10, right: x + sw + 10, bottom: y + sh + 10 };
            if let Some(px) = crate::mischief::capture(r) {
                let (w, h) = ((r.right - r.left) as u32, (r.bottom - r.top) as u32);
                let img = image::RgbaImage::from_fn(w, h, |x, y| {
                    let c = px[(y * w + x) as usize];
                    image::Rgba([(c >> 16) as u8, (c >> 8) as u8, c as u8, 255])
                });
                img.save(format!("{dir}/room.png")).unwrap();
            }
            unsafe {
                use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
                keybd_event(VK_ESCAPE as u8, 0, 0, 0);
                keybd_event(VK_ESCAPE as u8, 0, KEYEVENTF_KEYUP, 0);
            }
        });
        let _ = run(server);
        let _ = shot.join();
        drop(host);
        drop(public);
    }
}
