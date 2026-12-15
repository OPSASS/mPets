use std::path::PathBuf;
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::RECT;
use windows_sys::Win32::Graphics::Gdi::{HDC, HFONT};

use crate::character::{Character, Key};
use crate::mods::Base;
use crate::setup::{blend, BG, GREEN, GREEN_D, INK, PINK, PINK_D, PINK_L, RED, SKY, SKY_D, SOFT, WHITE, YELLOW, YELLOW_D};
use crate::tabs::{Switch, Tab, TabRow};
use crate::win::{self, Dib, EvKind, PetWindow, WinKind};

/// What the user picked in the import window.
pub struct Request {
    pub path: PathBuf,
    /// The image is a turnaround sheet with 4 or 8 views.
    pub three_d: bool,
    pub human: bool,
    /// A whole pose sheet of this built-in figure, redrawn by an AI over its template.
    pub sheet: Option<Base>,
}

/// Window width in pixel-art units; the height follows the content.
const W: i32 = 340;
/// Canvas height in units (the window uses only what the layout needs).
const MAX_H: i32 = 600;
const CHATGPT: &str = "https://chatgpt.com/";
const GEMINI: &str = "https://gemini.google.com/app";

const SHEET: &str = "8 views, in two rows of four. Top row, left to right: 1) facing the viewer, 2) three-quarter view turned to face the right side of the image, 3) side view facing right, 4) three-quarter back view facing away to the right. Bottom row, left to right: 5) back view, 6) three-quarter back view facing away to the left, 7) side view facing left, 8) three-quarter view turned to face the left side of the image. Same standing pose and same size in every view";
const PLAIN: &str = "Plain pure white background, no shadow, no text";
/// Pose rules the photo rig relies on to find the arms, legs and eyes.
const POSE_HUMAN: &str = "Pose rules, follow them exactly because the app cuts the arms, legs and eyes out of this picture to animate them: stand straight in a relaxed A-pose, both arms hanging down about 20 degrees out from the body, with a clear gap of background between each arm and the body all the way from the armpit to the hand (wherever the view shows it); hands empty and open, not touching the body or clothes, not in pockets, not crossed; legs straight and slightly apart with a clear gap of background between them from the crotch to the feet; feet flat on the ground; both eyes open, clearly visible and looking forward, mouth closed or a small smile; no props, no bag, no hat or glasses or hair covering the eyes, no long coat, cape, dress or skirt hiding the legs, sleeves not wider than the arms";
const POSE_PET: &str = "Pose rules, follow them exactly because the app cuts the legs, tail and eyes out of this picture to animate them: stand calmly on all four legs, legs straight and every leg visible with a clear gap of background between the legs and under the belly; tail clearly visible and held away from the body and legs; both eyes open, clearly visible, mouth closed; no clothes, no collar tags, no toys or props, fur not hiding the legs or eyes";

/// The image prompt for the chosen view count, subject and style (chibi or true-to-life proportions).
fn prompt(three_d: bool, human: bool, real: bool) -> String {
    let look = if human { "make the character look like the person in it" } else { "make it look like the pet in it" };
    let pose = if human { POSE_HUMAN } else { POSE_PET };
    match (three_d, real) {
        (false, false) => {
            let who = if human {
                "a chibi person with a big head and a small body, standing in side view, facing right. Whole body visible from head to feet, arms relaxed and slightly away from the body, legs slightly apart"
            } else {
                "a chibi pet animal with a big round head and a small body, standing on its legs in side view, facing right. Whole body visible including tail and paws"
            };
            format!("Draw one full-body character in cute chibi pixel-art game sprite style: {who}. {pose}. {PLAIN}, no other objects, the character centered. If I attached a photo, {look}.")
        }
        (false, true) => {
            let who = if human {
                "a person with realistic, true-to-life body proportions (not chibi, normal head size), standing in side view, facing right. Whole body visible from head to feet, arms relaxed and slightly away from the body, legs slightly apart"
            } else {
                "a pet animal with realistic, true-to-life anatomy and proportions (not chibi), standing on its legs in side view, facing right. Whole body visible including tail and paws"
            };
            format!("Draw one full-body character in detailed realistic pixel-art game sprite style with soft shading: {who}. {pose}. {PLAIN}, no other objects, the character centered. If I attached a photo, {look}.")
        }
        (true, real) => {
            let style = match (real, human) {
                (false, true) => "one cute chibi 3D person (big head, small body)",
                (false, false) => "one cute chibi 3D pet animal (big round head, small body)",
                (true, true) => "one realistic 3D person with true-to-life adult body proportions (not chibi, normal head size), lifelike detail",
                (true, false) => "one realistic 3D pet animal with true-to-life anatomy and proportions (not chibi), lifelike fur detail",
            };
            let body = if human { "arms held a little away from the body, whole body visible" } else { "whole body visible including tail and paws" };
            format!("Make a character turnaround sheet of {style} with {SHEET}, {body}, clear empty space between all views. {pose}, exactly the same pose in all 8 views. {PLAIN}, no labels or numbers. If I attached a photo, {look}.")
        }
    }
}

