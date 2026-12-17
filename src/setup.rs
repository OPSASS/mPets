use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::RECT;
use windows_sys::Win32::Graphics::Gdi::HFONT;

use crate::brain::Personality;
use crate::character::{Character, Key};
use crate::look::{Look, ACCESSORIES, HAIRS, HAIR_COLORS, HATS, OUTFITS};
use crate::shop;
use crate::tabs::{self, Switch, Tab, TabRow};
use crate::voxel::Species;
use crate::win::{self, Dib, EvKind, PetWindow, WinKind};

/// Everything chosen in the pet creation / profile window.
#[derive(Clone, PartialEq)]
pub struct Profile {
    pub name: String,
    /// 0 = person, 1 = built-in animal (`species`), 2 = keep the photo character, 3 = fish tank.
    pub kind: usize,
    pub species: Species,
    /// Drawn as a turning 3D figure.
    pub three_d: bool,
    /// What the built-in animal wears (for the preview).
    pub wear: crate::look::Wear,
    /// Shop items bought: other shop options are skipped when choosing clothes.
    pub owned: Vec<String>,
    pub female: bool,
    pub look: Look,
    pub personality: usize,
    /// What the pet calls the user.
    pub address: String,
    /// What the pet calls itself.
    pub self_word: String,
}

/// Forms of address with the matching way the pet refers to itself.
const ADDRESS: [(&str, &str); 7] =
    [("bạn", "mình"), ("chủ nhân", "em"), ("cậu", "tớ"), ("anh", "em"), ("chị", "em"), ("sếp", "em"), ("boss", "em")];
const SELF: [&str; 4] = ["mình", "em", "tớ", "tôi"];

// Bright pixel palette (0xRRGGBB).
pub(crate) const BG: u32 = 0xFFF7E6;
pub(crate) const INK: u32 = 0x3B2A4A;
pub(crate) const SOFT: u32 = 0x9A8AA6;
pub(crate) const PINK: u32 = 0xFF7EB6;
pub(crate) const PINK_D: u32 = 0xD94F8C;
pub(crate) const PINK_L: u32 = 0xFFB3D4;
pub(crate) const YELLOW: u32 = 0xFFD25A;
pub(crate) const YELLOW_D: u32 = 0xC9962A;
pub(crate) const GREEN: u32 = 0x7CE38B;
pub(crate) const GREEN_D: u32 = 0x2E9E52;
pub(crate) const RED: u32 = 0xFF8A8A;
const RED_D: u32 = 0xB83A3A;
pub(crate) const SKY: u32 = 0xDDF1FF;
pub(crate) const SKY_D: u32 = 0xB9DDF7;
pub(crate) const WHITE: u32 = 0xFFFFFF;
const FOCUS: u32 = 0x5AA9E6;

/// Size of the window in pixel-art units (each unit is P screen pixels).
const W: i32 = 320;
const H: i32 = 338;
pub(crate) const SIZE: (i32, i32) = (W, H);
const ROW0: i32 = 48;
const ROW: i32 = 17;
const LABEL_X: i32 = 12;
const BOX_X: i32 = 96;
const BOX_W: i32 = 120;
/// Index of the fish tank in `Form::kinds`.
const TANK: usize = Species::ALL.len() + 1;
const PANEL: (i32, i32, i32, i32) = (228, 48, 82, 197);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Field {
    Name,
    Kind,
    View,
    Coat,
    Gender,
    Hair,
    Color,
    Outfit,
    Hat,
    Acc,
    Glasses,
    Pers,
    Addr,
    Me,
}

