use std::time::Duration;

use windows_sys::Win32::Foundation::RECT;
use windows_sys::Win32::Graphics::Gdi::HFONT;

use crate::character::{Character, Key};
use crate::setup::{blend, BG, GREEN, GREEN_D, INK, PINK, PINK_D, PINK_L, RED, SKY, SKY_D, SOFT, WHITE, YELLOW, YELLOW_D};
use crate::tabs::{self, Switch, Tab, TabRow};
use crate::win::{self, Dib, EvKind, PetWindow, WinKind};

pub const AUTHOR_URL: &str = "https://github.com/OPSASS";

const OWNER: &str = "PHAM NGOC MINH";
const ACCOUNT: &str = "6633 666 9999";

/// The license shipped with the app, shown on the About window's license page.
static LICENSE: &str = include_str!("../LICENSE");

static LOGO_BANK: &[u8] = include_bytes!("../assets/logos/logo-star.png");
static LOGO_VIETQR: &[u8] = include_bytes!("../assets/logos/logo-vietqr.png");
static LOGO_NAPAS: &[u8] = include_bytes!("../assets/logos/logo-napas.png");

/// VietQR transfer code (41x41 modules), one row per entry, bit 40 = leftmost module.
/// Taken from the bank's QR image and checked to decode to the same payload.
const QR_N: i32 = 41;
const QR_ROWS: [u64; 41] = [
    0x1FC0C974A7F, 0x105CF993841, 0x1740AEE145D,
    0x17565107C5D, 0x1742247715D, 0x1059399A441,
    0x1FD5555557F, 0x000C24C1300, 0x1F78B109DAA,
    0x1CA142F4250, 0x0363259A800, 0x04AC4096453,
    0x0C77040ADAC, 0x139CF1F7159, 0x05D3065F4A2,
    0x1C8A53D561A, 0x13C2830B1AA, 0x002CFAF4652,
    0x0D54F91ED94, 0x179DAC92793, 0x1A70510BDAE,
    0x11A524F4259, 0x0B687D82492, 0x0D9D24B201A,
    0x1470B10BDA2, 0x0E3872FC252, 0x15E13492530,
    0x00194092190, 0x0367248BDAF, 0x13A471B4251,
    0x134306D34AA, 0x133E13A6450, 0x11CA830BFFD,
    0x001BFE74312, 0x1FD1F84E758, 0x10459E22113,
    0x175051CBDFE, 0x175124B40AB, 0x175CB50A558,
    0x105D2092712, 0x1FD4A12BC1C,
];

/// Window size in pixel-art units.
const W: i32 = 244;
const H: i32 = 318;
pub(crate) const SIZE: (i32, i32) = (W, H);
/// The main page's content is laid out for 200 units and centered.
const DX: i32 = (W - 200) / 2;
const LINK: (i32, i32, i32, i32) = (62 + DX, 58, 126, 18);
const CARD: (i32, i32, i32, i32) = (30 + DX, 98, 140, 152);
/// Units per QR module and the code's top-left corner (quiet zone of 4 units around it).
const MODULE: i32 = 2;
const QR_X: i32 = (W - QR_N * MODULE) / 2;
const QR_Y: i32 = 137;
const BANK_LOGO: (i32, i32, i32, i32) = (38 + DX, 103, 15, 16);
const VIETQR_LOGO: (i32, i32, i32, i32) = (40 + DX, 237, 33, 10);
const NAPAS_LOGO: (i32, i32, i32, i32) = (116 + DX, 237, 46, 10);
const LICENSE_BTN: (i32, i32, i32, i32) = (16 + DX, 288, 80, 22);
const CLOSE_BTN: (i32, i32, i32, i32) = (104 + DX, 288, 80, 22);
const BACK_BTN: (i32, i32, i32, i32) = (50 + DX, 288, 100, 22);
/// License page: white panel, the text area inside it and the scroll bar on its right.
const TEXT_PANEL: (i32, i32, i32, i32) = (8, 44, W - 16, 236);
const TEXT_AREA: (i32, i32, i32, i32) = (14, 49, W - 36, 226);
const SCROLL_BAR: (i32, i32, i32, i32) = (W - 18, 49, 4, 226);
/// Units scrolled per wheel notch / arrow key.
const WHEEL_STEP: i32 = 30;
const KEY_STEP: i32 = 12;