/// Asks an AI image tool to redraw a figure's pose sheet (attached) as the user's own character.
fn sheet_prompt(base: Base) -> String {
    let who = base.english();
    let (n, rows) = (crate::character::KEY_COUNT, crate::character::SHEET_ROWS.len());
    format!(
        "I attached a pixel-art sprite sheet of a {who} in {n} poses, laid out in {rows} rows, one movement per row, its poses going left to right after an empty space on the left. Redraw this whole sheet as my own {who} character. If I attached another photo, make the character look like it. Keep exactly the same rows and the same number of poses in each row, in the same order and place, and keep the same pose, size and facing direction in every cell, each figure standing on the bottom of its cell. Pixel-art game sprite style with a dark outline and the same proportions as the sheet. Every pose separate, with white space around it. Plain pure white background, no grid lines, no text, no numbers, no shadows."
    )
}

/// Saves `base`'s pose sheet, made big on white for AI tools, in the user's Downloads folder
/// and shows it in Explorer.
fn save_sample(base: Base) -> Result<std::path::PathBuf, String> {
    let downloads = std::env::var_os("USERPROFILE").map(|h| PathBuf::from(h).join("Downloads")).filter(|d| d.is_dir()).unwrap_or_else(crate::config::data_dir);
    let path = downloads.join(format!("mpets-mau-{}.png", base.file()));
    crate::builder::pose_sheet_for_ai(&base.template(), 4).save(&path).map_err(|e| format!("Không lưu được ảnh mẫu: {e}"))?;
    let _ = std::process::Command::new("explorer").arg(format!("/select,{}", path.display())).spawn();
    Ok(path)
}

const STEP1: &str = "1. Chép câu lệnh (prompt) cho AI:";
const STEP1_SHEET: &str = "1. Tải ảnh mẫu dáng và chép câu lệnh cho AI:";
const STEP2_SHEET: &str = "2. Mở trang tạo ảnh, đính kèm ảnh mẫu vừa tải (thêm ảnh thật nếu muốn giống), dán câu lệnh (Ctrl+V) rồi gửi.";
const NOTE_SHEET: &str = "AI vẽ lại 85 dáng theo ảnh mẫu, giữ đúng các hàng, mỗi hàng một tư thế, trên nền trắng. Ô nào vẽ hỏng thì tô trắng, MPets lấy dáng gần nhất của nhân vật cho ô đó.";
const STEP2: &str = "2. Mở trang tạo ảnh, dán câu lệnh (Ctrl+V) rồi gửi. Gửi kèm ảnh thật để giống hơn.";
const STEP3: &str = "3. AI vẽ xong: bấm vào ảnh rồi nút Tải xuống (hoặc chuột phải → Lưu ảnh) để lưu về máy.";
const NOTE_2D: &str = "Ảnh cần 1 nhân vật đứng nghiêng, nền trắng. Dáng chuẩn: tay buông hở khỏi thân, hai chân hơi dang, mắt mở, không cầm đồ.";
const NOTE_3D: &str = "Ảnh cần 8 góc nhìn, 2 hàng x 4. Dáng chuẩn: tay buông hở khỏi thân, hai chân hơi dang, mắt mở, không cầm đồ.";

type Rect = (i32, i32, i32, i32);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Hit {
    Tab(u8),
    Base(usize),
    Sample,
    Kind(bool),
    Style(bool),
    Copy,
    ChatGpt,
    Gemini,
    Pick,
    Close,
    Header,
}

