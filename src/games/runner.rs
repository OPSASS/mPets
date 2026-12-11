use windows_sys::Win32::Foundation::RECT;
use windows_sys::Win32::Graphics::Gdi::HFONT;

use super::arcade::{End, LEVELS};
use crate::rng::Rng;
use crate::win::{self, PetWindow, WinKind};

/// Rows of tiles on screen; the map runs left to right.
const R: usize = 12;
const GRAVITY: f32 = 55.0;
const JUMP: f32 = 21.0;
const RUN: f32 = 8.5;
/// Seconds the pet can still jump after running off an edge.
const COYOTE: f32 = 0.1;
const LIVES: u32 = 3;
const SHOW_LEVEL: f32 = 1.6;
const DONE_TIME: f32 = 2.5;
/// Seconds the key help stays up at the start.
const HELP_TIME: f32 = 7.0;

const EMPTY: u8 = 0;
const GROUND: u8 = 1;
const BRICK: u8 = 2;
const SPIKE: u8 = 3;

/// Pet pictures the game draws, facing right: standing, four running steps, in the air.
pub struct Look {
    pub frames: Vec<(usize, usize, Vec<u32>)>,
}

struct Slime {
    x: f32,
    y: f32,
    vx: f32,
    /// Seconds since it was stomped flat (None while alive).
    flat: Option<f32>,
}

struct Coin {
    x: f32,
    y: f32,
    taken: bool,
}

/// One level: tile columns (top row first), coins, slimes, the flag at the end.
struct Map {
    cols: Vec<[u8; R]>,
    coins: Vec<Coin>,
    slimes: Vec<Slime>,
    flag: f32,
    mid: f32,
}

impl Map {
    fn tile(&self, x: i32, y: i32) -> u8 {
        if x < 0 || y < 0 || y >= R as i32 {
            return EMPTY;
        }
        self.cols.get(x as usize).map_or(GROUND, |c| c[y as usize])
    }

    fn solid(&self, x: i32, y: i32) -> bool {
        x < 0 || matches!(self.tile(x, y), GROUND | BRICK)
    }

    /// Top of the ground in column `x` (a row index), if it has any.
    fn top(&self, x: usize) -> Option<usize> {
        self.cols.get(x).and_then(|c| c.iter().position(|&t| t == GROUND))
    }

    /// A level of its own for `level`: longer, with wider gaps, more slimes and spikes later on.
    fn make(level: u32) -> Map {
        let mut rng = Rng::seeded(level as u64 * 7919 + 13);
        let len = 110 + 30 * level as usize;
        let mut cols: Vec<[u8; R]> = Vec::with_capacity(len);
        let (mut coins, mut slimes) = (Vec::new(), Vec::new());
        let ground = |h: usize| {
            let mut c = [EMPTY; R];
            for t in c.iter_mut().skip(R - h) {
                *t = GROUND;
            }
            c
        };
        let mut h = 2usize;
        for _ in 0..8 {
            cols.push(ground(h));
        }
        while cols.len() < len - 14 {
            let r = rng.f32();
            let x = cols.len();
            if r < 0.22 + 0.03 * level as f32 {
                let w = 2 + (rng.next_u64() % (1 + level as u64 / 2).min(3)) as usize;
                for i in 0..w {
                    cols.push([EMPTY; R]);
                    if i == w / 2 {
                        coins.push(Coin { x: x as f32 + i as f32 + 0.5, y: (R - h) as f32 - 3.0, taken: false });
                    }
                }
            } else if r < 0.4 {
                h = if rng.chance(0.5) { (h + 1).min(5) } else { (h - 1).max(2) };
            }
            let run = 4 + (rng.next_u64() % 8) as usize;
            let x = cols.len();
            let surface = (R - h) as f32;
            for _ in 0..run {
                cols.push(ground(h));
            }
            // Platforms keep two columns clear at each end, so a step up next to them has
            // headroom for the jump.
            let platform = rng.chance(0.35) && run >= 7;
            if platform {
                let pl = (3 + (rng.next_u64() % 3) as usize).min(run - 4);
                let row = R - h - 3;
                let px = x + 2 + (run - 4 - pl) / 2;
                for c in cols.iter_mut().skip(px).take(pl) {
                    c[row] = BRICK;
                }
                for i in 0..pl {
                    coins.push(Coin { x: (px + i) as f32 + 0.5, y: row as f32 - 0.6, taken: false });
                }
            } else if rng.chance(0.3) {
                for i in 0..3.min(run) {
                    coins.push(Coin { x: (x + 1 + i) as f32 + 0.5, y: surface - 1.2, taken: false });
                }
            }
            let enemy = run >= 5 && rng.chance(0.25 + 0.08 * level as f32);
            if enemy {
                slimes.push(Slime { x: x as f32 + run as f32 * 0.7, y: surface, vx: -2.0, flat: None });
            }
            // Spikes stand well inside long stretches, away from where a jump onto them lands.
            if level >= 2 && run >= 9 && !enemy && !platform && rng.chance(0.12 + 0.04 * level as f32) {
                cols[x + run - 5][R - h - 1] = SPIKE;
            }
        }
        h = 2;
        for _ in 0..14 {
            cols.push(ground(h));
        }
        let flag = (cols.len() - 6) as f32 + 0.5;
        Map { mid: (cols.len() / 2) as f32, cols, coins, slimes, flag }
    }
}

