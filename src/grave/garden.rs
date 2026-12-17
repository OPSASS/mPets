use crate::cells::{mix, noise, Cells};

const LEAF: [u32; 4] = [0x2F7A3E, 0x3F9E52, 0x57BE63, 0x7CE38B];
const PETALS: [u32; 5] = [0xFF7EB6, 0xFFFFFF, 0xFFD25A, 0xB77BE8, 0xFF6B6B];

/// A round clump of leaves, lit from above.
fn clump(c: &mut Cells, cx: i32, cy: i32, r: f32, seed: i32) {
    let n = r.ceil() as i32 + 1;
    for y in -n..=n {
        for x in -n..=n {
            let d = ((x * x) as f32 + (y * y) as f32 * 1.25).sqrt() / r.max(1.0);
            let ragged = 0.8 + 0.3 * noise((x + cx) / 2 + seed, (y + cy) / 2);
            if d > ragged {
                continue;
            }
            let light = -(x as f32 * 0.4 + y as f32) / r.max(1.0) + noise(x + cx, y + cy + seed) * 0.8;
            let i = if d > ragged - 0.14 {
                0
            } else if light > 0.95 {
                3
            } else if light > 0.35 {
                2
            } else {
                1
            };
            c.set(cx + x, cy + y, if i == 0 { 0x1F5230 } else { LEAF[i] });
        }
    }
}

/// A vine climbing from (`x`, `y`) for `len` cells, wandering sideways by at most `roam`.
fn vine(c: &mut Cells, x: i32, y: i32, len: i32, roam: f32, seed: i32) {
    let phase = noise(seed, 1) * 6.3;
    for i in 0..len {
        let f = i as f32;
        let sway = (f * 0.07 + phase).sin() * 0.6 + (f * 0.19 + phase * 2.0).sin() * 0.4;
        let px = x + (sway * roam * (f / 12.0).min(1.0)) as i32;
        let py = y - i;
        if py < 0 {
            break;
        }
        c.set(px, py, if i % 5 == 0 { 0x4E8A2E } else { 0x2F6A34 });
        // Moss spreads over the screen round the stem.
        if noise(seed + i, 5) > 0.55 {
            let (mx, my) = (px + (noise(i, seed) * 9.0) as i32 - 4, py + (noise(i, seed + 1) * 5.0) as i32 - 2);
            c.blend(mx, my, 0x6FAE3A, 0.55);
            c.blend(mx + 1, my, 0x4E8A2E, 0.45);
        }
        let k = i + (phase * 5.0) as i32;
        if k % 4 == 1 {
            let s = if (k / 4) % 2 == 0 { 1 } else { -1 };
            let big = noise(seed, i) > 0.4;
            let col = LEAF[1 + (noise(i, seed + 3) * 3.0) as usize % 3];
            c.set(px + s, py, col);
            c.set(px + 2 * s, py, col);
            c.set(px + s, py - 1, mix(col, 0xFFFFFF, 0.15));
            if big {
                c.set(px + 2 * s, py - 1, col);
                c.set(px + 3 * s, py, 0x2F7A3E);
                c.set(px + 2 * s, py + 1, 0x2F7A3E);
            }
            if noise(i + 7, seed) > 0.86 {
                let p = PETALS[(noise(seed, i + 9) * 5.0) as usize % 5];
                for (dx, dy) in [(3, -2), (4, -1), (3, 0), (2, -1)] {
                    c.set(px + dx * s, py + dy, p);
                }
                c.set(px + 3 * s, py - 1, 0xFFB703);
            }
        }
    }
}

fn tree(c: &mut Cells, x: i32, ground: i32, tall: i32, seed: i32, perches: &mut Vec<(i32, i32)>) {
    let lean = (noise(seed, 21) - 0.5) * 0.3;
    let wide = 2 + tall / 22;
    for i in 0..tall {
        let half = (wide - i * wide / (tall * 2)).max(1);
        let cx = x + (i as f32 * lean) as i32;
        for d in -half..=half {
            let col = if d == -half || d == half {
                0x3A2418
            } else if noise(d + seed, i / 2) > 0.72 {
                0x9A6A42
            } else {
                0x7A5032
            };
            c.set(cx + d, ground - i, col);
        }
    }
    let (tx, ty) = (x + (tall as f32 * lean) as i32, ground - tall);
    let r = (tall as f32 * 0.24).max(4.0);
    for (i, (dx, dy, k)) in [(-0.9, 0.35, 0.8), (0.95, 0.3, 0.85), (-0.5, -0.35, 0.9), (0.55, -0.45, 0.85), (0.0, 0.1, 1.05), (0.0, -0.95, 0.7)].into_iter().enumerate() {
        clump(c, tx + (dx * r) as i32, ty + (dy * r) as i32, r * k, seed + i as i32);
    }
    perches.push((tx, ty - (r * 1.6) as i32));
    perches.push((tx - (r * 1.2) as i32, ty - (r * 0.4) as i32));
    perches.push((tx + (r * 1.3) as i32, ty - (r * 0.4) as i32));
    // Creepers hanging from the branches.
    for i in 0..4 {
        let hx = tx + ((noise(seed, i + 30) - 0.5) * 3.0 * r) as i32;
        let len = (noise(seed + i, 31) * tall as f32 * 0.45) as i32;
        for j in 0..len {
            let sway = ((j as f32 * 0.3 + i as f32).sin() * 1.2) as i32;
            c.set(hx + sway, ty + (r * 0.7) as i32 + j, if j % 3 == 0 { LEAF[2] } else { 0x2F7A3E });
        }
    }
}

