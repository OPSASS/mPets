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

/// Most views a turnaround sheet can have (8: every 45 degrees); 4 is the small layout.
pub const MAX_VIEWS: usize = 8;

/// Path of view `i` of an imported turnaround sheet, given the path of view 0.
pub fn view_path(first: &Path, i: usize) -> PathBuf {
    let s = first.to_string_lossy();
    PathBuf::from(s.replacen("_v0.png", &format!("_v{i}.png"), 1))
}

/// The saved views of an imported sheet (4 or 8), in sheet order.
pub fn sheet_views(first: &Path) -> Vec<PathBuf> {
    (0..MAX_VIEWS).map(|i| view_path(first, i)).take_while(|p| p.exists()).collect()
}

/// Imports a turnaround sheet: 4 views in a row (front, right, back, left) or 8 views in two
/// rows of four (front, front-right, right, back-right / back, back-left, left, front-left).
/// Splits it, removes the background of each view and saves them as `..._v0.png` onwards.
/// Returns the path of view 0.
pub fn import_sheet(src: &Path, out_dir: &Path) -> Result<PathBuf, String> {
    let img = image::open(src).map_err(|e| format!("Không đọc được ảnh: {e}"))?.to_rgba8();
    let (w0, h0) = img.dimensions();
    // Each view keeps up to MAX_DIM pixels of height.
    let k = (MAX_DIM as f32 * 2.0 / h0 as f32).min(MAX_DIM as f32 * 4.0 / w0 as f32).min(1.0);
    let img = if k < 1.0 {
        imageops::resize(&img, ((w0 as f32 * k) as u32).max(1), ((h0 as f32 * k) as u32).max(1), imageops::FilterType::Triangle)
    } else {
        img
    };
    let cells = split_sheet(&img);
    let views: Vec<RgbaImage> = cells
        .iter()
        .map(|&(x0, y0, x1, y1)| cut_out(&imageops::crop_imm(&img, x0, y0, x1 - x0, y1 - y0).to_image()))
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

/// Background colour of a sheet (average of its corners) and an "is this pixel drawn" test.
fn inked(img: &RgbaImage) -> impl Fn(u32, u32) -> bool + '_ {
    let (w, h) = img.dimensions();
    let corners = [img.get_pixel(0, 0), img.get_pixel(w - 1, 0), img.get_pixel(0, h - 1), img.get_pixel(w - 1, h - 1)];
    let bg: [i32; 3] = std::array::from_fn(|c| corners.iter().map(|p| p[c] as i32).sum::<i32>() / 4);
    move |x, y| {
        let p = img.get_pixel(x, y);
        p[3] > 40 && (0..3).map(|c| (p[c] as i32 - bg[c]).abs()).sum::<i32>() > 60
    }
}

/// Runs of `true` in `0..n`, joining gaps up to `gap` and dropping runs shorter than `min`.
fn runs(n: u32, gap: u32, min: u32, on: impl Fn(u32) -> bool) -> Vec<(u32, u32)> {
    let mut out: Vec<(u32, u32)> = Vec::new();
    let mut start = None;
    for i in 0..=n {
        match (i < n && on(i), start) {
            (true, None) => start = Some(i),
            (false, Some(s)) => {
                match out.last_mut() {
                    Some(l) if s - l.1 <= gap => l.1 = i,
                    _ => out.push((s, i)),
                }
                start = None;
            }
            _ => {}
        }
    }
    out.retain(|r| r.1 - r.0 >= min);
    out
}

/// The `n` widest runs, back in left-to-right order, padded a little.
fn widest(mut r: Vec<(u32, u32)>, n: usize, pad: u32, limit: u32) -> Vec<(u32, u32)> {
    r.sort_by_key(|x| std::cmp::Reverse(x.1 - x.0));
    r.truncate(n);
    r.sort_by_key(|x| x.0);
    r.into_iter().map(|(a, b)| (a.saturating_sub(pad), (b + pad).min(limit))).collect()
}

