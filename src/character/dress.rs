use image::{Rgba, RgbaImage};

use super::{find_eyes, head_rows, palette, row_runs, row_span, smooth_raw, Character, Key, SheetLayout};
use crate::look::Wear;

/// Where accessories go on a photo figure, in source image px.
struct Spots {
    /// Head center x, top of the head, head width.
    cx: f32,
    top: f32,
    u: f32,
    /// Neck center x, neck row, neck width.
    nx: f32,
    ny: f32,
    nw: f32,
    /// Eyes: (x, y, size).
    eyes: Vec<(f32, f32, f32)>,
}

fn find_spots(img: &RgbaImage, guess_eyes: bool) -> Option<Spots> {
    let f = smooth_raw(img, 180);
    if f.h < 24 || f.w < 8 {
        return None;
    }
    let (sx, sy) = (img.width() as f32 / f.w as f32, img.height() as f32 / f.h as f32);
    let (top, neck) = head_rows(&f);
    if neck <= top + 4 {
        return None;
    }
    let mid = top + (neck - top) * 45 / 100;
    let (l, r) = row_span(&f, mid)?;
    let u = (r - l + 1) as f32 * sx;
    let found: Vec<(f32, f32, f32)> = find_eyes(&f)
        .iter()
        .map(|e| ((e.0 + e.2) as f32 / 2.0 * sx, (e.1 + e.3) as f32 / 2.0 * sy, ((e.2 - e.0).max(e.3 - e.1)) as f32 * sx))
        .collect();
    // Hats sit where the ears (two runs at the top) join into one wide forehead.
    let crown = (top..neck)
        .find(|&y| {
            let runs = row_runs(&f, y as i32, 2);
            runs.len() == 1 && (runs[0].1 - runs[0].0 + 1) as f32 * sx >= u * 0.5
        })
        .unwrap_or(top);
    // The neck: the narrowest row a little under the chin (guessed from the eyes).
    let neck = match found.first() {
        Some(e) => {
            let ey = e.1 / sy;
            let chin = crown as f32 + (ey - crown as f32) * 2.2;
            let (a, b) = ((chin - u / sx * 0.1).max(ey + 1.0) as usize, ((chin + u / sx * 0.4) as usize).min(f.h - 1));
            (a..=b.max(a)).filter(|&y| y < f.h).min_by_key(|&y| row_span(&f, y).map_or(i32::MAX, |(l, r)| r - l)).unwrap_or(neck)
        }
        None => neck,
    };
    let (nl, nr) = row_span(&f, neck)?;
    let mut eyes = found;
    let hx = (l + r + 1) as f32 / 2.0 * sx;
    if eyes.is_empty() && guess_eyes {
        let ey = mid as f32 * sy;
        eyes = vec![(hx - u * 0.2, ey, u * 0.1), (hx + u * 0.2, ey, u * 0.1)];
    }
    let cx = if eyes.len() == 2 { (eyes[0].0 + eyes[1].0) / 2.0 } else { hx };
    // Ears may only join at eye level: the hat must still stay above the eyes.
    let top = match eyes.iter().map(|e| e.1).reduce(f32::min) {
        Some(ey) => (crown as f32 * sy).min(ey - u * 0.35).max(0.0),
        None => crown as f32 * sy,
    };
    Some(Spots { cx, top, u, nx: (nl + nr + 1) as f32 / 2.0 * sx, ny: neck as f32 * sy, nw: (nr - nl + 1) as f32 * sx, eyes })
}

/// How far a hat reaches above the head and to each side, in head widths.
fn hat_reach(head: u8) -> (f32, f32) {
    match head {
        2 => (0.62, 0.3),
        3 => (0.32, 0.35),
        4 => (0.32, 0.6),
        5 => (0.9, 0.8),
        7 => (0.38, 0.85),
        _ => (0.2, 0.55),
    }
}

/// Antialiased shapes over a straight-alpha image.
struct Pen<'a> {
    img: &'a mut RgbaImage,
    /// Outline width.
    ow: f32,
}

