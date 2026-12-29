use super::birds::{Goods, Pose, KINDS};
use super::{Doing, Farm, BASE};
use crate::cells::{dim, mix, noise, Cells, HEART, ZED, ZZZ};

const WOOD: u32 = 0xC0_8A55;
const WOOD_DARK: u32 = 0x6E_4A2A;
const LINE: u32 = 0x2B_2233;
const NIGHT: u32 = 0x1A_2448;

/// A fence seen from its end: posts from `back` to `front` (their feet) joined by two rails.
fn side_fence(c: &mut Cells, back: (i32, i32), front: (i32, i32)) {
    const POSTS: i32 = 3;
    let at = |i: i32| (back.0 + (front.0 - back.0) * i / (POSTS - 1), back.1 + (front.1 - back.1) * i / (POSTS - 1));
    let height = |i: i32| 9 + 3 * i / (POSTS - 1);
    for rail in [0.35f32, 0.75] {
        let (y0, y1) = (back.1 - (height(0) as f32 * rail) as i32, front.1 - (height(POSTS - 1) as f32 * rail) as i32);
        for y in y0..=y1 {
            let x = back.0 + 1 + (front.0 - back.0) * (y - y0) / (y1 - y0).max(1);
            c.fill(x, y, 2, 1, WOOD, 1.0);
            c.set(x - 1, y, WOOD_DARK);
            c.set(x + 2, y, WOOD_DARK);
        }
    }
    for i in 0..POSTS {
        let (x, foot) = at(i);
        let top = foot - height(i);
        c.fill(x, top, 3, foot - top, WOOD_DARK, 1.0);
        c.fill(x + 1, top + 1, 1, foot - top - 2, WOOD, 1.0);
        c.set(x + 1, top - 1, WOOD_DARK);
    }
}

/// The coop between columns `cl` and `cr`, on ground row `g`: plank walls, a red roof, a door at
/// column `dx` and a little window.
fn coop(c: &mut Cells, (cl, cr): (i32, i32), g: i32, dx: i32, night: bool) {
    let (top, base) = (g - 20, g + 4);
    for y in top..base {
        for x in cl..cr {
            let plank = (x - cl) % 4 == 0;
            c.set(x, y, if plank { dim(0xC0_763A, 0.8) } else { 0xC0_763A });
        }
    }
    for y in top..base {
        c.set(cl, y, LINE);
        c.set(cr - 1, y, LINE);
    }
    let mid = (cl + cr) / 2;
    for i in 0..12 {
        let y = top - 1 - i;
        let half = (cr - cl) / 2 + 2 - i * 17 / 12;
        if half < 0 {
            break;
        }
        c.fill(mid - half, y, half * 2, 1, if i % 3 == 0 { 0x8A_2430 } else { 0xB8_323F }, 1.0);
        c.set(mid - half - 1, y, LINE);
        c.set(mid + half, y, LINE);
    }
    c.fill(cl - 2, top - 1, cr - cl + 4, 1, LINE, 1.0);
    c.fill(dx - 4, g - 6, 8, 10, LINE, 1.0);
    if night {
        for y in g - 5..g + 4 {
            for x in dx - 3..dx + 3 {
                c.set(x, y, if (x - dx) % 3 == 0 { dim(WOOD, 0.75) } else { WOOD });
            }
        }
        c.set(dx + 1, g, LINE);
    } else {
        c.fill(dx - 3, g - 5, 6, 9, 0x3A_2418, 1.0);
        c.fill(dx - 3, g + 2, 6, 2, 0xE8_C25A, 1.0);
    }
    c.fill(dx - 4, g + 4, 8, 1, WOOD_DARK, 1.0);
    let win = (cl + 4, top + 4);
    c.fill(win.0, win.1, 5, 5, LINE, 1.0);
    c.fill(win.0 + 1, win.1 + 1, 3, 3, if night { 0x2A_3050 } else { 0x9A_D8FF }, 1.0);
}