fn qr_dark(r: i32, c: i32) -> bool {
    (QR_ROWS[r as usize] >> (QR_N - 1 - c)) & 1 == 1
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Hit {
    Link,
    Close,
    Header,
    License,
    Back,
    /// Scroll bar track on the license page.
    Track,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Page {
    Main,
    License,
}

/// "(c) <first year>-<this year> <holder>" built from the license header, so the window always
/// matches LICENSE and the year range stays current without a new build.
fn copyright() -> String {
    let Some(line) = LICENSE.lines().find_map(|l| l.trim().strip_prefix("Copyright (c) ")) else { return String::new() };
    let body = line.split(". All rights").next().unwrap_or(line).trim_end_matches('.');
    let Some((years, holder)) = body.split_once(' ') else { return format!("© {body}") };
    let Ok(first) = years[..years.len().min(4)].parse::<i32>() else { return format!("© {body}") };
    let now = current_year();
    if now > first { format!("© {first}-{now} {holder}") } else { format!("© {first} {holder}") }
}

/// Calendar year (UTC) of the system clock.
fn current_year() -> i32 {
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    year_of_day((secs / 86_400) as i64)
}

/// Gregorian year of a day count since 1970-01-01 (Howard Hinnant's civil-from-days algorithm).
fn year_of_day(days: i64) -> i32 {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + if month <= 2 { 1 } else { 0 }) as i32
}

/// True for lines that start a clause: "1.", "1.2", "13.5 " or "(a) ".
fn starts_clause(t: &str) -> bool {
    let b = t.as_bytes();
    if b.first() == Some(&b'(') {
        return b.len() > 3 && b[1].is_ascii_lowercase() && b[2] == b')';
    }
    let n = t.bytes().take_while(|c| c.is_ascii_digit() || *c == b'.').count();
    n > 0 && b[0].is_ascii_digit() && t[n..].starts_with(' ')
}

/// Joins the hard-wrapped lines of the license into paragraphs so the window can wrap them
/// to its own width. A line continues the previous one unless it is blank, starts a clause
/// or is indented less than the line before it.
fn reflow(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let (mut open, mut prev_indent) = (false, 0);
    for line in text.lines() {
        let t = line.trim();
        if t.is_empty() {
            if open {
                out.push_str("\n\n");
                open = false;
            }
            continue;
        }
        let indent = line.len() - line.trim_start().len();
        let clause = starts_clause(t);
        if open {
            out.push(if clause || indent < prev_indent { '\n' } else { ' ' });
        }
        if clause && t.starts_with('(') {
            out.push_str("   ");
        }
        out.push_str(t);
        prev_indent = indent;
        open = true;
    }
    out.trim_end().to_string()
}

fn inside(r: (i32, i32, i32, i32), x: i32, y: i32) -> bool {
    x >= r.0 && y >= r.1 && x < r.0 + r.2 && y < r.1 + r.3
}

fn hit(page: Page, x: i32, y: i32) -> Option<Hit> {
    if inside((W - 22, 7, 15, 15), x, y) {
        return Some(Hit::Close);
    }
    if (0..38).contains(&y) && (0..W).contains(&x) {
        return Some(Hit::Header);
    }
    match page {
        Page::Main if inside(CLOSE_BTN, x, y) => Some(Hit::Close),
        Page::Main if inside(LINK, x, y) => Some(Hit::Link),
        Page::Main if inside(LICENSE_BTN, x, y) => Some(Hit::License),
        Page::License if inside(BACK_BTN, x, y) => Some(Hit::Back),
        Page::License if inside((SCROLL_BAR.0 - 4, SCROLL_BAR.1, SCROLL_BAR.2 + 8, SCROLL_BAR.3), x, y) => Some(Hit::Track),
        _ => None,
    }
}

/// Low-resolution canvas the size of the window.
struct Paint<'a> {
    px: &'a mut [u32],
}

