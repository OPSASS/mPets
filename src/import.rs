use std::path::PathBuf;
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::RECT;
use windows_sys::Win32::Graphics::Gdi::{HDC, HFONT};

use crate::character::{Character, Key};
use crate::setup::{blend, BG, GREEN, GREEN_D, INK, PINK, PINK_D, PINK_L, RED, SKY, SKY_D, SOFT, WHITE, YELLOW, YELLOW_D};
use crate::win::{self, Dib, EvKind, PetWindow, WinKind};

/// What the user picked in the import window.
pub struct Request {
    pub path: PathBuf,
    /// The image is a turnaround sheet with 4 or 8 views.
    pub three_d: bool,
    pub human: bool,
}

/// Window width in pixel-art units; the height follows the content.
const W: i32 = 340;
/// Canvas height in units (the window uses only what the layout needs).
const MAX_H: i32 = 600;
const CHATGPT: &str = "https://chatgpt.com/";
const GEMINI: &str = "https://gemini.google.com/app";

const PROMPT_2D_PERSON: &str = "Draw one full-body character in cute pixel-art game sprite style: a person standing in side view, facing right. Whole body visible from head to feet, arms relaxed and slightly away from the body, legs slightly apart. Plain pure white background, no shadow, no text, no other objects, the character centered. If I attached a photo, make the character look like the person in it.";
const PROMPT_2D_PET: &str = "Draw one full-body character in cute pixel-art game sprite style: a pet animal standing on its legs in side view, facing right. Whole body visible including tail and paws. Plain pure white background, no shadow, no text, no other objects, the character centered. If I attached a photo, make it look like the pet in it.";
const PROMPT_3D_PERSON: &str = "Make a character turnaround sheet of one cute chibi 3D person with 8 views, in two rows of four. Top row, left to right: 1) facing the viewer, 2) three-quarter view turned to face the right side of the image, 3) side view facing right, 4) three-quarter back view facing away to the right. Bottom row, left to right: 5) back view, 6) three-quarter back view facing away to the left, 7) side view facing left, 8) three-quarter view turned to face the left side of the image. Same standing pose and same size in every view, arms held a little away from the body, whole body visible, clear empty space between all views. Plain pure white background, no shadow, no text, no labels or numbers. If I attached a photo, make the character look like the person in it.";
const PROMPT_3D_PET: &str = "Make a character turnaround sheet of one cute chibi 3D pet animal with 8 views, in two rows of four. Top row, left to right: 1) facing the viewer, 2) three-quarter view turned to face the right side of the image, 3) side view facing right, 4) three-quarter back view facing away to the right. Bottom row, left to right: 5) back view, 6) three-quarter back view facing away to the left, 7) side view facing left, 8) three-quarter view turned to face the left side of the image. Same standing pose and same size in every view, whole body visible including tail and paws, clear empty space between all views. Plain pure white background, no shadow, no text, no labels or numbers. If I attached a photo, make it look like the pet in it.";
const PROMPTS: [&str; 4] = [PROMPT_2D_PERSON, PROMPT_2D_PET, PROMPT_3D_PERSON, PROMPT_3D_PET];

const STEP1: &str = "1. Chép câu lệnh (prompt) cho AI:";
const STEP2: &str = "2. Mở trang tạo ảnh, dán câu lệnh (Ctrl+V) rồi gửi. Gửi kèm ảnh thật để giống hơn.";
const STEP3: &str = "3. AI vẽ xong: bấm vào ảnh rồi nút Tải xuống (hoặc chuột phải → Lưu ảnh) để lưu về máy.";
const NOTE_2D: &str = "Ảnh cần 1 nhân vật đứng nghiêng, nền trắng.";
const NOTE_3D: &str = "Ảnh cần 8 góc nhìn, 2 hàng x 4 (ảnh 4 góc một hàng vẫn dùng được).";

type Rect = (i32, i32, i32, i32);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Hit {
    Tab(bool),
    Kind(bool),
    Copy,
    ChatGpt,
    Gemini,
    Pick,
    Close,
    Header,
}

