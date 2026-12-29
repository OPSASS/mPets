use super::{scene, Gear, Tank, CHANGE_TIME, GLASS_TOP, PATCH};
use crate::cells::{dim, mix, noise, Cells, ZED};

const CASTLE: &[&str] = &[
    "......R.........",
    "......RR........",
    "......K.........",
    ".....KGK........",
    "....KGGGK.......",
    "....KGGGK..K.K.K",
    "....KGKGK..KGKGK",
    "K.K.KGKGK..KGGGK",
    "KGKGKGGGKKKKGKGK",
    "KGGGGGGGGGGGGKGK",
    "KGKGGGGGGGGGGGGK",
    "KGKGGGKKKGGGGGGK",
    "KGGGGKKKKKGGGKGK",
    "KGGGGKKKKKGGGGGK",
    "KGGGGKKKKKGGGGGK",
];
const CHEST: &[&str] = &["", "..KKKKKKKK..", ".KbbYbbYbbK.", "KbbbYbbYbbbK", "KKKKKKKKKKKK", "KbbbbYYbbbbK", "KbbbbYYbbbbK", "KbbbbbbbbbbK", "KKKKKKKKKKKK"];
const CHEST_OPEN: &[&str] = &[".KKKKKKKKKK.", "KbbbYbbYbbbK", "KKKKKKKKKKKK", "KYHYYnYYHYYK", "KKKKKKKKKKKK", "KbbbbYYbbbbK", "KbbbbYYbbbbK", "KbbbbbbbbbbK", "KKKKKKKKKKKK"];
const DIVER: &[&str] = &[
    "..KKKK..", ".KyyyyK.", "KyuuuuyK", "KyuHuuyK", "KyuuuuyK", ".KyyyyK.", "KKbbbbKK", "KbbYYbbK", "KbbbbbbK", ".KbbbbK.", ".KbKKbK.", "KKKK.KKK",
];
const CORAL: &[&str] = &[
    "..M......M.", ".MM..M..MM.", ".M...MM.M..", ".MM.MM.MM.R", "..MMM..M.RR", "...MM.MM.R.", "....MMM.RR.", "....MMMRR..", "....MM.R...", "...MMMMRR..",
];
const CLAM: &[&str] = &["", "", "", "..KKKKK..", ".KpvpvpK.", "KvpvpvpvK", "KKKKKKKKK", "KvpvpvpvK", ".KKKKKKK."];
const CLAM_OPEN: &[&str] = &["..KKKKK..", ".KpvpvpK.", "KvpvpvpvK", "KKPPPPPKK", "KPPPHPPPK", "KPPHHHPPK", "KKKKKKKKK", "KvpvpvpvK", ".KKKKKKK."];
const SNAIL: &[&str] = &[".KKK..", "KeyeKK", "KyeyKw", "KKKKww"];
const NET: &[&str] = &[
    "..................bb",
    ".................bb.",
    "................bb..",
    "...............bb...",
    "..............bb....",
    "....KKKKKKKK.bb.....",
    "..KK........KKb.....",
    ".K.k.k.k.k.k..K.....",
    "K.k.k.k.k.k.k.kK....",
    "K..k.k.k.k.k.k.K....",
    "K.k.k.k.k.k.k.kK....",
    ".K.k.k.k.k.k.kK.....",
    ".K..k.k.k.k.k.K.....",
    "..K.k.k.k.k.kK......",
    "...K.k.k.k.kK.......",
    "....KK.k.kKK........",
    "......KKKK..........",
];
const SPONGE: &[&str] = &["KKKKKKKKKK", "KllllllllK", "KYYYnYYYYK", "KYnYYYYnYK", "KYYYYnYYYK", "KKKKKKKKKK"];

/// Art of the net (or the sponge) and the cell of it that sits on the cursor.
pub fn tool_art(net: bool) -> (&'static [&'static str], (i32, i32)) {
    if net { (NET, (7, 10)) } else { (SPONGE, (5, 3)) }
}

/// Art of a thing standing in the tank, as its picture in the shop.
pub fn gear_art(g: Gear) -> Option<&'static [&'static str]> {
    Some(match g {
        Gear::Snail => SNAIL,
        Gear::Clam => CLAM_OPEN,
        Gear::Coral => CORAL,
        Gear::Castle => CASTLE,
        Gear::Chest => CHEST_OPEN,
        Gear::Diver => DIVER,
        _ => return None,
    })
}