/// Whether the image is a turnaround sheet (4 or 8 separate figures) rather than one figure,
/// so a sheet imported from the 2D tab still becomes a turning character.
pub fn is_sheet(src: &Path) -> bool {
    let Ok(img) = image::open(src) else { return false };
    let img = img.to_rgba8();
    let (w, h) = img.dimensions();
    let k = (480.0 / w.max(h) as f32).min(1.0);
    let img = if k < 1.0 { imageops::resize(&img, ((w as f32 * k) as u32).max(1), ((h as f32 * k) as u32).max(1), imageops::FilterType::Triangle) } else { img };
    find_views(&img).is_some()
}

/// Whether the image is a whole pose sheet (a dozen or more rows of figures) rather than one
/// figure or a turnaround, so a pose sheet picked in the photo tab is still read as one.
pub fn is_pose_sheet(src: &Path) -> bool {
    let Ok(img) = image::open(src) else { return false };
    let img = img.to_rgba8();
    let (w, h) = img.dimensions();
    let k = (800.0 / w.max(h) as f32).min(1.0);
    let img = if k < 1.0 { imageops::resize(&img, ((w as f32 * k) as u32).max(1), ((h as f32 * k) as u32).max(1), imageops::FilterType::Triangle) } else { img };
    let (w, h) = img.dimensions();
    let ink = inked(&img);
    let rows: Vec<usize> = (0..h).map(|y| (0..w).filter(|&x| ink(x, y)).count()).collect();
    figure_rows(&rows).len() >= 12
}

/// Cells (x0, y0, x1, y1) of the views in a sheet, in reading order; equal slices when the
/// views touch.
fn split_sheet(img: &RgbaImage) -> Vec<(u32, u32, u32, u32)> {
    let (w, h) = img.dimensions();
    find_views(img).unwrap_or_else(|| (0..4u32).map(|i| (w * i / 4, 0, w * (i + 1) / 4, h)).collect())
}