/// Positions of everything, worked out from the measured text so nothing overlaps or is cut.
struct Layout {
    tabs: [Rect; 3],
    bases: [Rect; 7],
    sample: Rect,
    kinds: [Rect; 2],
    styles: [Rect; 2],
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
    /// The layout at most `max_h` units tall: the prompt box shrinks (and scrolls) to fit.
    fn new(dc: HDC, f: &Fonts, max_h: i32) -> Self {
        let lay = Layout::with_prompt(dc, f, None);
        if lay.h <= max_h {
            return lay;
        }
        Layout::with_prompt(dc, f, Some((lay.prompt.3 - (lay.h - max_h)).max(60)))
    }

    fn with_prompt(dc: HDC, f: &Fonts, cap: Option<i32>) -> Self {
        let tall = |s: &str, font: HFONT, w: i32| win::measure_text(dc, font, s, w).1;
        let full = W - 24;
        let tabs = [(12, 44, 42, 18), (58, 44, 42, 18), (104, 44, 84, 18)];
        let bases = std::array::from_fn(|i| (12 + i as i32 * 45, 66, 43, 18));
        let kinds = [(196, 44, 64, 18), (264, 44, 64, 18)];
        let styles = [(196, 66, 64, 18), (264, 66, 64, 18)];
        let mut y = 92;
        let step1 = (12, y, full, tall(STEP1, f.bold, full).max(tall(STEP1_SHEET, f.bold, full)));
        y += step1.3 + 3;
        let text_w = full - 8;
        let sheets = Base::ALL.iter().map(|&b| tall(&sheet_prompt(b), f.small, text_w));
        let full_h = (0..8).map(|i| tall(&prompt(i & 1 != 0, i & 2 != 0, i & 4 != 0), f.small, text_w)).chain(sheets).max().unwrap_or(60) + 8;
        let prompt_h = cap.map_or(full_h, |c| c.min(full_h));
        let prompt = (12, y, full, prompt_h);
        y += prompt_h + 6;
        let copy = (W - 104, y, 92, 18);
        let sample = (W - 104, y + 22, 92, 18);
        let note_w = copy.0 - 16;
        let note_h = [NOTE_2D, NOTE_3D, NOTE_SHEET].iter().map(|n| tall(n, f.font, note_w)).max().unwrap_or(0);
        let note = (12, y, note_w, note_h);
        y += note_h.max(sample.1 + sample.3 + 2 - y) + 8;
        let step2 = (12, y, full, tall(STEP2, f.bold, full).max(tall(STEP2_SHEET, f.bold, full)));
        y += step2.3 + 4;
        let chatgpt = (12, y, 96, 20);
        let gemini = (114, y, 96, 20);
        y += 20 + 10;
        let step3 = (12, y, full, tall(STEP3, f.bold, full));
        y += step3.3 + 8;
        let pick = (12, y, full, 24);
        let h = (y + 24 + 12).min(MAX_H);
        Layout { tabs, bases, sample, kinds, styles, step1, prompt, note, copy, step2, chatgpt, gemini, step3, pick, h }
    }

