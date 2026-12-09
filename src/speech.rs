use windows_sys::Win32::Foundation::RECT;
use windows_sys::Win32::Graphics::Gdi::HFONT;

use crate::win::{self, EvKind, PetWindow, WinKind};

/// Longest chat message the user can type.
pub const MAX_CHARS: usize = 250;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Tail {
    Down(i32),
    Left(i32),
    Right(i32),
}

#[derive(Clone, Copy)]
struct Colors {
    fill: u32,
    border: u32,
    ink: u32,
}

const PET: Colors = Colors { fill: 0xFFFFFF, border: 0x2B2233, ink: 0x2B2233 };
const USER: Colors = Colors { fill: 0xDDEBFF, border: 0x4A7BD0, ink: 0x1E3A6E };
const PLACEHOLDER: u32 = 0x8FA3C8;

/// One speech bubble window: the pet's (white) or the user's (blue).
struct Bubble {
    win: PetWindow,
    text: String,
    colors: Colors,
    life: f32,
    /// What is drawn now: tail, text, footer.
    drawn: Option<(Tail, String, String)>,
    pos: (i32, i32),
}

/// The bubble the user types into, right next to the pet.
struct Typing {
    bubble: Bubble,
    text: String,
    /// High half of a UTF-16 surrogate pair waiting for its low half.
    high: Option<u16>,
    blink: f32,
}

/// Speech bubbles around the pet; the user also types inside a bubble (no chat window).
pub struct Speech {
    font: HFONT,
    small: HFONT,
    k: f32,
    pet: Option<Bubble>,
    user: Option<Bubble>,
    typing: Option<Typing>,
    /// Seconds since anything was said or typed; the conversation ends after a while.
    quiet: f32,
}

pub enum InputAction {
    Send(String),
    Close,
}

impl Bubble {
    fn new(kind: WinKind, text: &str, colors: Colors, life: f32) -> Self {
        Bubble { win: PetWindow::create(kind), text: text.to_string(), colors, life, drawn: None, pos: (i32::MIN, 0) }
    }
}

impl Speech {
    pub fn new(k: f32) -> Self {
        Speech {
            font: win::font((14.0 * k) as i32, false),
            small: win::font((10.5 * k) as i32, false),
            k,
            pet: None,
            user: None,
            typing: None,
            quiet: 0.0,
        }
    }

    pub fn active(&self) -> bool {
        self.pet.is_some() || self.user.is_some() || self.typing.is_some()
    }

    pub fn pet_talking(&self) -> bool {
        self.pet.is_some()
    }

    fn life(text: &str) -> f32 {
        (3.0 + text.chars().count() as f32 * 0.07).clamp(4.0, 14.0)
    }

    /// The pet says something.
    pub fn say(&mut self, text: &str) {
        let life = Speech::life(text) + if self.typing.is_some() { 6.0 } else { 0.0 };
        self.pet = Some(Bubble::new(WinKind::Pet, text, PET, life));
        self.quiet = 0.0;
    }

    /// Shows what the user sent.
    pub fn user_said(&mut self, text: &str) {
        let life = Speech::life(text) + 4.0;
        self.user = Some(Bubble::new(WinKind::Overlay, text, USER, life));
        self.quiet = 0.0;
    }

    pub fn is_pet_bubble(&self, hwnd: usize) -> bool {
        self.pet.as_ref().is_some_and(|b| b.win.hwnd as usize == hwnd)
    }

    pub fn input_hwnd(&self) -> Option<usize> {
        self.typing.as_ref().map(|t| t.bubble.win.hwnd as usize)
    }

    /// Opens the bubble to type in (or focuses it again).
    pub fn open_input(&mut self) {
        if let Some(t) = &self.typing {
            t.bubble.win.activate();
            return;
        }
        let bubble = Bubble::new(WinKind::Menu, "", USER, f32::MAX);
        self.typing = Some(Typing { bubble, text: String::new(), high: None, blink: 0.0 });
        self.quiet = 0.0;
    }

