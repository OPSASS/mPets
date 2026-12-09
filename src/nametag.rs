use windows_sys::Win32::Foundation::RECT;
use windows_sys::Win32::Graphics::Gdi::HFONT;

use crate::win::{self, PetWindow, WinKind};

/// A small rounded label with a pet's name, floating above it (pets visiting from other computers).
pub struct NameTag {
    win: PetWindow,
    font: HFONT,
    pos: (i32, i32),
}

impl NameTag {
    pub fn new(text: &str, color: u32, k: f32) -> Self {
        let font = win::font((12.0 * k) as i32, true);
        let mut win = PetWindow::create(WinKind::Overlay);
        win.resize(4, 4);
        let (tw, th) = win::measure_text(win.dc(), font, text, 1000);
        let pad = (7.0 * k) as i32;
        let h = th + (5.0 * k) as i32;
        // At least as wide as tall, so a one-letter name still makes a round tag.
        let w = (tw + 2 * pad).max(h);
        win.resize(w, h);
        let r = h as f32 / 2.0;
        let mut inside = vec![false; (w * h) as usize];
        {
            let buf = win.buffer();
            for y in 0..h {
                for x in 0..w {
                    let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
                    let cx = fx.clamp(r, w as f32 - r);
                    let d = ((fx - cx).powi(2) + (fy - r).powi(2)).sqrt() - (r - 0.5);
                    let a = (0.5 - d).clamp(0.0, 1.0);
                    let i = (y * w + x) as usize;
                    let m = |s: u32| (((color >> s) & 0xFF) as f32 * a) as u32;
                    buf[i] = ((a * 255.0) as u32) << 24 | m(16) << 16 | m(8) << 8 | m(0);
                    inside[i] = a >= 1.0;
                }
            }
        }
        win::draw_text(win.dc(), font, text, RECT { left: pad, top: (h - th) / 2, right: pad + tw + 1, bottom: h }, 0xFFFFFF);
        // GDI clears the alpha byte of the pixels it draws: restore it inside the pill.
        for (c, &ins) in win.buffer().iter_mut().zip(&inside) {
            if ins {
                *c |= 0xFF00_0000;
            }
        }
        NameTag { win, font, pos: (i32::MIN, 0) }
    }

    /// Centers the label on `cx` with its bottom at `bottom` (screen px).
    pub fn place(&mut self, cx: f32, bottom: f32) {
        self.place_top(cx, bottom - self.win.h as f32);
    }

    /// Shows or hides the label; shown again, it is drawn at its next place.
    pub fn show(&mut self, on: bool) {
        self.win.set_visible(on);
        if !on {
            self.pos = (i32::MIN, 0);
        }
    }

    /// Centers the label on `cx` with its top at `top`.
    pub fn place_top(&mut self, cx: f32, top: f32) {
        let p = (cx as i32 - self.win.w / 2, top as i32);
        if p != self.pos {
            self.pos = p;
            self.win.present(p.0, p.1);
        }
    }
}

impl Drop for NameTag {
    fn drop(&mut self) {
        win::delete_font(self.font);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_one_letter_or_empty_name_still_makes_a_tag() {
        for name in ["A", "", "Mi"] {
            let _ = NameTag::new(name, 0x8E6BD9, 1.0);
        }
    }
}