/// The barn: red planks trimmed in white, a bent roof with a hay loft, and a wide double door.
fn barn(c: &mut Cells, (cl, cr): (i32, i32), g: i32, dx: i32, night: bool) {
    const RED: u32 = 0xB4_3A34;
    const TRIM: u32 = 0xF2_E8DA;
    let (top, base) = (g - 17, g + 4);
    let mid = (cl + cr) / 2;
    // Half width of the gable at `i` rows above the walls: steep at first, then flat to the ridge.
    let half = |i: i32| (cr - cl) / 2 + 2 - if i < 7 { i } else { 7 + (i - 7) * 5 / 2 };
    for i in (0..16).take_while(|&i| half(i) > 0) {
        let (y, w) = (top - 1 - i, half(i));
        for x in mid - w..mid + w {
            let rim = x < mid - w + 3 || x >= mid + w - 3;
            c.set(x, y, if rim { 0x5A_5662 } else if (x - cl) % 4 == 0 { dim(RED, 0.8) } else { RED });
        }
        c.set(mid - w - 1, y, LINE);
        c.set(mid + w, y, LINE);
    }
    for y in top..base {
        for x in cl..cr {
            let plank = (x - cl) % 4 == 0;
            c.set(x, y, if plank { dim(RED, 0.8) } else { RED });
        }
        c.set(cl, y, LINE);
        c.set(cr - 1, y, LINE);
    }
    c.fill(cl + 1, top, cr - cl - 2, 1, TRIM, 1.0);
    // The hay loft.
    c.fill(mid - 4, top - 8, 8, 7, TRIM, 1.0);
    c.fill(mid - 3, top - 7, 6, 5, if night { 0x2A_3050 } else { 0x3A_2418 }, 1.0);
    if !night {
        c.fill(mid - 3, top - 4, 6, 2, 0xE8_C25A, 1.0);
    }
    let (l, t, w, h) = (dx - 9, g - 11, 18, 15);
    c.fill(l - 1, t - 1, w + 2, h + 1, TRIM, 1.0);
    if night {
        c.fill(l, t, w, h, dim(RED, 0.9), 1.0);
        // A white cross on each wing of the shut door.
        for wing in [l, l + w / 2] {
            for y in 0..h {
                let x = y * (w / 2 - 1) / (h - 1);
                c.set(wing + x, t + y, TRIM);
                c.set(wing + w / 2 - 1 - x, t + y, TRIM);
            }
        }
        c.fill(dx, t, 1, h, LINE, 1.0);
    } else {
        c.fill(l, t, w, h, 0x3A_2418, 1.0);
        c.fill(l, t + h - 3, w, 3, 0xE8_C25A, 1.0);
        for x in (l..l + w).step_by(3) {
            c.set(x, t + h - 4, 0xD8_A83E);
        }
    }
}

/// Little stars coming and going around (`x`, `y`), `r` cells to either side.
pub(super) fn twinkle(c: &mut Cells, x: f32, y: f32, r: f32, t: f32) {
    for i in 0..3 {
        let turn = t * 0.9 + i as f32 / 3.0;
        let (n, age) = (turn.floor() as i32, turn.fract());
        let (px, py) = ((x + (noise(n, i * 7 + 1) * 2.0 - 1.0) * r) as i32, (y + (noise(n, i * 7 + 2) * 2.0 - 1.0) * r * 0.6) as i32);
        let col = [0xFFF0_A0, 0xFFC0_E8, 0xB8E8_FF][i as usize];
        if (0.1..0.7).contains(&age) {
            c.set(px, py, 0xFF_FFFF);
            if (0.25..0.55).contains(&age) {
                for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                    c.set(px + dx, py + dy, col);
                }
            }
        }
    }
}

impl super::Bird {
    /// Its pose and its height off the ground while it dances at beat and strength `dance`,
    /// `pose` being what it does otherwise. None when it does not dance.
    pub(super) fn dance_move(&self, dance: Option<(f32, f32)>, pose: Pose) -> Option<(Pose, f32)> {
        let (d, k) = dance.filter(|_| !self.dead && self.doing != Doing::Flap)?;
        // Bobs on every beat and, to a lively song, nods down on the off half.
        let up = (d.fract() * std::f32::consts::PI).sin() * 1.5 * k;
        let nods = k >= 0.7 && (d * 2.0).floor() as i32 % 2 == 1;
        Some((if self.doing == Doing::Walk { pose } else if nods { Pose::Peck } else { Pose::Stand }, up))
    }
}

