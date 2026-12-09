use std::collections::HashMap;
use std::path::Path;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};

use image::RgbaImage;

include!(concat!(env!("OUT_DIR"), "/art.rs"));

/// In each art folder (`hands/`, `pets/`, `items/`): the picture holding all its files at once,
/// and the list of where each one sits in it.
pub const ATLAS: &str = "all.png";
pub const ATLAS_LAYOUT: &str = "all.txt";

/// A file of `mods/builtin` packed into the program, by its path there (`hands/all.png`).
pub fn built_in_file(name: &str) -> Option<&'static [u8]> {
    BUILT_IN.iter().find(|(f, _)| *f == name).map(|(_, b)| *b)
}

/// Art file `name` (such as "hands/fist.png"): from the first mod turned on that has it, alone
/// or as a changed cell of the `all.png` of its folder, else the copy built in (`mods/builtin`).
pub fn image(name: &str) -> Option<RgbaImage> {
    let (folder, file) = name.split_once('/').unwrap_or(("", name));
    let mods = crate::mods::current();
    for dir in mods.art_dirs().map(Path::to_path_buf) {
        let path = dir.join(name);
        if let Some(img) = path.is_file().then(|| image::open(&path).ok()).flatten() {
            return Some(img.to_rgba8());
        }
        let sub = dir.join(folder);
        let cells = atlas(&sub.display().to_string(), || {
            let layout = std::fs::read_to_string(sub.join(ATLAS_LAYOUT)).ok()?;
            Some((layout, image::open(sub.join(ATLAS)).ok()?.to_rgba8()))
        });
        if let Some(img) = cells.get(file) {
            return Some(img.clone());
        }
    }
    let built_in = built_in_file;
    if let Some(img) = built_in(name).and_then(|b| image::load_from_memory(b).ok()) {
        return Some(img.to_rgba8());
    }
    let cells = atlas(&format!("builtin:{folder}"), || {
        let layout = String::from_utf8(built_in(&format!("{folder}/{ATLAS_LAYOUT}"))?.to_vec()).ok()?;
        Some((layout, image::load_from_memory(built_in(&format!("{folder}/{ATLAS}"))?).ok()?.to_rgba8()))
    });
    cells.get(file).cloned()
}

type Cells = Arc<HashMap<String, RgbaImage>>;

/// Changed cells of each `all.png` read since the mods were last reloaded, by folder.
static ATLASES: Mutex<Option<(usize, HashMap<String, Cells>)>> = Mutex::new(None);

/// The cells of an `all.png` that differ from the templates they were cut from. The picture
/// is read once per reload and only the changed cells are kept.
fn atlas(key: &str, read: impl FnOnce() -> Option<(String, RgbaImage)>) -> Cells {
    let generation = crate::mods::GENERATION.load(Ordering::Relaxed);
    let mut all = ATLASES.lock().unwrap();
    if all.as_ref().is_none_or(|(g, _)| *g != generation) {
        *all = Some((generation, HashMap::new()));
    }
    let map = &mut all.as_mut().unwrap().1;
    if let Some(c) = map.get(key) {
        return c.clone();
    }
    let cells = Arc::new(read().map(|(layout, img)| changed_cells(&layout, &img)).unwrap_or_default());
    map.insert(key.to_string(), cells.clone());
    cells
}

/// One cell of `all.txt`: `name x y w h hash`.
pub struct Cell {
    pub name: String,
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
    pub hash: u64,
}

pub fn parse_layout(text: &str) -> Vec<Cell> {
    text.lines()
        .filter(|l| !l.trim_start().starts_with('#'))
        .filter_map(|l| {
            let f: Vec<&str> = l.split_whitespace().collect();
            let [name, x, y, w, h, hash] = f[..] else { return None };
            Some(Cell { name: name.to_string(), x: x.parse().ok()?, y: y.parse().ok()?, w: w.parse().ok()?, h: h.parse().ok()?, hash: u64::from_str_radix(hash, 16).ok()? })
        })
        .collect()
}

/// The cells of `img` worth using. A picture redrawn at another size than the list was made
/// for has its cells scaled to it, and every one of them is used. Otherwise a cell counts when
/// it differs from the template it was cut from, or its hash is 0.
fn changed_cells(layout: &str, img: &RgbaImage) -> HashMap<String, RgbaImage> {
    let cells = parse_layout(layout);
    let ew = cells.iter().map(|c| c.x + c.w).max().unwrap_or(0);
    let eh = cells.iter().map(|c| c.y + c.h).max().unwrap_or(0);
    let resized = ew > 0 && eh > 0 && (ew, eh) != (img.width(), img.height());
    let (sx, sy) = if resized { (img.width() as f64 / ew as f64, img.height() as f64 / eh as f64) } else { (1.0, 1.0) };
    cells
        .into_iter()
        .filter_map(|c| {
            let (x0, y0) = ((c.x as f64 * sx).round() as u32, (c.y as f64 * sy).round() as u32);
            let (x1, y1) = (((c.x + c.w) as f64 * sx).round() as u32, ((c.y + c.h) as f64 * sy).round() as u32);
            let (x1, y1) = (x1.min(img.width()), y1.min(img.height()));
            if x1 <= x0 || y1 <= y0 {
                return None;
            }
            let cell = image::imageops::crop_imm(img, x0, y0, x1 - x0, y1 - y0).to_image();
            (resized || c.hash == 0 || cell_hash(&cell) != c.hash).then_some((c.name, cell))
        })
        .collect()
}

