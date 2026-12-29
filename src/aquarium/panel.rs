use super::scene::SCENES;
use super::*;
use crate::bubble::{self, Icon, Panel, PanelItem, Stat};

/// Bubble levels of the tank.
pub const LEVEL0: u32 = 1600;
const ROOT: u32 = LEVEL0;
const L_BUY: u32 = 1601;
const L_SCHOOL: u32 = 1602;
const L_SCENE: u32 = 1603;
const L_DECOR: u32 = 1604;
const L_GEAR: u32 = 1605;
const L_PLACE: u32 = 1606;
const FISH0: u32 = 1610;
pub const LEVEL_LAST: u32 = 1619;

/// How many entries of `GEAR` are machines and helpers; the rest is decoration.
const MACHINES: usize = 4;

const ICON_NET: &[&str] = &["..KKKKK....", ".KkGkGkK...", "KkGkGkGkK..", "KGkGkGkGK..", "KkGkGkGkK..", ".KkGkGkK...", "..KKKKKbb..", ".......bbb.", "........bbb", ".........bb"];
const ICON_WATER: &[&str] = &["....K....", "...KBK...", "...KBK...", "..KBBBK..", ".KBuBBBK.", "KBuBBBBBK", "KBuBBBBBK", "KBBuBBBBK", ".KBBBBBK.", "..KKKKK.."];
const ICON_FOOD: &[&str] = &["..KKKKK..", ".KRRRRRK.", ".KKKKKKK.", ".KHHHHHK.", ".KHOOKHK.", ".KOOOOHK.", ".KHOOKHK.", ".KHHHHHK.", ".KKKKKKK.", "..o.o.o..", ".o.o.o..."];
const ICON_FISH: &[&str] = &["...KKKK...K", ".KKOOOOK.KK", "KOOOHOOOKOK", "KOKOHOOOOOK", "KOOOHOOOKOK", ".KKOOOOK.KK", "...KKKK...K"];
pub const ICON_LAMP: &[&str] = &["..KKKKK..", ".KnYYYYK.", "KnYYYYYYK", "KnYYYYYYK", "KYYYYYYYK", ".KYYYYYK.", "..KYYYK..", "..KKKKK..", "..KGGGK..", "...KKK..."];
const ICON_SKULL: &[&str] = &["..KKKKK..", ".KHHHHHK.", "KHHHHHHHK", "KHKKHKKHK", "KHKKHKKHK", "KHHHKHHHK", ".KHHHHHK.", "..KHKHK..", "..KKKKK.."];
const ICON_COIN: &[&str] = &["..KKKKK..", ".KYYYYYK.", "KYYnnnYYK", "KYYnYYYYK", "KYYnYYYYK", "KYYnnnYYK", ".KYYYYYK.", "..KKKKK.."];
const ICON_PLANT: &[&str] = &["....L....", "..L.l.L..", "..l.l.l..", "L.lLl.l.L", "l.l.lLl.l", ".ll.l.ll.", "..llllll.", "..KKKKK..", ".KyyyyyK.", "KKKKKKKKK"];
const ICON_CASTLE: &[&str] = &["K.K.K.K.K", "KKKKKKKKK", "KGGGGGGGK", "KGKGGGKGK", "KGGGGGGGK", "KGGKKKGGK", "KGGKKKGGK", "KGGKKKGGK", "KKKKKKKKK"];
const ICON_FILTER: &[&str] = &["KKKKKKK..", "KUUUUUKK.", "KUkUkUKGK", "KUUUUUKGK", "KKKKKKKGK", "......KGK", "......KGK", "..u...KGK", ".u.u..KKK"];
const ICON_AIR: &[&str] = &["...uu....", "...uu..u.", ".u.......", "....uuu..", "....uHu..", ".uu.uuu..", ".uu......", "...KKKK..", "..KGGGGK.", "..KKKKKK."];
const ICON_PLACE: &[&str] = &["KKKKKKKKK", "KHHHHHHHK", "KHHHHHHHK", "KHHHHHHHK", "KHHHHHUUK", "KHHHHHUUK", "KKKKKKKKK", "...KKK...", "..KKKKK.."];
const ICON_BOX: &[&str] = &["KKKKKKKKKK", "KwwwyywwwK", "KKKKKKKKKK", ".KwwyywwK.", ".KwwyywwK.", ".KwwwwwwK.", ".KwwwwwwK.", ".KKKKKKKK."];
const SIZE_ART: [&[&str]; 3] = [
    &[".........", "..KKKKK..", "..KuuuK..", "..KBBBK..", "..KKKKK.."],
    &["KKKKKKK..", "KuuuuuK..", "KBBBBBK..", "KBBBBBK..", "KKKKKKK.."],
    &["KKKKKKKKKK", "KuuuuuuuuK", "KBBBBBBBBK", "KBBBBBBBBK", "KBBBBBBBBK", "KBBBBBBBBK", "KKKKKKKKKK"],
];
const STAT_HEALTH: &[&str] = &["..KKK..", "..KRK..", "KKKRKKK", "KRRRRRK", "KKKRKKK", "..KRK..", "..KKK.."];
const STAT_GROW: &[&str] = &["...K...", "..KLK..", ".KLLLK.", "KLLLLLK", "KKKLKKK", "..KLK..", "..KKK.."];