impl Paint<'_> {
    fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, c: u32) {
        for yy in y.max(0)..(y + h).min(H) {
            for xx in x.max(0)..(x + w).min(W) {
                self.px[(yy * W + xx) as usize] = 0xFF00_0000 | c;
            }
        }
    }

    /// Box with a 1-unit outline, cut corners and a drop shadow.
    fn panel(&mut self, (x, y, w, h): (i32, i32, i32, i32), fill: u32, line: u32, shadow: Option<u32>) {
        if let Some(s) = shadow {
            self.rect(x + 2, y + h, w - 2, 2, s);
            self.rect(x + w, y + 2, 2, h - 2, s);
        }
        self.rect(x + 1, y, w - 2, h, line);
        self.rect(x, y + 1, w, h - 2, line);
        self.rect(x + 1, y + 1, w - 2, h - 2, fill);
    }

    /// Tiny steaming coffee cup with its top-left corner at (x, y), 13x12 units.
    fn cup(&mut self, x: i32, y: i32) {
        for (dx, dy) in [(3, 0), (4, 1), (3, 2), (7, 0), (8, 1), (7, 2)] {
            self.rect(x + dx, y + dy, 1, 1, SOFT);
        }
        self.rect(x, y + 4, 11, 1, INK);
        self.rect(x, y + 4, 1, 7, INK);
        self.rect(x + 10, y + 4, 1, 7, INK);
        self.rect(x + 1, y + 11, 9, 1, INK);
        self.rect(x + 1, y + 5, 9, 6, WHITE);
        self.rect(x + 1, y + 5, 9, 2, 0x8B5A3C);
        self.rect(x + 11, y + 6, 2, 1, INK);
        self.rect(x + 12, y + 6, 1, 3, INK);
        self.rect(x + 11, y + 9, 2, 1, INK);
    }

    /// Transfer card: white panel, owner header, crisp QR modules with pink corner brackets.
    fn card(&mut self) {
        let (x, y, w, h) = CARD;
        self.panel(CARD, WHITE, INK, Some(0xE8D8B8));
        self.rect(x + 1, y + 1, w - 2, 28, 0xFFF0F6);
        for dx in (x + 4..x + w - 4).step_by(6) {
            self.rect(dx, y + 30, 3, 1, PINK_L);
        }
        for r in 0..QR_N {
            for c in 0..QR_N {
                if qr_dark(r, c) {
                    self.rect(QR_X + c * MODULE, QR_Y + r * MODULE, MODULE, MODULE, INK);
                }
            }
        }
        // Brackets sit outside the quiet zone so they never touch the code.
        let (bx, by, bs) = (QR_X - 6, QR_Y - 6, QR_N * MODULE + 12);
        for (cx, cy, sx, sy) in [(bx, by, 1, 1), (bx + bs - 1, by, -1, 1), (bx, by + bs - 1, 1, -1), (bx + bs - 1, by + bs - 1, -1, -1)] {
            let hx = if sx > 0 { cx } else { cx - 7 };
            let vy = if sy > 0 { cy } else { cy - 7 };
            self.rect(hx, cy - if sy > 0 { 0 } else { 1 }, 8, 2, PINK);
            self.rect(cx - if sx > 0 { 0 } else { 1 }, vy, 2, 8, PINK);
        }
        self.rect(x + 1, y + h - 16, w - 2, 15, SKY);
        self.rect(x + 1, y + h - 16, w - 2, 1, SKY_D);
    }

    /// Chunky button with an outline, a shaded bottom edge and a lighter fill while hovered.
    fn button(&mut self, r: (i32, i32, i32, i32), fill: u32, hot_fill: u32, shade: u32, hot: bool) {
        self.panel(r, if hot { hot_fill } else { fill }, INK, Some(shade));
        self.rect(r.0 + 2, r.1 + r.3 - 3, r.2 - 4, 2, shade);
    }

    /// Pink title bar, dotted background and the close box shared by both pages.
    fn frame(&mut self, close_hot: bool) {
        self.rect(0, 0, W, H, BG);
        for y in (40..H).step_by(14) {
            for x in ((y / 14 % 2) * 7..W).step_by(14) {
                self.rect(x, y, 1, 1, 0xF6E6C8);
            }
        }
        self.rect(0, 0, W, 38, PINK);
        self.rect(0, 34, W, 4, PINK_D);
        for x in (0..W).step_by(8) {
            self.rect(x, 31, 4, 2, PINK_L);
        }
        self.panel((W - 22, 7, 15, 15), if close_hot { RED } else { PINK_L }, INK, None);
    }

    /// Small arrow pointing up-right ("opens outside"), 5x5 units.
    fn out_arrow(&mut self, x: i32, y: i32) {
        self.rect(x + 1, y, 4, 1, INK);
        self.rect(x + 4, y, 1, 4, INK);
        for i in 0..4 {
            self.rect(x + 3 - i, y + 1 + i, 1, 1, INK);
        }
    }
}

