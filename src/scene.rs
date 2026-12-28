use std::sync::OnceLock;

use crate::character::rows_size;
use crate::world::{self, Surface};

/// Which side of the pet a prop is drawn on.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Layer {
    Back,
    Front,
}

pub struct Part {
    pub rows: &'static [&'static str],
    /// Top-left in dots, relative to the view's top-left.
    pub x: i32,
    pub y: i32,
}

/// Drawing info for one overlay window: sprites, content key (redraw only when it changes),
/// bottom-center screen coordinates.
pub struct View {
    pub parts: Vec<Part>,
    /// Size in dots.
    pub w: usize,
    pub h: usize,
    pub key: u64,
    pub x: f32,
    pub y: f32,
    pub layer: Layer,
    /// Receives clicks (poop, lamp, gift); otherwise the window is click-through.
    pub click: bool,
    /// Screen px per dot; 0 = the props' default size.
    pub ps: f32,
}

/// Builds a view from several sprites placed around an anchor point.
pub struct Comp {
    parts: Vec<(&'static [&'static str], i32, i32)>,
    key: u64,
}

impl Comp {
    pub fn new(key: u64) -> Self {
        Comp { parts: Vec::new(), key }
    }

    /// Adds a sprite whose bottom-center sits `dx` dots right of and `dy` dots below the anchor.
    pub fn add(&mut self, rows: &'static [&'static str], dx: i32, dy: i32) -> &mut Self {
        let (w, h) = rows_size(rows);
        self.parts.push((rows, dx - w as i32 / 2, dy - h as i32));
        self.key = self.key.rotate_left(7) ^ (rows.as_ptr() as u64) ^ ((dx as u64) << 32 | (dy as u32) as u64);
        self
    }

    /// Anchor (ax, ay) on screen; `s` = screen px per dot.
    pub fn view(self, ax: f32, ay: f32, s: f32, layer: Layer) -> Option<View> {
        if self.parts.is_empty() {
            return None;
        }
        let (mut x0, mut y0, mut x1, mut y1) = (i32::MAX, i32::MAX, i32::MIN, i32::MIN);
        for &(rows, l, t) in &self.parts {
            let (w, h) = rows_size(rows);
            x0 = x0.min(l);
            y0 = y0.min(t);
            x1 = x1.max(l + w as i32);
            y1 = y1.max(t + h as i32);
        }
        let parts = self.parts.iter().map(|&(rows, l, t)| Part { rows, x: l - x0, y: t - y0 }).collect();
        Some(View {
            parts,
            w: (x1 - x0) as usize,
            h: (y1 - y0) as usize,
            key: self.key,
            x: ax + (x0 + x1) as f32 / 2.0 * s,
            y: ay + y1 as f32 * s,
            layer,
            click: false,
            ps: 0.0,
        })
    }
}

impl View {
    pub fn single(rows: &'static [&'static str], key: u32, x: f32, y: f32) -> View {
        let (w, h) = rows_size(rows);
        View {
            parts: vec![Part { rows, x: 0, y: 0 }],
            w,
            h,
            key: key as u64 | (rows.as_ptr() as u64) << 8,
            x,
            y,
            layer: Layer::Back,
            click: false,
            ps: 0.0,
        }
    }

    pub fn clickable(mut self) -> Self {
        self.click = true;
        self
    }
}

/// Pixel-art canvas used once at startup to build the larger props.
struct Canvas {
    w: usize,
    g: Vec<u8>,
}

impl Canvas {
    fn new(w: usize, h: usize) -> Self {
        Canvas { w, g: vec![b'.'; w * h] }
    }
    fn h(&self) -> usize {
        self.g.len() / self.w
    }
    fn put(&mut self, x: i32, y: i32, c: u8) -> &mut Self {
        if x >= 0 && y >= 0 && (x as usize) < self.w && (y as usize) < self.h() {
            self.g[y as usize * self.w + x as usize] = c;
        }
        self
    }
    /// Fills [x0, x1) x [y0, y1).
    fn rect(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, c: u8) -> &mut Self {
        for y in y0..y1 {
            for x in x0..x1 {
                self.put(x, y, c);
            }
        }
        self
    }
    fn blit(&mut self, x: i32, y: i32, rows: &[&str]) {
        for (j, r) in rows.iter().enumerate() {
            for (i, c) in r.bytes().enumerate() {
                if c != b'.' {
                    self.put(x + i as i32, y + j as i32, c);
                }
            }
        }
    }
    fn done(self) -> &'static [&'static str] {
        let rows: Vec<&'static str> = self
            .g
            .chunks(self.w)
            .map(|r| &*Box::leak(String::from_utf8_lossy(r).into_owned().into_boxed_str()))
            .collect();
        Box::leak(rows.into_boxed_slice())
    }
}

type Art = &'static [&'static str];

macro_rules! art {
    ($name:ident, $body:expr) => {
        fn $name() -> Art {
            static A: OnceLock<Art> = OnceLock::new();
            A.get_or_init($body)
        }
    };
}

macro_rules! arts {
    ($name:ident, $n:expr, $body:expr) => {
        fn $name(i: usize) -> Art {
            static A: OnceLock<Vec<Art>> = OnceLock::new();
            let v = A.get_or_init(|| (0..$n).map($body).collect());
            v[i.min(v.len() - 1)]
        }
    };
}

art!(chair, || {
    let mut c = Canvas::new(13, 14);
    c.rect(1, 0, 12, 9, b'd').rect(2, 1, 11, 8, b'w').rect(3, 2, 10, 7, b'.');
    c.rect(2, 9, 4, 14, b'd').rect(9, 9, 11, 14, b'd');
    c.done()
});

art!(desk, || {
    let mut c = Canvas::new(40, 7);
    c.rect(0, 0, 40, 1, b'w').rect(0, 1, 40, 2, b'd');
    c.rect(1, 2, 39, 7, b'b').rect(1, 2, 2, 7, b'd').rect(38, 2, 39, 7, b'd').rect(1, 6, 39, 7, b'd');
    c.rect(11, 3, 18, 4, b'd').put(14, 4, b'y');
    c.done()
});

arts!(laptop_back, 2, |i| {
    let mut c = Canvas::new(10, 8);
    c.rect(0, 0, 10, 7, b'g').rect(1, 1, 9, 6, b'k');
    c.rect(4, 2, 6, 4, if i == 0 { b'u' } else { b'H' });
    c.rect(0, 7, 10, 8, b'G');
    c.done()
});

art!(desk_lamp, || {
    let mut c = Canvas::new(7, 10);
    c.rect(2, 0, 5, 1, b'g').rect(1, 1, 6, 2, b'y').rect(0, 2, 7, 3, b'y');
    c.rect(1, 3, 6, 4, b'n');
    c.rect(3, 4, 4, 8, b'g').rect(1, 8, 6, 10, b'g');
    c.done()
});

art!(books, || {
    let mut c = Canvas::new(7, 4);
    c.rect(0, 0, 6, 1, b'r').rect(0, 1, 7, 2, b'U').rect(1, 2, 7, 3, b'L').rect(0, 3, 6, 4, b'v');
    c.done()
});

arts!(cup, 3, |i| {
    if i == 2 {
        // Knocked over: lying on its side in a puddle.
        let mut c = Canvas::new(9, 4);
        c.rect(0, 1, 4, 4, b'K').rect(1, 2, 3, 3, b'H').rect(3, 3, 9, 4, b'a');
        return c.done();
    }
    let mut c = Canvas::new(5, 7);
    let s = if i == 0 { 1 } else { 2 };
    c.put(s, 0, b'k');
    c.put(s + 1, 1, b'k');
    c.put(s, 2, b'k');
    c.rect(0, 3, 4, 7, b'K').rect(1, 4, 3, 6, b'H').put(4, 4, b'K');
    c.put(4, 5, b'K');
    c.done()
});

