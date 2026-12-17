use crate::cells::{dim, mix, noise, Cells};

/// Landscapes built along the bottom of the tank: file id, name, price in coins.
pub const SCENES: [(&str, &str, u32); 6] = [
    ("forest", "Rừng thủy sinh", 0),
    ("rocks", "Núi đá", 15),
    ("ruins", "Thành cổ", 25),
    ("wreck", "Tàu đắm", 30),
    ("japan", "Vườn Nhật", 30),
    ("reef", "Rạn san hô", 25),
];

const TORII: &[&str] = &[
    "RRRRRRRRRRRRRRRRRRRRR",
    "KrrrrrrrrrrrrrrrrrrrK",
    "..KRRK...KrK...KRRK..",
    "..KRRKKKKKrKKKKKRRK..",
    "..KRRRRRRRRRRRRRRRK..",
    "..KRRKKKKKKKKKKKRRK..",
    "..KRRK.........KRRK..",
    "..KRRK.........KRRK..",
    "..KRRK.........KRRK..",
    "..KRrK.........KRrK..",
    "..KRRK.........KRRK..",
    "..KRRK.........KRRK..",
    "..KRrK.........KRrK..",
    "..KRRK.........KRRK..",
    "..KRRK.........KRRK..",
    "..KggK.........KggK..",
    "..KggK.........KggK..",
];
const LANTERN: &[&str] = &[
    "....K....", "...KGK...", "..KGGGK..", ".KGGGGGK.", "KKKKKKKKK", "..KYnYK..", "..KYnYK..", "..KKKKK..", "...KGK...", "...KGK...", "...KGK...", "..KGGGK..", ".KKKKKKK.",
];
const STATUE: &[&str] = &[
    "..KKKKKKKK..",
    ".KGGGGGGkkK.",
    "KGGGGGGGGkkK",
    "KGGGGGGGGGkK",
    "KgggggGggggK",
    "KKggKKGKKggK",
    "KGKKKGGKKKGK",
    "KGGGGGGGGGGK",
    "KGGGGGGGGGGK",
    "KGGGGkGGGGGK",
    "KGGGKKKKGGGK",
    "KGGGGGGGGGGK",
    "KGGKKKKKKGGK",
    "KGGGGGGGGGGK",
    "KGGGGGGGGGGK",
    "KGGGGGGGGGGK",
];
const BARREL: &[&str] = &[".KKKKKK.", "KbwwwbbK", "KKKKKKKK", "KbwwbbbK", "KbwwbbbK", "KKKKKKKK", "KbwwwbbK", ".KKKKKK."];
const ANCHOR: &[&str] = &["....KKK....", "....K.K....", "....KKK....", "..KKKgKKK..", "....KgK....", "....KgK....", "....KgK....", "K...KgK...K", "KK..KgK..KK", ".KKKKgKKKK.", "...KKKKK..."];

const GREEN: [u32; 3] = [0x2F7A3E, 0x3F9E52, 0x63C86E];

/// A boulder of `w` x `h` cells standing on row `foot`, mossy on top.
fn rock(c: &mut Cells, cx: i32, foot: i32, w: i32, h: i32, seed: i32, moss: bool) {
    let half = (w / 2).max(1);
    for x in -half..=half {
        let side = (x as f32 / half as f32).abs();
        let top = (h as f32 * (1.0 - side.powf(2.2)) * (0.78 + 0.3 * noise((x + 60) / 3, seed))) as i32;
        for y in 0..top {
            let facet = noise((x + y / 2 + 90) / 4, y / 4 + seed);
            let light = 0.5 - x as f32 / w as f32 * 0.7 + y as f32 / h as f32 * 0.25;
            let col = if y == top - 1 || x.abs() == half {
                0x2E3442
            } else if moss && y > top - 2 - (noise(x, seed) * 3.0) as i32 {
                GREEN[(noise(x, y + seed) * 3.0) as usize % 3]
            } else {
                mix(0x4A5464, 0xA9B4C2, light * 0.65 + facet * 0.35)
            };
            c.set(cx + x, foot - y, col);
        }
    }
}

/// Short grass over columns `x0..x1`.
fn carpet(c: &mut Cells, x0: i32, x1: i32, foot: i32, tall: f32, seed: i32) {
    for x in x0..x1 {
        let n = 1 + (noise(x, seed) * tall) as i32;
        for y in 0..n {
            c.set(x, foot - y, if y == n - 1 { GREEN[2] } else { GREEN[(x + y) as usize % 2] });
        }
    }
}