impl Pen<'_> {
    fn over(&mut self, x: u32, y: u32, c: u32, a: f32) {
        let d = self.img.get_pixel_mut(x, y);
        let da = d[3] as f32 / 255.0;
        let oa = a + da * (1.0 - a);
        if oa <= 0.0 {
            return;
        }
        let ch = |s: u32, i: usize| (((c >> s) & 0xFF) as f32 * a + d[i] as f32 * da * (1.0 - a)) / oa;
        *d = Rgba([ch(16, 0) as u8, ch(8, 1) as u8, ch(0, 2) as u8, (oa * 255.0) as u8]);
    }

    /// Fills where `sdf` (signed distance in px, negative inside) < 0, colored by `color`,
    /// with a dark outline when `line`. `bb` = (x0, y0, x1, y1) bounding box.
    fn fill(&mut self, bb: (f32, f32, f32, f32), sdf: impl Fn(f32, f32) -> f32, color: impl Fn(f32, f32) -> u32, line: bool, alpha: f32) {
        let pad = self.ow + 2.0;
        let (w, h) = (self.img.width() as i32, self.img.height() as i32);
        let x0 = ((bb.0 - pad).floor() as i32).max(0);
        let y0 = ((bb.1 - pad).floor() as i32).max(0);
        let x1 = ((bb.2 + pad).ceil() as i32).min(w - 1);
        let y1 = ((bb.3 + pad).ceil() as i32).min(h - 1);
        for y in y0..=y1 {
            for x in x0..=x1 {
                let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
                let d = sdf(fx, fy);
                if line {
                    let a = (0.5 - (d - self.ow)).clamp(0.0, 1.0);
                    if a > 0.0 {
                        self.over(x as u32, y as u32, palette(b'K'), a * alpha);
                    }
                }
                let a = (0.5 - d).clamp(0.0, 1.0);
                if a > 0.0 {
                    self.over(x as u32, y as u32, color(fx, fy), a * alpha);
                }
            }
        }
    }

    fn disc(&mut self, (cx, cy): (f32, f32), r: f32, c: u32, line: bool) {
        self.fill((cx - r, cy - r, cx + r, cy + r), |x, y| (x - cx).hypot(y - cy) - r, |_, _| c, line, 1.0);
    }

    fn ellipse(&mut self, (cx, cy): (f32, f32), rx: f32, ry: f32, c: u32, line: bool, alpha: f32) {
        let m = rx.min(ry);
        self.fill((cx - rx, cy - ry, cx + rx, cy + ry), |x, y| ((((x - cx) / rx).powi(2) + ((y - cy) / ry).powi(2)).sqrt() - 1.0) * m, |_, _| c, line, alpha);
    }

    fn poly(&mut self, p: &[(f32, f32)], color: impl Fn(f32, f32) -> u32, line: bool) {
        let bb = p.iter().fold((f32::MAX, f32::MAX, f32::MIN, f32::MIN), |b, q| (b.0.min(q.0), b.1.min(q.1), b.2.max(q.0), b.3.max(q.1)));
        // Clockwise or not, the inside is where every edge agrees.
        let area: f32 = (0..p.len()).map(|i| {
            let (a, b) = (p[i], p[(i + 1) % p.len()]);
            a.0 * b.1 - b.0 * a.1
        }).sum();
        let s = if area > 0.0 { 1.0 } else { -1.0 };
        let sdf = |x: f32, y: f32| {
            (0..p.len())
                .map(|i| {
                    let (a, b) = (p[i], p[(i + 1) % p.len()]);
                    let (ex, ey) = (b.0 - a.0, b.1 - a.1);
                    let len = ex.hypot(ey).max(1e-3);
                    -s * (ex * (y - a.1) - ey * (x - a.0)) / len
                })
                .fold(f32::MIN, f32::max)
        };
        self.fill(bb, sdf, color, line, 1.0);
    }

    fn rbox(&mut self, (x0, y0, x1, y1): (f32, f32, f32, f32), r: f32, color: impl Fn(f32, f32) -> u32, line: bool) {
        let (cx, cy, hx, hy) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0, (x1 - x0) / 2.0 - r, (y1 - y0) / 2.0 - r);
        let sdf = |x: f32, y: f32| {
            let (qx, qy) = ((x - cx).abs() - hx, (y - cy).abs() - hy);
            qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - r
        };
        self.fill((x0, y0, x1, y1), sdf, color, line, 1.0);
    }

    fn capsule(&mut self, a: (f32, f32), b: (f32, f32), r: f32, color: impl Fn(f32, f32) -> u32, line: bool) {
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let l2 = (dx * dx + dy * dy).max(1e-3);
        let sdf = |x: f32, y: f32| {
            let t = (((x - a.0) * dx + (y - a.1) * dy) / l2).clamp(0.0, 1.0);
            (x - a.0 - dx * t).hypot(y - a.1 - dy * t) - r
        };
        self.fill((a.0.min(b.0) - r, a.1.min(b.1) - r, a.0.max(b.0) + r, a.1.max(b.1) + r), sdf, color, line, 1.0);
    }

    fn ring(&mut self, (cx, cy): (f32, f32), r: f32, thick: f32, c: u32) {
        self.fill((cx - r - thick, cy - r - thick, cx + r + thick, cy + r + thick), |x, y| ((x - cx).hypot(y - cy) - r).abs() - thick / 2.0, |_, _| c, false, 1.0);
    }
}