struct Ui {
    win: PetWindow,
    dib: Dib,
    p: i32,
    font: HFONT,
    bold: HFONT,
    big: HFONT,
    logo: (usize, usize, Vec<u32>),
    /// Bank, VietQR and NAPAS logos scaled to their boxes, with the box origin in units.
    logos: Vec<((usize, usize, Vec<u32>), (i32, i32))>,
    page: Page,
    copyright: String,
    /// License page state, created when the page opens and dropped when it closes.
    license: Option<LicenseView>,
    tabs: TabRow,
    tab_hover: Option<Tab>,
}

/// Reflowed license text, its wrapped height and the small canvas it is drawn into.
struct LicenseView {
    text: String,
    height: i32,
    scroll: i32,
    canvas: Dib,
}

impl LicenseView {
    fn new(font: HFONT) -> Self {
        let text = reflow(LICENSE);
        let canvas = Dib::new(TEXT_AREA.2, TEXT_AREA.3);
        let (_, height) = win::measure_text(canvas.dc(), font, &text, TEXT_AREA.2);
        LicenseView { text, height, scroll: 0, canvas }
    }

    fn max_scroll(&self) -> i32 {
        (self.height + 8 - TEXT_AREA.3).max(0)
    }

    /// Returns true if the position changed.
    fn scroll_by(&mut self, d: i32) -> bool {
        let s = (self.scroll + d).clamp(0, self.max_scroll());
        let moved = s != self.scroll;
        self.scroll = s;
        moved
    }

    /// Scroll bar thumb: (top, height) in units.
    fn thumb(&self) -> (i32, i32) {
        let track = SCROLL_BAR.3;
        let h = (track * track / self.height.max(1)).clamp(16, track);
        let max = self.max_scroll();
        let y = if max > 0 { (track - h) * self.scroll / max } else { 0 };
        (SCROLL_BAR.1 + y, h)
    }
}

impl Ui {
    fn text(&self, s: &str, x: i32, y: i32, font: HFONT, color: u32) {
        win::draw_text(self.dib.dc(), font, s, RECT { left: x, top: y, right: W, bottom: H }, color);
    }

    fn text_center(&self, s: &str, (x, y, w, h): (i32, i32, i32, i32), font: HFONT, color: u32) {
        let (tw, th) = win::measure_text(self.dib.dc(), font, s, 1000);
        self.text(s, x + (w - tw) / 2, y + (h - th) / 2, font, color);
    }

    fn draw(&mut self, hover: Option<Hit>) {
        match self.page {
            Page::Main => self.draw_main(hover),
            Page::License => self.draw_license(hover),
        }
        self.scale_up();
    }

    fn draw_main(&mut self, hover: Option<Hit>) {
        let coffee = "Buy me a coffee";
        let (cw, _) = win::measure_text(self.dib.dc(), self.bold, coffee, 1000);
        let cup_x = (W - cw - 17) / 2;
        {
            let mut g = Paint { px: self.dib.buffer() };
            g.frame(hover == Some(Hit::Close));
            self.tabs.paint(g.px, W, self.tab_hover);

            let link_hot = hover == Some(Hit::Link);
            g.panel(LINK, if link_hot { 0xFFE590 } else { YELLOW }, INK, Some(0xE8D8B8));
            g.rect(LINK.0 + 2, LINK.1 + LINK.3 - 3, LINK.2 - 4, 2, YELLOW_D);
            g.out_arrow(LINK.0 + LINK.2 - 10, LINK.1 + 5);

            g.cup(cup_x, 80);
            g.card();

            g.button(LICENSE_BTN, YELLOW, 0xFFE590, YELLOW_D, hover == Some(Hit::License));
            g.button(CLOSE_BTN, GREEN, 0x9EF0AA, GREEN_D, hover == Some(Hit::Close));
        }
        self.text("MPets", 38, 2, self.big, WHITE);
        self.tabs.label(self.dib.dc(), self.font);
        self.text("×", W - 18, 6, self.bold, INK);
        self.text(&format!("Pet nhỏ sống trên màn hình · v{}", env!("CARGO_PKG_VERSION")), 12 + DX, 44, self.font, SOFT);
        self.text("Tạo bởi", 12 + DX, LINK.1 + 3, self.font, INK);
        self.text_center("MinhPN · GitHub", (LINK.0, LINK.1, LINK.2 - 10, LINK.3 - 2), self.bold, INK);
        self.text(coffee, cup_x + 17, 80, self.bold, INK);
        self.text(OWNER, BANK_LOGO.0 + BANK_LOGO.2 + 5, CARD.1 + 4, self.bold, INK);
        self.text(ACCOUNT, BANK_LOGO.0 + BANK_LOGO.2 + 5, CARD.1 + 17, self.font, SOFT);
        self.text_center("Quét mã để mời mình một ly nhé!", (0, CARD.1 + CARD.3 + 3, W, 14), self.font, SOFT);
        self.text_center(&self.copyright, (0, CARD.1 + CARD.3 + 17, W, 14), self.bold, INK);
        self.text_center("GIẤY PHÉP", (LICENSE_BTN.0, LICENSE_BTN.1, LICENSE_BTN.2, LICENSE_BTN.3 - 2), self.bold, INK);
        self.text_center("ĐÓNG", (CLOSE_BTN.0, CLOSE_BTN.1, CLOSE_BTN.2, CLOSE_BTN.3 - 2), self.bold, INK);
    }

