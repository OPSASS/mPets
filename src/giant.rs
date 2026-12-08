use crate::rng::Rng;
use crate::win::{EvKind, PetWindow, WinKind};
use windows_sys::Win32::Foundation::RECT;

/// What the giant hand does.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Gesture {
    /// Fingers spread wide, waving to cover the screen.
    Spread,
    /// Palm up, fingers together: hi.
    Hi,
    /// A raised fist, pumping.
    Fist,
    /// The index finger pointing across the screen.
    Point,
    /// The index finger up: shush.
    Shush,
    /// The sole of a foot (a hind paw for animals).
    Foot,
}

/// What is held out over the screen.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Show {
    /// A person's hand (or foot).
    Hand(Gesture),
    /// An animal's paw with toe beans.
    Paw(Gesture),
    /// A bouquet of flowers.
    Flowers,
}

/// Seconds to reach out, and to pull back.
const RISE: f32 = 0.4;
const SINK: f32 = 0.3;
const INK: u32 = 0xFF2B_2233;

/// A giant chibi hand, paw or bouquet the pet holds out at the viewer: the arm comes out of the
/// pet (still visible in its corner) and the hand covers half of the screen, as if pushed right
/// up to the glass. Redrawn at low resolution only while it moves.
pub struct Giant {
    win: PetWindow,
    pub show: Show,
    skin: u32,
    /// Window position on screen and canvas size.
    pos: (i32, i32),
    gw: usize,
    gh: usize,
    k: usize,
    /// The arm is drawn finer than the hand, in the pet's own pixels: `m` arm pixels per hand
    /// pixel, `k / m` screen px each.
    m: usize,
    /// Shoulder of the pet, the hand's center and its size, in canvas pixels.
    from: P,
    to: P,
    size: f32,
    t: f32,
    hold: f32,
    leaving: bool,
    drawn: f32,
}

impl Giant {
    /// `shoulder`: where the arm leaves the pet (its raised hand), screen px. `skin`: hand or
    /// fur color. `px`: screen px per pixel of the pet's art.
    pub fn new(show: Show, area: RECT, shoulder: (f32, f32), skin: u32, hold: f32, px: usize) -> Giant {
        let (aw, ah) = ((area.right - area.left) as f32, (area.bottom - area.top) as f32);
        // A person's hand is drawn in big chunky pixels.
        let k = (ah / if matches!(show, Show::Hand(_)) { 70.0 } else { 150.0 }).round().max(3.0) as usize;
        let fine = px.clamp(2, k);
        let m = (k / fine).max(1);
        let k = m * fine;
        let size = ah * 0.55;
        // The hand goes to the middle of the half of the screen away from the pet.
        let right = shoulder.0 < area.left as f32 + aw / 2.0;
        let hx = area.left as f32 + aw * if right { 0.66 } else { 0.34 };
        let hy = area.top as f32 + ah * 0.45;
        let (l, r) = ((hx - size * 0.62).min(shoulder.0 - 8.0), (hx + size * 0.62).max(shoulder.0 + 8.0));
        let (t, b) = ((hy - size * 0.62).min(shoulder.1 - 8.0), (hy + size * 0.62).max(shoulder.1 + 8.0));
        let (l, t) = (l.max(area.left as f32), t.max(area.top as f32));
        let (r, b) = (r.min(area.right as f32), b.min(area.bottom as f32));
        let (gw, gh) = (((r - l) as usize / k).max(8), ((b - t) as usize / k).max(8));
        let kf = k as f32;
        let mut win = PetWindow::create(WinKind::Pet);
        win.resize((gw * k) as i32, (gh * k) as i32);
        Giant {
            win,
            show,
            skin,
            pos: (l as i32, t as i32),
            gw,
            gh,
            k,
            m,
            from: ((shoulder.0 - l) / kf, (shoulder.1 - t) / kf),
            to: ((hx - l) / kf, (hy - t) / kf),
            size: size / kf,
            t: 0.0,
            hold,
            leaving: false,
            drawn: -1.0,
        }
    }

    pub fn hwnd(&self) -> usize {
        self.win.hwnd as usize
    }

    /// Pulls back into the pet now.
    pub fn leave(&mut self) {
        if !self.leaving {
            let out = self.out();
            self.leaving = true;
            self.t = (1.0 - out.min(1.0)) * SINK;
        }
    }

    /// How far out it is, 0 at the pet .. 1 fully out (a little more while overshooting).
    fn out(&self) -> f32 {
        if self.leaving {
            let s = (self.t / SINK).min(1.0);
            1.0 - s * s
        } else {
            let x = (self.t / RISE).min(1.0) - 1.0;
            let c1 = 1.70158;
            1.0 + (c1 + 1.0) * x * x * x + c1 * x * x
        }
    }