/// Puts the accessories of `w` (hat, glasses, neckwear) on a photo figure. `guess_eyes`: place
/// glasses where eyes usually are when none are found (single photos; not back views).
pub fn dress_photo(img: &RgbaImage, w: Wear, guess_eyes: bool) -> RgbaImage {
    if !w.dressed() {
        return img.clone();
    }
    let Some(mut s) = find_spots(img, guess_eyes) else { return img.clone() };
    // Room for tall hats and wide brims.
    let (up, side) = if w.head > 0 { hat_reach(w.head) } else { (0.0, 0.0) };
    let pad_top = (s.u * up - s.top).max(0.0).ceil() as u32;
    let pad_x = (s.u * side - s.cx).max(s.cx + s.u * side - img.width() as f32).max(0.0).ceil() as u32;
    let mut out = RgbaImage::new(img.width() + 2 * pad_x, img.height() + pad_top);
    image::imageops::overlay(&mut out, img, pad_x as i64, pad_top as i64);
    let (dx, dy) = (pad_x as f32, pad_top as f32);
    s.cx += dx;
    s.nx += dx;
    s.top += dy;
    s.ny += dy;
    for e in &mut s.eyes {
        e.0 += dx;
        e.1 += dy;
    }
    let mut pen = Pen { img: &mut out, ow: (s.u * 0.035).max(1.2) };
    neck(&mut pen, &s, w.neck);
    face(&mut pen, &s, w.face);
    head(&mut pen, &s, w.head);
    out
}

