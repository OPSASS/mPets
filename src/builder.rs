use std::collections::VecDeque;
use std::path::{Path, PathBuf};

use image::{imageops, Rgba, RgbaImage};

use crate::character::kmeans;

const MAX_DIM: u32 = 720;

/// Loads a user image, removes the background, crops it and saves a transparent PNG.
/// Runs once per import on a background thread.
pub fn import(src: &Path, out_dir: &Path) -> Result<PathBuf, String> {
    let img = image::open(src)
        .map_err(|e| format!("Không đọc được ảnh: {e}"))?
        .to_rgba8();
    let (w0, h0) = img.dimensions();
    let k = (MAX_DIM as f32 / w0.max(h0) as f32).min(1.0);
    let img = if k < 1.0 {
        let (w, h) = (((w0 as f32 * k) as u32).max(1), ((h0 as f32 * k) as u32).max(1));
        imageops::resize(&img, w, h, imageops::FilterType::Triangle)
    } else {
        img
    };
    let cutout = cut_out(&img)?;
    std::fs::create_dir_all(out_dir).map_err(|e| e.to_string())?;
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let path = out_dir.join(format!("character_{stamp}.png"));
    cutout.save(&path).map_err(|e| format!("Không lưu được nhân vật: {e}"))?;
    Ok(path)
}

/// Number of views in a turnaround sheet: front, right side, back, left side.
pub const SHEET_VIEWS: usize = 4;

/// Path of view `i` of an imported turnaround sheet, given the path of view 0.
pub fn view_path(first: &Path, i: usize) -> PathBuf {
    let s = first.to_string_lossy();
    PathBuf::from(s.replacen("_v0.png", &format!("_v{i}.png"), 1))
}

/// Imports a 4-view turnaround sheet: splits it into the views, removes the background of
/// each and saves them as `..._v0.png` .. `..._v3.png`. Returns the path of view 0.
pub fn import_sheet(src: &Path, out_dir: &Path) -> Result<PathBuf, String> {
    let img = image::open(src).map_err(|e| format!("Không đọc được ảnh: {e}"))?.to_rgba8();
    let (w0, h0) = img.dimensions();
    let k = (MAX_DIM as f32 / h0 as f32).min(MAX_DIM as f32 * SHEET_VIEWS as f32 / w0 as f32).min(1.0);
    let img = if k < 1.0 {
        imageops::resize(&img, ((w0 as f32 * k) as u32).max(1), ((h0 as f32 * k) as u32).max(1), imageops::FilterType::Triangle)
    } else {
        img
    };
    let spans = split_views(&img);
    let views: Vec<RgbaImage> = spans
        .iter()
        .map(|&(x0, x1)| cut_out(&imageops::crop_imm(&img, x0, 0, x1 - x0, img.height()).to_image()))
        .collect::<Result<_, _>>()?;
    // Same height for every view, so the figure keeps its size while turning.
    let h = views[0].height();
    std::fs::create_dir_all(out_dir).map_err(|e| e.to_string())?;
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let first = out_dir.join(format!("character_{stamp}_v0.png"));
    for (i, v) in views.iter().enumerate() {
        let v = if v.height() != h {
            let w = ((v.width() as f32 * h as f32 / v.height() as f32) as u32).max(1);
            imageops::resize(v, w, h, imageops::FilterType::Triangle)
        } else {
            v.clone()
        };
        v.save(view_path(&first, i)).map_err(|e| format!("Không lưu được nhân vật: {e}"))?;
    }
    Ok(first)
}

