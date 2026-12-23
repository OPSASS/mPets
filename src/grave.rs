mod garden;
mod wild;

use std::path::PathBuf;

use windows_sys::Win32::Foundation::RECT;

use crate::bubble::{self, Icon, Panel, PanelItem, Stat};
use crate::cells::{mix, noise, Cells};
use crate::config::now_secs;
use crate::rng::Rng;
use crate::sound::Sfx;
use crate::win::{self, EvKind, PetWindow, WinKind};
use wild::Critter;

const DAY: f32 = 24.0 * 3600.0;
/// A clean grave is buried in weeds after this long, and after `FATE_TIME` more either the pet
/// digs itself out or the place turns into a little wilderness.
const WEEDS_TIME: f32 = 3.0 * DAY;
/// The first grass always comes up within this long, offerings or not, so a new grave soon
/// shows life; only the growth after that is slowed by tending.
const SPROUT_TIME: f32 = 3600.0;
const SPROUT: f32 = 0.15;
const FATE_TIME: f32 = DAY;
const WILD_TIME: f32 = 2.0 * DAY;
const INCENSE_TIME: u64 = 15 * 60;
const FLOWERS_TIME: u64 = 24 * 3600;
const RICE_TIME: u64 = 6 * 3600;
const FLOWERS_PRICE: u32 = 2;
const RICE_PRICE: u32 = 3;
const REVIVE_PRICE: u32 = 50;
const MAX_GRAVES: usize = 3;
const MOW_TIME: f32 = 2.5;

/// Menu command ids.
pub const FIRST: u32 = 1500;
const INCENSE: u32 = 1500;
const FLOWERS: u32 = 1501;
const RICE: u32 = 1502;
const SICKLE: u32 = 1503;
const CLEAN: u32 = 1504;
const NEW_PET: u32 = 1505;
const REVIVE: u32 = 1506;
const REMOVE: u32 = 1507;
const SETTINGS: u32 = 1508;
pub const LAST: u32 = 1519;

/// Size of the gravestone picture in cells, and the row of the ground in it.
const W: i32 = 48;
const H: i32 = 76;
const GROUND: i32 = H - 1;

const BOWL: &[&str] = &["KKKKKKK", "KyyyyyK", ".KyyyK.", ".KKKKK."];
const RICE_ART: &[&str] = &["....b.b.", "....b.b.", "..KKbKb.", ".KHHHHK.", "KHHHHHHK", "KKKKKKKK", ".KUUUUK.", "..KKKK.."];
const BUNCH: &[&str] = &["..M.Y.M..", ".MMMYYMM.", "..MlYlM..", "...lll...", "...KlK...", "..KPPPK..", "..KPPPK..", "...KKK..."];
const ICON_INCENSE: &[&str] = &["..k...k..", ".k...k...", "..k...k..", "..O.O.O..", "..r.r.r..", "..r.r.r..", "..r.r.r..", "KKKKKKKKK", "KyyyyyyyK", ".KyyyyyK.", "..KKKKK.."];
const ICON_EGG: &[&str] = &["...KKK...", "..KHHHK..", ".KHHHHHK.", ".KHLLHHK.", "KHHLLHHHK", "KHHHHHMMK", "KHHHHHMMK", "KHLHHHHHK", ".KHHHLHK.", "..KKKKK.."];
const STAT_LEAF: &[&str] = &["....KKK", "..KKLLK", ".KLLlLK", "KLLlLLK", "KLlLLK.", "KlLKK..", "KKK...."];
const STAT_FLAME: &[&str] = &["...K...", "..KOK..", ".KOOK..", ".KOYOK.", "KOYYOK.", "KOYYOK.", ".KKKK.."];
const SICKLE_ART: &[&str] = &["..KKKKK...", ".KpppppK..", "KppKKKppK.", "KpK...KpK.", "KK.....KK.", "......KbK.", ".....KbK..", "....KbK...", "...KbK....", "...KK....."];

/// What became of a grave nobody looked after.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Fate {
    None,
    Wild,
    /// The pet dug itself out: an empty hole is left.
    Open,
}

pub struct Grave {
    pub name: String,
    /// Unix time of death, and up to when growth has been worked out.
    died: u64,
    at: u64,
    /// The pet buried here is the user's current one (still dead).
    pub ours: bool,
    /// Weeds 0..1, seconds spent fully overgrown, and how wild the place has become 0..1.
    weeds: f32,
    full_t: f32,
    wild: f32,
    fate: Fate,
    /// Unix times until which the offerings last.
    incense: u64,
    flowers: u64,
    rice: u64,
    seed: i32,
    /// Middle of the stone and the ground under it, screen px. None puts it on the main screen.
    pub pos: Option<(i32, i32)>,
    /// The stone coming up out of the ground 0..1.
    rise: f32,
    mow: Option<f32>,
    /// Dragged: offset from the cursor, or the last point of the sickle.
    grab: Option<i32>,
    cut: Option<(f32, f32)>,
    /// Small picture of the pet, its spirit over the incense.
    spirit: Option<(usize, usize, Vec<u32>)>,
    stone: Option<PetWindow>,
    bush: Option<PetWindow>,
    /// Growth stage and place the bush window shows.
    bush_key: (i32, i32, i32, i32),
    perches: Vec<(f32, f32)>,
    critters: Vec<Critter>,
    critter_t: f32,
    frame_t: f32,
}

