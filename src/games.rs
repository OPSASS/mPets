use windows_sys::Win32::Foundation::RECT;

use crate::character::{blit_rows, rows_size};
use crate::rng::Rng;
use crate::win::{PetWindow, WinKind};

pub mod arcade;
pub mod runner;

pub use arcade::{End, Out, LEVELS};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum GameKind {
    Badminton,
    Blocks,
    Shooter,
    /// Run and jump along a map that scrolls across the bottom of the screen.
    Runner,
}

/// What the game wants the pet to do this tick.
#[derive(Default)]
pub struct PetCmd {
    /// x to move to (on its current surface).
    pub target: Option<f32>,
    /// Swing the racket now.
    pub swing: bool,
    /// Sit and "press buttons" (console games).
    pub playing: bool,
    /// Set once when the match ends: Some(true) = the pet is happy (won), Some(false) = sad.
    pub finish: Option<bool>,
    /// x the pet should look toward.
    pub face: Option<f32>,
    /// The game draws the pet itself: hide the real one.
    pub hide: bool,
    /// Stands at the target cheering (two users play the match).
    pub cheer: bool,
}

/// The pet as the game sees it.
pub struct PetInfo {
    pub x: f32,
    /// Feet y.
    pub y: f32,
    pub body_h: f32,
    pub half_w: f32,
    pub facing: f32,
}

pub const ICON_RACKET: &[&str] = &[
    "..KKK..", ".KWKWK.", "KWKWKWK", "KKWKWKK", "KWKWKWK", ".KWKWK.", "..KKK..", "...K...", "...G...", "...b...", "...b...",
];
pub const ICON_RUNNER: &[&str] = &["K.......", "KRRRR...", "KRRHRR..", "KRRRR...", "K.......", "K..YY...", "K.YKKY..", "KKKKKKKK"];
pub const ICON_BLOCKS: &[&str] = &["KKKKKKK...", "KRRKRRK...", "KKKKKKK...", "KBBKYYKKKK", "KBBKYYKYYK", "KKKKKKKKKK"];
pub const SHIP: &[&str] = &["..K..", ".KBK.", "KBBBK", "BKHKB", "K...K"];
const ENEMY: &[&str] = &["KRRRK", "RKRKR", ".RRR.", "..R.."];
/// Takes two hits; comes from level 3 on.
const ENEMY_TOUGH: &[&str] = &["KvvvK", "vKvKv", ".vvv.", "..v.."];
const SHUTTLE: &[&str] = &["W.W.W", ".WWW.", ".WWW.", "..R..", ".RRR."];
const TROPHY: &[&str] = &[
    "KKKKKKKKK", "KYYYYYYYK", "KYHYYYYYK", ".KYYYYYK.", "..KYYYK..", "...KYK...", "...KYK...", "..KKKKK..", "..KYYYK..",
    "..KKKKK..",
];
const SAD: &[&str] = &[
    "..KKKKK..", ".KYYYYYK.", "KYKYYYKYK", "KYYYYYYYK", "KYBYYYYYK", "KYYKKKYYK", "KYKYYYKYK", ".KYYYYYK.", "..KKKKK..",
];

/// 3x5 digits for scores.
const DIGITS: [[&str; 5]; 10] = [
    ["###", "#.#", "#.#", "#.#", "###"],
    [".#.", "##.", ".#.", ".#.", "###"],
    ["###", "..#", "###", "#..", "###"],
    ["###", "..#", "###", "..#", "###"],
    ["#.#", "#.#", "###", "..#", "..#"],
    ["###", "#..", "###", "..#", "###"],
    ["###", "#..", "###", "#.#", "###"],
    ["###", "..#", "..#", ".#.", ".#."],
    ["###", "#.#", "###", "#.#", "###"],
    ["###", "#.#", "###", "..#", "###"],
];

const RESULT_TIME: f32 = 3.0;
/// Seconds without user input before the pet's AI takes the controls back.
const HANDOVER: f32 = 3.0;

fn fill(buf: &mut [u32], w: usize, h: usize, x: i32, y: i32, rw: i32, rh: i32, c: u32) {
    for yy in y.max(0)..(y + rh).min(h as i32) {
        for xx in x.max(0)..(x + rw).min(w as i32) {
            buf[yy as usize * w + xx as usize] = c;
        }
    }
}

/// Draws a number with the 3x5 font; returns the drawn width.
fn number(buf: &mut [u32], w: usize, h: usize, n: u32, x: i32, y: i32, ps: i32, c: u32) -> i32 {
    let s = n.to_string();
    let mut cx = x;
    for ch in s.bytes() {
        let d = &DIGITS[(ch - b'0') as usize];
        for (ry, row) in d.iter().enumerate() {
            for (rx, b) in row.bytes().enumerate() {
                if b == b'#' {
                    fill(buf, w, h, cx + rx as i32 * ps, y + ry as i32 * ps, ps, ps, c);
                }
            }
        }
        cx += 4 * ps;
    }
    cx - x - ps
}

/// Draws pixel rows rotated by `angle` (radians, clockwise on screen) around `pivot` (in row
/// cells), placing the pivot at pixel `at`. Nearest-neighbour, so it stays pixel-art.
#[allow(clippy::too_many_arguments)]
fn blit_rotated(buf: &mut [u32], w: usize, h: usize, rows: &[&str], ps: i32, pivot: (f32, f32), at: (f32, f32), angle: f32) {
    let (sin, cos) = angle.sin_cos();
    let ps = ps as f32;
    for y in 0..h {
        for x in 0..w {
            let (dx, dy) = ((x as f32 + 0.5 - at.0) / ps, (y as f32 + 0.5 - at.1) / ps);
            let sx = dx * cos + dy * sin + pivot.0;
            let sy = -dx * sin + dy * cos + pivot.1;
            if sx < 0.0 || sy < 0.0 {
                continue;
            }
            let Some(row) = rows.get(sy as usize) else { continue };
            let Some(&ch) = row.as_bytes().get(sx as usize) else { continue };
            let c = crate::character::palette(ch);
            if c != 0 {
                buf[y * w + x] = c;
            }
        }
    }
}

/// Angle quantized to `n` steps per turn: (step index, angle).
fn snap(angle: f32, n: i32) -> (i32, f32) {
    let step = std::f32::consts::TAU / n as f32;
    let i = (angle / step).round() as i32;
    (i.rem_euclid(n), i as f32 * step)
}

fn number_width(n: u32, ps: i32) -> i32 {
    n.to_string().len() as i32 * 4 * ps - ps
}

/// Window that is fully redrawn whenever its content key changes.
struct View {
    win: PetWindow,
    key: u64,
    pos: (i32, i32),
}

impl View {
    fn new(w: i32, h: i32, kind: WinKind) -> Self {
        let mut win = PetWindow::create(kind);
        win.resize(w, h);
        View { win, key: u64::MAX, pos: (i32::MIN, i32::MIN) }
    }

    fn show(&mut self, key: u64, x: i32, y: i32, draw: impl FnOnce(&mut [u32], usize, usize)) {
        if key != self.key {
            let (w, h) = (self.win.w as usize, self.win.h as usize);
            let buf = self.win.buffer();
            buf.fill(0);
            draw(buf, w, h);
            self.win.present(x, y);
            self.key = key;
            self.pos = (x, y);
        } else if (x, y) != self.pos {
            self.win.move_to(x, y);
            self.pos = (x, y);
        }
    }
}

// Badminton

#[derive(Clone, Copy, PartialEq, Eq)]
enum Side {
    User,
    Pet,
}

/// The other user of a two-player match, playing on the right half of our court.
struct CourtRival {
    id: u8,
    seed: u64,
    /// Their racket head, on our screen.
    racket: Option<(f32, f32)>,
    /// Seconds since we last heard from them.
    heard: f32,
    send_t: f32,
    /// We serve the next rally.
    serve: bool,
}

