use super::birds::{Kind, Pose, Sprite, KINDS};
use super::*;
use crate::bubble::{self, Icon, Panel, PanelItem, Stat};

/// Bubble levels of the poultry yard; the livestock yard has the same ones `HERD_SHIFT` higher.
pub const LEVEL0: u32 = 1760;
const ROOT: u32 = LEVEL0;
const L_BUY: u32 = 1761;
const L_FLOCK: u32 = 1762;
const L_PLACE: u32 = 1763;
const BIRD0: u32 = 1770;
pub const LEVEL_LAST: u32 = 1799;

const ICON_GRAIN: &[&str] = &["..KKKKK..", ".KwwwwwK.", "..KKKKK..", ".KwwwwwK.", "KwwyywwwK", "KwyyyywwK", "KwwyywwwK", "KwwwwwwwK", ".KKKKKKK.", ".y.y..y..", "y..y.y..y"];
const ICON_HAY: &[&str] = &["..l..l..l", ".l.ll.l..", "l.l.l.l.l", ".lylylyl.", "KKKKKKKKK", "KyyyyyyyK", "KyKyKyKyK", "KyyyyyyyK", ".KKKKKKK."];
const ICON_MILK: &[&str] = &["...KKK...", "..KkkkK..", "...KkK...", "..KkkkK..", ".KHkkkkK.", ".KHkkkGK.", ".KHkkkGK.", ".KkkkkGK.", "..KKKKK.."];
const ICON_BARN: &[&str] = &["...RRR....", "..RRRRR...", ".RRRRRRR..", ".rHrrrHr.b", ".rrHrHrr.b", ".rrrHrrrbb", "LLLLLLLLLL", "LLLLLbbbLL"];
const ICON_EGGS: &[&str] = &["..KK.KK..", ".KWWKWWK.", ".KWHKWHK.", "KKWWKWWKK", "KbKbKbKbK", "KbbbbbbbK", ".KbKbKbK.", "..KKKKK.."];
const ICON_COIN: &[&str] = &["..KKKKK..", ".KYYYYYK.", "KYYnnnYYK", "KYYnYYYYK", "KYYnYYYYK", "KYYnnnYYK", ".KYYYYYK.", "..KKKKK.."];
const ICON_SKULL: &[&str] = &["..KKKKK..", ".KHHHHHK.", "KHHHHHHHK", "KHKKHKKHK", "KHKKHKKHK", "KHHHKHHHK", ".KHHHHHK.", "..KHKHK..", "..KKKKK.."];
const ICON_YARD: &[&str] = &["..RRR....", ".RRRRR...", "RRRRRRR..", ".KbbbK.b.", ".KbKbK.bb", "LLLLLLLLL", "LLLLLuuLL", "LLLLuuuuL"];
const ICON_GATE_SHUT: &[&str] = &["Kb.....bK", "Kb.....bK", "KbwwwwwbK", "KbKKKKKbK", "Kb.....bK", "KbwwwwwbK", "KbKKKKKbK", "Kb.....bK", "LLLLLLLLL"];
const ICON_GATE_OPEN: &[&str] = &["Kbw....bK", "Kbw....bK", "KbwK...bK", "KbwK...bK", "KbwK...bK", "KbwK...bK", "KbwK...bK", "Kb.K...bK", "LLLLLLLLL"];
const ICON_BOX: &[&str] = &["KKKKKKKKKK", "KwwwyywwwK", "KKKKKKKKKK", ".KwwyywwK.", ".KwwyywwK.", ".KwwwwwwK.", ".KwwwwwwK.", ".KKKKKKKK."];
const SIZE_ART: [&[&str]; 3] = [
    &["..........", "...RRR....", "..KbbbK...", "LLLLLLLL..", "LLLLLLLL.."],
    &["...RRR....", "..RRRRR...", "..KbbbK...", "LLLLLLLLLL", "LLLLLLuuLL"],
    &["...RRR.......", "..RRRRR......", "..KbbbK.b..b.", "LLLLLLLLLLLLL", "LLLLLLLLLuuuL", "LLLLLLLLuuuuL"],
];
const STAT_HEALTH: &[&str] = &["..KKK..", "..KRK..", "KKKRKKK", "KRRRRRK", "KKKRKKK", "..KRK..", "..KKK.."];
const STAT_GROW: &[&str] = &["...K...", "..KLK..", ".KLLLK.", "KLLLLLK", "KKKLKKK", "..KLK..", "..KKK.."];

const ICON_SADDLE: &[&str] = &["...KKK.....", "...KFK.....", "..KRRRK.KK.", "..KRRRKKwwK", ".KKKRKKwwwK", "KwwwRwwwwKK", "KwwwwwwwK..", "KwKKKKwwK..", "KwK..KwK...", "KK...KKK..."];
const ICON_LEAD: &[&str] = &[".RRR.......", "R...R......", "R...R......", ".RRR.......", "..R........", "..R....KKK.", "...R..KYYYK", "....RRKYKYK", "......KYYYK", ".......KKK."];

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