    /// Moves it along; false once it is back in the pet.
    pub fn tick(&mut self, dt: f32) -> bool {
        self.t += dt;
        if !self.leaving && self.t > RISE + self.hold {
            self.leave();
        }
        if self.leaving && self.t >= SINK {
            return false;
        }
        let calm = if self.leaving { 0.0 } else { (self.t - RISE).max(0.0) };
        // While held out the hand waves a little (redrawn about 12 times a second).
        let wave = (calm * 6.0).sin() * calm.min(1.0);
        let out = self.out();
        let key = if calm > 0.0 { 2.0 + (calm * 20.0).floor() } else { out };
        if key == self.drawn {
            return true;
        }
        self.drawn = key;
        let u = out.max(0.0);
        let sc = 0.12 + 0.88 * u;
        let s = self.size * sc;
        let away = if self.from.0 < self.to.0 { 1.0 } else { -1.0 };
        let gesture = match self.show {
            Show::Hand(g) | Show::Paw(g) => g,
            Show::Flowers => Gesture::Hi,
        };
        // Each gesture moves its own way: waving, pumping, jabbing, stomping.
        let beat = (calm * 8.0).sin().abs() * calm.min(1.0);
        let (tilt, dx, dy) = match gesture {
            Gesture::Spread | Gesture::Hi => (wave * 0.35, wave * 1.5, 0.0),
            Gesture::Fist => (wave * 0.05, 0.0, -beat * 0.08 * s),
            Gesture::Point => (away * 0.8, away * beat * 0.05 * s, -beat * 0.04 * s),
            Gesture::Shush => (wave * 0.08, 0.0, 0.0),
            Gesture::Foot => (wave * 0.1, 0.0, -beat * 0.06 * s),
        };
        let c = (self.from.0 + (self.to.0 - self.from.0) * u + dx, self.from.1 + (self.to.1 - self.from.1) * u + dy);
        let mut cv = Canvas { px: vec![0; self.gw * self.gh], w: self.gw, h: self.gh };
        let m = self.m;
        let mut arm = Canvas { px: vec![0; self.gw * m * self.gh * m], w: self.gw * m, h: self.gh * m };
        let mf = m as f32;
        let from = self.from;
        let mut reach = |end: P, skin: u32| {
            arm_under(&mut arm, (from.0 * mf, from.1 * mf), (end.0 * mf, end.1 * mf), s * mf, mf, skin);
        };
        let thumb_left = self.from.0 < c.0;
        match self.show {
            Show::Flowers => {
                let fist = flowers(&mut cv, c, s, true);
                reach(fist, 0xFFF1_C27D);
                flowers(&mut cv, c, s, false);
            }
            Show::Paw(g) => {
                reach((c.0, c.1 + 0.3 * s), self.skin);
                let ext = match g {
                    Gesture::Fist => [0.0; 4],
                    Gesture::Point | Gesture::Shush => [0.0, 1.0, 0.0, 0.0],
                    _ => [1.0; 4],
                };
                hand(&mut cv, c, s, self.skin, thumb_left, tilt * 0.4, ext);
            }
            Show::Hand(Gesture::Spread) => {
                reach((c.0, c.1 + 0.3 * s), self.skin);
                waving_hand(&mut cv, c, s, thumb_left, tilt);
            }
            Show::Hand(Gesture::Foot) => {
                reach((c.0, c.1 + 0.3 * s), self.skin);
                foot(&mut cv, c, s, thumb_left, tilt);
            }
            Show::Hand(g) => {
                reach((c.0, c.1 + 0.4 * s), self.skin);
                gesture_hand(&mut cv, c, s, thumb_left, tilt, g);
            }
        }
        let (k, gw) = (self.k, self.gw);
        let (w, h) = (gw * k, self.gh * k);
        let fk = k / m;
        let buf = self.win.buffer();
        for y in 0..h {
            let src = &cv.px[(y / k) * gw..];
            let under = &arm.px[(y / fk) * arm.w..];
            for (x, o) in buf[y * w..(y + 1) * w].iter_mut().enumerate() {
                let c = src[x / k];
                *o = if c != 0 { c } else { under[x / fk] };
            }
        }
        self.win.present(self.pos.0, self.pos.1);
        true
    }

    /// A click sends it back.
    pub fn event(&mut self, kind: EvKind) {
        if kind == EvKind::LUp {
            self.leave();
        }
    }
}

/// Seconds a thrown poop flies, stays stuck, and takes to wipe off.
const FLY: f32 = 0.55;
const STUCK: f32 = 8.0;
const WIPE: f32 = 0.5;

/// A poop the pet throws at the screen: it flies at the viewer growing bigger, splats on the
/// glass, slides down a little, and wipes off after a while or when clicked.
pub struct Splat {
    win: PetWindow,
    from: (f32, f32),
    to: (f32, f32),
    /// The splat picture at low resolution, and its pixel size.
    low: Vec<u32>,
    lw: usize,
    lh: usize,
    k: usize,
    t: f32,
    stage: u8,
}

impl Splat {
    /// Thrown from `from` (the pet) toward `to` on the screen.
    pub fn new(area: RECT, from: (f32, f32), to: (f32, f32)) -> Splat {
        let ah = (area.bottom - area.top) as f32;
        let k = (ah / 150.0).round().max(3.0) as usize;
        let n = ((ah * 0.36) as usize / k).max(30);
        let low = draw_splat(n, n);
        Splat { win: PetWindow::create(WinKind::Pet), from, to, low, lw: n, lh: n, k, t: 0.0, stage: 0 }
    }

    pub fn hwnd(&self) -> usize {
        self.win.hwnd as usize
    }

    /// Just hit the screen (for the splat sound).
    pub fn landed(&self) -> bool {
        self.stage == 1 && self.t == 0.0
    }

    /// Moves it along; false once wiped off.
    pub fn tick(&mut self, dt: f32) -> bool {
        match self.stage {
            0 => {
                self.t = (self.t + dt).min(FLY);
                let u = self.t / FLY;
                // Grows from a dropping-sized blob as it comes at the viewer, on an arc.
                let ps = (self.k as f32 * (0.5 + 2.5 * u * u)).max(1.0) as usize;
                let (rw, rh) = (rows_w(POOP) * ps, POOP.len() * ps);
                let x = self.from.0 + (self.to.0 - self.from.0) * u;
                let y = self.from.1 + (self.to.1 - self.from.1) * u - (u * (1.0 - u)) * 400.0;
                self.win.resize(rw as i32, rh as i32);
                let buf = self.win.buffer();
                buf.fill(0);
                for (ry, row) in POOP.iter().enumerate() {
                    for (rx, b) in row.bytes().enumerate() {
                        let c = crate::character::palette(b);
                        if c != 0 {
                            for yy in 0..ps {
                                let o = (ry * ps + yy) * rw + rx * ps;
                                buf[o..o + ps].fill(c);
                            }
                        }
                    }
                }
                self.win.present(x as i32 - rw as i32 / 2, y as i32 - rh as i32 / 2);
                if self.t >= FLY {
                    self.stage = 1;
                    self.t = 0.0;
                    self.paint(1.0);
                    self.place();
                }
            }
            1 => {
                if self.t > 0.0 || dt > 0.0 {
                    self.t += dt;
                }
                // Slides down the glass slowly.
                if self.t >= STUCK {
                    self.wipe();
                } else {
                    self.place();
                }
            }
            _ => {
                self.t += dt;
                if self.t >= WIPE {
                    return false;
                }
                self.paint(1.0 - self.t / WIPE);
                self.place();
            }
        }
        true
    }

    fn place(&mut self) {
        let (w, h) = (self.win.w, self.win.h);
        let slide = if self.stage >= 1 { (self.t.min(STUCK) * 4.0) as i32 } else { 0 };
        self.win.present(self.to.0 as i32 - w / 2, self.to.1 as i32 - h / 2 + slide);
    }

    fn paint(&mut self, alpha: f32) {
        let (k, lw, lh) = (self.k, self.lw, self.lh);
        let (w, h) = (lw * k, lh * k);
        if self.win.w != w as i32 || self.win.h != h as i32 {
            self.win.resize(w as i32, h as i32);
        }
        let a = (alpha.clamp(0.0, 1.0) * 256.0) as u32;
        let low = &self.low;
        let buf = self.win.buffer();
        for y in 0..h {
            let src = &low[(y / k) * lw..];
            for (x, o) in buf[y * w..(y + 1) * w].iter_mut().enumerate() {
                let c = src[x / k];
                *o = if a >= 256 {
                    c
                } else {
                    let ch = |s: u32| ((((c >> s) & 255) * a) >> 8) << s;
                    ch(24) | ch(16) | ch(8) | ch(0)
                };
            }
        }
    }