/// Blade of grass from the ground up.
fn blade(c: &mut Cells, x: i32, ground: i32, tall: i32, bend: f32, col: u32) {
    for i in 0..tall {
        let f = i as f32 / tall.max(1) as f32;
        c.set(x + (bend * f * f).round() as i32, ground - i, if i > tall * 2 / 3 { mix(col, 0xC8F0A0, 0.35) } else { col });
    }
}

/// Draws what has grown round a grave standing at column `mid`: `weeds` and `wild` go from 0
/// to 1, `edges` tells whether the left and right sides of the picture are the sides of the
/// screen, which creepers climb. Returns spots birds can sit on.
pub fn grow(c: &mut Cells, mid: i32, weeds: f32, wild: f32, seed: i32, edges: (bool, bool)) -> Vec<(i32, i32)> {
    let ground = c.h - 1;
    let spread = 24.0 + 60.0 * weeds + 70.0 * wild;
    let mut perches = Vec::new();
    let place = |i: i32, k: i32| mid + ((noise(seed + i, k) * 2.0 - 1.0) * spread) as i32;
    if wild > 0.02 {
        for i in 0..5 {
            let side = if i % 2 == 0 { 1.0 } else { -1.0 };
            let x = mid + (side * (30.0 + 24.0 * i as f32 + noise(seed, i) * 14.0)) as i32;
            let tall = (wild * (52.0 + 62.0 * noise(seed + 5, i))) as i32;
            if tall > 6 && x > 6 && x < c.w - 6 {
                tree(c, x, ground, tall, seed + i * 17, &mut perches);
            }
        }
    }
    // Creepers: some up the open screen, some hugging its side.
    let climb = ((weeds - 0.3).max(0.0) * 95.0 + wild * c.h as f32) as i32;
    if climb > 4 {
        for i in 0..(4.0 + 6.0 * weeds + 8.0 * wild) as i32 {
            let len = (climb as f32 * (0.35 + 0.65 * noise(seed, i + 50))) as i32;
            vine(c, place(i, 51), ground, len.min(c.h - 2), 7.0 + 6.0 * noise(i, seed), seed + i * 31);
        }
        for (on, x, dir) in [(edges.0, 1, 1), (edges.1, c.w - 2, -1)] {
            for i in 0..if on { 4 } else { 0 } {
                let len = (climb as f32 * (1.2 - 0.18 * i as f32)) as i32;
                vine(c, x + dir * (i * 4 + 1), ground, len.min(c.h - 2), 4.5, seed + 400 + i * 37);
            }
        }
    }
    for i in 0..(9.0 * weeds * weeds + 12.0 * wild) as i32 {
        let r = 2.5 + (3.5 * weeds + 6.0 * wild) * noise(seed, i + 70);
        clump(c, place(i, 71), ground - (r * 0.5) as i32, r, seed + i);
    }
    // Ground cover.
    for x in (mid - spread as i32)..(mid + spread as i32) {
        let edge = 1.0 - ((x - mid) as f32 / spread).abs();
        let tall = ((1.0 + 3.0 * weeds + 6.0 * wild) * edge.sqrt() * (0.5 + 0.8 * noise(x / 3, seed))) as i32;
        for y in 0..tall {
            c.set(x, ground - y, if y == tall - 1 { LEAF[2] } else { 0x3A7A3A });
        }
    }
    for i in 0..(spread * (0.3 + 1.1 * weeds)) as i32 {
        let tall = 2 + (noise(i, seed + 80) * (4.0 + 14.0 * weeds + 6.0 * wild)) as i32;
        blade(c, place(i, 81), ground, tall, (noise(i, seed + 82) - 0.5) * 9.0, LEAF[(noise(i, 83) * 3.0) as usize % 3]);
    }
    for i in 0..(3.0 + 7.0 * weeds + 14.0 * wild) as i32 {
        let x = place(i, 90);
        let tall = 5 + (noise(i, seed + 91) * (5.0 + 9.0 * weeds)) as i32;
        blade(c, x, ground, tall, 0.0, 0x3F9E52);
        let p = PETALS[(noise(seed, i + 92) * 5.0) as usize % 5];
        for (dx, dy) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
            c.set(x + dx, ground - tall + dy, p);
        }
        c.set(x, ground - tall, 0xFFB703);
    }
    if wild > 0.3 {
        // Mushrooms in the undergrowth.
        for i in 0..(6.0 * wild) as i32 {
            let x = place(i, 96);
            c.fill(x, ground - 3, 2, 4, 0xF4EAD8, 1.0);
            c.fill(x - 2, ground - 5, 6, 2, 0xE0453A, 1.0);
            c.fill(x - 1, ground - 6, 4, 1, 0xE0453A, 1.0);
            c.set(x - 1, ground - 5, 0xFFFFFF);
            c.set(x + 2, ground - 5, 0xFFFFFF);
        }
    }
    perches
}

/// Weeds growing in front of the stone, and ivy over it, swaying a little.
pub fn front_weeds(c: &mut Cells, mid: i32, ground: i32, g: f32, seed: i32, t: f32) {
    if g < 0.05 {
        return;
    }
    if g > 0.4 {
        for i in 0..3 {
            let len = ((g - 0.4) * 50.0 * (0.6 + 0.5 * noise(seed, i))) as i32;
            vine(c, mid - 9 + i * 8, ground - 5, len.min(27), 3.0, seed + i * 7);
        }
    }
    for i in 0..(6.0 + 40.0 * g) as i32 {
        let x = mid + ((noise(seed + i, 61) * 2.0 - 1.0) * 22.0) as i32;
        let tall = 2 + (noise(i, seed + 62) * (3.0 + 13.0 * g)) as i32;
        let wind = (t * 0.9 + x as f32 * 0.2).sin() * 1.2;
        blade(c, x, ground, tall, (noise(i, 63) - 0.5) * 7.0 + wind, LEAF[(noise(i, 64) * 3.0) as usize % 3]);
    }
}