const BLUE: u32 = 0xFF5A_A9E6;
const GREEN: u32 = 0xFF7C_E38B;
const ORANGE: u32 = 0xFFF4_A259;
const PINK: u32 = 0xFFFF_7EB6;
const RED: u32 = 0xFFFF_4D6D;
const GOLD: u32 = 0xFFFF_B703;
const GRAY: u32 = 0xFF9A_A0A6;

fn item(id: u32, icon: Icon, color: u32, tip: &str) -> PanelItem {
    PanelItem { id, icon, enabled: true, color, tip: tip.to_string(), label: String::new() }
}

fn back() -> PanelItem {
    item(ROOT, Icon::Rows(bubble::ICON_BACK), GRAY, "Quay lại")
}

/// The fish as a bubble icon, blown up by whole pixels.
fn fish_icon(s: &Sprite, dead: bool) -> Icon {
    let mut c = Cells::new(s.w + 2, s.h + 2);
    let mid = (c.w as f32 / 2.0, c.h as f32 / 2.0);
    s.draw(&mut c, mid.0, mid.1, 1.0, 0.0, 0.0, dead, (0x8A8F98, if dead { 0.6 } else { 0.0 }));
    let ps = ((48.0 * win::system_scale()) as i32 / c.w.max(c.h)).clamp(1, 3);
    let (w, h) = (c.w * ps, c.h * ps);
    Icon::Pixels(w as usize, h as usize, (0..w * h).map(|i| c.get(i % w / ps, i / w / ps)).collect())
}

/// A small view of landscape `i`.
fn scene_icon(i: usize) -> Icon {
    let (w, h) = SIZES[0];
    let mut full = Cells::new(w, h);
    full.fill(0, 0, w, h, 0x9AD8FF, 1.0);
    scene::draw(&mut full, i, h - 5);
    full.fill(0, h - 4, w, 4, 0xEBCB92, 1.0);
    // The empty water at the top is left out.
    let (top, iw) = (h / 3, (42.0 * win::system_scale()) as i32);
    let ih = iw * (h - top) / w;
    Icon::Pixels(iw as usize, ih as usize, (0..iw * ih).map(|p| full.get((p % iw) * w / iw, top + (p / iw) * (h - top) / ih)).collect())
}

impl Tank {
    /// The level a command is chosen from again and again, shown anew after it.
    pub fn level_after(id: u32) -> Option<u32> {
        match id {
            c if (BUY0..BUY0 + KINDS.len() as u32).contains(&c) => Some(L_BUY),
            c if (SCENE0..SCENE0 + SCENES.len() as u32).contains(&c) => Some(L_SCENE),
            c if (GEAR0..GEAR0 + MACHINES as u32).contains(&c) => Some(L_GEAR),
            c if (GEAR0..GEAR0 + GEAR.len() as u32).contains(&c) => Some(L_DECOR),
            _ => None,
        }
    }

    /// Level that tells about fish `i`.
    pub fn fish_level(i: usize) -> u32 {
        FISH0 + i as u32
    }