const FIELDS: [(Field, &str); 14] = [
    (Field::Name, "Tên pet"),
    (Field::Kind, "Loại pet"),
    (Field::View, "Hiển thị"),
    (Field::Coat, "Màu lông"),
    (Field::Gender, "Giới tính"),
    (Field::Hair, "Kiểu tóc"),
    (Field::Color, "Màu tóc"),
    (Field::Outfit, "Trang phục"),
    (Field::Hat, "Mũ / nơ"),
    (Field::Acc, "Phụ kiện"),
    (Field::Glasses, "Kính"),
    (Field::Pers, "Tính cách"),
    (Field::Addr, "Pet gọi bạn là"),
    (Field::Me, "Pet tự xưng là"),
];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Hit {
    Prev(Field),
    Next(Field),
    Text(Field),
    Ok,
    Cancel,
    Close,
    Header,
}

struct Form {
    name: String,
    /// Index into `kinds`: 0 person, then the animals of `Species::ALL`, the fish tank, the photo.
    kind: usize,
    kinds: Vec<&'static str>,
    three_d: bool,
    wear: crate::look::Wear,
    owned: Vec<String>,
    look: Look,
    pers: usize,
    addr: String,
    me: String,
    focus: Option<Field>,
    first: bool,
}

fn row_y(f: Field) -> i32 {
    ROW0 + FIELDS.iter().position(|x| x.0 == f).unwrap_or(0) as i32 * ROW
}

fn inside(r: (i32, i32, i32, i32), x: i32, y: i32) -> bool {
    x >= r.0 && y >= r.1 && x < r.0 + r.2 && y < r.1 + r.3
}

impl Form {
    fn text_field(f: Field) -> bool {
        matches!(f, Field::Name | Field::Addr | Field::Me)
    }

    fn has_arrows(f: Field) -> bool {
        f != Field::Name
    }

    /// Clothes and hair only exist for the built-in person.
    fn enabled(&self, f: Field) -> bool {
        match f {
            Field::Hair | Field::Color | Field::Outfit | Field::Hat | Field::Acc | Field::Glasses => self.kind == 0,
            Field::Gender | Field::Pers | Field::Addr | Field::Me => self.kind != TANK,
            Field::View => self.species().is_some() || self.kind == 0,
            Field::Coat => self.species().is_some_and(|s| crate::voxel::coats(s).len() > 1),
            _ => true,
        }
    }

    /// The built-in animal chosen, if the kind is one.
    fn species(&self) -> Option<Species> {
        (1..=Species::ALL.len()).contains(&self.kind).then(|| Species::ALL[self.kind - 1])
    }

    fn value(&self, f: Field) -> String {
        let l = &self.look;
        match f {
            Field::Name => self.name.clone(),
            Field::Kind => self.kinds[self.kind].to_string(),
            Field::View => if self.three_d { "3D xoay được" } else { "2D" }.to_string(),
            Field::Coat => match self.species() {
                Some(s) => crate::voxel::coats(s).get(self.wear.coat as usize).copied().unwrap_or("-").to_string(),
                None => "-".to_string(),
            },
            Field::Gender => if l.female { "Nữ" } else { "Nam" }.to_string(),
            Field::Hair => HAIRS[l.hair as usize].to_string(),
            Field::Color => HAIR_COLORS[l.hair_color as usize].0.to_string(),
            Field::Outfit => OUTFITS[l.outfit as usize].to_string(),
            Field::Hat => HATS[l.hat as usize].to_string(),
            Field::Acc => ACCESSORIES[l.accessory as usize].to_string(),
            Field::Glasses => if l.glasses { "Đeo kính" } else { "Không" }.to_string(),
            Field::Pers => Personality::from_index(self.pers).name().to_string(),
            Field::Addr => self.addr.clone(),
            Field::Me => self.me.clone(),
        }
    }