impl Tank {
    /// What stands still in the tank: water, the landscape and the sand.
    fn backdrop(&self, w: i32, h: i32, top: i32, sand: i32, grime: f32, lit: f32) -> Cells {
        let mut c = Cells::new(w, h);
        // Clean water is nearly clear glass, dirt makes it murky; a faint sheen over the empty part of the glass.
        c.fill(2, GLASS_TOP, w - 4, h - 2 - GLASS_TOP, 0xE8F6FF, 0.12);
        let body = (0.26 + grime * 0.64 + (1.0 - lit) * 0.5).min(0.9);
        for y in top..h - 2 {
            let d = (y - top) as f32 / (h - top) as f32;
            let blue = mix(0xEFFBFF, 0xC4EAF7, d);
            let row = dim(mix(blue, 0x6E7434, grime * 0.8), lit);
            for x in 2..w - 2 {
                c.blend(x, y, row, body);
            }
        }
        if let Some(i) = self.scene {
            // Seen through the water, so a little of its color.
            let mut land = Cells::new(w, h);
            scene::draw(&mut land, i, sand + 1);
            for y in GLASS_TOP + 1..h - 2 {
                for x in 2..w - 2 {
                    let p = land.get(x, y);
                    if p >> 24 != 0 {
                        let hazy = if y > top { mix(p, 0xC4EAF7, 0.08) } else { p };
                        c.set(x, y, dim(mix(hazy, 0x6E7434, grime * 0.55), lit));
                    }
                }
            }
        }
        for y in sand..h - 2 {
            for x in 2..w - 2 {
                let bump = (noise(x / 5, 1) * 2.0) as i32;
                if y < sand + bump {
                    continue;
                }
                let n = noise(x, y);
                let col = if n > 0.92 {
                    0xB98F5A
                } else if n < 0.1 {
                    0xFFF0C8
                } else if y > sand + 4 {
                    0xD9B57A
                } else {
                    0xEBCB92
                };
                c.set(x, y, dim(mix(col, 0x6E7434, grime * 0.35), lit));
            }
        }
        c
    }