art!(tub, || {
    let mut c = Canvas::new(30, 9);
    c.rect(0, 0, 30, 6, b'H').rect(0, 0, 30, 1, b'K').rect(0, 0, 1, 6, b'K').rect(29, 0, 30, 6, b'K');
    c.rect(1, 4, 29, 6, b'k').rect(1, 6, 29, 7, b'K');
    c.put(0, 5, b'.');
    c.put(29, 5, b'.');
    // Panel down to the floor so nothing shows under the tub.
    c.rect(2, 7, 28, 9, b'k').rect(2, 8, 28, 9, b'g');
    c.rect(3, 7, 6, 9, b'y').rect(24, 7, 27, 9, b'y');
    c.done()
});

arts!(foam, 4, |i| {
    let mut c = Canvas::new(26, 3);
    for x in 0..26 {
        let h = ((x * 7 + i * 3) % 5) as i32;
        let top = if h >= 3 { 0 } else if h >= 1 { 1 } else { 2 };
        c.rect(x as i32, top, x as i32 + 1, 3, if (x + i) % 4 == 0 { b'p' } else { b'i' });
    }
    c.done()
});

arts!(curtain, 7, |i| {
    let mut c = Canvas::new(33, 20);
    c.rect(0, 0, 32, 1, b'g');
    c.rect(32, 0, 33, 5, b'g').rect(30, 5, 33, 6, b'k');
    let cw = 3 + i * 27 / 6;
    for x in 0..cw as i32 {
        if x % 3 == 0 {
            c.put(x + 1, 1, b'K');
        }
        let col = if (x / 2) % 2 == 0 { b'c' } else { b'x' };
        c.rect(x + 1, 2, x + 2, 19, col);
        c.put(x + 1, 19, b'x');
    }
    c.done()
});

art!(table, || {
    let mut c = Canvas::new(34, 8);
    for y in 0..8 {
        for x in 0..34 {
            c.put(x, y, if (x + y) % 2 == 0 { b'H' } else { b'R' });
        }
    }
    c.rect(0, 0, 34, 1, b'r');
    c.done()
});

art!(plate, || {
    let mut c = Canvas::new(12, 2);
    c.rect(0, 0, 12, 1, b'k').rect(1, 1, 11, 2, b'k');
    c.done()
});

// Food on the plate: kind 0 rice, 1 noodles, 2 salad, 3 fish; amount 2 = full, 1 = half.
arts!(food, 8, |i| {
    let (kind, half) = (i / 2, i % 2 == 1);
    let (a, b) = match kind {
        0 => (b'H', b'p'),
        1 => (b'y', b'r'),
        2 => (b'L', b'l'),
        _ => (b'U', b'B'),
    };
    let mut c = Canvas::new(10, 2);
    if half {
        c.rect(1, 1, 6, 2, a).put(3, 1, b);
    } else {
        c.rect(2, 0, 8, 1, a).rect(1, 1, 9, 2, a).put(4, 0, b).put(6, 1, b);
    }
    c.done()
});

art!(soup, || {
    let mut c = Canvas::new(6, 3);
    c.rect(0, 0, 6, 1, b'r').rect(0, 1, 6, 2, b'K').rect(1, 1, 5, 2, b'H').rect(1, 2, 5, 3, b'K');
    c.done()
});

art!(glass, || {
    let mut c = Canvas::new(3, 4);
    c.rect(0, 0, 3, 4, b'K').rect(1, 1, 2, 3, b'a').put(1, 0, b'.');
    c.done()
});

art!(chopsticks, || {
    let mut c = Canvas::new(8, 1);
    c.rect(0, 0, 8, 1, b'y');
    c.done()
});

art!(bed, || {
    let mut c = Canvas::new(40, 13);
    c.rect(2, 11, 4, 13, b'd').rect(35, 11, 37, 13, b'd');
    c.rect(1, 9, 39, 11, b'd');
    c.rect(2, 6, 37, 9, b'p').rect(2, 8, 37, 9, b'k');
    c.rect(36, 0, 40, 11, b'd').rect(37, 1, 39, 9, b'w');
    c.rect(0, 4, 3, 11, b'd').rect(1, 5, 2, 9, b'w');
    c.rect(29, 4, 36, 6, b'H').rect(29, 4, 36, 5, b'p').put(29, 5, b'k');
    c.done()
});

// Blanket pulled from the foot end; step 0 = folded at the foot, 8 = up to the chin.
arts!(blanket, 9, |i| {
    let w = 5 + i * 2;
    let mut c = Canvas::new(w, 12);
    c.rect(0, 0, w as i32, 12, b'v').rect(0, 0, w as i32, 1, b'm');
    for y in (2..12).step_by(3) {
        for x in ((y / 3 % 2) as i32 * 2..w as i32).step_by(4) {
            c.put(x, y, b'M');
        }
    }
    c.rect(w as i32 - 1, 0, w as i32, 12, b'm');
    c.done()
});

art!(nightstand, || {
    let mut c = Canvas::new(10, 9);
    c.rect(0, 0, 10, 9, b'w').rect(0, 0, 10, 1, b'd').rect(1, 4, 9, 5, b'd').put(5, 6, b'y');
    c.rect(0, 8, 10, 9, b'd');
    c.done()
});

art!(clock, || {
    let mut c = Canvas::new(5, 5);
    c.rect(0, 0, 5, 5, b'K').rect(1, 1, 4, 4, b'H').put(2, 1, b'K');
    c.put(2, 2, b'K');
    c.put(3, 2, b'r');
    c.done()
});

arts!(lamp, 2, |on| {
    let mut c = Canvas::new(9, 11);
    let shade = if on == 1 { b'n' } else { b'q' };
    c.rect(2, 0, 7, 1, shade).rect(1, 1, 8, 3, shade).rect(0, 3, 9, 4, shade);
    if on == 1 {
        c.rect(1, 1, 2, 3, b'y').rect(7, 1, 8, 3, b'y');
    }
    c.rect(4, 4, 5, 9, b'g').rect(2, 9, 7, 11, b'g');
    c.done()
});

art!(basket_back, || {
    let mut c = Canvas::new(40, 9);
    for x in 0..40 {
        let t = (x as f32 - 19.5) / 20.0;
        let top = (3.0 - 3.0 * (1.0 - t * t).max(0.0).sqrt()).round() as i32;
        c.rect(x, top, x + 1, 9, if x % 3 == 0 { b'w' } else { b'y' });
        c.put(x, top, b'b');
    }
    c.rect(3, 4, 37, 9, b'M').rect(3, 4, 37, 5, b'm');
    c.done()
});

art!(basket_front, || {
    let mut c = Canvas::new(40, 5);
    for x in 0..40 {
        let col = if (x / 2) % 2 == 0 { b'y' } else { b'w' };
        c.rect(x, 0, x + 1, 5, col);
    }
    c.rect(0, 0, 40, 1, b'b').rect(0, 4, 40, 5, b'b').put(0, 4, b'.');
    c.put(39, 4, b'.');
    c.done()
});

art!(basin_back, || {
    let mut c = Canvas::new(34, 4);
    c.rect(1, 0, 33, 1, b'U').rect(2, 1, 32, 4, b'a');
    c.done()
});

art!(basin_front, || {
    let mut c = Canvas::new(34, 7);
    c.rect(0, 0, 34, 2, b'U').rect(1, 2, 33, 6, b'B').rect(3, 6, 31, 7, b'U');
    c.rect(0, 0, 34, 1, b'K');
    c.done()
});

arts!(basin_foam, 4, |i| {
    let mut c = Canvas::new(30, 3);
    for x in 0..30 {
        let h = ((x * 5 + i * 2) % 4) as i32;
        c.rect(x, 2 - h.min(2), x + 1, 3, if (x + i as i32) % 5 == 0 { b'p' } else { b'i' });
    }
    c.done()
});

art!(mat, || {
    let mut c = Canvas::new(28, 2);
    c.rect(0, 0, 28, 2, b't');
    for x in (2..28).step_by(6) {
        c.put(x, 0, b'H');
    }
    c.done()
});

