use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use image::RgbaImage;

use super::art::{snake, unpremultiply, ATLAS, ATLAS_LAYOUT};
use crate::character::{label_sheet, Character, Key, SHEET_ROWS};
use crate::giant::{self, Gesture, Show};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).to_path_buf()
}

fn picture(px: &[u32], w: usize, h: usize) -> RgbaImage {
    RgbaImage::from_fn(w as u32, h as u32, |x, y| image::Rgba(unpremultiply(px[y as usize * w + x as usize])))
}

/// Writes the program's icon, the happy pixel cat at several sizes, to `assets/icon.ico`:
/// `cargo test export_icon -- --ignored`
#[test]
#[ignore]
fn export_icon() {
    let cat = Character::cat(0);
    let f = cat.frame(Key::Happy);
    let mut images = Vec::new();
    for size in [16usize, 24, 32, 48, 64, 256] {
        // Whole pixels where the cat fits, so the pixel art stays crisp.
        let k = (size as f32 * 0.94 / f.w.max(f.h) as f32).max(0.1);
        let k = if k >= 1.0 { k.floor() } else { k };
        let (w, h) = ((f.w as f32 * k) as usize, (f.h as f32 * k) as usize);
        let (x0, y0) = ((size - w) / 2, (size - h) / 2);
        let mut img = RgbaImage::new(size as u32, size as u32);
        for y in 0..h {
            for x in 0..w {
                let c = f.px[((y as f32 / k) as usize).min(f.h - 1) * f.w + ((x as f32 / k) as usize).min(f.w - 1)];
                img.put_pixel((x0 + x) as u32, (y0 + y) as u32, image::Rgba(unpremultiply(c)));
            }
        }
        let mut png = Vec::new();
        img.write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png).unwrap();
        images.push((size, png));
    }
    let mut ico = vec![0, 0, 1, 0, images.len() as u8, 0];
    let mut offset = 6 + 16 * images.len();
    for (size, png) in &images {
        let side = if *size >= 256 { 0 } else { *size as u8 };
        ico.extend([side, side, 0, 0, 1, 0, 32, 0]);
        ico.extend((png.len() as u32).to_le_bytes());
        ico.extend((offset as u32).to_le_bytes());
        offset += png.len();
    }
    for (_, png) in &images {
        ico.extend(png);
    }
    std::fs::write(root().join("assets").join("icon.ico"), ico).unwrap();
}

/// Writes the picture of all the files of folder `set` and its list into `dir`.
fn write_atlas(dir: &Path, set: &str) {
    let (atlas, list) = super::atlas::template(set).unwrap();
    atlas.save(dir.join(ATLAS)).unwrap();
    std::fs::write(dir.join(ATLAS_LAYOUT), list).unwrap();
}

/// Writes the templates to draw over into `mods/templates`:
/// `cargo test export_templates -- --ignored`
#[test]
#[ignore]
fn export_templates() {
    use crate::look::{Look, Wear};
    use crate::voxel::Species;
    let dir = root().join("mods").join("templates");
    let (hands, pets) = (dir.join("hands"), dir.join("pets"));
    std::fs::create_dir_all(&hands).unwrap();
    std::fs::create_dir_all(&pets).unwrap();
    // The hands drawn for the app (mods/builtin/hands/all.png) when there are some, else the
    // ones drawn in code. Each file is 512 px square like the ones drawn in code.
    match super::atlas::built_in_template("hands") {
        Some((atlas, list)) => {
            for c in super::art::parse_layout(&list) {
                let cell = image::imageops::crop_imm(&atlas, c.x, c.y, c.w, c.h).to_image();
                image::imageops::resize(&cell, 512, 512, image::imageops::FilterType::Lanczos3).save(hands.join(&c.name)).unwrap();
            }
        }
        None => {
            for (name, img) in super::atlas::hand_pictures(512.0 / 1.5) {
                img.save(dir.join(name)).unwrap();
            }
        }
    }
    let mut figures: Vec<(String, Character)> = vec![
        ("man".into(), Character::person(1, &Look::for_gender(false))),
        ("woman".into(), Character::person(1, &Look::for_gender(true))),
    ];
    for sp in Species::ALL {
        figures.push((snake(&format!("{sp:?}")), Character::animal_2d(sp, 1, Wear::default())));
    }
    for (name, ch) in &figures {
        let mut sheet = ch.sheet().unwrap();
        label_sheet(&mut sheet);
        sheet.save(pets.join(format!("{name}.png"))).unwrap();
    }
    let mut keys = String::from("# Mỗi hàng một tư thế. Hai ô đầu hàng là nhãn, các dáng xếp từ trái sang.\n");
    for (i, (label, ks)) in SHEET_ROWS.iter().enumerate() {
        let _ = writeln!(keys, "row {:>2}  {label}: {}", i + 1, ks.iter().map(|k| format!("{k:?}")).collect::<Vec<_>>().join(", "));
    }
    std::fs::write(pets.join("poses.txt"), keys).unwrap();
    let items = dir.join("items");
    std::fs::create_dir_all(&items).unwrap();
    for (name, rows) in crate::props::named_art() {
        super::atlas::rows_picture(rows, 1).save(items.join(format!("{name}.png"))).unwrap();
    }
    write_atlas(&items, "items");
    write_atlas(&hands, "hands");
    write_atlas(&pets, "pets");
    let _ = figures;
}