    fn draw_license(&mut self, hover: Option<Hit>) {
        let Some(view) = self.license.as_mut() else { return };
        {
            let mut g = Paint { px: self.dib.buffer() };
            g.frame(hover == Some(Hit::Close));
            self.tabs.paint(g.px, W, self.tab_hover);
            g.panel(TEXT_PANEL, WHITE, INK, Some(0xE8D8B8));
            g.rect(SCROLL_BAR.0, SCROLL_BAR.1, SCROLL_BAR.2, SCROLL_BAR.3, 0xF3E9DA);
            let (ty, th) = view.thumb();
            g.rect(SCROLL_BAR.0, ty, SCROLL_BAR.2, th, if hover == Some(Hit::Track) { PINK_D } else { PINK });
            g.button(BACK_BTN, GREEN, 0x9EF0AA, GREEN_D, hover == Some(Hit::Back));
        }
        // The text goes into its own canvas so lines scrolled out of view never spill over the frame.
        view.canvas.buffer().fill(0xFF00_0000 | WHITE);
        let r = RECT { left: 0, top: -view.scroll, right: TEXT_AREA.2, bottom: view.height + 8 - view.scroll };
        win::draw_text(view.canvas.dc(), self.font, &view.text, r, INK);
        let src = view.canvas.buffer();
        let dst = self.dib.buffer();
        for y in 0..TEXT_AREA.3 {
            let d = ((TEXT_AREA.1 + y) * W + TEXT_AREA.0) as usize;
            let s = (y * TEXT_AREA.2) as usize;
            dst[d..d + TEXT_AREA.2 as usize].copy_from_slice(&src[s..s + TEXT_AREA.2 as usize]);
        }
        self.text("Giấy phép sử dụng", 38, 2, self.big, WHITE);
        self.tabs.label(self.dib.dc(), self.font);
        self.text("×", W - 18, 6, self.bold, INK);
        self.text_center("QUAY LẠI", (BACK_BTN.0, BACK_BTN.1, BACK_BTN.2, BACK_BTN.3 - 2), self.bold, INK);
    }

    fn open_page(&mut self, page: Page) {
        self.page = page;
        self.license = (page == Page::License).then(|| LicenseView::new(self.font));
    }

    fn scale_up(&mut self) {
        // Scale up, make it opaque (GDI text clears alpha) and cut the window corners.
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
        for (cx, cy) in [(0, 0), (W - 1, 0), (0, H - 1), (W - 1, H - 1)] {
            for yy in 0..p {
                for xx in 0..p {
                    buf[(cy as usize * p + yy) * ww + cx as usize * p + xx] = 0;
                }
            }
        }
        blend(buf, ww, &self.logo, 8 * p, 4 * p);
        if self.page == Page::Main {
            for (img, (x, y)) in &self.logos {
                blend(buf, ww, img, *x as usize * p, *y as usize * p);
            }
        }
    }
}

/// Decodes a logo and fits it inside `w` x `h` screen pixels (keeping its aspect), premultiplied.
fn load_logo(png: &[u8], w: u32, h: u32) -> (usize, usize, Vec<u32>) {
    let Ok(img) = image::load_from_memory(png) else {
        return (0, 0, Vec::new());
    };
    let k = (w as f32 / img.width() as f32).min(h as f32 / img.height() as f32);
    let (w, h) = (((img.width() as f32 * k) as u32).max(1), ((img.height() as f32 * k) as u32).max(1));
    let img = image::imageops::resize(&img.to_rgba8(), w, h, image::imageops::FilterType::CatmullRom);
    let px = img
        .pixels()
        .map(|p| {
            let [r, g, b, a] = p.0.map(u32::from);
            (a << 24) | ((r * a / 255) << 16) | ((g * a / 255) << 8) | (b * a / 255)
        })
        .collect();
    (w as usize, h as usize, px)
}