    /// Wipes it off now.
    pub fn wipe(&mut self) {
        if self.stage == 1 {
            self.stage = 2;
            self.t = 0.0;
        }
    }

    /// A click wipes it off.
    pub fn event(&mut self, kind: EvKind) {
        if kind == EvKind::LUp {
            self.wipe();
        }
    }
}

/// Seconds a crack stays on the glass, and takes to fade.
const CRACK_LIFE: f32 = 20.0;
const CRACK_FADE: f32 = 2.0;

/// Cracked glass where the pet punched or kicked a window frame or the edge of the screen:
/// jagged lines running out from the hit, drawn once and faded out after a while.
pub struct Crack {
    win: PetWindow,
    pos: (i32, i32),
    low: Vec<u32>,
    n: usize,
    k: usize,
    t: f32,
    shown: f32,
}

impl Crack {
    /// `at`: the point hit, screen px. `size`: width of the cracked patch.
    pub fn new(at: (f32, f32), size: f32, seed: u64) -> Crack {
        let k = (size / 110.0).round().max(2.0) as usize;
        let n = (size as usize / k).max(24);
        let low = draw_crack(n, &mut Rng::seeded(seed));
        let half = (n * k / 2) as f32;
        let mut c = Crack { win: PetWindow::create(WinKind::Overlay), pos: ((at.0 - half) as i32, (at.1 - half) as i32), low, n, k, t: 0.0, shown: -1.0 };
        c.paint(1.0);
        c
    }

    pub fn hwnd(&self) -> usize {
        self.win.hwnd as usize
    }

    /// False once faded away.
    pub fn tick(&mut self, dt: f32) -> bool {
        self.t += dt;
        let a = ((CRACK_LIFE - self.t) / CRACK_FADE).clamp(0.0, 1.0);
        if a <= 0.0 {
            return false;
        }
        // Repainted in tenths only, while fading.
        let step = (a * 10.0).ceil() / 10.0;
        if step != self.shown {
            self.paint(step);
        }
        true
    }

    fn paint(&mut self, alpha: f32) {
        self.shown = alpha;
        let (k, n) = (self.k, self.n);
        let w = n * k;
        if self.win.w != w as i32 {
            self.win.resize(w as i32, w as i32);
        }
        let low = &self.low;
        let buf = self.win.buffer();
        for y in 0..w {
            let src = &low[(y / k) * n..];
            for (x, o) in buf[y * w..(y + 1) * w].iter_mut().enumerate() {
                *o = fade(src[x / k], alpha);
            }
        }
        self.win.present(self.pos.0, self.pos.1);
    }
}

/// A premultiplied color scaled by `alpha`.
fn fade(c: u32, alpha: f32) -> u32 {
    let a = (alpha.clamp(0.0, 1.0) * 256.0) as u32;
    if a >= 256 {
        return c;
    }
    let ch = |s: u32| ((((c >> s) & 255) * a) >> 8) << s;
    ch(24) | ch(16) | ch(8) | ch(0)
}

/// Light crack lines with a dark edge, out from the middle of an n x n patch.
fn draw_crack(n: usize, rng: &mut Rng) -> Vec<u32> {
    const LINE: u32 = 0xFFF4_F8FF;
    const EDGE: u32 = 0x8C00_0000;
    let mut px = vec![0u32; n * n];
    let c = n as f32 / 2.0;
    let mut segs: Vec<(P, P)> = Vec::new();
    let rays = 7 + (rng.next_u64() % 4) as usize;
    let mut rings: Vec<Vec<P>> = vec![Vec::new(); 2];
    for i in 0..rays {
        let mut a = i as f32 / rays as f32 * std::f32::consts::TAU + rng.range(-0.3, 0.3);
        let mut p = (c, c);
        let reach = n as f32 * rng.range(0.3, 0.48);
        let mut gone = 0.0;
        while gone < reach {
            let l = n as f32 * rng.range(0.05, 0.11);
            a += rng.range(-0.35, 0.35);
            let q = (p.0 + a.cos() * l, p.1 + a.sin() * l);
            segs.push((p, q));
            // A short twig off the side now and then.
            if rng.chance(0.3) {
                let b = a + rng.sign() * rng.range(0.5, 1.0);
                let tl = l * rng.range(0.5, 0.9);
                segs.push((q, (q.0 + b.cos() * tl, q.1 + b.sin() * tl)));
            }
            for (j, r) in [0.33f32, 0.62].iter().enumerate() {
                if gone < reach * r && gone + l >= reach * r {
                    rings[j].push(q);
                }
            }
            gone += l;
            p = q;
        }
    }
    // Rings of cracks joining neighbouring rays, like a spider web.
    for ring in &rings {
        for (i, &p) in ring.iter().enumerate() {
            if ring.len() > 2 && rng.chance(0.75) {
                segs.push((p, ring[(i + 1) % ring.len()]));
            }
        }
    }
    let mut plot = |x: i32, y: i32, col: u32, over: bool| {
        if x >= 0 && y >= 0 && (x as usize) < n && (y as usize) < n {
            let o = &mut px[y as usize * n + x as usize];
            if over || *o == 0 {
                *o = col;
            }
        }
    };
    for pass in 0..2 {
        for &(a, b) in &segs {
            let steps = ((b.0 - a.0).abs().max((b.1 - a.1).abs()).ceil() as i32).max(1);
            for s in 0..=steps {
                let t = s as f32 / steps as f32;
                let (x, y) = ((a.0 + (b.0 - a.0) * t) as i32, (a.1 + (b.1 - a.1) * t) as i32);
                if pass == 0 {
                    plot(x + 1, y + 1, EDGE, false);
                } else {
                    plot(x, y, LINE, true);
                }
            }
        }
    }
    // The crushed spot in the middle.
    let ci = c as i32;
    for dy in -2..=2i32 {
        for dx in -2..=2i32 {
            if dx * dx + dy * dy <= 5 {
                plot(ci + dx, ci + dy, if dx * dx + dy * dy >= 4 { EDGE } else { LINE }, true);
            }
        }
    }
    px
}

/// Seconds the screen flickers with stripes after a kick.
const GLITCH_TIME: f32 = 1.2;

/// Broken-screen stripes: bright vertical lines and torn bands flickering over a strip of the
/// screen for a moment.
pub struct Glitch {
    win: PetWindow,
    pos: (i32, i32),
    w: usize,
    h: usize,
    t: f32,
    next: f32,
    rng: Rng,
}

impl Glitch {
    /// Around screen x `at` on the monitor `area`.
    pub fn new(at: f32, area: RECT, seed: u64) -> Glitch {
        let aw = (area.right - area.left).max(1);
        let w = 520.min(aw);
        let x = (at as i32 - w / 2).clamp(area.left, area.right - w);
        let h = area.bottom - area.top;
        let mut win = PetWindow::create(WinKind::Overlay);
        win.resize(w, h);
        Glitch { win, pos: (x, area.top), w: w as usize, h: h as usize, t: 0.0, next: 0.0, rng: Rng::seeded(seed) }
    }

