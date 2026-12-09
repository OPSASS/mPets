use std::time::Duration;

use windows_sys::Win32::Foundation::RECT;
use windows_sys::Win32::Graphics::Gdi::HFONT;

use crate::character::{blit_rows, rows_size, Character, Key};
use crate::look::{Look, Wear};
use crate::setup::{blend, BG, GREEN, GREEN_D, INK, PINK, PINK_D, PINK_L, RED, SKY, SKY_D, SOFT, WHITE, YELLOW, YELLOW_D};
use crate::tabs::{self, Switch, Tab, TabRow};
use crate::voxel::Species;
use crate::win::{self, Dib, EvKind, PetWindow, WinKind};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Slot {
    Hat,
    Acc,
    Outfit,
    Neck,
    Head,
    Face,
}

impl Slot {
    fn for_people(self) -> bool {
        matches!(self, Slot::Hat | Slot::Acc | Slot::Outfit)
    }
}

pub struct Item {
    pub id: &'static str,
    pub name: &'static str,
    pub price: u32,
    pub slot: Slot,
    /// Option index in its slot (see `Look` and `Wear`).
    pub value: u8,
    icon: &'static [&'static str],
}

/// Shop icon for menus.
pub const ICON: &[&str] = &["Y.Y.Y.Y", "YYYYYYY", "YRYYYRY", "YYYYYYY", "KKKKKKK"];