/// Positions of everything, worked out from the measured text so nothing overlaps or is cut.
struct Layout {
    tabs: [Rect; 2],
    kinds: [Rect; 2],
    step1: Rect,
    prompt: Rect,
    note: Rect,
    copy: Rect,
    step2: Rect,
    chatgpt: Rect,
    gemini: Rect,
    step3: Rect,
    pick: Rect,
    h: i32,
}

struct Fonts {
    font: HFONT,
    small: HFONT,
    bold: HFONT,
    big: HFONT,
}

impl Layout {
    fn new(dc: HDC, f: &Fonts) -> Self {
        let tall = |s: &str, font: HFONT, w: i32| win::measure_text(dc, font, s, w).1;
        let full = W - 24;
        let tabs = [(12, 44, 70, 18), (86, 44, 70, 18)];
        let kinds = [(196, 44, 64, 18), (264, 44, 64, 18)];
        let mut y = 70;
        let step1 = (12, y, full, tall(STEP1, f.bold, full));
        y += step1.3 + 3;
        let text_w = full - 8;
        let prompt_h = PROMPTS.iter().map(|p| tall(p, f.small, text_w)).max().unwrap_or(60) + 8;
        let prompt = (12, y, full, prompt_h);
        y += prompt_h + 6;
        let copy = (W - 104, y, 92, 18);
        let note_w = copy.0 - 16;
        let note_h = tall(NOTE_2D, f.font, note_w).max(tall(NOTE_3D, f.font, note_w));
        let note = (12, y, note_w, note_h);
        y += note_h.max(copy.3 + 2) + 8;
        let step2 = (12, y, full, tall(STEP2, f.bold, full));
        y += step2.3 + 4;
        let chatgpt = (12, y, 96, 20);
        let gemini = (114, y, 96, 20);
        y += 20 + 10;
        let step3 = (12, y, full, tall(STEP3, f.bold, full));
        y += step3.3 + 8;
        let pick = (12, y, full, 24);
        let h = (y + 24 + 12).min(MAX_H);
        Layout { tabs, kinds, step1, prompt, note, copy, step2, chatgpt, gemini, step3, pick, h }
    }

    fn hit(&self, x: i32, y: i32) -> Option<Hit> {
        if inside((W - 22, 7, 15, 15), x, y) {
            return Some(Hit::Close);
        }
        if (0..38).contains(&y) {
            return Some(Hit::Header);
        }
        for (i, r) in self.tabs.iter().enumerate() {
            if inside(*r, x, y) {
                return Some(Hit::Tab(i == 1));
            }
        }
        for (i, r) in self.kinds.iter().enumerate() {
            if inside(*r, x, y) {
                return Some(Hit::Kind(i == 0));
            }
        }
        [(self.copy, Hit::Copy), (self.chatgpt, Hit::ChatGpt), (self.gemini, Hit::Gemini), (self.pick, Hit::Pick)]
            .into_iter()
            .find(|(r, _)| inside(*r, x, y))
            .map(|(_, h)| h)
    }
}

fn inside(r: Rect, x: i32, y: i32) -> bool {
    x >= r.0 && y >= r.1 && x < r.0 + r.2 && y < r.1 + r.3
}

fn prompt(three_d: bool, human: bool) -> &'static str {
    match (three_d, human) {
        (false, true) => PROMPT_2D_PERSON,
        (false, false) => PROMPT_2D_PET,
        (true, true) => PROMPT_3D_PERSON,
        (true, false) => PROMPT_3D_PET,
    }
}

/// Largest whole pixel scale (up to the usual one) at which a `w` x `h` unit window fits the screen.
pub(crate) fn fit_scale(w: i32, h: i32) -> i32 {
    let area = win::work_area();
    let want = ((2.0 * win::system_scale()).round() as i32).max(2);
    let fit = ((area.right - area.left - 16) / w).min((area.bottom - area.top - 16) / h);
    want.min(fit).max(1)
}

struct Ui {
    win: PetWindow,
    dib: Dib,
    p: i32,
    f: Fonts,
    lay: Layout,
    logo: (usize, usize, Vec<u32>),
}

struct State {
    three_d: bool,
    human: bool,
    copied: Option<Instant>,
}

impl Ui {
    fn rect(px: &mut [u32], x: i32, y: i32, w: i32, h: i32, c: u32) {
        for yy in y.max(0)..(y + h).min(MAX_H) {
            for xx in x.max(0)..(x + w).min(W) {
                px[(yy * W + xx) as usize] = 0xFF00_0000 | c;
            }
        }
    }