#[derive(PartialEq, Eq, Debug)]
pub enum Act {
    None,
    NewPet,
    Revive,
    /// Open the app's settings, as the living pet's gear bubble does.
    Settings,
}

/// Every grave on the desktop.
pub struct Graves {
    pub list: Vec<Grave>,
    /// The sickle is in the user's hand.
    sickle: bool,
    tool_win: Option<PetWindow>,
    tool_idle: f32,
    /// Grave whose menu was opened last.
    menu_of: usize,
    /// Where the left button went down on a grave: a release close by is a click.
    press: Option<(f32, f32)>,
    hidden: bool,
    t: f32,
    ps: i32,
    k: f32,
    speed: f32,
    rng: Rng,
    pub notes: Vec<String>,
    pub sounds: Vec<Sfx>,
    pub restack: bool,
    pub changed: bool,
    /// The user's dead pet just dug itself out, at this screen position.
    pub risen: Option<(i32, i32)>,
}

fn file() -> PathBuf {
    crate::config::data_dir().join("graves.txt")
}

/// Weeds after `secs` more seconds of growth at pace `k`, and the seconds left over once they
/// are full. Sprouting runs at its own pace, the pace only slows what grows after.
fn grow(mut weeds: f32, mut secs: f32, k: f32) -> (f32, f32) {
    if weeds < SPROUT {
        let need = (SPROUT - weeds) / SPROUT * SPROUT_TIME;
        if secs < need {
            return (weeds + secs / SPROUT_TIME * SPROUT, 0.0);
        }
        secs -= need;
        weeds = SPROUT;
    }
    let rate = k * (1.0 - SPROUT) / WEEDS_TIME;
    let grown = weeds + secs * rate;
    if grown < 1.0 { (grown, 0.0) } else { (1.0, (grown - 1.0) / rate) }
}

impl Grave {
    fn new(name: String, now: u64, seed: i32) -> Grave {
        Grave {
            name,
            died: now,
            at: now,
            ours: true,
            weeds: 0.0,
            full_t: 0.0,
            wild: 0.0,
            fate: Fate::None,
            incense: 0,
            flowers: 0,
            rice: 0,
            seed,
            pos: None,
            rise: 1.0,
            mow: None,
            grab: None,
            cut: None,
            spirit: None,
            stone: None,
            bush: None,
            bush_key: (-1, 0, 0, 0),
            perches: Vec::new(),
            critters: Vec::new(),
            critter_t: 2.0,
            frame_t: 0.0,
        }
    }

    fn to_text(&self) -> String {
        let (x, y) = self.pos.unwrap_or((i32::MIN, 0));
        format!(
            "{}|{}|{}|{}|{:.4}|{:.0}|{:.4}|{}|{}|{}|{}|{}|{x}|{y}",
            self.name.replace(['|', '\n', '\r'], " "),
            self.died,
            self.at,
            self.ours as u8,
            self.weeds,
            self.full_t,
            self.wild,
            match self.fate {
                Fate::None => 0,
                Fate::Wild => 1,
                Fate::Open => 2,
            },
            self.incense,
            self.flowers,
            self.rice,
            self.seed
        )
    }

    fn parse(line: &str) -> Option<Grave> {
        let p: Vec<&str> = line.split('|').collect();
        if p.len() < 14 {
            return None;
        }
        let part = |i: usize| p[i].parse::<f32>().ok().filter(|v| v.is_finite()).map(|v| v.max(0.0));
        let mut g = Grave::new(p[0].to_string(), p[1].parse().ok()?, p[11].parse().ok()?);
        g.at = p[2].parse().ok()?;
        g.ours = p[3] == "1";
        g.weeds = part(4)?.min(1.0);
        g.full_t = part(5)?;
        g.wild = part(6)?.min(1.0);
        g.fate = match p[7] {
            "1" => Fate::Wild,
            "2" => Fate::Open,
            _ => Fate::None,
        };
        (g.incense, g.flowers, g.rice) = (p[8].parse().ok()?, p[9].parse().ok()?, p[10].parse().ok()?);
        let x: i32 = p[12].parse().ok()?;
        g.pos = (x != i32::MIN).then_some((x, p[13].parse().ok()?));
        Some(g)
    }

    /// Lets `secs` pass over the grave. `dice` (0..1) decides its fate when it comes to that;
    /// true when the pet digs itself out.
    fn age(&mut self, secs: f32, tended: bool, dice: f32) -> bool {
        if self.fate == Fate::Open {
            // The empty hole slowly fills in and grows over.
            self.weeds = grow(self.weeds, secs, 1.0).0;
            return false;
        }
        // A grave with offerings on it is visited: weeds take their time.
        let (weeds, mut over) = grow(self.weeds, secs, if tended { 0.4 } else { 1.0 });
        self.weeds = weeds;
        if self.fate == Fate::None && self.weeds >= 1.0 {
            self.full_t += over;
            if self.full_t < FATE_TIME {
                return false;
            }
            over = self.full_t - FATE_TIME;
            self.full_t = 0.0;
            if self.ours && dice < 0.5 {
                self.fate = Fate::Open;
                self.weeds = 0.2;
                return true;
            }
            self.fate = Fate::Wild;
        }
        if self.fate == Fate::Wild {
            self.wild = (self.wild + over / WILD_TIME).min(1.0);
        }
        false
    }