pub const ITEMS: &[Item] = &[
    Item { id: "hat5", name: "Vương miện", price: 40, slot: Slot::Hat, value: 5, icon: &["Y.Y.Y.Y", "YYYYYYY", "YRYYYRY", "YYYYYYY"] },
    Item { id: "hat6", name: "Mũ tiệc", price: 15, slot: Slot::Hat, value: 6, icon: &["...H...", "..KMK..", ".KYMYK.", "KMMYMMK", "KKKKKKK"] },
    Item { id: "hat7", name: "Vòng hoa", price: 25, slot: Slot::Hat, value: 7, icon: &[".P...Y.", "PYP.YMY", ".P...Y.", "LLLLLLL"] },
    Item { id: "acc4", name: "Khăn quàng", price: 20, slot: Slot::Acc, value: 4, icon: &["BBUBBUB", "BUBBUBB", "....BU.", "....UB."] },
    Item { id: "acc5", name: "Kính râm", price: 18, slot: Slot::Acc, value: 5, icon: &["KKKKKKKKK", "KSSKKKSSK", ".KK...KK."] },
    Item { id: "outfit7", name: "Áo dài", price: 45, slot: Slot::Outfit, value: 7, icon: &["..KYK..", ".KuuuK.", "KuuuuuK", ".KuuuK.", ".KuuuK.", ".KuuuK.", "..KuK.."] },
    Item { id: "outfit8", name: "Hoodie", price: 30, slot: Slot::Outfit, value: 8, icon: &[".KtttK.", "KtKKKtK", "KtttttK", "KtKKKtK", "KtttttK"] },
    Item { id: "neck1", name: "Vòng chuông", price: 12, slot: Slot::Neck, value: 1, icon: &[".KKKKK.", "KR...RK", "KR...RK", ".KRYRK.", "...Y..."] },
    Item { id: "neck2", name: "Nơ cổ", price: 15, slot: Slot::Neck, value: 2, icon: &["rr.rr", "rrKrr", "rr.rr"] },
    Item { id: "neck3", name: "Khăn yếm", price: 15, slot: Slot::Neck, value: 3, icon: &["BBBBBBB", ".BBHBB.", "..BBB..", "...B..."] },
    Item { id: "head1", name: "Nơ hồng", price: 10, slot: Slot::Head, value: 1, icon: &["MM.MM", "MMmMM", "MM.MM"] },
    Item { id: "head2", name: "Mũ tiệc", price: 15, slot: Slot::Head, value: 2, icon: &["...H...", "..KMK..", ".KYMYK.", "KMMYMMK", "KKKKKKK"] },
    Item { id: "head3", name: "Vương miện", price: 40, slot: Slot::Head, value: 3, icon: &["Y.Y.Y.Y", "YYYYYYY", "YRYYYRY", "YYYYYYY"] },
    Item { id: "head4", name: "Mũ len", price: 20, slot: Slot::Head, value: 4, icon: &["...H...", ".UUUUU.", "UUUUUUU", "HHHHHHH"] },
    Item { id: "face1", name: "Kính râm", price: 18, slot: Slot::Face, value: 1, icon: &["KKKKKKKKK", "KSSKKKSSK", ".KK...KK."] },
    Item { id: "outfit9", name: "Đồ ngủ", price: 20, slot: Slot::Outfit, value: 9, icon: &[".KpppK.", "KpBppBK", "KppBppK", ".KpppK.", ".KpBpK.", ".KpKpK."] },
    Item { id: "outfit10", name: "Sơ mi caro", price: 25, slot: Slot::Outfit, value: 10, icon: &[".KRrRK.", "KRrRrRK", "KrRrRrK", "KRrRrRK", ".KSSSK.", ".KSKSK."] },
    Item { id: "outfit11", name: "Áo phao", price: 35, slot: Slot::Outfit, value: 11, icon: &[".KOOOK.", "KOOOOOK", "KoooooK", "KOOOOOK", "KoooooK", ".KSKSK."] },
    Item { id: "outfit12", name: "Váy công chúa", price: 50, slot: Slot::Outfit, value: 12, icon: &["..KuK..", ".KuHuK.", "..KuK..", ".KuuuK.", "KuuHuuK", "KuuuuuK", "KKKKKKK"] },
    Item { id: "hat8", name: "Mũ phù thủy", price: 30, slot: Slot::Hat, value: 8, icon: &[".....Kv", "....KvK", "...KvK.", "..KvvK.", ".KYYYK.", "KvvvvvK"] },
    Item { id: "hat9", name: "Tai mèo", price: 20, slot: Slot::Hat, value: 9, icon: &["K.....K", "KK...KK", "KPK.KPK", "KKKKKKK"] },
    Item { id: "hat10", name: "Mũ cao bồi", price: 30, slot: Slot::Hat, value: 10, icon: &["..KbbbK..", "..KbbbK..", "..KhhhK..", "KbbbbbbbK"] },
    Item { id: "acc6", name: "Ba lô", price: 25, slot: Slot::Acc, value: 6, icon: &[".KbbbK.", "KbKKKbK", "KbbbbbK", "KbhhhbK", "KbbbbbK", ".KKKKK."] },
    Item { id: "acc7", name: "Đồng hồ", price: 35, slot: Slot::Acc, value: 7, icon: &["..KKK..", ".KYYYK.", "KYHHHYK", "KYHKHYK", "KYHHHYK", ".KYYYK.", "..KKK.."] },
    Item { id: "head5", name: "Mũ phù thủy", price: 30, slot: Slot::Head, value: 5, icon: &[".....Kv", "....KvK", "...KvK.", "..KvvK.", ".KYYYK.", "KvvvvvK"] },
    Item { id: "head6", name: "Vòng hoa", price: 25, slot: Slot::Head, value: 6, icon: &[".P...Y.", "PYP.YMY", ".P...Y.", "LLLLLLL"] },
    Item { id: "head7", name: "Mũ cao bồi", price: 30, slot: Slot::Head, value: 7, icon: &["..KbbbK..", "..KbbbK..", "..KhhhK..", "KbbbbbbbK"] },
    Item { id: "face2", name: "Kính tròn", price: 15, slot: Slot::Face, value: 2, icon: &[".KKK.KKK.", "K...K...K", "K...K...K", ".KKK.KKK."] },
    Item { id: "face3", name: "Kính tim", price: 20, slot: Slot::Face, value: 3, icon: &["RR.RR.RR.RR", "RRRRRKRRRRR", ".RRR...RRR.", "..R.....R.."] },
    Item { id: "neck4", name: "Khăn len", price: 20, slot: Slot::Neck, value: 4, icon: &["RHRHRHRHR", "HRHRHRHRH", "......RH.", "......HR.", "......RH.", "......K.K"] },
    Item { id: "neck5", name: "Vòng ngọc trai", price: 35, slot: Slot::Neck, value: 5, icon: &["k.......k", "Kk.....kK", ".kK...Kk.", "..kKkKk..", "....P....", "...PPP...", "....P...."] },
];

/// The shop item that unlocks option `value` of `slot`, if that option is not free.
pub fn item_for(slot: Slot, value: u8) -> Option<&'static Item> {
    ITEMS.iter().find(|i| i.slot == slot && i.value == value)
}