    pub fn hwnd(&self) -> usize {
        self.win.hwnd as usize
    }

    /// False once over.
    pub fn tick(&mut self, dt: f32) -> bool {
        self.t += dt;
        if self.t >= GLITCH_TIME {
            return false;
        }
        if self.t >= self.next {
            self.next = self.t + 0.07;
            self.draw();
        }
        true
    }

    fn draw(&mut self) {
        const COLORS: [u32; 6] = [0xFF00FF, 0x00FF66, 0x00E5FF, 0xFFFFFF, 0x000000, 0xFFE600];
        let (w, h) = (self.w, self.h);
        let rng = &mut self.rng;
        let buf = self.win.buffer();
        buf.fill(0);
        let pick = |rng: &mut Rng| {
            let c = COLORS[(rng.next_u64() % COLORS.len() as u64) as usize];
            fade(0xFF00_0000 | c, rng.range(0.55, 0.9))
        };
        for _ in 0..5 + rng.next_u64() % 7 {
            let x0 = (rng.f32() * w as f32) as usize;
            let sw = if rng.chance(0.5) { 1 + (rng.next_u64() % 2) as usize } else { 3 + (rng.next_u64() % 16) as usize };
            let (y0, y1) = if rng.chance(0.6) { (0, h) } else {
                let a = (rng.f32() * h as f32) as usize;
                (a, (a + (rng.range(0.1, 0.5) * h as f32) as usize).min(h))
            };
            let c = pick(rng);
            for y in y0..y1 {
                let row = &mut buf[y * w..(y + 1) * w];
                row[x0.min(w)..(x0 + sw).min(w)].fill(c);
            }
        }
        for _ in 0..2 + rng.next_u64() % 3 {
            let y0 = (rng.f32() * h as f32) as usize;
            let bh = 2 + (rng.next_u64() % 6) as usize;
            let c = pick(rng);
            for y in y0..(y0 + bh).min(h) {
                buf[y * w..(y + 1) * w].fill(c);
            }
        }
        self.win.present(self.pos.0, self.pos.1);
    }
}

const POOP: &[&str] = &["...K...", "..KbK..", ".KbbbK.", "KbbbbbK", "KKKKKKK"];

fn rows_w(rows: &[&str]) -> usize {
    rows.iter().map(|r| r.len()).max().unwrap_or(1)
}

/// A brown splat with droplets and drips, on a transparent background.
fn draw_splat(w: usize, h: usize) -> Vec<u32> {
    let mut c = Canvas { px: vec![0; w * h], w, h };
    let (cx, cy, s) = (w as f32 / 2.0, h as f32 * 0.42, w as f32);
    let brown = 0xFF8B_5A2B;
    let light = 0xFFB0_7A45;
    let blobs: Vec<(P, f32)> = (0..9)
        .map(|i| {
            let a = i as f32 * 0.7 + 0.3;
            let r = s * (0.07 + 0.04 * ((i * 7 % 5) as f32 / 4.0));
            ((cx + a.cos() * s * 0.13, cy + a.sin() * s * 0.11), r)
        })
        .collect();
    let drips = [(-0.12, 0.3), (0.02, 0.42), (0.14, 0.26)];
    let drops: Vec<(P, f32)> = (0..8)
        .map(|i| {
            let a = i as f32 * 0.8 + 0.5;
            let d = s * (0.3 + 0.08 * ((i * 3 % 4) as f32 / 3.0));
            ((cx + a.cos() * d, cy + a.sin() * d * 0.85), s * (0.018 + 0.012 * (i % 3) as f32))
        })
        .collect();
    let shape = |p: P| {
        let mut d = circle(p, (cx, cy), s * 0.17);
        for &(c0, r) in &blobs {
            d = d.min(circle(p, c0, r));
        }
        for &(dx, l) in &drips {
            let x = cx + dx * s;
            d = d.min(capsule(p, (x, cy), (x, cy + l * s), s * 0.03));
            d = d.min(circle(p, (x, cy + l * s), s * 0.042));
        }
        for &(c0, r) in &drops {
            d = d.min(circle(p, c0, r));
        }
        d
    };
    c.paint(shape, brown, INK, 1.5);
    c.paint(|p| ellipse(p, (cx - s * 0.06, cy - s * 0.06), (s * 0.07, s * 0.04), -0.5), light, light, 0.0);
    c.paint(|p| circle(p, (cx + s * 0.08, cy + s * 0.02), s * 0.025), light, light, 0.0);
    for &(dx, l) in &drips {
        let x = cx + dx * s - s * 0.012;
        c.paint(|p| circle(p, (x, cy + l * s - s * 0.01), s * 0.012), light, light, 0.0);
    }
    c.px
}

type P = (f32, f32);

fn len(p: P) -> f32 {
    p.0.hypot(p.1)
}

fn circle(p: P, c: P, r: f32) -> f32 {
    len((p.0 - c.0, p.1 - c.1)) - r
}

fn capsule(p: P, a: P, b: P, r: f32) -> f32 {
    let (pa, ba) = ((p.0 - a.0, p.1 - a.1), (b.0 - a.0, b.1 - a.1));
    let h = ((pa.0 * ba.0 + pa.1 * ba.1) / (ba.0 * ba.0 + ba.1 * ba.1)).clamp(0.0, 1.0);
    len((pa.0 - ba.0 * h, pa.1 - ba.1 * h)) - r
}

fn round_box(p: P, c: P, half: P, r: f32) -> f32 {
    let q = ((p.0 - c.0).abs() - half.0 + r, (p.1 - c.1).abs() - half.1 + r);
    len((q.0.max(0.0), q.1.max(0.0))) + q.0.max(q.1).min(0.0) - r
}

/// Ellipse turned by `a` radians (approximate distance, fine for filling and outlines).
fn ellipse(p: P, c: P, r: P, a: f32) -> f32 {
    let (dx, dy) = (p.0 - c.0, p.1 - c.1);
    let (s, co) = a.sin_cos();
    let (u, v) = (dx * co + dy * s, -dx * s + dy * co);
    (len((u / r.0, v / r.1)) - 1.0) * r.0.min(r.1)
}

/// Convex polygon given clockwise or counter-clockwise.
fn polygon(p: P, pts: &[P]) -> f32 {
    let n = pts.len();
    let area: f32 = (0..n).map(|i| pts[i].0 * pts[(i + 1) % n].1 - pts[(i + 1) % n].0 * pts[i].1).sum();
    let sign = if area > 0.0 { 1.0 } else { -1.0 };
    (0..n)
        .map(|i| {
            let (a, b) = (pts[i], pts[(i + 1) % n]);
            let (ex, ey) = (b.0 - a.0, b.1 - a.1);
            let l = ex.hypot(ey).max(1e-6);
            -sign * (ex * (p.1 - a.1) - ey * (p.0 - a.0)) / l
        })
        .fold(f32::MIN, f32::max)
}