impl Farm {
    /// What the animals gave: the things before the trough (`front`), or all the others.
    fn draw_goods(&self, c: &mut Cells, front: bool) {
        let line = if self.herd { self.trough().2 as f32 } else { f32::MAX };
        for e in self.eggs.iter().filter(|e| (e.y > line) == front) {
            let k = &KINDS[e.kind];
            let (shell, ew) = k.egg;
            let (x, y) = (e.x.round() as i32 - ew / 2, e.y.round() as i32);
            if k.goods == Goods::Milk {
                // A pail with milk in it.
                c.fill(x - 1, y - ew, ew + 2, ew + 1, LINE, 1.0);
                c.fill(x, y - ew + 1, ew, ew - 1, shell, 1.0);
                c.fill(x, y - ew, ew, 1, 0xFFFFFF, 1.0);
                continue;
            }
            let eh = if k.goods == Goods::Egg { ew + 1 } else { ew };
            for j in 0..eh {
                let inset = if j == 0 { 1 } else { 0 };
                for i in inset..ew - inset {
                    let col = if i == 0 && j == 1 { 0xFFFFFF } else if k.id == "quail" && noise(x + i, j) > 0.6 { 0x6A_5040 } else { shell };
                    c.set(x + i, y - eh + 1 + j, col);
                }
            }
            if e.fertile && e.age > super::HATCH_TIME * 0.8 {
                c.set(x + ew / 2, y - eh / 2, LINE);
            }
        }
    }

    /// The wooden trough standing on row `y` from `l` to `r`, heaped with the hay left in it.
    fn draw_trough(&self, c: &mut Cells, (l, r, y): (i32, i32, i32)) {
        let full = self.grain.len() as f32 / super::TROUGH as f32;
        for x in l + 2..r - 2 {
            // Heaped in the middle, thinner toward the ends.
            let mid = 1.0 - ((x - (l + r) / 2) as f32 / ((r - l) as f32 / 2.0)).abs().powi(2);
            let heap = (full * 4.0 * mid + noise(x, 5) * full * 1.6).ceil() as i32;
            for i in 0..heap {
                let n = noise(x, i + 20);
                c.set(x, y - 6 - i, if n < 0.3 { 0xB8_9A3A } else if n > 0.75 { 0xF2_DC78 } else { 0xDC_BC52 });
            }
        }
        c.fill(l, y - 6, r - l, 5, LINE, 1.0);
        c.fill(l + 1, y - 5, r - l - 2, 3, WOOD, 1.0);
        c.fill(l + 1, y - 5, r - l - 2, 1, 0xD8_A468, 1.0);
        c.fill(l + 1, y - 3, r - l - 2, 1, dim(WOOD, 0.82), 1.0);
        for x in [l + 3, r - 6] {
            c.fill(x, y - 2, 3, 3, WOOD_DARK, 1.0);
        }
        for x in (l + 9..r - 6).step_by(10) {
            c.fill(x, y - 5, 1, 3, WOOD_DARK, 1.0);
        }
    }