    /// ◀ / ▶ on a field.
    fn cycle(&mut self, f: Field, d: i32) {
        if !self.enabled(f) {
            return;
        }
        let step = |v: usize, n: usize| ((v as i32 + d).rem_euclid(n as i32)) as usize;
        let l = &mut self.look;
        match f {
            Field::Name => {}
            Field::Kind => {
                self.kind = step(self.kind, self.kinds.len());
                self.wear.coat = 0;
            }
            Field::View => self.three_d = !self.three_d,
            Field::Coat => {
                if let Some(s) = self.species() {
                    self.wear.coat = step(self.wear.coat as usize, crate::voxel::coats(s).len()) as u8;
                }
            }
            Field::Gender => *l = Look::for_gender(!l.female),
            Field::Hair => l.hair = step(l.hair as usize, HAIRS.len()) as u8,
            Field::Color => l.hair_color = step(l.hair_color as usize, HAIR_COLORS.len()) as u8,
            Field::Outfit => {
                l.outfit = step(l.outfit as usize, OUTFITS.len()) as u8;
                while !shop::unlocked(shop::Slot::Outfit, l.outfit, &self.owned) {
                    l.outfit = step(l.outfit as usize, OUTFITS.len()) as u8;
                }
            }
            Field::Hat => {
                l.hat = step(l.hat as usize, HATS.len()) as u8;
                while !shop::unlocked(shop::Slot::Hat, l.hat, &self.owned) {
                    l.hat = step(l.hat as usize, HATS.len()) as u8;
                }
            }
            Field::Acc => {
                l.accessory = step(l.accessory as usize, ACCESSORIES.len()) as u8;
                while !shop::unlocked(shop::Slot::Acc, l.accessory, &self.owned) {
                    l.accessory = step(l.accessory as usize, ACCESSORIES.len()) as u8;
                }
            }
            Field::Glasses => l.glasses = !l.glasses,
            Field::Pers => self.pers = step(self.pers, Personality::ALL.len()),
            Field::Addr => {
                let i = ADDRESS.iter().position(|a| a.0 == self.addr).map(|i| step(i, ADDRESS.len())).unwrap_or(0);
                self.addr = ADDRESS[i].0.into();
                self.me = ADDRESS[i].1.into();
            }
            Field::Me => {
                let i = SELF.iter().position(|a| *a == self.me).map(|i| step(i, SELF.len())).unwrap_or(0);
                self.me = SELF[i].into();
            }
        }
    }

    fn text_mut(&mut self, f: Field) -> Option<&mut String> {
        match f {
            Field::Name => Some(&mut self.name),
            Field::Addr => Some(&mut self.addr),
            Field::Me => Some(&mut self.me),
            _ => None,
        }
    }

    fn profile(&self) -> Profile {
        let mut name: String = self.name.trim().chars().take(24).collect();
        if name.is_empty() {
            name = "Mochi".into();
        }
        let clean = |s: &str, d: &str| {
            let t = s.trim().to_lowercase();
            if t.is_empty() { d.to_string() } else { t.chars().take(20).collect() }
        };
        let kind = match self.kind {
            0 => 0,
            k if k <= Species::ALL.len() => 1,
            TANK => 3,
            _ => 2,
        };
        Profile {
            name,
            kind,
            species: self.species().unwrap_or(Species::Cat),
            three_d: self.three_d,
            wear: self.wear,
            owned: self.owned.clone(),
            female: self.look.female,
            look: self.look,
            personality: self.pers,
            address: clean(&self.addr, "bạn"),
            self_word: clean(&self.me, "mình"),
        }
    }

    fn hit(&self, x: i32, y: i32) -> Option<Hit> {
        if inside((W - 22, 7, 15, 15), x, y) {
            return Some(Hit::Close);
        }
        if (0..38).contains(&y) && (0..W).contains(&x) {
            return Some(Hit::Header);
        }
        let (ok, cancel) = buttons(self.first);
        if inside(ok, x, y) {
            return Some(Hit::Ok);
        }
        if cancel.is_some_and(|c| inside(c, x, y)) {
            return Some(Hit::Cancel);
        }
        for (f, _) in FIELDS {
            let ry = row_y(f);
            if y < ry || y >= ry + ROW - 3 {
                continue;
            }
            if Form::has_arrows(f) {
                if inside((BOX_X, ry, 13, 14), x, y) {
                    return Some(Hit::Prev(f));
                }
                if inside((BOX_X + BOX_W - 13, ry, 13, 14), x, y) {
                    return Some(Hit::Next(f));
                }
            }
            if inside((BOX_X, ry, BOX_W, 14), x, y) {
                return Some(if Form::text_field(f) { Hit::Text(f) } else { Hit::Next(f) });
            }
        }
        None
    }
}