/// Pixel-art canvas: hard-edged shapes with a dark inner outline.
struct Canvas {
    px: Vec<u32>,
    w: usize,
    h: usize,
}

impl Canvas {
    fn paint(&mut self, f: impl Fn(P) -> f32, fill: u32, line: u32, lw: f32) {
        let all = (0, 0, self.w, self.h);
        self.paint_in(f, fill, line, lw, all);
    }

    /// Paints only inside the box (x0, y0, x1, y1).
    fn paint_in(&mut self, f: impl Fn(P) -> f32, fill: u32, line: u32, lw: f32, b: (usize, usize, usize, usize)) {
        for y in b.1..b.3 {
            for x in b.0..b.2 {
                let d = f((x as f32 + 0.5, y as f32 + 0.5));
                if d < 0.0 {
                    self.px[y * self.w + x] = if d > -lw { line } else { fill };
                }
            }
        }
    }
}

fn mix(a: u32, b: u32, t: f32) -> u32 {
    let ch = |s: u32| {
        let (x, y) = (((a >> s) & 255) as f32, ((b >> s) & 255) as f32);
        ((x + (y - x) * t).round() as u32) << s
    };
    0xFF00_0000 | ch(16) | ch(8) | ch(0)
}

/// The arm from the pet's raised hand to the giant one: as thin as the pet's own arm where it
/// leaves the pet, thick near the viewer. `m`: canvas pixels per hand pixel, so the outline
/// grows from one pixel to the hand's.
fn arm_under(c: &mut Canvas, from: P, to: P, s: f32, m: f32, skin: u32) {
    let (ra, rb) = (1.8, s * 0.13);
    let (la, lb) = (1.0, 1.6 * m);
    let shape = |p: P| {
        let (pa, ba) = ((p.0 - from.0, p.1 - from.1), (to.0 - from.0, to.1 - from.1));
        let t = ((pa.0 * ba.0 + pa.1 * ba.1) / (ba.0 * ba.0 + ba.1 * ba.1).max(1e-6)).clamp(0.0, 1.0);
        let d = len((pa.0 - ba.0 * t, pa.1 - ba.1 * t)) - (ra + (rb - ra) * t * t);
        // Distance in outline widths, so `paint` draws an outline that thickens along the arm.
        d / (la + (lb - la) * t)
    };
    let pad = rb + 2.0;
    let x0 = (from.0.min(to.0) - pad).max(0.0) as usize;
    let y0 = (from.1.min(to.1) - pad).max(0.0) as usize;
    let x1 = ((from.0.max(to.0) + pad) as usize + 1).min(c.w);
    let y1 = ((from.1.max(to.1) + pad) as usize + 1).min(c.h);
    c.paint_in(shape, skin, INK, 1.0, (x0, y0, x1, y1));
}

/// Skin of the waving hand and its shades.
pub const HAND_SKIN: u32 = 0xFFF2_B4A4;
const HAND_SHADE: u32 = 0xFFDF_9A8C;
const HAND_LIGHT: u32 = 0xFFF8_C8BA;
const BLACK: u32 = 0xFF10_0C10;

/// Maps a screen point into a hand's own frame: unturned by `tilt` about `wrist`, and mirrored
/// so the thumb is always on the left.
fn hand_frame(wrist: P, tilt: f32, thumb_left: bool) -> impl Fn(P) -> P {
    let side = if thumb_left { 1.0 } else { -1.0 };
    let (sn, cs) = tilt.sin_cos();
    move |p: P| {
        let (dx, dy) = (p.0 - wrist.0, p.1 - wrist.1);
        let (x, y) = (dx * cs + dy * sn, -dx * sn + dy * cs);
        (wrist.0 + x * side, wrist.1 + y)
    }
}

/// A chunky pixel-art hand making a gesture (hi, fist, point, shush), fingers side by side with
/// black lines between them, like a classic pixel cursor hand.
fn gesture_hand(c: &mut Canvas, ctr: P, s: f32, thumb_left: bool, tilt: f32, g: Gesture) {
    let (cx, cy) = ctr;
    let at = |fx: f32, fy: f32| (cx + fx * s, cy + (fy - 0.5) * s);
    let local = hand_frame(at(0.0, 0.95), tilt, thumb_left);
    // Index to little finger: x, top when straight, extended or curled.
    let tops = [0.12, 0.05, 0.1, 0.2];
    let xs = [-0.15, -0.05, 0.05, 0.15];
    let straight: [bool; 4] = match g {
        Gesture::Fist => [false; 4],
        Gesture::Point | Gesture::Shush => [true, false, false, false],
        _ => [true; 4],
    };
    let hw = 0.052 * s;
    let top = |i: usize| if straight[i] { tops[i] } else { 0.36 };
    let finger = |p: P, i: usize| {
        let t = top(i);
        round_box(p, at(xs[i], (t + 0.6) / 2.0), (hw, (0.6 - t) / 2.0 * s), 0.045 * s)
    };
    let open = g == Gesture::Hi;
    let thumb = if open { (at(-0.19, 0.7), at(-0.33, 0.5)) } else { (at(-0.24, 0.56), at(0.02, 0.5)) };
    let palm = |p: P| {
        let d = round_box(p, at(0.0, 0.66), (0.2 * s, 0.2 * s), 0.07 * s);
        d.min(capsule(p, at(0.0, 0.8), at(0.0, 1.0), 0.15 * s))
    };
    let silhouette = |p: P| {
        let q = local(p);
        let mut d = palm(q);
        for i in 0..4 {
            d = d.min(finger(q, i));
        }
        if open { d.min(capsule(q, thumb.0, thumb.1, 0.06 * s)) } else { d }
    };
    c.paint(silhouette, HAND_SKIN, BLACK, 1.0);
    // Black lines between the fingers, down to where the palm starts.
    for i in 0..3 {
        let x = (xs[i] + xs[i + 1]) / 2.0;
        let from = top(i).max(top(i + 1)) + 0.04;
        let line = |p: P| {
            let q = local(p);
            if silhouette(p) < 0.0 { capsule(q, at(x, from), at(x, 0.5), 0.5) } else { 1.0 }
        };
        c.paint(line, BLACK, BLACK, 0.0);
    }
    if !open {
        // The thumb lies across the curled fingers.
        c.paint(|p| capsule(local(p), thumb.0, thumb.1, 0.058 * s), HAND_SKIN, BLACK, 1.0);
    }
    c.paint(|p| if silhouette(p) < -1.5 { ellipse(local(p), at(0.05, 0.72), (0.07 * s, 0.05 * s), 0.0) } else { 1.0 }, HAND_LIGHT, HAND_LIGHT, 0.0);
}