    /// Cuts `amount` of growth away, the wilderness before the weeds.
    fn trim(&mut self, amount: f32) {
        let wild = self.wild.min(amount);
        self.wild -= wild;
        self.weeds = (self.weeds - (amount - wild)).max(0.0);
        self.full_t = 0.0;
        if self.wild <= 0.0 && self.weeds < 0.5 && self.fate == Fate::Wild {
            self.fate = Fate::None;
        }
    }

    fn state(&self) -> &'static str {
        match self.fate {
            Fate::Open => "Mộ trống, có ai đó đã chui lên",
            Fate::Wild if self.wild > 0.5 => "Đã thành khu rừng nhỏ, chim thú kéo về ở",
            Fate::Wild => "Cây cối mọc um tùm, bắt đầu có chim về",
            Fate::None if self.weeds > 0.85 => "Rong rêu, dây leo phủ kín",
            Fate::None if self.weeds > 0.45 => "Cỏ mọc um tùm",
            Fate::None if self.weeds > 0.12 => "Cỏ bắt đầu mọc",
            Fate::None => "Sạch sẽ",
        }
    }

    /// Draws the stone, mound, offerings and the weeds in front of them.
    fn draw(&self, c: &mut Cells, t: f32, now: u64) {
        c.clear();
        let mid = W / 2;
        let g = self.weeds.max(self.wild);
        let moss = |x: i32, y: i32, rgb: u32| if noise(x + self.seed, y / 2 + y) < g * 0.75 - 0.12 { mix(rgb, if noise(x, y) > 0.5 { 0x4E8A2E } else { 0x6FAE3A }, 0.75) } else { rgb };
        // Headstone, sliding up out of the ground when new.
        let sunk = ((1.0 - self.rise.min(1.0)) * 30.0) as i32;
        let lean = if self.fate == Fate::Open { 0.22 } else { 0.0 };
        let (sw, sh) = (22, 27);
        let top = GROUND - 4 - sh + sunk;
        for y in 0..sh {
            let inset = [6, 4, 3, 2, 1, 1].get(y as usize).copied().unwrap_or(0);
            let shift = (lean * (sh - y) as f32) as i32;
            for x in inset..sw - inset {
                let (px, py) = (mid - sw / 2 + x + shift, top + y);
                if py > GROUND - 2 {
                    continue;
                }
                let edge = x == inset || x == sw - inset - 1 || y == 0 || (y < 6 && (x < [6, 6, 4, 3, 2, 1][y as usize] || x >= sw - [6, 6, 4, 3, 2, 1][y as usize]));
                let rgb = if edge {
                    0x2B2233
                } else if x == inset + 1 || y == 1 {
                    0xDCE0E8
                } else if x >= sw - inset - 3 {
                    0x8A909E
                } else if noise(x, y + 70) > 0.93 {
                    0x9AA0AC
                } else {
                    0xB4BAC6
                };
                c.set(px, py, if edge { rgb } else { moss(px, py, rgb) });
            }
        }
        if g > 0.6 || self.fate == Fate::Open {
            for (x, y) in [(5, 7), (6, 8), (6, 9), (7, 10), (8, 11), (8, 12), (9, 13), (8, 14)] {
                let (px, py) = (mid - sw / 2 + x + 11 + (lean * (sh - y) as f32) as i32, top + y + 8);
                if py < GROUND - 4 {
                    c.set(px, py, 0x4A4E5C);
                }
            }
        }
        // Mound of earth.
        for x in -20..=20i32 {
            let tall = ((1.0 - (x as f32 / 20.5).powi(2)).sqrt() * 7.5 * self.rise.clamp(0.3, 1.0)).round() as i32;
            let hole = self.fate == Fate::Open && x.abs() < 9;
            for y in 0..tall {
                let (px, py) = (mid + x, GROUND - y);
                let rgb = if hole && y < tall - 1 {
                    0x1E1418
                } else if y == tall - 1 {
                    0x9A6A42
                } else if noise(x, y) > 0.8 {
                    0x5E3C24
                } else {
                    0x7A5032
                };
                c.set(px, py, if hole { rgb } else { moss(px, py, rgb) });
            }
        }
        if self.fate == Fate::Open {
            for (x, y) in [(-22, 0), (-19, 1), (15, 8), (22, 0), (20, 2), (-12, 8), (11, 9)] {
                c.fill(mid + x, GROUND - y - 1, 2, 2, 0x7A5032, 1.0);
            }
        }
        if now < self.flowers {
            c.rows(BUNCH, mid + 9, GROUND - 10, false);
        }
        if now < self.rice {
            c.rows(RICE_ART, mid - 18, GROUND - 9, false);
        }
        if now < self.incense {
            let left = (self.incense - now) as f32 / INCENSE_TIME as f32;
            let tall = 3 + (left * 8.0) as i32;
            for dx in [-2, 0, 2] {
                for y in 0..tall {
                    c.set(mid + dx, GROUND - 7 - y, 0xB8323F);
                }
                let glow = 0.6 + 0.4 * (t * 3.0 + dx as f32).sin();
                c.set(mid + dx, GROUND - 7 - tall, mix(0xFF7A1F, 0xFFE08A, glow));
                for i in 0..9 {
                    let a = (t * 0.16 + i as f32 / 9.0 + dx as f32 * 0.07).fract();
                    let x = mid as f32 + dx as f32 + (a * 7.0 + t * 0.8 + dx as f32).sin() * (1.0 + a * 5.0);
                    let y = (GROUND - 8 - tall) as f32 - a * 42.0;
                    c.blend(x as i32, y as i32, 0xE6E8F0, 0.6 * (1.0 - a));
                    c.blend(x as i32 + 1, y as i32, 0xC8CCD8, 0.35 * (1.0 - a));
                }
            }
            c.rows(BOWL, mid - 3, GROUND - 7, false);
            if let (Some((w, h, px)), true) = (&self.spirit, self.fate != Fate::Open) {
                // Its spirit comes by while the incense burns.
                let fade = 0.28 + 0.14 * (t * 0.9).sin();
                let x0 = mid - *w as i32 / 2 + ((t * 0.5).sin() * 5.0) as i32;
                let y0 = top - *h as i32 + 1 + ((t * 0.8).sin() * 2.0) as i32;
                for y in 0..*h as i32 {
                    for x in 0..*w as i32 {
                        let p = px[y as usize * w + x as usize];
                        if p >> 24 > 128 {
                            c.blend(x0 + x, y0 + y, mix(p, 0xDDF0FF, 0.45), fade);
                        }
                    }
                }
            }
        }
        garden::front_weeds(c, mid, GROUND, g, self.seed, t);
        if let Some(m) = self.mow {
            // Cut grass flying.
            for i in 0..16 {
                let a = (m * 1.4 + noise(i, 2)).fract();
                let x = mid as f32 + (noise(i, 3) - 0.5) * 60.0 * (0.4 + a);
                let y = GROUND as f32 - 6.0 - (a * 3.1).sin() * 18.0 * noise(i, 4);
                c.set(x as i32, y as i32, 0x57BE63);
            }
        }
    }

    /// Where the name goes on the stone: left, top, right, bottom in cells.
    fn plate() -> (i32, i32, i32, i32) {
        (W / 2 - 9, GROUND - 27, W / 2 + 9, GROUND - 14)
    }
}