fn neck(p: &mut Pen, s: &Spots, kind: u8) {
    let (x, y, u) = (s.nx, s.ny, s.u);
    let nw = (s.nw * 0.55).max(u * 0.25);
    match kind {
        1 => {
            p.capsule((x - nw, y), (x + nw, y), u * 0.06, |_, _| palette(b'R'), true);
            p.disc((x, y + u * 0.1), u * 0.075, palette(b'Y'), true);
            p.capsule((x, y + u * 0.11), (x, y + u * 0.15), u * 0.012, |_, _| palette(b'K'), false);
        }
        2 => {
            let c = (x, y + u * 0.05);
            let (a, b) = (u * 0.2, u * 0.11);
            p.poly(&[c, (c.0 - a, c.1 - b), (c.0 - a, c.1 + b)], |_, _| palette(b'M'), true);
            p.poly(&[c, (c.0 + a, c.1 + b), (c.0 + a, c.1 - b)], |_, _| palette(b'M'), true);
            p.disc(c, u * 0.055, palette(b'm'), true);
        }
        3 => {
            let dots = u * 0.09;
            p.poly(&[(x - nw * 1.1, y - u * 0.02), (x + nw * 1.1, y - u * 0.02), (x, y + u * 0.45)], move |px, py| {
                let (gx, gy) = ((px / dots).round() * dots, (py / dots).round() * dots);
                if (px - gx).hypot(py - gy) < dots * 0.22 && ((px / dots).round() as i32 + (py / dots).round() as i32) % 2 == 0 { palette(b'H') } else { palette(b'B') }
            }, true);
        }
        4 => {
            let band = u * 0.09;
            let stripe = move |px: f32, _: f32| if ((px / band).floor() as i32).rem_euclid(2) == 0 { palette(b'R') } else { palette(b'H') };
            p.rbox((x + u * 0.12, y, x + u * 0.3, y + u * 0.55), u * 0.04, move |_, py| if ((py / band).floor() as i32).rem_euclid(2) == 0 { palette(b'R') } else { palette(b'H') }, true);
            p.capsule((x - nw * 1.15, y), (x + nw * 1.15, y), u * 0.1, stripe, true);
        }
        5 => {
            let n = 11;
            for i in 0..n {
                let t = i as f32 / (n - 1) as f32 * 2.0 - 1.0;
                let c = (x + t * nw * 1.05, y + u * 0.05 + (1.0 - t * t) * u * 0.13);
                p.disc(c, u * 0.035, palette(b'H'), true);
            }
            p.disc((x, y + u * 0.25), u * 0.05, palette(b'P'), true);
        }
        _ => {}
    }
}

fn face(p: &mut Pen, s: &Spots, kind: u8) {
    if kind == 0 || s.eyes.is_empty() {
        return;
    }
    let gap = if s.eyes.len() >= 2 { (s.eyes[1].0 - s.eyes[0].0).abs() / 2.0 } else { s.u * 0.2 };
    let l = (gap * 0.62).max(s.eyes[0].2 * 1.3).min(s.u * 0.2);
    let pair = s.eyes.len() >= 2;
    if pair {
        let (a, b) = (s.eyes[0], s.eyes[s.eyes.len() - 1]);
        p.capsule((a.0 + l * 0.8, a.1 - l * 0.25), (b.0 - l * 0.8, b.1 - l * 0.25), (l * 0.12).max(1.0), |_, _| palette(b'K'), false);
    }
    for &(ex, ey, _) in &s.eyes {
        match kind {
            1 => {
                p.ellipse((ex, ey), l * 1.08, l * 0.82, palette(b'S'), true, 1.0);
                p.ellipse((ex - l * 0.35, ey - l * 0.3), l * 0.28, l * 0.14, palette(b'H'), false, 0.55);
            }
            2 => {
                p.ellipse((ex, ey), l, l, palette(b'u'), false, 0.25);
                p.ring((ex, ey), l, (l * 0.2).max(1.4), palette(b'K'));
            }
            _ => {
                let c = palette(b'R');
                let r = l * 0.55;
                p.poly(&[(ex - l * 1.0, ey - l * 0.1), (ex + l * 1.0, ey - l * 0.1), (ex, ey + l * 0.95)], |_, _| c, true);
                for sx in [-1.0, 1.0] {
                    p.disc((ex + sx * l * 0.47, ey - l * 0.25), r, c, true);
                }
                p.poly(&[(ex - l * 0.95, ey - l * 0.12), (ex + l * 0.95, ey - l * 0.12), (ex, ey + l * 0.88)], |_, _| c, false);
                p.ellipse((ex - l * 0.45, ey - l * 0.4), l * 0.2, l * 0.12, palette(b'H'), false, 0.7);
            }
        }
    }
}