/// Shows the pixel-style About window (with the support QR) until it is closed or another tab
/// is clicked. `at`: center of the tab window this one replaces.
pub fn run(at: Option<(i32, i32)>) -> Switch {
    run_on(Page::Main, at)
}

fn run_on(start: Page, at: Option<(i32, i32)>) -> Switch {
    let area = win::work_area();
    // The window is tall, so shrink the pixel size if it would not fit on screen.
    let fit = ((area.bottom - area.top - 16) / H).max(1);
    let p = tabs::scale().min(fit);
    let (sw, sh) = (W * p, H * p);
    let (mut wx, mut wy) = tabs::origin(at, sw, sh);
    let mut window = PetWindow::create(WinKind::Dialog);
    window.set_title("MPets");
    window.resize(sw, sh);
    let hwnd = window.hwnd as usize;
    let dib = Dib::new(W, H);
    let font = win::pixel_font(10, false);
    let tabs = TabRow::new(dib.dc(), font, 38, Tab::Donate);
    let mut ui = Ui {
        win: window,
        tabs,
        tab_hover: None,
        dib,
        p,
        font,
        bold: win::pixel_font(11, true),
        big: win::pixel_font(15, true),
        logo: Character::cat(0).mini(Key::Happy, 28 * p as usize),
        logos: [(LOGO_BANK, BANK_LOGO), (LOGO_VIETQR, VIETQR_LOGO), (LOGO_NAPAS, NAPAS_LOGO)]
            .into_iter()
            .map(|(png, (x, y, w, h))| (load_logo(png, (w * p) as u32, (h * p) as u32), (x, y)))
            .collect(),
        page: Page::Main,
        copyright: copyright(),
        license: None,
    };

    ui.open_page(start);
    let mut others = Vec::new();
    let mut drag: Option<(f32, f32)> = None;
    let mut dirty = true;
    let mut hover = None;
    let mut shown = false;
    let mut switch: Switch = None;
    loop {
        if !win::pump() {
            win::post_quit();
            break;
        }
        let c = win::cursor();
        let unit = |wx: i32, wy: i32| ((c.0 as i32 - wx).div_euclid(p), (c.1 as i32 - wy).div_euclid(p));
        let mut done = false;
        for ev in win::take_events() {
            if ev.hwnd != hwnd {
                others.push(ev);
                continue;
            }
            match ev.kind {
                EvKind::LDown if ui.tabs.hit(unit(wx, wy).0, unit(wx, wy).1).is_some() => {
                    let (ux, uy) = unit(wx, wy);
                    switch = ui.tabs.hit(ux, uy).map(|t| (t, (wx + sw / 2, wy + sh / 2)));
                    done = true;
                }
                EvKind::LDown => {
                    let (ux, uy) = unit(wx, wy);
                    match hit(ui.page, ux, uy) {
                        Some(Hit::Header) => drag = Some((c.0 - wx as f32, c.1 - wy as f32)),
                        Some(Hit::Link) => win::open_url(AUTHOR_URL),
                        Some(Hit::Close) => done = true,
                        Some(Hit::License) => {
                            ui.open_page(Page::License);
                            dirty = true;
                        }
                        Some(Hit::Back) => {
                            ui.open_page(Page::Main);
                            dirty = true;
                        }
                        Some(Hit::Track) => {
                            if let Some(v) = ui.license.as_mut() {
                                let (ty, _) = v.thumb();
                                let page = TEXT_AREA.3 - KEY_STEP;
                                dirty |= v.scroll_by(if uy < ty { -page } else { page });
                            }
                        }
                        None => {}
                    }
                }
                EvKind::Wheel(d) => {
                    if let Some(v) = ui.license.as_mut() {
                        dirty |= v.scroll_by(-(d as i32) * WHEEL_STEP / 120);
                    }
                }
                EvKind::KeyDown(vk) => {
                    if let Some(v) = ui.license.as_mut() {
                        let page = TEXT_AREA.3 - KEY_STEP;
                        let d = match vk {
                            0x26 => -KEY_STEP,
                            0x28 => KEY_STEP,
                            0x21 => -page,
                            0x22 | 0x20 => page,
                            0x24 => -v.scroll,
                            0x23 => v.max_scroll(),
                            _ => 0,
                        };
                        dirty |= v.scroll_by(d);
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
                EvKind::Escape | EvKind::Char(0x0D) if ui.page == Page::License => {
                    ui.open_page(Page::Main);
                    dirty = true;
                }
                EvKind::Escape | EvKind::Close | EvKind::Char(0x0D) => done = true,
                _ => {}
            }
        }
        if done {
            break;
        }
        let (ux, uy) = unit(wx, wy);
        let h = hit(ui.page, ux, uy).filter(|h| *h != Hit::Header);
        let th = ui.tabs.hit(ux, uy);
        if h != hover || th != ui.tab_hover {
            hover = h;
            ui.tab_hover = th;
            dirty = true;
        }
        if dirty {
            dirty = false;
            ui.draw(hover);
            ui.win.present(wx, wy);
            if !shown {
                shown = true;
                ui.win.activate();
            }
        }
        std::thread::sleep(Duration::from_millis(16));
    }
    win::delete_font(ui.font);
    win::delete_font(ui.bold);
    win::delete_font(ui.big);
    drop(ui);
    win::requeue(others);
    switch
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn copyright_comes_from_the_license_header() {
        let c = copyright();
        assert!(c.starts_with("© 2026") && c.ends_with(" MinhPN"), "{c}");
        assert!(!c.contains("All rights"), "{c}");
    }

    #[test]
    fn year_of_day_handles_year_edges() {
        assert_eq!(year_of_day(0), 1970);
        // 2026-01-01 is day 20454; the day before is still 2025.
        assert_eq!(year_of_day(20_454), 2026);
        assert_eq!(year_of_day(20_453), 2025);
        // 2028-02-29 (leap day) is day 21243.
        assert_eq!(year_of_day(21_243), 2028);
    }

    #[test]
    fn license_text_is_reflowed_into_paragraphs() {
        let t = reflow(LICENSE);
        assert!(t.contains("1.1 \"Licensor\" means"));
        // Hard-wrapped lines are joined, clauses and list items start new lines.
        assert!(t.contains("including:\n   (a) the source code"), "{}", &t[..600]);
        assert!(t.lines().any(|l| l.starts_with("The Software does not include Third-Party Components.")));
        assert!(!t.contains("\n\n\n"));
        assert!(starts_clause("13.5 Entire") && starts_clause("(c) x") && !starts_clause("ZERO (0) UNITS"));
    }
}

#[cfg(test)]
mod live {
    use super::*;

    /// Opens the window on the license page, then the main page, and saves a screenshot of each:
    /// `MPETS_PREVIEW=dir cargo test about_live -- --ignored`
    #[test]
    #[ignore]
    fn about_live() {
        let dir = std::env::var("MPETS_PREVIEW").expect("MPETS_PREVIEW");
        unsafe {
            windows_sys::Win32::UI::HiDpi::SetProcessDpiAwarenessContext(
                windows_sys::Win32::UI::HiDpi::DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
            );
        }
        let shot = std::thread::spawn(move || {
            let snap = |name: &str| {
                std::thread::sleep(Duration::from_millis(1200));
                let area = win::work_area();
                let r = RECT { left: area.left, top: area.top, right: area.right, bottom: area.bottom };
                if let Some(px) = crate::mischief::capture(r) {
                    let (w, h) = ((r.right - r.left) as u32, (r.bottom - r.top) as u32);
                    let img = image::RgbaImage::from_fn(w, h, |x, y| {
                        let c = px[(y * w + x) as usize];
                        image::Rgba([(c >> 16) as u8, (c >> 8) as u8, c as u8, 255])
                    });
                    img.save(format!("{dir}/{name}.png")).unwrap();
                }
                unsafe {
                    use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
                    keybd_event(VK_ESCAPE as u8, 0, 0, 0);
                    keybd_event(VK_ESCAPE as u8, 0, KEYEVENTF_KEYUP, 0);
                }
            };
            // Esc on the license page goes back to the main page, then closes the window.
            snap("about_license");
            snap("about");
        });
        run_on(Page::License, None);
        shot.join().unwrap();
    }
}