struct Badminton {
    net_x: f32,
    floor: f32,
    left: f32,
    right: f32,
    net_h: f32,
    k: f32,
    pos: (f32, f32),
    vel: (f32, f32),
    in_play: bool,
    serve_t: f32,
    last_hitter: Side,
    user_cd: f32,
    pet_cd: f32,
    score: (u32, u32),
    last_cursor: (f32, f32),
    cursor_vel: (f32, f32),
    net: View,
    board: View,
    shuttle: View,
    racket: View,
    /// The racket in the pet's hand; sized on first render from the pet's height.
    pet_racket: Option<(View, i32)>,
    /// Seconds left of the pet's swing.
    pet_swing: f32,
    /// Physics scale: px per court unit. Two-player matches use the court's width, so both
    /// screens fly the shuttle the same way whatever their size.
    phys: f32,
    rival: Option<CourtRival>,
    /// Our open invitation to the room, while playing alone.
    seed: u64,
    out: Vec<Out>,
    rival_racket: View,
}

const SWING_TIME: f32 = 0.3;
/// Half court width (court units) of a two-player match.
const COURT_HALF: f32 = 768.0;
/// Seconds without a message before the other player counts as gone.
const RIVAL_TIMEOUT: f32 = 8.0;
const RACKET_SEND: f32 = 0.05;

impl Badminton {
    fn new(area: RECT, k: f32) -> Self {
        let net_h = 120.0 * k;
        let ps = (3.0 * k).round().max(2.0) as i32;
        let (rw, rh) = rows_size(ICON_RACKET);
        let (sw, sh) = rows_size(SHUTTLE);
        Badminton {
            net_x: (area.left + area.right) as f32 / 2.0,
            floor: area.bottom as f32,
            left: area.left as f32,
            right: area.right as f32,
            net_h,
            k,
            pos: (0.0, 0.0),
            vel: (0.0, 0.0),
            in_play: false,
            serve_t: 1.5,
            last_hitter: Side::Pet,
            user_cd: 0.0,
            pet_cd: 0.0,
            score: (0, 0),
            last_cursor: (0.0, 0.0),
            cursor_vel: (0.0, 0.0),
            net: View::new((14.0 * k) as i32, net_h as i32, WinKind::Overlay),
            board: View::new(ps * 4 * 5 + ps * 6, ps * 7, WinKind::Overlay),
            shuttle: View::new(sw.max(sh) as i32 * ps * 3 / 2 + ps, sw.max(sh) as i32 * ps * 3 / 2 + ps, WinKind::Overlay),
            racket: View::new(rw as i32 * ps * 2, rh as i32 * ps * 2, WinKind::Overlay),
            pet_racket: None,
            pet_swing: 0.0,
            phys: k,
            rival: None,
            seed: 0,
            out: Vec::new(),
            rival_racket: View::new(rw as i32 * ps * 2, rh as i32 * ps * 2, WinKind::Overlay),
        }
    }

    /// Plays against the pet; with `can_duel`, the room is invited to take the pet's place.
    fn solo(area: RECT, k: f32, can_duel: bool) -> Self {
        let mut b = Badminton::new(area, k);
        if can_duel {
            b.seed = new_seed();
            b.out.push(Out::Invite { kind: GameKind::Badminton, level: 1, seed: b.seed });
        }
        b
    }

    /// Joins member `id`'s match `seed`: they serve first.
    fn joined(area: RECT, k: f32, seed: u64, id: u8) -> Self {
        let mut b = Badminton::new(area, k);
        b.seed = seed;
        b.start_duel(id, false);
        b
    }

    fn start_duel(&mut self, id: u8, serve: bool) {
        self.phys = (self.net_x - self.left) / COURT_HALF;
        self.set_net(120.0 * self.phys);
        self.rival = Some(CourtRival { id, seed: self.seed, racket: None, heard: 0.0, send_t: 0.0, serve });
        self.score = (0, 0);
        self.in_play = false;
        self.serve_t = 2.0;
        if let Some((v, _)) = &mut self.pet_racket {
            v.win.set_visible(false);
            v.key = u64::MAX;
        }
    }

    fn set_net(&mut self, h: f32) {
        self.net_h = h;
        self.net.win.resize((14.0 * self.k) as i32, h as i32);
        self.net.key = u64::MAX;
    }

    /// Back to playing the pet (the other user left mid-match).
    fn end_duel(&mut self) {
        self.rival = None;
        self.seed = 0;
        self.phys = self.k;
        self.set_net(120.0 * self.k);
        self.score = (0, 0);
        self.in_play = false;
        self.serve_t = 1.5;
        self.rival_racket.win.set_visible(false);
        self.rival_racket.key = u64::MAX;
    }

    fn rival_joined(&mut self, id: u8, seed: u64) -> bool {
        if self.rival.is_some() || seed == 0 || seed != self.seed {
            return false;
        }
        self.start_duel(id, true);
        true
    }

    fn rival_quit(&mut self, id: u8, seed: u64) {
        if self.rival.as_ref().is_some_and(|r| r.id == id && r.seed == seed) {
            self.end_duel();
        }
    }

    fn leaving(&self) -> Option<Out> {
        self.rival.as_ref().map(|r| Out::Quit { to: r.id, seed: r.seed })
    }

    /// Screen point of a court point `(u, v)` sent by the other player (their side is u < 0).
    fn from_court(&self, u: f32, v: f32) -> (f32, f32) {
        (self.net_x - u * self.phys, self.floor - v * self.phys)
    }

    fn to_court(&self, p: (f32, f32)) -> (f32, f32) {
        ((p.0 - self.net_x) / self.phys, (self.floor - p.1) / self.phys)
    }

    fn send(&mut self, text: String) {
        if let Some(r) = &self.rival {
            self.out.push(Out::Court { to: r.id, seed: r.seed, text });
        }
    }

    /// The shuttle left our racket: the other screen takes over the flight from here.
    fn send_hit(&mut self) {
        let (u, v) = self.to_court(self.pos);
        let (vx, vy) = (self.vel.0 / self.phys, -self.vel.1 / self.phys);
        self.send(format!("h|{u:.0}|{v:.0}|{vx:.0}|{vy:.0}"));
    }

    /// A point decided on our half: both screens take this score; the winner serves next.
    fn judge(&mut self, winner: Side) {
        self.point(winner);
        let ours = winner == Side::User;
        if let Some(r) = &mut self.rival {
            r.serve = ours;
        }
        let (a, b) = self.score;
        self.send(format!("p|{a}|{b}|{}", ours as u8));
    }

    /// Rally messages from the other player: `r|u|v` racket, `h|u|v|vx|vy` hit, `p|a|b|s` point
    /// (their score, ours, whether they serve next).
    fn court_msg(&mut self, from: u8, seed: u64, f: &[&str]) {
        if !self.rival.as_ref().is_some_and(|r| r.id == from && r.seed == seed) {
            return;
        }
        let n = |i: usize| f.get(i).and_then(|v| v.parse::<f32>().ok());
        let at = match (n(1), n(2)) {
            (Some(u), Some(v)) => self.from_court(u, v),
            _ => return,
        };
        match f.first().copied() {
            Some("r") => {
                if let Some(r) = &mut self.rival {
                    r.racket = Some(at);
                }
            }
            Some("h") => {
                let (Some(vx), Some(vy)) = (n(3), n(4)) else { return };
                self.pos = at;
                self.vel = (-vx * self.phys, -vy * self.phys);
                self.in_play = true;
                self.last_hitter = Side::Pet;
            }
            Some("p") => {
                self.score = (n(2).unwrap_or(0.0) as u32, n(1).unwrap_or(0.0) as u32);
                self.in_play = false;
                self.serve_t = 1.5;
                if let Some(r) = &mut self.rival {
                    r.serve = f.get(3) != Some(&"1");
                }
            }
            _ => {}
        }
        if let Some(r) = &mut self.rival {
            r.heard = 0.0;
        }
    }