enum Phase {
    /// Seconds the level's name stays up.
    Start(f32),
    Play,
    Done(f32, String),
}

/// A run-and-jump game on a strip along the bottom of the screen: the map scrolls left and
/// right as the user runs the pet over gaps, slimes and spikes to the flag.
pub struct Runner {
    win: PetWindow,
    k: f32,
    tile: i32,
    area: RECT,
    look: Look,
    fonts: [HFONT; 3],
    level: u32,
    map: Map,
    /// Feet center, in tiles.
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    on_ground: bool,
    air_t: f32,
    face: f32,
    run_t: f32,
    hurt_t: f32,
    lives: u32,
    score: u32,
    checkpoint: f32,
    cam: f32,
    left: bool,
    right: bool,
    jump: bool,
    jump_held: bool,
    phase: Phase,
    t: f32,
    end: Option<End>,
    reported: bool,
}

impl Runner {
    pub fn new(area: RECT, k: f32, look: Look) -> Runner {
        let tile = (24.0 * k).round().max(8.0) as i32;
        let mut win = PetWindow::create(WinKind::Menu);
        win.resize(area.right - area.left, tile * R as i32);
        let fonts = [win::font((14.0 * k) as i32, true), win::font((11.0 * k) as i32, false), win::font((30.0 * k) as i32, true)];
        let mut r = Runner {
            win,
            k,
            tile,
            area,
            look,
            fonts,
            level: 1,
            map: Map::make(1),
            x: 3.0,
            y: 0.0,
            vx: 0.0,
            vy: 0.0,
            on_ground: false,
            air_t: 0.0,
            face: 1.0,
            run_t: 0.0,
            hurt_t: 0.0,
            lives: LIVES,
            score: 0,
            checkpoint: 3.0,
            cam: 0.0,
            left: false,
            right: false,
            jump: false,
            jump_held: false,
            phase: Phase::Start(SHOW_LEVEL),
            t: 0.0,
            end: None,
            reported: false,
        };
        r.respawn();
        r.render();
        r.win.activate();
        r
    }

    pub fn hwnd(&self) -> usize {
        self.win.hwnd as usize
    }

    fn respawn(&mut self) {
        let col = self.checkpoint as usize;
        let top = self.map.top(col).unwrap_or(R - 2);
        self.x = col as f32 + 0.5;
        self.y = top as f32;
        self.vx = 0.0;
        self.vy = 0.0;
        self.hurt_t = 1.5;
    }

    fn next_level(&mut self) {
        self.level += 1;
        self.map = Map::make(self.level);
        self.checkpoint = 3.0;
        self.respawn();
        self.hurt_t = 0.0;
        self.cam = 0.0;
        self.phase = Phase::Start(SHOW_LEVEL);
    }

    pub fn key(&mut self, vk: u16, down: bool) {
        match vk {
            0x25 | 0x41 => self.left = down,
            0x27 | 0x44 => self.right = down,
            0x20 | 0x26 | 0x57 => {
                if down && !self.jump_held {
                    self.jump = true;
                }
                self.jump_held = down;
            }
            _ => {}
        }
    }

    fn lose_life(&mut self) {
        self.lives = self.lives.saturating_sub(1);
        if self.lives == 0 {
            self.end = Some(End::Lose);
            self.phase = Phase::Done(0.0, format!("Hết mạng ở bàn {}", self.level));
        } else {
            self.respawn();
        }
    }