/// Column ranges of the views in a sheet: the widest runs of non-background columns,
/// or equal slices when the views touch.
fn split_views(img: &RgbaImage) -> Vec<(u32, u32)> {
    let (w, h) = img.dimensions();
    let corners = [img.get_pixel(0, 0), img.get_pixel(w - 1, 0), img.get_pixel(0, h - 1), img.get_pixel(w - 1, h - 1)];
    let bg: [i32; 3] = std::array::from_fn(|c| corners.iter().map(|p| p[c] as i32).sum::<i32>() / 4);
    let ink = |x: u32| {
        (0..h).step_by(2).any(|y| {
            let p = img.get_pixel(x, y);
            p[3] > 40 && (0..3).map(|c| (p[c] as i32 - bg[c]).abs()).sum::<i32>() > 60
        })
    };
    let mut runs: Vec<(u32, u32)> = Vec::new();
    let mut start = None;
    for x in 0..=w {
        let on = x < w && ink(x);
        match (on, start) {
            (true, None) => start = Some(x),
            (false, Some(s)) => {
                runs.push((s, x));
                start = None;
            }
            _ => {}
        }
    }
    // Join runs split by tiny gaps (thin parts like tails), then drop specks.
    let gap = (w / 120).max(2);
    let mut joined: Vec<(u32, u32)> = Vec::new();
    for r in runs {
        match joined.last_mut() {
            Some(l) if r.0 - l.1 <= gap => l.1 = r.1,
            _ => joined.push(r),
        }
    }
    joined.retain(|r| r.1 - r.0 >= w / 40);
    if joined.len() >= SHEET_VIEWS {
        joined.sort_by_key(|r| std::cmp::Reverse(r.1 - r.0));
        joined.truncate(SHEET_VIEWS);
        joined.sort_by_key(|r| r.0);
        let pad = gap * 2;
        return joined.into_iter().map(|(a, b)| (a.saturating_sub(pad), (b + pad).min(w))).collect();
    }
    let n = SHEET_VIEWS as u32;
    (0..n).map(|i| (w * i / n, w * (i + 1) / n)).collect()
}

pub fn cut_out(img: &RgbaImage) -> Result<RgbaImage, String> {
    let (w, h) = (img.width() as usize, img.height() as usize);
    let n = w * h;
    let see_through = img.pixels().filter(|p| p[3] < 200).count();
    let mut mask: Vec<u8> = if see_through > n / 50 {
        img.pixels().map(|p| p[3]).collect()
    } else {
        remove_background(img)
    };
    keep_main_parts(&mut mask, w, h);

    let fg = mask.iter().filter(|&&a| a >= 128).count();
    if fg < n / 200 || fg > n * 97 / 100 {
        return Err("Không tách được nhân vật khỏi nền.\n\
             Mẹo: dùng ảnh nền trơn (tường, phông một màu), hoặc xoá nền trước \
             (Windows Paint / Photos có nút \"Remove background\") rồi chọn file PNG."
            .into());
    }

    // Crop tightly to the character.
    let (mut x0, mut y0, mut x1, mut y1) = (w, h, 0, 0);
    for y in 0..h {
        for x in 0..w {
            if mask[y * w + x] >= 16 {
                x0 = x0.min(x);
                y0 = y0.min(y);
                x1 = x1.max(x);
                y1 = y1.max(y);
            }
        }
    }
    let (cw, chh) = (x1 - x0 + 1, y1 - y0 + 1);
    let mut out = RgbaImage::new(cw as u32, chh as u32);
    for y in 0..chh {
        for x in 0..cw {
            let p = img.get_pixel((x0 + x) as u32, (y0 + y) as u32);
            let a = mask[(y0 + y) * w + x0 + x].min(p[3]);
            out.put_pixel(x as u32, y as u32, Rgba([p[0], p[1], p[2], a]));
        }
    }
    Ok(out)
}

fn rgb(p: &Rgba<u8>) -> [f32; 3] {
    [p[0] as f32, p[1] as f32, p[2] as f32]
}

/// Perceptually weighted color distance, roughly 0..255.
fn dist(a: [f32; 3], b: [f32; 3]) -> f32 {
    let (dr, dg, db) = (a[0] - b[0], a[1] - b[1], a[2] - b[2]);
    ((2.0 * dr * dr + 4.0 * dg * dg + 3.0 * db * db) / 9.0).sqrt()
}

