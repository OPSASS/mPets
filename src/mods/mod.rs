pub mod art;
pub mod atlas;
#[cfg(test)]
mod export;
pub mod items;

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use image::RgbaImage;

use crate::voxel::Species;

/// The built-in pet a mod character acts as: its moves, sounds and needs.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Base {
    Animal(Species),
    Person { female: bool },
}

impl Base {
    /// Every built-in figure with a pose sheet, in the order the menus show them.
    pub const ALL: [Base; 10] = [
        Base::Person { female: false },
        Base::Person { female: true },
        Base::Animal(Species::Cat),
        Base::Animal(Species::Dog),
        Base::Animal(Species::Rabbit),
        Base::Animal(Species::Lizard),
        Base::Animal(Species::Roach),
        Base::Animal(Species::Snake),
        Base::Animal(Species::Parrot),
        Base::Animal(Species::Duck),
    ];

    pub fn label(self) -> &'static str {
        match self {
            Base::Person { female: false } => "Nam",
            Base::Person { female: true } => "Nữ",
            Base::Animal(sp) => sp.name(),
        }
    }

    /// Its art file name in `pets/`, without `.png`: man, woman, cat...
    pub fn file(self) -> String {
        match self {
            Base::Person { female } => (if female { "woman" } else { "man" }).to_string(),
            Base::Animal(sp) => art::snake(&format!("{sp:?}")),
        }
    }

    /// What it is, in English, for prompts.
    pub fn english(self) -> &'static str {
        match self {
            Base::Person { female: false } => "man",
            Base::Person { female: true } => "woman",
            Base::Animal(Species::Cat) => "cat",
            Base::Animal(Species::Dog) => "dog",
            Base::Animal(Species::Rabbit) => "rabbit",
            Base::Animal(Species::Lizard) => "house gecko",
            Base::Animal(Species::Roach) => "cockroach",
            Base::Animal(Species::Snake) => "snake",
            Base::Animal(Species::Parrot) => "parrot",
            Base::Animal(Species::Duck) => "duck",
        }
    }

    /// Its built-in pose sheet as drawn here, the template a new sheet is drawn over.
    pub fn template(self) -> RgbaImage {
        let ch = match self {
            Base::Person { female } => crate::character::Character::person(1, &crate::look::Look::for_gender(female)),
            Base::Animal(sp) => crate::character::Character::animal_2d(sp, 1, crate::look::Wear::default()),
        };
        ch.sheet().unwrap_or_default()
    }

    /// `template` with each row's label written in, for people drawing over it.
    pub fn labeled_template(self) -> RgbaImage {
        let mut img = self.template();
        crate::character::label_sheet(&mut img);
        img
    }
}

/// Folder of the mod the art editor saves the user's own drawings in.
pub const OWN_MOD: &str = "my-art";