    /// Moves a box `w` wide and `h` tall with feet at (x, y) by (dx, dy), stopping at solid tiles.
    /// Returns (blocked sideways, landed, bumped head).
    fn slide(map: &Map, x: &mut f32, y: &mut f32, dx: f32, dy: f32, w: f32, h: f32) -> (bool, bool, bool) {
        let hw = w / 2.0;
        let mut side = false;
        *x += dx;
        let rows = ((*y - h).floor() as i32)..=((*y - 0.001).floor() as i32);
        if dx > 0.0 {
            let c = (*x + hw).floor() as i32;
            if rows.clone().any(|r| map.solid(c, r)) {
                *x = c as f32 - hw - 0.001;
                side = true;
            }
        } else if dx < 0.0 {
            let c = (*x - hw).floor() as i32;
            if rows.clone().any(|r| map.solid(c, r)) {
                *x = (c + 1) as f32 + hw + 0.001;
                side = true;
            }
        }
        let (mut land, mut head) = (false, false);
        *y += dy;
        let cols = ((*x - hw).floor() as i32)..=((*x + hw - 0.001).floor() as i32);
        if dy > 0.0 {
            let r = (*y - 0.001).floor() as i32;
            if cols.clone().any(|c| map.solid(c, r)) {
                *y = r as f32;
                land = true;
            }
        } else if dy < 0.0 {
            let r = (*y - h).floor() as i32;
            if cols.clone().any(|c| map.solid(c, r)) {
                *y = (r + 1) as f32 + h;
                head = true;
            }
        }
        (side, land, head)
    }

    /// Runs the game; returns how it ended, once, when the result is up.
    pub fn update(&mut self, dt: f32) -> Option<End> {
        self.t += dt;
        match &mut self.phase {
            Phase::Start(t) => {
                *t -= dt;
                if *t <= 0.0 {
                    self.phase = Phase::Play;
                }
                self.follow(1.0);
                return None;
            }
            Phase::Done(t, _) => {
                *t += dt;
                if *t >= DONE_TIME && !self.reported {
                    self.reported = true;
                    return self.end;
                }
                return None;
            }
            Phase::Play => {}
        }
        // Small steps so fast falls never pass through a tile.
        let steps = (dt / 0.008).ceil().max(1.0) as i32;
        for _ in 0..steps {
            self.step(dt / steps as f32);
            if !matches!(self.phase, Phase::Play) {
                break;
            }
        }
        self.follow((dt * 8.0).min(1.0));
        None
    }