/// Background removal without ML: learns background colors from the border
/// (3-cluster k-means, handles two-tone/gradient backgrounds), flood-fills inward,
/// then clears enclosed background holes (e.g. the gap between arm and body).
fn remove_background(img: &RgbaImage) -> Vec<u8> {
    let (w, h) = (img.width() as usize, img.height() as usize);
    let px: Vec<[f32; 3]> = img.pixels().map(rgb).collect();

    // 1. Sample background colors from a 2px border strip.
    let mut border_idx = Vec::new();
    for y in 0..h {
        for x in 0..w {
            if x < 2 || y < 2 || x + 2 >= w || y + 2 >= h {
                border_idx.push(y * w + x);
            }
        }
    }
    let samples: Vec<[f32; 3]> = border_idx.iter().map(|&i| px[i]).collect();
    let bg = kmeans(&samples, 3, 10);
    let d_bg = |c: [f32; 3]| bg.iter().map(|m| dist(*m, c)).fold(f32::MAX, f32::min);

    let mut bd: Vec<f32> = samples.iter().map(|&c| d_bg(c)).collect();
    bd.sort_by(f32::total_cmp);
    let p90 = bd[bd.len() * 9 / 10];
    let t = (p90 * 2.0 + 20.0).clamp(28.0, 80.0);

    let dbg: Vec<f32> = px.iter().map(|&c| d_bg(c)).collect();

    // 2. Flood-fill from the border.
    let mut is_bg = vec![false; w * h];
    let mut q = VecDeque::new();
    for &i in &border_idx {
        if dbg[i] < t && !is_bg[i] {
            is_bg[i] = true;
            q.push_back(i);
        }
    }
    while let Some(i) = q.pop_front() {
        let (x, y) = (i % w, i / w);
        for (nx, ny) in neighbours4(x, y, w, h) {
            let j = ny * w + nx;
            if is_bg[j] {
                continue;
            }
            let ok = dbg[j] < t || (dist(px[j], px[i]) < 8.0 && dbg[j] < t * 1.8);
            if ok {
                is_bg[j] = true;
                q.push_back(j);
            }
        }
    }

    // 3. Enclosed background holes: large regions very close to the background color.
    let mut seen = vec![false; w * h];
    let min_hole = (w * h / 1000).max(12);
    for start in 0..w * h {
        if is_bg[start] || seen[start] || dbg[start] >= t * 0.6 {
            continue;
        }
        let mut comp = vec![start];
        seen[start] = true;
        let mut k = 0;
        while k < comp.len() {
            let i = comp[k];
            k += 1;
            for (nx, ny) in neighbours4(i % w, i / w, w, h) {
                let j = ny * w + nx;
                if !seen[j] && !is_bg[j] && dbg[j] < t * 0.6 {
                    seen[j] = true;
                    comp.push(j);
                }
            }
        }
        if comp.len() >= min_hole {
            for i in comp {
                is_bg[i] = true;
            }
        }
    }

    // 4. Mask: erode 1px to drop the background halo, then feather edges with a 3x3 blur.
    let mut hard = vec![0u8; w * h];
    for y in 0..h {
        for x in 0..w {
            let i = y * w + x;
            if !is_bg[i] && neighbours4(x, y, w, h).all(|(nx, ny)| !is_bg[ny * w + nx]) {
                hard[i] = 255;
            }
        }
    }
    let mut soft = vec![0u8; w * h];
    for y in 0..h {
        for x in 0..w {
            let (mut s, mut c) = (0u32, 0u32);
            for yy in y.saturating_sub(1)..(y + 2).min(h) {
                for xx in x.saturating_sub(1)..(x + 2).min(w) {
                    s += hard[yy * w + xx] as u32;
                    c += 1;
                }
            }
            soft[y * w + x] = (s / c) as u8;
        }
    }
    soft
}

fn neighbours4(x: usize, y: usize, w: usize, h: usize) -> impl Iterator<Item = (usize, usize)> {
    let mut v = [(usize::MAX, 0); 4];
    let mut n = 0;
    if x > 0 {
        v[n] = (x - 1, y);
        n += 1;
    }
    if x + 1 < w {
        v[n] = (x + 1, y);
        n += 1;
    }
    if y > 0 {
        v[n] = (x, y - 1);
        n += 1;
    }
    if y + 1 < h {
        v[n] = (x, y + 1);
        n += 1;
    }
    v.into_iter().take(n)
}