    /// Keys typed into the bubble. Enter sends, Esc closes, Backspace deletes, Ctrl+V pastes.
    pub fn input_event(&mut self, kind: EvKind) -> Option<InputAction> {
        let t = self.typing.as_mut()?;
        self.quiet = 0.0;
        t.blink = 0.0;
        match kind {
            EvKind::Char(0x0D) | EvKind::InputEnter => {
                let text: String = t.text.trim().chars().take(MAX_CHARS).collect();
                if text.is_empty() {
                    return None;
                }
                t.text.clear();
                Some(InputAction::Send(text))
            }
            EvKind::Char(0x1B) | EvKind::Escape | EvKind::InputEsc => {
                self.typing = None;
                Some(InputAction::Close)
            }
            EvKind::Char(0x08) => {
                t.text.pop();
                None
            }
            EvKind::Char(0x16) => {
                if let Some(clip) = win::clipboard_text() {
                    let room = MAX_CHARS.saturating_sub(t.text.chars().count());
                    t.text.extend(clip.chars().filter(|c| !c.is_control()).take(room));
                }
                None
            }
            EvKind::Char(u) if (0xD800..0xDC00).contains(&u) => {
                t.high = Some(u);
                None
            }
            EvKind::Char(u) if u >= 0x20 => {
                let s = match t.high.take() {
                    Some(h) if (0xDC00..0xE000).contains(&u) => String::from_utf16_lossy(&[h, u]),
                    _ => String::from_utf16_lossy(&[u]),
                };
                if t.text.chars().count() < MAX_CHARS {
                    t.text.push_str(&s);
                }
                None
            }
            EvKind::LDown => {
                t.bubble.win.activate();
                None
            }
            _ => None,
        }
    }

    /// Returns true when the conversation is over (everything faded out).
    pub fn update(&mut self, dt: f32) -> bool {
        let was = self.active();
        for b in [&mut self.pet, &mut self.user] {
            if let Some(x) = b {
                x.life -= dt;
                if x.life <= 0.0 {
                    *b = None;
                }
            }
        }
        if let Some(t) = &mut self.typing {
            t.blink += dt;
        }
        self.quiet += dt;
        // An empty bubble nobody types into closes by itself.
        if self.quiet > 30.0 && self.typing.as_ref().is_some_and(|t| t.text.is_empty()) {
            self.typing = None;
        }
        was && !self.active()
    }

    /// Redraw rate while the caret blinks.
    pub fn interval(&self) -> f32 {
        if self.typing.is_some() { 0.1 } else { 1.0 }
    }

    pub fn rects(&self) -> Vec<RECT> {
        let mut v: Vec<RECT> = [&self.pet, &self.user].iter().filter_map(|b| b.as_ref().map(|b| b.win.rect())).collect();
        if let Some(t) = &self.typing {
            v.push(t.bubble.win.rect());
        }
        v
    }