    /// The bubbles of `level`, and what the info card beside them says.
    pub fn panel(&self, level: u32, coins: u32) -> Panel {
        let have = format!("Bạn có {coins} xu");
        match level {
            L_BUY => self.buy_panel(coins),
            L_SCHOOL => self.school_panel(),
            L_SCENE => {
                let mut items: Vec<PanelItem> = SCENES
                    .iter()
                    .enumerate()
                    .map(|(i, s)| {
                        let on = self.scene == Some(i);
                        PanelItem {
                            id: SCENE0 + i as u32,
                            icon: scene_icon(i),
                            enabled: self.scenes[i] || coins >= s.2,
                            color: if on { GOLD } else { GREEN },
                            tip: if on { format!("{}, bấm để cất", s.1) } else { s.1.to_string() },
                            label: if self.scenes[i] { String::new() } else { format!("{} xu", s.2) },
                        }
                    })
                    .collect();
                items.push(back());
                Panel { items, stats: Vec::new(), split: 0, card: vec!["Tiểu cảnh".into(), have, "Mua một lần, đổi qua lại thoải mái.".into()] }
            }
            L_DECOR | L_GEAR => {
                let (range, title) = if level == L_GEAR { (0..MACHINES, "Thiết bị") } else { (MACHINES..GEAR.len(), "Đồ trang trí") };
                let mut items: Vec<PanelItem> = range
                    .map(|i| {
                        let g = &GEAR[i];
                        let icon = match g.0 {
                            Gear::Filter => ICON_FILTER,
                            Gear::Air => ICON_AIR,
                            g => view::gear_art(g).unwrap_or(ICON_PLANT),
                        };
                        PanelItem {
                            id: GEAR0 + i as u32,
                            icon: Icon::Rows(icon),
                            enabled: self.owned[i] || coins >= g.3,
                            color: if self.placed[i] { GOLD } else { BLUE },
                            tip: format!("{}: {}", g.2, g.4),
                            label: if self.owned[i] { String::new() } else { format!("{} xu", g.3) },
                        }
                    })
                    .collect();
                items.push(back());
                Panel { items, stats: Vec::new(), split: 0, card: vec![title.into(), have, "Viền vàng là đang đặt trong bể.".into()] }
            }
            L_PLACE => {
                let pick = |on: bool| if on { GOLD } else { GREEN };
                let mut items: Vec<PanelItem> = ["Bể nhỏ", "Bể vừa", "Bể lớn"].iter().enumerate().map(|(i, t)| item(SIZE0 + i as u32, Icon::Rows(SIZE_ART[i]), pick(self.size == i), t)).collect();
                if !self.main {
                    items.push(item(TOGGLE, Icon::Rows(ICON_BOX), PINK, "Cất bể cá"));
                }
                items.push(back());
                Panel { items, stats: Vec::new(), split: 0, card: vec!["Cỡ bể".into(), "Kéo bể bằng chuột để đặt ở bất kỳ đâu.".into()] }
            }
            _ => match self.fish.get(level.wrapping_sub(FISH0) as usize) {
                Some(f) => self.fish_panel(level - FISH0, f),
                None => self.root_panel(coins),
            },
        }
    }

    fn root_panel(&self, coins: u32) -> Panel {
        let rows = Icon::Rows;
        let lit = |on: bool, color: u32| if on { GOLD } else { color };
        let mut items = vec![
            item(FEED, rows(ICON_FOOD), ORANGE, "Cho cá ăn"),
            item(CHANGE, rows(ICON_WATER), lit(self.change.is_some(), BLUE), "Thay nước"),
            item(NET, rows(ICON_NET), lit(self.tool == Tool::Net, GREEN), "Cầm vợt vớt cá, bấm lần nữa để cất"),
            item(SPONGE, rows(view::tool_art(false).0), lit(self.tool == Tool::Sponge, GREEN), "Cọ rêu trên kính, bấm lần nữa để cất"),
        ];
        if self.fish.iter().any(|f| f.dead) {
            items.push(item(BURY, rows(ICON_SKULL), GRAY, "Vớt cá chết"));
        }
        // Looking after the fish along the top, the rest along the bottom.
        items.push(item(LIGHT, rows(ICON_LAMP), lit(self.light, GRAY), if self.light { "Tắt đèn" } else { "Bật đèn" }));
        let split = items.len();
        items.extend([
            item(L_BUY, rows(ICON_COIN), GOLD, "Mua cá"),
            item(L_SCHOOL, rows(ICON_FISH), PINK, "Đàn cá: xem từng con, bán cá"),
            item(L_SCENE, rows(ICON_PLANT), GREEN, "Tiểu cảnh"),
            item(L_DECOR, rows(ICON_CASTLE), 0xFF8E_6BD9, "Đồ trang trí"),
            item(L_GEAR, rows(ICON_FILTER), BLUE, "Thiết bị: máy lọc, sục khí, ốc, trai"),
            item(L_PLACE, rows(ICON_PLACE), GRAY, if self.main { "Cỡ bể" } else { "Cỡ bể, cất bể" }),
        ]);
        if self.main {
            items.push(item(crate::cmd::SETTINGS, rows(bubble::ICON_GEAR), GRAY, "Cài đặt"));
        }
        let n = self.living().count();
        let mean = |f: fn(&Fish) -> f32| self.living().map(f).sum::<f32>() / n.max(1) as f32;
        let (clean, full, health) = (100.0 - self.dirt, 100.0 - mean(|f| f.hunger), mean(|f| f.health));
        let mut stats = vec![Stat { value: clean / 100.0, color: BLUE, icon: bubble::STAT_CLEAN }];
        let mut card = vec![self.title.clone(), format!("{}/{MAX_FISH} con, bạn có {coins} xu", self.fish.len()), format!("Nước sạch {clean:.0}%")];
        if n > 0 {
            stats.push(Stat { value: full / 100.0, color: ORANGE, icon: bubble::STAT_FOOD });
            stats.push(Stat { value: health / 100.0, color: RED, icon: STAT_HEALTH });
            card[2] += &format!(", cá no {full:.0}%, khỏe {health:.0}%");
        }
        card.extend(self.fish.iter().filter(|f| f.dead || f.out.is_some()).map(|f| f.state()));
        if !self.light {
            card.push("Tắt đèn rồi, cá đang ngủ. Bật đèn để gọi cá dậy.".into());
        }
        if self.pearl_ready() {
            card.push("Trai đang mở, bấm vào để lấy ngọc.".into());
        }
        Panel { items, stats, card, split }
    }