/// Keeps large foreground regions (>= 8% of the largest) and drops noise specks.
fn keep_main_parts(mask: &mut [u8], w: usize, h: usize) {
    let mut label = vec![0u32; w * h];
    let mut sizes = vec![0usize];
    for start in 0..w * h {
        if mask[start] < 128 || label[start] != 0 {
            continue;
        }
        let id = sizes.len() as u32;
        let mut stack = vec![start];
        label[start] = id;
        let mut count = 0;
        while let Some(i) = stack.pop() {
            count += 1;
            let (x, y) = ((i % w) as i64, (i / w) as i64);
            for dy in -1..=1i64 {
                for dx in -1..=1i64 {
                    let (nx, ny) = (x + dx, y + dy);
                    if nx < 0 || ny < 0 || nx >= w as i64 || ny >= h as i64 {
                        continue;
                    }
                    let j = ny as usize * w + nx as usize;
                    if mask[j] >= 128 && label[j] == 0 {
                        label[j] = id;
                        stack.push(j);
                    }
                }
            }
        }
        sizes.push(count);
    }
    let biggest = sizes.iter().copied().max().unwrap_or(0);
    if biggest == 0 {
        return;
    }
    // Soft edge pixels (<128) follow the neighbouring region; pixels of small regions are cleared.
    let keep: Vec<bool> = sizes.iter().map(|&s| s * 100 >= biggest * 8).collect();
    let snapshot = label.clone();
    for i in 0..w * h {
        let l = snapshot[i];
        if l != 0 {
            if !keep[l as usize] {
                mask[i] = 0;
            }
        } else if mask[i] > 0 {
            let (x, y) = (i % w, i / w);
            let near_kept = neighbours4(x, y, w, h).any(|(nx, ny)| {
                let l = snapshot[ny * w + nx];
                l != 0 && keep[l as usize]
            });
            if !near_kept {
                mask[i] = 0;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn removes_plain_background_and_enclosed_hole() {
        // Light blue background, red rectangular "person" with a background hole in the middle.
        let mut img = RgbaImage::from_pixel(120, 200, Rgba([180, 220, 240, 255]));
        for y in 30..190 {
            for x in 40..80 {
                img.put_pixel(x, y, Rgba([200, 40, 40, 255]));
            }
        }
        for y in 80..120 {
            for x in 52..68 {
                img.put_pixel(x, y, Rgba([180, 220, 240, 255]));
            }
        }
        let out = cut_out(&img).unwrap();
        assert!((38..=42).contains(&out.width()), "w={}", out.width());
        assert!((158..=162).contains(&out.height()), "h={}", out.height());
        // hole center must be transparent
        let hole = out.get_pixel(out.width() / 2, out.height() * 4 / 10 + 5);
        assert_eq!(hole[3], 0);
        // body must be solid
        assert_eq!(out.get_pixel(5, out.height() - 10)[3], 255);
    }

    #[test]
    fn rejects_image_without_background() {
        let mut img = RgbaImage::new(100, 100);
        for (x, y, p) in img.enumerate_pixels_mut() {
            *p = Rgba([(x * 2) as u8, (y * 2) as u8, ((x * y) % 255) as u8, 255]);
        }
        assert!(cut_out(&img).is_err());
    }

    #[test]
    fn a_turnaround_sheet_splits_into_its_four_views() {
        let mut img = RgbaImage::from_pixel(800, 300, Rgba([255, 255, 255, 255]));
        for (i, x0) in [40u32, 230, 420, 610].into_iter().enumerate() {
            for y in 40..260 {
                for x in x0..x0 + 120 + i as u32 * 10 {
                    img.put_pixel(x, y, Rgba([200, 90, 60, 255]));
                }
            }
        }
        let spans = split_views(&img);
        assert_eq!(spans.len(), SHEET_VIEWS);
        for (s, x0) in spans.iter().zip([40u32, 230, 420, 610]) {
            assert!(s.0 <= x0 && s.1 >= x0 + 120, "{s:?}");
        }
        // Touching views fall back to equal slices.
        let solid = RgbaImage::from_pixel(400, 100, Rgba([10, 10, 10, 255]));
        assert_eq!(split_views(&solid).len(), SHEET_VIEWS);
        assert_eq!(view_path(Path::new("a/character_1_v0.png"), 3), PathBuf::from("a/character_1_v3.png"));
    }
}