fn head(p: &mut Pen, s: &Spots, kind: u8) {
    let (x, t, u) = (s.cx, s.top, s.u);
    match kind {
        1 => {
            let c = (x + u * 0.28, t + u * 0.06);
            let (a, b) = (u * 0.22, u * 0.13);
            p.poly(&[c, (c.0 - a, c.1 - b), (c.0 - a, c.1 + b)], |_, _| palette(b'M'), true);
            p.poly(&[c, (c.0 + a, c.1 + b), (c.0 + a, c.1 - b)], |_, _| palette(b'M'), true);
            p.disc(c, u * 0.06, palette(b'm'), true);
        }
        2 => {
            let apex = (x + u * 0.04, t - u * 0.55);
            let band = u * 0.14;
            p.poly(&[(x - u * 0.2, t + u * 0.1), (x + u * 0.2, t + u * 0.1), apex], move |_, py| {
                if (((py - apex.1) / band).floor() as i32).rem_euclid(2) == 0 { palette(b'Y') } else { palette(b'M') }
            }, true);
            p.disc(apex, u * 0.07, palette(b'H'), true);
        }
        3 => {
            for i in [-1.0, 0.0, 1.0] {
                let bx = x + i * u * 0.22;
                p.poly(&[(bx - u * 0.1, t), (bx + u * 0.1, t), (bx, t - u * 0.27)], |_, _| palette(b'Y'), true);
                p.disc((bx, t - u * 0.27), u * 0.03, palette(b'H'), true);
            }
            p.rbox((x - u * 0.32, t - u * 0.05, x + u * 0.32, t + u * 0.1), u * 0.02, |_, _| palette(b'Y'), true);
            p.disc((x, t + u * 0.025), u * 0.045, palette(b'R'), true);
        }
        4 => {
            let (cy, rx, ry, cut) = (t + u * 0.24, u * 0.55, u * 0.46, t + u * 0.24);
            p.fill((x - rx, cy - ry, x + rx, cut), |px, py| {
                let e = ((((px - x) / rx).powi(2) + ((py - cy) / ry).powi(2)).sqrt() - 1.0) * ry;
                e.max(py - cut)
            }, |_, _| palette(b'U'), true, 1.0);
            p.rbox((x - rx * 1.02, t + u * 0.12, x + rx * 1.02, t + u * 0.27), u * 0.05, |_, _| palette(b'B'), true);
            p.disc((x, t - u * 0.22), u * 0.1, palette(b'H'), true);
        }
        5 => {
            p.ellipse((x, t + u * 0.12), u * 0.78, u * 0.12, palette(b'v'), true, 1.0);
            let apex = (x + u * 0.32, t - u * 0.88);
            p.poly(&[(x - u * 0.33, t + u * 0.1), (x + u * 0.33, t + u * 0.1), (x + u * 0.12, t - u * 0.45), apex, (x - u * 0.05, t - u * 0.4)], |_, _| palette(b'v'), true);
            p.poly(&[(x - u * 0.31, t + u * 0.04), (x + u * 0.31, t + u * 0.04), (x + u * 0.27, t - u * 0.06), (x - u * 0.27, t - u * 0.06)], |_, _| palette(b'Y'), false);
        }
        6 => {
            let colors = [b'P', b'Y', b'M', b'H', b'u'];
            for i in 0..8 {
                let k = i as f32 / 7.0 * 2.0 - 1.0;
                let c = (x + k * u * 0.48, t + u * 0.1 + k * k * u * 0.1);
                if i % 2 == 1 {
                    p.ellipse((c.0, c.1 + u * 0.06), u * 0.07, u * 0.035, palette(b'L'), true, 1.0);
                }
                let col = palette(colors[i % colors.len()]);
                for j in 0..5 {
                    let a = j as f32 / 5.0 * std::f32::consts::TAU;
                    p.disc((c.0 + a.cos() * u * 0.05, c.1 + a.sin() * u * 0.05), u * 0.045, col, true);
                }
                p.disc(c, u * 0.035, palette(b'O'), false);
            }
        }
        7 => {
            p.ellipse((x, t + u * 0.13), u * 0.84, u * 0.13, palette(b'b'), true, 1.0);
            p.rbox((x - u * 0.34, t - u * 0.36, x + u * 0.34, t + u * 0.14), u * 0.12, |_, _| palette(b'b'), true);
            p.rbox((x - u * 0.34, t - u * 0.02, x + u * 0.34, t + u * 0.08), u * 0.02, |_, _| palette(b'h'), false);
            p.ellipse((x, t - u * 0.33), u * 0.1, u * 0.035, palette(b'h'), false, 0.8);
        }
        _ => {}
    }
}