    /// Places everything around the pet. `head` = top center of the pet, `side` = half its width,
    /// `area` = work area of its monitor.
    pub fn layout(&mut self, head: (f32, f32), side: f32, area: RECT) {
        let k = self.k;
        let gap = (6.0 * k) as i32;
        let (hx, hy) = (head.0.round() as i32, head.1.round() as i32);
        let side = side as i32;
        let (font, small) = (self.font, self.small);
        let edge = (14.0 * k) as i32;

        // Sizes first, so the typing and sent bubbles can share the side that fits them both.
        let mut typing_size = None;
        let mut footer = String::new();
        if let Some(t) = &mut self.typing {
            let empty = t.text.is_empty();
            let caret = if (t.blink * 2.0) as i32 % 2 == 0 { "|" } else { " " };
            let shown = if empty { format!("{caret}Nhập tin nhắn rồi nhấn Enter...") } else { format!("{}{caret}", t.text) };
            footer = format!("{}/{MAX_CHARS}  Enter: gửi · Esc: đóng", t.text.chars().count());
            t.bubble.colors = if empty { Colors { ink: PLACEHOLDER, ..USER } } else { USER };
            t.bubble.text = shown;
            typing_size = Some(t.bubble.size(font, small, k, Some(&footer)));
        }
        let user_size = self.user.as_mut().map(|b| b.size(font, small, k, None));
        let need = typing_size.map_or(0, |s| s.0).max(user_size.map_or(0, |s| s.0));
        let right_room = area.right - (hx + side + gap);
        let left_room = (hx - side - gap) - area.left;
        // Right when it fits there, else left when it fits, else the roomier side.
        let on_right = right_room >= need || (left_room < need && right_room >= left_room);
        let beside = |w: i32| {
            let x = if on_right { hx + side + gap } else { hx - side - gap - w };
            x.clamp(area.left, (area.right - w).max(area.left))
        };
        let toward = |h: i32, y: i32| {
            let ty = (hy + (24.0 * k) as i32 - y).clamp(h / 4, h * 3 / 4);
            if on_right { Tail::Left(ty) } else { Tail::Right(ty) }
        };
        let fit_y = |y: i32, h: i32| y.clamp(area.top, (area.bottom - h).max(area.top));

        // The pet's own bubble goes first, above the head. While chatting it leans away from the
        // side the chat bubbles take, so they never cover what the pet says.
        let chatting = self.typing.is_some() || self.user.is_some();
        let mut said: Option<RECT> = None;
        if let Some(b) = &mut self.pet {
            let (w, h) = b.size(font, small, k, None);
            let lean = if !chatting {
                hx - w / 2
            } else if on_right {
                hx + 2 * edge - w
            } else {
                hx - 2 * edge
            };
            let x = lean.clamp(area.left, (area.right - w).max(area.left));
            let above = hy - h - gap;
            let (x, y, tail) = if above >= area.top {
                (x, above, Tail::Down((hx - x).clamp(edge, (w - edge).max(edge))))
            } else {
                // No room above: beside the head on the roomier side (away from the typing
                // bubble when there is one), pointing at it.
                let r = area.right - (hx + side + gap);
                let l = (hx - side - gap) - area.left;
                let right = if chatting { !on_right && r >= w || l < w && r >= l } else { r >= w || r >= l };
                let y = fit_y(hy, h);
                if right {
                    ((hx + side + gap).min(area.right - w), y, Tail::Left(edge))
                } else {
                    ((hx - side - gap - w).max(area.left), y, Tail::Right(edge))
                }
            };
            b.show(font, small, k, tail, x, y, None);
            said = Some(RECT { left: x, top: y, right: x + w, bottom: y + h });
        }
        // Moves a chat bubble down below the pet's bubble when the two would overlap.
        let clear = |x: i32, y: i32, w: i32, h: i32| -> i32 {
            match said {
                Some(r) if x < r.right && x + w > r.left && y < r.bottom + gap && y + h > r.top - gap => fit_y(r.bottom + gap, h),
                _ => y,
            }
        };

        // The typing bubble beside the pet at head height; the sent message above it, or below
        // when the screen top is too close.
        let mut stack = (hy + (40.0 * k) as i32, hy + (40.0 * k) as i32);
        if let (Some(t), Some((w, h))) = (&mut self.typing, typing_size) {
            let x = beside(w);
            let y = clear(x, fit_y(hy, h), w, h);
            stack = (y, y + h);
            let first = t.bubble.drawn.is_none();
            t.bubble.show(font, small, k, toward(h, y), x, y, Some(&footer));
            if first {
                t.bubble.win.activate();
            }
        }
        if let (Some(b), Some((w, h))) = (&mut self.user, user_size) {
            let x = beside(w);
            let above = stack.0 - h - gap;
            let free = |y: i32| said.is_none_or(|r| !(x < r.right && x + w > r.left && y < r.bottom + gap && y + h > r.top - gap));
            let y = if above >= area.top && free(above) { above } else { fit_y(stack.1 + gap, h) };
            b.show(font, small, k, toward(h, y), x, y, None);
        }
    }

    pub fn raise(&self) {
        for b in [&self.pet, &self.user].into_iter().flatten() {
            b.win.keep_on_top();
        }
        if let Some(t) = &self.typing {
            t.bubble.win.keep_on_top();
        }
    }
}

impl Drop for Speech {
    fn drop(&mut self) {
        win::delete_font(self.font);
        win::delete_font(self.small);
    }
}

impl Bubble {
    fn text_size(&self, font: HFONT, k: f32) -> (i32, i32) {
        let (w, h) = win::measure_text(self.win.dc(), font, &self.text, (230.0 * k) as i32);
        (w.max((40.0 * k) as i32), h)
    }

    /// Window size including padding, footer line and tail (same for every tail direction).
    fn size(&self, font: HFONT, small: HFONT, k: f32, footer: Option<&str>) -> (i32, i32) {
        let (mut tw, mut th) = self.text_size(font, k);
        if let Some(f) = footer {
            let (fw, fh) = win::measure_text(self.win.dc(), small, f, (400.0 * k) as i32);
            tw = tw.max(fw);
            th += fh + (3.0 * k) as i32;
        }
        let (pad, tail) = ((10.0 * k) as i32, (9.0 * k) as i32);
        (tw + 2 * pad + tail, th + 2 * pad + tail)
    }