/// OK button and (when editing) Cancel button, in units.
fn buttons(first: bool) -> ((i32, i32, i32, i32), Option<(i32, i32, i32, i32)>) {
    let ok = (W - 112, H - 30, 100, 22);
    (ok, (!first).then_some((W - 220, H - 30, 100, 22)))
}

/// Pixel-art drawing on the low-resolution canvas.
struct Paint<'a> {
    px: &'a mut [u32],
}

impl Paint<'_> {
    fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, c: u32) {
        for yy in y.max(0)..(y + h).min(H) {
            for xx in x.max(0)..(x + w).min(W) {
                self.px[(yy * W + xx) as usize] = 0xFF00_0000 | c;
            }
        }
    }

    /// Box with a 1-unit outline, cut corners and a drop shadow.
    fn panel(&mut self, (x, y, w, h): (i32, i32, i32, i32), fill: u32, line: u32, shadow: Option<u32>) {
        if let Some(s) = shadow {
            self.rect(x + 2, y + h, w - 2, 2, s);
            self.rect(x + w, y + 2, 2, h - 2, s);
        }
        self.rect(x + 1, y, w - 2, h, line);
        self.rect(x, y + 1, w, h - 2, line);
        self.rect(x + 1, y + 1, w - 2, h - 2, fill);
    }
}

struct Ui {
    win: PetWindow,
    dib: Dib,
    /// Screen pixels per unit.
    p: i32,
    font: HFONT,
    bold: HFONT,
    big: HFONT,
    logo: (usize, usize, Vec<u32>),
    /// Tabs to the other windows (not on first run).
    tabs: Option<TabRow>,
}

impl Ui {
    fn text(&self, s: &str, x: i32, y: i32, font: HFONT, color: u32) {
        win::draw_text(self.dib.dc(), font, s, RECT { left: x, top: y, right: W, bottom: H }, color);
    }

    fn text_center(&self, s: &str, (x, y, w, h): (i32, i32, i32, i32), font: HFONT, color: u32) {
        let (tw, th) = win::measure_text(self.dib.dc(), font, s, 1000);
        self.text(s, x + (w - tw) / 2, y + (h - th) / 2, font, color);
    }