/// Picture of a photo figure wearing `w`, fitting the box (premultiplied, for previews).
pub fn photo_picture(img: &RgbaImage, w: Wear, box_w: usize, box_h: usize) -> (usize, usize, Vec<u32>) {
    let d = dress_photo(img, w, true);
    let target = (box_h as f32).min(box_w as f32 * d.height() as f32 / d.width().max(1) as f32).max(8.0) as usize;
    let f = smooth_raw(&d, target);
    (f.w, f.h, f.px)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A plain figure: round head on a body.
    fn figure() -> RgbaImage {
        RgbaImage::from_fn(120, 300, |x, y| {
            let (fx, fy) = (x as f32, y as f32);
            let head = (fx - 60.0).hypot(fy - 50.0) < 40.0;
            let neck = (50.0..70.0).contains(&fx) && (85.0..110.0).contains(&fy);
            let body = (20.0..100.0).contains(&fx) && (105.0..300.0).contains(&fy);
            if head || neck || body { Rgba([240, 200, 160, 255]) } else { Rgba([0, 0, 0, 0]) }
        })
    }

    #[test]
    fn hats_get_room_and_everything_draws() {
        let img = figure();
        for head in 0..crate::look::HEADS.len() as u8 {
            for (neck, face) in [(1, 1), (2, 2), (3, 3), (4, 0), (5, 1)] {
                let out = dress_photo(&img, Wear { neck, head, face, coat: 0 }, true);
                assert!(out.height() >= img.height());
                let changed = out.pixels().zip(img.pixels()).filter(|(a, b)| a != b).count();
                assert!(out.height() > img.height() || changed > 50, "{head} {neck} {face}");
            }
        }
        assert_eq!(dress_photo(&img, Wear::default(), true), img);
    }

    #[test]
    #[ignore]
    fn dress_preview() {
        let dir = std::env::var("MPETS_PREVIEW").expect("MPETS_PREVIEW");
        let path = std::env::var("MPETS_PHOTO").ok();
        let img = path.and_then(|p| image::open(p).ok()).map(|i| i.to_rgba8()).unwrap_or_else(figure);
        let sets = [(1, 1, 1), (2, 2, 2), (3, 3, 3), (4, 4, 1), (5, 5, 2), (1, 6, 3), (4, 7, 2), (0, 0, 0)];
        let pics: Vec<_> = sets.iter().map(|&(neck, head, face)| photo_picture(&img, Wear { neck, head, face, coat: 0 }, 150, 220)).collect();
        let (cw, ch) = (160u32, 230u32);
        let mut sheet = RgbaImage::from_pixel(cw * pics.len() as u32, ch, Rgba([235, 235, 240, 255]));
        for (i, (w, h, px)) in pics.iter().enumerate() {
            for y in 0..*h {
                for x in 0..*w {
                    let c = px[y * w + x];
                    let a = (c >> 24) as f32 / 255.0;
                    let mix = |s: u32| (((c >> s) & 0xFF) as f32 + 235.0 * (1.0 - a)) as u8;
                    sheet.put_pixel(i as u32 * cw + 5 + x as u32, ch - *h as u32 - 5 + y as u32, Rgba([mix(16), mix(8), mix(0), 255]));
                }
            }
        }
        sheet.save(format!("{dir}/dress.png")).unwrap();
    }
}