/// The art editor's mod folder, made (with its `mod.txt`) the first time.
pub fn own_mod_dir() -> PathBuf {
    let dir = folder().join(OWN_MOD);
    let _ = std::fs::create_dir_all(&dir);
    let txt = dir.join("mod.txt");
    if !txt.exists() {
        let _ = std::fs::write(&txt, "# Ảnh vẽ trong menu Mod > Chỉnh ảnh mod.
name = Ảnh của tôi
author = MPets
");
    }
    dir
}

/// Folder of the mod that keeps the pose sheets made with AI (see `save_ai_sheet`).
pub const AI_MOD: &str = "ai-art";

/// Keeps a pose sheet made with AI as `pets/<file>.png` of the AI mod, which replaces that
/// figure's poses while the mod is on.
pub fn save_ai_sheet(base: Base, sheet: &RgbaImage) -> Result<(), String> {
    let dir = folder().join(AI_MOD);
    std::fs::create_dir_all(dir.join("pets")).map_err(|e| e.to_string())?;
    let txt = dir.join("mod.txt");
    if !txt.exists() {
        std::fs::write(&txt, "# Bảng dáng tạo bằng AI trong cửa sổ Tạo nhân vật bằng AI.
name = Bảng dáng AI
author = MPets
").map_err(|e| e.to_string())?;
    }
    sheet.save(dir.join("pets").join(format!("{}.png", base.file()))).map_err(|e| format!("Không lưu được bảng dáng: {e}"))
}

/// A new character: a sheet of poses laid out like `art/templates/pets`.
pub struct ModChar {
    /// `folder/id`, as kept in the config.
    pub key: String,
    pub name: &'static str,
    pub base: Base,
    pub sheet: PathBuf,
}

/// A new giant hand gesture: a picture laid out like `art/templates/hands/hand_hi.png`.
pub struct ModGesture {
    pub name: &'static str,
    /// What the pet says as it holds it out.
    pub say: Option<String>,
    pub image: PathBuf,
    /// The same for animals (fur in the templates' cream), else `image` is used.
    pub paw: Option<PathBuf>,
    /// Small picture for the menu.
    pub icon: Pic,
}

/// Furniture sold in the shop and stood on the desktop.
pub struct ModItem {
    pub key: String,
    pub name: &'static str,
    pub price: u32,
    /// Its picture, premultiplied.
    pub pic: Pic,
}

/// Width, height and premultiplied pixels.
pub type Pic = (usize, usize, Vec<u32>);

/// One folder of `mods`.
pub struct Mod {
    pub id: String,
    pub name: &'static str,
    pub dir: PathBuf,
    pub on: bool,
}

#[derive(Default)]
pub struct Mods {
    pub list: Vec<Mod>,
    pub chars: Vec<ModChar>,
    pub gestures: Vec<ModGesture>,
    pub items: Vec<ModItem>,
    /// What could not be read, to show in the menu.
    pub errors: Vec<String>,
}

impl Mods {
    pub fn char(&self, key: &str) -> Option<&ModChar> {
        self.chars.iter().find(|c| c.key == key)
    }

    pub fn item(&self, key: &str) -> Option<&ModItem> {
        self.items.iter().find(|i| i.key == key)
    }

    /// Folders of the mods turned on, where their art files (`hands/`, `pets/`, `items/`) are looked up.
    pub fn art_dirs(&self) -> impl Iterator<Item = &Path> {
        self.list.iter().filter(|m| m.on).map(|m| m.dir.as_path())
    }
}

static CURRENT: Mutex<Option<Arc<Mods>>> = Mutex::new(None);

/// Bumped by `reload`, so art files cached from the mods are looked up again.
pub static GENERATION: AtomicUsize = AtomicUsize::new(0);

/// Where mods are installed: `%APPDATA%\MPets\mods`, one folder each.
pub fn folder() -> PathBuf {
    crate::config::data_dir().join("mods")
}

/// The mods read last (none before `reload`).
pub fn current() -> Arc<Mods> {
    CURRENT.lock().unwrap().get_or_insert_with(|| Arc::new(Mods::default())).clone()
}

/// Reads the mods folder again, leaving out the mods named in `off`.
pub fn reload(off: &[String]) -> Arc<Mods> {
    let m = Arc::new(scan(&folder(), off));
    *CURRENT.lock().unwrap() = Some(m.clone());
    GENERATION.fetch_add(1, Ordering::Relaxed);
    m
}

/// Opens the mods folder in Explorer, making it (with the guide) the first time.
pub fn open_folder() {
    let dir = folder();
    let _ = std::fs::create_dir_all(&dir);
    let guide = dir.join("HUONG-DAN.txt");
    if !guide.exists() {
        let _ = std::fs::write(&guide, GUIDE);
    }
    crate::win::open_url(&dir.display().to_string());
}

const GUIDE: &str = include_str!("../../mods/README.txt");

/// Strings shown in menus live as long as the program; mods are read rarely.
fn leak(s: String) -> &'static str {
    Box::leak(s.into_boxed_str())
}

/// Lowercase letters, digits, `-` and `_` only, so ids keep the config's lines whole.
pub(crate) fn clean_id(s: &str) -> String {
    s.trim().to_lowercase().chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' }).collect()
}

/// `mod.txt`: `key = value` lines, grouped by `[section]` headers; `#` and `;` start comments.
pub(crate) fn sections(text: &str) -> Vec<(String, Vec<(String, String)>)> {
    let mut out = vec![(String::new(), Vec::new())];
    for line in text.lines() {
        let line = line.trim().trim_start_matches('\u{feff}');
        if line.is_empty() || line.starts_with('#') || line.starts_with(';') {
            continue;
        }
        if let Some(name) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            out.push((name.trim().to_lowercase(), Vec::new()));
        } else if let Some((k, v)) = line.split_once('=') {
            if let Some(last) = out.last_mut() {
                last.1.push((k.trim().to_lowercase(), v.trim().to_string()));
            }
        }
    }
    out
}