    /// Two users: ours is the left half, theirs the right; the pet watches from the back and cheers.
    fn update_duel(&mut self, dt: f32, cursor: (f32, f32), pet: &PetInfo, rng: &mut Rng) -> PetCmd {
        let spot = (self.left + (self.net_x - self.left) * 0.1).max(self.left + pet.half_w + 10.0);
        let cmd = PetCmd { target: Some(spot), face: Some(self.net_x), cheer: true, ..Default::default() };
        let Some(r) = &mut self.rival else { return cmd };
        r.heard += dt;
        if r.heard > RIVAL_TIMEOUT {
            self.end_duel();
            return cmd;
        }
        r.send_t -= dt;
        if r.send_t <= 0.0 {
            r.send_t = RACKET_SEND;
            let (u, v) = self.to_court(cursor);
            self.send(format!("r|{u:.0}|{v:.0}"));
        }
        let serve = self.rival.as_ref().is_some_and(|r| r.serve);
        let p = self.phys;
        if !self.in_play {
            if serve {
                self.serve_t -= dt;
                if self.serve_t <= 0.0 {
                    self.pos = (self.net_x - (self.net_x - self.left) * 0.45, self.floor - 200.0 * p);
                    self.vel = (rng.range(420.0, 560.0) * p, -rng.range(850.0, 1000.0) * p);
                    self.in_play = true;
                    self.last_hitter = Side::User;
                    self.user_cd = 0.4;
                    if let Some(r) = &mut self.rival {
                        r.serve = false;
                    }
                    self.send_hit();
                }
            }
            return cmd;
        }
        let prev = self.pos;
        let (mut q, mut v) = (self.pos, self.vel);
        self.step(&mut q, &mut v, dt);
        (self.pos, self.vel) = (q, v);
        let crossed = (prev.0 - self.net_x).signum() != (self.pos.0 - self.net_x).signum();
        if crossed && self.pos.1 > self.floor - self.net_h {
            self.pos.0 = self.net_x + (prev.0 - self.net_x).signum() * 4.0;
            self.vel.0 = -self.vel.0 * 0.3;
        }
        // Only what happens on our half is judged here; the other screen judges its own.
        let ours = self.pos.0 < self.net_x;
        if self.pos.0 < self.left {
            self.judge(if self.last_hitter == Side::User { Side::Pet } else { Side::User });
            return cmd;
        }
        if self.pos.1 >= self.floor || self.pos.0 > self.right {
            if ours {
                self.judge(Side::Pet);
            } else {
                self.in_play = false;
                self.serve_t = f32::MAX;
            }
            return cmd;
        }
        let rr = 34.0 * self.k;
        let (dx, dy) = (self.pos.0 - cursor.0, self.pos.1 - cursor.1);
        if ours && self.user_cd <= 0.0 && dx * dx + dy * dy < rr * rr {
            let power = (self.cursor_vel.0.max(0.0) / self.k * 0.4).min(500.0);
            let lift = ((-self.cursor_vel.1).max(0.0) / self.k * 0.3).min(350.0);
            self.vel = ((380.0 + power) * p, -(780.0 + lift) * p);
            self.last_hitter = Side::User;
            self.user_cd = 0.4;
            self.send_hit();
        }
        cmd
    }

    fn step(&self, p: &mut (f32, f32), v: &mut (f32, f32), dt: f32) {
        // Shuttlecocks slow down a lot in the air.
        v.1 += 1300.0 * self.k * dt;
        let drag = (1.0 - 0.9 * dt).max(0.0);
        v.0 *= drag;
        v.1 *= (1.0 - 0.35 * dt).max(0.0);
        p.0 += v.0 * dt;
        p.1 += v.1 * dt;
    }

    /// Where the shuttle will be when it comes down to height `y`.
    fn predict_x(&self, y: f32) -> f32 {
        let (mut p, mut v) = (self.pos, self.vel);
        for _ in 0..300 {
            self.step(&mut p, &mut v, 1.0 / 60.0);
            if v.1 > 0.0 && p.1 >= y {
                break;
            }
        }
        p.0
    }

    fn point(&mut self, winner: Side) {
        match winner {
            Side::User => self.score.0 += 1,
            Side::Pet => self.score.1 += 1,
        }
        self.in_play = false;
        self.serve_t = 1.5;
    }

    fn update(&mut self, dt: f32, cursor: (f32, f32), pet: &PetInfo, rng: &mut Rng) -> PetCmd {
        let mut cmd = PetCmd { face: Some(self.net_x), ..Default::default() };
        self.cursor_vel = ((cursor.0 - self.last_cursor.0) / dt.max(0.001), (cursor.1 - self.last_cursor.1) / dt.max(0.001));
        self.last_cursor = cursor;
        self.user_cd -= dt;
        self.pet_cd -= dt;
        self.pet_swing = (self.pet_swing - dt).max(0.0);
        if self.rival.is_some() {
            return self.update_duel(dt, cursor, pet, rng);
        }
        let home = self.net_x + (self.right - self.net_x) * 0.4;
        let head = (pet.x, pet.y - pet.body_h * 0.8);

        if !self.in_play {
            cmd.target = Some(home);
            self.serve_t -= dt;
            if self.serve_t <= 0.0 && (pet.x - home).abs() < 40.0 {
                // The pet serves from above its head.
                self.pos = head;
                self.vel = (-rng.range(420.0, 560.0) * self.k, -rng.range(850.0, 1000.0) * self.k);
                self.in_play = true;
                self.last_hitter = Side::Pet;
                self.pet_cd = 0.6;
                self.pet_swing = SWING_TIME;
                cmd.swing = true;
            }
            return cmd;
        }

        let prev = self.pos;
        let (mut p, mut v) = (self.pos, self.vel);
        self.step(&mut p, &mut v, dt);
        (self.pos, self.vel) = (p, v);

        // Net: crossing it below the tape bounces back (fault for the hitter).
        let crossed = (prev.0 - self.net_x).signum() != (self.pos.0 - self.net_x).signum();
        if crossed && self.pos.1 > self.floor - self.net_h {
            self.pos.0 = self.net_x + (prev.0 - self.net_x).signum() * 4.0;
            self.vel.0 = -self.vel.0 * 0.3;
        }
        if self.pos.0 < self.left || self.pos.0 > self.right {
            let winner = if self.last_hitter == Side::User { Side::Pet } else { Side::User };
            self.point(winner);
            return cmd;
        }
        if self.pos.1 >= self.floor {
            let winner = if self.pos.0 < self.net_x { Side::Pet } else { Side::User };
            self.point(winner);
            return cmd;
        }

        // User racket = cursor.
        let r = 34.0 * self.k;
        let (dx, dy) = (self.pos.0 - cursor.0, self.pos.1 - cursor.1);
        if self.pos.0 < self.net_x && self.user_cd <= 0.0 && dx * dx + dy * dy < r * r {
            let power = (self.cursor_vel.0.max(0.0) * 0.4).min(500.0);
            let lift = ((-self.cursor_vel.1).max(0.0) * 0.3).min(350.0);
            self.vel = ((380.0 + power) * self.k, -(780.0 + lift) * self.k);
            self.last_hitter = Side::User;
            self.user_cd = 0.4;
        }

        // Pet: run to where the shuttle comes down, swing when it is in reach.
        if self.pos.0 > self.net_x && self.vel.0 > -50.0 || self.pos.0 > self.net_x - 40.0 {
            let hit_y = pet.y - pet.body_h * 0.8;
            let x = self.predict_x(hit_y) + pet.half_w * 0.3;
            cmd.target = Some(x.clamp(self.net_x + pet.half_w + 20.0, self.right - pet.half_w));
        } else {
            cmd.target = Some(home);
        }
        let reach = pet.body_h * 0.9 + 30.0 * self.k;
        let (hx, hy) = (self.pos.0 - head.0, self.pos.1 - head.1);
        if self.pos.0 > self.net_x && self.pet_cd <= 0.0 && hx * hx + hy * hy < reach * reach && self.vel.1 > -300.0 {
            self.pet_cd = 0.5;
            self.pet_swing = SWING_TIME;
            cmd.swing = true;
            if !rng.chance(0.18) {
                self.vel = (-rng.range(420.0, 720.0) * self.k, -rng.range(780.0, 1050.0) * self.k);
                self.last_hitter = Side::Pet;
            }
        }
        cmd
    }