    fn draw(&mut self, f: &Form, hover: Option<Hit>, tab_hover: Option<Tab>, caret: bool, preview: &(usize, usize, Vec<u32>), photo_note: bool) {
        {
            let mut g = Paint { px: self.dib.buffer() };
            g.rect(0, 0, W, H, BG);
            // Polka dots on the background.
            for y in (40..H).step_by(14) {
                for x in ((y / 14 % 2) * 7..W).step_by(14) {
                    g.rect(x, y, 1, 1, 0xF6E6C8);
                }
            }
            // Header band with a light stripe; the close button.
            g.rect(0, 0, W, 38, PINK);
            g.rect(0, 34, W, 4, PINK_D);
            for x in (0..W).step_by(8) {
                g.rect(x, 31, 4, 2, PINK_L);
            }
            let close_hot = hover == Some(Hit::Close);
            g.panel((W - 22, 7, 15, 15), if close_hot { RED } else { PINK_L }, INK, None);
            if let Some(t) = &self.tabs {
                t.paint(g.px, W, tab_hover);
            }
            // Fields.
            for (field, _) in FIELDS {
                let y = row_y(field);
                let on = f.enabled(field);
                let focused = f.focus == Some(field);
                let fill = if !on { 0xF0EAE0 } else if focused { 0xEEF7FF } else { WHITE };
                g.panel((BOX_X, y, BOX_W, 14), fill, if focused { FOCUS } else if on { INK } else { SOFT }, Some(0xE8D8B8));
                if Form::has_arrows(field) && on {
                    for (hx, hit) in [(BOX_X, Hit::Prev(field)), (BOX_X + BOX_W - 13, Hit::Next(field))] {
                        let hot = hover == Some(hit);
                        g.panel((hx, y, 13, 14), if hot { 0xFFE590 } else { YELLOW }, INK, None);
                        g.rect(hx + 1, y + 12, 11, 1, YELLOW_D);
                        // Little pixel triangle pointing left or right.
                        let left = matches!(hit, Hit::Prev(_));
                        for i in 0..4 {
                            let ax = if left { hx + 4 + i } else { hx + 8 - i };
                            let h = 1 + i * 2;
                            g.rect(ax, y + 7 - h / 2, 1, h, INK);
                        }
                    }
                }
            }
            // Preview stage with a little floor.
            g.panel(PANEL, SKY, INK, Some(0xE8D8B8));
            g.rect(PANEL.0 + 1, PANEL.1 + PANEL.3 - 22, PANEL.2 - 2, 21, SKY_D);
            for x in (PANEL.0 + 3..PANEL.0 + PANEL.2 - 3).step_by(6) {
                g.rect(x, PANEL.1 + PANEL.3 - 22, 3, 1, 0x9ACBEA);
            }
            // Buttons.
            let (ok, cancel) = buttons(f.first);
            let okhot = hover == Some(Hit::Ok);
            g.panel(ok, if okhot { 0x9EF0AA } else { GREEN }, INK, Some(GREEN_D));
            g.rect(ok.0 + 2, ok.1 + ok.3 - 3, ok.2 - 4, 2, GREEN_D);
            if let Some(c) = cancel {
                let hot = hover == Some(Hit::Cancel);
                g.panel(c, if hot { 0xFFB0B0 } else { RED }, INK, Some(RED_D));
                g.rect(c.0 + 2, c.1 + c.3 - 3, c.2 - 4, 2, RED_D);
            }
        }
        // Text (drawn crisp at unit resolution, scaled up with the rest).
        self.text("MPets", 38, 2, self.big, WHITE);
        match &self.tabs {
            Some(t) => t.label(self.dib.dc(), self.font),
            None => self.text("Tạo người bạn nhỏ trên màn hình", 38, 19, self.font, INK),
        }
        self.text("×", W - 18, 6, self.bold, INK);
        for (field, label) in FIELDS {
            let y = row_y(field);
            let on = f.enabled(field);
            self.text(label, LABEL_X, y + 1, self.font, if on { INK } else { SOFT });
            let mut v = f.value(field);
            if f.focus == Some(field) && caret {
                v.push('|');
            }
            if Form::has_arrows(field) {
                self.text_center(&v, (BOX_X + 13, y, BOX_W - 26, 14), self.font, if on { INK } else { SOFT });
            } else {
                self.text(&v, BOX_X + 4, y + 1, self.font, INK);
            }
        }
        let (ok, cancel) = buttons(f.first);
        self.text_center(if f.first { "BẮT ĐẦU!" } else { "LƯU" }, (ok.0, ok.1, ok.2, ok.3 - 2), self.bold, INK);
        if let Some(c) = cancel {
            self.text_center("HUỶ", (c.0, c.1, c.2, c.3 - 2), self.bold, INK);
        }
        let hint = if photo_note { "Nhân vật từ ảnh giữ nguyên trang phục" } else { "◀ ▶ để đổi · gõ để sửa chữ · Enter để xong" };
        self.text(hint, LABEL_X, H - 48, self.font, SOFT);
        self.text_center(&f.name, (PANEL.0, PANEL.1 + PANEL.3 - 20, PANEL.2, 18), self.bold, INK);

        // Scale up, make it opaque (GDI text clears alpha) and cut the window corners.
        let p = self.p as usize;
        let (ww, wh) = (W as usize * p, H as usize * p);
        let low: Vec<u32> = self.dib.buffer().iter().map(|c| c | 0xFF00_0000).collect();
        let logo = self.logo.clone();
        let buf = self.win.buffer();
        for y in 0..wh {
            let src = &low[(y / p) * W as usize..];
            for (x, o) in buf[y * ww..(y + 1) * ww].iter_mut().enumerate() {
                *o = src[x / p];
            }
        }
        for (cx, cy) in [(0, 0), (W - 1, 0), (0, H - 1), (W - 1, H - 1)] {
            for yy in 0..p {
                for xx in 0..p {
                    buf[(cy as usize * p + yy) * ww + cx as usize * p + xx] = 0;
                }
            }
        }
        // Logo and preview at full resolution.
        blend(buf, ww, &logo, 8 * p, 4 * p);
        let (pw, ph, _) = preview;
        let floor = (PANEL.1 + PANEL.3 - 22) as usize * p;
        let x = (PANEL.0 as usize + PANEL.2 as usize / 2) * p - pw / 2;
        blend(buf, ww, preview, x, floor.saturating_sub(*ph));
    }
}