    fn step(&mut self, dt: f32) {
        let dir = self.right as i32 as f32 - self.left as i32 as f32;
        if dir != 0.0 {
            self.face = dir;
        }
        let want = dir * RUN;
        let accel = if self.on_ground { 60.0 } else { 30.0 };
        self.vx += (want - self.vx).clamp(-accel * dt, accel * dt);
        self.air_t = if self.on_ground { 0.0 } else { self.air_t + dt };
        if self.jump && self.air_t <= COYOTE {
            self.vy = -JUMP;
            self.air_t = COYOTE + 1.0;
            self.on_ground = false;
        }
        self.jump = false;
        // Letting go of jump early makes a short hop.
        let g = if self.vy < 0.0 && !self.jump_held { GRAVITY * 2.2 } else { GRAVITY };
        self.vy = (self.vy + g * dt).min(30.0);
        let (side, land, head) = Self::slide(&self.map, &mut self.x, &mut self.y, self.vx * dt, self.vy * dt, 0.7, 1.5);
        if side {
            self.vx = 0.0;
        }
        if head {
            self.vy = 0.0;
        }
        self.on_ground = land;
        if land {
            self.vy = 0.0;
        }
        if self.on_ground && self.vx.abs() > 0.5 {
            self.run_t += dt * self.vx.abs() / 3.0;
        }
        let len = self.map.cols.len() as f32;
        self.x = self.x.clamp(0.4, len - 0.4);
        self.hurt_t -= dt;
        if self.x > self.map.mid && self.checkpoint < self.map.mid {
            self.checkpoint = self.map.mid;
        }
        // Coins.
        for c in self.map.coins.iter_mut().filter(|c| !c.taken) {
            if (c.x - self.x).abs() < 0.7 && c.y > self.y - 1.7 && c.y < self.y + 0.3 {
                c.taken = true;
                self.score += 10;
            }
        }
        // Slimes walk back and forth along their ground; a stomp from above flattens them.
        let mut hurt = false;
        let mut bounce = false;
        let mut points = 0;
        let mut slimes = std::mem::take(&mut self.map.slimes);
        let map = &self.map;
        for s in &mut slimes {
            if let Some(f) = &mut s.flat {
                *f += dt;
                continue;
            }
            let ahead = (s.x + s.vx.signum() * 0.5).floor() as i32;
            let feet = s.y.floor() as i32;
            if map.solid(ahead, feet - 1) || !map.solid(ahead, feet) {
                s.vx = -s.vx;
            }
            s.x += s.vx * dt;
            let (dx, dy) = (self.x - s.x, self.y - s.y);
            if dx.abs() < 0.8 && dy > -1.4 && dy < 0.9 {
                if self.vy > 0.0 && dy < -0.3 {
                    s.flat = Some(0.0);
                    bounce = true;
                    points += 50;
                } else if self.hurt_t <= 0.0 {
                    hurt = true;
                }
            }
        }
        slimes.retain(|s| s.flat.is_none_or(|f| f < 0.6));
        self.map.slimes = slimes;
        self.score += points;
        if bounce {
            self.vy = -JUMP * 0.6;
        }
        let spiked = [self.x - 0.3, self.x + 0.3].iter().any(|&px| self.map.tile(px.floor() as i32, (self.y - 0.3).floor() as i32) == SPIKE);
        if (hurt || spiked) && self.hurt_t <= 0.0 {
            self.lose_life();
            return;
        }
        if self.y > R as f32 + 2.0 {
            self.lose_life();
            return;
        }
        if self.x >= self.map.flag {
            self.score += 100 * self.level + self.lives * 20;
            if self.level >= LEVELS {
                self.end = Some(End::Win);
                self.phase = Phase::Done(0.0, format!("Về đích cả {LEVELS} bàn!"));
            } else {
                self.next_level();
            }
        }
    }

    /// Scrolls the map so the pet stays a little left of the middle.
    fn follow(&mut self, f: f32) {
        let view = self.win.w as f32 / self.tile as f32;
        let len = self.map.cols.len() as f32;
        let want = (self.x - view * 0.4).clamp(0.0, (len - view).max(0.0));
        self.cam += (want - self.cam) * f;
    }