impl Graves {
    pub fn load() -> Graves {
        let list = std::fs::read_to_string(file()).unwrap_or_default().lines().filter_map(Grave::parse).collect();
        Graves::with(list)
    }

    fn with(list: Vec<Grave>) -> Graves {
        Graves {
            list,
            sickle: false,
            tool_win: None,
            tool_idle: 0.0,
            menu_of: 0,
            press: None,
            hidden: false,
            t: 0.0,
            ps: 3,
            k: 1.0,
            speed: std::env::var("MPETS_FAST").ok().and_then(|v| v.parse().ok()).unwrap_or(1.0),
            rng: Rng::new(),
            notes: Vec::new(),
            sounds: Vec::new(),
            restack: false,
            changed: false,
            risen: None,
        }
    }

    pub fn save(&self) {
        if self.list.is_empty() && !file().exists() {
            return;
        }
        let _ = std::fs::create_dir_all(crate::config::data_dir());
        let _ = std::fs::write(file(), self.list.iter().map(|g| g.to_text() + "\n").collect::<String>());
    }

    /// Buries the pet at screen x `x`; the oldest grave goes when there are too many.
    pub fn bury(&mut self, name: &str, x: i32, ground: i32) {
        if self.list.len() >= MAX_GRAVES {
            self.list.remove(0);
        }
        let mut g = Grave::new(name.to_string(), now_secs(), (self.rng.next_u64() % 10_000) as i32);
        g.pos = Some((x, ground));
        g.rise = 0.0;
        self.list.push(g);
        self.menu_of = self.list.len() - 1;
        self.changed = true;
    }

    /// The grave of the user's dead pet.
    pub fn ours(&self) -> Option<usize> {
        self.list.iter().position(|g| g.ours)
    }

    /// The spirit shown over the incense of our pet's grave.
    pub fn set_spirit(&mut self, pic: (usize, usize, Vec<u32>)) {
        if let Some(i) = self.ours() {
            self.list[i].spirit = Some(pic);
        }
    }

    pub fn tick(&mut self, dt: f32, cursor: (f32, f32), area_at: &dyn Fn(f32, f32) -> RECT) {
        if self.hidden || self.list.is_empty() {
            self.tool_win = None;
            return;
        }
        self.t += dt;
        let now = now_secs();
        for i in 0..self.list.len() {
            let g = &mut self.list[i];
            let secs = now.saturating_sub(g.at) as f32 * self.speed;
            if secs >= 1.0 || now < g.at {
                g.at = now;
                let tended = now < g.incense || now < g.flowers;
                if g.age(secs, tended, self.rng.f32()) {
                    self.risen = g.pos.or(Some((0, 0)));
                    g.ours = false;
                    self.changed = true;
                }
            }
            if g.rise < 1.0 {
                g.rise = (g.rise + dt / 1.6).min(1.0);
            }
            if let Some(m) = &mut g.mow {
                *m += dt;
                let done = *m >= MOW_TIME;
                g.trim(dt / MOW_TIME * 2.2);
                if done {
                    g.mow = None;
                    g.trim(2.0);
                    self.changed = true;
                }
            }
            self.show(i, dt, now, cursor, area_at);
        }
        self.move_tool(dt, cursor);
    }

    fn busy(g: &Grave) -> bool {
        g.rise < 1.0 || g.mow.is_some() || g.grab.is_some() || g.cut.is_some()
    }

    fn fps(g: &Grave, now: u64) -> f32 {
        if Graves::busy(g) {
            30.0
        } else if now < g.incense {
            10.0
        } else {
            2.0
        }
    }