/// A leafy stem plant in shades of `col`.
fn stem(c: &mut Cells, x: i32, foot: i32, tall: i32, col: u32, seed: i32) {
    for y in 0..tall {
        let sx = x + ((y as f32 * 0.16 + seed as f32).sin() * 1.3) as i32;
        c.set(sx, foot - y, dim(col, 0.65));
        if y > 1 && y % 2 == 0 {
            for d in 1..=if y > tall - 4 { 1 } else { 2 } {
                c.set(sx - d, foot - y - d / 2, mix(col, 0xFFFFFF, 0.06 * d as f32));
                c.set(sx + d, foot - y - d / 2, dim(col, 0.88));
            }
        }
    }
}

/// A forking branch from (`x`, `y`) heading at `angle` (radians, up is negative).
#[allow(clippy::too_many_arguments)]
fn branch(c: &mut Cells, x: f32, y: f32, angle: f32, len: f32, thick: f32, col: u32, depth: i32, seed: i32) {
    let (dx, dy) = (angle.cos(), angle.sin());
    for i in 0..(len * 1.5) as i32 {
        let d = i as f32 / 1.5;
        let r = (thick * (1.0 - 0.4 * d / len)).max(1.0);
        let (px, py) = (x + dx * d, y + dy * d);
        for k in 0..r.ceil() as i32 {
            let col = if k == 0 { mix(col, 0xFFFFFF, 0.22) } else { dim(col, 1.0 - 0.12 * k as f32) };
            let off = r / 2.0 - k as f32;
            c.set((px - dy.abs() * off) as i32, (py - dx.abs() * off) as i32, col);
        }
    }
    if depth > 0 {
        let (ex, ey) = (x + dx * len, y + dy * len);
        for (s, k) in [(-1.0, 1), (1.0, 2)] {
            let turn = s * (0.35 + 0.4 * noise(seed, depth * 7 + k));
            branch(c, ex, ey, angle + turn, len * (0.62 + 0.2 * noise(seed + k, depth)), thick * 0.65, col, depth - 1, seed * 3 + k);
        }
    }
}

/// A fluted column; a broken one ends in a ragged edge.
fn column(c: &mut Cells, x: i32, foot: i32, tall: i32, whole: bool, seed: i32) {
    for y in 0..tall {
        let cap = y < 2 || (whole && y >= tall - 3);
        let (l, r) = if cap { (-1, 7) } else { (0, 6) };
        for d in l..r {
            if !whole && y > tall - 4 && noise(d + seed, 3) > 0.55 {
                continue;
            }
            let col = if d == l || d == r - 1 {
                0x5A5F6B
            } else if cap {
                0xD8D2C0
            } else if d % 2 == 0 {
                0xB4AE9C
            } else {
                0xE6E0CE
            };
            c.set(x + d, foot - y, if noise(x + d, y + seed) > 0.9 { 0x6FAE3A } else { col });
        }
    }
}

fn wreck(c: &mut Cells, x0: i32, foot: i32, s: f32) {
    let (len, deep) = ((52.0 * s) as i32, (17.0 * s) as i32);
    // Broken mast with the rags of a sail, behind the hull.
    let (mx, my) = (x0 + len * 3 / 5, foot - deep + 2);
    let tall = (30.0 * s) as i32;
    for y in 0..tall {
        let x = mx + y / 5;
        if y > tall / 3 && y < tall - 3 {
            let wide = (13.0 * s) as i32 - (y - tall / 3) / 3;
            for d in 2..wide.max(3) {
                if noise(d / 2, y / 3) < 0.78 {
                    c.set(x + d, my - y, if d % 5 == 0 { 0xB8B09A } else { 0xE0D8C0 });
                }
            }
        }
        c.fill(x, my - y, 2, 1, if y % 7 == 0 { 0x4A2C1A } else { 0x8B5A2B }, 1.0);
    }
    for x in 0..len {
        let f = x as f32 / len as f32;
        let tilt = (x as f32 * 0.1) as i32;
        let rim = (deep as f32 * (0.72 + 1.5 * (f - 0.5).powi(2))) as i32 + tilt;
        let keel = if f > 0.8 { ((f - 0.8) * 4.5 * deep as f32) as i32 } else { 0 };
        for y in keel..rim {
            let (hx, hy) = (f - 0.42, (y as f32 - deep as f32 * 0.5) / len as f32);
            let hole = hx * hx * 5.0 + hy * hy * 14.0 < 0.045 + 0.02 * noise(x / 2, y / 2);
            let plank = (y - tilt).div_euclid(4);
            let col = if y == keel || y == rim - 1 || x == 0 || x == len - 1 {
                0x2B1A10
            } else if hole {
                0x1A1420
            } else if y >= rim - 3 {
                0xC89A5E
            } else if (y - tilt).rem_euclid(4) == 0 {
                0x4A2C1A
            } else if noise(x / 6, plank) > 0.85 {
                0x6FA05A
            } else {
                mix(0x7A4A26, 0x9A6A3A, noise(x / 5, plank))
            };
            c.set(x0 + x, foot - y, col);
        }
    }
}