    fn panel(px: &mut [u32], (x, y, w, h): Rect, fill: u32, line: u32, shadow: Option<u32>) {
        if let Some(s) = shadow {
            Ui::rect(px, x + 2, y + h, w - 2, 2, s);
            Ui::rect(px, x + w, y + 2, 2, h - 2, s);
        }
        Ui::rect(px, x + 1, y, w - 2, h, line);
        Ui::rect(px, x, y + 1, w, h - 2, line);
        Ui::rect(px, x + 1, y + 1, w - 2, h - 2, fill);
    }

    fn button(px: &mut [u32], r: Rect, fill: u32, hot_fill: u32, dark: u32, hot: bool) {
        Ui::panel(px, r, if hot { hot_fill } else { fill }, INK, Some(dark));
        Ui::rect(px, r.0 + 2, r.1 + r.3 - 3, r.2 - 4, 2, dark);
    }

    fn text(&self, s: &str, r: Rect, font: HFONT, color: u32) {
        win::draw_text(self.dib.dc(), font, s, RECT { left: r.0, top: r.1, right: r.0 + r.2, bottom: r.1 + r.3 }, color);
    }

    fn center(&self, s: &str, (x, y, w, h): Rect, font: HFONT, color: u32) {
        let (tw, th) = win::measure_text(self.dib.dc(), font, s, 1000);
        self.text(s, (x + (w - tw) / 2, y + (h - th) / 2, tw + 2, th), font, color);
    }

    fn draw(&mut self, st: &State, hover: Option<Hit>) {
        let l = &self.lay;
        let h = l.h;
        {
            let px = self.dib.buffer();
            Ui::rect(px, 0, 0, W, h, BG);
            for y in (40..h).step_by(14) {
                for x in ((y / 14 % 2) * 7..W).step_by(14) {
                    Ui::rect(px, x, y, 1, 1, 0xF6E6C8);
                }
            }
            Ui::rect(px, 0, 0, W, 38, PINK);
            Ui::rect(px, 0, 34, W, 4, PINK_D);
            for x in (0..W).step_by(8) {
                Ui::rect(px, x, 31, 4, 2, PINK_L);
            }
            Ui::panel(px, (W - 22, 7, 15, 15), if hover == Some(Hit::Close) { RED } else { PINK_L }, INK, None);
            for (i, r) in l.tabs.iter().enumerate() {
                let on = st.three_d == (i == 1);
                Ui::panel(px, *r, if on { YELLOW } else { WHITE }, INK, Some(if on { YELLOW_D } else { 0xE8D8B8 }));
            }
            for (i, r) in l.kinds.iter().enumerate() {
                let on = st.human == (i == 0);
                Ui::panel(px, *r, if on { SKY_D } else { WHITE }, if on { INK } else { SOFT }, None);
            }
            Ui::panel(px, l.prompt, WHITE, INK, Some(0xE8D8B8));
            Ui::button(px, l.copy, YELLOW, 0xFFE590, YELLOW_D, hover == Some(Hit::Copy));
            Ui::button(px, l.chatgpt, SKY, 0xEEF7FF, SKY_D, hover == Some(Hit::ChatGpt));
            Ui::button(px, l.gemini, SKY, 0xEEF7FF, SKY_D, hover == Some(Hit::Gemini));
            Ui::button(px, l.pick, GREEN, 0x9EF0AA, GREEN_D, hover == Some(Hit::Pick));
        }
        let (font, small, bold, big) = (self.f.font, self.f.small, self.f.bold, self.f.big);
        let l = &self.lay;
        self.text("Tạo nhân vật bằng AI", (38, 2, 260, 18), big, WHITE);
        self.text("Nhờ ChatGPT / Gemini vẽ, rồi nhập vào MPets", (38, 19, 280, 14), font, INK);
        self.text("×", (W - 18, 6, 12, 14), bold, INK);
        self.center("2D", l.tabs[0], bold, INK);
        self.center("3D", l.tabs[1], bold, INK);
        self.center("Người", l.kinds[0], font, INK);
        self.center("Thú cưng", l.kinds[1], font, INK);
        self.text(STEP1, l.step1, bold, INK);
        let pr = l.prompt;
        self.text(prompt(st.three_d, st.human), (pr.0 + 4, pr.1 + 4, pr.2 - 8, pr.3 - 6), small, INK);
        let copied = st.copied.is_some_and(|t| t.elapsed() < Duration::from_secs(2));
        let c = l.copy;
        self.center(if copied { "ĐÃ CHÉP!" } else { "SAO CHÉP" }, (c.0, c.1, c.2, c.3 - 2), bold, INK);
        self.text(if st.three_d { NOTE_3D } else { NOTE_2D }, l.note, font, SOFT);
        self.text(STEP2, l.step2, bold, INK);
        for (r, s) in [(l.chatgpt, "ChatGPT"), (l.gemini, "Gemini")] {
            self.center(s, (r.0, r.1, r.2, r.3 - 2), bold, INK);
        }
        self.text(STEP3, l.step3, bold, INK);
        let pk = l.pick;
        self.center("4. CHỌN ẢNH ĐÃ TẢI VÀ NHẬP VÀO MPETS", (pk.0, pk.1, pk.2, pk.3 - 2), bold, INK);

        let p = self.p as usize;
        let (ww, wh) = (W as usize * p, h as usize * p);
        let low: Vec<u32> = self.dib.buffer()[..(W * h) as usize].iter().map(|c| c | 0xFF00_0000).collect();
        let logo = self.logo.clone();
        let buf = self.win.buffer();
        for y in 0..wh {
            let src = &low[(y / p) * W as usize..];
            for (x, o) in buf[y * ww..(y + 1) * ww].iter_mut().enumerate() {
                *o = src[x / p];
            }
        }
        for (cx, cy) in [(0, 0), (W - 1, 0), (0, h - 1), (W - 1, h - 1)] {
            for yy in 0..p {
                for xx in 0..p {
                    buf[(cy as usize * p + yy) * ww + cx as usize * p + xx] = 0;
                }
            }
        }
        blend(buf, ww, &logo, 8 * p, 4 * p);
    }
}