    /// Seconds until the next `tick` is needed.
    pub fn interval(&self) -> f32 {
        if self.hidden || self.list.is_empty() {
            return f32::MAX;
        }
        if self.sickle && self.tool_idle < 1.0 {
            return 1.0 / 60.0;
        }
        let now = now_secs();
        let graves = self.list.iter().map(|g| 1.0 / Graves::fps(g, now)).fold(1.0, f32::min);
        let critters = self.list.iter().flat_map(|g| &g.critters).map(|c| c.interval()).fold(1.0, f32::min);
        graves.min(critters)
    }

    /// Updates the windows of grave `i`: stone, overgrowth and the animals living in it.
    fn show(&mut self, i: usize, dt: f32, now: u64, cursor: (f32, f32), area_at: &dyn Fn(f32, f32) -> RECT) {
        let g = &mut self.list[i];
        if g.stone.is_none() {
            self.k = win::system_scale();
            self.ps = ((2.5 * self.k).round() as i32).max(2);
            g.stone = Some(PetWindow::create(WinKind::Pet));
            g.frame_t = 0.0;
            self.restack = true;
        }
        let ps = self.ps;
        let mut p = g.pos.unwrap_or_else(|| {
            let a = win::work_area();
            ((a.left * 3 + a.right) / 4, a.bottom)
        });
        if let Some(off) = g.grab {
            p.0 = cursor.0 as i32 + off;
        }
        let area = area_at(p.0 as f32, p.1 as f32 - 10.0);
        let half = W * ps / 2;
        p = (p.0.clamp(area.left + half, (area.right - half).max(area.left + half)), area.bottom);
        if g.pos != Some(p) {
            g.pos = Some(p);
            g.frame_t = 0.0;
        }
        if let Some(last) = g.cut {
            let d = ((cursor.0 - last.0).powi(2) + (cursor.1 - last.1).powi(2)).sqrt();
            if d > 12.0 {
                g.cut = Some(cursor);
                if g.weeds.max(g.wild) > 0.0 {
                    g.trim(d / (3500.0 * self.k));
                    if self.rng.chance(0.2) {
                        self.sounds.push(Sfx::Swish);
                    }
                }
            }
        }
        g.frame_t -= dt;
        if g.frame_t <= 0.0 {
            g.frame_t = 1.0 / Graves::fps(g, now);
            let mut c = Cells::new(W, H);
            g.draw(&mut c, self.t, now);
            if let Some(w) = &mut g.stone {
                c.paint(w, ps);
                if g.rise >= 1.0 && g.fate != Fate::Open {
                    engrave(w, &g.name, ps, self.k, &c);
                }
                w.present(p.0 - half, p.1 - H * ps);
            }
        }

        let key = ((g.weeds * 40.0) as i32, (g.wild * 40.0) as i32, p.0, p.1);
        if g.weeds < 0.08 && g.wild <= 0.0 {
            g.bush = None;
            g.perches.clear();
            g.bush_key = (-1, 0, 0, 0);
        } else if key != g.bush_key && g.grab.is_none() {
            g.bush_key = key;
            let reach = ((34.0 + 60.0 * g.weeds + 75.0 * g.wild) as i32 * ps).min((area.right - area.left) / 2);
            let (l, r) = ((p.0 - reach).max(area.left), (p.0 + reach).min(area.right));
            let full = (area.bottom - area.top) / ps;
            let (w, h) = ((r - l) / ps, ((24.0 + 70.0 * g.weeds + full as f32 * g.wild) as i32).min(full));
            let mut c = Cells::new(w, h);
            let edges = (l == area.left, r == area.right);
            g.perches = garden::grow(&mut c, (p.0 - l) / ps, g.weeds, g.wild, g.seed, edges).into_iter().map(|q| ((l + q.0 * ps) as f32, (p.1 - (h - q.1) * ps) as f32)).collect();
            let restack = &mut self.restack;
            let win = g.bush.get_or_insert_with(|| {
                *restack = true;
                PetWindow::create(WinKind::Overlay)
            });
            c.paint(win, ps);
            win.present(l, p.1 - h * ps);
        }

        // Birds and beasts move in with the overgrowth and leave when it is cut.
        let room = if g.wild > 0.1 {
            1 + (g.wild * 6.0) as usize
        } else {
            (g.weeds > 0.8) as usize
        };
        g.critter_t -= dt;
        if g.critter_t <= 0.0 {
            g.critter_t = self.rng.range(3.0, 9.0);
            if g.critters.len() < room {
                let night = !(6..18).contains(&win::local_hour());
                g.critters.push(Critter::new(night, g.wild, p, area, ps, &mut self.rng));
                self.restack = true;
            } else if g.critters.len() > room {
                g.critters.pop();
            }
        }
        let reach = (40.0 + 60.0 * g.weeds + 70.0 * g.wild) * ps as f32;
        for b in &mut g.critters {
            b.tick(dt, p, reach, area, &g.perches, &mut self.rng, &mut self.sounds);
        }
        g.critters.retain(|b| !b.gone);
    }

