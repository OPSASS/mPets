use std::fmt::Write as _;

use image::RgbaImage;

use super::art::{built_in_file, cell_hash, parse_layout, unpremultiply, ATLAS, ATLAS_LAYOUT};
use super::Base;
use crate::giant::{self, Gesture, Show};

/// The art folders that have a picture of all their files (`all.png`), with their names.
pub const SETS: [(&str, &str); 3] = [("hands", "Tay khổng lồ"), ("pets", "Nhân vật"), ("items", "Đồ vật")];

/// A drawn sprite as a picture, `k` px per dot.
pub fn rows_picture(rows: &[&str], k: u32) -> RgbaImage {
    let (w, h) = crate::character::rows_size(rows);
    RgbaImage::from_fn(w as u32 * k, h as u32 * k, |x, y| {
        let c = rows[(y / k) as usize].as_bytes().get((x / k) as usize).map_or(0, |&b| crate::character::palette(b));
        image::Rgba(unpremultiply(c))
    })
}

/// One giant hand (or paw, or the bouquet), `s` px tall.
pub fn hand_picture(show: Show, skin: u32, s: f32) -> RgbaImage {
    let sp = giant::drawn_sprite(show, skin, s);
    RgbaImage::from_fn(sp.w as u32, sp.w as u32, |x, y| image::Rgba(unpremultiply(sp.px[y as usize * sp.w + x as usize])))
}

/// What a new gesture is drawn over: the waving hand, as big as the hand templates.
pub fn gesture_template() -> RgbaImage {
    hand_picture(Show::Hand(Gesture::Hi), giant::HAND_SKIN, 512.0 / 1.5)
}

/// Every hand, paw and the bouquet, `s` px tall, by art file name (`hands/...`).
pub fn hand_pictures(s: f32) -> Vec<(String, RgbaImage)> {
    let mut shows: Vec<(Show, u32)> = Gesture::ALL.iter().map(|&g| (Show::Hand(g), giant::HAND_SKIN)).collect();
    shows.extend(Gesture::ALL.iter().map(|&g| (Show::Paw(g), giant::PAW_FUR)));
    shows.push((Show::Flowers, giant::HAND_SKIN));
    shows
        .into_iter()
        .map(|(show, skin)| (giant::art_name(show).unwrap(), hand_picture(show, skin, s)))
        .collect()
}

/// The pictures of folder `set` as its `all.png` holds them: hands at half size (so the
/// picture stays quick to open), items 4 times bigger (so the small ones are easy to draw on).
pub fn cells(set: &str) -> Vec<(String, RgbaImage)> {
    match set {
        "hands" => hand_pictures(256.0 / 1.5).into_iter().map(|(n, img)| (n.trim_start_matches("hands/").to_string(), img)).collect(),
        "pets" => Base::ALL.iter().map(|b| (format!("{}.png", b.file()), b.labeled_template())).collect(),
        "items" => crate::props::named_art().into_iter().map(|(n, rows)| (format!("{n}.png"), rows_picture(rows, 4))).collect(),
        _ => Vec::new(),
    }
}

/// How wide each folder's `all.png` may be.
fn width(set: &str) -> u32 {
    match set {
        "hands" => 8 * (256 + 8) - 8,
        "pets" => 1300,
        _ => 1200,
    }
}

/// The template `all.png` of folder `set` and its `all.txt`, as drawn here.
pub fn template(set: &str) -> Option<(RgbaImage, String)> {
    if let Some(t) = built_in_template(set) {
        return Some(t);
    }
    let cells = cells(set);
    (!cells.is_empty()).then(|| pack(&cells, width(set)))
}

const HEADER: &str = "# Vị trí từng ô trong all.png: tên file, x, y, rộng, cao, mã nội dung gốc.\n\
     # Ô nào vẽ lại thì app dùng thay file cùng tên trong thư mục này. Ô giữ nguyên thì bỏ qua.\n\
     # Sửa khung ô bằng menu Mod > Chỉnh ảnh mod của MPets.\n";

/// The `all.png` of `mods/builtin/<set>` packed into the program, when there is one: the art the
/// app draws is the one to draw over. Each cell's hash is worked out from its own picture, so a
/// copy left as it is reads as not drawn over.
pub fn built_in_template(set: &str) -> Option<(RgbaImage, String)> {
    let img = image::load_from_memory(built_in_file(&format!("{set}/{ATLAS}"))?).ok()?.to_rgba8();
    let layout = String::from_utf8(built_in_file(&format!("{set}/{ATLAS_LAYOUT}"))?.to_vec()).ok()?;
    let cells = parse_layout(&layout);
    if cells.is_empty() {
        return None;
    }
    let mut list = String::from(HEADER);
    for c in cells {
        if c.w == 0 || c.h == 0 || c.x + c.w > img.width() || c.y + c.h > img.height() {
            return None;
        }
        let cell = image::imageops::crop_imm(&img, c.x, c.y, c.w, c.h).to_image();
        let _ = writeln!(list, "{} {} {} {} {} {:016x}", c.name, c.x, c.y, c.w, c.h, cell_hash(&cell));
    }
    Some((img, list))
}

/// Places the pictures in rows `width` px wide: the picture of them all and the list of where
/// each one is.
pub fn pack(cells_in: &[(String, RgbaImage)], width: u32) -> (RgbaImage, String) {
    const GAP: u32 = 8;
    // Rows first, then each picture stands on the bottom of its row, as things stand on the floor.
    let mut rows: Vec<Vec<usize>> = vec![Vec::new()];
    let mut x = 0u32;
    for (i, (_, img)) in cells_in.iter().enumerate() {
        if x > 0 && x + img.width() > width {
            rows.push(Vec::new());
            x = 0;
        }
        rows.last_mut().unwrap().push(i);
        x += img.width() + GAP;
    }
    let mut cells = Vec::new();
    let mut y = 0u32;
    for row in &rows {
        let row_h = row.iter().map(|&i| cells_in[i].1.height()).max().unwrap_or(0);
        let mut x = 0u32;
        for &i in row {
            let (name, img) = &cells_in[i];
            cells.push((name, img, x, y + row_h - img.height()));
            x += img.width() + GAP;
        }
        y += row_h + GAP;
    }
    // Exactly as big as the cells reach: a picture of another size reads as redrawn at that size.
    let right = cells.iter().map(|(_, img, x, _)| x + img.width()).max().unwrap_or(0);
    let mut atlas = RgbaImage::new(right, y.saturating_sub(GAP));
    let mut list = String::from(HEADER);
    for (name, img, x, y) in cells {
        image::imageops::replace(&mut atlas, img, x as i64, y as i64);
        let _ = writeln!(list, "{name} {x} {y} {} {} {:016x}", img.width(), img.height(), cell_hash(img));
    }
    (atlas, list)
}