    /// Racket held in the pet's front hand: tilted back at rest, swept forward over the head on a swing.
    fn render_pet_racket(&mut self, pet: &PetInfo) {
        let (rw, rh) = rows_size(ICON_RACKET);
        let (view, ps) = self.pet_racket.get_or_insert_with(|| {
            let ps = (pet.body_h * 0.6 / rh as f32).round().max(2.0) as i32;
            let size = rh as i32 * ps * 2 + ps * 2;
            (View::new(size, size, WinKind::Overlay), ps)
        });
        let ps = *ps;
        let f = if pet.facing < 0.0 { -1.0 } else { 1.0 };
        let angle = if self.pet_swing > 0.0 {
            let s = 1.0 - self.pet_swing / SWING_TIME;
            f * (-1.3 + 2.8 * s)
        } else {
            f * -0.35
        };
        let (i, a) = snap(angle, 32);
        let grip = (pet.x + f * pet.half_w * 0.55, pet.y - pet.body_h * 0.45);
        let half = view.win.w / 2;
        let pivot = (rw as f32 / 2.0, rh as f32 - 0.5);
        view.show(i as u64, grip.0 as i32 - half, grip.1 as i32 - half, |buf, w, h| {
            blit_rotated(buf, w, h, ICON_RACKET, ps, pivot, (half as f32, half as f32), a)
        });
    }

    fn raise(&self) {
        if let Some((v, _)) = &self.pet_racket {
            v.win.keep_on_top();
        }
        self.shuttle.win.keep_on_top();
    }

    /// Some(true) when the pet is happy: it won, or (two users) its user won.
    fn result(&self) -> Option<bool> {
        if self.rival.is_some() {
            return if self.score.0 >= 5 {
                Some(true)
            } else if self.score.1 >= 5 {
                Some(false)
            } else {
                None
            };
        }
        if self.score.1 >= 5 {
            Some(true)
        } else if self.score.0 >= 5 {
            Some(false)
        } else {
            None
        }
    }

    fn render(&mut self, cursor: (f32, f32), pet: &PetInfo, show_shuttle: bool) {
        let k = self.k;
        let ps = (3.0 * k).round().max(2.0) as i32;
        let (nw, nh) = (self.net.win.w, self.net.win.h);
        self.net.show(1, (self.net_x as i32) - nw / 2, self.floor as i32 - nh, |buf, w, h| {
            let post = (3.0 * k) as i32;
            let cx = w as i32 / 2;
            fill(buf, w, h, cx - post / 2, 0, post, h as i32, 0xFF9A_A0A6);
            // Net mesh on the upper part.
            let mesh_h = (h as f32 * 0.4) as i32;
            for y in 0..mesh_h {
                for x in 0..w as i32 {
                    if (x + y) % 4 == 0 || (x - y).rem_euclid(4) == 0 {
                        buf[y as usize * w + x as usize] = 0xE0E0_E0E0;
                    }
                }
            }
            fill(buf, w, h, 0, 0, w as i32, (2.0 * k) as i32, 0xFFFF_FFFF);
        });
        let (u, pt) = self.score;
        let bw = self.board.win.w;
        self.board.show((u * 100 + pt) as u64, self.net_x as i32 - bw / 2, (self.floor - self.net_h) as i32 - 9 * ps, |buf, w, h| {
            fill(buf, w, h, 0, 0, w as i32, h as i32, 0xD02B_2233);
            let total = number_width(u, ps) + 3 * ps + number_width(pt, ps);
            let x0 = (w as i32 - total) / 2;
            let x1 = x0 + number(buf, w, h, u, x0, ps, ps, 0xFF5A_A9E6);
            fill(buf, w, h, x1 + ps, 2 * ps, ps, ps, 0xFFFF_FFFF);
            fill(buf, w, h, x1 + ps, 4 * ps, ps, ps, 0xFFFF_FFFF);
            number(buf, w, h, pt, x1 + 3 * ps, ps, ps, 0xFFF4_A259);
        });
        if show_shuttle && self.in_play {
            let (sw, sh) = (self.shuttle.win.w, self.shuttle.win.h);
            let (x, y) = (self.pos.0 as i32 - sw / 2, self.pos.1 as i32 - sh / 2);
            // The cork (bottom of the sprite) leads along the flight direction.
            let dir = self.vel.1.atan2(self.vel.0) - std::f32::consts::FRAC_PI_2;
            let (i, a) = snap(dir, 16);
            let (cw, ch) = rows_size(SHUTTLE);
            let center = (sw as f32 / 2.0, sh as f32 / 2.0);
            self.shuttle.show(i as u64, x, y, |buf, w, h| {
                blit_rotated(buf, w, h, SHUTTLE, ps, (cw as f32 / 2.0, ch as f32 / 2.0), center, a)
            });
            self.shuttle.win.set_visible(true);
        } else {
            self.shuttle.win.set_visible(false);
            self.shuttle.key = u64::MAX;
        }
        if self.rival.is_none() {
            self.render_pet_racket(pet);
        }
        let rw = self.racket.win.w;
        let head_y = 3 * ps * 2 + ps;
        match self.rival.as_ref().and_then(|r| r.racket) {
            Some((x, y)) => {
                self.rival_racket.show(1, x as i32 - rw / 2, y as i32 - head_y, |buf, w, h| blit_rows(buf, w, h, ICON_RACKET, 0, 0, ps * 2));
            }
            None => {
                self.rival_racket.win.set_visible(false);
                self.rival_racket.key = u64::MAX;
            }
        }
        // Racket head center sits on the cursor.
        let head_y = 3 * ps * 2 + ps;
        self.racket.show(1, cursor.0 as i32 - rw / 2, cursor.1 as i32 - head_y, |buf, w, h| {
            blit_rows(buf, w, h, ICON_RACKET, 0, 0, ps * 2)
        });
    }
}

// Console games (block puzzle, plane shooter) on a mini screen next to the pet

const COLS: usize = 10;
const ROWS: usize = 20;

/// Cell offsets of each piece at rotation 0, and the size of its rotation box.
const PIECES: [([(i32, i32); 4], i32); 7] = [
    ([(0, 1), (1, 1), (2, 1), (3, 1)], 4),
    ([(0, 0), (1, 0), (0, 1), (1, 1)], 2),
    ([(1, 0), (0, 1), (1, 1), (2, 1)], 3),
    ([(1, 0), (2, 0), (0, 1), (1, 1)], 3),
    ([(0, 0), (1, 0), (1, 1), (2, 1)], 3),
    ([(0, 0), (0, 1), (1, 1), (2, 1)], 3),
    ([(2, 0), (0, 1), (1, 1), (2, 1)], 3),
];
const PIECE_COLORS: [u32; 7] = [0xFF5A_E0E6, 0xFFFF_D166, 0xFFB7_7BE8, 0xFF7C_E38B, 0xFFFF_4D6D, 0xFF4A_7BD0, 0xFFF4_A259];
const GOAL_LINES: u32 = 10;
const GOAL_KILLS: u32 = 20;

fn cells(kind: usize, rot: i32) -> [(i32, i32); 4] {
    let (base, n) = PIECES[kind];
    let mut out = base;
    for _ in 0..rot.rem_euclid(4) {
        for c in &mut out {
            *c = (n - 1 - c.1, c.0);
        }
    }
    out
}

#[derive(Clone, Copy)]
struct Piece {
    kind: usize,
    rot: i32,
    x: i32,
    y: i32,
}

struct Blocks {
    grid: [[u8; COLS]; ROWS],
    piece: Piece,
    next: usize,
    fall_t: f32,
    lines: u32,
    ai_t: f32,
    plan: Option<(i32, i32)>,
    over: Option<bool>,
    /// 1.. : pieces fall faster and lines are worth more.
    level: u32,
    score: u32,
    /// Lines that win the board; None plays on until it fills up (matches against others).
    goal: Option<u32>,
    /// Seconds between the AI's moves, and how often it drops a piece anywhere.
    ai_step: f32,
    blunder: f32,
}

