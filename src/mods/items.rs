use std::collections::HashMap;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};

use super::Pic;
use crate::character::{blit_rows, rows_size};

type Rows = &'static [&'static str];

/// How a turned copy of a sprite was made (see `props::spun`): turned `step` eighths of a turn
/// on a `size` x `size` square, `trim` empty rows cut off its top.
#[derive(Clone, Copy)]
pub struct Turn {
    pub from: Rows,
    pub step: usize,
    pub size: usize,
    pub trim: usize,
}

static TURNS: Mutex<Option<HashMap<u64, Turn>>> = Mutex::new(None);

/// Art files found, by the hash of the rows they replace; `None` = drawn as it is.
struct Found {
    generation: usize,
    pics: HashMap<u64, Option<Arc<Pic>>>,
}

static FOUND: Mutex<Option<Found>> = Mutex::new(None);

/// Notes that `rows` is `t.from` turned, so its art file can be turned the same way.
pub fn turned(rows: Rows, t: Turn) {
    TURNS.lock().unwrap().get_or_insert_with(HashMap::new).insert(hash(rows), t);
}

/// Sprites are told apart by what they hold: a `const` may live at several addresses.
fn hash(rows: &[&str]) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for r in rows {
        for b in r.bytes().chain([b'\n']) {
            h = (h ^ b as u64).wrapping_mul(0x100_0000_01b3);
        }
    }
    h
}

/// The art file that replaces `rows` (`items/<name>.png` of a mod or built in), if any.
fn picture(rows: Rows) -> Option<Arc<Pic>> {
    let generation = super::GENERATION.load(Ordering::Relaxed);
    let mut found = FOUND.lock().unwrap();
    if found.as_ref().is_none_or(|f| f.generation != generation) {
        let pics = crate::props::named_art()
            .into_iter()
            .filter_map(|(name, r)| super::art::image(&format!("items/{name}.png")).map(|img| (hash(r), Some(Arc::new(super::pic(&img))))))
            .collect();
        *found = Some(Found { generation, pics });
    }
    let found = found.as_mut().unwrap();
    if found.pics.is_empty() {
        return None;
    }
    let key = hash(rows);
    if let Some(p) = found.pics.get(&key) {
        return p.clone();
    }
    let turn = TURNS.lock().unwrap().as_ref().and_then(|m| m.get(&key).copied());
    let made = turn.and_then(|t| {
        let src = found.pics.get(&hash(t.from))?.clone()?;
        Some(Arc::new(turn_pic(&src, t, rows)))
    });
    found.pics.insert(key, made.clone());
    made
}

/// `src` (drawn over `t.from`) turned like `t`, filling the box of `rows`.
fn turn_pic(src: &Pic, t: Turn, rows: Rows) -> Pic {
    let (sw, sh, spx) = src;
    let (fw, fh) = rows_size(t.from);
    let (kx, ky) = (*sw as f32 / fw.max(1) as f32, *sh as f32 / fh.max(1) as f32);
    let (rw, rh) = rows_size(rows);
    let (ow, oh) = ((rw as f32 * kx).round().max(1.0) as usize, (rh as f32 * ky).round().max(1.0) as usize);
    let a = t.size as f32 / 2.0;
    let c = (fw as f32 / 2.0, fh as f32 / 2.0);
    let (s, co) = (t.step as f32 * std::f32::consts::TAU / 8.0).sin_cos();
    let mut px = vec![0u32; ow * oh];
    for y in 0..oh {
        for x in 0..ow {
            let (dx, dy) = ((x as f32 + 0.5) / kx - a, (y as f32 + 0.5) / ky + t.trim as f32 - a);
            let (fx, fy) = (dx * co + dy * s + c.0, -dx * s + dy * co + c.1);
            let (ix, iy) = (fx * kx, fy * ky);
            if ix >= 0.0 && iy >= 0.0 && (ix as usize) < *sw && (iy as usize) < *sh {
                px[y * ow + x] = spx[iy as usize * sw + ix as usize];
            }
        }
    }
    (ow, oh, px)
}

/// Draws `rows` at (ox, oy) with `ps` screen px per dot, or the art file that replaces it,
/// stretched over the same box.
pub fn blit(out: &mut [u32], ow: usize, oh: usize, rows: Rows, ox: i32, oy: i32, ps: i32) {
    let Some(pic) = picture(rows) else {
        blit_rows(out, ow, oh, rows, ox, oy, ps);
        return;
    };
    let (pw, ph, px) = &*pic;
    let (rw, rh) = rows_size(rows);
    let (bw, bh) = (rw as i32 * ps, rh as i32 * ps);
    for y in 0..bh {
        let ty = oy + y;
        if ty < 0 || ty >= oh as i32 {
            continue;
        }
        let sy = (y as usize * ph / bh.max(1) as usize).min(ph - 1);
        for x in 0..bw {
            let tx = ox + x;
            if tx < 0 || tx >= ow as i32 {
                continue;
            }
            let c = px[sy * pw + (x as usize * pw / bw.max(1) as usize).min(pw - 1)];
            let a = c >> 24;
            if a == 0 {
                continue;
            }
            let d = &mut out[ty as usize * ow + tx as usize];
            // Premultiplied "over".
            let mix = |sh: u32| ((c >> sh) & 255) + ((*d >> sh) & 255) * (255 - a) / 255;
            *d = (mix(24).min(255) << 24) | (mix(16).min(255) << 16) | (mix(8).min(255) << 8) | mix(0).min(255);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_named_item_has_its_own_name_and_picture() {
        let all = crate::props::named_art();
        let mut names: Vec<&str> = all.iter().map(|(n, _)| n.as_str()).collect();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), all.len());
        let mut hashes: Vec<u64> = all.iter().map(|(_, r)| hash(r)).collect();
        hashes.sort();
        hashes.dedup();
        assert_eq!(hashes.len(), all.len());
    }

    #[test]
    fn a_turned_picture_keeps_the_size_of_the_turned_rows() {
        let from: Rows = &["KKKK", "K..K"];
        let pic = (8, 4, vec![0xFF00_0000; 32]);
        let rows: Rows = &["KK", "KK", "KK", "KK"];
        let (w, h, _) = turn_pic(&pic, Turn { from, step: 2, size: 5, trim: 0 }, rows);
        assert_eq!((w, h), (4, 8));
    }
}