/// Whether a look/wear option may be chosen: free ones always, shop ones once bought.
pub fn unlocked(slot: Slot, value: u8, owned: &[String]) -> bool {
    item_for(slot, value).is_none_or(|i| owned.iter().any(|o| o == i.id))
}

/// Furniture from a mod, as the shop sells it.
#[derive(Clone)]
pub struct Decor {
    /// `folder/id` (see `mods::ModItem`).
    pub key: String,
    pub name: &'static str,
    pub price: u32,
    pub pic: crate::mods::Pic,
}

/// One card of the shop: something to wear, or furniture to stand on the desktop.
#[derive(Clone, Copy)]
enum Card<'a> {
    Wear(&'static Item),
    Decor(&'a Decor),
}

impl Card<'_> {
    fn name(&self) -> &str {
        match self {
            Card::Wear(it) => it.name,
            Card::Decor(d) => d.name,
        }
    }

    fn price(&self) -> u32 {
        match self {
            Card::Wear(it) => it.price,
            Card::Decor(d) => d.price,
        }
    }

    /// What `owned` keeps for it.
    fn id(&self) -> String {
        match self {
            Card::Wear(it) => it.id.to_string(),
            Card::Decor(d) => decor_id(&d.key),
        }
    }
}

/// The id kept in `owned` once furniture `key` is bought.
pub fn decor_id(key: &str) -> String {
    format!("mod:{key}")
}

/// Everything the shop reads and changes.
#[derive(Clone)]
pub struct State {
    pub coins: u32,
    pub owned: Vec<String>,
    pub look: Look,
    pub wear: Wear,
    /// The pet is the built-in person (otherwise a built-in animal).
    pub human: bool,
    pub species: Species,
    pub three_d: bool,
    /// Photo character: wears the animal accessories (hat, glasses, neckwear) drawn on its photo.
    pub photo: Option<image::RgbaImage>,
    /// Furniture the mods sell, and the keys of what stands on the desktop.
    pub decor: Vec<Decor>,
    pub placed: Vec<String>,
}

impl State {
    fn worn(&self, c: Card) -> bool {
        let it = match c {
            Card::Wear(it) => it,
            Card::Decor(d) => return self.placed.contains(&d.key),
        };
        match it.slot {
            Slot::Hat => self.look.hat == it.value,
            Slot::Acc => self.look.accessory == it.value,
            Slot::Outfit => self.look.outfit == it.value,
            Slot::Neck => self.wear.neck == it.value,
            Slot::Head => self.wear.head == it.value,
            Slot::Face => self.wear.face == it.value,
        }
    }

    fn put_on(&mut self, it: &Item, on: bool) {
        let v = if on { it.value } else { 0 };
        match it.slot {
            Slot::Hat => self.look.hat = v,
            Slot::Acc => self.look.accessory = v,
            Slot::Outfit => self.look.outfit = v,
            Slot::Neck => self.wear.neck = v,
            Slot::Head => self.wear.head = v,
            Slot::Face => self.wear.face = v,
        }
    }

    fn owns(&self, c: Card) -> bool {
        let id = c.id();
        self.owned.iter().any(|o| *o == id)
    }

    /// Puts on or takes off a thing to wear; stands furniture on the desktop or puts it away.
    fn use_card(&mut self, c: Card, on: bool) {
        match c {
            Card::Wear(it) => self.put_on(it, on),
            Card::Decor(d) if on => self.placed.push(d.key.clone()),
            Card::Decor(d) => self.placed.retain(|k| *k != d.key),
        }
    }

    /// Click on a card: buy it (and use it), or use it or stop using it.
    fn click(&mut self, c: Card) -> bool {
        if self.owns(c) {
            let on = !self.worn(c);
            self.use_card(c, on);
            return true;
        }
        if self.coins < c.price() {
            return false;
        }
        self.coins -= c.price();
        self.owned.push(c.id());
        self.use_card(c, true);
        true
    }

    fn items(&self) -> Vec<&'static Item> {
        let people = self.human && self.photo.is_none();
        ITEMS.iter().filter(|i| i.slot.for_people() == people).collect()
    }

    /// The cards shown: things to wear, then the mods' furniture.
    fn cards(&self) -> Vec<Card<'_>> {
        self.items().into_iter().map(Card::Wear).chain(self.decor.iter().map(Card::Decor)).collect()
    }
}