fn pagoda(c: &mut Cells, cx: i32, foot: i32, s: f32) {
    let mut y = foot;
    let wall = (6.0 * s) as i32;
    for tier in 0..3 {
        let half = ((11 - tier * 2) as f32 * s.max(0.8)) as i32;
        for j in 0..wall {
            for d in -half + 3..=half - 3 {
                let post = d == -half + 3 || d == half - 3;
                let window = d.abs() <= 1 && j > 0 && j < wall - 1;
                c.set(cx + d, y - j, if post { 0x7A2430 } else if window { 0xFFD25A } else { 0xF4E4C8 });
            }
        }
        y -= wall;
        for j in 0..3 {
            for d in -half + j..=half - j {
                c.set(cx + d, y - j, if j == 0 { 0x1E3440 } else { 0x2F5868 });
            }
        }
        // Turned up eaves.
        c.set(cx - half - 1, y - 1, 0x1E3440);
        c.set(cx + half + 1, y - 1, 0x1E3440);
        y -= 3;
    }
    c.fill(cx, y - 3, 1, 4, 0xFFB703, 1.0);
}

fn bridge(c: &mut Cells, x0: i32, foot: i32, len: i32) {
    for x in 0..len {
        let f = x as f32 / (len - 1).max(1) as f32 * 2.0 - 1.0;
        let y = foot - ((1.0 - f * f) * len as f32 * 0.24) as i32;
        c.fill(x0 + x, y - 1, 1, 3, 0x8A2A34, 1.0);
        c.set(x0 + x, y - 2, 0xE0455A);
        c.set(x0 + x, y - 7, 0xE0455A);
        if x % 5 == 0 || x == len - 1 {
            c.fill(x0 + x, y - 8, 1, 7, 0xB8323F, 1.0);
        }
    }
}