/// What `dressed` draws over `plain` in pose `k`, in px of `plain`'s frame (may reach past it).
fn accessory_px(plain: &Character, dressed: &Character, k: Key) -> Vec<(i32, i32, u32)> {
    let (p, d) = (plain.drawn(k), dressed.drawn(k));
    // Both stand on their bottom row, centered.
    let (ox, oy) = ((d.w as i32 - p.w as i32) / 2, d.h as i32 - p.h as i32);
    let mut out = Vec::new();
    for y in 0..d.h as i32 {
        for x in 0..d.w as i32 {
            let c = d.get(x, y);
            let (px, py) = (x - ox, y - oy);
            if c != 0 && c != p.get(px, py) {
                out.push((px, py, c));
            }
        }
    }
    out
}

/// How far to move accessories `acc` so they sit where `drawn` has the figure that `plain`
/// draws round them (a sheet drawn over another figure, or off its template a little): the
/// small shift where the two shapes agree best near the accessories.
fn head_shift(acc: &[(i32, i32, u32)], plain: impl Fn(i32, i32) -> bool, drawn: impl Fn(i32, i32) -> bool) -> (i32, i32) {
    const REACH: i32 = 8;
    const MARGIN: i32 = 4;
    let Some(x0) = acc.iter().map(|p| p.0).min() else { return (0, 0) };
    let x1 = acc.iter().map(|p| p.0).max().unwrap_or(x0);
    let (y0, y1) = (acc.iter().map(|p| p.1).min().unwrap_or(0), acc.iter().map(|p| p.1).max().unwrap_or(0));
    let mut best = (i32::MIN, (0, 0));
    for dy in -REACH..=REACH {
        for dx in -REACH..=REACH {
            let mut score = 0;
            for y in y0 - MARGIN..=y1 + MARGIN {
                for x in x0 - MARGIN..=x1 + MARGIN {
                    let p = plain(x, y);
                    if p || drawn(x + dx, y + dy) {
                        score += if p == drawn(x + dx, y + dy) { 2 } else { -2 };
                    }
                }
            }
            // Ties go to the smallest move.
            let score = score - dx.abs() - dy.abs();
            if score > best.0 {
                best = (score, (dx, dy));
            }
        }
    }
    best.1
}

/// A pose sheet laid out like `plain.sheet()` with the accessories `dressed` wears over
/// `plain` drawn on, pose by pose. Cells grow where a hat or a scarf reaches past them.
pub fn dress_sheet(sheet: &RgbaImage, plain: &Character, dressed: &Character) -> RgbaImage {
    let layout = SheetLayout::of(sheet.width(), sheet.height());
    let (cols, rows) = layout.size();
    let (cw, ch) = (sheet.width() as i32 / cols as i32, sheet.height() as i32 / rows as i32);
    if cw == 0 || ch == 0 {
        return sheet.clone();
    }
    // Each pose's accessories in cell px: the plain pose stands on the bottom of its cell,
    // centered, moved to where the sheet has drawn its head.
    let cells: Vec<(Key, i32, i32)> = super::all_keys().into_iter().filter_map(|k| layout.cell(k).map(|(c, r)| (k, c as i32, r as i32))).collect();
    let layers: Vec<Vec<(i32, i32, u32)>> = cells
        .iter()
        .map(|&(k, col, row)| {
            let p = plain.drawn(k);
            let (x0, y0) = ((cw - p.w as i32) / 2, ch - p.h as i32);
            let acc: Vec<(i32, i32, u32)> = accessory_px(plain, dressed, k).into_iter().map(|(x, y, c)| (x0 + x, y0 + y, c)).collect();
            let (sx, sy) = (col * cw, row * ch);
            let drawn = |x: i32, y: i32| x >= 0 && y >= 0 && x < cw && y < ch && sheet.get_pixel((sx + x) as u32, (sy + y) as u32)[3] > 0;
            let (dx, dy) = head_shift(&acc, |x, y| p.get(x - x0, y - y0) != 0, drawn);
            acc.into_iter().map(|(x, y, c)| (x + dx, y + dy, c)).collect()
        })
        .collect();
    let all = layers.iter().flatten();
    let top = all.clone().map(|p| -p.1).max().unwrap_or(0).max(0);
    let side = all.map(|p| (-p.0).max(p.0 - cw + 1)).max().unwrap_or(0).max(0);
    let (nw, nh) = (cw + 2 * side, ch + top);
    let mut out = RgbaImage::new((nw * cols as i32) as u32, (nh * rows as i32) as u32);
    for (&(_, col, row), layer) in cells.iter().zip(&layers) {
        let (sx, sy) = (col * cw, row * ch);
        let (dx, dy) = (col * nw + side, row * nh + top);
        let cell = image::imageops::crop_imm(sheet, sx as u32, sy as u32, cw as u32, ch as u32).to_image();
        image::imageops::overlay(&mut out, &cell, dx as i64, dy as i64);
        for &(x, y, c) in layer {
            let (x, y) = (dx + x, dy + y);
            if x >= 0 && y >= 0 && (x as u32) < out.width() && (y as u32) < out.height() {
                out.put_pixel(x as u32, y as u32, Rgba(crate::mods::art::unpremultiply(c)));
            }
        }
    }
    out
}