    /// The sickle follows the cursor near the graves.
    fn move_tool(&mut self, dt: f32, cursor: (f32, f32)) {
        if !self.sickle {
            self.tool_win = None;
            return;
        }
        let reach = (W * self.ps) as f32;
        let near = self.list.iter().any(|g| g.cut.is_some() || g.pos.is_some_and(|p| (p.0 as f32 - cursor.0).abs() < reach && (p.1 as f32 - cursor.1).abs() < (H * self.ps) as f32));
        self.tool_idle = if near { 0.0 } else { self.tool_idle + dt };
        if self.tool_idle > 30.0 {
            self.sickle = false;
        }
        if !near {
            self.tool_win = None;
            return;
        }
        let at = (cursor.0 as i32 - 4 * self.ps, cursor.1 as i32 - 3 * self.ps);
        match &self.tool_win {
            Some(w) => w.move_to(at.0, at.1),
            None => {
                let (w, h) = crate::character::rows_size(SICKLE_ART);
                let mut c = Cells::new(w as i32, h as i32);
                c.rows(SICKLE_ART, 0, 0, false);
                let mut win = PetWindow::create(WinKind::Overlay);
                c.paint(&mut win, self.ps);
                win.present(at.0, at.1);
                self.tool_win = Some(win);
                self.restack = true;
            }
        }
    }

    fn grave_of(&self, hwnd: usize) -> Option<usize> {
        self.list.iter().position(|g| g.stone.as_ref().is_some_and(|w| w.hwnd as usize == hwnd))
    }

    pub fn owns(&self, hwnd: usize) -> bool {
        self.grave_of(hwnd).is_some()
    }

    /// A mouse event on a gravestone; true when its menu should open.
    pub fn event(&mut self, hwnd: usize, kind: EvKind, c: (f32, f32)) -> bool {
        let Some(i) = self.grave_of(hwnd) else { return false };
        let sickle = self.sickle;
        let near = (8.0 * self.k).max(4.0);
        let g = &mut self.list[i];
        match kind {
            EvKind::RUp => {
                self.menu_of = i;
                return true;
            }
            EvKind::LDown if sickle => g.cut = Some(c),
            EvKind::LDown => {
                g.grab = Some(g.pos.map_or(0, |p| p.0) - c.0 as i32);
                self.press = Some(c);
            }
            EvKind::LUp | EvKind::CaptureLost => {
                self.changed |= g.grab.is_some() || g.cut.is_some();
                g.grab = None;
                g.cut = None;
                // A plain click opens the grave's bubbles too.
                let click = self.press.take().is_some_and(|p| (p.0 - c.0).abs() + (p.1 - c.1).abs() < near);
                if kind == EvKind::LUp && click {
                    self.menu_of = i;
                    return true;
                }
            }
            _ => {}
        }
        false
    }

    /// The grave a new pet was to replace stays the one of the user's pet.
    pub fn keep_ours(&mut self) {
        if let Some(g) = self.list.get_mut(self.menu_of) {
            g.ours = true;
        }
    }

    /// Makes the dead pet's grave the one the next panel and command are for.
    pub fn select_ours(&mut self) {
        self.menu_of = self.ours().unwrap_or(0);
    }

    /// Where the bubbles of the chosen grave open.
    pub fn anchor(&self) -> (f32, f32) {
        let p = self.list.get(self.menu_of).and_then(|g| g.pos).unwrap_or((0, 0));
        (p.0 as f32, p.1 as f32 - 18.0 * self.ps as f32)
    }