impl Blocks {
    #[cfg(test)]
    fn new(rng: &mut Rng) -> Self {
        Blocks::at_level(rng, 1, Some(GOAL_LINES))
    }

    fn at_level(rng: &mut Rng, level: u32, goal: Option<u32>) -> Self {
        let mut b = Blocks {
            grid: [[0; COLS]; ROWS],
            piece: Piece { kind: 0, rot: 0, x: 3, y: 0 },
            next: (rng.next_u64() % 7) as usize,
            fall_t: 0.0,
            lines: 0,
            ai_t: 0.0,
            plan: None,
            over: None,
            level,
            score: 0,
            goal,
            ai_step: 0.12,
            blunder: 0.0,
        };
        b.spawn(rng);
        b
    }

    fn fits(&self, p: Piece) -> bool {
        cells(p.kind, p.rot).iter().all(|&(cx, cy)| {
            let (x, y) = (p.x + cx, p.y + cy);
            (0..COLS as i32).contains(&x) && y < ROWS as i32 && (y < 0 || self.grid[y as usize][x as usize] == 0)
        })
    }

    fn spawn(&mut self, rng: &mut Rng) {
        self.piece = Piece { kind: self.next, rot: 0, x: 3, y: 0 };
        self.next = (rng.next_u64() % 7) as usize;
        self.plan = None;
        if !self.fits(self.piece) {
            self.over = Some(false);
        }
    }

    fn lock(&mut self, rng: &mut Rng) {
        let p = self.piece;
        for (cx, cy) in cells(p.kind, p.rot) {
            let (x, y) = (p.x + cx, p.y + cy);
            if y < 0 {
                self.over = Some(false);
                return;
            }
            self.grid[y as usize][x as usize] = p.kind as u8 + 1;
        }
        let before = self.grid.len();
        let kept: Vec<[u8; COLS]> = self.grid.iter().filter(|r| r.iter().any(|&c| c == 0)).copied().collect();
        let cleared = before - kept.len();
        if cleared > 0 {
            let mut g = [[0u8; COLS]; ROWS];
            g[cleared..].copy_from_slice(&kept);
            self.grid = g;
            self.lines += cleared as u32;
            self.score += [0, 100, 300, 500, 800][cleared.min(4)] * self.level;
            if self.goal.is_some_and(|g| self.lines >= g) {
                self.over = Some(true);
                return;
            }
        }
        self.spawn(rng);
    }

    fn try_move(&mut self, dx: i32, dy: i32, drot: i32) -> bool {
        let mut p = self.piece;
        p.x += dx;
        p.y += dy;
        p.rot += drot;
        if self.fits(p) {
            self.piece = p;
            return true;
        }
        if drot != 0 {
            // Simple wall kicks.
            for kick in [-1, 1, -2, 2] {
                let q = Piece { x: p.x + kick, ..p };
                if self.fits(q) {
                    self.piece = q;
                    return true;
                }
            }
        }
        false
    }

    fn hard_drop(&mut self, rng: &mut Rng) {
        while self.try_move(0, 1, 0) {}
        self.lock(rng);
    }

    fn key(&mut self, vk: u16, rng: &mut Rng) {
        match vk {
            0x25 | 0x41 => {
                self.try_move(-1, 0, 0);
            }
            0x27 | 0x44 => {
                self.try_move(1, 0, 0);
            }
            0x26 | 0x57 => {
                self.try_move(0, 0, 1);
            }
            0x28 | 0x53 => {
                if !self.try_move(0, 1, 0) {
                    self.lock(rng);
                }
            }
            0x20 => self.hard_drop(rng),
            _ => {}
        }
    }

    /// Classic placement heuristic: fewer holes, lower and flatter stacks, more lines.
    fn best_plan(&self) -> Option<(i32, i32)> {
        let mut best: Option<(f32, i32, i32)> = None;
        for rot in 0..4 {
            for x in -2..COLS as i32 {
                let mut p = Piece { rot, x, y: 0, ..self.piece };
                if !self.fits(p) {
                    continue;
                }
                while self.fits(Piece { y: p.y + 1, ..p }) {
                    p.y += 1;
                }
                let mut g = self.grid;
                for (cx, cy) in cells(p.kind, p.rot) {
                    let (gx, gy) = (p.x + cx, p.y + cy);
                    if gy >= 0 {
                        g[gy as usize][gx as usize] = 1;
                    }
                }
                let lines = g.iter().filter(|r| r.iter().all(|&c| c != 0)).count() as f32;
                let mut heights = [0i32; COLS];
                let mut holes = 0;
                for (c, h) in heights.iter_mut().enumerate() {
                    let mut seen = false;
                    for (r, row) in g.iter().enumerate() {
                        if row[c] != 0 {
                            if !seen {
                                *h = (ROWS - r) as i32;
                                seen = true;
                            }
                        } else if seen {
                            holes += 1;
                        }
                    }
                }
                let agg: i32 = heights.iter().sum();
                let bump: i32 = heights.windows(2).map(|w| (w[0] - w[1]).abs()).sum();
                let score = -0.51 * agg as f32 + 0.76 * lines - 0.36 * holes as f32 - 0.18 * bump as f32;
                if best.is_none_or(|b| score > b.0) {
                    best = Some((score, rot, x));
                }
            }
        }
        best.map(|(_, r, x)| (r, x))
    }

    fn update(&mut self, dt: f32, ai: bool, rng: &mut Rng) {
        if self.over.is_some() {
            return;
        }
        if ai {
            self.ai_t -= dt;
            if self.ai_t <= 0.0 {
                self.ai_t = self.ai_step;
                if self.plan.is_none() {
                    self.plan = if self.blunder > 0.0 && rng.chance(self.blunder) {
                        Some(((rng.next_u64() % 4) as i32, (rng.next_u64() % COLS as u64) as i32 - 1))
                    } else {
                        self.best_plan()
                    };
                }
                if let Some((rot, x)) = self.plan {
                    if self.piece.rot.rem_euclid(4) != rot {
                        if !self.try_move(0, 0, 1) {
                            self.plan = None;
                        }
                    } else if self.piece.x != x {
                        if !self.try_move((x - self.piece.x).signum(), 0, 0) {
                            self.plan = None;
                        }
                    } else {
                        self.hard_drop(rng);
                        return;
                    }
                }
            }
        } else {
            self.plan = None;
        }
        self.fall_t += dt;
        let interval = (0.7 - (self.level - 1) as f32 * 0.1 - self.lines as f32 * 0.02).max(0.1);
        if self.fall_t >= interval {
            self.fall_t = 0.0;
            if !self.try_move(0, 1, 0) {
                self.lock(rng);
            }
        }
    }

    fn draw(&self, buf: &mut [u32], w: usize, h: usize, sx: i32, sy: i32, cell: i32) {
        let block = |buf: &mut [u32], x: i32, y: i32, c: u32| {
            fill(buf, w, h, sx + x * cell, sy + y * cell, cell, cell, 0xFF10_1820);
            fill(buf, w, h, sx + x * cell + 1, sy + y * cell + 1, cell - 2, cell - 2, c);
        };
        for (y, row) in self.grid.iter().enumerate() {
            for (x, &c) in row.iter().enumerate() {
                if c != 0 {
                    block(buf, x as i32, y as i32, PIECE_COLORS[c as usize - 1]);
                }
            }
        }
        let p = self.piece;
        for (cx, cy) in cells(p.kind, p.rot) {
            if p.y + cy >= 0 {
                block(buf, p.x + cx, p.y + cy, PIECE_COLORS[p.kind]);
            }
        }
    }
}

struct Shot {
    x: f32,
    y: f32,
    vy: f32,
}

struct Enemy {
    x0: f32,
    x: f32,
    y: f32,
    t: f32,
    fire_t: f32,
    hp: u8,
    tough: bool,
}