    /// Fence, coop or barn, ground and pond or mud.
    fn backdrop(&self, w: i32, h: i32, night: bool) -> Cells {
        let mut c = Cells::new(w, h);
        let g = self.ground_top();
        let (cl, cr, door) = self.coop();
        // Fence along the back of the yard.
        for x in (cr + 2..w - 2).step_by(9) {
            c.fill(x, g - 10, 3, 12, WOOD_DARK, 1.0);
            c.fill(x + 1, g - 10, 1, 12, WOOD, 1.0);
            c.set(x + 1, g - 11, WOOD_DARK);
        }
        for y in [g - 8, g - 4] {
            c.fill(cr, y, w - 2 - cr, 2, WOOD_DARK, 1.0);
            c.fill(cr, y, w - 2 - cr, 1, WOOD, 1.0);
        }
        // Ground: grass with tufts and darker specks, a worn patch before the coop door.
        for y in g..h - BASE {
            for x in 0..w {
                let n = noise(x, y + 7);
                let mut col = if n < 0.18 { 0x6A_B44E } else if n > 0.9 { 0x9A_D870 } else { 0x7C_C85A };
                if (x as f32 - door).abs() < 7.0 - (y - g) as f32 * 0.4 {
                    col = mix(col, 0xC8_A26A, 0.7);
                }
                if y >= h - BASE - 2 {
                    col = dim(col, 0.85);
                }
                c.set(x, y, col);
            }
        }
        for x in 0..w {
            if noise(x, 3) > 0.55 {
                c.set(x, g - 1, 0x7C_C85A);
            }
            if noise(x, 4) > 0.8 {
                c.set(x, g - 2, 0x6A_B44E);
            }
        }
        // The gate near the right end of the fence: shut with two rails and a cross brace, or
        // swung open, leaving a gap.
        let (gl, gr) = self.gate_span();
        for y in g - 11..g - 2 {
            for x in gl + 2..gr {
                c.px[(y * w + x) as usize] = 0;
            }
        }
        for x in [gl, gr - 1] {
            c.fill(x, g - 12, 2, 14, WOOD_DARK, 1.0);
            c.set(x, g - 13, WOOD_DARK);
        }
        if self.door_open {
            c.fill(gl + 2, g - 10, 3, 11, WOOD, 1.0);
            c.fill(gl + 2, g - 10, 1, 11, WOOD_DARK, 1.0);
            c.fill(gl + 2, g - 10, 3, 1, WOOD_DARK, 1.0);
        } else {
            for y in [g - 9, g - 3] {
                c.fill(gl + 2, y, gr - gl - 3, 2, WOOD, 1.0);
                c.fill(gl + 2, y + 1, gr - gl - 3, 1, WOOD_DARK, 1.0);
            }
            for i in 0..gr - gl - 3 {
                c.set(gl + 2 + i, g - 2 - i * 6 / (gr - gl - 3), WOOD_DARK);
            }
        }
        c.fill(0, h - BASE, w, BASE, 0x4A_3424, 1.0);
        c.fill(0, h - BASE, w, 1, 0x6E_4E30, 1.0);
        // The pond, with a rim of stones; the livestock has a mud hole.
        let (px, py, rx, ry) = self.pond();
        for y in (py - ry - 2.0) as i32..=(py + ry + 2.0) as i32 {
            for x in (px - rx - 2.0) as i32..=(px + rx + 2.0) as i32 {
                let d = ((x as f32 + 0.5 - px) / rx).powi(2) + ((y as f32 + 0.5 - py) / ry).powi(2);
                if d < 1.0 {
                    let deep = d < 0.45;
                    let col = match (self.herd, deep) {
                        (true, true) => 0x6A_4A32,
                        (true, false) => 0x82_5E40,
                        (false, true) => 0x4A_9AD8,
                        (false, false) => 0x6A_BCEC,
                    };
                    c.set(x, y, col);
                } else if d < 1.35 {
                    c.set(x, y, if self.herd { 0x9A_7450 } else if noise(x, y) > 0.5 { 0x9A_A0A6 } else { 0xB8_BCC0 });
                }
            }
        }
        for i in 0..5 {
            c.set((px - rx * 0.5) as i32 + i, (py - ry * 0.45) as i32, if self.herd { 0xA8_8260 } else { 0xD8_F2FF });
        }
        if self.herd {
            barn(&mut c, (cl, cr), g, door as i32, night);
        } else {
            coop(&mut c, (cl, cr), g, door as i32, night);
        }
        // Side fences closing the yard at both ends, running from the back to the front.
        let front = h - BASE;
        for (back_x, front_x) in [(10, 1), (w - 12, w - 4)] {
            side_fence(&mut c, (back_x, g + 2), (front_x, front));
        }
        c
    }