    /// Draws (only when something changed) and moves the window.
    #[allow(clippy::too_many_arguments)]
    fn show(&mut self, font: HFONT, small: HFONT, k: f32, tail: Tail, x: i32, y: i32, footer: Option<&str>) {
        let state = (tail, self.text.clone(), footer.unwrap_or("").to_string());
        if self.drawn.as_ref() != Some(&state) {
            self.draw(font, small, k, tail, footer);
            self.drawn = Some(state);
            self.win.present(x, y);
            self.pos = (x, y);
        } else if self.pos != (x, y) {
            self.win.move_to(x, y);
            self.pos = (x, y);
        }
    }

    fn draw(&mut self, font: HFONT, small: HFONT, k: f32, tail: Tail, footer: Option<&str>) {
        let (tw, th) = self.text_size(font, k);
        let (w, h) = self.size(font, small, k, footer);
        let (pad, tl) = ((10.0 * k) as i32, (9.0 * k) as i32);
        if self.win.w != w || self.win.h != h {
            self.win.resize(w, h);
        }
        // Body rectangle inside the window, leaving room for the tail.
        let (bx0, by0, bx1, by1) = match tail {
            Tail::Down(_) => (tl / 2, 0, w - tl / 2, h - tl),
            Tail::Left(_) => (tl, tl / 2, w, h - tl / 2),
            Tail::Right(_) => (0, tl / 2, w - tl, h - tl / 2),
        };
        let Colors { fill, border, ink } = self.colors;
        let rad = 10.0 * k;
        let bw = (1.5 * k).max(1.0);
        let px = |rgb: u32, a: f32| {
            let a = (a.clamp(0.0, 1.0) * 255.0) as u32;
            let m = |s: u32| ((rgb >> s) & 0xFF) * a / 255;
            a << 24 | m(16) << 16 | m(8) << 8 | m(0)
        };
        let (wu, hu) = (w as usize, h as usize);
        let mut inside = vec![false; wu * hu];
        {
            let buf = self.win.buffer();
            buf.fill(0);
            for y in 0..h {
                for x in 0..w {
                    let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
                    // Signed distance to the rounded body rectangle.
                    let qx = (fx - (bx0 + bx1) as f32 / 2.0).abs() - ((bx1 - bx0) as f32 / 2.0 - rad);
                    let qy = (fy - (by0 + by1) as f32 / 2.0).abs() - ((by1 - by0) as f32 / 2.0 - rad);
                    let d = qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - rad;
                    // Distance to the tail triangle edges (negative inside).
                    let t = match tail {
                        Tail::Down(tx) => tri(fx, fy, (tx as f32 - 7.0 * k, by1 as f32 - 2.0), (tx as f32 + 7.0 * k, by1 as f32 - 2.0), (tx as f32, h as f32)),
                        Tail::Left(ty) => tri(fx, fy, (bx0 as f32 + 2.0, ty as f32 - 7.0 * k), (bx0 as f32 + 2.0, ty as f32 + 7.0 * k), (0.0, ty as f32)),
                        Tail::Right(ty) => tri(fx, fy, (bx1 as f32 - 2.0, ty as f32 - 7.0 * k), (bx1 as f32 - 2.0, ty as f32 + 7.0 * k), (w as f32, ty as f32)),
                    };
                    let d = d.min(t);
                    let i = y as usize * wu + x as usize;
                    if d < -bw {
                        buf[i] = px(fill, 1.0);
                        inside[i] = true;
                    } else if d < 0.0 {
                        buf[i] = px(border, 1.0);
                        inside[i] = true;
                    } else if d < 1.0 {
                        buf[i] = px(border, 1.0 - d);
                    }
                }
            }
        }
        let (ox, oy) = (bx0 + pad, by0 + pad);
        win::draw_text(self.win.dc(), font, &self.text, RECT { left: ox, top: oy, right: ox + tw + 1, bottom: oy + th + 1 }, ink);
        if let Some(f) = footer {
            let fy = oy + th + (3.0 * k) as i32;
            win::draw_text(self.win.dc(), small, f, RECT { left: ox, top: fy, right: bx1 - pad / 2, bottom: by1 }, PLACEHOLDER);
        }
        // GDI clears the alpha byte of the pixels it draws; the body is opaque, so restore it.
        let buf = self.win.buffer();
        for (c, &ins) in buf.iter_mut().zip(&inside) {
            if ins {
                *c |= 0xFF00_0000;
            }
        }
    }
}