/// Draws a premultiplied image over the buffer.
pub(crate) fn blend(buf: &mut [u32], ww: usize, img: &(usize, usize, Vec<u32>), ox: usize, oy: usize) {
    let (w, h, px) = img;
    for y in 0..*h {
        for x in 0..*w {
            let c = px[y * w + x];
            let a = c >> 24;
            let i = (oy + y) * ww + ox + x;
            if a == 0 || i >= buf.len() || ox + x >= ww {
                continue;
            }
            let d = buf[i];
            let m = |s: u32| ((((c >> s) & 0xFF) + ((d >> s) & 0xFF) * (255 - a) / 255).min(255)) << s;
            buf[i] = 0xFF00_0000 | m(16) | m(8) | m(0);
        }
    }
}

/// Shows the creation window (first run) or the profile editor. `photo`: preview of the current
/// photo character, if there is one. Returns None if an edit was cancelled.
/// `at`: center of the tab window this one replaces. Also gives the tab to open next, if one
/// was clicked (the edits are kept then).
pub fn run(current: &Profile, photo: Option<(usize, usize, Vec<u32>)>, first: bool, at: Option<(i32, i32)>) -> (Option<Profile>, Switch) {
    let p = if first { crate::import::fit_scale(W, H) } else { tabs::scale() };
    let (sw, sh) = (W * p, H * p);
    let (mut wx, mut wy) = tabs::origin(at, sw, sh);
    let mut window = PetWindow::create(WinKind::Dialog);
    window.set_title("MPets - Cài đặt");
    window.resize(sw, sh);
    let hwnd = window.hwnd as usize;
    let mut kinds = vec!["Người"];
    kinds.extend(Species::ALL.iter().map(|s| s.name()));
    kinds.push("Bể cá");
    if photo.is_some() {
        kinds.push("Nhân vật từ ảnh");
    }
    let kind = match current.kind {
        0 => 0,
        1 => 1 + Species::ALL.iter().position(|s| *s == current.species).unwrap_or(0),
        3 => TANK,
        _ => kinds.len() - 1,
    };
    let mut form = Form {
        name: current.name.clone(),
        kind: kind.min(kinds.len() - 1),
        kinds,
        three_d: current.three_d,
        wear: current.wear,
        owned: current.owned.clone(),
        look: current.look,
        pers: current.personality,
        addr: current.address.clone(),
        me: current.self_word.clone(),
        focus: Some(Field::Name),
        first,
    };
    let logo = Character::cat(0).mini(Key::Happy, 28 * p as usize);
    let dib = Dib::new(W, H);
    let font = win::pixel_font(10, false);
    let tabs = (!first).then(|| TabRow::new(dib.dc(), font, 38, Tab::Profile));
    let mut ui = Ui { win: window, dib, p, font, bold: win::pixel_font(11, true), big: win::pixel_font(15, true), logo, tabs };
    // Same scale for both wave frames so the figure does not jump.
    let (box_w, box_h) = (((PANEL.2 - 6) * p) as usize, ((PANEL.3 - 34) * p) as usize);
    // Both frames of the little greeting, rendered once per change of the form.
    let make_preview = |form: &Form| -> Vec<(usize, usize, Vec<u32>)> {
        if let Some(sp) = form.species() {
            let keys = [Key::Stand, Key::Happy];
            if form.three_d {
                return Character::preview_3d(None, sp, form.wear, &keys, box_w, box_h);
            }
            return Character::animal_2d(sp, 1, form.wear).pictures(&keys, box_w, box_h);
        }
        if form.kind == 0 {
            let keys = [Key::Wave1, Key::Wave0];
            if form.three_d {
                return Character::preview_3d(Some(&form.look), Species::Cat, crate::look::Wear::default(), &keys, box_w, box_h);
            }
            return Character::person(1, &form.look).pictures(&keys, box_w, box_h);
        }
        if form.kind == TANK {
            return crate::aquarium::preview(box_w);
        }
        let p = photo.clone().unwrap_or((1, 1, vec![0]));
        vec![p.clone(), p]
    };

    let mut others = Vec::new();
    let mut wave = false;
    let mut flip = Instant::now();
    let mut drag: Option<(f32, f32)> = None;
    let mut dirty = true;
    let mut hover = None;
    let mut previews = make_preview(&form);
    let mut shown = false;
    let mut switch: Switch = None;
    let mut tab_hover = None;
    let started = Instant::now();
    let result = loop {
        if !win::pump() {
            win::post_quit();
            break if first { Some(form.profile()) } else { None };
        }
        let c = win::cursor();
        let unit = |c: (f32, f32), wx: i32, wy: i32| ((c.0 as i32 - wx).div_euclid(p), (c.1 as i32 - wy).div_euclid(p));
        let mut done = None;
        let mut changed = false;
        for ev in win::take_events() {
            if ev.hwnd != hwnd {
                others.push(ev);
                continue;
            }
            dirty = true;
            match ev.kind {
                EvKind::LDown => {
                    let (ux, uy) = unit(c, wx, wy);
                    if let Some(t) = ui.tabs.as_ref().and_then(|r| r.hit(ux, uy)) {
                        switch = Some((t, (wx + sw / 2, wy + sh / 2)));
                        done = Some(Some(form.profile()));
                        continue;
                    }
                    match form.hit(ux, uy) {
                        Some(Hit::Header) => drag = Some((c.0 - wx as f32, c.1 - wy as f32)),
                        Some(Hit::Prev(f)) => {
                            form.cycle(f, -1);
                            changed = true;
                        }
                        Some(Hit::Next(f)) => {
                            form.cycle(f, 1);
                            changed = true;
                        }
                        Some(Hit::Text(f)) => form.focus = Some(f),
                        Some(Hit::Ok) => done = Some(Some(form.profile())),
                        Some(Hit::Cancel) | Some(Hit::Close) => done = Some(if first { Some(form.profile()) } else { None }),
                        None => form.focus = None,
                    }
                }
                EvKind::Move => {
                    if let Some((ox, oy)) = drag {
                        wx = (c.0 - ox) as i32;
                        wy = (c.1 - oy) as i32;
                        ui.win.move_to(wx, wy);
                    }
                }
                EvKind::LUp | EvKind::CaptureLost => drag = None,
                EvKind::Escape | EvKind::Close if !first => done = Some(None),
                EvKind::Char(0x0D) => done = Some(Some(form.profile())),
                EvKind::Char(0x09) => {
                    // Tab goes to the next text field.
                    let order = [Field::Name, Field::Addr, Field::Me];
                    let i = form.focus.and_then(|f| order.iter().position(|o| *o == f)).map(|i| i + 1).unwrap_or(0);
                    form.focus = Some(order[i % order.len()]);
                }
                EvKind::Char(ch) => {
                    let focus = form.focus;
                    if let Some(s) = focus.and_then(|f| form.text_mut(f)) {
                        if ch == 0x08 {
                            s.pop();
                        } else if ch >= 0x20 && s.chars().count() < 24 {
                            if let Some(t) = char::from_u32(ch as u32) {
                                s.push(t);
                            }
                        }
                        changed = focus == Some(Field::Name);
                    }
                }
                _ => {}
            }
        }
        if let Some(r) = done {
            break r;
        }
        if changed {
            previews = make_preview(&form);
        }
        let (ux, uy) = unit(c, wx, wy);
        let h = form.hit(ux, uy).filter(|h| *h != Hit::Header);
        let th = ui.tabs.as_ref().and_then(|r| r.hit(ux, uy));
        if h != hover || th != tab_hover {
            hover = h;
            tab_hover = th;
            dirty = true;
        }
        if flip.elapsed() > Duration::from_millis(450) {
            flip = Instant::now();
            wave = !wave;
            dirty = true;
        }
        if dirty {
            dirty = false;
            let caret = (started.elapsed().as_millis() / 450) % 2 == 0;
            ui.draw(&form, hover, tab_hover, caret, &previews[wave as usize], form.kind > TANK);
            ui.win.present(wx, wy);
            if !shown {
                shown = true;
                ui.win.activate();
            }
        }
        std::thread::sleep(Duration::from_millis(16));
    };
    win::delete_font(ui.font);
    win::delete_font(ui.bold);
    win::delete_font(ui.big);
    drop(ui);
    win::requeue(others);
    (result, switch)
}