    /// The bubbles of the chosen grave, and what the info card beside them says.
    pub fn panel(&self, coins: u32) -> Panel {
        let Some(g) = self.list.get(self.menu_of) else { return Panel { items: Vec::new(), stats: Vec::new(), card: Vec::new(), split: 0 } };
        let now = now_secs();
        let item = |id: u32, icon: &'static [&'static str], on: bool, color: u32, tip: &str| PanelItem {
            id,
            icon: Icon::Rows(icon),
            enabled: true,
            color: if on { 0xFFFF_B703 } else { color },
            tip: tip.to_string(),
            label: String::new(),
        };
        let priced = |i: PanelItem, price: u32| PanelItem { label: format!("{price} xu"), enabled: coins >= price, ..i };
        let mut items = Vec::new();
        if g.fate != Fate::Open {
            items.push(item(INCENSE, ICON_INCENSE, now < g.incense, 0xFFE0_5A47, "Thắp hương"));
            items.push(priced(item(FLOWERS, bubble::ICON_FLOWER, now < g.flowers, 0xFFFF_8FAB, "Đặt hoa"), FLOWERS_PRICE));
            items.push(priced(item(RICE, RICE_ART, now < g.rice, 0xFF5A_A9E6, "Cúng cơm"), RICE_PRICE));
        }
        items.push(item(CLEAN, crate::props::BROOM, false, 0xFFC8_9A5E, "Dọn sạch mộ"));
        items.push(item(SICKLE, SICKLE_ART, self.sickle, 0xFF7C_E38B, "Cầm liềm, nhấn giữ và kéo qua cỏ để cắt"));
        if g.ours {
            items.push(priced(item(REVIVE, bubble::ICON_CARE, false, 0xFFFF_4D6D, "Hồi sinh"), REVIVE_PRICE));
            items.push(item(NEW_PET, ICON_EGG, false, 0xFF8E_6BD9, "Nuôi pet mới, mộ vẫn ở lại"));
            items.push(item(SETTINGS, bubble::ICON_GEAR, false, 0xFF9A_A0A6, "Cài đặt"));
        } else {
            items.push(item(REMOVE, bubble::ICON_LEAVE, false, 0xFF9A_A0A6, "Dời mộ đi"));
        }
        let left = |until: u64, all: u64| until.saturating_sub(now) as f32 / all as f32;
        let stats = vec![
            Stat { value: 1.0 - g.weeds.max(g.wild), color: 0xFF7C_E38B, icon: STAT_LEAF },
            Stat { value: left(g.incense, INCENSE_TIME), color: 0xFFF4_A259, icon: STAT_FLAME },
            Stat { value: left(g.flowers, FLOWERS_TIME), color: 0xFFFF_7EB6, icon: bubble::STAT_LOVE },
        ];
        let days = now.saturating_sub(g.died) / 86_400;
        let when = if days == 0 { "Mất hôm nay".to_string() } else { format!("Mất {days} ngày trước") };
        let mut card = vec![format!("Mộ của {}", g.name), format!("{when}, bạn có {coins} xu"), g.state().to_string()];
        if now < g.incense {
            card.push(format!("Hương cháy thêm {} phút nữa", (g.incense - now).div_ceil(60)));
        }
        if g.fate == Fate::None && g.ours && g.weeds > 0.85 {
            card.push("Để thêm nữa là có chuyện lạ xảy ra đó.".into());
        }
        Panel { items, stats, card, split: 0 }
    }

    /// Runs menu command `id` on the grave whose menu was opened.
    pub fn command(&mut self, id: u32, coins: &mut u32) -> Act {
        let now = now_secs();
        let Some(g) = self.list.get_mut(self.menu_of) else { return Act::None };
        g.frame_t = 0.0;
        self.changed = true;
        let mut pay = |price: u32| {
            let ok = *coins >= price;
            if ok {
                *coins -= price;
            }
            ok
        };
        match id {
            INCENSE => {
                g.incense = now + INCENSE_TIME;
                self.sounds.push(Sfx::Bowl);
            }
            FLOWERS if pay(FLOWERS_PRICE) => g.flowers = now + FLOWERS_TIME,
            RICE if pay(RICE_PRICE) => g.rice = now + RICE_TIME,
            CLEAN => {
                g.mow = Some(0.0);
                self.sounds.push(Sfx::Sweep);
            }
            SICKLE => {
                self.sickle = !self.sickle;
                self.tool_idle = 0.0;
            }
            NEW_PET if g.ours => {
                g.ours = false;
                return Act::NewPet;
            }
            REVIVE if g.ours && pay(REVIVE_PRICE) => {
                self.list.remove(self.menu_of);
                return Act::Revive;
            }
            REMOVE if !g.ours => {
                self.list.remove(self.menu_of);
            }
            SETTINGS => {
                self.changed = false;
                return Act::Settings;
            }
            _ => {}
        }
        Act::None
    }

    pub fn set_hidden(&mut self, hidden: bool) {
        self.hidden = hidden;
        if hidden {
            self.tool_win = None;
            for g in &mut self.list {
                g.stone = None;
                g.bush = None;
                g.bush_key = (-1, 0, 0, 0);
                g.critters.clear();
                g.grab = None;
                g.cut = None;
            }
        }
    }

    /// Back to front: overgrowth, stones, animals, the sickle.
    pub fn raise(&self) {
        for w in self.list.iter().filter_map(|g| g.bush.as_ref()) {
            w.keep_on_top();
        }
        for g in &self.list {
            if let Some(w) = &g.stone {
                w.keep_on_top();
            }
            for w in g.critters.iter().filter_map(|c| c.win.as_ref()) {
                w.keep_on_top();
            }
        }
        if let Some(w) = &self.tool_win {
            w.keep_on_top();
        }
    }

    pub fn rects(&self) -> Vec<RECT> {
        self.list.iter().filter_map(|g| g.stone.as_ref()).map(|w| w.rect()).collect()
    }
}

