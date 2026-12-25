use crate::cells::dim;
use crate::character::{Character, Key};
use crate::rng::Rng;
use crate::voxel::Species;
use crate::win::{EvKind, PetWindow, WinKind};
use crate::win::RECT;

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
    /// A bent arm showing off its biceps.
    Flex,
    /// The index finger pointing straight at the viewer.
    You,
    /// Thumb and index crossed into a little heart.
    FingerHeart,
    /// Thumb and index in a ring, three fingers up.
    Ok,
    ThumbUp,
    ThumbDown,
    /// The back of the hand raised, nails showing.
    Back,
    /// A fist punched toward the viewer, knuckles first.
    Punch,
    /// Two hands making a heart.
    Heart,
    /// Index and middle finger up in a V.
    Peace,
}

impl Gesture {
    pub const ALL: [Gesture; 16] = [
        Gesture::Spread,
        Gesture::Hi,
        Gesture::Fist,
        Gesture::Point,
        Gesture::Shush,
        Gesture::Foot,
        Gesture::Flex,
        Gesture::You,
        Gesture::FingerHeart,
        Gesture::Ok,
        Gesture::ThumbUp,
        Gesture::ThumbDown,
        Gesture::Back,
        Gesture::Punch,
        Gesture::Heart,
        Gesture::Peace,
    ];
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

/// Seconds an animal runs off into the distance, picks up the bouquet there, and runs back.
const RUN_OUT: f32 = 1.3;
const PICK_UP: f32 = 0.7;
const RUN_BACK: f32 = 1.5;
/// Seconds it takes before the bouquet is held out.
pub const FETCH: f32 = RUN_OUT + PICK_UP + RUN_BACK;
/// Seconds it then takes to run back to its place.
pub const RUN_HOME: f32 = 1.0;
/// Size of the pet in the distance, next to its own.
const FAR: f32 = 0.4;
/// Size of the bouquet in its mouth, next to the height of its body.
const BUNCH: f32 = 0.75;

/// Frames of the running pet.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Pace {
    Run0,
    Run1,
    Sniff,
    Stand,
    Happy,
}

const PACES: [Key; 5] = [Key::Run0, Key::Run1, Key::Crouch, Key::Stand, Key::Happy];

/// Feet of a running pet on screen, how much bigger than itself it is drawn, its frame, the
/// way it faces (`Fetch::frames`), and whether it has the bouquet.
#[derive(Clone, Copy, PartialEq)]
struct Step {
    at: P,
    scale: f32,
    pace: Pace,
    way: usize,
    has: bool,
}

/// An animal off to get its bouquet: it runs away from the viewer, smaller and smaller, takes
/// the flowers in its mouth and runs back, growing until it is at the glass, and holds them out.
/// Then it runs home, back to its own size.
struct Fetch {
    win: PetWindow,
    flowers: PetWindow,
    /// Frames of `PACES` running away, running back, then running home, `fw` x `fh` px each.
    frames: Vec<Vec<u32>>,
    fw: usize,
    fh: usize,
    /// Mouth in each frame running back, px from the feet.
    mouths: [P; 5],
    bunch: Bunch,
    area: RECT,
    body_h: f32,
    home: P,
    far: P,
    near: P,
    near_scale: f32,
    /// Ways it runs out and back.
    dirs: (f32, f32),
    t: f32,
    /// Running home: from where, how big, and since when.
    going: Option<(P, f32, f32)>,
    drawn: Option<Step>,
}

/// The bouquet upright, on a square of `n` px, and the tip of its cone.
struct Bunch {
    px: Vec<u32>,
    n: usize,
    tip: P,
}

impl Bunch {
    fn new() -> Bunch {
        let n = 96usize;
        let mut c = Canvas::new(n, n, 0.9);
        let tip = flowers(&mut c, (n as f32 / 2.0, n as f32 / 2.0), 80.0);
        Bunch { px: c.px, n, tip }
    }

    /// Draws it into `out` (`w` px wide), `k` times its size, turned `a` about its tip at `at`.
    fn draw(&self, out: &mut [u32], w: usize, at: P, k: f32, a: f32) {
        let (sn, cs) = a.sin_cos();
        let r = self.n as f32 * 1.1 * k;
        let h = out.len() / w.max(1);
        let span = |c: f32, hi: usize| ((c - r).max(0.0) as usize, ((c + r).max(0.0) as usize).min(hi));
        let ((x0, x1), (y0, y1)) = (span(at.0, w), span(at.1, h));
        for y in y0..y1 {
            for x in x0..x1 {
                let (dx, dy) = ((x as f32 + 0.5 - at.0) / k, (y as f32 + 0.5 - at.1) / k);
                let src = nearest(&self.px, self.n, self.n, self.tip.0 + dx * cs + dy * sn, self.tip.1 - dx * sn + dy * cs);
                if src != 0 {
                    let o = &mut out[y * w + x];
                    *o = over(*o, src);
                }
            }
        }
    }
}

impl Fetch {
    /// `home`: the pet's feet. `near`: its feet once at the glass, `near_h` px tall; none when
    /// it only comes back to where it was. `toward`: the side it runs off to.
    fn new(ch: &Character, area: RECT, home: P, near: Option<(P, f32)>, toward: f32) -> Fetch {
        let (aw, ah) = ((area.right - area.left) as f32, (area.bottom - area.top) as f32);
        let body_h = ch.body_px().1;
        let far_y = (home.1 - ah * 0.3).max(area.top as f32 + ah * 0.3).min(home.1);
        let far = (area.left as f32 + aw * (0.5 + toward * 0.3), far_y);
        let (near, near_scale) = near.map_or((home, 1.0), |(p, h)| (p, h / body_h.max(1.0)));
        let back = if near.0 < far.0 { -1.0 } else { 1.0 };
        let (fw, fh) = ch.window_size();
        let mut frames = Vec::new();
        let homeward = if home.0 < near.0 { -1.0 } else { 1.0 };
        for (dir, deep) in [(toward, -0.9f32), (back, 0.9), (homeward, -0.5)] {
            let view = ch.view_of(deep.atan2(dir));
            for key in PACES {
                let mut px = vec![0; fw * fh];
                ch.compose(&mut px, fw, fh, key, view, &[], 0);
                frames.push(px);
            }
        }
        let mouths = PACES.map(|key| ch.muzzle(key, back, 0.9f32.atan2(back)));
        Fetch { win: PetWindow::create(WinKind::Pet), flowers: PetWindow::create(WinKind::Pet), frames, fw, fh, mouths, bunch: Bunch::new(), area, body_h, home, far, near, near_scale, dirs: (toward, back), t: 0.0, going: None, drawn: None }
    }

    fn step(&self) -> Step {
        let run = if (self.t * 9.0) as usize % 2 == 0 { Pace::Run0 } else { Pace::Run1 };
        // Sizes go as one over the distance, so it shoots up as it nears the viewer.
        let go = |a: P, sa: f32, b: P, sb: f32, u: f32| {
            let scale = 1.0 / (1.0 / sa + (1.0 / sb - 1.0 / sa) * u);
            let v = if (sb - sa).abs() < 1e-3 { u } else { (scale - sa) / (sb - sa) };
            ((a.0 + (b.0 - a.0) * v, a.1 + (b.1 - a.1) * v), scale)
        };
        if let Some((from, size, since)) = self.going {
            let (at, scale) = go(from, size, self.home, 1.0, ((self.t - since) / RUN_HOME).min(1.0));
            return Step { at, scale, pace: run, way: 2, has: false };
        }
        if self.t < RUN_OUT {
            let (at, scale) = go(self.home, 1.0, self.far, FAR, self.t / RUN_OUT);
            Step { at, scale, pace: run, way: 0, has: false }
        } else if self.t < RUN_OUT + PICK_UP {
            let has = self.t >= RUN_OUT + PICK_UP * 0.6;
            Step { at: self.far, scale: FAR, pace: if has { Pace::Happy } else { Pace::Sniff }, way: has as usize, has }
        } else if self.t < FETCH {
            let (at, scale) = go(self.far, FAR, self.near, self.near_scale, (self.t - RUN_OUT - PICK_UP) / RUN_BACK);
            Step { at, scale, pace: run, way: 1, has: true }
        } else {
            let pace = if (self.t * 2.0) as usize % 2 == 0 { Pace::Happy } else { Pace::Stand };
            Step { at: self.near, scale: self.near_scale, pace, way: 1, has: true }
        }
    }

    /// Off home from wherever it is.
    fn go_home(&mut self) {
        if self.going.is_none() {
            let st = self.step();
            self.going = Some((st.at, st.scale, self.t));
            self.flowers.set_visible(false);
        }
    }

    /// Moves it along and draws it, holding the bouquet out for `hold` s; false once home.
    fn tick(&mut self, dt: f32, hold: f32) -> bool {
        let first = self.t == 0.0;
        self.t += dt;
        if self.t >= FETCH + hold {
            self.go_home();
        }
        if self.going.is_some_and(|(at, _, since)| at == self.home || self.t - since >= RUN_HOME) {
            return false;
        }
        let st = self.step();
        if self.drawn == Some(st) {
            return true;
        }
        self.drawn = Some(st);
        let k = self.body_h * BUNCH / self.bunch.n as f32;
        if first {
            // The bouquet waits on the ground in the distance, leaning over.
            let n = (self.body_h * BUNCH * FAR * 1.6).ceil().max(8.0);
            self.flowers.resize(n as i32, n as i32);
            let a = self.dirs.0 * 0.5;
            let buf = self.flowers.buffer();
            buf.fill(0);
            self.bunch.draw(buf, n as usize, (n / 2.0 - self.dirs.0 * n * 0.15, n * 0.9), k * FAR, a);
            let x = self.far.0 + self.dirs.0 * self.body_h * FAR * 0.7;
            self.flowers.present((x - n / 2.0) as i32, (self.far.1 - n * 0.9) as i32);
        }
        if st.has {
            self.flowers.set_visible(false);
        }
        // Only the part on its own screen is drawn.
        let (w, h) = (self.fw as f32 * st.scale, self.fh as f32 * st.scale);
        let bunch = if st.has { self.body_h * BUNCH * st.scale } else { 0.0 };
        let l = (st.at.0 - w / 2.0 - bunch).max(self.area.left as f32).floor();
        let r = (st.at.0 + w / 2.0 + bunch).min(self.area.right as f32).ceil();
        let t = (st.at.1 - h).max(self.area.top as f32).floor();
        let b = (st.at.1 + bunch * 0.3).min(self.area.bottom as f32).ceil();
        let (ww, wh) = ((r - l).max(1.0) as usize, (b - t).max(1.0) as usize);
        self.win.resize(ww as i32, wh as i32);
        let frame = &self.frames[st.pace as usize + st.way * PACES.len()];
        let buf = self.win.buffer();
        for y in 0..wh {
            let sy = (t + y as f32 + 0.5 - (st.at.1 - h)) / st.scale;
            for x in 0..ww {
                let sx = (l + x as f32 + 0.5 - (st.at.0 - w / 2.0)) / st.scale;
                buf[y * ww + x] = nearest(frame, self.fw, self.fh, sx, sy);
            }
        }
        if st.has {
            let mouth = self.mouths[st.pace as usize];
            let at = (st.at.0 + mouth.0 * st.scale - l, st.at.1 - mouth.1 * st.scale - t);
            self.bunch.draw(buf, ww, at, k * st.scale, self.dirs.1 * 1.0);
        }
        self.win.present(l as i32, t as i32);
        true
    }
}

/// Seconds to reach out, and to pull back.
const RISE: f32 = 0.4;
const SINK: f32 = 0.3;
/// Pixels across a hand's square canvas: the arm and the hand are drawn that coarse on one grid
/// and blown up. An outline is one of them wide, so a coarser grid means thicker outlines.
const GRAIN: f32 = 224.0;
/// Outline of the giant hands, paws and bouquet: a dark reddish brown.
const INK: u32 = 0xFF5E_3234;

/// A giant chibi hand, paw or bouquet the pet holds out at the viewer: the arm comes out of the
/// pet (still visible in its corner) and the hand covers half of the screen, as if pushed right
/// up to the glass. The hand is drawn once, smooth; while it moves only the arm is redrawn and
/// the hand pasted over it, turned and scaled.
pub struct Giant {
    win: PetWindow,
    pub show: Show,
    sprite: Sprite,
    arm: Arm,
    /// Window position on screen, canvas size, and screen px per canvas px.
    pos: (i32, i32),
    gw: usize,
    gh: usize,
    k: usize,
    /// Shoulder of the pet, the hand's center and its size, in canvas pixels.
    from: P,
    to: P,
    size: f32,
    t: f32,
    hold: f32,
    leaving: bool,
    drawn: f32,
    /// The animal running for its bouquet, shown in place of a hand.
    fetch: Option<Fetch>,
}