    /// What is under (x, y); `sheet` = the pose sheet tab is open, which has its own controls.
    fn hit(&self, x: i32, y: i32, sheet: bool) -> Option<Hit> {
        if inside((W - 22, 7, 15, 15), x, y) {
            return Some(Hit::Close);
        }
        if (0..38).contains(&y) {
            return Some(Hit::Header);
        }
        for (i, r) in self.tabs.iter().enumerate() {
            if inside(*r, x, y) {
                return Some(Hit::Tab(i as u8));
            }
        }
        if sheet {
            if let Some(i) = self.bases.iter().position(|r| inside(*r, x, y)) {
                return Some(Hit::Base(i));
            }
            if inside(self.sample, x, y) {
                return Some(Hit::Sample);
            }
            return [(self.copy, Hit::Copy), (self.chatgpt, Hit::ChatGpt), (self.gemini, Hit::Gemini), (self.pick, Hit::Pick)]
                .into_iter()
                .find(|(r, _)| inside(*r, x, y))
                .map(|(_, h)| h);
        }
        for (i, r) in self.kinds.iter().enumerate() {
            if inside(*r, x, y) {
                return Some(Hit::Kind(i == 0));
            }
        }
        for (i, r) in self.styles.iter().enumerate() {
            if inside(*r, x, y) {
                return Some(Hit::Style(i == 1));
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
    /// The row of tabs, when opened as one of the tabbed windows.
    tabs: Option<TabRow>,
    tab_hover: Option<Tab>,
}

struct State {
    three_d: bool,
    /// The pose sheet tab is open (`base` picks the figure).
    sheet: bool,
    base: usize,
    human: bool,
    real: bool,
    copied: Option<Instant>,
    saved: Option<Instant>,
    /// How far the prompt is scrolled up, in units.
    scroll: i32,
}

impl State {
    fn prompt(&self) -> String {
        if self.sheet { sheet_prompt(Base::ALL[self.base]) } else { prompt(self.three_d, self.human, self.real) }
    }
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

    /// Units of the current prompt hidden below its box.
    fn prompt_overflow(&self, st: &State) -> i32 {
        let pr = self.lay.prompt;
        let tall = win::measure_text(self.dib.dc(), self.f.small, &st.prompt(), pr.2 - 14).1;
        (tall - (pr.3 - 7)).max(0)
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
            if let Some(t) = &self.tabs {
                t.paint(px, W, self.tab_hover);
            }
            for (i, r) in l.tabs.iter().enumerate() {
                let on = tab_of(st) == i;
                Ui::panel(px, *r, if on { YELLOW } else { WHITE }, INK, Some(if on { YELLOW_D } else { 0xE8D8B8 }));
            }
            if st.sheet {
                for (i, r) in l.bases.iter().enumerate() {
                    let on = st.base == i;
                    Ui::panel(px, *r, if on { SKY_D } else { WHITE }, if on { INK } else { SOFT }, None);
                }
                Ui::button(px, l.sample, PINK_L, 0xFFE0EE, PINK_D, hover == Some(Hit::Sample));
            } else {
                for (i, r) in l.kinds.iter().enumerate() {
                    let on = st.human == (i == 0);
                    Ui::panel(px, *r, if on { SKY_D } else { WHITE }, if on { INK } else { SOFT }, None);
                }
                for (i, r) in l.styles.iter().enumerate() {
                    let on = st.real == (i == 1);
                    Ui::panel(px, *r, if on { PINK_L } else { WHITE }, if on { INK } else { SOFT }, None);
                }
            }
            Ui::panel(px, l.prompt, WHITE, INK, Some(0xE8D8B8));
            Ui::button(px, l.copy, YELLOW, 0xFFE590, YELLOW_D, hover == Some(Hit::Copy));
            Ui::button(px, l.chatgpt, SKY, 0xEEF7FF, SKY_D, hover == Some(Hit::ChatGpt));
            Ui::button(px, l.gemini, SKY, 0xEEF7FF, SKY_D, hover == Some(Hit::Gemini));
            Ui::button(px, l.pick, GREEN, 0x9EF0AA, GREEN_D, hover == Some(Hit::Pick));
        }
        let (font, small, bold, big) = (self.f.font, self.f.small, self.f.bold, self.f.big);
        let l = &self.lay;
        if let Some(t) = &self.tabs {
            self.text("Nhân vật AI", (38, 2, 260, 18), big, WHITE);
            t.label(self.dib.dc(), font);
        } else {
            self.text("Tạo nhân vật bằng AI", (38, 2, 260, 18), big, WHITE);
            self.text("Nhờ ChatGPT / Gemini vẽ, rồi nhập vào MPets", (38, 19, 280, 14), font, INK);
        }
        self.text("×", (W - 18, 6, 12, 14), bold, INK);
        self.center("2D", l.tabs[0], bold, INK);
        self.center("3D", l.tabs[1], bold, INK);
        self.center("Bảng dáng", l.tabs[2], bold, INK);
        if st.sheet {
            for (r, b) in l.bases.iter().zip(Base::ALL) {
                self.center(b.label(), *r, font, INK);
            }
            let saved = st.saved.is_some_and(|t| t.elapsed() < Duration::from_secs(2));
            let s = l.sample;
            self.center(if saved { "ĐÃ LƯU!" } else { "TẢI MẪU" }, (s.0, s.1, s.2, s.3 - 2), bold, INK);
        } else {
            self.center("Người", l.kinds[0], font, INK);
            self.center("Thú cưng", l.kinds[1], font, INK);
            self.text("Kiểu nhân vật:", (100, 69, 94, 14), font, INK);
            self.center("Chibi", l.styles[0], font, INK);
            self.center("Thật", l.styles[1], font, INK);
        }
        self.text(if st.sheet { STEP1_SHEET } else { STEP1 }, l.step1, bold, INK);
        let pr = l.prompt;
        let over = self.prompt_overflow(st);
        let tw = if over > 0 { pr.2 - 14 } else { pr.2 - 8 };
        let box_ = RECT { left: pr.0 + 4, top: pr.1 + 4, right: pr.0 + 4 + tw, bottom: pr.1 + pr.3 - 3 };
        win::draw_text_scrolled(self.dib.dc(), small, &st.prompt(), box_, INK, st.scroll);
        if over > 0 {
            // A thin bar on the right shows how much is hidden and where the view is.
            let track = pr.3 - 8;
            let thumb = (track * (pr.3 - 7) / (pr.3 - 7 + over)).max(10);
            let at = (track - thumb) * st.scroll / over;
            let px = self.dib.buffer();
            Ui::rect(px, pr.0 + pr.2 - 7, pr.1 + 4, 3, track, 0xEFE3CC);
            Ui::rect(px, pr.0 + pr.2 - 7, pr.1 + 4 + at, 3, thumb, SOFT);
        }
        let copied = st.copied.is_some_and(|t| t.elapsed() < Duration::from_secs(2));
        let c = l.copy;
        self.center(if copied { "ĐÃ CHÉP!" } else { "SAO CHÉP" }, (c.0, c.1, c.2, c.3 - 2), bold, INK);
        self.text(if st.sheet { NOTE_SHEET } else if st.three_d { NOTE_3D } else { NOTE_2D }, l.note, font, SOFT);
        self.text(if st.sheet { STEP2_SHEET } else { STEP2 }, l.step2, bold, INK);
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

fn tab_of(st: &State) -> usize {
    if st.sheet {
        2
    } else {
        st.three_d as usize
    }
}

/// The "create a character with AI" window. Returns the downloaded image the user picked.
/// `base` is the figure the pose sheet tab starts on (the pet's own).
/// The window on its own (`at` None, no tabs) or as the AI tab of the tabbed windows, opened
/// where the last one was centered.
pub fn run(human: bool, base: Base, tabbed: bool, at: Option<(i32, i32)>) -> (Option<Request>, Switch) {
    run_tab(human, 0, base, tabbed, at)
}

fn run_tab(human: bool, tab: u8, base: Base, tabbed: bool, at: Option<(i32, i32)>) -> (Option<Request>, Switch) {
    let dib = Dib::new(W, MAX_H);
    let f = Fonts {
        font: win::pixel_font(10, false),
        small: win::pixel_font(9, false),
        bold: win::pixel_font(10, true),
        big: win::pixel_font(15, true),
    };
    // The same pixel size as the other windows; the prompt box gives way to fit the screen.
    let area = win::work_area();
    let p = crate::tabs::scale();
    let lay = Layout::new(dib.dc(), &f, ((area.bottom - area.top - 16) / p).min(MAX_H));
    let p = p.min(fit_scale(W, lay.h));
    let (sw, sh) = (W * p, lay.h * p);
    let (mut wx, mut wy) = crate::tabs::origin(at, sw, sh);
    let mut window = PetWindow::create(WinKind::Dialog);
    window.set_title("MPets - Nhân vật");
    window.resize(sw, sh);
    let hwnd = window.hwnd as usize;
    let logo = Character::cat(0).mini(Key::Happy, 28 * p as usize);
    let tabs = tabbed.then(|| TabRow::new(dib.dc(), f.font, 38, Tab::Ai));
    let mut ui = Ui { win: window, dib, p, f, lay, logo, tabs, tab_hover: None };
    let mut switch = None;
    let base = Base::ALL.iter().position(|&b| b == base).unwrap_or(0);
    let mut st = State { three_d: tab == 1, sheet: tab == 2, base, human, real: false, copied: None, saved: None, scroll: 0 };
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
                EvKind::LDown if ui.tabs.as_ref().and_then(|t| t.hit(ux, uy)).is_some() => {
                    switch = ui.tabs.as_ref().and_then(|t| t.hit(ux, uy)).map(|t| (t, (wx + sw / 2, wy + sh / 2)));
                    done = Some(None);
                }
                EvKind::LDown => match ui.lay.hit(ux, uy, st.sheet) {
                    Some(Hit::Header) => drag = Some((c.0 - wx as f32, c.1 - wy as f32)),
                    Some(Hit::Close) => done = Some(None),
                    Some(Hit::Tab(t)) => {
                        st.sheet = t == 2;
                        st.three_d = t == 1;
                    }
                    Some(Hit::Base(i)) => st.base = i,
                    Some(Hit::Sample) => match save_sample(Base::ALL[st.base]) {
                        Ok(_) => st.saved = Some(Instant::now()),
                        Err(e) => win::message(ui.win.hwnd, &e),
                    },
                    Some(Hit::Kind(h)) => st.human = h,
                    Some(Hit::Style(r)) => st.real = r,
                    Some(Hit::Copy) => {
                        if win::set_clipboard_text(&st.prompt()) {
                            st.copied = Some(Instant::now());
                        }
                    }
                    Some(Hit::ChatGpt) => win::open_url(CHATGPT),
                    Some(Hit::Gemini) => win::open_url(GEMINI),
                    Some(Hit::Pick) => {
                        if let Some(path) = win::open_image_dialog(ui.win.hwnd) {
                            let sheet = st.sheet.then(|| Base::ALL[st.base]);
                            done = Some(Some(Request { path, three_d: st.three_d && !st.sheet, human: st.human, sheet }));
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
                EvKind::Wheel(d) if inside(ui.lay.prompt, ux, uy) => st.scroll -= d as i32 * 30 / 120,
                EvKind::LUp | EvKind::CaptureLost => drag = None,
                EvKind::Escape | EvKind::Close => done = Some(None),
                _ => {}
            }
        }
        let over = ui.prompt_overflow(&st);
        st.scroll = st.scroll.clamp(0, over);
        if let Some(r) = done {
            break r;
        }
        let h = ui.lay.hit(ux, uy, st.sheet).filter(|h| *h != Hit::Header);
        let th = ui.tabs.as_ref().and_then(|t| t.hit(ux, uy));
        if h != hover || th != ui.tab_hover {
            hover = h;
            ui.tab_hover = th;
            dirty = true;
        }
        if st.copied.is_some_and(|t| t.elapsed() > Duration::from_secs(2)) {
            st.copied = None;
            dirty = true;
        }
        if st.saved.is_some_and(|t| t.elapsed() > Duration::from_secs(2)) {
            st.saved = None;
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
    (result, switch)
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
        let l = Layout::new(dib.dc(), &fonts(), MAX_H);
        // Top to bottom without overlaps.
        let blocks = [l.step1, l.prompt, l.note, l.step2, l.chatgpt, l.step3, l.pick];
        for w in blocks.windows(2) {
            assert!(w[0].1 + w[0].3 <= w[1].1, "{:?} overlaps {:?}", w[0], w[1]);
        }
        assert!(l.copy.1 + l.copy.3 <= l.step2.1);
        assert!(l.pick.1 + l.pick.3 < l.h);
        for sheet in [false, true] {
            for (r, h) in [(l.copy, Hit::Copy), (l.chatgpt, Hit::ChatGpt), (l.gemini, Hit::Gemini), (l.pick, Hit::Pick)] {
                assert_eq!(l.hit(r.0 + r.2 / 2, r.1 + r.3 / 2, sheet), Some(h));
            }
        }
        assert_eq!(l.hit(l.tabs[1].0 + 5, l.tabs[1].1 + 5, false), Some(Hit::Tab(1)));
        assert_eq!(l.hit(l.tabs[2].0 + 5, l.tabs[2].1 + 5, false), Some(Hit::Tab(2)));
        assert_eq!(l.hit(l.kinds[1].0 + 5, l.kinds[1].1 + 5, false), Some(Hit::Kind(false)));
        assert_eq!(l.hit(l.styles[1].0 + 5, l.styles[1].1 + 5, false), Some(Hit::Style(true)));
        assert_eq!(l.hit(l.bases[6].0 + 5, l.bases[6].1 + 5, true), Some(Hit::Base(6)));
        assert_eq!(l.hit(l.sample.0 + 5, l.sample.1 + 5, true), Some(Hit::Sample));
        assert!(l.copy.1 + l.copy.3 <= l.sample.1 && l.sample.1 + l.sample.3 <= l.step2.1);
        assert!(l.bases.iter().all(|r| r.0 + r.2 <= W - 12 && r.1 + r.3 <= l.step1.1));
        assert!(l.tabs[2].0 + l.tabs[2].2 <= l.kinds[0].0);
        assert!(l.styles[0].1 + l.styles[0].3 <= l.step1.1);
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
        let h = Layout::new(dib.dc(), &fonts(), MAX_H).h;
        for (name, tab) in [("import_2d", 0u8), ("import_3d", 1), ("import_sheet", 2)] {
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
            assert!(run_tab(true, tab, Base::ALL[2], false, None).0.is_none());
            shot.join().unwrap();
        }
    }
}