/// The sole of a bare foot, toes up, big toe on the thumb side.
fn foot(c: &mut Canvas, ctr: P, s: f32, thumb_left: bool, tilt: f32) {
    let (cx, cy) = ctr;
    let at = |fx: f32, fy: f32| (cx + fx * s, cy + (fy - 0.5) * s);
    let local = hand_frame(at(0.0, 0.95), tilt, thumb_left);
    let sole = |p: P| {
        let q = local(p);
        let d = ellipse(q, at(0.0, 0.47), (0.21 * s, 0.19 * s), 0.0);
        let d = d.min(ellipse(q, at(0.02, 0.78), (0.15 * s, 0.17 * s), 0.0));
        d.min(round_box(q, at(0.01, 0.62), (0.15 * s, 0.16 * s), 0.08 * s))
    };
    c.paint(sole, HAND_SKIN, BLACK, 1.0);
    for &(fx, fy, r) in &[(-0.16, 0.2, 0.075), (-0.05, 0.18, 0.055), (0.04, 0.21, 0.05), (0.12, 0.25, 0.045), (0.18, 0.31, 0.04)] {
        c.paint(|p| circle(local(p), at(fx, fy), r * s), HAND_SKIN, BLACK, 1.0);
    }
    // Pink pads on the ball and the heel, the arch in shade.
    c.paint(|p| if sole(p) < -1.5 { ellipse(local(p), at(-0.02, 0.45), (0.13 * s, 0.08 * s), 0.0) } else { 1.0 }, HAND_SHADE, HAND_SHADE, 0.0);
    c.paint(|p| if sole(p) < -1.5 { ellipse(local(p), at(0.02, 0.8), (0.09 * s, 0.08 * s), 0.0) } else { 1.0 }, HAND_SHADE, HAND_SHADE, 0.0);
    c.paint(|p| if sole(p) < -1.5 { ellipse(local(p), at(0.1, 0.62), (0.04 * s, 0.1 * s), 0.0) } else { 1.0 }, HAND_LIGHT, HAND_LIGHT, 0.0);
}

/// A chunky pixel-art hand, five fingers spread wide and the thumb out low, palm to the viewer.
/// `thumb_left`: the thumb is on the left. `tilt`: turned about the wrist (radians, waving).
fn waving_hand(c: &mut Canvas, ctr: P, s: f32, thumb_left: bool, tilt: f32) {
    let (cx, cy) = ctr;
    let side = if thumb_left { 1.0 } else { -1.0 };
    let wrist = (cx, cy + 0.45 * s);
    let (sn, cs) = tilt.sin_cos();
    // Into the hand's own frame: unturned, thumb on the left.
    let local = move |p: P| {
        let (dx, dy) = (p.0 - wrist.0, p.1 - wrist.1);
        let (x, y) = (dx * cs + dy * sn, -dx * sn + dy * cs);
        (wrist.0 + x * side, wrist.1 + y)
    };
    let at = |fx: f32, fy: f32| (cx + fx * s, cy + (fy - 0.5) * s);
    let r = 0.065 * s;
    // Finger bases, angles from upright (degrees) and lengths.
    let fingers: Vec<(P, P)> = [(-0.15, 0.48, -26.0, 0.3), (-0.04, 0.45, -7.0, 0.36), (0.08, 0.46, 13.0, 0.32), (0.18, 0.53, 33.0, 0.25)]
        .iter()
        .map(|&(fx, fy, deg, l): &(f32, f32, f32, f32)| {
            let a = deg.to_radians();
            let b = at(fx, fy);
            (b, (b.0 + a.sin() * l * s, b.1 - a.cos() * l * s))
        })
        .collect();
    let ta = (-66f32).to_radians();
    let tb = at(-0.19, 0.7);
    let thumb = (tb, (tb.0 + ta.sin() * 0.27 * s, tb.1 - ta.cos() * 0.27 * s));
    let shape = |p: P| {
        let p = local(p);
        let mut d = circle(p, at(0.02, 0.67), 0.23 * s);
        d = d.min(round_box(p, at(0.01, 0.58), (0.21 * s, 0.13 * s), 0.08 * s));
        d = d.min(capsule(p, at(0.0, 0.75), at(0.0, 0.98), 0.16 * s));
        for &(a, b) in &fingers {
            d = d.min(capsule(p, a, b, r));
        }
        d.min(capsule(p, thumb.0, thumb.1, r * 1.1))
    };
    c.paint(shape, HAND_SKIN, BLACK, 1.0);
    // A darker edge down one side of each finger, light pads at their roots, the thumb crease.
    let inside = |p: P| shape(p) < -1.0;
    for &(a, b) in fingers.iter().chain(std::iter::once(&thumb)) {
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let l = dx.hypot(dy).max(1e-3);
        let n = (-dy / l * r * 0.5, dx / l * r * 0.5);
        c.paint(|p| if inside(p) { capsule(local(p), (a.0 + n.0, a.1 + n.1), (b.0 + n.0, b.1 + n.1), r * 0.35) } else { 1.0 }, HAND_SHADE, HAND_SHADE, 0.0);
        c.paint(|p| if inside(p) { circle(local(p), (a.0 + dx * 0.05, a.1 + dy * 0.05), r * 0.75) } else { 1.0 }, HAND_LIGHT, HAND_LIGHT, 0.0);
    }
    c.paint(|p| if inside(p) { capsule(local(p), at(-0.12, 0.62), at(0.03, 0.86), 0.6) } else { 1.0 }, HAND_SHADE, HAND_SHADE, 0.0);
    c.paint(|p| if inside(p) { capsule(local(p), at(0.03, 0.86), at(0.12, 0.92), 0.6) } else { 1.0 }, HAND_SHADE, HAND_SHADE, 0.0);
}