arts!(boombox, 2, |i| {
    let mut c = Canvas::new(12, 7);
    c.rect(3, 0, 9, 1, b'K').rect(0, 1, 12, 7, b'K').rect(1, 2, 11, 6, b'g');
    let (a, b) = if i == 0 { (b'k', b'G') } else { (b'G', b'k') };
    c.rect(2, 3, 4, 5, a).rect(8, 3, 10, 5, b).rect(5, 2, 7, 3, b'L');
    c.done()
});

// The handlebar is at the hands of a person sitting on the bike (Pad0), not at standing height.
art!(bike_front, || {
    let mut c = Canvas::new(18, 9);
    c.rect(0, 2, 18, 3, b'g').rect(0, 1, 2, 4, b'K').rect(16, 1, 18, 4, b'K');
    c.rect(8, 3, 10, 4, b'g');
    c.rect(7, 4, 11, 8, b'K').rect(8, 5, 10, 7, b'k');
    c.rect(1, 8, 17, 9, b'g');
    c.done()
});

art!(beanbag, || {
    let mut c = Canvas::new(20, 8);
    for x in 0..20 {
        let t = (x as f32 - 9.5) / 10.0;
        let top = (8.0 - 8.0 * (1.0 - t * t).max(0.0).sqrt()).round() as i32;
        c.rect(x, top, x + 1, 8, b'v');
        c.put(x, top, b'm');
    }
    c.rect(5, 3, 8, 4, b'M');
    c.done()
});

// Game screen frames: 0..3 playing, 4 win, 5 lose.
arts!(tv, 6, |i| {
    let mut c = Canvas::new(18, 17);
    c.rect(0, 0, 18, 12, b'K').rect(1, 1, 17, 11, b'S');
    match i {
        4 => c.blit(5, 2, &["...Y...", "..YYY..", "YYYYYYY", ".YYYYY.", ".YY.YY.", "Y.....Y"]),
        5 => c.blit(6, 3, &["R...R", ".R.R.", "..R..", ".R.R.", "R...R"]),
        _ => {
            c.rect(1, 9, 17, 10, b'l');
            for k in 0..3 {
                let bx = (14 - ((i as i32 * 3 + k * 5) % 14)) + 1;
                c.rect(bx, 7, bx + 2, 9, b'r');
            }
            let jump = [0, 2, 3, 1][i % 4];
            c.rect(5, 7 - jump, 7, 9 - jump, b'L');
            c.put(13, 2, b'Y');
        }
    }
    c.rect(8, 12, 10, 13, b'g').rect(1, 13, 17, 14, b'w').rect(1, 14, 3, 17, b'd').rect(15, 14, 17, 17, b'd');
    c.done()
});

/// Jump rope held in both hands of a person `h` dots tall and `hw` dots half wide, 6 phases of
/// one turn: the fists circle with the wrists, the rope hangs from them and swings over the head
/// and under the feet.
pub fn rope(h: i32, hw: i32, phase: usize) -> Art {
    static A: OnceLock<std::sync::Mutex<Vec<((i32, i32), Vec<Art>)>>> = OnceLock::new();
    let cache = A.get_or_init(|| std::sync::Mutex::new(Vec::new()));
    let mut cache = cache.lock().unwrap();
    if let Some((_, v)) = cache.iter().find(|(k, _)| *k == (h, hw)) {
        return v[phase % v.len()];
    }
    let frames: Vec<Art> = (0..6)
        .map(|p| {
            // The resting hands of the figure, beside the hips.
            let reach = (hw - 2).max(3);
            let w = 2 * reach + 9;
            let mid = w / 2;
            let foot = h + 1;
            let ang = p as f32 / 6.0 * std::f32::consts::TAU;
            let (sn, cs) = ang.sin_cos();
            // Wrists turn small circles in step with the rope: out and down, in and up.
            let hand_y = foot - h * 45 / 100 + (sn * 2.0).round() as i32;
            let out = (cs * 1.2).round() as i32;
            let (fl, fr) = (mid - reach - out, mid + reach + out);
            let (hl, hr) = (fl - 2, fr + 2);
            // The loop clears the head and dips under the feet.
            let top = foot - h - h * 15 / 100 - 3;
            let bottom = foot;
            let peak = top.min(hand_y - 2);
            let ext = if cs >= 0.0 { (hand_y - top) as f32 * cs } else { (bottom - hand_y) as f32 * cs };
            let mut c = Canvas::new(w as usize, (bottom - peak + 3) as usize);
            let oy = -peak + 1;
            let span = (hr - hl) as f32 / 2.0;
            let mut last: Option<(i32, i32)> = None;
            for x in hl..=hr {
                let t = (x as f32 - (hl + hr) as f32 / 2.0) / span;
                // Round-shouldered loop: steep near the hands, flat over the head.
                let bulge = (1.0 - t.abs().powf(3.0)).max(0.0).powf(0.3);
                let y = (hand_y as f32 - ext * bulge).round() as i32;
                if let Some((px, py)) = last {
                    for yy in py.min(y)..=py.max(y) {
                        let xx = if (yy - py).abs() <= (yy - y).abs() { px } else { x };
                        c.put(xx, yy + oy, b'K');
                    }
                }
                c.put(x, y + oy, b'K');
                last = Some((x, y));
            }
            // Fists gripping the red handles.
            let y = hand_y + oy;
            for (fx, side) in [(fl, -1), (fr, 1)] {
                c.rect(fx - 1, y - 1, fx + 2, y + 2, b'K');
                c.put(fx, y, b'F');
                c.put(fx + side * 2, y, b'R');
                c.put(fx + side * 2, y + 1, b'R');
            }
            c.done()
        })
        .collect();
    let out = frames[phase % 6];
    cache.push(((h, hw), frames));
    out
}

art!(bags, || {
    let mut c = Canvas::new(9, 8);
    c.put(1, 0, b'K').put(3, 0, b'K').put(1, 1, b'K').put(3, 1, b'K');
    c.put(5, 1, b'K').put(7, 1, b'K').put(5, 2, b'K').put(7, 2, b'K');
    c.rect(0, 2, 5, 8, b'm').rect(1, 2, 4, 7, b'M');
    c.rect(4, 3, 9, 8, b'U').rect(5, 3, 8, 7, b'B');
    c.rect(1, 4, 4, 5, b'H');
    c.done()
});

/// A lead from (0, 0) to (dx, dy) dots, sagging a little in the middle; returns the art and
/// where (0, 0) sits inside it.
pub fn lead(dx: i32, dy: i32) -> (Art, i32, i32) {
    static A: OnceLock<std::sync::Mutex<std::collections::HashMap<(i32, i32), (Art, i32, i32)>>> = OnceLock::new();
    let cache = A.get_or_init(Default::default);
    let mut cache = cache.lock().unwrap();
    *cache.entry((dx, dy)).or_insert_with(|| {
        let sag = (dx.abs() / 5).clamp(1, 4);
        let (x0, top) = ((-dx).max(0), dy.min(0));
        let w = dx.abs() + 1;
        let h = dy.max(0) - top + sag + 1;
        let mut c = Canvas::new(w as usize, h as usize);
        let n = (dx.abs().max(dy.abs()) * 2).max(1);
        for i in 0..=n {
            let t = i as f32 / n as f32;
            let x = x0 as f32 + dx as f32 * t;
            let y = (-top) as f32 + dy as f32 * t + sag as f32 * 4.0 * t * (1.0 - t);
            c.put(x.round() as i32, y.round() as i32, b'R');
        }
        (c.done(), x0, -top)
    })
}

art!(barbell, || {
    let mut c = Canvas::new(26, 5);
    c.rect(0, 2, 26, 3, b'g').rect(1, 0, 3, 5, b'K').rect(23, 0, 25, 5, b'K').rect(3, 1, 4, 4, b'g').rect(22, 1, 23, 4, b'g');
    c.done()
});