const W: i32 = 360;
const COLS: i32 = 3;
const CARD: (i32, i32) = (74, 70);
/// Card rows shown at once; the rest scroll.
const VIS_ROWS: i32 = 3;
/// Scroll bar beside the cards.
const BAR: Rect = (GRID.0 + COLS * (CARD.0 + 6) - 2, GRID.1, 7, VIS_ROWS * (CARD.1 + 6) - 6);
const GRID: (i32, i32) = (10, 62);
const PANEL_W: i32 = 92;

type Rect = (i32, i32, i32, i32);

fn card(i: usize, scroll: i32) -> Rect {
    let (c, r) = (i as i32 % COLS, i as i32 / COLS - scroll);
    (GRID.0 + c * (CARD.0 + 6), GRID.1 + r * (CARD.1 + 6), CARD.0, CARD.1)
}

fn shown(i: usize, scroll: i32) -> bool {
    (0..VIS_ROWS).contains(&(i as i32 / COLS - scroll))
}

fn max_scroll(n: usize) -> i32 {
    ((n as i32 + COLS - 1) / COLS - VIS_ROWS).max(0)
}

fn button(i: usize, scroll: i32) -> Rect {
    let c = card(i, scroll);
    (c.0 + 5, c.1 + c.3 - 20, c.2 - 10, 16)
}

pub(crate) fn size() -> (i32, i32) {
    (W, height())
}

fn height() -> i32 {
    GRID.1 + VIS_ROWS * (CARD.1 + 6) + 30
}

fn panel(h: i32) -> Rect {
    (W - PANEL_W - 10, GRID.1, PANEL_W, h - GRID.1 - 30)
}