struct Shooter {
    ship_x: f32,
    lives: u32,
    kills: u32,
    shots: Vec<Shot>,
    enemy_shots: Vec<Shot>,
    enemies: Vec<Enemy>,
    spawn_t: f32,
    fire_t: f32,
    hurt_t: f32,
    left: bool,
    right: bool,
    over: Option<bool>,
    /// 1.. : faster enemies that shoot more, tougher ones from 3 on.
    level: u32,
    score: u32,
    /// Kills that win the board; None plays on until the ship is lost.
    goal: Option<u32>,
    /// The AI's skill 0..1: how early it sees bullets coming and how quickly it lines up.
    skill: f32,
}

impl Shooter {
    #[cfg(test)]
    fn new() -> Self {
        Shooter::at_level(1, Some(GOAL_KILLS))
    }

    fn at_level(level: u32, goal: Option<u32>) -> Self {
        Shooter {
            ship_x: COLS as f32 / 2.0,
            lives: 3,
            kills: 0,
            shots: Vec::new(),
            enemy_shots: Vec::new(),
            enemies: Vec::new(),
            spawn_t: 1.0,
            fire_t: 0.0,
            hurt_t: 0.0,
            left: false,
            right: false,
            over: None,
            level,
            score: 0,
            goal,
            skill: 1.0,
        }
    }

    fn key(&mut self, vk: u16, down: bool) {
        match vk {
            0x25 | 0x41 => self.left = down,
            0x27 | 0x44 => self.right = down,
            _ => {}
        }
    }

    fn update(&mut self, dt: f32, ai: bool, rng: &mut Rng) {
        if self.over.is_some() {
            return;
        }
        let ship_y = ROWS as f32 - 1.5;
        let mut dir = 0.0;
        if ai {
            // Dodge bullets close above, otherwise line up under the lowest enemy.
            let threat = self
                .enemy_shots
                .iter()
                .filter(|s| s.y > ship_y - 5.0 * self.skill && s.y < ship_y && (s.x - self.ship_x).abs() < 1.0)
                .map(|s| s.x)
                .next();
            if let Some(tx) = threat {
                dir = if tx > self.ship_x { -1.0 } else { 1.0 };
            } else if let Some(e) = self.enemies.iter().max_by(|a, b| a.y.total_cmp(&b.y)) {
                let d = e.x - self.ship_x;
                if d.abs() > 0.2 {
                    dir = d.signum();
                }
            }
        } else {
            if self.left {
                dir -= 1.0;
            }
            if self.right {
                dir += 1.0;
            }
        }
        let speed = if ai { 9.0 * self.skill.max(0.3) } else { 9.0 };
        self.ship_x = (self.ship_x + dir * speed * dt).clamp(0.5, COLS as f32 - 0.5);
        let fast = 1.0 + (self.level - 1) as f32 * 0.18;

        self.fire_t -= dt;
        if self.fire_t <= 0.0 {
            self.fire_t = 0.28;
            self.shots.push(Shot { x: self.ship_x, y: ship_y - 0.8, vy: -18.0 });
        }
        self.spawn_t -= dt;
        if self.spawn_t <= 0.0 {
            self.spawn_t = (1.1 - self.kills as f32 * 0.025).max(0.5) / fast;
            let x0 = rng.range(1.0, COLS as f32 - 1.0);
            let hp = if self.level >= 3 && rng.chance(0.1 * self.level as f32) { 2 } else { 1 };
            self.enemies.push(Enemy { x0, x: x0, y: -1.0, t: rng.range(0.0, 6.0), fire_t: rng.range(1.0, 2.5), hp, tough: hp > 1 });
        }
        for e in &mut self.enemies {
            e.t += dt;
            e.y += 2.6 * fast * dt;
            e.x = (e.x0 + (e.t * 1.7).sin() * 1.2).clamp(0.5, COLS as f32 - 0.5);
            e.fire_t -= dt;
            if e.fire_t <= 0.0 && e.y > 0.0 {
                e.fire_t = rng.range(1.6, 3.0) / fast;
                self.enemy_shots.push(Shot { x: e.x, y: e.y + 0.6, vy: 8.0 });
            }
        }
        for s in self.shots.iter_mut().chain(self.enemy_shots.iter_mut()) {
            s.y += s.vy * dt;
        }
        // Player shots vs enemies.
        let (mut kills, mut points) = (0, 0);
        let level = self.level;
        self.shots.retain(|s| {
            if s.y < -1.0 {
                return false;
            }
            if let Some(e) = self.enemies.iter_mut().find(|e| (e.x - s.x).abs() < 0.7 && (e.y - s.y).abs() < 0.7 && e.y < 900.0) {
                e.hp = e.hp.saturating_sub(1);
                if e.hp == 0 {
                    points += if e.tough { 20 } else { 10 } * level;
                    e.y = 999.0;
                    kills += 1;
                }
                return false;
            }
            true
        });
        self.kills += kills;
        self.score += points;
        self.enemies.retain(|e| e.y < ROWS as f32 + 1.0);
        // Hits on the ship: enemy bullets or enemies reaching it.
        self.hurt_t -= dt;
        let ship_x = self.ship_x;
        let mut hit = false;
        self.enemy_shots.retain(|s| {
            if (s.x - ship_x).abs() < 0.6 && (s.y - ship_y).abs() < 0.6 {
                hit = true;
                return false;
            }
            s.y < ROWS as f32 + 1.0
        });
        self.enemies.retain(|e| {
            if (e.x - ship_x).abs() < 0.8 && (e.y - ship_y).abs() < 0.8 {
                hit = true;
                return false;
            }
            true
        });
        if hit && self.hurt_t <= 0.0 {
            self.hurt_t = 1.0;
            self.lives = self.lives.saturating_sub(1);
        }
        if self.lives == 0 {
            self.over = Some(false);
        } else if self.goal.is_some_and(|g| self.kills >= g) {
            self.over = Some(true);
        }
    }

    fn draw(&self, buf: &mut [u32], w: usize, h: usize, sx: i32, sy: i32, cell: i32) {
        let ps = (cell / 5).max(1);
        let sprite = |buf: &mut [u32], rows: &[&str], x: f32, y: f32| {
            let (rw, rh) = rows_size(rows);
            let px = sx + (x * cell as f32) as i32 - rw as i32 * ps / 2;
            let py = sy + (y * cell as f32) as i32 - rh as i32 * ps / 2;
            blit_rows(buf, w, h, rows, px, py, ps);
        };
        // Scrolling stars.
        for i in 0..12 {
            let x = (i * 37 % 100) as f32 / 10.0;
            let y = ((i * 53 % 200) as f32 / 10.0 + self.kills as f32 * 0.3) % ROWS as f32;
            fill(buf, w, h, sx + (x * cell as f32) as i32, sy + (y * cell as f32) as i32, 1, 1, 0xFF6A_7A90);
        }
        for e in &self.enemies {
            sprite(buf, if e.hp > 1 { ENEMY_TOUGH } else { ENEMY }, e.x, e.y);
        }
        for s in &self.shots {
            fill(buf, w, h, sx + (s.x * cell as f32) as i32 - 1, sy + (s.y * cell as f32) as i32, 2, ps * 2, 0xFFFF_D166);
        }
        for s in &self.enemy_shots {
            fill(buf, w, h, sx + (s.x * cell as f32) as i32 - 1, sy + (s.y * cell as f32) as i32, 3, 3, 0xFFFF_4D6D);
        }
        // Blink while invulnerable after a hit.
        if self.hurt_t <= 0.0 || (self.hurt_t * 10.0) as i32 % 2 == 0 {
            sprite(buf, SHIP, self.ship_x, ROWS as f32 - 1.5);
        }
    }
}

enum Body {
    Court(Badminton),
    Arcade(Box<arcade::Arcade>),
    Runner(Box<runner::Runner>),
}

/// A running minigame with all of its windows.
pub struct Session {
    body: Body,
    result: Option<(bool, f32)>,
    banner: Option<View>,
    k: f32,
    /// Closed without a result.
    quit: bool,
}

/// Match id for an invitation: unique enough among the computers of one room.
pub(crate) fn new_seed() -> u64 {
    let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |d| d.as_nanos() as u64);
    (t ^ (std::process::id() as u64) << 32).max(1)
}