art!(gamepad, || {
    let mut c = Canvas::new(8, 4);
    c.rect(1, 0, 7, 1, b'K').rect(0, 1, 8, 3, b'K').rect(1, 1, 7, 3, b'g').put(2, 2, b'k');
    c.put(5, 1, b'R');
    c.put(6, 2, b'B');
    c.rect(0, 3, 2, 4, b'K').rect(6, 3, 8, 4, b'K');
    c.done()
});

/// Feelings the pet can show in a small bubble above its head (also sent between pets).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Emote {
    Happy,
    Laugh,
    Love,
    Shy,
    Cool,
    Surprised,
    Sad,
    Cry,
    Angry,
    Sleepy,
    Hungry,
    Sick,
    Heart,
}

impl Emote {
    pub const ALL: [Emote; 13] = [
        Emote::Happy,
        Emote::Laugh,
        Emote::Love,
        Emote::Shy,
        Emote::Cool,
        Emote::Surprised,
        Emote::Sad,
        Emote::Cry,
        Emote::Angry,
        Emote::Sleepy,
        Emote::Hungry,
        Emote::Sick,
        Emote::Heart,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Emote::Happy => "Vui vẻ",
            Emote::Laugh => "Cười lớn",
            Emote::Love => "Yêu quá",
            Emote::Shy => "Ngại ngùng",
            Emote::Cool => "Ngầu",
            Emote::Surprised => "Ngạc nhiên",
            Emote::Sad => "Buồn",
            Emote::Cry => "Khóc",
            Emote::Angry => "Giận",
            Emote::Sleepy => "Buồn ngủ",
            Emote::Hungry => "Đói",
            Emote::Sick => "Mệt",
            Emote::Heart => "Trái tim",
        }
    }

    pub fn index(self) -> usize {
        Emote::ALL.iter().position(|e| *e == self).unwrap_or(0)
    }

    pub fn from_index(i: usize) -> Option<Emote> {
        Emote::ALL.get(i).copied()
    }
}

/// Filled disc of radius `r` around (8, 8) with a one-dot black outline just outside it.
fn round(c: &mut Canvas, r: f32, fill: u8) {
    let inside = |x: i32, y: i32| ((x as f32 - 8.0).powi(2) + (y as f32 - 8.0).powi(2)).sqrt() <= r - 1.0;
    for y in 0..17 {
        for x in 0..17 {
            if inside(x, y) {
                c.put(x, y, fill);
            } else if [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().any(|(dx, dy)| inside(x + dx, y + dy)) {
                c.put(x, y, b'K');
            }
        }
    }
}

// Emote bubbles: a white bubble with a round face (or a big heart) inside, tail at the bottom.
arts!(emote_art, 13, |i| {
    let e = Emote::ALL[i];
    let mut c = Canvas::new(17, 19);
    round(&mut c, 8.4, b'H');
    c.rect(7, 16, 10, 17, b'H').put(6, 16, b'K').put(10, 16, b'K');
    c.rect(7, 17, 9, 18, b'K').put(8, 18, b'K');
    if e == Emote::Heart {
        c.blit(4, 4, &[".KKK.KKK.", "KRRRKRRRK", "KRHRRRRRK", "KRRRRRRRK", ".KRRRRRK.", "..KRRRK..", "...KRK...", "....K...."]);
        return c.done();
    }
    let skin = match e {
        Emote::Angry => b'R',
        Emote::Sick => b'L',
        _ => b'Y',
    };
    round(&mut c, 5.6, skin);
    let (l, r) = (5, 10);
    match e {
        Emote::Happy => {
            c.blit(l, 6, &["K", "K"]);
            c.blit(r + 1, 6, &["K", "K"]);
            c.blit(5, 10, &["K.....K", ".KKKKK."]);
        }
        Emote::Laugh => {
            c.blit(l - 1, 6, &[".K.", "K.K"]);
            c.blit(r, 6, &[".K.", "K.K"]);
            c.blit(5, 9, &["KKKKKKK", ".KRRRK.", "..KKK.."]);
        }
        Emote::Love => {
            c.blit(l - 1, 5, &["R.R", "RRR", ".R."]);
            c.blit(r, 5, &["R.R", "RRR", ".R."]);
            c.blit(6, 10, &["K...K", ".KKK."]);
        }
        Emote::Shy => {
            c.blit(l - 1, 6, &["K.K", ".K."]);
            c.blit(r, 6, &["K.K", ".K."]);
            c.rect(4, 9, 6, 10, b'P').rect(11, 9, 13, 10, b'P');
            c.blit(7, 10, &["KKK"]);
        }
        Emote::Cool => {
            c.blit(3, 5, &["KKKKKKKKKKK", ".KHKKKKHKK.", "..KK...KK.."]);
            c.blit(6, 10, &["....K", "KKKK."]);
        }
        Emote::Surprised => {
            c.blit(l, 5, &["K", "K"]);
            c.blit(r + 1, 5, &["K", "K"]);
            c.blit(7, 9, &[".K.", "K.K", ".K."]);
        }
        Emote::Sad => {
            c.blit(l - 1, 5, &["K..", ".K."]);
            c.blit(r, 5, &["..K", ".K."]);
            c.blit(l, 7, &["K"]);
            c.blit(r + 1, 7, &["K"]);
            c.blit(5, 10, &[".KKKKK.", "K.....K"]);
        }
        Emote::Cry => {
            c.blit(l - 1, 6, &["KKK"]);
            c.blit(r, 6, &["KKK"]);
            c.blit(l - 1, 7, &["B", "B", "B", "B"]);
            c.blit(r + 2, 7, &["B", "B", "B", "B"]);
            c.blit(6, 9, &[".KKK.", "K...K"]);
        }
        Emote::Angry => {
            c.blit(l - 1, 5, &["K..", ".KK"]);
            c.blit(r, 5, &["..K", "KK."]);
            c.blit(l, 7, &["K"]);
            c.blit(r + 1, 7, &["K"]);
            c.blit(5, 10, &[".KKKKK.", "K.....K"]);
            c.blit(12, 1, &["R.R", "...", "R.R"]);
        }
        Emote::Sleepy => {
            c.blit(l - 1, 7, &["KKK"]);
            c.blit(r, 7, &["KKK"]);
            c.blit(7, 10, &["KK"]);
            c.blit(11, 0, &["BBBB", "..B.", ".B..", "BBBB"]);
        }
        Emote::Hungry => {
            c.blit(l, 5, &["K", "K"]);
            c.blit(r + 1, 5, &["K", "K"]);
            c.blit(5, 9, &["KKKKKKK", ".KPPK..", "..KK.B.", ".....B."]);
        }
        Emote::Sick => {
            c.blit(l - 1, 6, &["KKK"]);
            c.blit(r, 6, &["KKK"]);
            c.blit(5, 9, &[".K.K.K.", "K.K.K.K"]);
            c.blit(13, 4, &["B", "B"]);
        }
        Emote::Heart => {}
    }
    c.done()
});

/// Pixel rows of an emote bubble (also used as a menu icon).
pub fn emote_rows(e: Emote) -> &'static [&'static str] {
    emote_art(e.index())
}

/// An emote bubble whose bottom center sits at (x, y), `ps` screen px per dot.
pub fn emote_view(e: Emote, x: f32, y: f32, ps: f32) -> View {
    let mut v = View::single(emote_art(e.index()), 7_100 + e.index() as u32, x, y);
    v.layer = Layer::Front;
    v.ps = ps;
    v
}

/// Left part of the dream bubble kept empty for a picture of the dreamer: center x, bottom y,
/// box size, in dots.
pub const DREAM_SELF: (i32, i32, i32) = (9, 13, 11);