/// Separate views found in a sheet: two rows of four, one row of eight, or one row of four.
fn find_views(img: &RgbaImage) -> Option<Vec<(u32, u32, u32, u32)>> {
    let (w, h) = img.dimensions();
    let ink = inked(img);
    let gap = (w / 120).max(2);
    let cols = |y0: u32, y1: u32| runs(w, gap, w / 40, |x| (y0..y1).step_by(2).any(|y| ink(x, y)));
    let rows = runs(h, (h / 60).max(2), h / 8, |y| (0..w).step_by(2).any(|x| ink(x, y)));
    if rows.len() >= 2 {
        let bands = widest(rows, 2, gap, h);
        let per: Vec<Vec<(u32, u32)>> = bands.iter().map(|&(a, b)| cols(a, b)).collect();
        if per.iter().all(|c| c.len() >= 4) {
            return Some(
                bands
                    .iter()
                    .zip(per)
                    .flat_map(|(&(y0, y1), c)| widest(c, 4, gap * 2, w).into_iter().map(move |(x0, x1)| (x0, y0, x1, y1)))
                    .collect(),
            );
        }
    }
    let c = cols(0, h);
    [8, 4].into_iter().find(|&n| c.len() >= n).map(|n| widest(c, n, gap * 2, w).into_iter().map(|(x0, x1)| (x0, 0, x1, h)).collect())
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
        let tool = if cfg!(windows) { "Windows Paint / Photos có nút \"Remove background\"" } else { "Xem trước (Preview) có mục \"Xoá nền\"" };
        return Err(format!(
            "Không tách được nhân vật khỏi nền.\n\
             Mẹo: dùng ảnh nền trơn (tường, phông một màu), hoặc xoá nền trước \
             ({tool}) rồi chọn file PNG."
        ));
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

/// Biggest side a picture of a whole pose sheet is worked on at.
const POSE_SHEET_MAX: u32 = 2400;

/// Reads a picture of a whole pose sheet (redrawn by an AI over `template`, at any size, on a
/// plain background) into a sheet laid out exactly like `template`.
pub fn import_pose_sheet(src: &Path, template: &RgbaImage) -> Result<RgbaImage, String> {
    let img = image::open(src).map_err(|e| format!("Không đọc được ảnh: {e}"))?.to_rgba8();
    let (w0, h0) = img.dimensions();
    let k = (POSE_SHEET_MAX as f32 / w0.max(h0) as f32).min(1.0);
    let img = if k < 1.0 { imageops::resize(&img, ((w0 as f32 * k) as u32).max(1), ((h0 as f32 * k) as u32).max(1), imageops::FilterType::Triangle) } else { img };
    pose_sheet_from(&img, template)
}

/// A box (x0, y0, x1, y1) in px, ends excluded.
type Bounds = (usize, usize, usize, usize);

/// The tight box of the pixels `on` inside (x0, y0)..(x1, y1).
fn box_of(x0: usize, y0: usize, x1: usize, y1: usize, on: &dyn Fn(usize, usize) -> bool) -> Option<Bounds> {
    let (mut a, mut b, mut c, mut d) = (usize::MAX, usize::MAX, 0, 0);
    for y in y0..y1 {
        for x in x0..x1 {
            if on(x, y) {
                (a, b, c, d) = (a.min(x), b.min(y), c.max(x + 1), d.max(y + 1));
            }
        }
    }
    (c > a).then_some((a, b, c, d))
}

/// The rows of figures on a picture, top to bottom, from how much ink each line of px holds:
/// specks dropped, and a band about twice as tall as the others split where it is thinnest.
fn figure_rows(ink: &[usize]) -> Vec<(usize, usize)> {
    let h = ink.len();
    let mut bands: Vec<(usize, usize)> = runs(h as u32, (h as u32 / 1000).max(1), 1, |y| ink[y as usize] > 0).into_iter().map(|(a, b)| (a as usize, b as usize)).collect();
    let typical = |b: &[(usize, usize)]| {
        let mut t: Vec<usize> = b.iter().map(|r| r.1 - r.0).collect();
        t.sort_unstable();
        t.get(t.len() / 2).copied().unwrap_or(0)
    };
    let med = typical(&bands);
    bands.retain(|r| (r.1 - r.0) * 4 >= med);
    let med = typical(&bands);
    let mut out = Vec::new();
    while let Some((a, b)) = bands.first().copied() {
        bands.remove(0);
        if med > 0 && (b - a) * 10 > med * 18 {
            if let Some(cut) = (a + med / 2..b - med / 2).min_by_key(|&y| ink[y]) {
                let top = (a..cut).rposition(|y| ink[y] > 0).map(|i| a + i + 1);
                let low = (cut..b).position(|y| ink[y] > 0).map(|i| cut + i);
                if let (Some(top), Some(low)) = (top, low) {
                    bands.insert(0, (low, b));
                    bands.insert(0, (a, top));
                    continue;
                }
            }
        }
        out.push((a, b));
    }
    out
}

/// Pairs rows of the template (by their pose counts `t`) with rows found on a picture (`a`),
/// in order, letting either side skip a row the other has not got. Of equally good pairings
/// the one skipping rows further down wins, as an AI drawing a sheet strays more as it goes.
fn align_rows(t: &[usize], a: &[usize]) -> Vec<(usize, usize)> {
    const SKIP: f32 = 2.5;
    let (n, m) = (t.len(), a.len());
    let mut cost = vec![vec![0f32; m + 1]; n + 1];
    for i in 0..=n {
        for j in 0..=m {
            cost[i][j] = match (i, j) {
                (0, 0) => 0.0,
                (0, _) => cost[0][j - 1] + SKIP,
                (_, 0) => cost[i - 1][0] + SKIP,
                _ => (cost[i - 1][j - 1] + t[i - 1].abs_diff(a[j - 1]) as f32).min(cost[i - 1][j] + SKIP).min(cost[i][j - 1] + SKIP),
            };
        }
    }
    let (mut i, mut j, mut pairs) = (n, m, Vec::new());
    while i > 0 && j > 0 {
        if cost[i][j] == cost[i - 1][j] + SKIP {
            i -= 1;
        } else if cost[i][j] == cost[i][j - 1] + SKIP {
            j -= 1;
        } else {
            pairs.push((i - 1, j - 1));
            (i, j) = (i - 1, j - 1);
        }
    }
    pairs.reverse();
    pairs
}

fn median(mut v: Vec<f32>) -> Option<f32> {
    v.sort_by(f32::total_cmp);
    v.get(v.len() / 2).copied()
}

/// Turns a picture of a whole pose sheet into a sheet laid out exactly like `template`. The
/// rows of figures and the figures in each row are found on the picture itself, so uneven
/// spacing, a missing row or a row with a pose too many or too few do not shift the others;
/// each pose is shrunk by the same factor as all the others and put where the template has it.
/// A pose missing from the picture takes the nearest one drawn in its row, or the standing pose
/// when its whole row is missing, so the built-in figure never shows through.
fn pose_sheet_from(img: &RgbaImage, template: &RgbaImage) -> Result<RgbaImage, String> {
    use crate::character::{SheetLayout, KEY_COUNT};
    let (w, h) = (img.width() as usize, img.height() as usize);
    let see_through = img.pixels().filter(|p| p[3] < 200).count() > w * h / 50;
    let mask: Vec<u8> = if see_through { img.pixels().map(|p| p[3]).collect() } else { remove_background(img) };
    let on = |x: usize, y: usize| mask[y * w + x] >= 128 && img.get_pixel(x as u32, y as u32)[3] >= 128;
    let lost = "Không thấy các dáng trên ảnh. Ảnh cần nền trơn một màu (trắng là tốt nhất) và đủ các hàng dáng như ảnh mẫu.";
    let unlike = "Bố cục ảnh khác xa ảnh mẫu. Cần giữ đúng các hàng như ảnh mẫu, mỗi hàng một tư thế, mỗi ô một dáng, có khoảng trắng quanh mỗi dáng.";

    let (tw, th) = (template.width() as usize, template.height() as usize);
    let layout = SheetLayout::of(tw as u32, th as u32);
    let (cols, rows) = layout.size();
    let (cw, ch) = (tw / cols, th / rows);
    let t_on = |x: usize, y: usize| template.get_pixel(x as u32, y as u32)[3] > 0;
    // Each template row: its poses' cell origins and drawings, left to right.
    let mut cells: Vec<(usize, usize)> = crate::character::all_keys().into_iter().filter_map(|k| layout.cell(k)).collect();
    cells.sort_by_key(|&(c, r)| (r, c));
    let mut trows: Vec<Vec<((usize, usize), Bounds)>> = vec![Vec::new(); rows];
    for (c, r) in cells {
        let (cx, cy) = (c * cw, r * ch);
        if let Some(b) = box_of(cx, cy, cx + cw, cy + ch, &t_on) {
            trows[r].push(((cx, cy), b));
        }
    }
    trows.retain(|r| !r.is_empty());

    let ink: Vec<usize> = (0..h).map(|y| (0..w).filter(|&x| on(x, y)).count()).collect();
    let bands = figure_rows(&ink);
    if bands.is_empty() {
        return Err(lost.into());
    }
    let figures: Vec<Vec<Bounds>> = bands
        .iter()
        .map(|&(y0, y1)| {
            let tall = ((y1 - y0) / 8).max(1) as u32;
            runs(w as u32, tall, tall, |x| (y0..y1).any(|y| on(x as usize, y))).into_iter().filter_map(|(a, b)| box_of(a as usize, y0, b as usize, y1, &on)).collect()
        })
        .collect();
    let pairs = align_rows(&trows.iter().map(Vec::len).collect::<Vec<_>>(), &figures.iter().map(Vec::len).collect::<Vec<_>>());
    if pairs.len() * 2 < trows.len() {
        return Err(unlike.into());
    }

    // Picture px per template px, and where across the picture a template x lands, learned
    // from the rows whose pose counts agree.
    let even: Vec<&(usize, usize)> = pairs.iter().filter(|(t, a)| trows[*t].len() == figures[*a].len()).collect();
    let used: Vec<&(usize, usize)> = if even.is_empty() { pairs.iter().collect() } else { even };
    let (mut ks, mut xs) = (Vec::new(), Vec::new());
    for &&(t, a) in &used {
        for ((_, tb), fb) in trows[t].iter().zip(&figures[a]) {
            ks.push((fb.3 - fb.1) as f32 / (tb.3 - tb.1) as f32);
            ks.push((fb.2 - fb.0) as f32 / (tb.2 - tb.0) as f32);
            xs.push(((tb.0 + tb.2) as f32 / 2.0, (fb.0 + fb.2) as f32 / 2.0));
        }
    }
    let k = median(ks).filter(|k| *k > 0.0).ok_or(unlike)?;
    let (mx, my) = (xs.iter().map(|p| p.0).sum::<f32>() / xs.len() as f32, xs.iter().map(|p| p.1).sum::<f32>() / xs.len() as f32);
    let var: f32 = xs.iter().map(|p| (p.0 - mx).powi(2)).sum();
    let slope = if var > 1.0 { xs.iter().map(|p| (p.0 - mx) * (p.1 - my)).sum::<f32>() / var } else { k };
    let to_ai = |x: f32| my + (x - mx) * slope;

    let mut out = RgbaImage::new(tw as u32, th as u32);
    let mut drawn: Vec<(usize, usize)> = Vec::new();
    for &(t, a) in &pairs {
        let (trow, figs) = (&trows[t], &figures[a]);
        // Which figure each template pose takes: in order when the counts agree, else the
        // figure nearest to where that pose should be.
        let mut take: Vec<Option<usize>> = vec![None; trow.len()];
        if trow.len() == figs.len() {
            take = (0..figs.len()).map(Some).collect();
        } else {
            let mut near: Vec<(f32, usize, usize)> = Vec::new();
            for (j, (_, tb)) in trow.iter().enumerate() {
                let want = to_ai((tb.0 + tb.2) as f32 / 2.0);
                for (i, fb) in figs.iter().enumerate() {
                    near.push((((fb.0 + fb.2) as f32 / 2.0 - want).abs(), j, i));
                }
            }
            near.sort_by(|p, q| p.0.total_cmp(&q.0));
            let mut gone = vec![false; figs.len()];
            for (d, j, i) in near {
                if take[j].is_none() && !gone[i] && d < slope.abs() * cw as f32 * 0.6 {
                    take[j] = Some(i);
                    gone[i] = true;
                }
            }
        }
        let t_floor = trow.iter().map(|(_, tb)| tb.3).max().unwrap_or(0);
        let a_floor = figs.iter().map(|fb| fb.3).max().unwrap_or(0);
        for (((cx, cy), tb), pick) in trow.iter().zip(take) {
            let (cx, cy) = (*cx, *cy);
            let Some(b) = pick.map(|i| figs[i]) else { continue };
            let (bw, bh) = ((b.2 - b.0) as f32, (b.3 - b.1) as f32);
            // Specks and stray marks are not a pose.
            if bw * bh < (cw * ch) as f32 * k * k / 40.0 {
                continue;
            }
            // One factor for every pose keeps their sizes true to each other; a pose drawn too
            // big for its cell is shrunk to fit.
            let kk = k.max(bw / (cw as f32 - 2.0)).max(bh / (ch as f32 - 1.0));
            let (ow, oh) = (((bw / kk).ceil() as usize).clamp(1, cw), ((bh / kk).ceil() as usize).clamp(1, ch));
            // Centered where the template has the pose, so frames of one move line up, and as
            // high above the row's floor as the picture has it.
            let mid = (tb.0 + tb.2) as f32 / 2.0;
            let dx = ((mid - ow as f32 / 2.0).round().max(cx as f32) as usize).min(cx + cw - ow);
            let bottom = (t_floor as f32 - (a_floor - b.3) as f32 / kk).round().max(0.0) as usize;
            let dy = bottom.saturating_sub(oh).clamp(cy, cy + ch - oh);
            for oy in 0..oh {
                for ox in 0..ow {
                    let (fx0, fy0) = (b.0 as f32 + ox as f32 * kk, b.1 as f32 + oy as f32 * kk);
                    let (x0, y0) = (fx0 as usize, fy0 as usize);
                    let (x1, y1) = (((fx0 + kk) as usize).max(x0 + 1).min(b.2), ((fy0 + kk) as usize).max(y0 + 1).min(b.3));
                    let (mut sum, mut cover, mut n) = ([0f32; 3], 0f32, 0f32);
                    for y in y0..y1 {
                        for x in x0..x1 {
                            n += 1.0;
                            if on(x, y) {
                                let p = img.get_pixel(x as u32, y as u32);
                                for c in 0..3 {
                                    sum[c] += p[c] as f32;
                                }
                                cover += 1.0;
                            }
                        }
                    }
                    // Hard edges, as pixel art has: a dot is either the figure or background.
                    if n > 0.0 && cover / n >= 0.45 {
                        let c = |i: usize| (sum[i] / cover).round() as u8;
                        out.put_pixel((dx + ox) as u32, (dy + oy) as u32, Rgba([c(0), c(1), c(2), 255]));
                    }
                }
            }
            drawn.push((cx, cy));
        }
    }
    if drawn.len() < KEY_COUNT / 4 {
        return Err(format!("Chỉ tìm thấy {} dáng trên ảnh. Cần ảnh đủ các hàng dáng như ảnh mẫu.", drawn.len()));
    }
    let stand = layout.cell(crate::character::Key::Stand).map(|(c, r)| (c * cw, r * ch)).filter(|c| drawn.contains(c));
    for row in &trows {
        for &((cx, cy), _) in row {
            if drawn.contains(&(cx, cy)) {
                continue;
            }
            let near = row.iter().map(|e| e.0).filter(|c| drawn.contains(c)).min_by_key(|c| c.0.abs_diff(cx));
            if let Some((fx, fy)) = near.or(stand) {
                let cell = imageops::crop_imm(&out, fx as u32, fy as u32, cw as u32, ch as u32).to_image();
                imageops::replace(&mut out, &cell, cx as i64, cy as i64);
            }
        }
    }
    Ok(out)
}

/// The template of a pose sheet as AI image tools read it best: `zoom` times bigger, on white.
pub fn pose_sheet_for_ai(template: &RgbaImage, zoom: u32) -> RgbaImage {
    let big = imageops::resize(template, template.width() * zoom, template.height() * zoom, imageops::FilterType::Nearest);
    let mut out = RgbaImage::from_pixel(big.width(), big.height(), Rgba([255, 255, 255, 255]));
    imageops::overlay(&mut out, &big, 0, 0);
    out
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
mod pose_sheets {
    use super::*;

    #[test]
    fn a_redrawn_sheet_comes_back_in_the_template_layout() {
        for base in crate::mods::Base::ALL {
            let template = base.template();
            // As an AI might hand it back: bigger, on white, with a margin round it.
            let big = pose_sheet_for_ai(&template, 4);
            let mut ai = RgbaImage::from_pixel(big.width() + 60, big.height() + 40, Rgba([250, 250, 250, 255]));
            imageops::overlay(&mut ai, &big, 30, 20);
            let back = pose_sheet_from(&ai, &template).unwrap();
            if let Ok(dir) = std::env::var("MPETS_PREVIEW") {
                back.save(format!("{dir}/back_{}.png", base.file())).unwrap();
            }
            assert_eq!(back.dimensions(), template.dimensions());
            let same = back.pixels().zip(template.pixels()).filter(|(a, b)| (a[3] > 0) == (b[3] > 0)).count();
            let all = (template.width() * template.height()) as usize;
            assert!(same * 100 >= all * 97, "{base:?}: {same} of {all}");
        }
    }

    /// Runs a real AI pose sheet through the import: `MPETS_POSES=img MPETS_PREVIEW=dir cargo test pose_sheet_import -- --ignored`
    #[test]
    #[ignore]
    fn pose_sheet_import() {
        let src = std::env::var("MPETS_POSES").expect("MPETS_POSES");
        let dir = std::env::var("MPETS_PREVIEW").expect("MPETS_PREVIEW");
        assert!(is_pose_sheet(Path::new(&src)), "not seen as a pose sheet");
        let template = crate::mods::Base::Person { female: false }.template();
        let back = import_pose_sheet(Path::new(&src), &template).unwrap();
        let mut both = RgbaImage::from_pixel(template.width() * 2 + 8, template.height(), Rgba([255, 255, 255, 255]));
        imageops::overlay(&mut both, &template, 0, 0);
        imageops::overlay(&mut both, &back, (template.width() + 8) as i64, 0);
        imageops::resize(&both, both.width() * 3, both.height() * 3, imageops::FilterType::Nearest).save(format!("{dir}/poses_back.png")).unwrap();
    }

    #[test]
    fn a_pose_sheet_is_told_apart_from_one_figure_and_a_turnaround() {
        let dir = std::env::temp_dir().join(format!("mpets-pose-sheet-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let sheet = dir.join("sheet.png");
        pose_sheet_for_ai(&crate::mods::Base::Person { female: false }.template(), 3).save(&sheet).unwrap();
        assert!(is_pose_sheet(&sheet));
        let one = dir.join("one.png");
        let mut img = RgbaImage::from_pixel(300, 400, Rgba([255, 255, 255, 255]));
        for y in 50..350 {
            for x in 100..200 {
                img.put_pixel(x, y, Rgba([200, 80, 40, 255]));
            }
        }
        img.save(&one).unwrap();
        assert!(!is_pose_sheet(&one));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_picture_that_is_not_a_sheet_is_refused() {
        let template = crate::mods::Base::ALL[2].template();
        let blank = RgbaImage::from_pixel(800, 400, Rgba([255, 255, 255, 255]));
        assert!(pose_sheet_from(&blank, &template).is_err());
        let mut one = blank.clone();
        for y in 100..300 {
            for x in 300..500 {
                one.put_pixel(x, y, Rgba([200, 80, 40, 255]));
            }
        }
        assert!(pose_sheet_from(&one, &template).is_err());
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

    fn sheet(w: u32, h: u32, boxes: &[(u32, u32, u32, u32)]) -> RgbaImage {
        let mut img = RgbaImage::from_pixel(w, h, Rgba([255, 255, 255, 255]));
        for &(x0, y0, bw, bh) in boxes {
            for y in y0..y0 + bh {
                for x in x0..x0 + bw {
                    img.put_pixel(x, y, Rgba([200, 90, 60, 255]));
                }
            }
        }
        img
    }

    #[test]
    fn a_four_view_row_splits_into_four() {
        let xs = [40u32, 230, 420, 610];
        let img = sheet(800, 300, &xs.map(|x| (x, 40, 120, 220)));
        let cells = split_sheet(&img);
        assert_eq!(cells.len(), 4);
        for (c, x0) in cells.iter().zip(xs) {
            assert!(c.0 <= x0 && c.2 >= x0 + 120, "{c:?}");
        }
        // Touching views fall back to equal slices.
        assert_eq!(split_sheet(&RgbaImage::from_pixel(400, 100, Rgba([10, 10, 10, 255]))).len(), 4);
        assert_eq!(view_path(Path::new("a/character_1_v0.png"), 3), PathBuf::from("a/character_1_v3.png"));
    }

    #[test]
    fn two_rows_of_four_split_into_eight_in_reading_order() {
        let mut boxes = Vec::new();
        for y in [30u32, 330] {
            for x in [40u32, 230, 420, 610] {
                boxes.push((x, y, 110, 230));
            }
        }
        let cells = split_sheet(&sheet(800, 600, &boxes));
        assert_eq!(cells.len(), 8);
        for (c, b) in cells.iter().zip(&boxes) {
            assert!(c.0 <= b.0 && c.2 >= b.0 + 110 && c.1 <= b.1 && c.3 >= b.1 + 230, "{c:?} vs {b:?}");
        }
        // One long row of eight works too.
        let row: Vec<_> = (0..8u32).map(|i| (20 + i * 120, 40, 80, 200)).collect();
        assert_eq!(split_sheet(&sheet(980, 280, &row)).len(), 8);
    }

    #[test]
    fn sheets_are_told_apart_from_a_single_figure() {
        let dir = std::env::temp_dir().join("mpets_is_sheet");
        std::fs::create_dir_all(&dir).unwrap();
        let mut boxes = Vec::new();
        for y in [30u32, 330] {
            for x in [40u32, 230, 420, 610] {
                boxes.push((x, y, 110, 230));
            }
        }
        let two_rows = dir.join("rows.png");
        sheet(800, 600, &boxes).save(&two_rows).unwrap();
        let one = dir.join("one.png");
        sheet(300, 400, &[(100, 40, 100, 330)]).save(&one).unwrap();
        assert!(is_sheet(&two_rows));
        assert!(!is_sheet(&one));
    }
}

#[cfg(test)]
mod sheet_live {
    use super::*;

    /// Runs a real turnaround image through the 3D import: `MPETS_SHEET=img MPETS_PREVIEW=dir cargo test sheet_import -- --ignored`
    #[test]
    #[ignore]
    fn sheet_import() {
        let src = std::env::var("MPETS_SHEET").expect("MPETS_SHEET");
        let dir = std::env::var("MPETS_PREVIEW").expect("MPETS_PREVIEW");
        println!("is_sheet: {}", is_sheet(Path::new(&src)));
        let first = import_sheet(Path::new(&src), Path::new(&dir)).unwrap();
        let views: Vec<RgbaImage> = sheet_views(&first).iter().map(|p| image::open(p).unwrap().to_rgba8()).collect();
        for (i, v) in views.iter().enumerate() {
            println!("view {i}: {}x{}", v.width(), v.height());
        }
        let ch = crate::character::Character::from_views(&views, crate::character::Style::Detail, 1);
        let (w, h) = ch.window_size();
        let keys = [crate::character::Key::Stand, crate::character::Key::Walk0, crate::character::Key::Sit, crate::character::Key::Wave0, crate::character::Key::Sleep];
        let mut sheet = RgbaImage::from_pixel((w * 8) as u32, (h * keys.len()) as u32, Rgba([225, 228, 235, 255]));
        let mut buf = vec![0u32; w * h];
        for (r, k) in keys.iter().enumerate() {
            for c in 0..8 {
                ch.compose(&mut buf, w, h, *k, (c * 2) as u8, &[], 0);
                for (i, p) in buf.iter().enumerate() {
                    let a = (p >> 24) as f32 / 255.0;
                    if a > 0.0 {
                        let (x, y) = ((c * w + i % w) as u32, (r * h + i / w) as u32);
                        let bg = sheet.get_pixel(x, y).0;
                        let m = |s: u32, b: u8| (((p >> s) & 0xFF) as f32 + b as f32 * (1.0 - a)) as u8;
                        sheet.put_pixel(x, y, Rgba([m(16, bg[0]), m(8, bg[1]), m(0, bg[2]), 255]));
                    }
                }
            }
        }
        sheet.save(format!("{dir}/sheet_views.png")).unwrap();
    }
}