/// Where an arcade cabinet `w` px wide stands: beside the pet, inside `area`.
fn beside(pet: &PetInfo, area: RECT, w: f32) -> f32 {
    let side = if pet.facing >= 0.0 { 1.0 } else { -1.0 };
    let reach = pet.half_w + w / 2.0 + 8.0;
    let x = pet.x + side * reach;
    if x - w / 2.0 < area.left as f32 || x + w / 2.0 > area.right as f32 {
        pet.x - side * reach
    } else {
        x
    }
}

impl Session {
    /// `area`: work area of the pet's monitor; `ground_y`: the surface the pet stands on.
    /// `can_duel`: the user is in a room with others to play against.
    pub fn start(kind: GameKind, area: RECT, pet: &PetInfo, ground_y: f32, k: f32, can_duel: bool) -> Self {
        let body = match kind {
            GameKind::Badminton => Body::Court(Badminton::solo(area, k, can_duel)),
            GameKind::Blocks | GameKind::Shooter | GameKind::Runner => {
                let w = (COLS as f32 * 11.0 + 40.0) * k;
                Body::Arcade(Box::new(arcade::Arcade::new(kind, area, beside(pet, area, w * 2.0), ground_y, k, can_duel)))
            }
        };
        Session { body, result: None, banner: None, k, quit: false }
    }

    /// The run-and-jump game, the pet drawn from `look`.
    pub fn runner(area: RECT, k: f32, look: runner::Look) -> Self {
        Session { body: Body::Runner(Box::new(runner::Runner::new(area, k, look))), result: None, banner: None, k, quit: false }
    }

    /// The match `seed` that member `rival` (`name`) invited us to.
    #[allow(clippy::too_many_arguments)]
    pub fn join(kind: GameKind, area: RECT, pet: &PetInfo, ground_y: f32, k: f32, level: u32, seed: u64, rival: u8, name: &str) -> Self {
        if kind == GameKind::Badminton {
            return Session { body: Body::Court(Badminton::joined(area, k, seed, rival)), result: None, banner: None, k, quit: false };
        }
        let w = (COLS as f32 * 22.0 + 54.0) * k;
        let a = arcade::Arcade::joined(kind, area, beside(pet, area, w), ground_y, k, level, seed, rival, name);
        Session { body: Body::Arcade(Box::new(a)), result: None, banner: None, k, quit: false }
    }

    fn arcade(&mut self) -> Option<&mut arcade::Arcade> {
        match &mut self.body {
            Body::Arcade(a) => Some(a),
            _ => None,
        }
    }

    /// Messages for the other player of a match.
    pub fn take_out(&mut self) -> Vec<Out> {
        if let Body::Court(b) = &mut self.body {
            return std::mem::take(&mut b.out);
        }
        self.arcade().map(|a| a.take_out()).unwrap_or_default()
    }

    /// Tells the other player we left, when a match is on.
    pub fn leaving(&mut self) -> Option<Out> {
        if let Body::Court(b) = &self.body {
            return if self.result.is_none() { b.leaving() } else { None };
        }
        self.arcade().and_then(|a| a.leaving())
    }

    pub fn rival_joined(&mut self, id: u8, name: &str, seed: u64) -> bool {
        if let Body::Court(b) = &mut self.body {
            return self.result.is_none() && b.rival_joined(id, seed);
        }
        self.arcade().is_some_and(|a| a.rival_joined(id, name, seed))
    }

    /// A badminton rally message from the other player.
    pub fn court_msg(&mut self, from: u8, seed: u64, f: &[&str]) {
        if let Body::Court(b) = &mut self.body {
            b.court_msg(from, seed, f);
        }
    }


    pub fn rival_score(&mut self, id: u8, seed: u64, score: u32, done: bool) {
        if let Some(a) = self.arcade() {
            a.rival_score(id, seed, score, done);
        }
    }

    pub fn rival_quit(&mut self, id: u8, seed: u64) {
        if let Body::Court(b) = &mut self.body {
            b.rival_quit(id, seed);
        }
        if let Some(a) = self.arcade() {
            a.rival_quit(id, seed);
        }
    }

    pub fn refused(&mut self, seed: u64) {
        if let Some(a) = self.arcade() {
            a.refused(seed);
        }
    }

    /// A click on the game window, at screen point `c`.
    pub fn click(&mut self, c: (f32, f32), rng: &mut Rng) {
        if let Some(a) = self.arcade() {
            a.click(c, rng);
        }
    }

    /// Keeps the court sprites that belong in front of the pet above it.
    pub fn raise(&self) {
        if let Body::Court(b) = &self.body {
            b.raise();
        }
    }

    /// Window that receives the keyboard (console games).
    pub fn key_hwnd(&self) -> Option<usize> {
        match &self.body {
            Body::Arcade(a) => Some(a.hwnd()),
            Body::Runner(r) => Some(r.hwnd()),
            Body::Court(_) => None,
        }
    }

    pub fn key(&mut self, vk: u16, down: bool, rng: &mut Rng) {
        if self.result.is_some() {
            return;
        }
        if let Body::Runner(r) = &mut self.body {
            r.key(vk, down);
            return;
        }
        if let Some(a) = self.arcade() {
            a.key(vk, down, rng);
        }
    }

    /// The match has a result (the end animation may still be showing).
    pub fn finished(&self) -> bool {
        self.result.is_some()
    }

    /// Done showing the result: the app can drop the session.
    pub fn over(&self) -> bool {
        self.quit || self.result.is_some_and(|(_, t)| t >= RESULT_TIME)
    }

    pub fn update(&mut self, dt: f32, cursor: (f32, f32), pet: &PetInfo, rng: &mut Rng) -> PetCmd {
        if let Some((_, t)) = &mut self.result {
            *t += dt;
            return PetCmd::default();
        }
        let (mut cmd, outcome) = match &mut self.body {
            Body::Court(b) => {
                let cmd = b.update(dt, cursor, pet, rng);
                (cmd, b.result())
            }
            Body::Runner(r) => {
                let end = r.update(dt);
                let cmd = PetCmd { hide: true, ..Default::default() };
                let outcome = match end {
                    Some(End::Quit) => {
                        self.quit = true;
                        None
                    }
                    Some(e) => Some(e == End::Win),
                    None => None,
                };
                (cmd, outcome)
            }
            Body::Arcade(a) => {
                let end = a.update(dt);
                // The pet stands right next to the cabinet, facing it.
                let (cx, cw) = a.span();
                let side = if cx > pet.x { -1.0 } else { 1.0 };
                let cmd = PetCmd {
                    target: Some(cx + side * (cw / 2.0 + pet.half_w * 0.6)),
                    playing: true,
                    face: Some(cx),
                    ..Default::default()
                };
                let outcome = match end {
                    Some(End::Quit) => {
                        self.quit = true;
                        None
                    }
                    Some(e) => Some(e == End::Win),
                    None => None,
                };
                (cmd, outcome)
            }
        };
        if let Some(happy) = outcome {
            self.result = Some((happy, 0.0));
            cmd.finish = Some(happy);
            cmd.target = None;
            cmd.playing = false;
        }
        cmd
    }

    pub fn render(&mut self, cursor: (f32, f32), pet: &PetInfo) {
        match &mut self.body {
            Body::Court(b) => b.render(cursor, pet, self.result.is_none()),
            Body::Arcade(a) => a.render(),
            Body::Runner(r) => r.render(),
        }
        if let Some((happy, t)) = self.result {
            let ps = (5.0 * self.k).round() as i32;
            let rows = if happy { TROPHY } else { SAD };
            let (rw, rh) = rows_size(rows);
            let (w, h) = (rw as i32 * ps, rh as i32 * ps);
            let banner = self.banner.get_or_insert_with(|| View::new(w, h, WinKind::Overlay));
            // Floats up above the pet's head and bobs.
            let lift = (t * 2.0).min(1.0) * 30.0 * self.k + (t * 5.0).sin() * 4.0 * self.k;
            let x = pet.x as i32 - w / 2;
            let y = (pet.y - pet.body_h * 1.5 - lift) as i32 - h;
            banner.show(1, x, y, |buf, bw, bh| blit_rows(buf, bw, bh, rows, 0, 0, ps));
        }
    }