// Dream bubble, 4 frames each, then the same 32 with the tail on the right. The dreamer is drawn
// in the left part; the right part shows what it dreams of. Animals: 0 fish, 1 ball, 2 mouse,
// 3 heart. People: 4 rich, 5 quarrel, 6 feast, 7 in love.
arts!(dream, 64, |i| {
    let (content, f, tail_right) = ((i % 32) / 4, (i % 4) as i32, i >= 32);
    let mut c = Canvas::new(30, 19);
    for y in 0..15 {
        for x in 0..30 {
            let (dx, dy) = ((x as f32 - 14.5) / 15.0, (y as f32 - 7.0) / 7.5);
            let d = dx * dx + dy * dy;
            if d <= 1.0 {
                c.put(x, y, if d > 0.82 { b'k' } else { b'H' });
            }
        }
    }
    let tx = |x: i32| if tail_right { 29 - x } else { x };
    c.rect(tx(4).min(tx(6)), 15, tx(4).max(tx(6)) + 1, 17, b'k').put(tx(5), 15, b'H');
    c.rect(tx(1).min(tx(2)), 18, tx(1).max(tx(2)) + 1, 19, b'k');
    let bob = [0, 1, 0, -1][f as usize];
    match content {
        0 => c.blit(16 + f, 6 + bob, &["..KKK.K", ".KUUUKK", "KUHUUUK", ".KUUUKK", "..KKK.K"]),
        1 => c.blit(20, 3 + [0, 3, 5, 1][f as usize], &[".KK.", "KRRK", "KRHK", ".KK."]),
        2 => c.blit(20 - f, 8, &["K.K....", "KGGK...", "KGGGGKK", ".K.K..."]),
        3 => c.blit(18, 4 + bob, &[".RR.RR.", "RRRRRRR", ".RRRRR.", "..RRR..", "...R..."]),
        4 => {
            // A rain of coins over a stack of notes.
            c.blit(19, 9, &["LLLLL", "lllll", "LLLLL", "lllll"]);
            for k in 0..4 {
                c.put(17 + k * 3, (f + k * 2) % 7 + 2, b'Y');
            }
        }
        5 => {
            // Someone shouting back, with a cross anger mark between them.
            c.blit(22 - f % 2, 4, &[".hhh", ".FFF", "FRRR", ".RRR", ".U.U"]);
            c.blit(17, 2 + bob.max(0), &["R.R", ".R.", "R.R"]);
        }
        6 => {
            // A cake with flickering candles and a drumstick.
            c.blit(17, 4, &[if f % 2 == 0 { ".Y.Y." } else { "Y.Y.." }, ".k.k.", "MMMMM", "HHHHH", "MMMMM"]);
            c.blit(23, 8, &["ee.", "eeH", ".H."]);
        }
        _ => {
            // A sweetheart with a heart above.
            c.blit(22, 6, &["jjj", "FFF", "MMM", "MMM", "U.U"]);
            c.blit(16, 2 + bob.max(0), &[".R.R.", "RRRRR", ".RRR.", "..R.."]);
        }
    }
    c.done()
});

art!(vanity, || {
    let mut c = Canvas::new(30, 7);
    c.rect(0, 0, 30, 1, b'M').rect(0, 1, 30, 2, b'm');
    c.rect(1, 2, 29, 7, b'p').rect(1, 2, 2, 7, b'm').rect(28, 2, 29, 7, b'm').rect(1, 6, 29, 7, b'm');
    c.rect(4, 3, 12, 4, b'm').rect(18, 3, 26, 4, b'm').put(8, 4, b'y');
    c.put(22, 4, b'y');
    c.done()
});

arts!(mirror, 2, |lit| {
    let mut c = Canvas::new(11, 15);
    for y in 0..12 {
        for x in 0..11 {
            let (dx, dy) = ((x as f32 - 5.0) / 5.5, (y as f32 - 5.5) / 6.0);
            let d = dx * dx + dy * dy;
            if d <= 1.0 {
                c.put(x, y, if d > 0.7 { b'y' } else if (x + y) % 7 == 0 { b'H' } else { b'u' });
            }
        }
    }
    if lit == 1 {
        for (x, y) in [(0, 5), (10, 5), (1, 1), (9, 1), (5, 0)] {
            c.put(x, y, b'n');
        }
    }
    c.rect(5, 12, 6, 14, b'y').rect(3, 14, 8, 15, b'y');
    c.done()
});

art!(makeup, || {
    let mut c = Canvas::new(14, 4);
    // Lipstick, perfume bottle, powder compact, comb.
    c.rect(0, 0, 1, 1, b'R').rect(0, 1, 1, 4, b'K');
    c.rect(3, 0, 4, 1, b'k').rect(2, 1, 5, 4, b'M').put(3, 2, b'H');
    c.rect(6, 2, 10, 4, b'y').rect(7, 2, 9, 3, b'p');
    c.rect(11, 3, 14, 4, b'k').put(11, 2, b'k');
    c.put(13, 2, b'k');
    c.done()
});

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Exercise {
    Yoga,
    Run,
    Rope,
    Weights,
    Squat,
    Stretch,
    Aerobic,
    Bike,
}

impl Exercise {
    pub const ALL: [Exercise; 8] = [
        Exercise::Yoga,
        Exercise::Run,
        Exercise::Rope,
        Exercise::Weights,
        Exercise::Squat,
        Exercise::Stretch,
        Exercise::Aerobic,
        Exercise::Bike,
    ];

    /// How long one session lasts (s).
    pub fn duration(self) -> f32 {
        match self {
            Exercise::Yoga => 32.0,
            Exercise::Run | Exercise::Rope => 20.0,
            Exercise::Weights | Exercise::Squat => 18.0,
            Exercise::Stretch => 16.0,
            Exercise::Aerobic | Exercise::Bike => 26.0,
        }
    }