#[cfg(test)]
mod live {
    use super::*;

    /// Opens the window for 2 s and saves a screenshot: `MPETS_PREVIEW=dir cargo test setup_live -- --ignored`
    #[test]
    #[ignore]
    fn setup_live() {
        let dir = std::env::var("MPETS_PREVIEW").expect("MPETS_PREVIEW");
        unsafe {
            windows_sys::Win32::UI::HiDpi::SetProcessDpiAwarenessContext(
                windows_sys::Win32::UI::HiDpi::DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
            );
        }
        let shot = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(1500));
            let area = win::work_area();
            let p = crate::import::fit_scale(W, H);
            let (sw, sh) = (W * p, H * p);
            let (x, y) = ((area.left + area.right - sw) / 2, (area.top + area.bottom - sh) / 2);
            let r = RECT { left: x - 10, top: y - 10, right: x + sw + 10, bottom: y + sh + 10 };
            if let Some(px) = crate::mischief::capture(r) {
                let (w, h) = ((r.right - r.left) as u32, (r.bottom - r.top) as u32);
                let img = image::RgbaImage::from_fn(w, h, |x, y| {
                    let c = px[(y * w + x) as usize];
                    image::Rgba([(c >> 16) as u8, (c >> 8) as u8, c as u8, 255])
                });
                img.save(format!("{dir}/setup.png")).unwrap();
            }
            let wait = std::env::var("MPETS_SETUP_WAIT").ok().and_then(|v| v.parse().ok()).unwrap_or(300);
            std::thread::sleep(Duration::from_millis(wait));
            // Close it with Esc (the window has the keyboard focus).
            unsafe {
                use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
                keybd_event(VK_ESCAPE as u8, 0, 0, 0);
                keybd_event(VK_ESCAPE as u8, 0, KEYEVENTF_KEYUP, 0);
            }
        });
        let p = Profile {
            name: "Mi".into(),
            kind: std::env::var("MPETS_KIND").ok().and_then(|v| v.parse().ok()).unwrap_or(0),
            species: Species::Cat,
            three_d: false,
            wear: crate::look::Wear::default(),
            owned: Vec::new(),
            female: true,
            look: Look::for_gender(true),
            personality: 4,
            address: "chủ nhân".into(),
            self_word: "em".into(),
        };
        let r = run(&p, None, false, None);
        shot.join().unwrap();
        assert!(r.0.is_none());
    }
}