/// An open hand (`paw`: four toes with beans) centered at `c`, `s` px tall, fingers up.
/// `thumb_left`: the thumb is on the left. `spread`: extra finger spread (radians).
fn hand(c: &mut Canvas, ctr: P, s: f32, skin: u32, thumb_left: bool, spread: f32, ext: [f32; 4]) {
    let paw = true;
    let (cx, cy) = ctr;
    let y = |f: f32| cy + (f - 0.5) * s;
    let side = if thumb_left { -1.0 } else { 1.0 };
    let dark = mix(skin, INK, 0.35);
    let light = mix(skin, 0xFFFF_FFFF, 0.3);
    let (fr, fl) = if paw { (0.075 * s, 0.62) } else { (0.043 * s, 1.0) };
    let base_y = y(0.47);
    let set: &[(f32, f32, f32)] = if paw {
        &[(-0.12, -20.0, 0.22), (-0.045, -7.0, 0.26), (0.045, 7.0, 0.26), (0.12, 20.0, 0.22)]
    } else {
        &[(-0.12, -16.0, 0.21), (-0.04, -5.0, 0.26), (0.04, 5.0, 0.25), (0.12, 16.0, 0.19)]
    };
    let fingers: Vec<(P, P)> = set
        .iter()
        .zip(ext)
        .map(|(&(dx, deg, l), e)| {
            let l = l * (0.3 + 0.7 * e);
            let dx = -dx * side;
            let a = (-deg * side).to_radians() + spread * dx.signum();
            let b = (cx + dx * s, base_y);
            (b, (b.0 + a.sin() * l * fl * s, b.1 - a.cos() * l * fl * s))
        })
        .collect();
    let ta = (58f32 * side).to_radians();
    let tb = (cx + side * 0.15 * s, y(0.6));
    let thumb = (tb, (tb.0 + ta.sin() * 0.17 * s, tb.1 - ta.cos() * 0.17 * s));
    let palm = (cx, y(0.58));
    let shape = |p: P| {
        let mut d = round_box(p, palm, (if paw { 0.18 } else { 0.17 } * s, 0.15 * s), 0.08 * s);
        d = d.min(capsule(p, (cx, y(0.7)), (cx, y(0.82)), 0.13 * s));
        for &(a, b) in &fingers {
            d = d.min(capsule(p, a, b, fr));
        }
        if !paw {
            d = d.min(capsule(p, thumb.0, thumb.1, fr * 1.15));
        }
        d
    };
    c.paint(shape, skin, INK, 1.6);
    c.paint(|p| ellipse(p, (palm.0 - side * 0.03 * s, palm.1 + 0.01 * s), (0.09 * s, 0.07 * s), 0.3 * side), light, light, 0.0);
    if paw {
        let pink = 0xFFFF_8FAB;
        let pink_d = 0xFFD9_4F8C;
        c.paint(|p| ellipse(p, (cx, y(0.6)), (0.11 * s, 0.08 * s), 0.0), pink, pink_d, 1.2);
        for &(a, b) in &fingers {
            let t = (b.0 + (a.0 - b.0) * 0.2, b.1 + (a.1 - b.1) * 0.2);
            c.paint(|p| circle(p, t, fr * 0.58), pink, pink_d, 1.0);
        }
    } else {
        // Palm creases and nails.
        c.paint(|p| capsule(p, (cx - 0.12 * s, y(0.55)), (cx + 0.05 * s, y(0.52)), 0.5), dark, dark, 0.0);
        c.paint(|p| capsule(p, (cx - 0.1 * s, y(0.63)), (cx + 0.08 * s, y(0.6)), 0.5), dark, dark, 0.0);
        let nail = mix(skin, 0xFFFF_FFFF, 0.55);
        for &(a, b) in fingers.iter().chain(std::iter::once(&thumb)) {
            let t = (b.0 + (a.0 - b.0) * 0.12, b.1 + (a.1 - b.1) * 0.12);
            c.paint(|p| circle(p, t, fr * 0.55), nail, dark, 1.0);
        }
    }
}

/// A bouquet centered at `c`, `s` px tall, with a fist holding the cone. With `fist_only` it
/// draws nothing and returns where the fist is (so the arm can be drawn under it first).
fn flowers(c: &mut Canvas, ctr: P, s: f32, fist_only: bool) -> P {
    let (cx, cy) = ctr;
    let y = |f: f32| cy + (f - 0.5) * s;
    let fist = (cx, y(0.86));
    if fist_only {
        return fist;
    }
    let green = 0xFF5C_B85C;
    let green_d = 0xFF3F_9E52;
    for &(dx, fy, a) in &[(-0.3, 0.42, -0.9), (0.3, 0.42, 0.9), (-0.18, 0.2, -0.4), (0.2, 0.22, 0.5), (0.0, 0.14, 0.1)] {
        c.paint(|p| ellipse(p, (cx + dx * s, y(fy)), (0.05 * s, 0.11 * s), a), green, INK, 1.4);
        c.paint(|p| capsule(p, (cx + dx * s * 0.9, y(fy) + 0.02 * s), (cx + dx * s * 0.4, y(fy) + 0.09 * s), 0.4), green_d, green_d, 0.0);
    }
    let heads: [(f32, f32, f32, u32); 8] = [
        (-0.1, 0.17, 0.095, 0xFFFF_8FAB),
        (0.12, 0.19, 0.09, 0xFFFF_D25A),
        (-0.24, 0.31, 0.1, 0xFFB7_7BE8),
        (0.25, 0.32, 0.1, 0xFFFF_4D6D),
        (0.01, 0.31, 0.11, 0xFFFF_FFFF),
        (-0.15, 0.45, 0.1, 0xFFFF_4D6D),
        (0.15, 0.46, 0.1, 0xFFFF_8FAB),
        (0.0, 0.5, 0.08, 0xFFFF_D25A),
    ];
    for (i, &(dx, fy, r, col)) in heads.iter().enumerate() {
        let (fx, fy, r) = (cx + dx * s, y(fy), r * s);
        let dark = mix(col, INK, 0.25);
        let turn = i as f32 * 0.7;
        for k in 0..5 {
            let a = turn + k as f32 * std::f32::consts::TAU / 5.0;
            let pc = (fx + a.cos() * r * 0.55, fy + a.sin() * r * 0.55);
            c.paint(|p| circle(p, pc, r * 0.5), col, INK, 1.4);
            let hi = mix(col, 0xFFFF_FFFF, 0.35);
            c.paint(|p| circle(p, (pc.0 + a.cos() * r * 0.1, pc.1 + a.sin() * r * 0.1), r * 0.18), hi, hi, 0.0);
        }
        let mid = if col == 0xFFFF_D25A { 0xFFD9_803A } else { 0xFFFF_D25A };
        c.paint(|p| circle(p, (fx, fy), r * 0.32), mid, dark, 1.2);
    }
    // Paper cone, striped.
    let cone = [(cx - 0.3 * s, y(0.52)), (cx + 0.3 * s, y(0.52)), (cx + 0.04 * s, y(0.98)), (cx - 0.04 * s, y(0.98))];
    c.paint(|p| polygon(p, &cone), 0xFFFF_F3E0, INK, 1.6);
    let stripe = 0xFFF5_D9B0;
    for py in 0..c.h {
        for px in 0..c.w {
            let p = (px as f32 + 0.5, py as f32 + 0.5);
            if polygon(p, &cone) < -2.0 && ((px + py) / 5) % 3 == 0 {
                c.px[py * c.w + px] = stripe;
            }
        }
    }
    // Ribbon bow.
    let red = 0xFFFF_4D6D;
    let by = y(0.66);
    for &(side, a) in &[(-1.0f32, 0.35f32), (1.0, -0.35)] {
        c.paint(|p| capsule(p, (cx, by), (cx + side * 0.06 * s, by + 0.12 * s), 0.025 * s), red, INK, 1.3);
        c.paint(|p| ellipse(p, (cx + side * 0.085 * s, by - 0.01 * s), (0.08 * s, 0.045 * s), a), red, INK, 1.4);
    }
    c.paint(|p| circle(p, (cx, by), 0.035 * s), mix(red, INK, 0.2), INK, 1.3);
    // The fist around the cone: a round block with four knuckle lines.
    let skin = 0xFFF1_C27D;
    let dark = mix(skin, INK, 0.35);
    c.paint(|p| round_box(p, fist, (0.11 * s, 0.075 * s), 0.05 * s), skin, INK, 1.6);
    for i in 1..4 {
        let x = fist.0 - 0.11 * s + i as f32 * 0.055 * s;
        c.paint(|p| capsule(p, (x, fist.1 - 0.06 * s), (x, fist.1 - 0.01 * s), 0.5), dark, dark, 0.0);
    }
    // A few hearts floating around.
    for &(dx, fy, r) in &[(-0.4, 0.12, 0.04), (0.38, 0.08, 0.05), (0.42, 0.4, 0.035), (-0.42, 0.5, 0.03)] {
        let (hx, hy, r) = (cx + dx * s, y(fy), r * s);
        let heart = |p: P| {
            let a = circle(p, (hx - r * 0.5, hy), r * 0.6);
            let b = circle(p, (hx + r * 0.5, hy), r * 0.6);
            let t = polygon(p, &[(hx - r * 1.05, hy + r * 0.2), (hx + r * 1.05, hy + r * 0.2), (hx, hy + r * 1.3)]);
            a.min(b).min(t)
        };
        c.paint(heart, red, INK, 1.2);
    }
    fist
}