fn inside(r: Rect, x: i32, y: i32) -> bool {
    x >= r.0 && y >= r.1 && x < r.0 + r.2 && y < r.1 + r.3
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Hit {
    Card(usize),
    /// The scroll bar: true for its upper half.
    Scroll(bool),
    Close,
    Header,
}

fn hit(n: usize, scroll: i32, x: i32, y: i32) -> Option<Hit> {
    if inside((W - 22, 7, 15, 15), x, y) {
        return Some(Hit::Close);
    }
    if (0..38).contains(&y) {
        return Some(Hit::Header);
    }
    if max_scroll(n) > 0 && inside((BAR.0 - 2, BAR.1, BAR.2 + 4, BAR.3), x, y) {
        return Some(Hit::Scroll(y < BAR.1 + BAR.3 / 2));
    }
    (0..n).filter(|&i| shown(i, scroll)).find(|&i| inside(card(i, scroll), x, y)).map(Hit::Card)
}

/// Picture of the pet as it looks with the current clothes.
fn preview(st: &State, box_w: usize, box_h: usize) -> (usize, usize, Vec<u32>) {
    let keys = [Key::Stand];
    if let Some(img) = &st.photo {
        return crate::character::photo_picture(img, st.wear, box_w, box_h);
    }
    let mut v = if st.human {
        if st.three_d {
            Character::preview_3d(Some(&st.look), Species::Cat, Wear::default(), &keys, box_w, box_h)
        } else {
            Character::person(1, &st.look).pictures(&keys, box_w, box_h)
        }
    } else if st.three_d {
        Character::preview_3d(None, st.species, st.wear, &keys, box_w, box_h)
    } else {
        Character::animal_2d(st.species, 1, st.wear).pictures(&keys, box_w, box_h)
    };
    v.pop().unwrap_or((1, 1, vec![0]))
}

struct Ui {
    win: PetWindow,
    dib: Dib,
    p: i32,
    h: i32,
    font: HFONT,
    bold: HFONT,
    big: HFONT,
    logo: (usize, usize, Vec<u32>),
    tabs: TabRow,
}

impl Ui {
    fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, c: u32) {
        let hh = self.h;
        let px = self.dib.buffer();
        for yy in y.max(0)..(y + h).min(hh) {
            for xx in x.max(0)..(x + w).min(W) {
                px[(yy * W + xx) as usize] = 0xFF00_0000 | c;
            }
        }
    }

    fn panel(&mut self, (x, y, w, h): Rect, fill: u32, line: u32, shadow: Option<u32>) {
        if let Some(s) = shadow {
            self.rect(x + 2, y + h, w - 2, 2, s);
            self.rect(x + w, y + 2, 2, h - 2, s);
        }
        self.rect(x + 1, y, w - 2, h, line);
        self.rect(x, y + 1, w, h - 2, line);
        self.rect(x + 1, y + 1, w - 2, h - 2, fill);
    }

    fn text(&self, s: &str, r: Rect, font: HFONT, color: u32) {
        win::draw_text(self.dib.dc(), font, s, RECT { left: r.0, top: r.1, right: r.0 + r.2, bottom: r.1 + r.3 }, color);
    }

    fn center(&self, s: &str, (x, y, w, h): Rect, font: HFONT, color: u32) {
        let (tw, th) = win::measure_text(self.dib.dc(), font, s, w);
        self.text(s, (x + (w - tw) / 2, y + (h - th) / 2, tw + 2, th), font, color);
    }

    #[allow(clippy::too_many_arguments)]
    fn draw(&mut self, st: &State, items: &[Card], scroll: i32, hover: Option<Hit>, tab_hover: Option<Tab>, pic: &(usize, usize, Vec<u32>), note: &str) {
        let h = self.h;
        self.rect(0, 0, W, h, BG);
        self.rect(0, 0, W, 38, PINK);
        self.rect(0, 34, W, 4, PINK_D);
        for x in (0..W).step_by(8) {
            self.rect(x, 31, 4, 2, PINK_L);
        }
        self.panel((W - 22, 7, 15, 15), if hover == Some(Hit::Close) { RED } else { PINK_L }, INK, None);
        self.tabs.paint(self.dib.buffer(), W, tab_hover);
        // Coin purse.
        self.panel((10, 42, 96, 16), YELLOW, INK, Some(YELLOW_D));
        let most = max_scroll(items.len());
        if most > 0 {
            self.panel(BAR, 0xEFE4CF, INK, None);
            let len = (BAR.3 * VIS_ROWS / (VIS_ROWS + most)).max(14);
            let y = BAR.1 + (BAR.3 - len) * scroll / most;
            self.panel((BAR.0, y, BAR.2, len), PINK, INK, None);
        }
        for (i, &it) in items.iter().enumerate().filter(|(i, _)| shown(*i, scroll)) {
            let c = card(i, scroll);
            let hot = hover == Some(Hit::Card(i));
            self.panel(c, if hot { 0xFFFBEF } else { WHITE }, INK, Some(0xE8D8B8));
            let (owned, worn) = (st.owns(it), st.worn(it));
            let (fill, dark) = if worn {
                (SKY_D, SKY)
            } else if owned {
                (GREEN, GREEN_D)
            } else if st.coins >= it.price() {
                (YELLOW, YELLOW_D)
            } else {
                (0xE0D8D0, 0xC8BEB4)
            };
            let b = button(i, scroll);
            self.panel(b, fill, INK, None);
            self.rect(b.0 + 2, b.1 + b.3 - 3, b.2 - 4, 2, dark);
            // Item picture, scaled up.
            let (pw, ph, img) = match it {
                Card::Wear(it) => {
                    let (iw, ih) = rows_size(it.icon);
                    let k = (5usize).min(60 / iw.max(1)).min(26 / ih.max(1)).max(1);
                    let (pw, ph) = (iw * k, ih * k);
                    let mut img = vec![0u32; pw * ph];
                    blit_rows(&mut img, pw, ph, it.icon, 0, 0, k as i32);
                    (pw, ph, img)
                }
                Card::Decor(d) => crate::mods::fit(&d.pic, 60, 26),
            };
            let (x0, y0) = (c.0 + (c.2 - pw as i32) / 2, c.1 + 6 + (26 - ph as i32) / 2);
            let hh = self.h as usize;
            let back = if hot { 0xFFFBEF } else { WHITE };
            let buf = self.dib.buffer();
            for y in 0..ph {
                for x in 0..pw {
                    let px = img[y * pw + x];
                    let (bx, by) = (x0 as usize + x, y0 as usize + y);
                    if px >> 24 != 0 && by < hh {
                        let a = px >> 24;
                        let ch = |sh: u32| (((px >> sh) & 255) + ((back >> sh) & 255) * (255 - a) / 255).min(255) << sh;
                        buf[by * W as usize + bx] = 0xFF00_0000 | ch(16) | ch(8) | ch(0);
                    }
                }
            }
        }
        let pr = panel(h);
        self.panel(pr, SKY, INK, Some(0xE8D8B8));
        self.rect(pr.0 + 1, pr.1 + pr.3 - 18, pr.2 - 2, 17, SKY_D);

        self.text("Cửa hàng", (38, 2, 200, 18), self.big, WHITE);
        self.tabs.label(self.dib.dc(), self.font);
        self.text("×", (W - 18, 6, 12, 14), self.bold, INK);
        self.center(&format!("Xu: {}", st.coins), (10, 42, 96, 15), self.bold, INK);
        self.text(note, (114, 43, W - 124, 14), self.font, SOFT);
        for (i, &it) in items.iter().enumerate().filter(|(i, _)| shown(*i, scroll)) {
            let c = card(i, scroll);
            self.center(it.name(), (c.0 + 2, c.1 + 33, c.2 - 4, 14), self.font, INK);
            let decor = matches!(it, Card::Decor(_));
            let label = if st.worn(it) {
                if decor { "ĐANG ĐẶT" } else { "ĐANG MẶC" }.to_string()
            } else if st.owns(it) {
                if decor { "ĐẶT" } else { "MẶC" }.to_string()
            } else {
                format!("{} xu", it.price())
            };
            let b = button(i, scroll);
            self.center(&label, (b.0, b.1, b.2, b.3 - 2), self.bold, INK);
        }
        self.center("Xem thử", (pr.0, pr.1 + pr.3 - 18, pr.2, 16), self.bold, INK);

        let p = self.p as usize;
        let (ww, wh) = (W as usize * p, h as usize * p);
        let low: Vec<u32> = self.dib.buffer()[..(W * h) as usize].iter().map(|c| c | 0xFF00_0000).collect();
        let logo = self.logo.clone();
        let buf = self.win.buffer();
        for y in 0..wh {
            let src = &low[(y / p) * W as usize..];
            for (x, o) in buf[y * ww..(y + 1) * ww].iter_mut().enumerate() {
                *o = src[x / p];
            }
        }
        for (cx, cy) in [(0, 0), (W - 1, 0), (0, h - 1), (W - 1, h - 1)] {
            for yy in 0..p {
                for xx in 0..p {
                    buf[(cy as usize * p + yy) * ww + cx as usize * p + xx] = 0;
                }
            }
        }
        blend(buf, ww, &logo, 8 * p, 4 * p);
        let (pw, ph, _) = pic;
        let floor = (pr.1 + pr.3 - 18) as usize * p;
        let x = ((pr.0 + pr.2 / 2) as usize * p).saturating_sub(pw / 2);
        blend(buf, ww, pic, x, floor.saturating_sub(*ph));
    }
}