impl Giant {
    /// `shoulder`: where the arm leaves the pet, screen px. `skin`: hand or fur color. `sleeve`:
    /// the pet's sleeve (or trouser) color at the base of the arm. `px`: screen px per pixel of
    /// the pet's art.
    #[allow(clippy::too_many_arguments)]
    pub fn new(show: Show, area: RECT, shoulder: (f32, f32), skin: u32, sleeve: Option<u32>, hold: f32, px: usize) -> Giant {
        let (aw, ah) = ((area.right - area.left) as f32, (area.bottom - area.top) as f32);
        let size = ah * 0.55;
        let k = ((size * 1.5 / GRAIN).round() as usize).max(1);
        // The hand goes to the middle of the half of the screen away from the pet.
        let right = shoulder.0 < area.left as f32 + aw / 2.0;
        let hx = area.left as f32 + aw * if right { 0.66 } else { 0.34 };
        let hy = area.top as f32 + ah * 0.45;
        let (l, r) = ((hx - size * 0.75).min(shoulder.0 - 8.0), (hx + size * 0.75).max(shoulder.0 + 8.0));
        let (t, b) = ((hy - size * 0.75).min(shoulder.1 - 8.0), (hy + size * 0.75).max(shoulder.1 + 8.0));
        let (l, t) = (l.max(area.left as f32), t.max(area.top as f32));
        let (r, b) = (r.min(area.right as f32), b.min(area.bottom as f32));
        let (gw, gh) = (((r - l) as usize / k).max(8), ((b - t) as usize / k).max(8));
        let kf = k as f32;
        let mut win = PetWindow::create(WinKind::Pet);
        win.resize((gw * k) as i32, (gh * k) as i32);
        let size = size / kf;
        Giant {
            win,
            show,
            sprite: sprite(show, skin, size.min(SPRITE_MAX)),
            arm: Arm { skin: if matches!(show, Show::Flowers) { FLOWER_SKIN } else { skin }, sleeve, thin: 1.6 * px as f32 / kf },
            pos: (l as i32, t as i32),
            gw,
            gh,
            k,
            from: ((shoulder.0 - l) / kf, (shoulder.1 - t) / kf),
            to: ((hx - l) / kf, (hy - t) / kf),
            size,
            t: 0.0,
            hold,
            leaving: false,
            drawn: -1.0,
            fetch: None,
        }
    }

    pub fn hwnd(&self) -> usize {
        self.fetch.as_ref().map_or(&self.win, |f| &f.win).hwnd as usize
    }

    /// An animal with its feet at `feet` runs off for a bouquet, holds it out right at the glass,
    /// and runs home. With `stays` it brings the bouquet back to where it was instead.
    pub fn fetch(ch: &Character, area: RECT, feet: (f32, f32), hold: f32, stays: bool) -> Giant {
        let mut g = Giant::new(Show::Flowers, area, feet, 0, None, hold, ch.scale);
        let k = g.k as f32;
        let toward = if g.from.0 < g.to.0 { 1.0 } else { -1.0 };
        let (bw, bh) = ch.body_px();
        let (aw, ah) = ((area.right - area.left) as f32, (area.bottom - area.top) as f32);
        let tall = (ah * 0.5).min(aw * 0.5 * bh / bw.max(1.0));
        let mid = (g.pos.0 as f32 + g.to.0 * k, area.top as f32 + ah * 0.55);
        let near = (!stays).then_some(((mid.0, mid.1 + tall / 2.0), tall));
        g.fetch = Some(Fetch::new(ch, area, feet, near, toward));
        g
    }

    /// The pet is out of its place, up at the glass or on its way: it is not shown there.
    pub fn away(&self) -> bool {
        self.fetch.is_some()
    }

    /// Holds out `img` (laid out like the hand templates) in place of the drawn hand; with
    /// `fur`, its cream fur turns that color.
    pub fn picture(&mut self, img: image::RgbaImage, fur: Option<u32>) {
        self.sprite.px = drawn_over(img, self.sprite.w, fur);
        fit_wrists(&mut self.sprite, self.show);
        self.drawn = -1.0;
    }