    /// Draws the whole tank into its cells.
    pub(super) fn draw(&mut self) {
        let mut c = std::mem::replace(&mut self.cells, Cells::new(0, 0));
        // Geometry is read from the size of the cells, so it is worked out on a blank stand-in.
        self.cells = Cells { w: c.w, h: c.h, px: Vec::new() };
        let (w, h, t) = (c.w, c.h, self.t);
        let (top, sand) = (self.surface() as i32, self.sand_top() as i32);
        let grime = (self.dirt / 100.0).powf(1.3);
        let lit = if self.light { 1.0 } else { 0.42 };
        let key = (w, top, (grime * 40.0) as i32, self.light, self.scene);
        if key != self.back_key {
            self.back_key = key;
            self.back = self.backdrop(w, h, top, sand, grime, lit);
        }
        c.px.copy_from_slice(&self.back.px);
        if self.light {
            // Slanting light rays, drifting slowly.
            for r in 0..4 {
                let x0 = w as f32 * (0.12 + 0.24 * r as f32) + (t * 0.25 + r as f32 * 1.7).sin() * 4.0;
                for y in top..sand {
                    let d = (y - top) as f32;
                    let a = (0.14 - d * 0.002) * (1.0 - grime);
                    for k in 0..4 {
                        let x = (x0 + d * 0.35) as i32 + k;
                        if x > 2 && x < w - 3 {
                            c.blend(x, y, 0xFFFFFF, a);
                        }
                    }
                }
            }
        }

        let foot = sand + 3;
        let plants: &[(f32, i32)] = if self.has(Gear::Plants) { &[(0.05, 26), (0.09, 18), (0.13, 30), (0.45, 16), (0.49, 24), (0.9, 28), (0.94, 20)] } else { &[(0.06, 20), (0.1, 14), (0.93, 18)] };
        for (i, &(fx, tall)) in plants.iter().enumerate() {
            let tall = (tall * h / 80).min(sand - top - 4);
            for j in 0..tall.max(0) {
                let sway = ((t * 0.9 + j as f32 * 0.22 + i as f32).sin() * j as f32 * 0.08).round() as i32;
                let x = (w as f32 * fx) as i32 + sway;
                let green = if (j / 2 + i as i32) % 2 == 0 { 0x3F9E52 } else { 0x57BE63 };
                let col = dim(mix(green, 0x6E7434, grime * 0.5), lit);
                c.set(x, foot - j, col);
                if j % 3 != 0 && j < tall - 2 {
                    c.set(x + if (j / 3) % 2 == 0 { 1 } else { -1 }, foot - j, col);
                }
            }
        }
        let at = |fx: f32| (w as f32 * fx) as i32;
        let stand = |rows: &[&str]| foot + 1 - rows.len() as i32;
        if self.has(Gear::Castle) {
            c.rows(CASTLE, at(0.22), stand(CASTLE), false);
        }
        if self.has(Gear::Coral) {
            c.rows(CORAL, at(0.7), stand(CORAL), false);
        }
        if self.has(Gear::Chest) {
            // The lid lifts now and then.
            let rows = if (t * 0.12).fract() > 0.7 { CHEST_OPEN } else { CHEST };
            c.rows(rows, at(0.42), stand(rows), false);
        }
        if self.has(Gear::Diver) {
            let y = stand(DIVER) - 3 + ((t * 0.7).sin() * 2.0) as i32;
            c.rows(DIVER, at(0.84), y, true);
        }
        if self.has(Gear::Clam) {
            let (x, y) = self.clam_at();
            c.rows(if self.pearl_ready() { CLAM_OPEN } else { CLAM }, x, y, false);
        }
        if self.has(Gear::Filter) {
            c.fill(4, GLASS_TOP - 2, 7, 10, 0x2B2233, 1.0);
            c.fill(5, GLASS_TOP - 1, 5, 8, 0x5A6A80, 1.0);
            c.fill(6, GLASS_TOP + 8, 2, 16, 0x3A4658, 1.0);
        }

        for p in &self.food {
            let (x, y) = (p.x as i32, p.y as i32);
            c.set(x, y, if noise(x, 5) > 0.5 { 0xC0562A } else { 0xE0A23D });
        }
        // Dirt hangs between the viewer and the fish.
        let veil = (dim(0x6E7434, lit), grime * 0.45 + (1.0 - lit) * 0.35);
        let dance = self.dancing().map(|d| (d, self.dance_strength()));
        for (i, f) in self.fish.iter().enumerate().filter(|(_, f)| f.out.is_none()) {
            let faint = if f.dead {
                (0x8A8F98, 0.55)
            } else if f.old() && veil.1 < 0.3 {
                (0x9AA0A6, 0.3)
            } else {
                veil
            };
            let mut wag = f.info().wag * (0.5 + f.vx.abs() * 0.08).min(1.3);
            let (mut phase, mut y) = (f.phase, f.y);
            if let Some((d, k)) = dance.filter(|_| !f.dead) {
                // Wriggles from head to tail once every two beats and bobs up on each beat.
                phase = d * std::f32::consts::PI + i as f32 * 0.4;
                wag = f.info().wag * (1.0 + 1.4 * k) + 0.6 * k;
                y -= (d.fract() * std::f32::consts::PI).sin() * 2.0 * k;
            }
            f.sprite.draw(&mut c, f.x, y, f.turn, phase, wag, f.dead, faint);
        }
        if !self.light {
            // A Z rises from each fish that was woken, and from one of those asleep.
            let mut one = true;
            for (i, f) in self.fish.iter().enumerate().filter(|(_, f)| f.out.is_none() && !f.dead) {
                if f.groggy > 0.0 || std::mem::take(&mut one) {
                    let p = (t * 0.35 + i as f32 * 0.37).fract();
                    let y = f.y - f.sprite.h as f32 / 2.0 - 4.0 - p * 7.0;
                    c.rows(ZED, (f.x + f.face * 3.0 + (p * 6.0).sin()) as i32, y as i32, false);
                }
            }
        }
        for &(x, y, wob) in &self.bubbles {
            let x = (x + (y * 0.4 + wob).sin() * 1.2) as i32;
            c.blend(x, y as i32, 0xFFFFFF, 0.75);
            if wob > 3.0 {
                c.blend(x + 1, y as i32, 0xDFF6FF, 0.5);
                c.blend(x, y as i32 + 1, 0xDFF6FF, 0.5);
            }
        }
        // Specks of dirt drifting about.
        for i in 0..(grime * 90.0) as i32 {
            let x = 3 + ((noise(i, 11) * w as f32 + t * (noise(i, 12) - 0.5) * 2.0) as i32).rem_euclid(w - 6);
            let y = top + 2 + ((noise(i, 13) * h as f32 + t * 0.6 * noise(i, 14)) as i32).rem_euclid((h - top - 5).max(1));
            c.blend(x, y, 0x4A4A1E, 0.55);
        }
        for x in 2..w - 2 {
            let y = top + ((x as f32 * 0.25 + t * 2.0).sin() * 0.7).round() as i32;
            c.blend(x, y, 0xFFFFFF, 0.65 * (0.5 + lit / 2.0));
            c.blend(x, y + 1, 0xFFFFFF, 0.2);
        }
        if let Some(p) = self.change.map(|x| x / CHANGE_TIME).filter(|p| *p > 0.5) {
            // Fresh water pouring in.
            let x = w / 2 + 14;
            for y in 2..top {
                for k in 0..3 {
                    c.blend(x + k, y, if (y + (p * 120.0) as i32 + k) % 4 == 0 { 0xFFFFFF } else { 0x9ADFF8 }, 0.9);
                }
            }
        }

        let cols = w / PATCH;
        for (i, &a) in self.algae.iter().enumerate().filter(|(_, a)| **a > 0) {
            let (x0, y0) = (i as i32 % cols * PATCH, i as i32 / cols * PATCH);
            for y in y0..y0 + PATCH {
                for x in x0..x0 + PATCH {
                    if x > 1 && x < w - 2 && y > GLASS_TOP && y < h - 2 && noise(x, y + 40) < 0.25 + 0.22 * a as f32 {
                        c.blend(x, y, if noise(x + 9, y) > 0.5 { 0x4E8A2E } else { 0x6FAE3A }, 0.35 + 0.15 * a as f32);
                    }
                }
            }
        }
        if self.has(Gear::Snail) {
            c.rows(SNAIL, self.snail.0 as i32, self.snail.1 as i32, self.snail.2.cos() < 0.0);
        }

        // Glass edges and shine, base, lamp.
        for y in GLASS_TOP..h - 1 {
            for (x, a) in [(0, 0.9), (w - 1, 0.9)] {
                c.blend(x, y, 0x2B2233, a);
            }
            c.blend(1, y, 0xE8FBFF, 0.75);
            c.blend(w - 2, y, 0xE8FBFF, 0.55);
        }
        for i in 0..14 {
            c.blend(6 + i / 2, GLASS_TOP + 20 - i, 0xFFFFFF, 0.35);
            c.blend(9 + i / 2, GLASS_TOP + 22 - i, 0xFFFFFF, 0.22);
        }
        c.fill(0, h - 2, w, 2, 0x2B2233, 1.0);
        c.fill(1, h - 2, w - 2, 1, 0x5A4A6E, 1.0);
        for x in [4, w - 6] {
            c.fill(x, 3, 2, GLASS_TOP - 3, 0x2B2233, 1.0);
        }
        c.fill(2, 0, w - 4, 4, 0x2B2233, 1.0);
        c.fill(3, 1, w - 6, 1, 0x6E5A8A, 1.0);
        c.fill(5, 3, w - 10, 1, if self.light { 0xFFF3B0 } else { 0x4A4456 }, 1.0);
        self.cells = c;
    }
}

/// A round drop of water filling the whole of `c`, see-through, with a shine.
pub(super) fn water_bubble(c: &mut Cells) {
    let r = c.w as f32 / 2.0;
    for y in 0..c.h {
        for x in 0..c.w {
            let (dx, dy) = (x as f32 + 0.5 - r, y as f32 + 0.5 - r);
            let d = dx.hypot(dy);
            if d > r {
                continue;
            }
            if d > r - 1.2 {
                c.blend(x, y, 0xDFF6FF, 0.85);
            } else if d > r - 2.6 {
                c.blend(x, y, 0x8FD4F2, 0.6);
            } else {
                c.blend(x, y, 0x6CC0EA, 0.34);
            }
            // The light falls on it from the top left.
            if (r * 0.68..r * 0.8).contains(&d) && dx < -r * 0.2 && dy < -r * 0.2 {
                c.blend(x, y, 0xFFFFFF, 0.8);
            }
        }
    }
}