/// What a cell holds, to tell whether it was drawn over: colors under fully clear pixels,
/// which editors may change, do not count.
pub fn cell_hash(img: &RgbaImage) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for p in img.pixels() {
        let px = if p.0[3] == 0 { [0; 4] } else { p.0 };
        for b in px {
            h = (h ^ b as u64).wrapping_mul(0x100_0000_01b3);
        }
    }
    h
}

/// `FingerHeart` -> `finger_heart`, for file names.
pub fn snake(name: &str) -> String {
    let mut s = String::new();
    for (i, c) in name.chars().enumerate() {
        if c.is_uppercase() && i > 0 {
            s.push('_');
        }
        s.push(c.to_ascii_lowercase());
    }
    s
}

/// Straight RGBA to the premultiplied ARGB the windows show.
pub fn premultiply(p: [u8; 4]) -> u32 {
    let a = p[3] as u32;
    if a == 0 {
        return 0;
    }
    let m = |c: u8| c as u32 * a / 255;
    (a << 24) | (m(p[0]) << 16) | (m(p[1]) << 8) | m(p[2])
}

/// Premultiplied ARGB back to straight RGBA.
pub fn unpremultiply(c: u32) -> [u8; 4] {
    let a = c >> 24;
    if a == 0 {
        return [0; 4];
    }
    let u = |sh: u32| (((c >> sh) & 255) * 255 / a).min(255) as u8;
    [u(16), u(8), u(0), a as u8]
}

#[cfg(test)]
mod tests {
    use crate::character::{Character, Key};

    #[test]
    fn only_cells_drawn_over_in_the_template_atlases_are_used() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("mods").join("templates");
        for folder in ["hands", "pets", "items"] {
            let layout = std::fs::read_to_string(dir.join(folder).join(super::ATLAS_LAYOUT)).unwrap();
            let img = image::open(dir.join(folder).join(super::ATLAS)).unwrap().to_rgba8();
            assert!(super::changed_cells(&layout, &img).is_empty(), "{folder}");
            assert!(super::parse_layout(&layout).iter().all(|c| dir.join(folder).join(&c.name).is_file()), "{folder}");
        }
        let layout = std::fs::read_to_string(dir.join("items").join(super::ATLAS_LAYOUT)).unwrap();
        let mut img = image::open(dir.join("items").join(super::ATLAS)).unwrap().to_rgba8();
        let cells = super::parse_layout(&layout);
        let bowl = cells.iter().find(|c| c.name == "bowl_full.png").unwrap();
        img.put_pixel(bowl.x + 1, bowl.y + 1, image::Rgba([1, 2, 3, 255]));
        let changed = super::changed_cells(&layout, &img);
        assert_eq!(changed.keys().collect::<Vec<_>>(), ["bowl_full.png"]);
        assert_eq!((changed["bowl_full.png"].width(), changed["bowl_full.png"].height()), (bowl.w, bowl.h));
        // Redrawn at three quarters of the size: every cell is used, cut where it now is.
        let small = image::imageops::resize(&img, img.width() * 3 / 4, img.height() * 3 / 4, image::imageops::FilterType::Nearest);
        let changed = super::changed_cells(&layout, &small);
        assert_eq!(changed.len(), cells.len());
        assert_eq!(changed["bowl_full.png"].width(), (((bowl.x + bowl.w) as f64 * 0.75).round() - (bowl.x as f64 * 0.75).round()) as u32);
    }

    #[test]
    fn a_pose_sheet_reads_back_the_same_figure() {
        use crate::look::{Look, Wear};
        let makers: [fn() -> Character; 3] = [|| Character::person(1, &Look::for_gender(true)), || Character::animal_2d(crate::voxel::Species::Dog, 1, Wear::default()), || Character::cat(1)];
        // Where a pose sits off the middle of its frame (in half pixels), how high it is lifted,
        // and its pixels without the empty rows and columns round them.
        let tight = |f: &crate::character::Frame| {
            let on = |i: usize| f.px[i] != 0;
            let xs: Vec<usize> = (0..f.px.len()).filter(|&i| on(i)).map(|i| i % f.w).collect();
            let ys: Vec<usize> = (0..f.px.len()).filter(|&i| on(i)).map(|i| i / f.w).collect();
            let (x0, x1, y0, y1) = (*xs.iter().min().unwrap(), *xs.iter().max().unwrap(), *ys.iter().min().unwrap(), *ys.iter().max().unwrap());
            ((x0 + x1) as i32 - f.w as i32, f.h - y1, (y0..=y1).flat_map(|y| f.px[y * f.w + x0..=y * f.w + x1].to_vec()).collect::<Vec<u32>>())
        };
        for make in makers {
            let ch = make();
            let back = make().with_sheet(&ch.sheet().unwrap());
            // Centering may move a pose half a pixel, so the raised limbs found again may come out
            // a pixel apart: only that they are found is checked.
            for k in [Key::Stand, Key::Walk0, Key::Sit, Key::Sleep, Key::Happy] {
                let (a, b) = (ch.frame(k), back.frame(k));
                let (ta, tb) = (tight(a), tight(b));
                assert!(ta.0.abs_diff(tb.0) <= 1 && (ta.1, &ta.2) == (tb.1, &tb.2), "{k:?}");
            }
            assert_eq!(ch.reach_from.is_some(), back.reach_from.is_some());
        }
    }
}