    pub fn render(&mut self) {
        let (w, h) = (self.win.w as usize, self.win.h as usize);
        let t = self.tile;
        let k = self.k;
        let cam_px = (self.cam * t as f32).round() as i32;
        let first = (self.cam.floor() as i32 - 1).max(0);
        let last = first + w as i32 / t + 3;
        let clock = self.t;
        let buf = self.win.buffer();
        buf.fill(0);
        let rect = |buf: &mut [u32], x: i32, y: i32, rw: i32, rh: i32, c: u32| {
            for yy in y.max(0)..(y + rh).min(h as i32) {
                for xx in x.max(0)..(x + rw).min(w as i32) {
                    buf[yy as usize * w + xx as usize] = c;
                }
            }
        };
        let px = (t / 8).max(1);
        for cx in first..last {
            for row in 0..R as i32 {
                let tile = self.map.tile(cx, row);
                let (sx, sy) = (cx * t - cam_px, row * t);
                match tile {
                    GROUND => {
                        let top = self.map.tile(cx, row - 1) == EMPTY || row == 0;
                        rect(buf, sx, sy, t, t, 0xFF8B_5A2B);
                        rect(buf, sx + px * 2, sy + t / 2, px, px, 0xFF6E_4520);
                        rect(buf, sx + t - px * 3, sy + t - px * 3, px, px, 0xFF6E_4520);
                        if top {
                            rect(buf, sx, sy, t, t / 3, 0xFF7C_E38B);
                            rect(buf, sx, sy + t / 3, t, px, 0xFF3F_9E52);
                            rect(buf, sx + px * 3, sy + t / 3, px, px, 0xFF3F_9E52);
                        }
                    }
                    BRICK => {
                        rect(buf, sx, sy, t, t, 0xFF8A_3F1F);
                        rect(buf, sx + px / 2, sy + px / 2, t - px, t / 2 - px, 0xFFD9_803A);
                        rect(buf, sx + px / 2, sy + t / 2 + px / 2, t / 2 - px, t / 2 - px, 0xFFD9_803A);
                        rect(buf, sx + t / 2 + px / 2, sy + t / 2 + px / 2, t / 2 - px, t / 2 - px, 0xFFD9_803A);
                    }
                    SPIKE => {
                        for i in 0..t {
                            let half = (t - i) / 4;
                            for s in [t / 4, t * 3 / 4] {
                                rect(buf, sx + s - half, sy + i, half * 2 + 1, 1, if i < t / 3 { 0xFFE6_ECFF } else { 0xFF9A_A0A6 });
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
        // Flags: the halfway one and the goal.
        for (fx, goal) in [(self.map.mid, false), (self.map.flag, true)] {
            let col = fx.floor() as usize;
            let top = self.map.top(col).unwrap_or(R - 2) as i32;
            let (sx, base) = ((fx * t as f32) as i32 - cam_px, top * t);
            let pole = if goal { t * 4 } else { t * 2 };
            rect(buf, sx - px / 2, base - pole, px.max(2), pole, 0xFFCD_D2D8);
            let lit = !goal && self.checkpoint >= self.map.mid;
            let c = if goal { 0xFFFF_4D6D } else if lit { 0xFF7C_E38B } else { 0xFF9A_A0A6 };
            let wave = ((clock * 6.0).sin() * px as f32) as i32;
            rect(buf, sx + px, base - pole, t, t * 2 / 3 + wave, c);
            if goal {
                rect(buf, sx + px + t / 3, base - pole + t / 5, t / 4, t / 4, 0xFFFF_F3E3);
            }
        }
        for c in self.map.coins.iter().filter(|c| !c.taken) {
            let bob = ((clock * 4.0 + c.x).sin() * t as f32 * 0.08) as i32;
            let (cx, cy) = ((c.x * t as f32) as i32 - cam_px, (c.y * t as f32) as i32 + bob);
            let r = t / 3;
            for yy in -r..=r {
                for xx in -r..=r {
                    if xx * xx + yy * yy <= r * r {
                        let col = if xx * xx + yy * yy > (r - px) * (r - px) { 0xFFD9_803A } else if xx < -r / 3 && yy < -r / 3 { 0xFFFF_F3E3 } else { 0xFFFF_B703 };
                        rect(buf, cx + xx, cy + yy, 1, 1, col);
                    }
                }
            }
        }
        for s in &self.map.slimes {
            let (sx, base) = ((s.x * t as f32) as i32 - cam_px, (s.y * t as f32) as i32);
            let squash = if s.flat.is_some() { 0.3 } else { 0.8 + (clock * 8.0 + s.x).sin().abs() * 0.1 };
            let (sw, sh) = ((t as f32 * 0.9) as i32, (t as f32 * squash) as i32);
            rect(buf, sx - sw / 2 + px, base - sh, sw - 2 * px, sh, 0xFF2E_B8A6);
            rect(buf, sx - sw / 2, base - sh + px, sw, sh - px, 0xFF2E_B8A6);
            rect(buf, sx - sw / 2, base - px, sw, px, 0xFF1F_7F73);
            if s.flat.is_none() {
                let look = if s.vx < 0.0 { -px } else { px };
                for e in [-sw / 5, sw / 5] {
                    rect(buf, sx + e - px / 2, base - sh + sh / 3, px * 2, px * 2, 0xFFFF_FFFF);
                    rect(buf, sx + e + look / 2, base - sh + sh / 3 + px / 2, px, px, 0xFF2B_2233);
                }
            }
        }
        // The pet.
        let blink = self.hurt_t > 0.0 && (clock * 12.0) as i32 % 2 == 0;
        let frame = if !self.on_ground {
            5
        } else if self.vx.abs() > 0.5 {
            1 + (self.run_t * 4.0) as usize % 4
        } else {
            0
        };
        if let Some((fw, fh, fpx)) = self.look.frames.get(frame).or(self.look.frames.first()) {
            if !blink {
                let (fw, fh) = (*fw as i32, *fh as i32);
                let ox = (self.x * t as f32) as i32 - cam_px - fw / 2;
                let oy = (self.y * t as f32) as i32 - fh;
                for yy in 0..fh {
                    for xx in 0..fw {
                        let sx = if self.face < 0.0 { fw - 1 - xx } else { xx };
                        let c = fpx[(yy * fw + sx) as usize];
                        let (bx, by) = (ox + xx, oy + yy);
                        if c >> 24 == 0 || bx < 0 || by < 0 || bx >= w as i32 || by >= h as i32 {
                            continue;
                        }
                        let d = &mut buf[by as usize * w + bx as usize];
                        let a = c >> 24;
                        let mix = |sh: u32| ((((c >> sh) & 0xFF) + ((*d >> sh) & 0xFF) * (255 - a) / 255).min(255)) << sh;
                        *d = mix(24) | mix(16) | mix(8) | mix(0);
                    }
                }
            }
        }
        // Score panel, key help, the level's name and the result.
        let pad = (8.0 * k) as i32;
        let mut texts: Vec<(usize, String, RECT, u32)> = Vec::new();
        let panel = RECT { left: pad, top: pad, right: pad + (250.0 * k) as i32, bottom: pad + (26.0 * k) as i32 };
        rect(buf, panel.left, panel.top, panel.right - panel.left, panel.bottom - panel.top, 0xE01A_1030);
        let hearts = "♥".repeat(self.lives as usize);
        texts.push((0, format!("Bàn {}   {} điểm   {hearts}", self.level, self.score), RECT { left: panel.left + pad, top: panel.top + (4.0 * k) as i32, ..panel }, 0xFFFFFF));
        if self.t < HELP_TIME {
            let help = RECT { left: pad, top: panel.bottom + pad / 2, right: pad + (330.0 * k) as i32, bottom: panel.bottom + pad / 2 + (20.0 * k) as i32 };
            rect(buf, help.left, help.top, help.right - help.left, help.bottom - help.top, 0xC01A_1030);
            texts.push((1, "Trái, phải: chạy. Space hoặc lên: nhảy. Esc: thoát.".into(), RECT { left: help.left + pad, top: help.top + (3.0 * k) as i32, ..help }, 0xE6ECFF));
        }
        let big = match &self.phase {
            Phase::Start(_) => Some(format!("Bàn {}", self.level)),
            Phase::Done(_, text) => Some(text.clone()),
            Phase::Play => None,
        };
        if let Some(text) = big {
            let (bw, bh) = ((360.0 * k) as i32, (54.0 * k) as i32);
            let b = RECT { left: w as i32 / 2 - bw / 2, top: h as i32 / 3 - bh / 2, right: w as i32 / 2 + bw / 2, bottom: h as i32 / 3 + bh / 2 };
            rect(buf, b.left, b.top, bw, bh, 0xE01A_1030);
            texts.push((2, text, RECT { top: b.top + (8.0 * k) as i32, ..b }, 0xFFD166));
        }
        let dc = self.win.dc();
        for (f, text, r, color) in &texts {
            let r = if *f == 2 {
                let (tw, _) = win::measure_text(dc, self.fonts[2], text, 4000);
                let cx = (r.left + r.right) / 2;
                RECT { left: cx - tw / 2, right: cx + tw / 2 + 2, ..*r }
            } else {
                *r
            };
            win::draw_text(dc, self.fonts[*f], text, r, *color);
        }
        // GDI leaves the alpha of its text at 0: the panels behind it are made opaque again.
        let buf = self.win.buffer();
        for (_, _, r, _) in &texts {
            for yy in r.top.max(0)..r.bottom.min(h as i32) {
                for xx in r.left.max(0)..r.right.min(w as i32) {
                    let p = &mut buf[yy as usize * w + xx as usize];
                    if *p & 0x00FF_FFFF != 0 || *p >> 24 != 0 {
                        *p |= 0xFF00_0000;
                    }
                }
            }
        }
        let (x, y) = (self.area.left, self.area.bottom - h as i32);
        self.win.present(x, y);
    }
}

impl Drop for Runner {
    fn drop(&mut self) {
        for f in self.fonts {
            win::delete_font(f);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_gap_is_short_enough_to_jump_and_the_flag_stands_on_ground() {
        for level in 1..=LEVELS {
            let m = Map::make(level);
            let mut gap = 0;
            for c in &m.cols {
                if c.iter().all(|&t| t == EMPTY) {
                    gap += 1;
                    assert!(gap <= 4, "level {level}: a gap of {gap}");
                } else {
                    gap = 0;
                }
            }
            assert!(m.top(m.flag as usize).is_some(), "level {level}");
            assert!(m.top(3).is_some() && m.top(m.mid as usize).is_some(), "level {level}: start and halfway on ground");
        }
    }

    /// A simple player: runs right and jumps at gaps, walls and spikes ahead; it may slip once.
    fn autoplay(level: u32) -> (bool, u32) {
        let mut map = Map::make(level);
        map.slimes.clear();
        let mut r = Runner::test_new(map);
        r.level = level;
        for _ in 0..60 * 120 {
            let ahead = (r.x + 1.2).floor() as i32;
            let feet = r.y.floor() as i32;
            let danger = !r.map.solid(ahead, feet) || r.map.solid(ahead, feet - 1) || r.map.tile(ahead, feet - 1) == SPIKE || r.map.tile(ahead + 1, feet - 1) == SPIKE;
            // In the air it holds back over a spike, as a player would steer.
            let below = (r.x + 0.6).floor() as i32;
            let spike_below = (0..R as i32).any(|row| r.map.tile(below, row) == SPIKE);
            r.key(0x27, r.on_ground || !spike_below);
            // Holds jump through the air (a full jump), lets go on landing.
            if r.on_ground {
                r.key(0x20, false);
                if danger {
                    r.key(0x20, true);
                }
            }
            let dt = 1.0 / 60.0;
            for _ in 0..2 {
                r.step(dt / 2.0);
            }
            if r.level != level || r.lives < LIVES - 1 {
                break;
            }
        }
        (r.level != level || matches!(r.phase, Phase::Done(..)) && r.lives >= LIVES - 1, r.lives)
    }

    impl Runner {
        fn test_new(map: Map) -> Runner {
            Runner {
                win: PetWindow::create(WinKind::Menu),
                k: 1.0,
                tile: 24,
                area: RECT { left: 0, top: 0, right: 1920, bottom: 1040 },
                look: Look { frames: Vec::new() },
                fonts: [win::font(14, true), win::font(11, false), win::font(30, true)],
                level: 1,
                x: 3.5,
                y: map.top(3).unwrap() as f32,
                map,
                vx: 0.0,
                vy: 0.0,
                on_ground: true,
                air_t: 0.0,
                face: 1.0,
                run_t: 0.0,
                hurt_t: 0.0,
                lives: LIVES,
                score: 0,
                checkpoint: 3.0,
                cam: 0.0,
                left: false,
                right: false,
                jump: false,
                jump_held: false,
                phase: Phase::Play,
                t: 0.0,
                end: None,
                reported: false,
            }
        }
    }

    #[test]
    fn a_simple_player_can_reach_the_flag_on_every_level() {
        for level in 1..=LEVELS {
            let (done, lives) = autoplay(level);
            assert!(done, "level {level}: stuck (lives {lives})");
        }
    }

    /// A picture mid-level: `MPETS_PREVIEW=dir cargo test runner_preview -- --ignored`
    #[test]
    #[ignore]
    fn runner_preview() {
        let dir = std::env::var("MPETS_PREVIEW").expect("MPETS_PREVIEW");
        let mut r = Runner::test_new(Map::make(3));
        r.level = 3;
        r.win.resize(1280, r.tile * R as i32);
        r.look.frames = vec![(30, 40, vec![0xFFF4_A259; 30 * 40]); 6];
        for _ in 0..60 * 4 {
            r.key(0x27, true);
            r.step(1.0 / 60.0);
            r.t += 1.0 / 60.0;
            r.follow(1.0);
        }
        r.render();
        let (w, h) = (r.win.w as u32, r.win.h as u32);
        let buf = r.win.buffer().to_vec();
        let mut img = image::RgbaImage::from_pixel(w, h, image::Rgba([90, 120, 160, 255]));
        for (i, c) in buf.iter().enumerate() {
            let a = (c >> 24) as f32 / 255.0;
            let bg = img.get_pixel(i as u32 % w, i as u32 / w).0;
            let mix = |s: u32, b: u8| (((c >> s) & 0xFF) as f32 + b as f32 * (1.0 - a)) as u8;
            img.put_pixel(i as u32 % w, i as u32 / w, image::Rgba([mix(16, bg[0]), mix(8, bg[1]), mix(0, bg[2]), 255]));
        }
        img.save(format!("{dir}/runner.png")).unwrap();
    }
}