#[cfg(test)]
mod tests {
    use super::*;

    const GESTURES: [Gesture; 6] = [Gesture::Spread, Gesture::Hi, Gesture::Fist, Gesture::Point, Gesture::Shush, Gesture::Foot];

    /// Scenes 0..6 are the person's gestures, 6..12 the paw's, 12 flowers, 13 the splat.
    fn scene(show: usize, w: usize, h: usize) -> Vec<u32> {
        let mut c = Canvas { px: vec![0; w * h], w, h };
        let (from, to, s) = ((w as f32 * 0.08, h as f32 * 0.92), (w as f32 * 0.62, h as f32 * 0.45), h as f32 * 0.6);
        match show {
            0..=5 => {
                arm_under(&mut c, from, (to.0, to.1 + 0.3 * s), s, 1.0, HAND_SKIN);
                match GESTURES[show] {
                    Gesture::Spread => waving_hand(&mut c, to, s, true, 0.0),
                    Gesture::Foot => foot(&mut c, to, s, true, 0.0),
                    Gesture::Point => gesture_hand(&mut c, to, s, true, 0.8, Gesture::Point),
                    g => gesture_hand(&mut c, to, s, true, 0.0, g),
                }
            }
            6..=11 => {
                arm_under(&mut c, from, (to.0, to.1 + 0.3 * s), s, 1.0, 0xFFF4_A259);
                let ext = match GESTURES[show - 6] {
                    Gesture::Fist => [0.0; 4],
                    Gesture::Point | Gesture::Shush => [0.0, 1.0, 0.0, 0.0],
                    _ => [1.0; 4],
                };
                hand(&mut c, to, s, 0xFFF4_A259, true, 0.0, ext);
            }
            12 => {
                let fist = flowers(&mut c, to, s, true);
                arm_under(&mut c, from, fist, s, 1.0, 0xFFF1_C27D);
                flowers(&mut c, to, s, false);
            }
            _ => c.px = draw_splat(w, h),
        }
        c.px
    }

    #[test]
    fn shapes_fill_a_good_part_of_their_canvas() {
        for show in 0..14 {
            let px = scene(show, 160, 120);
            let filled = px.iter().filter(|&&c| c != 0).count() as f32 / px.len() as f32;
            assert!((0.08..0.85).contains(&filled), "{show}: {filled}");
            assert_eq!(px[0], 0, "the corner stays clear");
        }
    }

    /// Pictures of all of them: `MPETS_PREVIEW=dir cargo test giant_preview -- --ignored`
    #[test]
    #[ignore]
    fn giant_preview() {
        let dir = std::env::var("MPETS_PREVIEW").expect("MPETS_PREVIEW");
        let (w, h, k) = (160usize, 120usize, 3usize);
        let cols = 7;
        let mut img = image::RgbaImage::from_pixel((w * k * cols) as u32, (h * k * 2) as u32, image::Rgba([90, 110, 140, 255]));
        for i in 0..14 {
            // The person's hand is drawn chunkier, like in the app.
            let (sw, sh, sk) = if i < 6 { (w / 2, h / 2, k * 2) } else { (w, h, k) };
            let small = scene(i, sw, sh);
            let px: Vec<u32> = (0..w * h).map(|j| small[((j / w) * k / sk) * sw + (j % w) * k / sk]).collect();
            for y in 0..h * k {
                for x in 0..w * k {
                    let c = px[(y / k) * w + x / k];
                    if c >> 24 != 0 {
                        img.put_pixel(((i % cols) * w * k + x) as u32, ((i / cols) * h * k + y) as u32, image::Rgba([(c >> 16) as u8, (c >> 8) as u8, c as u8, 255]));
                    }
                }
            }
        }
        img.save(format!("{dir}/giant.png")).unwrap();
    }

    /// Three cracks: `MPETS_PREVIEW=dir cargo test crack_preview -- --ignored`
    #[test]
    #[ignore]
    fn crack_preview() {
        let dir = std::env::var("MPETS_PREVIEW").expect("MPETS_PREVIEW");
        let (n, k) = (110usize, 3usize);
        let mut img = image::RgbaImage::from_pixel((n * k * 3) as u32, (n * k) as u32, image::Rgba([70, 120, 170, 255]));
        for i in 0..3 {
            let px = draw_crack(n, &mut Rng::seeded(i as u64 + 1));
            for y in 0..n * k {
                for x in 0..n * k {
                    let c = px[(y / k) * n + x / k];
                    if c >> 24 != 0 {
                        let a = (c >> 24) as f32 / 255.0;
                        let p = img.get_pixel_mut((i * n * k + x) as u32, y as u32);
                        for (j, sh) in [16, 8, 0].iter().enumerate() {
                            p.0[j] = (((c >> sh) & 255) as f32 + p.0[j] as f32 * (1.0 - a)) as u8;
                        }
                    }
                }
            }
        }
        img.save(format!("{dir}/crack.png")).unwrap();
    }
}