pub(crate) fn base_of(v: &str) -> Option<Base> {
    match v.trim().to_lowercase().as_str() {
        "man" | "nam" => Some(Base::Person { female: false }),
        "woman" | "nu" | "nữ" => Some(Base::Person { female: true }),
        id => Species::ALL.into_iter().find(|s| s.id() == id).map(Base::Animal),
    }
}

/// A picture file as premultiplied pixels.
pub fn open_pic(path: &Path) -> Option<Pic> {
    let img = image::open(path).ok()?.to_rgba8();
    Some(pic(&img))
}

pub fn pic(img: &RgbaImage) -> Pic {
    (img.width() as usize, img.height() as usize, img.pixels().map(|p| crate::mods::art::premultiply(p.0)).collect())
}

/// `p` scaled to fit a `bw` x `bh` box: by whole steps when it is small (pixel art stays
/// crisp), smoothly when it must shrink.
pub fn fit(p: &Pic, bw: usize, bh: usize) -> Pic {
    let (w, h, px) = p;
    let (w, h) = ((*w).max(1), (*h).max(1));
    let k = (bw as f32 / w as f32).min(bh as f32 / h as f32);
    let k = if k >= 1.0 { k.floor() } else { k };
    let (ow, oh) = (((w as f32 * k) as usize).max(1), ((h as f32 * k) as usize).max(1));
    let mut out = vec![0u32; ow * oh];
    for y in 0..oh {
        for x in 0..ow {
            if k >= 1.0 {
                out[y * ow + x] = px[(y * h / oh).min(h - 1) * w + (x * w / ow).min(w - 1)];
            } else {
                // Average the source pixels under this one.
                let (x0, x1) = (x * w / ow, ((x + 1) * w / ow).max(x * w / ow + 1).min(w));
                let (y0, y1) = (y * h / oh, ((y + 1) * h / oh).max(y * h / oh + 1).min(h));
                let mut sum = [0u32; 4];
                for sy in y0..y1 {
                    for sx in x0..x1 {
                        let c = px[sy * w + sx];
                        for (i, s) in sum.iter_mut().enumerate() {
                            *s += (c >> (24 - 8 * i)) & 255;
                        }
                    }
                }
                let n = ((x1 - x0) * (y1 - y0)) as u32;
                out[y * ow + x] = sum.iter().enumerate().fold(0, |c, (i, s)| c | ((s / n) << (24 - 8 * i)));
            }
        }
    }
    (ow, oh, out)
}