/// A bird as a bubble icon, blown up by whole pixels.
fn bird_icon(s: &Sprite, dead: bool) -> Icon {
    let mut c = Cells::new(s.w + 2, s.h + 2);
    let (cx, feet) = (c.w as f32 / 2.0, (c.h - 2) as f32);
    s.draw(&mut c, cx, feet, 1.0, Pose::Stand, s.h, dead, (0x8A_8F98, if dead { 0.6 } else { 0.0 }));
    let ps = ((48.0 * win::system_scale()) as i32 / c.w.max(c.h)).clamp(1, 3);
    let (w, h) = (c.w * ps, c.h * ps);
    Icon::Pixels(w as usize, h as usize, (0..w * h).map(|i| c.get(i % w / ps, i / w / ps)).collect())
}

fn kind_line(k: &Kind) -> String {
    let mut s = k.name.to_string();
    if k.herd {
        s += &match k.goods {
            _ if k.lay <= 0.0 => ", chạy nhanh, cưỡi được, biết đâu lại là kỳ lân".to_string(),
            g => format!(", cho {} {} phút một lần, bán {} xu", g.name(), (k.lay / 60.0) as u32, k.egg_price),
        };
    } else if k.lay > 0.0 {
        s += &format!(", đẻ trứng {} phút một lần, trứng bán {} xu", (k.lay / 60.0) as u32, k.egg_price);
    } else {
        s += ", gáy mỗi sáng, có trống thì trứng gà mới nở";
    }
    if k.swims {
        s += if k.herd { ", thích tắm bùn" } else { ", thích bơi" };
    }
    s
}

impl Farm {
    /// The level a command is chosen from again and again, shown anew after it.
    pub fn level_after(&self, id: u32) -> Option<u32> {
        let level = match id.checked_sub(self.shift())? {
            c if (BUY0..BUY0 + KINDS.len() as u32).contains(&c) => Some(L_BUY),
            c if (SELL0..SELL0 + MAX_BIRDS as u32).contains(&c) => Some(L_FLOCK),
            _ => None,
        };
        level.map(|l| l + self.shift())
    }

    /// Level that tells about bird `i`.
    pub fn bird_level(i: usize) -> u32 {
        BIRD0 + i as u32
    }

    /// The bubbles of `level`, and what the info card beside them says.
    pub fn panel(&self, level: u32, coins: u32) -> Panel {
        let mut p = self.level_panel(level.saturating_sub(self.shift()), coins);
        for i in &mut p.items {
            i.id += self.shift();
        }
        p
    }

    /// The button that sends the pet over to look after the yard: people only.
    fn tend_item(&self) -> Option<PanelItem> {
        let (name, _) = self.keeper.as_ref().filter(|k| k.1)?;
        Some(item(TEND, Icon::Rows(bubble::ICON_CARE), RED, &format!("Nhờ {name} chăm chuồng: cho ăn, nhặt đồ, dọn dẹp")))
    }

    fn level_panel(&self, level: u32, coins: u32) -> Panel {
        match level {
            L_BUY => self.buy_panel(coins),
            L_FLOCK => self.flock_panel(),
            L_PLACE => {
                let pick = |on: bool| if on { GOLD } else { GREEN };
                let mut items: Vec<PanelItem> = ["Chuồng nhỏ", "Chuồng vừa", "Chuồng lớn"].iter().enumerate().map(|(i, t)| item(SIZE0 + i as u32, Icon::Rows(SIZE_ART[i]), pick(self.size == i), t)).collect();
                items.push(item(TOGGLE, Icon::Rows(ICON_BOX), PINK, &format!("Cất {}", self.title().to_lowercase())));
                items.push(back());
                Panel { items, stats: Vec::new(), split: 0, card: vec!["Cỡ chuồng".into(), "Kéo chuồng bằng chuột để đặt ở bất kỳ đâu.".into()] }
            }
            _ => match self.birds.get(level.wrapping_sub(BIRD0) as usize) {
                Some(b) => self.bird_panel(level - BIRD0, b),
                None => self.root_panel(coins),
            },
        }
    }

    fn feed_item(&self) -> PanelItem {
        if self.herd { item(FEED, Icon::Rows(ICON_HAY), GREEN, "Đổ cỏ vào máng") } else { item(FEED, Icon::Rows(ICON_GRAIN), ORANGE, "Rải thóc") }
    }