    pub(super) fn draw(&mut self) {
        let (w, h) = (self.cells.w, self.cells.h);
        let key = (w, self.night, self.door_open);
        if key != self.back_key {
            self.back_key = key;
            self.back = self.backdrop(w, h, self.night);
        }
        let mut c = std::mem::replace(&mut self.cells, Cells::new(0, 0));
        // Geometry is read from the size of the cells, so it is worked out on a blank stand-in.
        self.cells = Cells { w: c.w, h: c.h, px: Vec::new() };
        c.px.copy_from_slice(&self.back.px);
        for &(x, y) in &self.poop {
            let (x, y) = (x as i32, y as i32);
            c.set(x, y, 0x5A_4A2A);
            c.set(x + 1, y, 0x7A_6A3A);
            c.set(x, y - 1, 0xF0_F0E8);
        }
        for &(x, y) in self.grain.iter().filter(|_| !self.herd) {
            let (x, y) = (x as i32, y as i32);
            c.set(x, y, if noise(x, y) > 0.5 { 0xF2_C94C } else { 0xE0_A23D });
        }
        self.draw_goods(&mut c, false);
        let dance = self.dancing().map(|d| (d, self.dance_strength()));
        let mut order: Vec<usize> = (0..self.birds.len()).filter(|&i| self.birds[i].doing != Doing::Sleep && self.birds[i].out.is_none()).collect();
        order.sort_by(|&a, &b| self.birds[a].y.total_cmp(&self.birds[b].y));
        let trough = self.herd.then(|| self.trough());
        let mut trough_left = trough;
        for i in order {
            let b = &self.birds[i];
            // Those behind the trough are hidden by it, those before it are not.
            if let Some(t) = trough_left.filter(|t| b.y >= t.2 as f32 - 1.0) {
                self.draw_trough(&mut c, t);
                trough_left = None;
            }
            let s = &b.sprite;
            let swim = self.in_pond(b.x, b.y) && !b.dead;
            let mut pose = match b.doing {
                Doing::Flap => Pose::flap(self.t * 16.0 + i as f32),
                Doing::Walk => Pose::walk(b.phase),
                Doing::Peck if b.phase.sin() > 0.3 => Pose::Peck,
                _ => Pose::Stand,
            };
            let mut lift = b.z;
            if let Some((p, up)) = b.dance_move(dance, pose) {
                pose = if swim && p == Pose::Peck { Pose::Stand } else { p };
                lift += up;
            }
            let tint = if b.dead { (0x8A_8F98, 0.55) } else { (0, 0.0) };
            if swim {
                let wl = s.waterline();
                let feet = b.y - 1.0 - wl as f32 + (s.h - 1) as f32 - lift.min(1.0);
                let pose = if b.doing == Doing::Flap { pose } else { Pose::Stand };
                s.draw(&mut c, b.x, feet, b.face, pose, wl + 1, false, tint);
                let half = (s.w as f32 * 0.35) as i32;
                for dx in -half..=half {
                    c.blend(b.x as i32 + dx, b.y as i32, if self.herd { 0x9A_7450 } else { 0xD8_F2FF }, 0.8);
                }
            } else {
                s.draw(&mut c, b.x, b.y - lift, b.face, pose, s.h, b.dead, tint);
            }
        }
        if let Some(t) = trough_left {
            self.draw_trough(&mut c, t);
        }
        self.draw_goods(&mut c, true);
        for b in self.birds.iter().filter(|b| b.info().rare() && b.out.is_none() && b.doing != Doing::Sleep && !b.dead) {
            twinkle(&mut c, b.x, b.y - b.z - b.sprite.h as f32 * 0.6, b.sprite.w as f32 * 0.5, self.t);
        }
        if self.night && self.birds.iter().any(|b| b.doing == Doing::Sleep) {
            let (_, right, _) = self.coop();
            let bob = ((self.t * 1.5).sin() * 1.5) as i32;
            c.rows(ZZZ, right - 2, self.ground_top() - 30 + bob, false);
        }
        for b in self.birds.iter().filter(|b| b.love > 0.0 && b.out.is_none() && b.doing != Doing::Sleep) {
            c.rows(HEART, b.x as i32 - 2, (b.y - b.z) as i32 - b.sprite.h - 6, false);
        }
        for b in self.birds.iter().filter(|b| b.groggy > 0.0 && b.out.is_none() && b.doing != Doing::Sleep) {
            let up = ((self.t * 0.5).fract() * 5.0) as i32;
            c.rows(ZED, (b.x + b.face * 4.0) as i32, b.y as i32 - b.sprite.h - 5 - up, false);
        }
        if self.night {
            for p in c.px.iter_mut().filter(|p| **p >> 24 == 0xFF) {
                *p = 0xFF00_0000 | mix(*p & 0xFF_FFFF, NIGHT, 0.4);
            }
        }
        self.cells = c;
    }
}