    /// Energy spent per second.
    pub fn effort(self) -> f32 {
        match self {
            Exercise::Yoga | Exercise::Stretch => 0.25,
            Exercise::Squat | Exercise::Weights => 0.6,
            _ => 0.8,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SceneKind {
    /// Human: desk, chair, laptop, lamp, books, cup.
    Desk,
    /// Human: bathtub with a shower curtain.
    Tub,
    /// Human: dining table, chair, food.
    Dining,
    /// Human: bed, nightstand, lamp, clock.
    Bed,
    /// Animal: sleeping basket.
    PetBed,
    /// Animal: wash basin the user drags the pet into.
    Basin,
    Gym(Exercise),
    /// Human: TV with a game and a bean bag.
    Console,
    /// Human: dressing table with a mirror and make-up.
    Vanity,
}

/// A group of furniture placed on the ground for one activity. The pet's spot is (x, y);
/// everything else is drawn relative to it on back (behind the pet) and front layers.
pub struct Scene {
    pub kind: SceneKind,
    pub x: f32,
    pub y: f32,
    hwnd: usize,
    win: (i32, i32),
    /// 0 = open, 1 = closed (shower curtain).
    pub curtain: f32,
    /// 0 = folded, 1 = up to the chin.
    pub blanket: f32,
    pub lamp: bool,
    /// Food left on the plate, 1..0.
    pub food: f32,
    pub dish: u8,
    /// The cup stands on the desk (false while the pet holds it).
    pub cup: bool,
    pub spilled: bool,
    /// Game screen: None = playing, Some(true) = won, Some(false) = lost.
    pub result: Option<bool>,
    /// Basin foam from scrubbing, 0..1.
    pub foam: f32,
    clock: f32,
    /// Screen px per dot of the furniture; 0 = the props' size.
    ps: f32,
}

/// Overlay slots used by scenes (see `Props::views` for the others).
pub const SLOT_BACK: u32 = 40;
pub const SLOT_FRONT: u32 = 41;
pub const SLOT_LAMP: u32 = 42;

impl Scene {
    pub fn new(kind: SceneKind, x: f32, y: f32, hwnd: usize) -> Self {
        let win = world::window_edge(hwnd).map(|(l, _, t)| (l, t)).unwrap_or((0, 0));
        Scene {
            kind,
            x,
            y,
            hwnd,
            win,
            curtain: 0.0,
            blanket: 0.0,
            lamp: true,
            food: 1.0,
            dish: 0,
            cup: true,
            spilled: false,
            result: None,
            foam: 0.0,
            clock: 0.0,
            ps: 0.0,
        }
    }

    /// Window the scene stands on (0 = the floor).
    pub fn hwnd(&self) -> usize {
        self.hwnd
    }

    /// Ground under the scene, `half` px to each side of the pet's spot.
    pub fn surface(&self, half: f32) -> Surface {
        Surface { hwnd: self.hwnd, left: (self.x - half) as i32, right: (self.x + half) as i32, y: self.y as i32 }
    }

    /// Room the scene needs around the pet's spot, in dots (left, right).
    pub fn extent(kind: SceneKind) -> (f32, f32) {
        match kind {
            SceneKind::Desk => (25.0, 17.0),
            SceneKind::Tub => (17.0, 17.0),
            SceneKind::Dining => (18.0, 18.0),
            SceneKind::Bed => (26.0, 27.0),
            SceneKind::PetBed => (20.0, 20.0),
            SceneKind::Basin => (17.0, 17.0),
            SceneKind::Gym(Exercise::Aerobic) => (24.0, 12.0),
            SceneKind::Gym(_) => (15.0, 15.0),
            SceneKind::Console => (32.0, 12.0),
            SceneKind::Vanity => (18.0, 16.0),
        }
    }

    /// Dots the pet is drawn below (+) or above (-) its spot: in a basin, on a bed.
    pub fn sink(&self) -> f32 {
        match self.kind {
            SceneKind::Bed => -6.0,
            SceneKind::PetBed => 2.0,
            SceneKind::Basin => 3.0,
            SceneKind::Gym(Exercise::Bike) => 3.0,
            _ => 0.0,
        }
    }

    pub fn fit(&mut self, h: f32) {
        self.ps = Scene::fitted(self.kind, h);
    }

    /// Screen px per dot of furniture `kind` for a body `h` px tall; 0 = the props' size.
    pub fn fitted(kind: SceneKind, h: f32) -> f32 {
        // Body height in dots. A low desk top is made bigger, to hide the lap behind it.
        let tall = match kind {
            SceneKind::Desk | SceneKind::Vanity => 19.0,
            SceneKind::Dining | SceneKind::Tub => 22.0,
            _ => return 0.0,
        };
        (h / tall).round().clamp(1.0, 9.0)
    }

    /// Follows the window the scene stands on. Returns false when that window is gone.
    pub fn update(&mut self, dt: f32) -> bool {
        self.clock += dt;
        if self.hwnd == 0 {
            return true;
        }
        match world::window_edge(self.hwnd) {
            None => false,
            Some((l, _, t)) => {
                let (dx, dy) = (l - self.win.0, t - self.win.1);
                self.x += dx as f32;
                self.y += dy as f32;
                self.win = (l, t);
                true
            }
        }
    }

    /// Moves the furniture to (x, y), standing on window `hwnd` (0 = the desktop).
    pub fn place_at(&mut self, x: f32, y: f32, hwnd: usize) {
        self.x = x;
        self.y = y;
        self.hwnd = hwnd;
        self.win = if hwnd == 0 { (0, 0) } else { world::window_edge(hwnd).map(|(l, _, t)| (l, t)).unwrap_or((0, 0)) };
    }

    /// Redraw rate the scene's own animation needs.
    pub fn interval(&self) -> f32 {
        match self.kind {
            SceneKind::Console | SceneKind::Gym(Exercise::Aerobic) => 0.2,
            SceneKind::Tub | SceneKind::Basin | SceneKind::Desk | SceneKind::Vanity => 0.33,
            _ => 1.0,
        }
    }

    pub fn views(&self, s: f32) -> Vec<(u32, View)> {
        let s = if self.ps > 0.0 { self.ps } else { s };
        let tick = (self.clock * 3.0) as u64;
        let mut back = Comp::new(1);
        let mut front = Comp::new(2);
        let mut lamp = None;
        match self.kind {
            SceneKind::Desk => {
                back.add(chair(), 0, 0);
                front.add(desk(), -4, 0);
                front.add(laptop_back(tick as usize % 2), -10, -7);
                front.add(desk_lamp(), -20, -7);
                front.add(books(), 12, -7);
                if self.spilled {
                    front.add(cup(2), 9, -7);
                } else if self.cup {
                    front.add(cup(tick as usize % 2), 8, -7);
                }
            }
            SceneKind::Tub => {
                front.add(tub(), 0, 0);
                front.add(foam(tick as usize % 4), 0, -8);
                let step = (self.curtain * 6.0).round() as usize;
                front.add(curtain(step), 1, -8);
            }
            SceneKind::Dining => {
                back.add(chair(), 0, 0);
                front.add(table(), 0, 0);
                front.add(plate(), 0, -8);
                if self.food > 0.0 {
                    let amount = if self.food > 0.5 { 0 } else { 1 };
                    front.add(food(self.dish as usize * 2 + amount), 0, -10);
                }
                front.add(soup(), -10, -8);
                front.add(glass(), 9, -8);
                front.add(chopsticks(), 13, -8);
            }
            SceneKind::Bed => {
                back.add(bed(), -5, 0);
                back.add(nightstand(), 21, 0);
                back.add(clock(), 18, -9);
                let step = (self.blanket * 8.0).round() as usize;
                let w = 5 + step as i32 * 2;
                front.add(blanket(step), -16 + w / 2, -3);
                lamp = Some(View::single(lamp_art(self.lamp), self.lamp as u32, 0.0, 0.0));
            }
            SceneKind::PetBed => {
                back.add(basket_back(), 0, 0);
                front.add(basket_front(), 0, 0);
            }
            SceneKind::Basin => {
                back.add(basin_back(), 0, -6);
                front.add(basin_front(), 0, 0);
                if self.foam > 0.05 {
                    front.add(basin_foam(tick as usize % 4), 0, -6);
                }
            }
            SceneKind::Gym(ex) => match ex {
                Exercise::Yoga | Exercise::Stretch => {
                    back.add(mat(), 0, 0);
                }
                Exercise::Aerobic => {
                    back.add(mat(), 0, 0);
                    back.add(boombox(tick as usize % 2), -18, 0);
                }
                Exercise::Bike => {
                    front.add(bike_front(), 0, 0);
                }
                _ => {}
            },
            SceneKind::Vanity => {
                back.add(chair(), 0, 0);
                front.add(vanity(), -2, 0);
                front.add(mirror(tick as usize % 2), -11, -7);
                front.add(makeup(), 7, -7);
            }
            SceneKind::Console => {
                back.add(beanbag(), 0, 0);
                let screen = match self.result {
                    Some(true) => 4,
                    Some(false) => 5,
                    None => (self.clock * 5.0) as usize % 4,
                };
                back.add(tv(screen), -22, 0);
            }
        }
        let mut out = Vec::new();
        if let Some(v) = back.view(self.x, self.y, s, Layer::Back) {
            out.push((SLOT_BACK, v));
        }
        if let Some(v) = front.view(self.x, self.y, s, Layer::Front) {
            out.push((SLOT_FRONT, v));
        }
        if let Some(mut v) = lamp {
            v.x = self.x + 23.0 * s;
            v.y = self.y - 9.0 * s;
            out.push((SLOT_LAMP, v.clickable()));
        }
        for (_, v) in &mut out {
            v.ps = self.ps;
        }
        out
    }
}

/// The furniture and gear drawn here, by file name (without `.png`), for `items/` art files.
pub fn named_art() -> Vec<(String, Art)> {
    let one: [(&str, fn() -> Art); 25] = [
        ("chair", chair),
        ("desk", desk),
        ("desk_lamp", desk_lamp),
        ("books", books),
        ("tub", tub),
        ("table", table),
        ("plate", plate),
        ("soup", soup),
        ("glass", glass),
        ("chopsticks", chopsticks),
        ("bed", bed),
        ("nightstand", nightstand),
        ("clock", clock),
        ("basket_back", basket_back),
        ("basket_front", basket_front),
        ("basin_back", basin_back),
        ("basin_front", basin_front),
        ("mat", mat),
        ("bike_front", bike_front),
        ("beanbag", beanbag),
        ("bags", bags),
        ("barbell", barbell),
        ("gamepad", gamepad),
        ("vanity", vanity),
        ("makeup", makeup),
    ];
    let many: [(&str, fn(usize) -> Art, usize); 11] = [
        ("laptop_back", laptop_back, 2),
        ("cup", cup, 3),
        ("foam", foam, 4),
        ("curtain", curtain, 7),
        ("food", food, 8),
        ("blanket", blanket, 9),
        ("basin_foam", basin_foam, 4),
        ("boombox", boombox, 2),
        ("tv", tv, 6),
        ("mirror", mirror, 2),
        ("lamp", lamp, 2),
    ];
    let mut out: Vec<(String, Art)> = one.iter().map(|&(n, f)| (n.to_string(), f())).collect();
    for (name, f, n) in many {
        out.extend((0..n).map(|i| (format!("{name}_{i}"), f(i))));
    }
    out
}

fn lamp_art(on: bool) -> Art {
    lamp(on as usize)
}

/// Equipment the pet holds or that moves with it, drawn in front of the pet.
pub enum Gear {
    /// Jump rope at turning phase 0..5.
    Rope(usize),
    /// Barbell held at `up` dots above the feet.
    Barbell(i32),
    /// Gamepad at `x` dots beside the pet's middle and `up` dots above the feet.
    Gamepad(i32, i32),
    /// Shopping bags carried at the side the pet faces.
    Bags(i32),
    /// Dream bubble: content, frame, direction the head faces.
    Dream(usize, usize, i32),
}

impl Gear {
    /// `h` = pet height in dots.
    pub fn comp(&self, h: i32, half_w: i32) -> (Comp, Layer) {
        let mut c = Comp::new(3);
        match *self {
            Gear::Rope(p) => {
                c.add(rope(h, half_w, p), 0, 1);
            }
            Gear::Barbell(up) => {
                c.add(barbell(), 0, -up);
            }
            Gear::Gamepad(x, up) => {
                c.add(gamepad(), x, -up);
            }
            Gear::Bags(dir) => {
                c.add(bags(), dir * (half_w - 1), -(h * 28 / 100));
            }
            Gear::Dream(content, f, dir) => {
                // Above the head end, the tail pointing back at the head.
                c.add(dream(content * 4 + f % 4 + if dir < 0 { 32 } else { 0 }), dir * (half_w * 3 / 4 + 10), -h - 2);
            }
        }
        (c, Layer::Front)
    }
}

#[cfg(test)]
mod preview {
    use super::*;
    use crate::character::{Character, Key};

    fn blend(dst: &mut [u32], dw: usize, dh: usize, src: &[u32], sw: usize, sh: usize, ox: i32, oy: i32, clip_h: usize) {
        for y in 0..sh.min(clip_h) {
            for x in 0..sw {
                let c = src[y * sw + x];
                let a = c >> 24;
                let (px, py) = (ox + x as i32, oy + y as i32);
                if a == 0 || px < 0 || py < 0 || px as usize >= dw || py as usize >= dh {
                    continue;
                }
                let d = &mut dst[py as usize * dw + px as usize];
                let mix = |sh: u32| (((c >> sh) & 0xFF) + ((*d >> sh) & 0xFF) * (255 - a) / 255).min(255) << sh;
                *d = 0xFF00_0000 | mix(16) | mix(8) | mix(0);
            }
        }
    }

    fn draw_view(dst: &mut [u32], dw: usize, dh: usize, v: &View, s: usize) {
        let (w, h) = (v.w * s, v.h * s);
        let mut buf = vec![0u32; w * h];
        for p in &v.parts {
            crate::mods::items::blit(&mut buf, w, h, p.rows, p.x * s as i32, p.y * s as i32, s as i32);
        }
        let (x, y) = ((v.x - w as f32 / 2.0).round() as i32, (v.y - h as f32).round() as i32);
        blend(dst, dw, dh, &buf, w, h, x, y, h);
    }

    #[test]
    fn furniture_people_sit_in_fits_their_body() {
        for kind in [SceneKind::Desk, SceneKind::Dining, SceneKind::Vanity, SceneKind::Tub] {
            let mut sc = Scene::new(kind, 0.0, 0.0, 0);
            assert_eq!(sc.sink(), 0.0, "{kind:?}: the pet stays level");
            for h in [48.0, 54.0, 72.0, 81.0, 84.0, 108.0, 112.0, 140.0, 150.0] {
                sc.fit(h);
                assert!(sc.views(5.0).iter().all(|(_, v)| v.ps == Scene::fitted(kind, h)), "{kind:?} for {h} px");
                if kind == SceneKind::Desk {
                    let shown = (h - 7.0 * Scene::fitted(kind, h)) / h;
                    assert!((0.55..0.68).contains(&shown), "{shown} of a {h} px body shows over the desk");
                }
            }
        }
        let mut bed = Scene::new(SceneKind::Bed, 0.0, 0.0, 0);
        bed.fit(48.0);
        assert_eq!(bed.views(5.0)[0].1.ps, 0.0, "the bed keeps its size");
    }

    /// Exports people of every age (across) and size (down) sat in their furniture:
    /// `MPETS_PREVIEW=dir cargo test seat_preview -- --ignored`
    #[test]
    #[ignore]
    fn seat_preview() {
        use crate::life::Stage;
        let dir = std::env::var("MPETS_PREVIEW").expect("MPETS_PREVIEW");
        let (cw, ch_) = (330usize, 250usize);
        let ground = 235.0;
        let look = crate::look::Look::for_gender(false);
        for (name, three_d) in [("2d", false), ("3d", true)] {
            let mut sheet = image::RgbaImage::new((cw * 4) as u32, (ch_ * 9) as u32);
            for (row, (size, (kind, key))) in (0..3).flat_map(|z| [(SceneKind::Desk, Key::Type0), (SceneKind::Dining, Key::Spoon), (SceneKind::Tub, Key::Scrub1)].map(|k| (z, k))).enumerate() {
                for (col, stage) in [Stage::Baby, Stage::Child, Stage::Adult, Stage::Elder].into_iter().enumerate() {
                    let chr = if three_d { Character::person_3d(size, &look) } else { Character::person(size, &look) }.for_stage(stage);
                    let s = (chr.grown_height() / 22.0).round().clamp(1.0, 9.0);
                    let mut canvas = vec![0xFFE8_ECF0u32; cw * ch_];
                    let mut sc = Scene::new(kind, cw as f32 / 2.0, ground, 0);
                    sc.fit(chr.body_px().1);
                    let sink = (sc.sink() * s).round() as i32;
                    let views = sc.views(s);
                    for (_, v) in views.iter().filter(|(_, v)| v.layer == Layer::Back) {
                        draw_view(&mut canvas, cw, ch_, v, v.ps as usize);
                    }
                    let (pw, ph) = chr.window_size();
                    let mut buf = vec![0u32; pw * ph];
                    chr.compose(&mut buf, pw, ph, key, chr.view_of(0.4), &[], 0);
                    blend(&mut canvas, cw, ch_, &buf, pw, ph, (cw as i32 - pw as i32) / 2, ground as i32 - ph as i32 + sink, ph - sink.max(0) as usize);
                    for (_, v) in views.iter().filter(|(_, v)| v.layer == Layer::Front) {
                        draw_view(&mut canvas, cw, ch_, v, v.ps as usize);
                    }
                    for (j, c) in canvas.iter().enumerate() {
                        sheet.put_pixel((col * cw + j % cw) as u32, (row * ch_ + j / cw) as u32, image::Rgba([(c >> 16) as u8, (c >> 8) as u8, *c as u8, 255]));
                    }
                }
            }
            sheet.save(format!("{dir}/seats_{name}.png")).unwrap();
        }
    }

    /// Exports every scene with the pet in place: `MPETS_PREVIEW=dir cargo test scene_preview -- --ignored`
    #[test]
    #[ignore]
    fn scene_preview() {
        let dir = std::env::var("MPETS_PREVIEW").expect("MPETS_PREVIEW");
        let person = Character::person(1, &crate::look::Look::for_gender(false));
        let woman = Character::person(1, &crate::look::Look::for_gender(true));
        let cat = Character::cat(1);
        let person3d = Character::person_3d(1, &crate::look::Look::for_gender(false));
        let cat3d = Character::cat_3d(1);
        let shots: Vec<(&str, SceneKind, &Character, Key, Option<Gear>, f32, f32)> = vec![
            ("desk", SceneKind::Desk, &person, Key::Type0, None, 0.0, 0.0),
            ("tub", SceneKind::Tub, &person, Key::Scrub0, None, 1.0, 0.0),
            ("tub_open", SceneKind::Tub, &person, Key::Scrub1, None, 0.0, 0.0),
            ("dining", SceneKind::Dining, &person, Key::Spoon, None, 0.0, 0.0),
            ("bed", SceneKind::Bed, &person, Key::Sleep, None, 0.0, 1.0),
            ("console", SceneKind::Console, &person, Key::Pad0, Some(Gear::Gamepad(0, 6)), 0.0, 0.0),
            ("vanity", SceneKind::Vanity, &woman, Key::Comb, None, 0.0, 0.0),
            ("rope", SceneKind::Gym(Exercise::Rope), &person, Key::Air, Some(Gear::Rope(0)), 0.0, 0.0),
            ("rope1", SceneKind::Gym(Exercise::Rope), &person, Key::Air, Some(Gear::Rope(1)), 0.0, 0.0),
            ("rope2", SceneKind::Gym(Exercise::Rope), &person, Key::Stand, Some(Gear::Rope(2)), 0.0, 0.0),
            ("rope3", SceneKind::Gym(Exercise::Rope), &person, Key::Stand, Some(Gear::Rope(3)), 0.0, 0.0),
            ("rope3d", SceneKind::Gym(Exercise::Rope), &person3d, Key::Air, Some(Gear::Rope(0)), 0.0, 0.0),
            ("dream_rich", SceneKind::Bed, &person, Key::Sleep, Some(Gear::Dream(4, 1, 1)), 0.0, 1.0),
            ("dream_quarrel", SceneKind::Bed, &person, Key::Sleep, Some(Gear::Dream(5, 1, 1)), 0.0, 1.0),
            ("dream_feast", SceneKind::Bed, &person, Key::Sleep, Some(Gear::Dream(6, 1, 1)), 0.0, 1.0),
            ("dream_love", SceneKind::Bed, &person, Key::Sleep, Some(Gear::Dream(7, 1, 1)), 0.0, 1.0),
            ("bags", SceneKind::Gym(Exercise::Stretch), &woman, Key::Stand, Some(Gear::Bags(1)), 0.0, 0.0),
            ("weights", SceneKind::Gym(Exercise::Weights), &person, Key::ArmsUp, Some(Gear::Barbell(21)), 0.0, 0.0),
            ("bike", SceneKind::Gym(Exercise::Bike), &person, Key::Pad0, None, 0.0, 0.0),
            ("yoga", SceneKind::Gym(Exercise::Yoga), &person, Key::Tree, None, 0.0, 0.0),
            ("aerobic", SceneKind::Gym(Exercise::Aerobic), &person, Key::ArmsOut, None, 0.0, 0.0),
            ("petbed", SceneKind::PetBed, &cat, Key::Curl, Some(Gear::Dream(0, 1, 1)), 0.0, 0.0),
            ("basin", SceneKind::Basin, &cat, Key::Alert, None, 0.0, 0.0),
            ("desk3d", SceneKind::Desk, &person3d, Key::Type0, None, 0.0, 0.0),
            ("tub3d", SceneKind::Tub, &person3d, Key::Scrub0, None, 0.0, 0.0),
            ("dining3d", SceneKind::Dining, &person3d, Key::Spoon, None, 0.0, 0.0),
            ("bed3d", SceneKind::Bed, &person3d, Key::Sleep, None, 0.0, 1.0),
            ("console3d", SceneKind::Console, &person3d, Key::Pad0, Some(Gear::Gamepad(0, 6)), 0.0, 0.0),
            ("weights3d", SceneKind::Gym(Exercise::Weights), &person3d, Key::ArmsUp, Some(Gear::Barbell(21)), 0.0, 0.0),
            ("bike3d", SceneKind::Gym(Exercise::Bike), &person3d, Key::Pad0, None, 0.0, 0.0),
            ("petbed3d", SceneKind::PetBed, &cat3d, Key::Curl, Some(Gear::Dream(0, 1, 1)), 0.0, 0.0),
        ];
        let (cw, ch_) = (480usize, 300usize);
        let ground = 270.0;
        let mut sheet = image::RgbaImage::new((cw * 4) as u32, (ch_ * shots.len().div_ceil(4)) as u32);
        for (i, (name, kind, chr, key, gear, curtain, blanket)) in shots.iter().enumerate() {
            let s = chr.ps.max(2);
            let mut canvas = vec![0xFFE8_ECF0u32; cw * ch_];
            let mut sc = Scene::new(*kind, cw as f32 / 2.0, ground, 0);
            sc.curtain = *curtain;
            sc.blanket = *blanket;
            sc.lamp = false;
            let views = sc.views(s as f32);
            for (_, v) in views.iter().filter(|(_, v)| v.layer == Layer::Back) {
                draw_view(&mut canvas, cw, ch_, v, s);
            }
            let (pw, ph) = chr.window_size();
            let mut buf = vec![0u32; pw * ph];
            chr.compose(&mut buf, pw, ph, *key, chr.view_of(0.4), &[], 0);
            let sink = (sc.sink() * s as f32) as i32;
            let clip = if sink > 0 { ph - sink as usize } else { ph };
            blend(&mut canvas, cw, ch_, &buf, pw, ph, (cw - pw) as i32 / 2, ground as i32 - ph as i32 + sink, clip);
            if let Some(g) = gear {
                let (bw, bh) = chr.body_px();
                let (c, layer) = g.comp((bh / s as f32) as i32, (bw / 2.0 / s as f32) as i32);
                if let Some(v) = c.view(cw as f32 / 2.0, ground + sink as f32, s as f32, layer) {
                    draw_view(&mut canvas, cw, ch_, &v, s);
                }
            }
            for (_, v) in views.iter().filter(|(_, v)| v.layer == Layer::Front) {
                draw_view(&mut canvas, cw, ch_, v, s);
            }
            let (ox, oy) = ((i % 4 * cw) as u32, (i / 4 * ch_) as u32);
            for (j, c) in canvas.iter().enumerate() {
                sheet.put_pixel(ox + (j % cw) as u32, oy + (j / cw) as u32, image::Rgba([(c >> 16) as u8, (c >> 8) as u8, *c as u8, 255]));
            }
            let _ = name;
        }
        sheet.save(format!("{dir}/scenes.png")).unwrap();
    }
}

#[cfg(test)]
mod emotes {
    #[test]
    fn every_emote_has_its_own_picture() {
        use super::Emote;
        let arts: Vec<_> = Emote::ALL.iter().map(|e| super::emote_art(e.index())).collect();
        for (i, a) in arts.iter().enumerate() {
            assert!(a.iter().all(|r| r.len() == 17));
            assert!(arts[..i].iter().all(|b| b != a));
            assert_eq!(Emote::from_index(i), Some(Emote::ALL[i]));
        }
    }
}