/// The shop window. Buying and wearing happen live; returns the final state when closed.
/// `at`: center of the tab window this one replaces. Also gives the tab to open next.
pub fn run(start: State, at: Option<(i32, i32)>) -> (State, Switch) {
    let mut st = start;
    let all = st.clone();
    let items = all.cards();
    let h = height();
    let mut scroll = 0;
    let p = tabs::scale();
    let (sw, sh) = (W * p, h * p);
    let (mut wx, mut wy) = tabs::origin(at, sw, sh);
    let mut window = PetWindow::create(WinKind::Dialog);
    window.set_title("Cửa hàng");
    window.resize(sw, sh);
    let hwnd = window.hwnd as usize;
    let dib = Dib::new(W, h);
    let font = win::pixel_font(10, false);
    let tabs = TabRow::new(dib.dc(), font, 38, Tab::Shop);
    let mut ui = Ui {
        win: window,
        tabs,
        dib,
        p,
        h,
        font,
        bold: win::pixel_font(10, true),
        big: win::pixel_font(15, true),
        logo: Character::cat(0).mini(Key::Happy, 28 * p as usize),
    };
    let pr = panel(h);
    let (box_w, box_h) = (((pr.2 - 8) * p) as usize, ((pr.3 - 26) * p) as usize);
    let mut pic = preview(&st, box_w, box_h);
    let mut note = String::from("Bấm món đồ để mua, mặc hoặc cởi ra.");
    let mut others = Vec::new();
    let mut drag: Option<(f32, f32)> = None;
    let mut hover = None;
    let mut dirty = true;
    let mut shown = false;
    let mut switch: Switch = None;
    let mut tab_hover = None;
    loop {
        if !win::pump() {
            win::post_quit();
            break;
        }
        let c = win::cursor();
        let (ux, uy) = ((c.0 as i32 - wx).div_euclid(p), (c.1 as i32 - wy).div_euclid(p));
        let mut done = false;
        for ev in win::take_events() {
            if ev.hwnd != hwnd {
                others.push(ev);
                continue;
            }
            dirty = true;
            match ev.kind {
                EvKind::Wheel(d) => scroll = (scroll - d.signum() as i32).clamp(0, max_scroll(items.len())),
                EvKind::LDown if ui.tabs.hit(ux, uy).is_some() => {
                    switch = ui.tabs.hit(ux, uy).map(|t| (t, (wx + sw / 2, wy + sh / 2)));
                    done = true;
                }
                EvKind::LDown => match hit(items.len(), scroll, ux, uy) {
                    Some(Hit::Scroll(up)) => scroll = (scroll + if up { -1 } else { 1 }).clamp(0, max_scroll(items.len())),
                    Some(Hit::Header) => drag = Some((c.0 - wx as f32, c.1 - wy as f32)),
                    Some(Hit::Close) => done = true,
                    Some(Hit::Card(i)) => {
                        let it = items[i];
                        let was_owned = st.owns(it);
                        let decor = matches!(it, Card::Decor(_));
                        if st.click(it) {
                            note = if !was_owned {
                                format!("Đã mua {}!", it.name())
                            } else if st.worn(it) {
                                format!("Đã {} {}.", if decor { "đặt" } else { "mặc" }, it.name())
                            } else {
                                format!("Đã {} {}.", if decor { "cất" } else { "cởi" }, it.name())
                            };
                            pic = preview(&st, box_w, box_h);
                        } else {
                            note = format!("Chưa đủ xu: cần {} xu.", it.price());
                        }
                    }
                    None => {}
                },
                EvKind::Move => {
                    if let Some((ox, oy)) = drag {
                        wx = (c.0 - ox) as i32;
                        wy = (c.1 - oy) as i32;
                        ui.win.move_to(wx, wy);
                    }
                }
                EvKind::LUp | EvKind::CaptureLost => drag = None,
                EvKind::Escape | EvKind::Close => done = true,
                _ => {}
            }
        }
        if done {
            break;
        }
        let hv = hit(items.len(), scroll, ux, uy).filter(|h| *h != Hit::Header);
        let th = ui.tabs.hit(ux, uy);
        if hv != hover || th != tab_hover {
            hover = hv;
            tab_hover = th;
            dirty = true;
        }
        if dirty {
            dirty = false;
            ui.draw(&st, &items, scroll, hover, tab_hover, &pic, &note);
            ui.win.present(wx, wy);
            if !shown {
                shown = true;
                ui.win.activate();
            }
        }
        std::thread::sleep(Duration::from_millis(16));
    }
    for f in [ui.font, ui.bold, ui.big] {
        win::delete_font(f);
    }
    drop(ui);
    win::requeue(others);
    (st, switch)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state(human: bool, coins: u32) -> State {
        State { coins, owned: Vec::new(), look: Look::for_gender(false), wear: Wear::default(), human, species: Species::Cat, three_d: false, photo: None, decor: Vec::new(), placed: Vec::new() }
    }

    #[test]
    fn buying_spends_coins_and_puts_the_item_on() {
        let mut st = state(false, 20);
        let crown = Card::Wear(ITEMS.iter().find(|i| i.id == "head3").unwrap());
        assert!(!st.click(crown), "too expensive");
        assert_eq!(st.coins, 20);
        let bow = Card::Wear(ITEMS.iter().find(|i| i.id == "head1").unwrap());
        assert!(st.click(bow));
        assert_eq!((st.coins, st.wear.head), (10, 1));
        // Clicking again takes it off; a third click puts it back on for free.
        assert!(st.click(bow));
        assert_eq!((st.coins, st.wear.head), (10, 0));
        assert!(st.click(bow));
        assert_eq!((st.coins, st.wear.head), (10, 1));
    }

    #[test]
    fn furniture_is_bought_once_then_put_out_and_away() {
        let mut st = state(true, 25);
        st.decor.push(Decor { key: "m/plant".into(), name: "Cây", price: 20, pic: (1, 1, vec![0xFF00_0000]) });
        let all = st.clone();
        let plant = *all.cards().last().unwrap();
        assert!(st.click(plant));
        assert_eq!((st.coins, st.placed.clone(), st.owned.clone()), (5, vec!["m/plant".to_string()], vec![decor_id("m/plant")]));
        assert!(st.click(plant));
        assert!(st.placed.is_empty() && st.coins == 5);
        assert!(st.click(plant));
        assert_eq!(st.placed.len(), 1);
    }

    #[test]
    fn people_and_animals_see_their_own_items() {
        assert!(state(true, 0).items().iter().all(|i| i.slot.for_people()));
        assert!(state(false, 0).items().iter().all(|i| !i.slot.for_people()));
        assert!(unlocked(Slot::Hat, 1, &[]), "free options stay free");
        assert!(!unlocked(Slot::Hat, 5, &[]));
        assert!(unlocked(Slot::Hat, 5, &["hat5".to_string()]));
    }

    #[test]
    fn every_card_and_button_fits_the_window() {
        for human in [true, false] {
            let n = state(human, 0).items().len();
            let h = height();
            assert!(BAR.0 + BAR.2 <= panel(h).0 - 2);
            for scroll in 0..=max_scroll(n) {
                for i in (0..n).filter(|&i| shown(i, scroll)) {
                    let c = card(i, scroll);
                    assert!(c.0 + c.2 < BAR.0 - 2 && c.1 + c.3 <= h - 4, "card {i}");
                    assert_eq!(hit(n, scroll, button(i, scroll).0 + 3, button(i, scroll).1 + 3), Some(Hit::Card(i)));
                }
            }
            let last = n - 1;
            assert!(shown(last, max_scroll(n)), "the last item can be scrolled to");
        }
    }
}