#[cfg(test)]
mod sheet_preview {
    use super::*;
    use crate::look::Look;
    use crate::voxel::Species;

    #[test]
    fn accessories_are_drawn_over_a_pose_sheet() {
        for sp in [Species::Cat, Species::Dog] {
            let sheet = Character::animal_2d(sp, 1, Wear::default()).sheet().unwrap();
            let plain = Character::animal_with_sheet(sp, 1, Wear::default(), &sheet);
            let hat = Character::animal_with_sheet(sp, 1, Wear { head: 5, ..Wear::default() }, &sheet);
            let (a, b) = (plain.frame(Key::Stand), hat.frame(Key::Stand));
            assert!(b.h > a.h, "{sp:?}: the witch hat stands above the head");
            assert!(b.px.iter().filter(|&&c| c != 0).count() > a.px.iter().filter(|&&c| c != 0).count());
        }
        let look = Look::for_gender(false);
        let sheet = Character::person(1, &look).sheet().unwrap();
        let plain = Character::person_with_sheet(1, &look, &sheet);
        let glasses = Character::person_with_sheet(1, &Look { glasses: true, outfit: 5, ..look }, &sheet);
        assert_ne!(plain.frame(Key::Stand).px, glasses.frame(Key::Stand).px);
        // Clothes stay the sheet's own: only the glasses are added.
        let changed = plain.frame(Key::Stand).px.iter().zip(&glasses.frame(Key::Stand).px).filter(|(a, b)| a != b).count();
        assert!(changed < 20, "{changed}");
    }

    /// Writes each built-in sheet with every accessory on it:
    /// `MPETS_PREVIEW=dir cargo test dressed_sheet_preview -- --ignored`
    #[test]
    #[ignore]
    fn dressed_sheet_preview() {
        let dir = std::env::var("MPETS_PREVIEW").expect("MPETS_PREVIEW");
        for sp in Species::ALL {
            let wear = Wear { neck: 4, head: 5, face: 3, coat: 0 };
            let plain = Character::animal_voxel(sp, 1, Wear::default());
            let dressed = Character::animal_voxel(sp, 1, wear);
            let sheet = Character::animal_2d(sp, 1, Wear::default()).sheet().unwrap();
            dress_sheet(&sheet, &plain, &dressed).save(format!("{dir}/{sp:?}.png")).unwrap();
        }
        for female in [false, true] {
            let base = Look::for_gender(female);
            let look = Look { hat: 8, glasses: true, accessory: 4, ..base };
            let plain = Character::person(1, &base);
            let sheet = plain.sheet().unwrap();
            dress_sheet(&sheet, &plain, &Character::person(1, &look)).save(format!("{dir}/person_{female}.png")).unwrap();
        }
    }
}