/// Writes a sample mod (a black cat, a flag gesture, a potted plant) to `mods/examples`:
/// `cargo test export_example_mod -- --ignored`
#[test]
#[ignore]
fn export_example_mod() {
    let dir = root().join("mods").join("examples").join("black-cat");
    for sub in ["characters", "gestures", "items"] {
        std::fs::create_dir_all(dir.join(sub)).unwrap();
    }
    // The cat in black and grey: its fur darkened, its outline and eyes kept.
    let mut sheet = Character::cat(0).sheet().unwrap();
    for p in sheet.pixels_mut() {
        let [r, g, b, a] = p.0;
        if a > 0 && r > g + 20 {
            let v = ((r as u32 + g as u32 + b as u32) / 3 / 3 + 30) as u8;
            p.0 = [v, v, v + 6, a];
        }
    }
    sheet.save(dir.join("characters").join("black_cat.png")).unwrap();
    // A finger pointing up with a little red flag on it.
    let sp = giant::drawn_sprite(Show::Hand(Gesture::Shush), giant::HAND_SKIN, 512.0 / 1.5);
    let mut hand = picture(&sp.px, sp.w, sp.w);
    // The pole stands on the fingertip: the highest pixel of the hand.
    let tip = (0..512 * 512).find(|&i| hand.get_pixel(i % 512, i / 512).0[3] > 128).unwrap();
    let (pole_x, tip_y) = (tip % 512, tip / 512);
    let top = tip_y.saturating_sub(110);
    for y in top..tip_y + 6 {
        for x in pole_x - 4..pole_x + 4 {
            hand.put_pixel(x, y, image::Rgba([94, 50, 52, 255]));
        }
    }
    for y in top..top + 60 {
        let len = 90 - (y - top) * 90 / 60 / 2;
        for x in pole_x + 4..pole_x + 4 + len {
            let edge = y < top + 4 || y >= top + 56 || x >= pole_x + len;
            hand.put_pixel(x, y, image::Rgba(if edge { [94, 50, 52, 255] } else { [255, 77, 109, 255] }));
        }
    }
    hand.save(dir.join("gestures").join("flag.png")).unwrap();
    // A potted plant, as pixel art.
    let rows = ["...KK.KK...", "..KLLKLLK..", ".KLLLKLLLK.", "KLLlLKLlLLK", ".KLLLKLLLK.", "..KKLKLKK..", "....KLK....", ".KKKKKKKKK.", ".KOOOOOOOK.", "..KOoOoOK..", "..KOOOOOK..", "...KKKKK..."];
    let pal = |c: u8| match c {
        b'K' => [58, 40, 44, 255],
        b'L' => [92, 184, 92, 255],
        b'l' => [140, 214, 120, 255],
        b'O' => [214, 120, 72, 255],
        b'o' => [236, 160, 110, 255],
        _ => [0, 0, 0, 0],
    };
    let plant = RgbaImage::from_fn(11, 12, |x, y| image::Rgba(pal(rows[y as usize].as_bytes()[x as usize])));
    plant.save(dir.join("items").join("potted_plant.png")).unwrap();
    std::fs::write(
        dir.join("mod.txt"),
        "# Mod mẫu: chép cả thư mục black-cat vào thư mục mods của MPets.\n\
         name = Mèo đen (mẫu)\n\
         author = MPets\n\
         \n\
         [character]\n\
         id = black_cat\n\
         name = Mèo đen\n\
         base = cat\n\
         sheet = characters/black_cat.png\n\
         \n\
         [gesture]\n\
         id = flag\n\
         name = Vẫy cờ\n\
         image = gestures/flag.png\n\
         say = Cờ nè!\n\
         \n\
         [item]\n\
         id = potted_plant\n\
         name = Cây xanh\n\
         image = items/potted_plant.png\n\
         price = 15\n",
    )
    .unwrap();
}