/// The "create a character with AI" window. Returns the downloaded image the user picked.
pub fn run(human: bool) -> Option<Request> {
    run_tab(human, false)
}

fn run_tab(human: bool, three_d: bool) -> Option<Request> {
    let dib = Dib::new(W, MAX_H);
    let f = Fonts {
        font: win::pixel_font(10, false),
        small: win::pixel_font(9, false),
        bold: win::pixel_font(10, true),
        big: win::pixel_font(15, true),
    };
    let lay = Layout::new(dib.dc(), &f);
    let p = fit_scale(W, lay.h);
    let area = win::work_area();
    let (sw, sh) = (W * p, lay.h * p);
    let (mut wx, mut wy) = ((area.left + area.right - sw) / 2, (area.top + area.bottom - sh) / 2);
    let mut window = PetWindow::create(WinKind::Menu);
    window.resize(sw, sh);
    let hwnd = window.hwnd as usize;
    let logo = Character::cat(0).mini(Key::Happy, 28 * p as usize);
    let mut ui = Ui { win: window, dib, p, f, lay, logo };
    let mut st = State { three_d, human, copied: None };
    let mut others = Vec::new();
    let mut drag: Option<(f32, f32)> = None;
    let mut hover = None;
    let mut dirty = true;
    let mut shown = false;
    let result = loop {
        if !win::pump() {
            win::post_quit();
            break None;
        }
        let c = win::cursor();
        let (ux, uy) = ((c.0 as i32 - wx).div_euclid(p), (c.1 as i32 - wy).div_euclid(p));
        let mut done = None;
        for ev in win::take_events() {
            if ev.hwnd != hwnd {
                others.push(ev);
                continue;
            }
            dirty = true;
            match ev.kind {
                EvKind::LDown => match ui.lay.hit(ux, uy) {
                    Some(Hit::Header) => drag = Some((c.0 - wx as f32, c.1 - wy as f32)),
                    Some(Hit::Close) => done = Some(None),
                    Some(Hit::Tab(t)) => st.three_d = t,
                    Some(Hit::Kind(h)) => st.human = h,
                    Some(Hit::Copy) => {
                        if win::set_clipboard_text(prompt(st.three_d, st.human)) {
                            st.copied = Some(Instant::now());
                        }
                    }
                    Some(Hit::ChatGpt) => win::open_url(CHATGPT),
                    Some(Hit::Gemini) => win::open_url(GEMINI),
                    Some(Hit::Pick) => {
                        if let Some(path) = win::open_image_dialog(ui.win.hwnd) {
                            done = Some(Some(Request { path, three_d: st.three_d, human: st.human }));
                        }
                    }
                    None => {}
                },
                EvKind::Move => {
                    if let Some((ox, oy)) = drag {
                        wx = (c.0 - ox) as i32;
                        wy = (c.1 - oy) as i32;
                        ui.win.move_to(wx, wy);
                    }
                }
                EvKind::LUp | EvKind::CaptureLost => drag = None,
                EvKind::Escape | EvKind::Close => done = Some(None),
                _ => {}
            }
        }
        if let Some(r) = done {
            break r;
        }
        let h = ui.lay.hit(ux, uy).filter(|h| *h != Hit::Header);
        if h != hover {
            hover = h;
            dirty = true;
        }
        if st.copied.is_some_and(|t| t.elapsed() > Duration::from_secs(2)) {
            st.copied = None;
            dirty = true;
        }
        if dirty {
            dirty = false;
            ui.draw(&st, hover);
            ui.win.present(wx, wy);
            if !shown {
                shown = true;
                ui.win.activate();
            }
        }
        std::thread::sleep(Duration::from_millis(16));
    };
    for f in [ui.f.font, ui.f.small, ui.f.bold, ui.f.big] {
        win::delete_font(f);
    }
    drop(ui);
    win::requeue(others);
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fonts() -> Fonts {
        Fonts {
            font: win::pixel_font(10, false),
            small: win::pixel_font(9, false),
            bold: win::pixel_font(10, true),
            big: win::pixel_font(15, true),
        }
    }

    #[test]
    fn layout_keeps_every_block_apart_and_reachable() {
        let dib = Dib::new(W, MAX_H);
        let l = Layout::new(dib.dc(), &fonts());
        // Top to bottom without overlaps.
        let blocks = [l.step1, l.prompt, l.note, l.step2, l.chatgpt, l.step3, l.pick];
        for w in blocks.windows(2) {
            assert!(w[0].1 + w[0].3 <= w[1].1, "{:?} overlaps {:?}", w[0], w[1]);
        }
        assert!(l.copy.1 + l.copy.3 <= l.step2.1);
        assert!(l.pick.1 + l.pick.3 < l.h);
        for (r, h) in [(l.copy, Hit::Copy), (l.chatgpt, Hit::ChatGpt), (l.gemini, Hit::Gemini), (l.pick, Hit::Pick)] {
            assert_eq!(l.hit(r.0 + r.2 / 2, r.1 + r.3 / 2), Some(h));
        }
        assert_eq!(l.hit(l.tabs[1].0 + 5, l.tabs[1].1 + 5), Some(Hit::Tab(true)));
        assert_eq!(l.hit(l.kinds[1].0 + 5, l.kinds[1].1 + 5), Some(Hit::Kind(false)));
    }

    /// Screenshots of both tabs: `MPETS_PREVIEW=dir cargo test import_live -- --ignored`
    #[test]
    #[ignore]
    fn import_live() {
        let dir = std::env::var("MPETS_PREVIEW").expect("MPETS_PREVIEW");
        unsafe {
            windows_sys::Win32::UI::HiDpi::SetProcessDpiAwarenessContext(
                windows_sys::Win32::UI::HiDpi::DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
            );
        }
        let dib = Dib::new(W, MAX_H);
        let h = Layout::new(dib.dc(), &fonts()).h;
        for (name, three_d) in [("import_2d", false), ("import_3d", true)] {
            let dir = dir.clone();
            let shot = std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(1200));
                let area = win::work_area();
                let p = fit_scale(W, h);
                let (sw, sh) = (W * p, h * p);
                let (x, y) = ((area.left + area.right - sw) / 2, (area.top + area.bottom - sh) / 2);
                let r = RECT { left: x, top: y, right: x + sw, bottom: y + sh };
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
            });
            assert!(run_tab(true, three_d).is_none());
            shot.join().unwrap();
        }
    }
}
