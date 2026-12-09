use std::path::Path;

use image::RgbaImage;

include!(concat!(env!("OUT_DIR"), "/art.rs"));

/// Art file `name` (such as "hands/fist.png"): from the first mod turned on that has it, else
/// the copy built in (`mods/builtin`).
pub fn image(name: &str) -> Option<RgbaImage> {
    let mods = crate::mods::current();
    for dir in mods.art_dirs().map(Path::to_path_buf) {
        let path = dir.join(name);
        if let Some(img) = path.is_file().then(|| image::open(&path).ok()).flatten() {
            return Some(img.to_rgba8());
        }
    }
    let (_, bytes) = BUILT_IN.iter().find(|(n, _)| *n == name)?;
    image::load_from_memory(bytes).ok().map(|i| i.to_rgba8())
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
#[cfg(test)]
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