    fn buy_panel(&self, coins: u32) -> Panel {
        let full = self.fish.len() >= MAX_FISH;
        let mut items: Vec<PanelItem> = KINDS
            .iter()
            .enumerate()
            .map(|(i, k)| PanelItem {
                id: BUY0 + i as u32,
                icon: fish_icon(&Sprite::new(k, 0, 1.0, false), false),
                enabled: !full && coins >= k.price,
                color: BLUE,
                tip: format!("{}, cỡ {}{}", k.name, k.size_name(), k.habit()),
                label: format!("{} xu", k.price),
            })
            .collect();
        items.push(back());
        let note = if full { "Bể đã đầy, bán bớt để mua thêm." } else { "Con to làm nước bẩn nhanh hơn con nhỏ." };
        Panel { items, stats: Vec::new(), split: 0, card: vec!["Mua cá".into(), format!("{}/{MAX_FISH} con, bạn có {coins} xu", self.fish.len()), note.into()] }
    }

    fn school_panel(&self) -> Panel {
        let mut items: Vec<PanelItem> = self
            .fish
            .iter()
            .enumerate()
            .map(|(i, f)| PanelItem {
                id: Tank::fish_level(i),
                icon: fish_icon(&f.sprite, f.dead),
                enabled: true,
                color: if f.dead {
                    GRAY
                } else if f.out.is_some() {
                    RED
                } else if f.hunger > 70.0 {
                    ORANGE
                } else {
                    GREEN
                },
                tip: f.state(),
                label: f.name.clone(),
            })
            .collect();
        items.push(back());
        let mut card = vec!["Đàn cá".to_string()];
        card.extend(self.fish.iter().map(|f| f.state()));
        if self.fish.is_empty() {
            card.push("Chưa có con nào.".into());
        }
        Panel { items, stats: Vec::new(), split: 0, card }
    }

    fn fish_panel(&self, i: u32, f: &Fish) -> Panel {
        let mut items = if f.dead {
            vec![item(BURY, Icon::Rows(ICON_SKULL), GRAY, "Vớt cá chết")]
        } else {
            vec![
                item(FEED, Icon::Rows(ICON_FOOD), ORANGE, "Cho cá ăn"),
                PanelItem { label: format!("{} xu", f.price()), ..item(SELL0 + i, Icon::Rows(ICON_COIN), GOLD, &format!("Bán {}", f.name)) },
            ]
        };
        items.push(item(L_SCHOOL, Icon::Rows(ICON_FISH), GREEN, "Xem cả đàn"));
        items.push(item(ROOT, Icon::Rows(bubble::ICON_TANK), BLUE, "Bể cá"));
        let stats = vec![
            Stat { value: 1.0 - f.hunger / 100.0, color: ORANGE, icon: bubble::STAT_FOOD },
            Stat { value: f.health / 100.0, color: RED, icon: STAT_HEALTH },
            Stat { value: f.growth, color: GREEN, icon: STAT_GROW },
        ];
        let mut card = vec![format!("{}, {}", f.name, f.info().name.to_lowercase()), format!("No {:.0}%, khỏe {:.0}%, lớn {:.0}%", 100.0 - f.hunger, f.health, f.growth * 100.0)];
        if f.dead {
            card.push("Đã chết".into());
        } else if let Some(o) = &f.out {
            card.push(if o.home.is_some() && !f.info().amphibious() {
                "Sống khỏe trong bong bóng nước. Kéo đi đâu cũng được, thả vào bể để về nhà.".into()
            } else if f.info().amphibious() { "Đang dạo chơi bên ngoài, kéo vào bể lúc nào cũng được.".into() } else { format!("Đang ở ngoài nước, còn {}:{:02}. Kéo vào bể ngay!", o.left as u32 / 60, o.left as u32 % 60) });
        }
        Panel { items, stats, card, split: 0 }
    }
}