/// Reads every mod folder under `root`, in name order; the ones in `off` are listed but not used.
pub fn scan(root: &Path, off: &[String]) -> Mods {
    let mut mods = Mods::default();
    let Ok(rd) = std::fs::read_dir(root) else { return mods };
    let mut dirs: Vec<PathBuf> = rd.filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.is_dir()).collect();
    dirs.sort();
    for dir in dirs {
        let id = clean_id(&dir.file_name().unwrap_or_default().to_string_lossy());
        let on = !off.contains(&id);
        let text = std::fs::read_to_string(dir.join("mod.txt")).unwrap_or_default();
        let secs = sections(&text);
        let top = |k: &str| secs[0].1.iter().find(|(n, _)| n == k).map(|(_, v)| v.clone());
        let name = top("name").unwrap_or_else(|| dir.file_name().unwrap_or_default().to_string_lossy().into_owned());
        mods.list.push(Mod { id: id.clone(), name: leak(name.clone()), dir: dir.clone(), on });
        if !on {
            continue;
        }
        for (kind, pairs) in &secs[1..] {
            let get = |k: &str| pairs.iter().find(|(n, _)| n == k).map(|(_, v)| v.clone());
            let file = |k: &str| get(k).map(|f| dir.join(f)).filter(|p| p.is_file());
            let item_id = get("id").map(|v| clean_id(&v)).filter(|v| !v.is_empty());
            let label = get("name");
            let (Some(item_id), Some(label)) = (item_id, label) else {
                mods.errors.push(format!("{name}: mục [{kind}] thiếu id hoặc name"));
                continue;
            };
            let key = format!("{id}/{item_id}");
            match kind.as_str() {
                "character" => match (get("base").and_then(|b| base_of(&b)), file("sheet")) {
                    (Some(base), Some(sheet)) => mods.chars.push(ModChar { key, name: leak(label), base, sheet }),
                    (None, _) => mods.errors.push(format!("{name}: {label} thiếu base hợp lệ")),
                    (_, None) => mods.errors.push(format!("{name}: {label} không thấy file sheet")),
                },
                "gesture" => match file("image").and_then(|p| Some((open_pic(&p)?, p))) {
                    Some((img, image)) => mods.gestures.push(ModGesture { name: leak(label), say: get("say"), icon: fit(&img, 30, 30), image, paw: file("paw") }),
                    None => mods.errors.push(format!("{name}: {label} không mở được file image")),
                },
                "item" => match file("image").and_then(|p| open_pic(&p)) {
                    Some(pic) => mods.items.push(ModItem { key, name: leak(label), price: get("price").and_then(|v| v.parse().ok()).unwrap_or(10), pic }),
                    None => mods.errors.push(format!("{name}: {label} không mở được file image")),
                },
                other => mods.errors.push(format!("{name}: không hiểu mục [{other}]")),
            }
        }
    }
    mods
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_mod_folder_is_read_into_characters_gestures_and_items() {
        let root = std::env::temp_dir().join(format!("mpets_mods_{}", std::process::id()));
        let dir = root.join("Goi Meo");
        std::fs::create_dir_all(&dir).unwrap();
        RgbaImage::from_pixel(4, 4, image::Rgba([10, 20, 30, 255])).save(dir.join("a.png")).unwrap();
        std::fs::write(
            dir.join("mod.txt"),
            "name = Gói mèo\nauthor = Ai đó\n\n[character]\nid = Black Cat\nname = Mèo đen\nbase = cat\nsheet = a.png\n\n[gesture]\nid = flag\nname = Vẫy cờ\nimage = a.png\nsay = Cờ nè!\n\n[item]\nid = plant\nname = Cây\nimage = a.png\nprice = 7\n\n[item]\nid = broken\nname = Hỏng\nimage = missing.png\n",
        )
        .unwrap();
        let m = scan(&root, &[]);
        assert_eq!(m.list.len(), 1);
        assert_eq!((m.list[0].id.as_str(), m.list[0].name), ("goi_meo", "Gói mèo"));
        assert_eq!(m.chars[0].key, "goi_meo/black_cat");
        assert_eq!(m.chars[0].base, Base::Animal(Species::Cat));
        assert_eq!(m.gestures[0].say.as_deref(), Some("Cờ nè!"));
        assert_eq!((m.items.len(), m.items[0].price), (1, 7));
        assert_eq!(m.errors.len(), 1, "{:?}", m.errors);
        let off = scan(&root, &["goi_meo".to_string()]);
        assert!(off.chars.is_empty() && !off.list[0].on);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn small_pictures_grow_by_whole_steps_and_big_ones_shrink() {
        let small = (3, 2, vec![0xFF00_0000; 6]);
        assert_eq!(fit(&small, 30, 30).0, 30);
        let big = (100, 50, vec![0xFFFF_FFFF; 5000]);
        let (w, h, px) = fit(&big, 30, 30);
        assert_eq!((w, h), (30, 15));
        assert!(px.iter().all(|&c| c == 0xFFFF_FFFF));
    }
}

#[cfg(test)]
mod sample {
    #[test]
    fn the_sample_mod_reads_without_errors() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("mods").join("examples");
        let m = super::scan(&root, &[]);
        assert!(m.errors.is_empty(), "{:?}", m.errors);
        assert_eq!((m.chars.len(), m.gestures.len(), m.items.len()), (1, 1, 1));
        let sheet = image::open(&m.chars[0].sheet).unwrap().to_rgba8();
        let cat = crate::character::Character::cat(1).with_sheet(&sheet);
        assert!(cat.frame(crate::character::Key::Stand).px.iter().any(|&c| c != 0));
    }
}