    pub fn interval(&self) -> f32 {
        1.0 / 60.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Centroid of the pixels with color `c`, relative to the buffer center.
    fn centroid(buf: &[u32], w: usize, c: u32) -> (f32, f32) {
        let (mut sx, mut sy, mut n) = (0.0, 0.0, 0.0);
        for (i, &p) in buf.iter().enumerate() {
            if p == c {
                sx += (i % w) as f32;
                sy += (i / w) as f32;
                n += 1.0;
            }
        }
        let mid = w as f32 / 2.0;
        (sx / n - mid, sy / n - mid)
    }

    #[test]
    fn shuttle_cork_leads_the_flight() {
        let cork = crate::character::palette(b'R');
        for (vx, vy) in [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0), (1.0, -1.0), (-1.0, 1.0)] {
            let w = 40;
            let mut buf = vec![0u32; w * w];
            let (_, a) = snap(f32::atan2(vy, vx) - std::f32::consts::FRAC_PI_2, 16);
            blit_rotated(&mut buf, w, w, SHUTTLE, 4, (2.5, 2.5), (20.0, 20.0), a);
            let (cx, cy) = centroid(&buf, w, cork);
            assert!(cx * vx + cy * vy > 2.0, "v=({vx},{vy}) cork at ({cx},{cy})");
        }
    }

    #[test]
    fn racket_head_is_above_the_grip_at_rest() {
        let (rw, rh) = rows_size(ICON_RACKET);
        let w = 60;
        let mut buf = vec![0u32; w * w];
        blit_rotated(&mut buf, w, w, ICON_RACKET, 2, (rw as f32 / 2.0, rh as f32 - 0.5), (30.0, 30.0), snap(-0.35, 32).1);
        let (_, cy) = centroid(&buf, w, crate::character::palette(b'W'));
        assert!(cy < -8.0, "head at {cy}");
    }

    #[test]
    fn pieces_rotate_back_to_start() {
        for k in 0..7 {
            let mut a = cells(k, 4);
            let mut b = cells(k, 0);
            a.sort();
            b.sort();
            assert_eq!(a, b);
        }
    }

    #[test]
    fn block_ai_clears_lines_without_topping_out() {
        let mut rng = Rng::seeded(7);
        let mut b = Blocks::new(&mut rng);
        for _ in 0..60 * 60 * 3 {
            b.update(1.0 / 60.0, true, &mut rng);
            if b.over.is_some() {
                break;
            }
        }
        assert_eq!(b.over, Some(true), "lines={}", b.lines);
    }

    #[test]
    fn shooter_ai_finishes() {
        let mut rng = Rng::new();
        let mut s = Shooter::new();
        for _ in 0..60 * 120 {
            s.update(1.0 / 60.0, true, &mut rng);
            if s.over.is_some() {
                break;
            }
        }
        assert!(s.over.is_some(), "kills={} lives={}", s.kills, s.lives);
    }
}

#[cfg(test)]
mod balance {
    use super::*;

    #[test]
    #[ignore]
    fn shooter_win_rate() {
        let mut rng = Rng::new();
        let mut wins = 0;
        for _ in 0..30 {
            let mut s = Shooter::new();
            for _ in 0..60 * 180 {
                s.update(1.0 / 60.0, true, &mut rng);
                if s.over.is_some() {
                    break;
                }
            }
            if s.over == Some(true) {
                wins += 1;
            }
        }
        println!("shooter AI wins {wins}/30");
    }
}

#[cfg(test)]
mod court {
    use super::*;

    /// Plays rallies with a simulated pet that walks to the game's target.
    #[test]
    fn serves_cross_the_net_and_pet_returns() {
        let mut rng = Rng::new();
        let area = RECT { left: 0, top: 0, right: 1920, bottom: 1040 };
        let mut b = Badminton::new(area, 1.25);
        let mut pet = PetInfo { x: 1340.0, y: 1040.0, body_h: 68.0, half_w: 48.0, facing: -1.0 };
        let (mut serves_landed_user_side, mut pet_returns) = (0, 0);
        // A user who never hits: every rally ends on the user's side if the serve is good.
        for _ in 0..20 {
            let before = b.score;
            for _ in 0..60 * 10 {
                let cmd = b.update(1.0 / 60.0, (-500.0, -500.0), &pet, &mut rng);
                if let Some(t) = cmd.target {
                    pet.x += (t - pet.x).clamp(-6.0, 6.0);
                }
                if b.score != before {
                    break;
                }
            }
            if b.score.1 > before.1 {
                serves_landed_user_side += 1;
            }
        }
        // Throw shuttles onto the pet's side and see if it gets them back over the net.
        for i in 0..20 {
            b.in_play = true;
            b.pos = (b.net_x - 200.0, 700.0);
            b.vel = ((450.0 + i as f32 * 15.0) * 1.25, -900.0);
            b.last_hitter = Side::User;
            pet.x = 1340.0;
            let before = b.score;
            let mut crossed_back = false;
            for _ in 0..60 * 6 {
                let cmd = b.update(1.0 / 60.0, (-500.0, -500.0), &pet, &mut rng);
                if let Some(t) = cmd.target {
                    pet.x += (t - pet.x).clamp(-6.0, 6.0);
                }
                if b.in_play && b.last_hitter == Side::Pet && b.pos.0 < b.net_x {
                    crossed_back = true;
                }
                if b.score != before {
                    break;
                }
            }
            if crossed_back {
                pet_returns += 1;
            }
        }
        println!("serves good {serves_landed_user_side}/20, pet returns {pet_returns}/20");
        assert!(serves_landed_user_side >= 15);
        assert!(pet_returns >= 10);
    }
}

#[cfg(test)]
mod duel {
    use super::*;

    /// Delivers what one court sent to the other.
    fn relay(from: &mut Badminton, from_id: u8, to: &mut Badminton) {
        for o in std::mem::take(&mut from.out) {
            if let Out::Court { seed, text, .. } = o {
                let f: Vec<&str> = text.split('|').collect();
                to.court_msg(from_id, seed, &f);
            }
        }
    }

    #[test]
    fn two_screens_share_rallies_and_score() {
        let mut rng = Rng::seeded(3);
        let mut a = Badminton::solo(RECT { left: 0, top: 0, right: 1920, bottom: 1040 }, 1.25, true);
        let seed = match a.out.pop() {
            Some(Out::Invite { seed, .. }) => seed,
            _ => panic!("no invitation"),
        };
        let mut b = Badminton::joined(RECT { left: 0, top: 0, right: 1366, bottom: 728 }, 1.0, seed, 1);
        assert!(a.rival_joined(2, seed));
        let pa = PetInfo { x: 100.0, y: 1040.0, body_h: 68.0, half_w: 48.0, facing: 1.0 };
        let pb = PetInfo { x: 100.0, y: 728.0, body_h: 60.0, half_w: 40.0, facing: 1.0 };
        let mut crossed = false;
        // Nobody swings: A's serve lands on B's half, B judges it and both see 1-0 for A.
        for _ in 0..60 * 8 {
            let cmd = a.update(1.0 / 60.0, (-500.0, -500.0), &pa, &mut rng);
            assert!(cmd.cheer);
            b.update(1.0 / 60.0, (-500.0, -500.0), &pb, &mut rng);
            relay(&mut a, 1, &mut b);
            relay(&mut b, 2, &mut a);
            crossed |= b.in_play && b.pos.0 > b.net_x;
            if a.score != (0, 0) {
                break;
            }
        }
        assert!(crossed, "the shuttle reached B's screen");
        assert_eq!(a.score, (1, 0));
        assert_eq!(b.score, (0, 1));
        assert!(a.rival.as_ref().is_some_and(|r| r.serve), "the point winner serves");
        a.rival_quit(2, seed);
        assert!(a.rival.is_none(), "the pet plays again when the other user leaves");
    }
}
