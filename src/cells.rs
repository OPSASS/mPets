use crate::character::palette;
use crate::win::PetWindow;

/// Small premultiplied ARGB picture drawn cell by cell, then scaled up into a window.
pub struct Cells {
    pub w: i32,
    pub h: i32,
    pub px: Vec<u32>,
}

impl Cells {
    pub fn new(w: i32, h: i32) -> Self {
        Cells { w, h, px: vec![0; (w * h).max(0) as usize] }
    }

    pub fn clear(&mut self) {
        self.px.fill(0);
    }

    pub fn get(&self, x: i32, y: i32) -> u32 {
        if x < 0 || y < 0 || x >= self.w || y >= self.h { 0 } else { self.px[(y * self.w + x) as usize] }
    }

    /// Lays color `rgb` with opacity `a` (0..1) over a cell.
    pub fn blend(&mut self, x: i32, y: i32, rgb: u32, a: f32) {
        if x < 0 || y < 0 || x >= self.w || y >= self.h || a <= 0.0 {
            return;
        }
        let d = &mut self.px[(y * self.w + x) as usize];
        *d = over(*d, rgb, a);
    }

    pub fn set(&mut self, x: i32, y: i32, rgb: u32) {
        self.blend(x, y, rgb, 1.0);
    }

    pub fn fill(&mut self, x: i32, y: i32, w: i32, h: i32, rgb: u32, a: f32) {
        for yy in y..y + h {
            for xx in x..x + w {
                self.blend(xx, yy, rgb, a);
            }
        }
    }

    /// Draws art rows in the app's palette with its top left corner at (`x`, `y`).
    pub fn rows(&mut self, rows: &[&str], x: i32, y: i32, flip: bool) {
        for (j, row) in rows.iter().enumerate() {
            let n = row.len() as i32;
            for (i, c) in row.bytes().enumerate() {
                let c = palette(c);
                if c >> 24 != 0 {
                    let i = if flip { n - 1 - i as i32 } else { i as i32 };
                    self.blend(x + i, y + j as i32, c, 1.0);
                }
            }
        }
    }

    /// Fills the window with the picture, `ps` pixels per cell.
    pub fn paint(&self, win: &mut PetWindow, ps: i32) {
        let (w, h) = (self.w * ps, self.h * ps);
        if win.w != w || win.h != h {
            win.resize(w, h);
        }
        let buf = win.buffer();
        for y in 0..self.h {
            let row = (y * ps * w) as usize;
            for x in 0..self.w {
                let c = self.px[(y * self.w + x) as usize];
                let at = row + (x * ps) as usize;
                buf[at..at + ps as usize].fill(c);
            }
            for k in 1..ps as usize {
                buf.copy_within(row..row + w as usize, row + k * w as usize);
            }
        }
    }
}

/// Sleeping: a drawn Z.
pub const ZZZ: &[&str] = &["KKKKKK", "KHHHHK", "KKKHKK", ".KHKK.", "KHKKKK", "KHHHHK", "KKKKKK"];
/// Drowsy: a smaller one.
pub const ZED: &[&str] = &["HHHH", "..H.", ".H..", "HHHH"];

/// Fondness: a small heart.
pub const HEART: &[&str] = &[".R.R.", "RHRRR", "RRRRR", ".RRR.", "..R.."];

/// Color `rgb` at opacity `a` over premultiplied pixel `d`.
pub fn over(d: u32, rgb: u32, a: f32) -> u32 {
    let a = (a.min(1.0) * 255.0) as u32;
    let ch = |s: u32| ((((rgb >> s) & 0xFF) * a + ((d >> s) & 0xFF) * (255 - a)) / 255) << s;
    let alpha = (a + (d >> 24) * (255 - a) / 255).min(255);
    alpha << 24 | ch(16) | ch(8) | ch(0)
}

/// `a` turned toward `b` by `t` (0..1), channel by channel.
pub fn mix(a: u32, b: u32, t: f32) -> u32 {
    let ch = |s: u32| {
        let (p, q) = (((a >> s) & 0xFF) as f32, ((b >> s) & 0xFF) as f32);
        ((p + (q - p) * t.clamp(0.0, 1.0)) as u32) << s
    };
    0xFF00_0000 | ch(16) | ch(8) | ch(0)
}

pub fn dim(c: u32, k: f32) -> u32 {
    mix(0, c, k)
}

/// Pseudo-random value in 0..1 that is always the same for the same pair.
pub fn noise(a: i32, b: i32) -> f32 {
    let mut h = (a as u32).wrapping_mul(0x9E37_79B1) ^ (b as u32).wrapping_mul(0x85EB_CA77);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^= h >> 12;
    (h & 0xFFFF) as f32 / 65536.0
}