/// Draws landscape `scene` standing on row `foot`.
pub fn draw(c: &mut Cells, scene: usize, foot: i32) {
    let w = c.w;
    let s = c.h as f32 / 80.0;
    let at = |f: f32| (w as f32 * f) as i32;
    let px = |v: f32| (v * s) as i32;
    match SCENES.get(scene).map_or("", |e| e.0) {
        "forest" => {
            for i in 0..18 {
                let f = if i < 10 { 0.03 + 0.026 * i as f32 } else { 0.74 + 0.029 * (i - 10) as f32 };
                let col = [0x3F9E52, 0x57BE63, 0xC8506A, 0x7CC25A][(noise(i, 4) * 4.0) as usize % 4];
                stem(c, at(f), foot, px(16.0 + 22.0 * noise(i, 8)), col, i);
            }
            branch(c, w as f32 * 0.3, foot as f32, -0.75, 20.0 * s, 5.0 * s, 0x7A4E2E, 3, 5);
            branch(c, w as f32 * 0.36, foot as f32, -2.1, 12.0 * s, 3.5 * s, 0x6A4226, 2, 9);
            rock(c, at(0.28), foot, px(20.0), px(9.0), 3, true);
            rock(c, at(0.66), foot, px(16.0), px(11.0), 8, true);
            rock(c, at(0.73), foot, px(11.0), px(6.0), 12, true);
            carpet(c, 2, w - 2, foot, 4.0, 5);
        }
        "rocks" => {
            rock(c, at(0.62), foot, px(34.0), px(26.0), 4, true);
            rock(c, at(0.3), foot, px(38.0), px(40.0), 7, true);
            rock(c, at(0.44), foot, px(22.0), px(20.0), 15, true);
            rock(c, at(0.14), foot, px(20.0), px(14.0), 21, true);
            rock(c, at(0.8), foot, px(18.0), px(13.0), 30, true);
            carpet(c, 2, w - 2, foot, 3.0, 9);
        }
        "ruins" => {
            let tall = px(34.0);
            column(c, at(0.14), foot, tall, true, 1);
            column(c, at(0.28), foot, tall, true, 2);
            for y in 0..5 {
                for x in at(0.14) - 3..at(0.28) + 10 {
                    c.set(x, foot - tall - y, if y == 0 || y == 4 { 0x8A8472 } else if (x / 6 + y / 2) % 2 == 0 { 0xD8D2C0 } else { 0xC4BDA8 });
                }
            }
            column(c, at(0.44), foot, px(20.0), false, 5);
            column(c, at(0.72), foot, px(27.0), false, 9);
            column(c, at(0.86), foot, px(13.0), false, 13);
            for (i, col) in [0x9A9484, 0xB4AE9C, 0xCDC6B2].into_iter().enumerate() {
                let i = i as i32;
                c.fill(at(0.1) + i * 3, foot - i * 2 - 1, at(0.28) - i * 6, 2, col, 1.0);
            }
            c.rows(STATUE, at(0.57), foot + 1 - STATUE.len() as i32, false);
            for i in 0..5 {
                stem(c, at(0.12 + 0.17 * i as f32), foot, px(9.0 + 9.0 * noise(i, 2)), 0x57BE63, i);
            }
            rock(c, at(0.8), foot, px(12.0), px(6.0), 5, true);
        }
        "wreck" => {
            rock(c, at(0.1), foot, px(22.0), px(13.0), 6, true);
            wreck(c, at(0.16), foot, s);
            rock(c, at(0.64), foot, px(14.0), px(8.0), 17, false);
            c.rows(BARREL, at(0.72), foot + 1 - BARREL.len() as i32, false);
            c.rows(ANCHOR, at(0.82), foot + 1 - ANCHOR.len() as i32, false);
            for (i, f) in [0.05, 0.12, 0.67, 0.95].into_iter().enumerate() {
                stem(c, at(f), foot, px(14.0 + 14.0 * noise(i as i32, 5)), 0x3F9E52, i as i32);
            }
        }
        "japan" => {
            rock(c, at(0.13), foot, px(26.0), px(12.0), 4, true);
            pagoda(c, at(0.13), foot - px(8.0), s);
            c.rows(TORII, at(0.29), foot + 1 - TORII.len() as i32, false);
            bridge(c, at(0.48), foot, px(30.0));
            c.rows(LANTERN, at(0.89), foot + 1 - LANTERN.len() as i32, false);
            // A little pine on a rock.
            let mid = at(0.81);
            rock(c, mid, foot, px(14.0), px(8.0), 11, true);
            branch(c, mid as f32, (foot - px(6.0)) as f32, -1.4, 14.0 * s, 2.0, 0x7A4E2E, 0, 1);
            for (dx, dy, r) in [(0, 22.0, 6), (-5, 16.0, 5), (5, 17.0, 5)] {
                for y in -r / 2..=r / 2 {
                    for x in -r..=r {
                        if x * x + y * y * 4 <= r * r {
                            c.set(mid + dx + x, foot - px(dy) + y, GREEN[if y < 0 { 2 } else { 1 }]);
                        }
                    }
                }
            }
            carpet(c, 2, w - 2, foot, 2.5, 3);
        }
        "reef" => {
            rock(c, at(0.22), foot, px(34.0), px(16.0), 4, false);
            rock(c, at(0.72), foot, px(38.0), px(19.0), 9, false);
            for (i, (f, lift, len, col)) in [(0.12, 7.0, 10.0, 0xFF7EB6), (0.2, 13.0, 11.0, 0xF4A259), (0.3, 8.0, 9.0, 0xB77BE8), (0.62, 10.0, 10.0, 0xFF4D6D), (0.74, 16.0, 12.0, 0xFFD25A), (0.84, 9.0, 10.0, 0x2EB8A6)].into_iter().enumerate() {
                let i = i as i32;
                branch(c, w as f32 * f, (foot - px(lift)) as f32, -1.57 + (noise(i, 3) - 0.5) * 0.4, len * s, 3.0, col, 3, i + 2);
            }
            // Brain corals and sponge tubes.
            for (f, r, col) in [(0.42, 7.0, 0xE88AA8), (0.56, 5.0, 0x8ED07A), (0.93, 6.0, 0xF2B04E)] {
                let r = px(r).max(3);
                for y in 0..r {
                    for x in -r..=r {
                        if x * x + y * y <= r * r {
                            c.set(at(f) + x, foot - y, if noise((x + 40) / 2 + y, y / 2) > 0.5 { col } else { dim(col, 0.75) });
                        }
                    }
                }
            }
            for i in 0..4 {
                let (x, tall) = (at(0.47) + i * 4, px(9.0 + 7.0 * noise(i, 6)));
                c.fill(x, foot - tall, 3, tall + 1, 0xB77BE8, 1.0);
                c.fill(x + 2, foot - tall, 1, tall + 1, 0x8E5BC0, 1.0);
                c.fill(x, foot - tall, 3, 1, 0x4A2C6A, 1.0);
            }
        }
        _ => {}
    }
}