    /// Pulls back into the pet now.
    pub fn leave(&mut self) {
        if let Some(f) = &mut self.fetch {
            f.go_home();
        }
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
        if let Some(f) = &mut self.fetch {
            return f.tick(dt, self.hold);
        }
        self.t += dt;
        if !self.leaving && self.t > RISE + self.hold {
            self.leave();
        }
        if self.leaving && self.t >= SINK {
            return false;
        }
        let calm = if self.leaving { 0.0 } else { (self.t - RISE).max(0.0) };
        // While held out the hand waves a little (redrawn 12 times a second).
        let wave = (calm * 6.0).sin() * calm.min(1.0);
        let out = self.out();
        let key = if calm > 0.0 { 2.0 + (calm * 12.0).floor() } else { out };
        if key == self.drawn {
            return true;
        }
        self.drawn = key;
        let u = out.max(0.0);
        let s = self.size * (0.12 + 0.88 * u);
        let away = if self.from.0 < self.to.0 { 1.0 } else { -1.0 };
        let (tilt, dx, dy, grow) = motion(self.show, calm, wave, away, s);
        let s = s * (1.0 + grow);
        let c = (self.from.0 + (self.to.0 - self.from.0) * u + dx, self.from.1 + (self.to.1 - self.from.1) * u + dy);
        let mut cv = Canvas::new(self.gw, self.gh, 1.0);
        draw_frame(&mut cv, &self.sprite, &self.arm, self.from, c, s, tilt);
        let (k, gw) = (self.k, self.gw);
        let w = gw * k;
        let buf = self.win.buffer();
        if k == 1 {
            buf[..cv.px.len()].copy_from_slice(&cv.px);
        } else {
            for y in 0..self.gh * k {
                let src = &cv.px[(y / k) * gw..];
                for (x, o) in buf[y * w..(y + 1) * w].iter_mut().enumerate() {
                    *o = src[x / k];
                }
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

/// What reaches up for the mouse pointer.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Limb {
    Cat,
    Dog,
    Rabbit,
    Lizard,
    Roach,
    /// The snake itself, head first.
    Snake,
    /// A parrot's wing.
    Wing,
    /// A duck's webbed foot.
    Web,
    /// A person's hand, pointing, out of a sleeve.
    Hand,
}

/// Color of a part of a limb: the fur, the second color, or one of its own.
#[derive(Clone, Copy)]
enum Tone {
    Fur,
    Patch,
    Own(u32),
}

/// A round-ended part of a limb from `a` to `b`, as wide at each end as `r` says. Measured in
/// arm widths: x to the arm's right, y down the arm from the tip. `rim`: outlined even where it
/// lies over other parts.
struct Bone {
    a: P,
    b: P,
    r: (f32, f32),
    tone: Tone,
    rim: bool,
}

const fn bone(a: P, b: P, r: (f32, f32), tone: Tone, rim: bool) -> Bone {
    Bone { a, b, r, tone, rim }
}

impl Bone {
    /// How deep inside it the point `p` lies (negative outside).
    fn depth(&self, p: P) -> f32 {
        let (dx, dy) = (self.b.0 - self.a.0, self.b.1 - self.a.1);
        let (px, py) = (p.0 - self.a.0, p.1 - self.a.1);
        let t = ((px * dx + py * dy) / (dx * dx + dy * dy).max(1e-6)).clamp(0.0, 1.0);
        self.r.0 + (self.r.1 - self.r.0) * t - (px - dx * t).hypot(py - dy * t)
    }
}

const CLAW: Tone = Tone::Own(0xFF5A_4A4A);
const WEB: Tone = Tone::Own(0xFFF4_A259);
const WEB_DARK: Tone = Tone::Own(0xFFE0_8A3C);
const TONGUE: Tone = Tone::Own(0xFFFF_4D6D);
const PAD: Tone = Tone::Own(0xFFF0_E0C8);
const EYE: Tone = Tone::Own(INK);
const SHINE: Tone = Tone::Own(0xFFFF_FFFF);

const DOG: &[Bone] = &[
    bone((-0.33, 0.1), (-0.33, 0.3), (0.05, 0.09), CLAW, false),
    bone((0.33, 0.1), (0.33, 0.3), (0.05, 0.09), CLAW, false),
    bone((0.0, 0.0), (0.0, 0.2), (0.05, 0.09), CLAW, false),
    bone((0.0, 0.72), (0.0, 0.95), (0.54, 0.46), Tone::Fur, false),
    bone((-0.33, 0.4), (-0.33, 0.62), (0.2, 0.2), Tone::Fur, true),
    bone((0.33, 0.4), (0.33, 0.62), (0.2, 0.2), Tone::Fur, true),
    bone((0.0, 0.31), (0.0, 0.58), (0.21, 0.21), Tone::Fur, true),
    bone((0.0, 0.92), (0.0, 1.0), (0.4, 0.4), Tone::Fur, false),
];
const RABBIT: &[Bone] = &[
    bone((0.0, 0.38), (0.0, 0.95), (0.38, 0.33), Tone::Own(SOCK), false),
    bone((-0.12, 0.12), (-0.12, 0.34), (0.018, 0.018), Tone::Own(BEAN_LINE), false),
    bone((0.12, 0.12), (0.12, 0.34), (0.018, 0.018), Tone::Own(BEAN_LINE), false),
];
const LIZARD: &[Bone] = &[
    bone((0.0, 1.05), (-0.62, 0.8), (0.11, 0.07), Tone::Fur, false),
    bone((0.0, 1.05), (0.62, 0.8), (0.11, 0.07), Tone::Fur, false),
    bone((0.0, 1.05), (-0.4, 0.34), (0.11, 0.07), Tone::Fur, false),
    bone((0.0, 1.05), (0.4, 0.34), (0.11, 0.07), Tone::Fur, false),
    bone((0.0, 1.05), (0.0, 0.16), (0.11, 0.07), Tone::Fur, false),
    bone((0.0, 1.0), (0.0, 1.15), (0.27, 0.22), Tone::Fur, false),
    bone((-0.64, 0.79), (-0.64, 0.79), (0.14, 0.14), PAD, true),
    bone((0.64, 0.79), (0.64, 0.79), (0.14, 0.14), PAD, true),
    bone((-0.42, 0.32), (-0.42, 0.32), (0.14, 0.14), PAD, true),
    bone((0.42, 0.32), (0.42, 0.32), (0.14, 0.14), PAD, true),
    bone((0.0, 0.14), (0.0, 0.14), (0.14, 0.14), PAD, true),
];
const ROACH: &[Bone] = &[
    bone((0.0, 0.5), (-0.2, 0.26), (0.08, 0.07), Tone::Fur, false),
    bone((-0.2, 0.26), (-0.08, 0.0), (0.07, 0.04), Tone::Fur, false),
    bone((0.0, 0.5), (0.2, 0.26), (0.08, 0.07), Tone::Fur, false),
    bone((0.2, 0.26), (0.08, 0.0), (0.07, 0.04), Tone::Fur, false),
    bone((0.0, 0.55), (0.0, 0.9), (0.12, 0.1), Tone::Fur, true),
    bone((0.0, 1.0), (0.0, 1.35), (0.13, 0.12), Tone::Fur, true),
];
const SNAKE: &[Bone] = &[
    bone((0.0, 0.14), (0.0, 0.4), (0.045, 0.045), TONGUE, false),
    bone((0.0, 0.14), (-0.1, 0.0), (0.045, 0.035), TONGUE, false),
    bone((0.0, 0.14), (0.1, 0.0), (0.045, 0.035), TONGUE, false),
    bone((0.0, 0.6), (0.0, 1.05), (0.31, 0.46), Tone::Fur, false),
    bone((-0.27, 0.8), (-0.27, 0.86), (0.1, 0.1), EYE, false),
    bone((0.27, 0.8), (0.27, 0.86), (0.1, 0.1), EYE, false),
    bone((-0.3, 0.78), (-0.3, 0.78), (0.035, 0.035), SHINE, false),
    bone((0.24, 0.78), (0.24, 0.78), (0.035, 0.035), SHINE, false),
    bone((-0.09, 0.42), (-0.09, 0.44), (0.025, 0.025), EYE, false),
    bone((0.09, 0.42), (0.09, 0.44), (0.025, 0.025), EYE, false),
];
const WING: &[Bone] = &[
    bone((-0.2, 1.5), (-0.62, 0.95), (0.2, 0.13), Tone::Patch, true),
    bone((0.2, 1.5), (0.62, 0.95), (0.2, 0.13), Tone::Patch, true),
    bone((-0.1, 1.4), (-0.36, 0.42), (0.2, 0.14), Tone::Patch, true),
    bone((0.1, 1.4), (0.36, 0.42), (0.2, 0.14), Tone::Patch, true),
    bone((0.0, 1.4), (0.0, 0.15), (0.2, 0.15), Tone::Patch, true),
    bone((-0.26, 1.55), (-0.3, 1.2), (0.2, 0.17), Tone::Fur, true),
    bone((0.26, 1.55), (0.3, 1.2), (0.2, 0.17), Tone::Fur, true),
    bone((0.0, 1.55), (0.0, 1.05), (0.2, 0.18), Tone::Fur, true),
    bone((0.0, 1.75), (0.0, 2.1), (0.42, 0.36), Tone::Fur, false),
];
const FOOT: &[Bone] = &[
    bone((0.0, 1.0), (-0.3, 0.42), (0.1, 0.22), WEB, false),
    bone((0.0, 1.0), (0.3, 0.42), (0.1, 0.22), WEB, false),
    bone((0.0, 1.0), (0.0, 0.5), (0.1, 0.24), WEB, false),
    bone((0.0, 1.0), (0.0, 2.8), (0.14, 0.14), WEB, false),
    bone((0.0, 1.0), (-0.6, 0.32), (0.08, 0.1), WEB_DARK, false),
    bone((0.0, 1.0), (0.6, 0.32), (0.08, 0.1), WEB_DARK, false),
    bone((0.0, 1.0), (0.0, 0.1), (0.08, 0.1), WEB_DARK, false),
];
const HAND: &[Bone] = &[
    bone((0.12, 1.3), (0.12, 2.1), (0.25, 0.27), Tone::Fur, false),
    bone((0.14, 0.98), (0.14, 1.25), (0.35, 0.33), Tone::Fur, false),
    bone((0.0, 0.13), (0.0, 0.95), (0.13, 0.14), Tone::Fur, true),
    bone((0.0, 1.05), (0.1, 1.15), (0.2, 0.2), Tone::Fur, false),
    bone((0.21, 0.76), (0.21, 1.0), (0.12, 0.12), Tone::Fur, true),
    bone((0.4, 0.82), (0.4, 1.02), (0.12, 0.12), Tone::Fur, true),
    bone((-0.24, 1.28), (0.16, 1.1), (0.13, 0.11), Tone::Fur, true),
];

impl Limb {
    #[cfg(test)]
    const ALL: [Limb; 9] = [Limb::Cat, Limb::Dog, Limb::Rabbit, Limb::Lizard, Limb::Roach, Limb::Snake, Limb::Wing, Limb::Web, Limb::Hand];

    pub fn of(sp: Species) -> Limb {
        match sp {
            Species::Cat => Limb::Cat,
            Species::Dog => Limb::Dog,
            Species::Rabbit => Limb::Rabbit,
            Species::Lizard => Limb::Lizard,
            Species::Roach => Limb::Roach,
            Species::Snake => Limb::Snake,
            Species::Parrot => Limb::Wing,
            Species::Duck => Limb::Web,
        }
    }

    /// The even arm under the paw: where its rounded end begins below the tip, and half its width.
    fn arm(self) -> (f32, f32) {
        match self {
            Limb::Cat => (0.0, 0.5),
            Limb::Dog => (0.6, 0.4),
            Limb::Rabbit => (0.6, 0.31),
            Limb::Lizard => (0.95, 0.2),
            Limb::Roach => (1.4, 0.15),
            Limb::Snake => (0.9, 0.34),
            Limb::Wing => (1.7, 0.34),
            Limb::Web => (2.4, 0.4),
            Limb::Hand => (1.75, 0.42),
        }
    }

    /// The parts over the arm, the later ones on top.
    fn bones(self) -> &'static [Bone] {
        match self {
            Limb::Cat => &[],
            Limb::Dog => DOG,
            Limb::Rabbit => RABBIT,
            Limb::Lizard => LIZARD,
            Limb::Roach => ROACH,
            Limb::Snake => SNAKE,
            Limb::Wing => WING,
            Limb::Web => FOOT,
            Limb::Hand => HAND,
        }
    }

    /// Color at (`x`, `y`), or None outside the limb. `line`: width of the outline, `dot`: size
    /// of a drawn pixel, in arm widths like the rest.
    fn color(self, x: f32, y: f32, line: f32, dot: f32, fur: u32, patch: Option<u32>) -> Option<u32> {
        let soft = |c: u32, by: f32| 0xFF00_0000 | dim(c & 0xFF_FFFF, by);
        let (start, mut half) = self.arm();
        if self == Limb::Roach {
            // Bristles pointing up along the leg.
            half += 0.16 * (1.0 - (y / 0.42).rem_euclid(1.0) * 3.0).max(0.0);
        }
        let mut edge = half - if y > start + half { x.abs() } else { x.hypot(y - start - half) };
        let mut c = match self {
            Limb::Cat if y < 1.6 => {
                let groove = y > 0.15 && y < 0.65 && (x.abs() - 0.16).abs() < dot * 0.7;
                if groove { BEAN_LINE } else { SOCK }
            }
            Limb::Cat | Limb::Dog | Limb::Rabbit => patch.filter(|_| patched(y - 0.5, x, 1.0)).unwrap_or(fur),
            Limb::Lizard => {
                let spot = ((y * 2.3).rem_euclid(1.0) - 0.5).hypot((x + if (y * 2.3).rem_euclid(2.0) < 1.0 { 0.08 } else { -0.08 }) * 4.0) < 0.3;
                if spot { patch.unwrap_or(soft(fur, 0.8)) } else { fur }
            }
            Limb::Snake if (y / 0.9 + x * x).rem_euclid(1.0) < 0.35 => patch.unwrap_or(soft(fur, 0.75)),
            Limb::Wing if (y / 0.4 + (x * 9.0).cos() * 0.25).rem_euclid(1.0) < 0.16 => soft(fur, 0.8),
            Limb::Web if (y / 0.5 + (x * 9.0).cos() * 0.25).rem_euclid(1.0) < 0.12 => soft(fur, 0.88),
            Limb::Hand => {
                let cloth = patch.unwrap_or(fur);
                if y < start + 0.42 { soft(cloth, 0.8) } else { cloth }
            }
            _ => fur,
        };
        let mut rim = false;
        if y < 3.0 {
            // The sleeve and the feathers come down over the limb inside them.
            let over = matches!(self, Limb::Web | Limb::Hand) && edge > 0.0;
            for b in self.bones() {
                let d = b.depth((x, y));
                if d > 0.0 && !over {
                    c = match b.tone {
                        Tone::Fur => fur,
                        Tone::Patch => patch.unwrap_or(soft(fur, 0.8)),
                        Tone::Own(c) => c,
                    };
                    rim = b.rim && d < line * 0.7;
                }
                if !over {
                    edge = edge.max(d);
                }
            }
        }
        if edge < 0.0 {
            return None;
        }
        if edge < line || rim {
            return Some(INK);
        }
        Some(if x > half * 0.45 && y > start { soft(c, 0.88) } else { c })
    }
}

/// The pet's limb reaching up from the bottom of the screen, its tip touching the mouse
/// pointer: a paw, a wing, a hand, in the pet's own colors. Its base slides along
/// after the pointer more slowly than the paw, so the arm leans as the pointer moves and stands
/// up again when it rests. It lies over everything, lets clicks through, and is drawn again only
/// when it moves.
pub struct Reach {
    win: PetWindow,
    limb: Limb,
    fur: u32,
    patch: Option<u32>,
    /// Arm width in screen px, and screen px per drawn pixel.
    wide: f32,
    k: usize,
    tip: Option<P>,
    base: Option<f32>,
    drawn: Option<[i32; 3]>,
}

const SOCK: u32 = 0xFFF6_F2EA;
const BEAN_LINE: u32 = 0xFFB8_A8A0;

impl Reach {
    /// A limb of color `fur` (skin for a hand) with patches of `patch` (the sleeve for a hand),
    /// sized for a screen scaled `scale`.
    pub fn new(limb: Limb, fur: u32, patch: Option<u32>, scale: f32) -> Reach {
        Reach {
            win: PetWindow::create(WinKind::Overlay),
            limb,
            fur: 0xFF00_0000 | fur,
            patch: patch.map(|c| 0xFF00_0000 | c),
            wide: (64.0 * scale).round(),
            k: ((2.0 * scale).round() as usize).max(2),
            tip: None,
            base: None,
            drawn: None,
        }
    }

    /// Follows the pointer at `cursor`, the limb rising from the line `floor` (the top of the
    /// taskbar) between `left` and `right`. True while it is still catching up.
    pub fn tick(&mut self, dt: f32, cursor: P, floor: f32, left: f32, right: f32) -> bool {
        let w = self.wide;
        let goal = (cursor.0 + w * 0.12, cursor.1.min(floor - w * 0.8));
        let tip = self.tip.map_or(goal, |t| {
            let a = 1.0 - (-dt * 18.0).exp();
            (t.0 + (goal.0 - t.0) * a, t.1 + (goal.1 - t.1) * a)
        });
        let base = self.base.map_or(goal.0, |b| b + (tip.0 - b) * (1.0 - (-dt * 3.0).exp())).clamp(left + w, right - w);
        self.tip = Some(tip);
        self.base = Some(base);
        let moving = (tip.0 - goal.0).abs() + (tip.1 - goal.1).abs() + (base - tip.0.clamp(left + w, right - w)).abs() > 1.5;
        let key = [tip.0 as i32, tip.1 as i32, base as i32];
        if self.drawn == Some(key) {
            return moving;
        }
        self.drawn = Some(key);
        self.draw(tip, (base, floor + w * 0.6), floor);
        moving
    }

    /// Draws the arm from `from` (below the floor line, hidden) up to the paw's tip at `tip`,
    /// cut off at `floor`.
    fn draw(&mut self, tip: P, from: P, floor: f32) {
        let (w, k) = (self.wide, self.k as f32);
        let (dx, dy) = (tip.0 - from.0, tip.1 - from.1);
        let len = dx.hypot(dy).max(1.0);
        let u = (dx / len, dy / len);
        let (l, t) = (from.0.min(tip.0) - w, tip.1.min(from.1) - w);
        let (rr, b) = (from.0.max(tip.0) + w, floor);
        let (gw, gh) = ((((rr - l) / k).ceil() as usize).max(1), (((b - t) / k).ceil() as usize).max(1));
        let (ww, wh) = ((gw * self.k) as i32, (gh * self.k) as i32);
        if (self.win.w, self.win.h) != (ww, wh) {
            self.win.resize(ww, wh);
        }
        let mut px = vec![0u32; gw * gh];
        for gy in 0..gh {
            for gx in 0..gw {
                let p = (l + (gx as f32 + 0.5) * k, t + (gy as f32 + 0.5) * k);
                if p.1 > floor {
                    continue;
                }
                let (qx, qy) = (tip.0 - p.0, tip.1 - p.1);
                let down = qx * u.0 + qy * u.1;
                let across = qx * u.1 - qy * u.0;
                if across.abs() > w {
                    continue;
                }
                if let Some(c) = self.limb.color(across / w, down / w, k * 2.2 / w, k / w, self.fur, self.patch) {
                    px[gy * gw + gx] = c;
                }
            }
        }
        let ku = self.k;
        let buf = self.win.buffer();
        for y in 0..gh * ku {
            let src = &px[(y / ku) * gw..];
            for (x, o) in buf[y * gw * ku..(y + 1) * gw * ku].iter_mut().enumerate() {
                *o = src[x / ku];
            }
        }
        self.win.present(l as i32, t as i32);
    }
}

/// Whether a point `back` px down the arm from the sock and `across` px from its middle lies in
/// one of the fur patches, which repeat every few widths.
fn patched(back: f32, across: f32, w: f32) -> bool {
    // Big uneven blotches that wrap round the sides, as on a calico.
    const BLOBS: [(f32, f32, f32); 3] = [(1.0, -0.55, 0.62), (2.6, 0.6, 0.75), (4.3, -0.35, 0.55)];
    let at = (back / w - 0.6).rem_euclid(5.2);
    let x = across / w;
    BLOBS.iter().any(|&(a, bx, r)| {
        let (dy, dx) = (at - a, x - bx);
        let wobble = 1.0 + 0.18 * (dy.atan2(dx) * 3.0 + a * 5.0).sin();
        (dy * 0.8).hypot(dx) < r * wobble
    })
}

/// How each gesture moves while held out (waving, pumping, jabbing, stomping): turn, offset and
/// extra size, for `calm` seconds held, a hand `s` px tall reaching `away` (+1 right).
fn motion(show: Show, calm: f32, wave: f32, away: f32, s: f32) -> (f32, f32, f32, f32) {
    let gesture = match show {
        Show::Hand(g) | Show::Paw(g) => g,
        Show::Flowers => Gesture::Hi,
    };
    let beat = (calm * 8.0).sin().abs() * calm.min(1.0);
    match gesture {
        Gesture::Spread | Gesture::Hi | Gesture::Back => (wave * 0.35, wave * 1.5, 0.0, 0.0),
        Gesture::Fist | Gesture::Flex => (wave * 0.05, 0.0, -beat * 0.08 * s, 0.0),
        Gesture::Point => (0.0, away * beat * 0.05 * s, -beat * 0.04 * s, 0.0),
        Gesture::You | Gesture::Punch => (wave * 0.05, 0.0, 0.0, beat * 0.08),
        Gesture::ThumbUp | Gesture::ThumbDown => (wave * 0.15, 0.0, -beat * 0.05 * s, 0.0),
        Gesture::Shush | Gesture::Ok | Gesture::FingerHeart | Gesture::Heart | Gesture::Peace => (wave * 0.08, 0.0, 0.0, beat * 0.03),
        Gesture::Foot => (wave * 0.1, 0.0, -beat * 0.06 * s, 0.0),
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
    let mut c = Canvas::new(w, h, 1.0);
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

/// Canvas of premultiplied pixels: smooth shapes with an inner outline. `u`: px per unit of
/// line width (the shapes give outlines in units, so they look alike at any size).
struct Canvas {
    px: Vec<u32>,
    w: usize,
    h: usize,
    u: f32,
}

/// Side of the blocks a shape is first tested on, to skip the ones it cannot reach.
const BLOCK: usize = 8;

impl Canvas {
    fn new(w: usize, h: usize, u: f32) -> Canvas {
        Canvas { px: vec![0; w * h], w, h, u }
    }

    /// Paints where `f` (a distance, or less) is below zero: `fill`, with an outline `lw` units
    /// wide in `line`, edges smoothed.
    fn paint(&mut self, f: impl Fn(P) -> f32, fill: u32, line: u32, lw: f32) {
        let lw = lw * self.u;
        self.paint_soft(f, fill, line, lw, 1.0);
    }

    /// Like `paint`, outline `lw` px wide, edges blurred over `soft` px.
    fn paint_soft(&mut self, f: impl Fn(P) -> f32, fill: u32, line: u32, lw: f32, soft: f32) {
        let reach = BLOCK as f32 * 0.72 + soft;
        for by in (0..self.h).step_by(BLOCK) {
            for bx in (0..self.w).step_by(BLOCK) {
                let mid = ((bx + BLOCK / 2) as f32, (by + BLOCK / 2) as f32);
                if f(mid) > reach {
                    continue;
                }
                for y in by..(by + BLOCK).min(self.h) {
                    for x in bx..(bx + BLOCK).min(self.w) {
                        let d = f((x as f32 + 0.5, y as f32 + 0.5));
                        let a = (0.5 - d / soft).clamp(0.0, 1.0);
                        if a <= 0.0 {
                            continue;
                        }
                        let col = if lw > 0.0 { mix(line, fill, ((-d - lw) / soft + 0.5).clamp(0.0, 1.0)) } else { fill };
                        let o = &mut self.px[y * self.w + x];
                        *o = over(*o, fade(col, a));
                    }
                }
            }
        }
    }
}

/// `src` over `dst`, both premultiplied.
fn over(dst: u32, src: u32) -> u32 {
    let k = 255 - (src >> 24);
    if k == 0 {
        return src;
    }
    let ch = |s: u32| ((src >> s) & 255) + (((dst >> s) & 255) * k + 127) / 255;
    (ch(24) << 24) | (ch(16) << 16) | (ch(8) << 8) | ch(0)
}

/// The pixel of a picture at (x, y) px, transparent outside it.
fn nearest(px: &[u32], w: usize, h: usize, x: f32, y: f32) -> u32 {
    if x < 0.0 || y < 0.0 || x >= w as f32 || y >= h as f32 { 0 } else { px[y as usize * w + x as usize] }
}

fn mix(a: u32, b: u32, t: f32) -> u32 {
    let ch = |s: u32| {
        let (x, y) = (((a >> s) & 255) as f32, ((b >> s) & 255) as f32);
        ((x + (y - x) * t).round() as u32) << s
    };
    0xFF00_0000 | ch(16) | ch(8) | ch(0)
}

/// How the arm looks: skin (or fur), the sleeve at its base, and its radius at the pet.
struct Arm {
    skin: u32,
    sleeve: Option<u32>,
    thin: f32,
}

/// Fraction of the arm, from the pet, the sleeve covers.
const CUFF: f32 = 0.3;

/// The arm from the pet to the giant hand, `s` px tall: as thin as the pet's own arm where it
/// leaves the pet and thick near the viewer, sleeved at its base, shaded on its lower side.
fn draw_arm(c: &mut Canvas, arm: &Arm, end: &Wrist, from: P, to: P) {
    let (ra, rb) = (arm.thin.max(0.6), end.r);
    let ba = (to.0 - from.0, to.1 - from.1);
    let l2 = (ba.0 * ba.0 + ba.1 * ba.1).max(1e-6);
    let len_ = l2.sqrt();
    // The side of the arm facing down gets the shade.
    let down = if ba.0 >= 0.0 { 1.0 } else { -1.0 };
    let pad = rb + 2.0;
    let x0 = (from.0.min(to.0) - pad).max(0.0) as usize;
    let y0 = (from.1.min(to.1) - pad).max(0.0) as usize;
    let x1 = ((from.0.max(to.0) + pad) as usize + 1).min(c.w);
    let y1 = ((from.1.max(to.1) + pad) as usize + 1).min(c.h);
    let skin_shade = mix(end.skin, end.ink, 0.16);
    let sleeve = arm.sleeve.map(|sl| (sl, mix(sl, INK, 0.3), mix(sl, INK, 0.5)));
    for y in y0..y1 {
        for x in x0..x1 {
            let p = (x as f32 + 0.5 - from.0, y as f32 + 0.5 - from.1);
            let t = ((p.0 * ba.0 + p.1 * ba.1) / l2).clamp(0.0, 1.0);
            let r = ra + (rb - ra) * t;
            let (ex, ey) = (p.0 - ba.0 * t, p.1 - ba.1 * t);
            let d = ex.hypot(ey) - r;
            if d > 0.0 {
                continue;
            }
            // Across the arm: -1 on its upper edge .. 1 on its lower one.
            let across = (ex * ba.1 - ey * ba.0) / len_ / r.max(0.5) * -down;
            let shaded = across > 0.45;
            let base = match sleeve {
                Some((sl, sh, cuff)) if t < CUFF => {
                    if (CUFF - t) * len_ < 2.5 {
                        cuff
                    } else if shaded {
                        sh
                    } else {
                        sl
                    }
                }
                _ if shaded => skin_shade,
                _ => end.skin,
            };
            c.px[y * c.w + x] = if -d < 1.0 { end.ink } else { base };
        }
    }
}

/// Skin of a person's giant hand, its shades, its creases, and the hand holding the bouquet.
pub const HAND_SKIN: u32 = 0xFFF9_DDCC;
const HAND_SHADE: u32 = 0xFFEF_BCAA;
const HAND_LIGHT: u32 = 0xFFFF_F3EB;
const HAND_LINE: u32 = 0xFFC2_7D70;
const FLOWER_SKIN: u32 = 0xFFF9_DDCC;
/// Largest hand drawn ahead (px tall); bigger ones are scaled up from it.
const SPRITE_MAX: f32 = 300.0;

/// A hand, paw or bouquet drawn once, upright with the thumb on the left: `s` px tall, turned
/// about `pivot` (the wrist), the arm joining it at `joins`, leaning `lean` away from the arm.
pub(crate) struct Sprite {
    pub px: Vec<u32>,
    pub w: usize,
    h: usize,
    s: f32,
    pivot: P,
    joins: Vec<P>,
    lean: f32,
    /// The wrist found in the hand art, which the arm matches.
    wrist: Option<Wrist>,
}

/// The end of the arm at the hand: its radius in sprite px, skin and outline.
#[derive(Clone, Copy)]
struct Wrist {
    r: f32,
    skin: u32,
    ink: u32,
}

/// Where the arm meets a hand picture: a little inside its lowest edge (its edge toward the arm
/// with `side`), one join per separate wrist, with the wrist's half width and the skin and
/// outline colors found there.
fn find_wrists(px: &[u32], n: usize, side: bool) -> Option<(Vec<P>, Wrist)> {
    // `u` runs across the wrist, `v` toward the arm.
    let pos = |u: usize, v: usize| if side { (n - 1 - v, u) } else { (u, v) };
    let filled = |u: usize, v: usize| {
        let (x, y) = pos(u, v);
        px[y * n + x] >> 24 == 255
    };
    let edge = (0..n).rev().find(|&v| (0..n).any(|u| filled(u, v)))?;
    let depth = (n / 25).max(2);
    let v = edge.checked_sub(depth)?;
    let mut runs = Vec::new();
    let mut u = 0;
    while u < n {
        if !filled(u, v) {
            u += 1;
            continue;
        }
        let a = u;
        while u < n && filled(u, v) {
            u += 1;
        }
        if u - a >= (n / 20).max(2) {
            runs.push((a, u));
        }
    }
    if side {
        // A thumb hanging down the arm's side of a fist is not part of the wrist.
        for r in &mut runs {
            r.1 = r.1.min(r.0 + n * 2 / 9);
        }
    }
    if runs.is_empty() {
        return None;
    }
    let mut band = Vec::new();
    for &(a, b) in &runs {
        for u in a..b {
            for vv in v.saturating_sub(depth)..=edge {
                let (x, y) = pos(u, vv);
                if px[y * n + x] >> 24 == 255 {
                    band.push(px[y * n + x]);
                }
            }
        }
    }
    let lum = |c: u32| ((c >> 16) & 255) + ((c >> 8) & 255) + (c & 255);
    // Skin: the bright half of the wrist; outline: what is much darker than it.
    let top = band.iter().map(|&c| lum(c)).max()?;
    let skin = mean(band.iter().copied().filter(|&c| lum(c) * 10 >= top * 8))?;
    let ink = mean(band.iter().copied().filter(|&c| lum(c) * 10 < lum(skin) * 6)).unwrap_or(INK);
    let r = runs.iter().map(|&(a, b)| (b - a) as f32).sum::<f32>() / runs.len() as f32 * 0.5;
    let joins = runs
        .iter()
        .map(|&(a, b)| {
            let (x, y) = pos((a + b) / 2, v);
            (x as f32 + 0.5, y as f32 + 0.5)
        })
        .collect();
    Some((joins, Wrist { r, skin, ink }))
}

/// Cuts the heel of the hand in `px` (`n` px square) round where the arm meets it at `join`: half
/// an ellipse as wide as the palm above it, its gaps filled, with a thin outline. Returns where
/// the arm's round end fits inside the hand, and its radius.
fn round_base(px: &mut [u32], n: usize, join: P, w: &Wrist) -> (P, f32) {
    let filled = |px: &[u32], x: usize, y: usize| px[y * n + x] >> 24 != 0;
    let (jx, jy) = (join.0 as usize, join.1 as usize);
    let Some(edge) = (jy..n).take_while(|&y| filled(px, jx, y)).last() else { return (join, w.r) };
    let tall = (0..=edge).rev().take_while(|&y| filled(px, jx, y)).count() as f32;
    let r = w.r.min(tall * 0.42);
    let deep = ((r * 1.1) as usize).clamp(2, edge / 2);
    let top = edge - deep;
    // A thumb or another hand next to the wrist stays out of it.
    let widest = (w.r * 1.7) as usize;
    let a = (0..=jx).rev().take_while(|&x| filled(px, x, top)).last().unwrap_or(jx).max(jx.saturating_sub(widest));
    let b = (jx..n).take_while(|&x| filled(px, x, top)).last().unwrap_or(jx).min(jx + widest);
    let (mid, half) = ((a + b) as f32 / 2.0, (b - a) as f32 / 2.0 + 0.5);
    let inside = |x: f32, y: f32| ((x - mid) / half).powi(2) + ((y - top as f32) / (deep as f32 + 0.5)).max(0.0).powi(2) <= 1.0;
    let dark = |c: u32| c >> 24 == 0 || lum(c) * 100 < lum(w.skin) * 82;
    let (lo, hi) = (a.saturating_sub(deep).max(1), (b + deep).min(n - 2));
    // What is missing or was outline takes the colors around it, from the palm outward.
    // Pixels next to those are half outline themselves.
    let src = px.to_vec();
    let mut gaps = Vec::new();
    for y in top + 1..n {
        for x in lo..=hi {
            let i = y * n + x;
            let near = [i, i - 1, i + 1, i - n, (i + n).min(n * n - 1)];
            if !inside(x as f32, y as f32) {
                px[i] = 0;
            } else if near.iter().any(|&k| dark(src[k])) {
                px[i] = 0;
                gaps.push(i);
            }
        }
    }
    while !gaps.is_empty() {
        let src = px.to_vec();
        let before = gaps.len();
        gaps.retain(|&i| {
            let near = [i - 1, i + 1, i - n, i - n - 1, i - n + 1, (i + n).min(n * n - 1)].map(|k| src[k]);
            let Some(c) = mean(near.into_iter().filter(|&c| !dark(c))) else { return true };
            px[i] = c;
            false
        });
        if gaps.len() == before {
            for i in gaps.drain(..) {
                px[i] = w.skin;
            }
        }
    }
    for y in top + 1..=edge {
        for x in lo..=hi {
            let (fx, fy) = (x as f32, y as f32);
            if inside(fx, fy) && !(inside(fx + 1.0, fy) && inside(fx - 1.0, fy) && inside(fx, fy + 1.0)) {
                px[y * n + x] = w.ink;
            }
        }
    }
    ((mid + 0.5, edge as f32 - r + 0.5), r)
}

/// The average of opaque colors.
fn mean(cs: impl Iterator<Item = u32>) -> Option<u32> {
    let (mut sum, mut k) = ([0u32; 3], 0u32);
    for c in cs {
        for (i, v) in sum.iter_mut().enumerate() {
            *v += (c >> (16 - 8 * i)) & 255;
        }
        k += 1;
    }
    (k > 0).then(|| 0xFF00_0000 | ((sum[0] / k) << 16) | ((sum[1] / k) << 8) | (sum[2] / k))
}

/// Brightness as the eye sees it, black 0 .. white 2550.
fn lum(c: u32) -> u32 {
    ((c >> 16) & 255) * 3 + ((c >> 8) & 255) * 6 + (c & 255)
}

/// Joins the arm to the wrists of the hand art in `sp`, when it has any.
fn fit_wrists(sp: &mut Sprite, show: Show) {
    let side = matches!(show, Show::Hand(Gesture::ThumbDown | Gesture::Flex));
    if let Some((mut joins, mut w)) = find_wrists(&sp.px, sp.w, side) {
        if !side {
            let found = w;
            for j in &mut joins {
                let (at, r) = round_base(&mut sp.px, sp.w, *j, &found);
                *j = at;
                w.r = w.r.min(r);
            }
        }
        sp.joins = joins;
        sp.wrist = Some(w);
    }
}

/// Paws for the gestures: how far each of the four toes is out.
fn paw_toes(g: Gesture) -> [f32; 4] {
    match g {
        Gesture::Fist | Gesture::Punch | Gesture::Flex | Gesture::ThumbUp | Gesture::ThumbDown | Gesture::FingerHeart => [0.0; 4],
        Gesture::Point | Gesture::Shush | Gesture::You => [0.0, 1.0, 0.0, 0.0],
        Gesture::Ok => [0.0, 1.0, 1.0, 1.0],
        Gesture::Peace => [1.0, 1.0, 0.0, 0.0],
        _ => [1.0; 4],
    }
}

/// The sprite for `show`, from its art file when there is one (see `art_name`).
fn sprite(show: Show, skin: u32, s: f32) -> Sprite {
    let mut sp = drawn_sprite(show, skin, s);
    if let Some(img) = art_name(show).and_then(|name| crate::mods::art::image(&name)) {
        sp.px = drawn_over(img, sp.w, matches!(show, Show::Paw(_)).then_some(skin));
        fit_wrists(&mut sp, show);
    }
    sp
}

/// A hand, paw or bouquet as drawn here, `s` px tall, on a square canvas 1.5 times that.
pub(crate) fn drawn_sprite(show: Show, skin: u32, s: f32) -> Sprite {
    let n = (s * 1.5).ceil() as usize;
    let u = s / if matches!(show, Show::Hand(_)) { 48.0 } else { 90.0 };
    let mut c = Canvas::new(n, n, u);
    let ctr = (n as f32 / 2.0, n as f32 / 2.0);
    let at = |fx: f32, fy: f32| (ctr.0 + fx * s, ctr.1 + (fy - 0.5) * s);
    let (joins, lean) = match show {
        Show::Flowers => {
            flowers(&mut c, ctr, s);
            // The person's own fist, gripping the cone near its tip.
            let hs = 0.7 * s;
            let u = c.u;
            c.u = hs / 48.0;
            let joins = person_hand(&mut c, (ctr.0, ctr.1 + 0.3 * s + 0.14 * hs), hs, Gesture::Fist);
            c.u = u;
            (joins, 0.0)
        }
        Show::Paw(g) => {
            hand(&mut c, ctr, s, skin, true, 0.0, paw_toes(g));
            match g {
                Gesture::Heart | Gesture::FingerHeart => heart(&mut c, at(0.0, 0.0), 0.08 * s),
                Gesture::Punch => bang(&mut c, at(0.0, 0.42), s),
                _ => {}
            }
            (vec![at(0.0, 0.8)], 0.0)
        }
        Show::Hand(g) => {
            // Hands lean away from the arm a little, so it comes in under the heel of the palm.
            let lean = match g {
                Gesture::Point => 0.8,
                Gesture::Flex | Gesture::Heart | Gesture::ThumbDown => 0.0,
                _ => 0.2,
            };
            (person_hand(&mut c, ctr, s, g), lean)
        }
    };
    Sprite { px: c.px, w: n, h: n, s, pivot: at(0.0, 0.95), joins, lean, wrist: None }
}

/// Fur of the paws in the art files, turned into each pet's own fur.
pub const PAW_FUR: u32 = 0xFFF7_E6D2;

/// The art file that replaces a drawn hand, paw or bouquet, when there is one: square, the
/// same layout as the templates (`art/templates/hands`), any size.
pub fn art_name(show: Show) -> Option<String> {
    let snake = |g: Gesture| crate::mods::art::snake(&format!("{g:?}"));
    match show {
        Show::Hand(g) => Some(format!("hands/hand_{}.png", snake(g))),
        Show::Paw(g) => Some(format!("hands/paw_{}.png", snake(g))),
        Show::Flowers => Some("hands/flowers.png".into()),
    }
}

/// An art file scaled smoothly to `n` x `n` premultiplied pixels; with `fur`, colors close to
/// `PAW_FUR` are shifted to it.
fn drawn_over(mut img: image::RgbaImage, n: usize, fur: Option<u32>) -> Vec<u32> {
    if let Some(fur) = fur {
        let ch = |c: u32, sh: u32| ((c >> sh) & 255) as i32;
        let d = [ch(fur, 16) - ch(PAW_FUR, 16), ch(fur, 8) - ch(PAW_FUR, 8), ch(fur, 0) - ch(PAW_FUR, 0)];
        for p in img.pixels_mut() {
            let near = (0..3).map(|i| (p.0[i] as i32 - ch(PAW_FUR, 16 - 8 * i as u32)).abs()).sum::<i32>();
            if near < 90 {
                for i in 0..3 {
                    p.0[i] = (p.0[i] as i32 + d[i]).clamp(0, 255) as u8;
                }
            }
        }
    }
    let (iw, ih) = (img.width() as usize, img.height() as usize);
    let px: Vec<u32> = img.pixels().map(|p| crate::mods::art::premultiply(p.0)).collect();
    // Each pixel averages the art it covers, then is kept whole or dropped: crisp pixels.
    let span = |i: usize, len: usize| (i * len / n, ((i + 1) * len).div_ceil(n).max(i * len / n + 1).min(len));
    let mut out = vec![0; n * n];
    for y in 0..n {
        let (y0, y1) = span(y, ih);
        for x in 0..n {
            let (x0, x1) = span(x, iw);
            let mut sum = [0u32; 4];
            for row in px[y0 * iw..y1 * iw].chunks(iw) {
                for &c in &row[x0..x1] {
                    for (i, v) in sum.iter_mut().enumerate() {
                        *v += (c >> (24 - 8 * i)) & 255;
                    }
                }
            }
            let k = ((y1 - y0) * (x1 - x0)) as u32;
            let a = sum[0] / k;
            if a >= 128 {
                let ch = |v: u32| (v * 255 / sum[0].max(1)).min(255);
                out[y * n + x] = 0xFF00_0000 | (ch(sum[1]) << 16) | (ch(sum[2]) << 8) | ch(sum[3]);
            }
        }
    }
    even_outline(&mut out, n);
    out
}

/// Makes the picture's outline one pixel wide all round: thick parts are thinned, then the
/// rim gets the outline's own color, so it neither breaks nor fades.
fn even_outline(px: &mut [u32], n: usize) {
    let Some(ink) = outline_color(px, n) else { return };
    thin_outline(px, n);
    thin_outline(px, n);
    close_slits(px, n, ink);
    let clear = |px: &[u32], i: usize| {
        let (x, y) = (i % n, i / n);
        [x == 0 || px[i - 1] >> 24 == 0, x + 1 == n || px[i + 1] >> 24 == 0, y == 0 || px[i - n] >> 24 == 0, y + 1 == n || px[i + n] >> 24 == 0].iter().filter(|&&c| c).count()
    };
    for _ in 0..2 {
        let src = px.to_vec();
        for i in (0..n * n).filter(|&i| src[i] >> 24 != 0 && clear(&src, i) >= 3) {
            px[i] = 0;
        }
    }
    let src = px.to_vec();
    for i in (0..n * n).filter(|&i| src[i] >> 24 != 0 && clear(&src, i) > 0) {
        px[i] = ink;
    }
}

/// Fills small holes inside the picture with its outline color: creases between fingers, not the
/// ring of an OK sign.
fn close_slits(px: &mut [u32], n: usize, ink: u32) {
    let mut seen = vec![false; n * n];
    for start in 0..n * n {
        let (mut hole, mut todo, mut open) = (Vec::new(), vec![start], false);
        while let Some(i) = todo.pop() {
            if seen[i] || px[i] >> 24 != 0 {
                continue;
            }
            seen[i] = true;
            hole.push(i);
            let (x, y) = (i % n, i / n);
            if x == 0 || y == 0 || x + 1 == n || y + 1 == n {
                open = true;
                continue;
            }
            todo.extend([i - 1, i + 1, i - n, i + n]);
        }
        if !open && hole.len() * 300 < n * n {
            for i in hole {
                px[i] = ink;
            }
        }
    }
}

/// The middle color of the dark pixels on the picture's rim; None when it has no dark outline.
fn outline_color(px: &[u32], n: usize) -> Option<u32> {
    let mut all: Vec<u32> = px.iter().filter(|&&c| c >> 24 != 0).map(|&c| lum(c)).collect();
    if all.is_empty() {
        return None;
    }
    let half = all.len() / 2;
    let mid = *all.select_nth_unstable(half).1;
    let open = |i: usize| px[i] >> 24 == 0;
    let rim = |i: usize| i % n == 0 || i % n == n - 1 || i < n || i >= n * (n - 1) || open(i - 1) || open(i + 1) || open(i - n) || open(i + n);
    let rims: Vec<u32> = (0..n * n).filter(|&i| !open(i) && rim(i)).map(|i| px[i]).collect();
    let mut dark: Vec<u32> = rims.iter().copied().filter(|&c| lum(c) * 10 < mid * 6).collect();
    if dark.len() * 4 < rims.len() {
        return None;
    }
    dark.sort_unstable_by_key(|&c| lum(c));
    Some(dark[dark.len() / 2])
}

/// Drops the outer pixel of an outline two or more pixels thick.
/// Dark means well under the picture's middle brightness, so dark fur stays whole.
fn thin_outline(px: &mut [u32], n: usize) {
    let mut seen: Vec<u32> = px.iter().filter(|&&c| c >> 24 != 0).map(|&c| lum(c)).collect();
    if seen.is_empty() {
        return;
    }
    let half = seen.len() / 2;
    let mid = *seen.select_nth_unstable(half).1;
    let src = px.to_vec();
    let at = |x: isize, y: isize| if x < 0 || y < 0 || x >= n as isize || y >= n as isize { 0 } else { src[y as usize * n + x as usize] };
    let dark = |c: u32| c >> 24 != 0 && lum(c) * 10 < mid * 6;
    for y in 0..n as isize {
        for x in 0..n as isize {
            if !dark(at(x, y)) {
                continue;
            }
            let outer = [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().any(|&(dx, dy)| at(x + dx, y + dy) >> 24 == 0 && dark(at(x - dx, y - dy)));
            if outer {
                px[y as usize * n + x as usize] = 0;
            }
        }
    }
}

/// Draws the arm (both, for the heart) from `from` and the sprite over it: the hand centered at
/// `c`, `s` px tall, turned by `tilt` about its wrist, its thumb toward the arm.
fn draw_frame(cv: &mut Canvas, sp: &Sprite, arm: &Arm, from: P, c: P, s: f32, tilt: f32) {
    let side = if from.0 < c.0 { 1.0 } else { -1.0 };
    let (sn, cs) = (sp.lean * side + tilt).sin_cos();
    let k = s / sp.s;
    let wrist = (c.0, c.1 + 0.45 * s);
    let fwd = |q: P| {
        let (x, y) = ((q.0 - sp.pivot.0) * k * side, (q.1 - sp.pivot.1) * k);
        (wrist.0 + x * cs - y * sn, wrist.1 + x * sn + y * cs)
    };
    let end = sp.wrist.map_or(Wrist { r: s * 0.17, skin: arm.skin, ink: INK }, |w| Wrist { r: w.r * k, ..w });
    for &j in &sp.joins {
        draw_arm(cv, arm, &end, from, fwd(j));
    }
    let corners = [(0.0, 0.0), (sp.w as f32, 0.0), (0.0, sp.h as f32), (sp.w as f32, sp.h as f32)].map(fwd);
    let lo = |f: fn(&P) -> f32| corners.iter().map(f).fold(f32::MAX, f32::min);
    let hi = |f: fn(&P) -> f32| corners.iter().map(f).fold(f32::MIN, f32::max);
    let x0 = lo(|p| p.0).max(0.0) as usize;
    let y0 = lo(|p| p.1).max(0.0) as usize;
    let x1 = (hi(|p| p.0).max(0.0) as usize + 1).min(cv.w);
    let y1 = (hi(|p| p.1).max(0.0) as usize + 1).min(cv.h);
    for y in y0..y1 {
        for x in x0..x1 {
            let (dx, dy) = (x as f32 + 0.5 - wrist.0, y as f32 + 0.5 - wrist.1);
            let (lx, ly) = (dx * cs + dy * sn, -dx * sn + dy * cs);
            let q = (sp.pivot.0 + lx * side / k, sp.pivot.1 + ly / k);
            let src = nearest(&sp.px, sp.w, sp.h, q.0, q.1);
            if src != 0 {
                let o = &mut cv.px[y * cv.w + x];
                *o = over(*o, src);
            }
        }
    }
}

/// A person's hand (or foot) making gesture `g`, upright with the thumb on the left, centered at
/// `ctr`, `s` px tall. Returns where the arm joins it (both arms for the heart).
fn person_hand(c: &mut Canvas, ctr: P, s: f32, g: Gesture) -> Vec<P> {
    let (cx, cy) = ctr;
    let at = move |fx: f32, fy: f32| (cx + fx * s, cy + (fy - 0.5) * s);
    let l: &dyn Fn(P) -> P = &|p| p;
    let joins: &[(f32, f32)] = match g {
        Gesture::Spread => {
            waving_hand(c, l, &at, s);
            &[(0.0, 0.8)]
        }
        Gesture::Foot => {
            foot(c, l, &at, s);
            &[(-0.02, 0.8)]
        }
        Gesture::Hi | Gesture::Fist | Gesture::Point | Gesture::Shush | Gesture::Back => {
            gesture_hand(c, l, &at, s, g);
            &[(0.0, 0.78)]
        }
        Gesture::ThumbUp => {
            thumbs(c, l, &at, s, false);
            &[(-0.04, 0.74)]
        }
        Gesture::ThumbDown => {
            thumbs(c, l, &at, s, true);
            &[(-0.12, 0.5)]
        }
        Gesture::Ok => {
            ok_hand(c, l, &at, s);
            &[(0.02, 0.78)]
        }
        Gesture::You => {
            you_hand(c, l, &at, s);
            &[(0.03, 0.72)]
        }
        Gesture::FingerHeart => {
            finger_heart(c, l, &at, s);
            &[(0.05, 0.74)]
        }
        Gesture::Punch => {
            punch(c, l, &at, s);
            &[(0.0, 0.7)]
        }
        Gesture::Flex => {
            flex(c, l, &at, s);
            &[(-0.45, 0.86)]
        }
        Gesture::Peace => {
            peace(c, l, &at, s);
            &[(0.02, 0.8)]
        }
        Gesture::Heart => {
            heart_hands(c, l, &at, s);
            &[(-0.185, 0.72), (0.185, 0.72)]
        }
    };
    joins.iter().map(|&(x, y)| at(x, y)).collect()
}

/// A hand shape: `l` maps canvas points into the hand's own frame, where `at(fx, fy)` is a point
/// of the hand (x across, -0.5..0.5, thumb side left; y down, 0 at the fingertips, 1 at the wrist).
type Local<'a> = &'a dyn Fn(P) -> P;
type At<'a> = &'a dyn Fn(f32, f32) -> P;

/// Paints `f`, given in the hand's frame, as skin with its outline, shaded softly along its
/// lower right edge.
fn skin(c: &mut Canvas, l: Local, f: impl Fn(P) -> f32) {
    c.paint(|p| f(l(p)), HAND_SKIN, INK, 1.0);
    let (lw, off) = (c.u, c.u * 2.6);
    c.paint_soft(|p| (f(l(p)) + lw).max(-f(l((p.0 + off, p.1 + off)))), HAND_SHADE, HAND_SHADE, 0.0, c.u * 1.5);
}

/// Paints `f` (hand frame) in one color, softly, only well inside `inside` (hand frame).
fn mark(c: &mut Canvas, l: Local, inside: &dyn Fn(P) -> f32, f: impl Fn(P) -> f32, col: u32) {
    let u = c.u;
    c.paint_soft(
        |p| {
            let q = l(p);
            f(q).max(inside(q) + u)
        },
        col,
        col,
        0.0,
        u * 0.8,
    );
}

/// A thin crease from `a` to `b` (hand frame), inside `inside`.
fn crease(c: &mut Canvas, l: Local, inside: &dyn Fn(P) -> f32, a: P, b: P) {
    let r = c.u * 0.45;
    c.paint(
        |p| {
            let q = l(p);
            capsule(q, a, b, r).max(inside(q))
        },
        HAND_LINE,
        HAND_LINE,
        0.0,
    );
}

/// A palm centered at (x, y) (hand units), `hw` x `hh` half size: square at the top where the
/// fingers grow, rounded underneath.
#[allow(clippy::too_many_arguments)]
fn palm(q: P, at: At, s: f32, x: f32, y: f32, hw: f32, hh: f32) -> f32 {
    let top = round_box(q, at(x, y - hh * 0.35), (hw * s, hh * 0.65 * s), 0.05 * s);
    top.min(ellipse(q, at(x, y + hh * 0.1), (hw * s, hh * 0.9 * s), 0.0))
}

/// The lines across a palm, centered at x (hand units).
fn palm_lines(c: &mut Canvas, l: Local, inside: &dyn Fn(P) -> f32, at: At, s: f32, x: f32) {
    mark(c, l, inside, |q| capsule(q, at(x - 0.12, 0.6), at(x + 0.02, 0.8), 0.012 * s), HAND_SHADE);
    mark(c, l, inside, |q| capsule(q, at(x - 0.04, 0.56), at(x + 0.13, 0.62), 0.012 * s), HAND_SHADE);
}

/// Fingers side by side, index to little: x, top, half width; rounded at the tip.
fn finger(q: P, at: At, s: f32, x: f32, top: f32, bottom: f32) -> f32 {
    round_box(q, at(x, (top + bottom) / 2.0), (0.062 * s, (bottom - top) / 2.0 * s), 0.058 * s)
}

/// A pixel-art hand making a gesture (hi, fist, point, shush, back of the hand), fingers side by
/// side with black lines between them, like a classic pixel cursor hand.
fn gesture_hand(c: &mut Canvas, l: Local, at: At, s: f32, g: Gesture) {
    let tops = [0.12, 0.05, 0.1, 0.2];
    let xs = [-0.15, -0.05, 0.05, 0.15];
    let straight: [bool; 4] = match g {
        Gesture::Fist => [false; 4],
        Gesture::Point | Gesture::Shush => [true, false, false, false],
        _ => [true; 4],
    };
    let top = |i: usize| if straight[i] { tops[i] } else { 0.36 };
    let open = matches!(g, Gesture::Hi | Gesture::Back);
    let back = g == Gesture::Back;
    // The back of a hand has its thumb on the other side.
    let tx = if back { -1.0 } else { 1.0 };
    let thumb = if open { (at(-0.19 * tx, 0.7), at(-0.33 * tx, 0.5)) } else { (at(-0.2, 0.52), at(0.0, 0.47)) };
    let silhouette = |q: P| {
        let mut d = palm(q, at, s, 0.0, 0.66, 0.2, 0.2);
        for i in 0..4 {
            d = d.min(finger(q, at, s, xs[i], top(i), 0.6));
        }
        if !open {
            // A closed hand is round, its curled thumb a fat pad on the side.
            d = d.min(circle(q, at(-0.03, 0.63), 0.22 * s));
        }
        // A curled thumb lies across the fingers, part of the same shape.
        d.min(capsule(q, thumb.0, thumb.1, if open { 0.07 } else { 0.085 } * s))
    };
    skin(c, l, silhouette);
    for i in 0..3 {
        let x = (xs[i] + xs[i + 1]) / 2.0;
        crease(c, l, &silhouette, at(x, top(i).max(top(i + 1)) + 0.04), at(x, if open { 0.5 } else { 0.44 }));
    }
    if !open {
        crease(c, l, &silhouette, at(-0.16, 0.45), at(0.03, 0.42));
    }
    if back {
        for i in 0..4 {
            let nail = |q: P| round_box(q, at(xs[i], top(i) + 0.065), (0.03 * s, 0.04 * s), 0.02 * s);
            c.paint(|p| nail(l(p)), HAND_LIGHT, HAND_SHADE, 1.0);
            mark(c, l, &silhouette, |q| capsule(q, at(xs[i] - 0.02, 0.52), at(xs[i] + 0.02, 0.52), 0.012 * s), HAND_SHADE);
        }
    } else {
        knuckles(c, l, &silhouette, at, &xs, |i| straight[i] && open);
        if g != Gesture::Point {
            palm_lines(c, l, &silhouette, at, s, 0.04);
        }
    }
}

/// Short dashes across the finger roots, like knuckle creases (`on`: which fingers have one).
fn knuckles(c: &mut Canvas, l: Local, inside: &dyn Fn(P) -> f32, at: At, xs: &[f32], on: impl Fn(usize) -> bool) {
    let r = c.u * 0.4;
    for (i, &x) in xs.iter().enumerate() {
        if on(i) {
            mark(c, l, inside, |q| capsule(q, at(x - 0.03, 0.5), at(x + 0.01, 0.5), r), HAND_LINE);
        }
    }
}

/// A fist turned sideways, the thumb up (or down).
fn thumbs(c: &mut Canvas, l: Local, at: At, s: f32, down: bool) {
    let at = |fx: f32, fy: f32| at(fx, if down { 1.0 - fy } else { fy });
    skin(c, l, |q| capsule(q, at(-0.1, 0.5), at(-0.1, 0.14), 0.075 * s));
    let ys = [0.5, 0.6, 0.7, 0.79];
    let body = |q: P| {
        let mut d = round_box(q, at(0.03, 0.62), (0.2 * s, 0.18 * s), 0.07 * s);
        for y in ys {
            d = d.min(round_box(q, at(0.1, y), (0.17 * s, 0.05 * s), 0.045 * s));
        }
        d
    };
    skin(c, l, body);
    for i in 0..3 {
        let y = (ys[i] + ys[i + 1]) / 2.0;
        crease(c, l, &body, at(0.02, y), at(0.3, y));
    }
    c.paint(|p| round_box(l(p), at(-0.1, 0.2), (0.04 * s, 0.035 * s), 0.02 * s), HAND_LIGHT, HAND_SHADE, 1.0);
    mark(c, l, &body, |q| ellipse(q, at(-0.06, 0.68), (0.05 * s, 0.04 * s), 0.0), HAND_LIGHT);
}

/// Thumb and index in a ring, the other three fingers up.
fn ok_hand(c: &mut Canvas, l: Local, at: At, s: f32) {
    let xs = [0.0, 0.1, 0.19];
    let tops = [0.06, 0.1, 0.2];
    let ring = at(-0.17, 0.37);
    let silhouette = |q: P| {
        let mut d = palm(q, at, s, 0.03, 0.66, 0.2, 0.2);
        for i in 0..3 {
            d = d.min(finger(q, at, s, xs[i], tops[i], 0.6));
        }
        d = d.min(circle(q, ring, 0.14 * s).abs() - 0.05 * s);
        d.min(ellipse(q, at(-0.1, 0.55), (0.12 * s, 0.12 * s), 0.0))
    };
    skin(c, l, silhouette);
    for i in 0..2 {
        let x = (xs[i] + xs[i + 1]) / 2.0;
        crease(c, l, &silhouette, at(x, tops[i].max(tops[i + 1]) + 0.04), at(x, 0.5));
    }
    crease(c, l, &silhouette, at(-0.055, 0.3), at(-0.055, 0.5));
    knuckles(c, l, &silhouette, at, &xs, |_| true);
    palm_lines(c, l, &silhouette, at, s, 0.06);
}

/// A fist with the index finger pointing at the viewer: its tip and nail seen head on.
fn you_hand(c: &mut Canvas, l: Local, at: At, s: f32) {
    let thumb = (at(-0.2, 0.64), at(0.02, 0.6));
    let body = |q: P| {
        let d = palm(q, at, s, 0.03, 0.63, 0.21, 0.18).min(circle(q, at(0.0, 0.62), 0.21 * s));
        d.min(capsule(q, thumb.0, thumb.1, 0.08 * s))
    };
    skin(c, l, body);
    for x in [0.08, 0.16] {
        crease(c, l, &body, at(x, 0.47), at(x, 0.58));
    }
    crease(c, l, &body, at(-0.18, 0.6), at(0.04, 0.56));
    skin(c, l, |q| circle(q, at(-0.06, 0.45), 0.14 * s));
    c.paint(|p| ellipse(l(p), at(-0.06, 0.4), (0.075 * s, 0.06 * s), 0.0), HAND_LIGHT, HAND_SHADE, 1.0);
}

/// Index and middle finger up in a V, the other two curled under the thumb.
fn peace(c: &mut Canvas, l: Local, at: At, s: f32) {
    let w = 0.066 * s;
    let index = (at(-0.08, 0.5), at(-0.16, 0.08));
    let middle = (at(0.05, 0.5), at(0.12, 0.04));
    let xs = [0.1, 0.19];
    let shape = |q: P| {
        let mut d = palm(q, at, s, 0.02, 0.66, 0.2, 0.2);
        d = d.min(capsule(q, index.0, index.1, w)).min(capsule(q, middle.0, middle.1, w));
        d = d.min(circle(q, at(0.0, 0.64), 0.21 * s));
        for x in xs {
            d = d.min(finger(q, at, s, x, 0.38, 0.6));
        }
        d
    };
    skin(c, l, shape);
    crease(c, l, &shape, at(-0.015, 0.3), at(-0.015, 0.5));
    crease(c, l, &shape, at(0.145, 0.42), at(0.145, 0.52));
    knuckles(c, l, &shape, at, &[-0.08, 0.05], |_| true);
    // The thumb folded across the curled fingers.
    skin(c, l, |q| capsule(q, at(-0.23, 0.63), at(0.13, 0.52), 0.065 * s));
}

/// A fist with the thumb crossed over the index finger, a little heart above.
fn finger_heart(c: &mut Canvas, l: Local, at: At, s: f32) {
    let xs = [0.0, 0.1, 0.19];
    let body = |q: P| {
        let mut d = palm(q, at, s, 0.05, 0.65, 0.19, 0.18).min(circle(q, at(-0.03, 0.6), 0.2 * s));
        for x in xs {
            d = d.min(finger(q, at, s, x, 0.4, 0.6));
        }
        d
    };
    let index = (at(-0.05, 0.5), at(-0.13, 0.2));
    let thumb = (at(-0.17, 0.5), at(-0.03, 0.22));
    let shape = |q: P| body(q).min(capsule(q, index.0, index.1, 0.07 * s)).min(capsule(q, thumb.0, thumb.1, 0.075 * s));
    skin(c, l, shape);
    for i in 0..2 {
        let x = (xs[i] + xs[i + 1]) / 2.0;
        crease(c, l, &shape, at(x, 0.44), at(x, 0.56));
    }
    // Where the thumb crosses over the index finger.
    crease(c, l, &shape, at(-0.15, 0.46), at(-0.06, 0.28));
    c.paint(|p| heart_d(l(p), at(0.1, 0.04), 0.1 * s), HEART, INK, 1.0);
}

/// A fist punched toward the viewer, knuckles first, with yellow impact marks above it.
fn punch(c: &mut Canvas, l: Local, at: At, s: f32) {
    bang(c, at(0.0, 0.53), s);
    let body = |q: P| round_box(q, at(0.0, 0.55), (0.25 * s, 0.21 * s), 0.09 * s);
    skin(c, l, body);
    for x in [-0.125, 0.0, 0.125] {
        crease(c, l, &body, at(x, 0.36), at(x, 0.6));
    }
    for x in [-0.19, -0.06, 0.06, 0.19] {
        mark(c, l, &body, |q| ellipse(q, at(x, 0.41), (0.04 * s, 0.025 * s), 0.0), HAND_LIGHT);
    }
    skin(c, l, |q| capsule(q, at(-0.22, 0.66), at(0.08, 0.64), 0.065 * s));
}

/// A bent arm showing off a big round biceps, the fist curled up with its fingertips showing.
fn flex(c: &mut Canvas, l: Local, at: At, s: f32) {
    let shape = |q: P| {
        let d = capsule(q, at(-0.45, 0.86), at(0.1, 0.66), 0.13 * s);
        let d = d.min(ellipse(q, at(-0.2, 0.7), (0.27 * s, 0.15 * s), -0.15));
        let d = d.min(capsule(q, at(0.13, 0.66), at(0.13, 0.32), 0.15 * s));
        d.min(ellipse(q, at(0.0, 0.27), (0.24 * s, 0.2 * s), 0.0))
    };
    skin(c, l, shape);
    // Curled fingertips along the top of the fist, a nail dot beside them.
    for (x, y) in [(-0.13, 0.19), (-0.06, 0.16), (0.02, 0.15)] {
        let r = 0.042 * s;
        let lw = c.u * 0.5;
        c.paint(
            |p| {
                let q = l(p);
                let ring = circle(q, at(x, y), r).abs() - lw;
                ring.max(at(x, y).0 + 0.01 * s - q.0).max(shape(q))
            },
            INK,
            INK,
            0.0,
        );
    }
    c.paint(|p| circle(l(p), at(0.1, 0.25), 0.02 * s), INK, INK, 0.0);
    mark(c, l, &shape, |q| capsule(q, at(0.21, 0.45), at(0.21, 0.62), 0.015 * s), HAND_SHADE);
}

/// Two fists side by side, knuckles up, their thumbs and index fingers making a heart-shaped
/// hole between them.
fn heart_hands(c: &mut Canvas, l: Local, at: At, s: f32) {
    let hole = |q: P| heart_d(q, at(0.0, 0.36), 0.13 * s);
    let shape = |q: P| {
        let a = round_box(q, at(-0.185, 0.54), (0.145 * s, 0.24 * s), 0.12 * s);
        let b = round_box(q, at(0.185, 0.54), (0.145 * s, 0.24 * s), 0.12 * s);
        // The fingertips arch over the hole; below it the two hands stay apart.
        let arch = heart_d(q, at(0.0, 0.33), 0.24 * s).max(q.1 - at(0.0, 0.44).1);
        a.min(b).min(arch).max(-hole(q))
    };
    skin(c, l, shape);
    for x in [-1.0f32, 1.0] {
        // Four curled fingers on top of each fist, the thumb's crease below.
        for k in 0..3 {
            let fx = x * (0.11 + k as f32 * 0.08);
            crease(c, l, &shape, at(fx, 0.3), at(fx, 0.46));
        }
        for k in 0..4 {
            let fx = x * (0.07 + k as f32 * 0.08);
            mark(c, l, &shape, |q| capsule(q, at(fx - 0.02, 0.4), at(fx + 0.02, 0.4), 0.012 * s), HAND_LINE);
        }
        crease(c, l, &shape, at(0.1 * x, 0.6), at(0.28 * x, 0.68));
    }
}

/// The sole of a bare foot, toes up, big toe on the thumb side.
fn foot(c: &mut Canvas, l: Local, at: At, s: f32) {
    let sole = |q: P| round_box(q, at(0.0, 0.62), (0.155 * s, 0.37 * s), 0.14 * s);
    skin(c, l, sole);
    for &(fx, fy, r) in &[(-0.13, 0.18, 0.06), (-0.03, 0.17, 0.045), (0.05, 0.2, 0.04), (0.12, 0.24, 0.036), (0.18, 0.3, 0.032)] {
        skin(c, l, |q| circle(q, at(fx, fy), r * s));
    }
    mark(c, l, &sole, |q| ellipse(q, at(-0.01, 0.37), (0.1 * s, 0.07 * s), 0.0), 0xFFF2_B0A0);
    mark(c, l, &sole, |q| capsule(q, at(0.09, 0.5), at(0.09, 0.62), 0.018 * s), HAND_LIGHT);
}

/// A pixel-art hand, five fingers spread wide and the thumb out low, palm to the viewer.
fn waving_hand(c: &mut Canvas, l: Local, at: At, s: f32) {
    let r = 0.076 * s;
    // Finger bases, angles from upright (degrees) and lengths.
    let fingers: Vec<(P, P)> = [(-0.15, 0.48, -26.0, 0.3), (-0.04, 0.45, -7.0, 0.36), (0.08, 0.46, 13.0, 0.32), (0.18, 0.53, 33.0, 0.25)]
        .iter()
        .map(|&(fx, fy, deg, len): &(f32, f32, f32, f32)| {
            let a = deg.to_radians();
            let b = at(fx, fy);
            (b, (b.0 + a.sin() * len * s, b.1 - a.cos() * len * s))
        })
        .collect();
    let ta = (-66f32).to_radians();
    let tb = at(-0.19, 0.7);
    let thumb = (tb, (tb.0 + ta.sin() * 0.27 * s, tb.1 - ta.cos() * 0.27 * s));
    let shape = |q: P| {
        let mut d = circle(q, at(0.02, 0.67), 0.23 * s);
        d = d.min(round_box(q, at(0.01, 0.58), (0.21 * s, 0.13 * s), 0.08 * s));
        for &(a, b) in &fingers {
            d = d.min(capsule(q, a, b, r));
        }
        d.min(capsule(q, thumb.0, thumb.1, r * 1.1))
    };
    skin(c, l, shape);
    // A darker edge down one side of each finger, light pads at their roots, the thumb crease.
    for &(a, b) in fingers.iter().chain(std::iter::once(&thumb)) {
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let len = dx.hypot(dy).max(1e-3);
        let n = (-dy / len * r * 0.5, dx / len * r * 0.5);
        mark(c, l, &shape, |q| capsule(q, (a.0 + n.0, a.1 + n.1), (b.0 + n.0, b.1 + n.1), r * 0.35), HAND_SHADE);
    }
    mark(c, l, &shape, |q| capsule(q, at(-0.12, 0.62), at(0.03, 0.82), 0.015 * s), HAND_SHADE);
}

/// A heart shape `r` px across its lobes' center line.
fn heart_d(p: P, c: P, r: f32) -> f32 {
    let a = circle(p, (c.0 - r * 0.5, c.1), r * 0.6);
    let b = circle(p, (c.0 + r * 0.5, c.1), r * 0.6);
    let t = polygon(p, &[(c.0 - r * 1.05, c.1 + r * 0.2), (c.0 + r * 1.05, c.1 + r * 0.2), (c.0, c.1 + r * 1.3)]);
    a.min(b).min(t)
}

const HEART: u32 = 0xFFFF_6F91;

fn heart(c: &mut Canvas, ctr: P, r: f32) {
    c.paint(|p| heart_d(p, ctr, r), HEART, INK, 1.2);
    let hi = mix(HEART, 0xFFFF_FFFF, 0.5);
    c.paint(|p| circle(p, (ctr.0 - r * 0.45, ctr.1 - r * 0.1), r * 0.18), hi, hi, 0.0);
}

/// Three yellow impact marks fanned out above `o`, for a hand `s` px tall.
fn bang(c: &mut Canvas, o: P, s: f32) {
    for deg in [-125.0f32, -90.0, -55.0] {
        let (sn, cs) = deg.to_radians().sin_cos();
        let (a, b) = ((o.0 + cs * 0.36 * s, o.1 + sn * 0.36 * s), (o.0 + cs * 0.5 * s, o.1 + sn * 0.5 * s));
        c.paint(|p| capsule(p, a, b, 0.028 * s), 0xFFFF_C83D, INK, 1.0);
    }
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
    c.paint(&shape, skin, INK, 1.6);
    let (lw, off) = (1.6 * c.u, 0.035 * s);
    let shade = mix(skin, INK, 0.14);
    c.paint_soft(|p| (shape(p) + lw).max(-shape((p.0 + off, p.1 + off))), shade, shade, 0.0, c.u * 2.0);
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
        c.paint(|p| capsule(p, (cx - 0.12 * s, y(0.55)), (cx + 0.05 * s, y(0.52)), 0.006 * s), dark, dark, 0.0);
        c.paint(|p| capsule(p, (cx - 0.1 * s, y(0.63)), (cx + 0.08 * s, y(0.6)), 0.006 * s), dark, dark, 0.0);
        let nail = mix(skin, 0xFFFF_FFFF, 0.55);
        for &(a, b) in fingers.iter().chain(std::iter::once(&thumb)) {
            let t = (b.0 + (a.0 - b.0) * 0.12, b.1 + (a.1 - b.1) * 0.12);
            c.paint(|p| circle(p, t, fr * 0.55), nail, dark, 1.0);
        }
    }
}

/// A bouquet centered at `c`, `s` px tall. Returns the tip of its cone.
fn flowers(c: &mut Canvas, ctr: P, s: f32) -> P {
    let (cx, cy) = ctr;
    let y = |f: f32| cy + (f - 0.5) * s;
    let green = 0xFF5C_B85C;
    let green_d = 0xFF3F_9E52;
    for &(dx, fy, a) in &[(-0.3, 0.42, -0.9), (0.3, 0.42, 0.9), (-0.18, 0.2, -0.4), (0.2, 0.22, 0.5), (0.0, 0.14, 0.1)] {
        c.paint(|p| ellipse(p, (cx + dx * s, y(fy)), (0.05 * s, 0.11 * s), a), green, INK, 1.4);
        c.paint(|p| capsule(p, (cx + dx * s * 0.9, y(fy) + 0.02 * s), (cx + dx * s * 0.4, y(fy) + 0.09 * s), 0.005 * s), green_d, green_d, 0.0);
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
            if polygon(p, &cone) < -2.0 * c.u && ((px + py) as f32 / (5.0 * c.u)) as usize % 3 == 0 {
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
    // A few hearts floating around.
    for &(dx, fy, r) in &[(-0.4, 0.12, 0.04), (0.38, 0.08, 0.05), (0.42, 0.4, 0.035), (-0.42, 0.5, 0.03)] {
        heart(c, (cx + dx * s, y(fy)), r * s);
    }
    (cx, y(0.98))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every person's gesture, then every paw's, the flowers and the splat.
    fn shows() -> Vec<Option<Show>> {
        let mut v: Vec<Option<Show>> = Gesture::ALL.iter().map(|&g| Some(Show::Hand(g))).collect();
        v.extend(Gesture::ALL.iter().map(|&g| Some(Show::Paw(g))));
        v.push(Some(Show::Flowers));
        v.push(None);
        v
    }

    /// A scene of `w` x `h` px: the arm from the bottom left corner, `None` the splat.
    /// Drawn on the coarse grid the app uses, then blown up.
    fn scene(show: Option<Show>, w: usize, h: usize) -> Vec<u32> {
        let Some(show) = show else { return draw_splat(w, h) };
        let k = ((h as f32 * 0.6 * 1.5 / GRAIN).round() as usize).max(1);
        let (lw, lh) = (w / k, h / k);
        let (from, to, s) = ((lw as f32 * 0.06, lh as f32 * 0.94), (lw as f32 * 0.6, lh as f32 * 0.47), lh as f32 * 0.6);
        let (skin, sleeve) = if matches!(show, Show::Paw(_)) { (0xFFF7_E6D2, None) } else { (HAND_SKIN, Some(0xFF8C_2F3A)) };
        let arm = Arm { skin: if show == Show::Flowers { FLOWER_SKIN } else { skin }, sleeve, thin: 1.0 };
        let mut cv = Canvas::new(lw, lh, 1.0);
        draw_frame(&mut cv, &sprite(show, skin, s), &arm, from, to, s, 0.0);
        (0..w * h).map(|i| cv.px[((i / w) / k).min(lh - 1) * lw + ((i % w) / k).min(lw - 1)]).collect()
    }

    /// Writes premultiplied pixels into `img` at (x0, y0), over its background.
    fn put(img: &mut image::RgbaImage, px: &[u32], w: usize, x0: usize, y0: usize) {
        for (i, &c) in px.iter().enumerate() {
            if c >> 24 == 0 {
                continue;
            }
            let p = img.get_pixel_mut((x0 + i % w) as u32, (y0 + i / w) as u32);
            let k = 255 - (c >> 24);
            for (j, sh) in [16u32, 8, 0].iter().enumerate() {
                p.0[j] = (((c >> sh) & 255) + (p.0[j] as u32 * k) / 255).min(255) as u8;
            }
        }
    }

    #[test]
    fn shapes_fill_a_good_part_of_their_canvas() {
        for show in shows() {
            let px = scene(show, 160, 120);
            let filled = px.iter().filter(|&&c| c != 0).count() as f32 / px.len() as f32;
            assert!((0.08..0.85).contains(&filled), "{show:?}: {filled}");
            assert_eq!(px[0], 0, "the corner stays clear");
        }
    }

    /// Pictures of all of them: `MPETS_PREVIEW=dir cargo test giant_preview -- --ignored`
    #[test]
    #[ignore]
    fn giant_preview() {
        let dir = std::env::var("MPETS_PREVIEW").expect("MPETS_PREVIEW");
        let (w, h) = (480usize, 360usize);
        let cols = 8;
        let all = shows();
        let rows = all.len().div_ceil(cols);
        let mut img = image::RgbaImage::from_pixel((w * cols) as u32, (h * rows) as u32, image::Rgba([90, 110, 140, 255]));
        for (i, &show) in all.iter().enumerate() {
            put(&mut img, &scene(show, w, h), w, (i % cols) * w, (i / cols) * h);
        }
        img.save(format!("{dir}/giant.png")).unwrap();
    }

    /// Hands as big as on a 1920x1040 screen: `MPETS_PREVIEW=dir cargo test giant_size_preview -- --ignored`
    #[test]
    #[ignore]
    fn giant_size_preview() {
        let dir = std::env::var("MPETS_PREVIEW").expect("MPETS_PREVIEW");
        let area = RECT { left: 0, top: 0, right: 1920, bottom: 1040 };
        let shows = [Show::Hand(Gesture::Hi), Show::Hand(Gesture::Fist), Show::Paw(Gesture::Hi), Show::Hand(Gesture::Heart)];
        let mut img = image::RgbaImage::from_pixel(1920, 1800, image::Rgba([90, 110, 140, 255]));
        for (i, show) in shows.into_iter().enumerate() {
            let mut g = Giant::new(show, area, (300.0, 900.0), HAND_SKIN, Some(0xFF5A_A9E6), 9.0, 3);
            let t = std::time::Instant::now();
            g.tick(RISE);
            println!("{show:?}: {} px a dot, drawn in {:?}", g.k, t.elapsed());
            let (w, h) = (g.win.w as u32, g.win.h as u32);
            let buf = g.win.buffer();
            let part = image::RgbaImage::from_fn(w, h, |x, y| {
                let c = buf[(y * w + x) as usize];
                image::Rgba([(c >> 16) as u8, (c >> 8) as u8, c as u8, (c >> 24) as u8])
            });
            let part = image::imageops::crop_imm(&part, w - 900, 0, 900, 880).to_image();
            image::imageops::overlay(&mut img, &part, (i % 2 * 960) as i64, (i / 2 * 900) as i64);
        }
        img.save(format!("{dir}/giant_size.png")).unwrap();
    }

    #[test]
    fn every_limb_touches_the_pointer_and_reaches_the_floor() {
        for limb in Limb::ALL {
            let at = |x: f32, y: f32| limb.color(x, y, 0.05, 0.03, 0xFFF4_A259, None);
            let near = |y: f32| (-20..=20).any(|i| at(i as f32 * 0.01, y).is_some());
            assert!(near(0.06), "{limb:?} touches the pointer");
            assert!((1..200).all(|i| near(0.06 + i as f32 * 0.05)), "{limb:?} is in one piece");
            assert!((0..200).all(|i| at(-0.99, i as f32 * 0.05).is_none() && at(0.99, i as f32 * 0.05).is_none()), "{limb:?} fits its window");
        }
    }

    /// Every limb that reaches for the mouse pointer, in its pet's colors:
    /// `MPETS_PREVIEW=dir cargo test limb_preview -- --ignored`
    #[test]
    #[ignore]
    fn limb_preview() {
        use crate::look::Wear;
        let dir = std::env::var("MPETS_PREVIEW").expect("MPETS_PREVIEW");
        let mut limbs: Vec<(Limb, u32, Option<u32>)> = Vec::new();
        for sp in Species::ALL {
            for coat in [0u8, 1] {
                let (fur, patch) = crate::fur_colors(&Character::animal_2d(sp, 1, Wear { coat, ..Wear::default() }), sp);
                limbs.push((Limb::of(sp), fur, patch));
            }
        }
        limbs.push((Limb::Hand, HAND_SKIN, Some(0xFF4A_7BD0)));
        let mut img = image::RgbaImage::from_pixel(170 * limbs.len() as u32, 420, image::Rgba([225, 228, 235, 255]));
        for (i, &(limb, fur, patch)) in limbs.iter().enumerate() {
            let mut r = Reach::new(limb, fur, patch, 1.25);
            r.draw((130.0, 90.0), (100.0, 500.0), 430.0);
            let w = r.win.w as usize;
            for (j, &c) in r.win.buffer().iter().enumerate() {
                let (x, y) = (j % w + i * 170, j / w);
                if c >> 24 != 0 && x < img.width() as usize && y < 420 && j % w < 200 {
                    img.put_pixel(x as u32, y as u32, image::Rgba([(c >> 16) as u8, (c >> 8) as u8, c as u8, 255]));
                }
            }
        }
        img.save(format!("{dir}/limbs.png")).unwrap();
    }

    /// Pets holding out a hand and a foot, the limb leaving their body in a straight line:
    /// `MPETS_PREVIEW=dir cargo test reach_preview -- --ignored`
    #[test]
    #[ignore]
    fn reach_preview() {
        use crate::character::{Character, Key};
        let dir = std::env::var("MPETS_PREVIEW").expect("MPETS_PREVIEW");
        let look = crate::look::Look::default();
        let suit = crate::look::Look { outfit: 3, ..look };
        let pets = [Character::person(1, &look), Character::person_3d(1, &look), Character::person(1, &suit), Character::person_3d(1, &suit)];
        let (w, h) = (640usize, 360usize);
        let cells = [(Key::Reach, Show::Hand(Gesture::Hi)), (Key::Reach, Show::Hand(Gesture::ThumbUp)), (Key::Leg, Show::Hand(Gesture::Foot))];
        let mut img = image::RgbaImage::from_pixel((w * cells.len()) as u32, (h * pets.len()) as u32, image::Rgba([40, 44, 52, 255]));
        for (r, pet) in pets.iter().enumerate() {
            for (i, &(key, show)) in cells.iter().enumerate() {
                let f = pet.frame(key);
                let sc = pet.scale;
                let feet = (100.0, h as f32 - 10.0);
                let bh = pet.body_px().1;
                // 3D figures kick their leg out in place: the leg starts at the hip, in the
                // trousers' color, as in the app.
                let (from, cloth) = if key == Key::Reach {
                    (pet.reach_from, if pet.turns() { pet.shirt_color() } else { pet.reach_cloth.or_else(|| pet.shirt_color()) })
                } else {
                    (Some(pet.leg_from.unwrap_or((bh * 0.12, bh * 0.3))), pet.leg_cloth.or_else(|| pet.pants_color()))
                };
                let Some(from) = from else { continue };
                let from = (feet.0 + from.0, feet.1 - from.1);
                let arm = Arm { skin: HAND_SKIN, sleeve: cloth, thin: 1.6 * sc as f32 };
                let mut cv = Canvas::new(w, h, 1.0);
                let s = 200.0;
                draw_frame(&mut cv, &sprite(show, HAND_SKIN, s), &arm, from, (430.0, 150.0), s, 0.0);
                let (x0, y0) = (feet.0 as i32 - (f.w * sc) as i32 / 2, feet.1 as i32 - (f.h * sc) as i32);
                for y in 0..f.h * sc {
                    for x in 0..f.w * sc {
                        let c = f.px[(y / sc) * f.w + x / sc];
                        let (tx, ty) = (x0 + x as i32, y0 + y as i32);
                        if c >> 24 != 0 && tx >= 0 && ty >= 0 && (tx as usize) < w && (ty as usize) < h {
                            cv.px[ty as usize * w + tx as usize] = c;
                        }
                    }
                }
                put(&mut img, &cv.px, w, i * w, r * h);
            }
        }
        img.save(format!("{dir}/reach.png")).unwrap();
    }

    /// A hand held out by the photo pet `MPETS_PHOTO`, to the left and to the right:
    /// `MPETS_PREVIEW=dir cargo test photo_reach_preview -- --ignored`
    #[test]
    #[ignore]
    fn photo_reach_preview() {
        let dir = std::env::var("MPETS_PREVIEW").expect("MPETS_PREVIEW");
        let cut = image::open(std::env::var("MPETS_PHOTO").expect("MPETS_PHOTO")).unwrap().to_rgba8();
        let pet = Character::from_cutout(&cut, crate::character::Style::Detail, 1);
        println!("body {:?} root {:?} tip {:?} shoulder {:?}", pet.body_px(), pet.reach_from, pet.hand_tip(Key::Reach), pet.shoulder());
        let area = RECT { left: 0, top: 0, right: 1920, bottom: 1040 };
        let mut img = image::RgbaImage::from_pixel(1920, 2080, image::Rgba([90, 110, 140, 255]));
        for (i, (x, toward)) in [(1500.0f32, -1.0f32), (400.0, 1.0)].into_iter().enumerate() {
            let from = crate::stunt_shoulder(&pet, true, crate::pet::Stunt::Shush, (x, 900.0), toward);
            let mut g = Giant::new(Show::Hand(Gesture::Shush), area, from, HAND_SKIN, Some(0xFF22_2226), 5.0, pet.scale);
            g.tick(RISE);
            let (w, h) = (g.win.w as usize, g.win.h as usize);
            put(&mut img, g.win.buffer(), w, g.pos.0 as usize, g.pos.1 as usize + i * 1040);
            assert!(h > 0);
            let (fw, fh) = pet.window_size();
            let mut px = vec![0; fw * fh];
            pet.compose(&mut px, fw, fh, Key::Reach, pet.view_of(if toward < 0.0 { std::f32::consts::PI } else { 0.0 }), &[], 0);
            put(&mut img, &px, fw, x as usize - fw / 2, 900 - fh + i * 1040);
        }
        img.save(format!("{dir}/photo_reach.png")).unwrap();
    }

    #[test]
    fn an_arm_leaves_a_person_from_the_upper_body() {
        use crate::look::Look;
        for female in [false, true] {
            let look = Look::for_gender(female);
            for pet in [Character::person(1, &look), Character::person_3d(1, &look)] {
                let h = pet.body_px().1;
                let (_, y) = crate::stunt_shoulder(&pet, true, crate::pet::Stunt::Hi, (0.0, 0.0), 1.0);
                assert!((0.3..1.0).contains(&(-y / h)), "{} of {h}", -y);
                assert!((0.35..0.95).contains(&(pet.shoulder().1 / h)), "{:?} of {h}", pet.shoulder());
            }
        }
    }

    /// An animal running off for its bouquet and back, frame by frame:
    /// `MPETS_PREVIEW=dir cargo test fetch_preview -- --ignored`
    #[test]
    #[ignore]
    fn fetch_preview() {
        use crate::look::Wear;
        use crate::voxel::Species;
        let dir = std::env::var("MPETS_PREVIEW").expect("MPETS_PREVIEW");
        let area = RECT { left: 0, top: 0, right: 1920, bottom: 1040 };
        let pets = [Character::animal_2d(Species::Cat, 1, Wear::default()), Character::animal_3d(Species::Dog, 1, Wear::default())];
        for (i, pet) in pets.iter().enumerate() {
            let mut img = image::RgbaImage::from_pixel(1920, 1740, image::Rgba([90, 110, 140, 255]));
            let mut cell = 0;
            let mut g = Giant::fetch(pet, area, (300.0, 1040.0), 5.0, false);
            let mut worst = std::time::Duration::ZERO;
            for n in 0..560 {
                let t = std::time::Instant::now();
                assert!(g.tick(1.0 / 60.0), "still out");
                worst = worst.max(t.elapsed());
                assert!(g.away());
                if !matches!(n, 0 | 40 | 70 | 110 | 140 | 170 | 185 | 195 | 201 | 206 | 300 | 515 | 530 | 545 | 559) {
                    continue;
                }
                let win = &mut g.fetch.as_mut().unwrap().win;
                let r = crate::win::window_rect(win.hwnd as usize);
                let (w, h) = (win.w as u32, win.h as u32);
                let buf = win.buffer();
                let part = image::RgbaImage::from_fn(w, h, |x, y| {
                    let c = buf[(y * w + x) as usize];
                    image::Rgba([(c >> 16) as u8, (c >> 8) as u8, c as u8, (c >> 24) as u8])
                });
                let mut screen = image::RgbaImage::from_pixel(1920, 1040, image::Rgba([90, 110, 140, 255]));
                image::imageops::overlay(&mut screen, &part, r.left as i64, r.top as i64);
                let small = image::imageops::thumbnail(&screen, 636, 344);
                image::imageops::overlay(&mut img, &small, cell % 3 * 640, cell / 3 * 348);
                cell += 1;
            }
            println!("slowest frame: {worst:?}");
            img.save(format!("{dir}/fetch_{i}.png")).unwrap();
        }
    }

    #[test]
    fn a_fetched_bouquet_is_held_out_and_then_the_pet_is_back() {
        let pet = Character::cat(1);
        let area = RECT { left: 0, top: 0, right: 1920, bottom: 1040 };
        for stays in [false, true] {
            let mut g = Giant::fetch(&pet, area, (1500.0, 1040.0), 1.0, stays);
            let (mut t, mut away) = (0.0, 0.0);
            while g.tick(0.05) && t < 20.0 {
                t += 0.05;
                away += if g.away() { 0.05 } else { 0.0 };
            }
            let home = if stays { 0.0 } else { RUN_HOME };
            assert!((away - FETCH - 1.0 - home).abs() < 0.2, "{away} s away");
            assert!((t - away).abs() < 0.1, "{t} s in all");
        }
        // Called off on the way: it runs straight home.
        let mut g = Giant::fetch(&pet, area, (1500.0, 1040.0), 1.0, false);
        assert!(g.tick(0.05));
        g.leave();
        assert!(g.tick(RUN_HOME / 2.0));
        assert!(!g.tick(RUN_HOME));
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