    fn yard_icon(&self) -> &'static [&'static str] {
        if self.herd { ICON_BARN } else { ICON_YARD }
    }

    fn root_panel(&self, coins: u32) -> Panel {
        let rows = Icon::Rows;
        let egg_coins: u32 = self.eggs.iter().map(|e| KINDS[e.kind].egg_price).sum();
        let mut items = vec![
            self.feed_item(),
            PanelItem { label: if self.eggs.is_empty() { String::new() } else { format!("+{egg_coins} xu") }, enabled: !self.eggs.is_empty(), ..if self.herd { item(EGGS, rows(ICON_MILK), GOLD, "Nhặt hết sữa, len, nấm để bán") } else { item(EGGS, rows(ICON_EGGS), GOLD, "Nhặt hết trứng để bán") } },
            item(CLEAN, rows(crate::props::BROOM), BLUE, "Dọn chuồng và phân trên màn hình"),
            if self.door_open {
                item(DOOR, rows(ICON_GATE_OPEN), GOLD, "Đóng cửa, gọi cả đàn về chuồng")
            } else {
                item(DOOR, rows(ICON_GATE_SHUT), GREEN, "Mở cửa cho cả đàn ra chơi trên màn hình")
            },
        ];
        items.extend(self.tend_item());
        items.push(item(LAMP, rows(crate::aquarium::ICON_LAMP), if self.lamp { GOLD } else { GRAY }, if self.lamp { "Tắt đèn cho cả đàn đi ngủ" } else { "Bật đèn gọi cả đàn dậy" }));
        if self.birds.iter().any(|b| b.dead) {
            items.push(item(BURY, rows(ICON_SKULL), GRAY, "Dọn con đã chết"));
        }
        let split = items.len();
        items.extend([
            item(L_BUY, rows(ICON_COIN), GOLD, if self.herd { "Mua gia súc" } else { "Mua gà vịt" }),
            item(L_FLOCK, bird_icon(&Sprite::new(KINDS.iter().find(|k| k.herd == self.herd).unwrap_or(&KINDS[0]), 0, false, false), false), PINK, "Cả đàn: xem từng con, bán bớt"),
            item(L_PLACE, rows(self.yard_icon()), GRAY, "Cỡ chuồng, cất chuồng"),
        ]);
        let n = self.living().count();
        let mean = |f: fn(&Bird) -> f32| self.living().map(f).sum::<f32>() / n.max(1) as f32;
        let clean = (1.0 - self.dirt()) * 100.0;
        let (full, health) = (100.0 - mean(|b| b.hunger), mean(|b| b.health));
        let mut stats = vec![Stat { value: clean / 100.0, color: BLUE, icon: bubble::STAT_CLEAN }];
        let mut card = vec![self.title().to_string(), format!("{}/{} con, bạn có {coins} xu", self.birds.len(), self.max()), format!("Chuồng sạch {clean:.0}%")];
        if n > 0 {
            stats.push(Stat { value: full / 100.0, color: ORANGE, icon: bubble::STAT_FOOD });
            stats.push(Stat { value: health / 100.0, color: RED, icon: STAT_HEALTH });
            card[2] += &format!(", no {full:.0}%, khỏe {health:.0}%");
        }
        if !self.eggs.is_empty() {
            card.push(if self.herd {
                format!("Có {} món để nhặt, bấm vào từng món để bán.", self.eggs.len())
            } else {
                format!("Có {} quả trứng, bấm vào trứng để nhặt. Trứng để lâu có trống thì nở.", self.eggs.len())
            });
        }
        let out = self.birds.iter().filter(|b| b.out.is_some()).count();
        if out > 0 {
            card.push(format!("{out} con đang chơi ngoài màn hình. Kéo một con thả vào chuồng để đưa nó về."));
        } else {
            card.push("Giữ chuột kéo một con ra khỏi chuồng để nó đi dạo trên màn hình.".into());
        }
        if self.night {
            card.push(if self.late { "Trời tối rồi, cả đàn đã vào chuồng ngủ. Bật đèn để gọi dậy." } else { "Đèn đang tắt, cả đàn đã vào chuồng ngủ. Bật đèn để gọi dậy." }.into());
        }
        card.extend(self.birds.iter().filter(|b| b.dead).map(|b| b.state()));
        Panel { items, stats, card, split }
    }

    fn buy_panel(&self, coins: u32) -> Panel {
        let full = self.birds.len() >= self.max();
        let mut items: Vec<PanelItem> = KINDS
            .iter()
            .enumerate()
            .filter(|(_, k)| k.herd == self.herd && !k.rare())
            .map(|(i, k)| PanelItem {
                id: BUY0 + i as u32,
                icon: bird_icon(&Sprite::new(k, 0, false, false), false),
                enabled: !full && coins >= k.price,
                color: GREEN,
                tip: kind_line(k),
                label: format!("{} xu", k.price),
            })
            .collect();
        items.push(back());
        let note = if full { "Chuồng đã đầy, bán bớt để mua thêm." } else if self.herd { "Nuôi hai con cùng loại thì chúng sinh con." } else { "Nuôi gà mái cùng gà trống thì trứng nở ra gà con." };
        Panel { items, stats: Vec::new(), split: 0, card: vec![if self.herd { "Mua gia súc" } else { "Mua gà vịt" }.into(), format!("{}/{} con, bạn có {coins} xu", self.birds.len(), self.max()), note.into()] }
    }

    fn flock_panel(&self) -> Panel {
        let mut items: Vec<PanelItem> = self
            .birds
            .iter()
            .enumerate()
            .map(|(i, b)| PanelItem {
                id: Farm::bird_level(i),
                icon: bird_icon(&b.sprite, b.dead),
                enabled: true,
                color: if b.dead {
                    GRAY
                } else if b.hunger > 70.0 {
                    ORANGE
                } else {
                    GREEN
                },
                tip: b.state(),
                label: b.name.clone(),
            })
            .collect();
        items.push(back());
        let mut card = vec!["Cả đàn".to_string()];
        card.extend(self.birds.iter().map(|b| b.state()));
        if self.birds.is_empty() {
            card.push("Chưa có con nào.".into());
        }
        Panel { items, stats: Vec::new(), split: 0, card }
    }

    fn bird_panel(&self, i: u32, b: &Bird) -> Panel {
        let mut items = if b.dead {
            vec![item(BURY, Icon::Rows(ICON_SKULL), GRAY, "Dọn con đã chết")]
        } else {
            let mut v = Vec::new();
            if let Some((pet, human)) = &self.keeper {
                let name = &b.name;
                if self.rideable(name) {
                    v.push(item(RIDE0 + i, Icon::Rows(ICON_SADDLE), GOLD, &format!("Cho {pet} cưỡi {name}")));
                    v.push(item(WALK0 + i, Icon::Rows(ICON_LEAD), GREEN, &format!("Bảo {pet} dắt {name} đi dạo")));
                } else {
                    let id = if self.herd { RIDE0 } else { CATCH0 };
                    let how = if *human { "bắt rồi bế" } else { "bắt rồi ngậm" };
                    v.push(item(id + i, Icon::Rows(bubble::ICON_REACH), GOLD, &format!("Bảo {pet} đuổi {how} {name}")));
                }
                let (pat, chase) = if *human { ("vuốt ve", "đuổi theo") } else { ("làm quen", "rượt") };
                v.push(item(PAT0 + i, Icon::Rows(if *human { bubble::ICON_HAND } else { bubble::ICON_PAW }), PINK, &format!("Bảo {pet} tới {pat} {}", b.name)));
                v.push(item(CHASE0 + i, Icon::Rows(crate::props::BALL), BLUE, &format!("Bảo {pet} {chase} {} chơi", b.name)));
            }
            v.extend([
                self.feed_item(),
                PanelItem { label: format!("{} xu", b.price()), ..item(SELL0 + i, Icon::Rows(ICON_COIN), GOLD, &format!("Bán {}", b.name)) },
            ]);
            v
        };
        items.push(item(L_FLOCK, Icon::Rows(self.yard_icon()), GREEN, "Xem cả đàn"));
        items.push(item(ROOT, Icon::Rows(bubble::ICON_BACK), GRAY, self.title()));
        let stats = vec![
            Stat { value: 1.0 - b.hunger / 100.0, color: ORANGE, icon: bubble::STAT_FOOD },
            Stat { value: b.health / 100.0, color: RED, icon: STAT_HEALTH },
            Stat { value: b.growth, color: GREEN, icon: STAT_GROW },
        ];
        let card = vec![format!("{}, {}", b.name, b.info().name.to_lowercase()), format!("No {:.0}%, khỏe {:.0}%, lớn {:.0}%", 100.0 - b.hunger, b.health, b.growth * 100.0), b.state()];
        Panel { items, stats, card, split: 0 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Draws the bubbles over an animal's head: `MPETS_PREVIEW=dir cargo test animal_bubbles -- --ignored`
    #[test]
    #[ignore]
    fn animal_bubbles() {
        let dir = std::env::var("MPETS_PREVIEW").unwrap_or_else(|_| ".".into());
        for (herd, id) in [(true, "horse"), (false, "hen")] {
            let mut f = Farm::empty(herd);
            f.on = true;
            f.pos = Some((700, 700));
            f.keeper = Some(("Bống".into(), true));
            f.add_bird(crate::farm::birds::kind_index(id).unwrap(), 1.0);
            let level = f.level_of(&f.birds[0].name).unwrap();
            let area = RECT { left: 0, top: 0, right: 1920, bottom: 1040 };
            bubble::BubbleMenu::open_dock(f.panel(level, 100), f.animal_rect(level).unwrap(), area, 1.25).shot(&format!("{dir}/bubbles_{id}.png"));
        }
    }
}