#[cfg(test)]
mod live {
    use super::*;

    /// Screenshots of the shop for a person and a dog: `MPETS_PREVIEW=dir cargo test shop_live -- --ignored`
    #[test]
    #[ignore]
    fn shop_live() {
        let dir = std::env::var("MPETS_PREVIEW").expect("MPETS_PREVIEW");
        unsafe {
            windows_sys::Win32::UI::HiDpi::SetProcessDpiAwarenessContext(
                windows_sys::Win32::UI::HiDpi::DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
            );
        }
        let photo = std::env::var("MPETS_PHOTO").ok().and_then(|p| image::open(p).ok()).map(|i| i.to_rgba8());
        for (name, human, photo) in [("shop_person", true, None), ("shop_pet", false, None), ("shop_photo", false, photo)] {
            if name == "shop_photo" && photo.is_none() {
                continue;
            }
            let mut st = State { coins: 37, owned: vec!["hat6".into(), "neck1".into(), "head7".into()], look: Look::for_gender(true), wear: Wear { neck: 1, head: 7, face: 0, coat: 0 }, human, species: Species::Dog, three_d: true, photo, decor: Vec::new(), placed: Vec::new() };
            st.look.hat = 6;
            let h = height();
            let dir = dir.clone();
            let shot = std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(1200));
                let area = win::work_area();
                let p = crate::import::fit_scale(W, h);
                let (sw, sh) = (W * p, h * p);
                let (x, y) = ((area.left + area.right - sw) / 2, (area.top + area.bottom - sh) / 2);
                let r = RECT { left: x, top: y, right: x + sw, bottom: y + sh };
                if let Some(px) = crate::mischief::capture(r) {
                    let (w, h) = ((r.right - r.left) as u32, (r.bottom - r.top) as u32);
                    let img = image::RgbaImage::from_fn(w, h, |x, y| {
                        let c = px[(y * w + x) as usize];
                        image::Rgba([(c >> 16) as u8, (c >> 8) as u8, c as u8, 255])
                    });
                    img.save(format!("{dir}/{name}.png")).unwrap();
                }
                unsafe {
                    use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
                    keybd_event(VK_ESCAPE as u8, 0, 0, 0);
                    keybd_event(VK_ESCAPE as u8, 0, KEYEVENTF_KEYUP, 0);
                }
            });
            run(st, None);
            shot.join().unwrap();
        }
    }
}