/// Writes the name on the stone. GDI text clears the alpha of the pixels it touches, which is
/// restored where the stone is solid.
fn engrave(win: &mut PetWindow, name: &str, ps: i32, k: f32, cells: &Cells) {
    let (l, t, r, b) = Grave::plate();
    let font = win::font((11.0 * k) as i32, true);
    let (width, height) = ((r - l) * ps, (b - t) * ps);
    let mut text = name.trim().to_string();
    while win::measure_text(win.dc(), font, &text, 10_000).0 > width && text.chars().count() > 2 {
        text = text.trim_end_matches('…').chars().collect::<String>();
        text.pop();
        text.push('…');
    }
    let (tw, th) = win::measure_text(win.dc(), font, &text, 10_000);
    let (x, y) = (l * ps + (width - tw) / 2, t * ps + (height - th) / 2);
    win::draw_text(win.dc(), font, &text, RECT { left: x, top: y, right: x + tw + 4, bottom: y + th }, 0x3A3E4C);
    win::delete_font(font);
    let w = win.w;
    let buf = win.buffer();
    for py in y.max(0)..y + th {
        for px in x.max(0)..(x + tw + 4).min(w) {
            let i = (py * w + px) as usize;
            if buf.get(i).is_some() && cells.get(px / ps, py / ps) >> 24 == 255 {
                buf[i] |= 0xFF00_0000;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn grave() -> Grave {
        Grave::new("Mun".into(), 1000, 42)
    }

    #[test]
    fn weeds_take_over_and_then_fate_strikes() {
        let mut g = grave();
        assert!(!g.age(DAY, false, 0.0));
        assert!((0.4..0.45).contains(&g.weeds) && g.fate == Fate::None);
        g.age(2.5 * DAY, false, 0.0);
        assert!(g.weeds >= 1.0 && g.fate == Fate::None, "overgrown first");
        assert!(g.age(DAY, false, 0.2), "the pet digs itself out");
        assert_eq!(g.fate, Fate::Open);
        let mut g = grave();
        assert!(!g.age(10.0 * DAY, false, 0.9));
        assert!(g.fate == Fate::Wild && g.wild >= 1.0, "away for long: a forest by now");
    }

    #[test]
    fn grass_sprouts_soon_even_on_a_tended_grave() {
        for tended in [false, true] {
            let mut g = grave();
            g.age(20.0 * 60.0, tended, 0.0);
            assert!(g.weeds >= 0.05, "blades show within 20 minutes");
            g.age(40.0 * 60.0, tended, 0.0);
            assert!(g.weeds >= SPROUT && g.state() == "Cỏ bắt đầu mọc");
        }
    }

    #[test]
    fn only_the_dead_pet_of_the_user_rises() {
        let mut g = grave();
        g.ours = false;
        assert!(!g.age(10.0 * DAY, false, 0.0));
        assert_eq!(g.fate, Fate::Wild);
    }

    #[test]
    fn tending_slows_the_weeds_and_cleaning_clears_them() {
        let (mut a, mut b) = (grave(), grave());
        a.age(DAY, true, 0.0);
        b.age(DAY, false, 0.0);
        assert!(a.weeds - SPROUT < (b.weeds - SPROUT) * 0.5);
        let mut g = grave();
        g.age(10.0 * DAY, false, 0.9);
        g.trim(2.0);
        assert!(g.weeds == 0.0 && g.wild == 0.0 && g.fate == Fate::None);
        assert!(!g.age(DAY, false, 0.0), "it starts over");
    }

    #[test]
    fn graves_survive_saving_and_commands_cost_coins() {
        let mut g = grave();
        g.age(5.0 * DAY, false, 0.9);
        g.pos = Some((300, 1040));
        assert_eq!(Grave::parse(&g.to_text()).unwrap().to_text(), g.to_text());
        let mut all = Graves::with(vec![g]);
        let mut coins = 4;
        assert_eq!(all.command(REVIVE, &mut coins), Act::None);
        all.command(FLOWERS, &mut coins);
        all.command(RICE, &mut coins);
        assert_eq!((coins, all.list[0].rice), (2, 0), "no rice without the coins");
        coins = 60;
        assert_eq!(all.command(REVIVE, &mut coins), Act::Revive);
        assert!(all.list.is_empty() && coins == 10);
    }

    /// Draws a grave at several ages: `MPETS_PREVIEW=dir cargo test grave_preview -- --ignored`
    #[test]
    #[ignore]
    fn grave_preview() {
        let dir = std::env::var("MPETS_PREVIEW").expect("MPETS_PREVIEW");
        let save = |c: &Cells, name: &str| {
            let img = image::RgbaImage::from_fn(c.w as u32 * 3, c.h as u32 * 3, |x, y| {
                let p = c.get(x as i32 / 3, y as i32 / 3);
                let back = 255 - (p >> 24);
                let ch = |s: u32, b: u32| (((p >> s) & 0xFF) + b * back / 255).min(255) as u8;
                image::Rgba([ch(16, 235), ch(8, 238), ch(0, 245), 255])
            });
            img.save(format!("{dir}/{name}.png")).unwrap();
        };
        let pet = crate::character::Character::cat(1).mini(crate::character::Key::Happy, 24);
        let mut strip = Cells::new(W * 6, H);
        for (i, (weeds, wild, fate)) in [(0.0, 0.0, Fate::None), (0.3, 0.0, Fate::None), (0.65, 0.0, Fate::None), (1.0, 0.0, Fate::None), (1.0, 1.0, Fate::Wild), (0.2, 0.0, Fate::Open)].into_iter().enumerate() {
            let mut g = grave();
            (g.weeds, g.wild, g.fate) = (weeds, wild, fate);
            g.spirit = Some(pet.clone());
            if i % 2 == 0 {
                (g.incense, g.flowers, g.rice) = (700, 700, 700);
            }
            let mut c = Cells::new(W, H);
            g.draw(&mut c, 3.0, 100);
            for y in 0..H {
                for x in 0..W {
                    strip.px[(y * strip.w + i as i32 * W + x) as usize] = c.get(x, y);
                }
            }
        }
        save(&strip, "graves");
        for (name, weeds, wild, w, h) in [("garden_1", 0.35, 0.0, 120, 60), ("garden_2", 1.0, 0.0, 188, 94), ("garden_3", 1.0, 0.45, 250, 240), ("garden_4", 1.0, 1.0, 330, 340)] {
            let mut c = Cells::new(w, h);
            garden::grow(&mut c, w / 2, weeds, wild, 42, (false, true));
            let mut g = grave();
            (g.weeds, g.wild) = (weeds, wild);
            let mut s = Cells::new(W, H);
            g.draw(&mut s, 3.0, 100);
            for y in 0..H {
                for x in 0..W {
                    let p = s.get(x, y);
                    if p >> 24 > 0 {
                        c.blend(w / 2 - W / 2 + x, h - H + y, p, (p >> 24) as f32 / 255.0);
                    }
                }
            }
            save(&c, name);
        }
        save(&wild::sheet(), "critters");
        let mut g = grave();
        (g.weeds, g.incense) = (0.9, now_secs() + 600);
        let panel = Graves::with(vec![g]).panel(40);
        crate::bubble::BubbleMenu::open_panel(panel, (300.0, 1000.0), RECT { left: 0, top: 0, right: 1920, bottom: 1040 }, 1.25).shot(&format!("{dir}/panel_grave.png"));
    }
}