/// Signed distance-like value for a triangle: negative inside (approximate, enough for 1px edges).
fn tri(x: f32, y: f32, a: (f32, f32), b: (f32, f32), c: (f32, f32)) -> f32 {
    let edge = |p: (f32, f32), q: (f32, f32), o: (f32, f32)| {
        let (ex, ey) = (q.0 - p.0, q.1 - p.1);
        let len = ex.hypot(ey).max(1e-3);
        let side = |px: f32, py: f32| (ex * (py - p.1) - ey * (px - p.0)) / len;
        // Orient so that the opposite vertex is on the negative side.
        if side(o.0, o.1) > 0.0 { -side(x, y) } else { side(x, y) }
    };
    edge(a, b, c).max(edge(b, c, a)).max(edge(c, a, b))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn triangle_inside_is_negative() {
        let (a, b, c) = ((0.0, 0.0), (10.0, 0.0), (5.0, 10.0));
        assert!(tri(5.0, 3.0, a, b, c) < 0.0);
        assert!(tri(5.0, -3.0, a, b, c) > 0.0);
        assert!(tri(20.0, 5.0, a, b, c) > 0.0);
    }

    #[test]
    fn typing_edits_text() {
        let mut sp = Speech::new(1.0);
        sp.open_input();
        for c in "Chào em 😀".encode_utf16() {
            sp.input_event(EvKind::Char(c));
        }
        sp.input_event(EvKind::Char(0x08));
        sp.input_event(EvKind::Char(0x08));
        match sp.input_event(EvKind::Char(0x0D)) {
            Some(InputAction::Send(t)) => assert_eq!(t, "Chào em"),
            _ => panic!("enter should send"),
        }
        assert!(matches!(sp.input_event(EvKind::Char(0x1B)), Some(InputAction::Close)));
        assert!(!sp.active());
    }
}

#[cfg(test)]
mod preview {
    use super::*;

    /// Renders bubbles: `MPETS_PREVIEW=dir cargo test speech_preview -- --ignored`
    #[test]
    #[ignore]
    fn speech_preview() {
        let dir = std::env::var("MPETS_PREVIEW").expect("MPETS_PREVIEW");
        let sp = Speech::new(1.5);
        let mut shots = Vec::new();
        let foot = "18/250  Enter: gửi · Esc: đóng";
        for (text, colors, tail, footer) in [
            ("Chủ nhân ơi, hôm nay chủ nhân có mệt không?", PET, Tail::Down(60), None),
            ("|Nhập tin nhắn rồi nhấn Enter...", Colors { ink: PLACEHOLDER, ..USER }, Tail::Left(30), Some(foot)),
            ("Hôm nay anh hơi buồn :(|", USER, Tail::Left(30), Some(foot)),
        ] {
            let mut b = Bubble::new(WinKind::Overlay, text, colors, 5.0);
            b.draw(sp.font, sp.small, sp.k, tail, footer);
            let (w, h) = (b.win.w as usize, b.win.h as usize);
            shots.push((w, h, b.win.buffer().to_vec()));
        }
        let (tw, th) = (shots.iter().map(|s| s.0 + 20).sum::<usize>(), shots.iter().map(|s| s.1).max().unwrap() + 20);
        let mut img = image::RgbaImage::from_pixel(tw as u32, th as u32, image::Rgba([120, 160, 120, 255]));
        let mut ox = 10;
        for (w, h, px) in shots {
            for y in 0..h {
                for x in 0..w {
                    let c = px[y * w + x];
                    let a = c >> 24;
                    let bg = img.get_pixel((ox + x) as u32, (10 + y) as u32).0;
                    let m = |s: u32, b: u8| (((c >> s) & 0xFF) + b as u32 * (255 - a) / 255).min(255) as u8;
                    img.put_pixel((ox + x) as u32, (10 + y) as u32, image::Rgba([m(16, bg[0]), m(8, bg[1]), m(0, bg[2]), 255]));
                }
            }
            ox += w + 20;
        }
        img.save(format!("{dir}/speech.png")).unwrap();
    }
}
