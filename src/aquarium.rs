pub mod fish;
mod panel;
mod scene;
mod view;

use std::path::PathBuf;

use crate::win::RECT;

use crate::cells::{noise, Cells};
use crate::music::{Beat, Groove};
use crate::rng::Rng;
use crate::sound::Sfx;
use crate::win::{self, EvKind, PetWindow, WinKind};
use fish::{Kind, Sprite, KINDS};
pub use panel::{ICON_LAMP, LEVEL0, LEVEL_LAST};
use scene::SCENES;

pub const MAX_FISH: usize = 10;
/// Seconds a fish survives out of the water.
pub const OUT_LIFE: f32 = 300.0;
/// Water dirtier than this makes fish jump out.
const JUMP_DIRT: f32 = 80.0;
const HOUR: f32 = 3600.0;
/// A fed fish gets completely hungry (100) in five hours.
const HUNGER_RATE: f32 = 100.0 / (5.0 * HOUR);
const GROW_TIME: f32 = 8.0 * HOUR;
/// Tank hours at which a small fish turns old, and dies of old age; bigger kinds live longer
/// (see `Fish::lifespan`).
const OLD_AT: f32 = 48.0 * HOUR;
const LIFE_END: f32 = 64.0 * HOUR;
const CHANGE_TIME: f32 = 8.0;
const PEARL_TIME: f32 = 45.0 * 60.0;
const PEARL_PRICE: u32 = 20;

/// Menu command ids.
pub const TOGGLE: u32 = 1400;
const FEED: u32 = 1401;
const NET: u32 = 1402;
const SPONGE: u32 = 1403;
const CHANGE: u32 = 1404;
const LIGHT: u32 = 1405;
const BURY: u32 = 1406;
const SIZE0: u32 = 1415;
const BUY0: u32 = 1420;
const GEAR0: u32 = 1450;
const SELL0: u32 = 1480;
const SCENE0: u32 = 1490;
pub const FIRST: u32 = TOGGLE;
pub const LAST: u32 = 1499;

/// Tank sizes in cells.
const SIZES: [(i32, i32); 3] = [(92, 66), (120, 80), (160, 102)];
/// Rows above the glass (lamp and the gap fish jump through), and the depth of the sand.
const GLASS_TOP: i32 = 9;
const SAND: i32 = 7;
/// Cells per algae patch.
const PATCH: i32 = 4;

/// Things bought once for the tank and put in or taken out at will.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Gear {
    Filter,
    Air,
    Snail,
    Clam,
    Plants,
    Coral,
    Castle,
    Chest,
    Diver,
}

/// What each is: file id, name, price, and what it does.
const GEAR: [(Gear, &str, &str, u32, &str); 9] = [
    (Gear::Filter, "filter", "Máy lọc nước", 40, "nước bẩn chậm hơn nhiều"),
    (Gear::Air, "air", "Máy sục khí", 12, "bọt khí chạy lên liên tục"),
    (Gear::Snail, "snail", "Ốc dọn rêu", 18, "tự ăn rêu trên kính"),
    (Gear::Clam, "clam", "Trai ngọc", 30, "lâu lâu có ngọc, bán được 20 xu"),
    (Gear::Plants, "plants", "Rong xanh", 8, "thêm nhiều rong"),
    (Gear::Coral, "coral", "San hô", 20, "khóm san hô hồng"),
    (Gear::Castle, "castle", "Lâu đài", 35, "lâu đài đá"),
    (Gear::Chest, "chest", "Rương báu", 25, "nắp rương tự mở ra"),
    (Gear::Diver, "diver", "Thợ lặn", 22, "lơ lửng trong nước"),
];

const NAMES: [&str; 28] = [
    "Bông", "Mít", "Kẹo", "Bắp", "Sữa", "Cốm", "Na", "Bơ", "Tôm", "Mực", "Sò", "Đậu", "Khoai", "Mận", "Dừa", "Vừng", "Lạc", "Ớt", "Gạo", "Nho", "Táo", "Cam", "Bưởi", "Xoài", "Ổi", "Chanh", "Mochi", "Nemo",
];

/// Seconds a fish woken in the dark stays up.
const GROGGY: f32 = 15.0;

/// Cells across the bubble of water a fish lives in outside the tank.
fn bubble_cells(s: &Sprite) -> i32 {
    (s.w as f32).hypot(s.h as f32).ceil() as i32 + 6
}

/// A fish out of the tank, on the desktop.
struct Out {
    /// Seconds of life left out of the water.
    left: f32,
    /// Center of the fish on the screen (px) and its speed; `x` is None until it is placed.
    x: Option<f32>,
    y: f32,
    vx: f32,
    vy: f32,
    /// Seconds to the next flop.
    hop: f32,
    landed: bool,
    win: Option<PetWindow>,
    /// Being carried by the cursor.
    grab: Option<(f32, f32)>,
    /// Where the user put it. It stays there, in a bubble of water unless it breathes air.
    home: Option<(f32, f32)>,
    /// What its window shows now.
    shown: u64,
}

pub struct Fish {
    kind: usize,
    variety: u8,
    name: String,
    /// 0 a fry, 1 fully grown.
    growth: f32,
    /// Seconds lived in the tank while the app ran.
    age: f32,
    hunger: f32,
    health: f32,
    dead: bool,
    /// Position in the tank (cells), speed, and where it is heading.
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    goal: (f32, f32),
    goal_t: f32,
    face: f32,
    turn: f32,
    phase: f32,
    /// Seconds it keeps fleeing, and stays blown up (puffers).
    scared: f32,
    puffed: f32,
    /// Wears sunglasses while the music plays.
    shades: bool,
    /// Seconds it stays up half asleep after being woken in the dark.
    groggy: f32,
    sprite: Sprite,
    sprite_key: (u8, bool, bool),
    out: Option<Out>,
}

impl Fish {
    fn new(kind: usize, variety: u8, name: String, growth: f32) -> Fish {
        let mut f = Fish {
            kind,
            variety,
            name,
            growth,
            age: growth * GROW_TIME,
            hunger: 30.0,
            health: 100.0,
            dead: false,
            x: 40.0,
            y: 30.0,
            vx: 0.0,
            vy: 0.0,
            goal: (40.0, 30.0),
            goal_t: 0.0,
            face: 1.0,
            turn: 1.0,
            phase: 0.0,
            scared: 0.0,
            groggy: 0.0,
            puffed: 0.0,
            shades: false,
            sprite: Sprite::new(&KINDS[kind], variety as usize, 1.0, false),
            sprite_key: (99, false, false),
            out: None,
        };
        f.resprite();
        f
    }

    fn info(&self) -> &'static Kind {
        &KINDS[self.kind]
    }

    /// How much longer than a small fish it lives: big kinds last longer.
    fn lifespan(&self) -> f32 {
        1.0 + 0.25 * (self.info().load() - 1.0)
    }

    /// Old: faded, slow, past breeding.
    fn old(&self) -> bool {
        self.age >= OLD_AT * self.lifespan()
    }

    /// Redraws its picture when it grew or blew up.
    fn resprite(&mut self) {
        let key = ((self.growth * 2.0) as u8, self.puffed > 0.0, self.shades && !self.dead);
        if key != self.sprite_key {
            self.sprite_key = key;
            let s = Sprite::new(self.info(), self.variety as usize, 0.6 + 0.2 * key.0 as f32, key.1);
            self.sprite = if key.2 { s.shaded() } else { s };
        }
    }

    /// What the shop pays for it.
    fn price(&self) -> u32 {
        let old = if self.old() { 0.5 } else { 1.0 };
        ((self.info().price as f32 * 0.5 * (0.4 + 0.6 * self.growth) * old) as u32).max(1)
    }

    fn state(&self) -> String {
        let who = format!("{}, {}", self.name, self.info().name.to_lowercase());
        if self.dead {
            return format!("{who}, đã chết");
        }
        if let Some(o) = &self.out {
            if o.home.is_some() && !self.info().amphibious() {
                return format!("{who}, đang bơi trong bong bóng nước ngoài bể");
            }
            if self.info().amphibious() {
                return format!("{who}, đang dạo bên ngoài");
            }
            return format!("{who}, đang ở ngoài, còn {}:{:02}", o.left as u32 / 60, o.left as u32 % 60);
        }
        let age = if self.growth < 0.5 {
            "còn bé"
        } else if self.growth < 1.0 {
            "đang lớn"
        } else if self.old() {
            "đã già"
        } else {
            "trưởng thành"
        };
        let mood = if self.health < 60.0 {
            "đang yếu"
        } else if self.hunger > 70.0 {
            "đói"
        } else {
            "khỏe"
        };
        format!("{who}, {age}, {mood}")
    }
}

struct Pellet {
    x: f32,
    y: f32,
    /// Seconds since it reached the bottom.
    rest: f32,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Tool {
    None,
    Net,
    Sponge,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Drag {
    None,
    /// Moving the tank: offset of the grab point, where the press was, and whether it moved.
    Tank { off: (i32, i32), from: (f32, f32), moved: bool },
    /// Sweeping with the net; the index of the fish in it once caught.
    Net(Option<usize>),
    Sponge,
    /// A press on fish `i` in the water, which lifts it out once the mouse moves.
    Fish { i: usize, from: (f32, f32), moved: bool },
}

#[derive(PartialEq, Eq, Debug)]
pub enum Ui {
    None,
    /// Open this level of bubbles.
    Open(u32),
}

/// The fish tank.
pub struct Tank {
    pub on: bool,
    /// Name given to the animal just bought, until the user keeps it or picks another.
    pub bought: Option<String>,
    fish: Vec<Fish>,
    /// Water dirt 0..100.
    dirt: f32,
    /// Thickness (0..3) of the algae on each patch of the glass.
    algae: Vec<u8>,
    algae_t: f32,
    /// Bought gear, and which of it stands in the tank.
    owned: [bool; GEAR.len()],
    placed: [bool; GEAR.len()],
    /// The landscape in the tank, and the ones bought.
    scene: Option<usize>,
    scenes: [bool; SCENES.len()],
    light: bool,
    /// During the night: whether the light was on before it fell, to put it back in the morning.
    dusk: Option<bool>,
    size: usize,
    /// It stands in the right half of the screen.
    right_side: bool,
    /// It is the user's pet itself, not just company for it.
    pub main: bool,
    /// What its information starts with.
    pub title: String,
    /// Where its window was last drawn.
    shown_at: (i32, i32),
    food: Vec<Pellet>,
    bubbles: Vec<(f32, f32, f32)>,
    /// Seconds into a water change, and the dirt when it began.
    change: Option<f32>,
    change_from: f32,
    pearl_t: f32,
    breed_t: f32,
    /// The snail on the glass: position and heading.
    snail: (f32, f32, f32),
    /// Already warned about dirty water and hungry fish.
    warned: (bool, bool),
    tool: Tool,
    /// Seconds the tool has been away from the tank.
    tool_idle: f32,
    tool_shown: Tool,
    tool_win: Option<PetWindow>,
    drag: Drag,
    win: Option<PetWindow>,
    pos: Option<(i32, i32)>,
    cells: Cells,
    /// Water, landscape and sand, drawn anew only when what they depend on changes.
    back: Cells,
    back_key: (i32, i32, i32, bool, Option<usize>),
    ps: i32,
    k: f32,
    t: f32,
    frame_t: f32,
    hidden: bool,
    speed: f32,
    rng: Rng,
    /// News for the user, and sounds to play.
    pub notes: Vec<String>,
    pub sounds: Vec<Sfx>,
    /// Coins from pearls not yet handed over.
    pub pearls: u32,
    /// New windows were made: the stacking order has to be renewed.
    pub restack: bool,
    /// Something worth saving happened.
    pub changed: bool,
    /// The beat of the music playing, which the fish dance to.
    pub music: Option<Beat>,
    /// Beats danced since the music began, plus the part of the current one.
    dance: Option<f32>,
}

fn file() -> PathBuf {
    crate::config::data_dir().join("aquarium.txt")
}

fn number(v: &str, default: f32, hi: f32) -> f32 {
    v.parse::<f32>().ok().filter(|x| x.is_finite()).unwrap_or(default).clamp(0.0, hi)
}

impl Tank {
    fn empty() -> Tank {
        let mut t = Tank {
            on: false,
            fish: Vec::new(),
            dirt: 5.0,
            algae: Vec::new(),
            algae_t: 0.0,
            owned: [false; GEAR.len()],
            placed: [false; GEAR.len()],
            scene: Some(0),
            scenes: std::array::from_fn(|i| SCENES[i].2 == 0),
            light: true,
            dusk: None,
            size: 1,
            right_side: true,
            main: false,
            title: "Bể cá".into(),
            shown_at: (i32::MIN, 0),
            food: Vec::new(),
            bubbles: Vec::new(),
            change: None,
            change_from: 0.0,
            pearl_t: 0.0,
            breed_t: HOUR,
            snail: (20.0, 40.0, 0.0),
            warned: (false, false),
            tool: Tool::None,
            tool_idle: 0.0,
            tool_shown: Tool::None,
            tool_win: None,
            drag: Drag::None,
            win: None,
            pos: None,
            cells: Cells::new(1, 1),
            back: Cells::new(0, 0),
            back_key: (0, 0, 0, false, None),
            ps: 3,
            k: 1.0,
            t: 0.0,
            frame_t: 0.0,
            hidden: false,
            speed: std::env::var("MPETS_FAST").ok().and_then(|v| v.parse().ok()).unwrap_or(1.0),
            rng: Rng::new(),
            bought: None,
            notes: Vec::new(),
            sounds: Vec::new(),
            pearls: 0,
            restack: false,
            changed: false,
            music: None,
            dance: None,
        };
        t.set_size(1);
        t
    }

    /// The saved tank, or a new one with three small fish. `offline` is how many seconds the app
    /// was closed.
    pub fn load(offline: f32) -> Tank {
        match std::fs::read_to_string(file()) {
            Ok(text) => {
                let mut t = Tank::parse(&text);
                if t.on {
                    t.offline(offline);
                }
                t
            }
            Err(_) => {
                let mut t = Tank::empty();
                for id in ["guppy", "guppy", "neon"] {
                    t.add_fish(fish::kind_index(id).unwrap_or(0), 0.6);
                }
                t
            }
        }
    }

    pub fn save(&self) {
        if self.on || file().exists() {
            let _ = std::fs::create_dir_all(crate::config::data_dir());
            let _ = std::fs::write(file(), self.to_text());
        }
    }

    fn to_text(&self) -> String {
        let flags = |f: &[bool; GEAR.len()]| GEAR.iter().zip(f).filter(|(_, on)| **on).map(|(g, _)| g.1).collect::<Vec<_>>().join(",");
        let mut s = format!(
            "on={}\ndirt={:.1}\nlight={}\ndusk={}\nsize={}\npos={}\nowned={}\nplaced={}\npearl={:.0}\nalgae={}\nscene={}\nscenes={}\n",
            self.on as u8,
            self.dirt,
            self.light as u8,
            self.dusk.map_or(String::new(), |d| (d as u8).to_string()),
            self.size,
            self.pos.map_or(String::new(), |p| format!("{},{}", p.0, p.1)),
            flags(&self.owned),
            flags(&self.placed),
            self.pearl_t,
            self.algae.iter().map(|a| (b'0' + a) as char).collect::<String>(),
            self.scene.map_or("none", |i| SCENES[i].0),
            SCENES.iter().zip(&self.scenes).filter(|(_, on)| **on).map(|(s, _)| s.0).collect::<Vec<_>>().join(","),
        );
        for f in &self.fish {
            s += &format!(
                "fish={}|{}|{}|{:.3}|{:.1}|{:.1}|{}|{}|{:.0}\n",
                f.info().id,
                f.variety,
                f.name.replace(['|', '\n'], " "),
                f.growth,
                f.hunger,
                f.health,
                f.dead as u8,
                f.out.as_ref().map(|o| format!("{:.0}{}", o.left, o.home.map_or(String::new(), |h| format!("@{:.0}@{:.0}", h.0, h.1)))).unwrap_or_default(),
                f.age
            );
        }
        s
    }

    fn parse(text: &str) -> Tank {
        let mut t = Tank::empty();
        let mut algae = "";
        for line in text.lines() {
            let Some((k, v)) = line.split_once('=') else { continue };
            let flags = || {
                let mut f = [false; GEAR.len()];
                for id in v.split(',') {
                    if let Some(i) = GEAR.iter().position(|g| g.1 == id) {
                        f[i] = true;
                    }
                }
                f
            };
            match k {
                "on" => t.on = v == "1",
                "dirt" => t.dirt = number(v, 0.0, 100.0),
                "light" => t.light = v == "1",
                "dusk" => t.dusk = (!v.is_empty()).then(|| v == "1"),
                "size" => t.set_size(v.parse().unwrap_or(1)),
                "pos" => t.pos = v.split_once(',').and_then(|(x, y)| Some((x.parse().ok()?, y.parse().ok()?))),
                // Older versions kept it in a corner: 0 bottom right, 1 bottom left, 2 top right, 3 top left.
                "corner" => {
                    let a = win::work_area();
                    let c: u32 = v.parse().unwrap_or(0);
                    t.pos = Some((if c % 2 == 0 { a.right } else { a.left }, if c < 2 { a.bottom } else { a.top }));
                }
                "owned" => t.owned = flags(),
                "placed" => t.placed = flags(),
                "pearl" => t.pearl_t = number(v, 0.0, PEARL_TIME),
                "algae" => algae = v,
                "scene" => t.scene = SCENES.iter().position(|s| s.0 == v),
                "scenes" => v.split(',').filter_map(|id| SCENES.iter().position(|s| s.0 == id)).for_each(|i| t.scenes[i] = true),
                "fish" if t.fish.len() < MAX_FISH => {
                    let p: Vec<&str> = v.split('|').collect();
                    let (Some(kind), true) = (fish::kind_index(p[0]), p.len() >= 8) else { continue };
                    let mut f = Fish::new(kind, p[1].parse().unwrap_or(0), p[2].to_string(), number(p[3], 1.0, 1.0));
                    f.hunger = number(p[4], 30.0, 100.0);
                    f.health = number(p[5], 100.0, 100.0);
                    f.dead = p[6] == "1";
                    // Fish saved before ageing count as old as their size says.
                    if let Some(a) = p.get(8).and_then(|a| a.parse::<f32>().ok()).filter(|a| a.is_finite()) {
                        f.age = a.max(0.0);
                    }
                    let mut out = p[7].split('@');
                    let left = number(out.next().unwrap_or(""), OUT_LIFE, OUT_LIFE);
                    let mut at = || out.next()?.parse::<f32>().ok().filter(|v| v.is_finite());
                    let home = at().zip(at());
                    f.out = (!p[7].is_empty()).then(|| Out { left, x: home.map(|h| h.0), y: home.map_or(0.0, |h| h.1), vx: 0.0, vy: 0.0, hop: 1.0, landed: home.is_some(), win: None, grab: None, home, shown: 0 });
                    t.fish.push(f);
                    t.scatter(t.fish.len() - 1);
                }
                _ => {}
            }
        }
        if algae.len() == t.algae.len() {
            t.algae = algae.bytes().map(|b| b.saturating_sub(b'0').min(3)).collect();
        }
        t
    }

    /// Time the app was closed: fish get hungry and the water dirty, but nothing dies and no
    /// fish jumps because of it.
    fn offline(&mut self, secs: f32) {
        let secs = secs.max(0.0);
        self.dirt = (self.dirt + self.dirt_rate() * secs * 0.5).min(self.dirt.max(70.0));
        for f in &mut self.fish {
            f.hunger = (f.hunger + secs * HUNGER_RATE).min(f.hunger.max(85.0));
        }
    }

    fn set_size(&mut self, size: usize) {
        self.size = size.min(SIZES.len() - 1);
        let (w, h) = SIZES[self.size];
        self.cells = Cells::new(w, h);
        self.algae = vec![0; ((w / PATCH) * (h / PATCH)) as usize];
        self.food.clear();
        self.bubbles.clear();
        self.frame_t = 0.0;
        for i in 0..self.fish.len() {
            self.scatter(i);
        }
    }

    /// Puts fish `i` somewhere at random in the water.
    fn scatter(&mut self, i: usize) {
        let (x0, x1, y0, y1) = self.bounds(i);
        let f = &mut self.fish[i];
        f.x = self.rng.range(x0, x1);
        f.y = self.rng.range(y0, y1);
        f.face = self.rng.sign();
        f.goal_t = 0.0;
    }

    /// A name from the list that no fish has, other than `not`.
    pub fn suggest_name(&mut self, not: &str) -> String {
        let free: Vec<&str> = NAMES.iter().filter(|n| **n != not && !self.fish.iter().any(|f| f.name == **n)).copied().collect();
        if free.is_empty() { format!("Bé {}", self.fish.len() + 1) } else { free[(self.rng.next_u64() % free.len() as u64) as usize].to_string() }
    }

    /// Renames the fish called `old`; false when none is.
    pub fn rename(&mut self, old: &str, new: &str) -> bool {
        let Some(f) = self.fish.iter_mut().find(|f| f.name == old) else { return false };
        f.name = new.to_string();
        self.changed = true;
        true
    }

    fn add_fish(&mut self, kind: usize, growth: f32) -> usize {
        let name = self.suggest_name("");
        let variety = (self.rng.next_u64() % KINDS[kind].varieties() as u64) as u8;
        self.fish.push(Fish::new(kind, variety, name, growth));
        let i = self.fish.len() - 1;
        self.scatter(i);
        i
    }

    fn has(&self, g: Gear) -> bool {
        GEAR.iter().position(|e| e.0 == g).is_some_and(|i| self.placed[i])
    }

    /// Row of the water surface; it sinks and rises again during a water change.
    fn surface(&self) -> f32 {
        let full = (GLASS_TOP + 4) as f32;
        let low = self.sand_top() - 20.0;
        match self.change {
            Some(t) => {
                let p = (t / CHANGE_TIME).clamp(0.0, 1.0);
                let drained = ((1.0 - (p * 2.0 - 1.0).abs()) / 0.8).min(1.0);
                full + (low - full) * drained
            }
            None => full,
        }
    }

    fn sand_top(&self) -> f32 {
        (self.cells.h - 2 - SAND) as f32
    }

    /// Where the middle of fish `i` may be: left, right, top, bottom.
    fn bounds(&self, i: usize) -> (f32, f32, f32, f32) {
        let s = &self.fish[i].sprite;
        let (hw, hh) = (s.w as f32 / 2.0, s.h as f32 / 2.0);
        let (x0, x1) = (3.0 + hw, self.cells.w as f32 - 3.0 - hw);
        let (y0, y1) = (self.surface() + 1.0 + hh, self.sand_top() + 2.0 - hh);
        (x0, x1.max(x0), y0.min(y1), y1)
    }

    fn living(&self) -> impl Iterator<Item = &Fish> {
        self.fish.iter().filter(|f| !f.dead)
    }

    /// Dirt gained per second.
    fn dirt_rate(&self) -> f32 {
        let load: f32 = self.fish.iter().filter(|f| f.out.is_none()).map(|f| if f.dead { 10.0 } else { f.info().load() }).sum();
        let cover = self.algae.iter().map(|a| *a as f32).sum::<f32>() / (self.algae.len().max(1) as f32 * 3.0);
        let k = if self.has(Gear::Filter) { 0.4 } else { 1.0 };
        (2.0 + load) * (1.0 + cover) * k / HOUR
    }

    /// Everything that happens in the tank in `dt` seconds, its windows aside.
    fn sim(&mut self, dt: f32) {
        self.t += dt;
        let slow = dt * self.speed;
        if let Some(t) = &mut self.change {
            *t += dt;
            let p = *t / CHANGE_TIME;
            // The fresh water comes in during the second half.
            self.dirt = self.change_from * (2.0 - 2.0 * p).clamp(0.0, 1.0);
            if p >= 1.0 {
                self.change = None;
                self.dirt = 0.0;
                self.changed = true;
            }
        } else {
            self.dirt = (self.dirt + self.dirt_rate() * slow).min(100.0);
        }
        self.groove();
        self.grow_algae(slow);
        self.move_food(dt);
        self.move_bubbles(dt);
        self.breed(slow);
        if self.has(Gear::Clam) && self.dirt < 50.0 {
            self.pearl_t = (self.pearl_t + slow).min(PEARL_TIME);
        }
        for i in 0..self.fish.len() {
            self.live(i, slow);
            if self.fish[i].out.is_none() {
                self.swim(i, dt);
            }
        }
        self.hunt(slow);
        if self.dirt > 70.0 && !self.warned.0 {
            self.warned.0 = true;
            self.notes.push("Nước bể cá bẩn lắm rồi, thay nước kẻo cá nhảy ra ngoài.".into());
        } else if self.dirt < 50.0 {
            self.warned.0 = false;
        }
        if !self.warned.1 && self.living().any(|f| f.hunger > 90.0) {
            self.warned.1 = true;
            self.notes.push("Trong bể đói meo rồi, cho ăn đi.".into());
        } else if !self.living().any(|f| f.hunger > 60.0) {
            self.warned.1 = false;
        }
    }

    /// Follows the music: counts its beats, and hands out sunglasses when a song starts.
    fn groove(&mut self) {
        let Some(b) = self.music else {
            if self.dance.take().is_some() {
                for f in &mut self.fish {
                    f.shades = false;
                }
            }
            return;
        };
        let d = match self.dance {
            None => {
                for f in &mut self.fish {
                    f.shades = !f.dead && self.rng.chance(0.5);
                }
                b.phase
            }
            Some(d) => {
                let whole = if b.phase < d.fract() - 0.3 { d.floor() + 1.0 } else { d.floor() };
                whole + b.phase
            }
        };
        self.dance = Some(d);
    }

    /// How far the dance has come, in beats, while the fish dance.
    fn dancing(&self) -> Option<f32> {
        self.dance.filter(|_| self.change.is_none() && self.light)
    }

    /// How hard they dance: a slow song only sways them.
    fn dance_strength(&self) -> f32 {
        match self.music.map(|b| b.groove) {
            Some(Groove::Calm) => 0.4,
            Some(Groove::Sway) => 0.7,
            _ => 1.0,
        }
    }

    /// Hunger, health, growth, and jumping out of filthy water.
    fn live(&mut self, i: usize, dt: f32) {
        let dirt = self.dirt;
        let f = &mut self.fish[i];
        f.puffed = (f.puffed - dt).max(0.0);
        f.resprite();
        if f.dead {
            return;
        }
        f.hunger = (f.hunger + dt * HUNGER_RATE).min(100.0);
        if f.hunger >= 100.0 {
            f.health -= dt * 100.0 / (6.0 * HOUR);
        } else if f.hunger < 70.0 && dirt < 70.0 {
            f.health = (f.health + dt * 100.0 / (2.0 * HOUR)).min(100.0);
            f.growth = (f.growth + dt / GROW_TIME).min(1.0);
        }
        if f.health <= 0.0 {
            f.dead = true;
            self.notes.push(format!("{} đã chết vì bị bỏ đói.", f.name));
            self.changed = true;
            return;
        }
        // Time runs faster for a weak fish.
        let was_old = f.old();
        f.age += dt * if f.health < 60.0 { 1.5 } else { 1.0 };
        if f.age >= LIFE_END * f.lifespan() {
            f.dead = true;
            self.notes.push(format!("{} đã ra đi vì tuổi già.", f.name));
            self.changed = true;
            return;
        }
        if f.old() && !was_old {
            self.notes.push(format!("{} đã già rồi, bơi chậm hơn và không đẻ nữa.", f.name));
            self.changed = true;
        }
        if dirt >= JUMP_DIRT && f.out.is_none() && self.change.is_none() {
            let per_sec = (dirt - JUMP_DIRT + 2.0) / 22.0 / 600.0;
            if self.rng.chance(per_sec * dt) {
                self.jump(i);
            }
        }
    }

    fn jump(&mut self, i: usize) {
        let k = self.k;
        let inward = if self.right_side { -1.0 } else { 1.0 };
        let v = (inward * self.rng.range(160.0, 320.0) * k, -self.rng.range(420.0, 560.0) * k);
        let x = self.fish[i].x;
        let at = self.to_screen(x, self.surface());
        self.take_out(i, at, v);
        self.fish[i].face = inward;
        self.sounds.push(Sfx::Splash);
        self.splash(x, 6);
        let name = &self.fish[i].name;
        self.notes.push(if self.fish[i].info().amphibious() { format!("{name} chê nước bẩn, bò ra ngoài chơi rồi.") } else { format!("{name} nhảy ra ngoài vì nước bẩn quá! Kéo vào bể trong 5 phút nhé.") });
        self.changed = true;
    }

    fn take_out(&mut self, i: usize, at: (f32, f32), v: (f32, f32)) {
        self.fish[i].out = Some(Out { left: OUT_LIFE, x: Some(at.0), y: at.1, vx: v.0, vy: v.1, hop: 0.6, landed: false, win: None, grab: None, home: None, shown: 0 });
    }

    /// Puts fish `i` back in the water under screen point `at`.
    fn put_in(&mut self, i: usize, at: (f32, f32)) {
        let x = self.to_cell(at).0;
        self.fish[i].out = None;
        let (x0, x1, y0, _) = self.bounds(i);
        let f = &mut self.fish[i];
        (f.x, f.y) = (x.clamp(x0, x1), y0);
        (f.vx, f.vy) = (0.0, 14.0);
        f.goal = (f.x, y0 + 20.0);
        f.goal_t = 1.5;
        self.splash(x, 8);
        self.sounds.push(Sfx::Splash);
        self.changed = true;
    }

    fn splash(&mut self, x: f32, n: usize) {
        let y = self.surface() + 2.0;
        for _ in 0..n {
            let b = (x + self.rng.range(-5.0, 5.0), y + self.rng.range(1.0, 10.0), self.rng.range(0.0, 6.0));
            self.bubbles.push(b);
        }
    }

    fn swim(&mut self, i: usize, dt: f32) {
        let (x0, x1, y0, y1) = self.bounds(i);
        let kind = self.fish[i].kind;
        let info = &KINDS[kind];
        // Middle of the school, if it has one.
        let school = info.school.then(|| self.fish.iter().enumerate().filter(|(j, g)| *j != i && g.kind == kind && g.out.is_none() && !g.dead).fold((0.0, 0.0, 0.0), |s, (_, g)| (s.0 + g.x, s.1 + g.y, s.2 + 1.0))).filter(|s| s.2 > 0.0).map(|s| (s.0 / s.2, s.1 / s.2));
        // Pushed gently away from a fish it overlaps.
        let me = &self.fish[i];
        let away = self.fish.iter().enumerate().filter(|(j, g)| *j != i && g.out.is_none()).find_map(|(j, g)| {
            let (dx, dy) = (me.x - g.x, me.y - g.y);
            let (w, h) = ((me.sprite.w + g.sprite.w) as f32 * 0.42, (me.sprite.h + g.sprite.h) as f32 * 0.5);
            let side = if i > j { 1.0 } else { -1.0 };
            let push = |d: f32| if d.abs() < 0.5 { side } else { d.signum() };
            (dx.abs() < w && dy.abs() < h).then(|| (push(dx), push(dy)))
        });
        let (night, gasping, t, top) = (!self.light, self.dirt > 72.0, self.t, self.surface());
        let dancing = self.dancing().is_some();
        let f = &mut self.fish[i];
        if f.dead {
            // Floats up and drifts.
            let rise = 4.0 * dt;
            f.y += (top + 2.0 - f.y).clamp(-rise, rise);
            f.x = (f.x + (t * 0.3 + i as f32).sin() * 0.6 * dt).clamp(x0, x1);
            return;
        }
        f.scared = (f.scared - dt).max(0.0);
        f.groggy = (f.groggy - dt).max(0.0);
        f.goal_t -= dt;
        let half = f.sprite.w as f32 * 0.4;
        let mouth = f.x + f.face * half;
        let eager = f.hunger > 4.0 && f.scared <= 0.0;
        let far = |p: &Pellet| (p.x - mouth).powi(2) + (p.y - f.y).powi(2);
        let meal = if eager { self.food.iter().enumerate().min_by(|a, b| far(a.1).total_cmp(&far(b.1))).map(|(j, p)| (j, p.x, p.y)) } else { None };
        let mut speed = info.speed * if f.old() { 0.6 } else { 1.0 };
        if let Some((j, px, py)) = meal {
            f.goal = (px - f.face * half * 0.9, py);
            f.goal_t = 0.5;
            if night {
                f.groggy = GROGGY;
            }
            speed *= if night { 0.9 } else { 1.9 };
            let reach = 2.5 + f.sprite.h as f32 * 0.25;
            if (px - mouth).abs() < reach && (py - f.y).abs() < reach {
                self.food.swap_remove(j);
                f.hunger = (f.hunger - 14.0 / info.load().sqrt()).max(0.0);
            }
        } else if f.goal_t <= 0.0 || ((f.goal.0 - f.x).abs() < 3.0 && f.scared <= 0.0) {
            f.goal_t = self.rng.range(12.0, 30.0);
            let zone = if gasping {
                0.0
            } else if night {
                0.95
            } else {
                info.zone
            };
            let spread = if gasping || night { 0.08 } else { 0.35 };
            let y = (zone + self.rng.range(-spread, spread)).clamp(0.0, 1.0);
            f.goal = (self.rng.range(x0, x1), y0 + (y1 - y0) * y);
            if let Some(m) = school.filter(|_| self.rng.chance(0.75)) {
                f.goal = (m.0 + self.rng.range(-12.0, 12.0), m.1 + self.rng.range(-6.0, 6.0));
            }
        }
        if f.scared > 0.0 {
            speed *= 3.0;
        } else if night && meal.is_none() {
            // Hangs almost still asleep; a woken one wanders about slowly.
            speed *= if f.groggy > 0.0 { 0.4 } else { 0.12 };
        } else if dancing && meal.is_none() {
            speed *= 0.4;
        }
        if let (None, Some((ax, ay))) = (meal, away) {
            f.vx += ax * dt * 14.0;
            f.vy += ay * dt * 10.0;
        }
        f.goal = (f.goal.0.clamp(x0, x1), f.goal.1.clamp(y0, y1));
        let (dx, dy) = (f.goal.0 - f.x, f.goal.1 - f.y);
        let d = (dx * dx + dy * dy).sqrt().max(0.01);
        let want = speed * (d / 6.0).min(1.0);
        let ease = (dt * 2.5).min(1.0);
        f.vx += (dx / d * want - f.vx) * ease;
        f.vy += (dy / d * want * 0.7 - f.vy) * ease;
        f.x = (f.x + f.vx * dt).clamp(x0, x1);
        f.y = (f.y + f.vy * dt).clamp(y0, y1);
        if f.vx.abs() > 0.8 {
            f.face = f.vx.signum();
        }
        f.turn += (f.face - f.turn).clamp(-5.0 * dt, 5.0 * dt);
        f.phase = (f.phase + dt * (2.5 + f.vx.abs() * 0.55)) % std::f32::consts::TAU;
    }

    fn move_food(&mut self, dt: f32) {
        let (top, floor) = (self.surface(), self.sand_top() + 1.0);
        for p in &mut self.food {
            if p.y < floor {
                p.y = (p.y.max(top) + (2.0 + noise(p.x as i32, 3) * 2.5) * dt).min(floor);
            } else {
                p.rest += dt;
            }
        }
        // Leftovers rot and foul the water.
        let before = self.food.len();
        self.food.retain(|p| p.rest <= 25.0);
        self.dirt = (self.dirt + (before - self.food.len()) as f32 * 0.5).min(100.0);
    }

    fn move_bubbles(&mut self, dt: f32) {
        if self.has(Gear::Air) && self.rng.chance(dt * 9.0) {
            let x = self.cells.w as f32 * 0.82 + self.rng.range(-2.0, 2.0);
            self.bubbles.push((x, self.sand_top(), self.rng.range(0.0, 6.0)));
        }
        if self.has(Gear::Filter) && self.rng.chance(dt * 4.0) {
            let b = (self.rng.range(6.0, 12.0), self.surface() + self.rng.range(2.0, 7.0), self.rng.range(0.0, 6.0));
            self.bubbles.push(b);
        }
        if let Some(f) = self.fish.iter().find(|f| f.out.is_none() && !f.dead) {
            if self.rng.chance(dt * 0.25) {
                self.bubbles.push((f.x + f.face * f.sprite.w as f32 * 0.4, f.y, 0.0));
            }
        }
        let top = self.surface();
        for b in &mut self.bubbles {
            b.1 -= 11.0 * dt;
        }
        self.bubbles.retain(|b| b.1 > top + 1.0);
        self.bubbles.truncate(60);
    }

    fn grow_algae(&mut self, dt: f32) {
        let (w, h) = (self.cells.w / PATCH, self.cells.h / PATCH);
        if self.has(Gear::Snail) {
            // The snail crawls over the glass and eats what it passes.
            let step = dt.min(1.0);
            let (x, y, a) = &mut self.snail;
            *a += (noise((self.t * 0.25) as i32, 9) - 0.5) * 0.5 * step;
            *x += a.cos() * 0.9 * step;
            *y += a.sin() * 0.9 * step;
            let (lx, hx, ly, hy) = (5.0, self.cells.w as f32 - 9.0, (GLASS_TOP + 7) as f32, self.cells.h as f32 - 12.0);
            if *x < lx || *x > hx || *y < ly || *y > hy {
                *a = (self.cells.h as f32 / 2.0 - *y).atan2(self.cells.w as f32 / 2.0 - *x);
                *x = x.clamp(lx, hx);
                *y = y.clamp(ly, hy);
            }
            let i = (*y as i32 / PATCH * w + *x as i32 / PATCH) as usize;
            if let Some(c) = self.algae.get_mut(i) {
                *c = 0;
            }
        }
        self.algae_t += dt * if self.light { 1.0 } else { 0.4 } * (1.0 + self.dirt / 60.0);
        while self.algae_t > 45.0 {
            self.algae_t -= 45.0;
            let (x, y) = ((self.rng.next_u64() % w as u64) as i32, (self.rng.next_u64() % h as u64) as i32);
            let at = |x: i32, y: i32| if x < 0 || y < 0 || x >= w || y >= h { 2 } else { self.algae[(y * w + x) as usize] };
            // It spreads from the edges and from patches already there.
            let near = at(x - 1, y) + at(x + 1, y) + at(x, y - 1) + at(x, y + 1);
            if y * PATCH > GLASS_TOP + 4 && (near > 0 || self.rng.chance(0.1)) {
                let c = &mut self.algae[(y * w + x) as usize];
                *c = (*c + 1).min(3);
            }
        }
    }

    /// Now and then a pair of well kept grown fish of one kind has a fry.
    fn breed(&mut self, dt: f32) {
        self.breed_t -= dt;
        if self.breed_t > 0.0 {
            return;
        }
        self.breed_t = HOUR;
        if self.dirt > 45.0 || self.fish.len() >= MAX_FISH || !self.rng.chance(0.35) {
            return;
        }
        let ready = |k: usize| self.living().filter(|f| f.kind == k && f.growth >= 1.0 && !f.old() && f.hunger < 60.0 && f.out.is_none()).count() >= 2;
        if let Some(kind) = (0..KINDS.len()).find(|k| ready(*k)) {
            let i = self.add_fish(kind, 0.0);
            self.notes.push(format!("Bể cá có thêm thành viên mới: bé {}, {}!", self.fish[i].name, KINDS[kind].name.to_lowercase()));
            self.changed = true;
        }
    }

    /// A starving hunter snaps up a small neighbour when no food is left.
    fn hunt(&mut self, dt: f32) {
        let Some(h) = self.fish.iter().position(|f| f.info().hunter() && !f.dead && f.out.is_none() && f.hunger > 92.0) else { return };
        if !self.food.is_empty() || !self.rng.chance(dt * 0.004) {
            return;
        }
        let (x, y) = (self.fish[h].x, self.fish[h].y);
        let far = |f: &Fish| (f.x - x).powi(2) + (f.y - y).powi(2);
        let prey = (0..self.fish.len()).filter(|&i| i != h && self.fish[i].out.is_none() && self.fish[i].info().load() <= 1.0).min_by(|&a, &b| far(&self.fish[a]).total_cmp(&far(&self.fish[b])));
        if let Some(i) = prey {
            self.fish[h].hunger = 40.0;
            self.notes.push(format!("{} đói quá nên đớp mất {} rồi! Nhớ cho ăn đều nhé.", self.fish[h].name, self.fish[i].name));
            self.sounds.push(Sfx::Splash);
            let x = self.fish[i].x;
            self.fish.remove(i);
            self.splash(x, 8);
            self.changed = true;
        }
    }

    fn feed(&mut self) {
        let mid = self.rng.range(0.3, 0.7) * self.cells.w as f32;
        for _ in 0..12 {
            let x = (mid + self.rng.range(-14.0, 14.0)).clamp(5.0, self.cells.w as f32 - 6.0);
            let y = self.surface() - self.rng.range(0.0, 4.0);
            self.food.push(Pellet { x, y, rest: 0.0 });
        }
        self.food.truncate(80);
        self.sounds.push(Sfx::Drop);
        // Those put outside get their share where they are.
        for f in self.fish.iter_mut().filter(|f| !f.dead && f.out.as_ref().is_some_and(|o| o.home.is_some())) {
            f.hunger = (f.hunger - 35.0).max(0.0);
        }
    }

    /// A knock on the glass at cell (`x`, `y`): fish nearby dart away, a puffer blows itself up.
    fn tap(&mut self, x: f32, y: f32) {
        for f in self.fish.iter_mut().filter(|f| !f.dead && f.out.is_none()) {
            let (dx, dy) = (f.x - x, f.y - y);
            if dx * dx + dy * dy < 34.0 * 34.0 {
                if !self.light {
                    // Woken from its sleep: drifts up a little, too drowsy to dart away.
                    f.groggy = GROGGY;
                    f.goal = (f.x + dx.signum() * 14.0, f.y - 12.0);
                    f.goal_t = 6.0;
                    continue;
                }
                f.scared = 1.0;
                f.goal = (f.x + dx.signum() * 40.0, f.y + dy.signum() * 12.0);
                f.goal_t = 1.2;
                if f.info().id == "puffer" {
                    f.puffed = 4.0;
                }
            }
        }
        self.frame_t = 0.0;
        self.sounds.push(Sfx::Knock);
    }

    fn origin(&self) -> (f32, f32) {
        self.pos.map_or((0.0, 0.0), |p| (p.0 as f32, p.1 as f32))
    }

    fn to_screen(&self, x: f32, y: f32) -> (f32, f32) {
        let o = self.origin();
        (o.0 + x * self.ps as f32, o.1 + y * self.ps as f32)
    }

    fn to_cell(&self, c: (f32, f32)) -> (f32, f32) {
        let o = self.origin();
        ((c.0 - o.0) / self.ps as f32, (c.1 - o.1) / self.ps as f32)
    }

    /// Whether screen point `c` is over the tank.
    fn over(&self, c: (f32, f32)) -> bool {
        let (x, y) = self.to_cell(c);
        x >= 0.0 && y >= 0.0 && x < self.cells.w as f32 && y < self.cells.h as f32
    }

    /// `p` moved so that the whole tank lies inside `area`.
    fn inside(&self, p: (i32, i32), area: RECT) -> (i32, i32) {
        let (w, h) = (self.cells.w * self.ps, self.cells.h * self.ps);
        (p.0.clamp(area.left, (area.right - w).max(area.left)), p.1.clamp(area.top, (area.bottom - h).max(area.top)))
    }

    /// Night falls: the light goes out and the fish sleep until the user puts it on. In the
    /// morning it is as it was the day before.
    pub fn set_night(&mut self, night: bool) {
        let light = match (night, self.dusk) {
            (true, None) => {
                self.dusk = Some(self.light);
                false
            }
            (false, Some(lit)) => {
                self.dusk = None;
                self.light || lit
            }
            _ => return,
        };
        self.switch(light);
    }

    fn switch(&mut self, light: bool) {
        self.light = light;
        for f in &mut self.fish {
            f.goal_t = 0.0;
            f.groggy = 0.0;
        }
        self.frame_t = 0.0;
        self.changed = true;
    }

    /// Puts the middle of the tank at screen point `at`, as far as the screen allows.
    pub fn move_to(&mut self, at: (f32, f32)) {
        self.pos = Some((at.0 as i32 - self.cells.w * self.ps / 2, at.1 as i32 - self.cells.h * self.ps / 2));
        self.frame_t = 0.0;
        self.changed = true;
    }

    /// Runs the tank and its windows. `area_at` gives the work area around a screen point,
    /// `away` is how long the user has not touched the computer.
    pub fn tick(&mut self, dt: f32, cursor: (f32, f32), area_at: &dyn Fn(f32, f32) -> RECT, away: f32) {
        if !self.on || self.hidden {
            return;
        }
        if self.win.is_none() {
            self.k = win::system_scale();
            self.ps = ((2.5 * self.k).round() as i32).max(2);
            self.win = Some(PetWindow::create(WinKind::Pet));
            self.frame_t = 0.0;
            self.restack = true;
        }
        if !matches!(self.drag, Drag::Tank { .. }) {
            let p = self.pos.unwrap_or_else(|| {
                let a = win::work_area();
                (a.right, a.bottom)
            });
            self.pos = Some(p);
            let mid = self.to_screen(self.cells.w as f32 / 2.0, self.cells.h as f32 / 2.0);
            let area = area_at(mid.0, mid.1);
            self.right_side = mid.0 > (area.left + area.right) as f32 / 2.0;
            let fit = self.inside(p, area);
            if fit != self.shown_at {
                self.shown_at = fit;
                self.frame_t = 0.0;
            }
            self.pos = Some(fit);
        }
        self.sim(dt);
        self.move_out(dt, cursor, area_at);
        self.move_tool(dt, cursor);
        self.frame_t -= dt;
        if self.frame_t <= 0.0 {
            self.frame_t = 1.0 / self.fps(away);
            self.draw();
            if let (Some(w), Some(p)) = (&mut self.win, self.pos) {
                self.cells.paint(w, self.ps);
                w.present(p.0, p.1);
            }
        }
    }

    fn fps(&self, away: f32) -> f32 {
        if self.drag != Drag::None || self.change.is_some() {
            20.0
        } else if self.dancing().is_some() {
            15.0
        } else if away > 120.0 {
            8.0
        } else {
            12.0
        }
    }

    /// Seconds until the tank needs its next `tick`.
    pub fn interval(&self, away: f32) -> f32 {
        if !self.on || self.hidden {
            return f32::MAX;
        }
        let flying = self.fish.iter().any(|f| f.out.as_ref().is_some_and(|o| !o.landed || o.grab.is_some()));
        if flying || self.drag != Drag::None || (self.tool != Tool::None && self.tool_idle < 1.0) {
            return 1.0 / 60.0;
        }
        if self.fish.iter().any(|f| f.out.as_ref().is_some_and(|o| o.vx != 0.0)) {
            return 1.0 / 30.0;
        }
        if away < 120.0 && self.fish.iter().any(|f| !f.dead && f.out.as_ref().is_some_and(|o| o.home.is_some())) {
            return 1.0 / 20.0;
        }
        1.0 / self.fps(away)
    }

    /// Fish on the desktop: falling, flopping about, carried, running out of time.
    fn move_out(&mut self, dt: f32, cursor: (f32, f32), area_at: &dyn Fn(f32, f32) -> RECT) {
        let (k, ps, t) = (self.k, self.ps, self.t);
        let hop = self.dancing().map_or(0.0, |d| (d * std::f32::consts::PI).sin().abs() * 5.0 * self.dance_strength());
        let beside = self.to_screen(self.cells.w as f32 * if self.right_side { -0.15 } else { 1.15 }, self.cells.h as f32 * 0.5);
        for f in &mut self.fish {
            let old = f.old();
            let Some(o) = &mut f.out else { continue };
            let mut x = match o.x {
                Some(x) => x,
                None => {
                    o.y = beside.1;
                    beside.0
                }
            };
            let area = area_at(x, o.y);
            let half = f.sprite.h as f32 * ps as f32 / 2.0;
            let floor = area.bottom as f32 - half + ps as f32;
            let bubble = o.home.is_some() && !f.dead && !KINDS[f.kind].amphibious();
            // It stands where it was put, on the floor or in mid-screen.
            let floor = match o.home {
                Some(h) if !f.dead => h.1.clamp(area.top as f32 + half, floor.max(area.top as f32 + half)),
                _ => floor,
            };
            if let Some(g) = o.grab {
                x = cursor.0 + g.0;
                o.y = cursor.1 + g.1;
                o.landed = false;
            } else if let (true, Some(h)) = (bubble, o.home) {
                // Swims round lazily in its bubble, which drifts a little and hops to music.
                let r = bubble_cells(&f.sprite) as f32 * ps as f32 / 2.0;
                let fit = |v: f32, lo: i32, hi: i32| v.clamp(lo as f32 + r, (hi as f32 - r).max(lo as f32 + r));
                let i = h.0 * 0.01;
                x = fit(h.0 + (t * 0.5 + i).sin() * 5.0 * ps as f32, area.left, area.right);
                o.y = fit(h.1 + ((t * 0.8 + i).sin() * 2.5 - hop) * ps as f32, area.top, area.bottom);
                o.landed = true;
                f.phase = (f.phase + dt * 4.0) % std::f32::consts::TAU;
                f.face = if (t * 0.5 + i).cos() >= 0.0 { 1.0 } else { -1.0 };
                f.turn = f.face;
            } else if !o.landed {
                o.vy += 1500.0 * k * dt;
                x += o.vx * dt;
                o.y += o.vy * dt;
                let (l, r) = (area.left as f32 + half, area.right as f32 - half);
                if x < l || x > r {
                    x = x.clamp(l, r.max(l));
                    o.vx = -o.vx * 0.5;
                }
                if o.y >= floor && o.vy > 0.0 {
                    o.y = floor;
                    o.landed = true;
                    (o.vx, o.vy) = (0.0, 0.0);
                }
            } else if !f.dead && KINDS[f.kind].amphibious() {
                // Breathes air: strolls about on the floor, stopping now and then.
                o.y = floor;
                o.hop -= dt;
                if o.hop <= 0.0 {
                    o.hop = self.rng.range(1.5, 5.0);
                    let pace = KINDS[f.kind].speed.clamp(4.0, 9.0) * 4.0 * k * if old { 0.6 } else { 1.0 };
                    o.vx = if self.rng.chance(0.3) { 0.0 } else { self.rng.sign() * pace };
                }
                x += o.vx * dt;
                let (l, r) = (area.left as f32 + half, area.right as f32 - half);
                if x < l || x > r {
                    x = x.clamp(l, r.max(l));
                    o.vx = -o.vx;
                }
                if o.vx != 0.0 {
                    f.face = o.vx.signum();
                    f.turn = f.face;
                }
            } else {
                o.y = floor;
                o.hop -= dt;
                if o.hop <= 0.0 && !f.dead {
                    // Weaker and weaker as its time runs out.
                    let vigor = 0.35 + 0.65 * o.left / OUT_LIFE;
                    o.hop = self.rng.range(0.7, 2.2) / vigor;
                    o.vy = -self.rng.range(180.0, 340.0) * k * vigor;
                    o.vx = self.rng.range(-70.0, 70.0) * k;
                    o.landed = false;
                    f.face = self.rng.sign();
                    f.turn = f.face;
                }
            }
            o.x = Some(x);
            // Carried, it waits in its bubble too.
            let bubble = !f.dead && !KINDS[f.kind].amphibious() && (bubble || o.grab.is_some());
            let dry = !f.dead && !bubble && !KINDS[f.kind].amphibious();
            let walking = !f.dead && !dry && o.landed && o.vx != 0.0;
            if walking {
                f.phase = (f.phase + dt * 9.0) % std::f32::consts::TAU;
            }
            if dry {
                o.left -= dt;
                if o.left <= 0.0 {
                    f.dead = true;
                    self.notes.push(format!("{} đã chết vì ở ngoài nước quá lâu.", f.name));
                    self.changed = true;
                } else {
                    f.phase = (f.phase + dt * 16.0) % std::f32::consts::TAU;
                }
            }
            let beat = if f.dead || (!dry && !walking && !bubble) { 0 } else { (f.phase * 1.3) as u64 };
            let shown = 1 + beat + 10 * o.left.max(0.0) as u64 + 10_000 * (f.face > 0.0) as u64 + 100_000 * f.dead as u64 + 1_000_000 * bubble as u64;
            if o.win.is_none() {
                o.win = Some(PetWindow::create(WinKind::Pet));
                o.shown = 0;
                self.restack = true;
            }
            let Some(win) = &mut o.win else { continue };
            let round = bubble_cells(&f.sprite);
            let (w, h) = if bubble { (round, round) } else { (f.sprite.w + 4, f.sprite.h + 8) };
            let mid = if bubble { round as f32 / 2.0 } else { 6.0 + f.sprite.h as f32 / 2.0 };
            if o.shown != shown {
                o.shown = shown;
                let mut c = Cells::new(w, h);
                let (wag, gray) = if f.dead { (0.0, 0.6) } else { (if dry { 2.5 } else if bubble { 1.0 } else { 0.4 }, if old { 0.3 } else { 0.0 }) };
                let cy = mid;
                if bubble {
                    view::water_bubble(&mut c);
                }
                if walking {
                    f.sprite.draw_walking(&mut c, w as f32 / 2.0, cy, f.face, f.phase, wag, (0x8A8F98, gray));
                } else {
                    f.sprite.draw(&mut c, w as f32 / 2.0, cy, f.face, f.phase, wag, f.dead, (0x8A8F98, gray));
                }
                if dry && !f.dead {
                    // Time left, as a bar that turns from blue to red.
                    let (len, part) = (w - 4, o.left / OUT_LIFE);
                    c.fill(1, 0, len + 2, 4, 0x2B2233, 1.0);
                    c.fill(2, 1, len, 2, 0xF0F0F4, 1.0);
                    c.fill(2, 1, ((len as f32 * part).ceil() as i32).max(1), 2, if part > 0.35 { 0x5AA9E6 } else { 0xFF4D6D }, 1.0);
                }
                c.paint(win, ps);
            }
            win.present((x - (w * ps) as f32 / 2.0) as i32, (o.y - mid * ps as f32) as i32);
        }
    }

    /// The net or sponge follows the cursor while it is over the tank.
    fn move_tool(&mut self, dt: f32, cursor: (f32, f32)) {
        if self.tool == Tool::None {
            self.tool_win = None;
            return;
        }
        let shown = matches!(self.drag, Drag::Net(_) | Drag::Sponge) || self.over(cursor);
        self.tool_idle = if shown { 0.0 } else { self.tool_idle + dt };
        if self.tool_idle > 30.0 {
            self.tool = Tool::None;
        }
        if !shown {
            self.tool_win = None;
            return;
        }
        let (art, mid) = view::tool_art(self.tool == Tool::Net);
        let at = (cursor.0 as i32 - mid.0 * self.ps, cursor.1 as i32 - mid.1 * self.ps);
        match &self.tool_win {
            Some(w) if self.tool_shown == self.tool => w.move_to(at.0, at.1),
            _ => {
                let (w, h) = crate::character::rows_size(art);
                let mut c = Cells::new(w as i32, h as i32);
                c.rows(art, 0, 0, false);
                let mut win = PetWindow::create(WinKind::Overlay);
                c.paint(&mut win, self.ps);
                win.present(at.0, at.1);
                self.tool_win = Some(win);
                self.tool_shown = self.tool;
                self.restack = true;
            }
        }
        let (x, y) = self.to_cell(cursor);
        match self.drag {
            Drag::Net(None) => self.scoop(x, y, cursor),
            Drag::Sponge => self.wipe(x, y),
            _ => {}
        }
    }

    /// The net sweeps past cell (`x`, `y`): a fish in its mouth is caught, others dart away.
    fn scoop(&mut self, x: f32, y: f32, cursor: (f32, f32)) {
        let hit = self.fish.iter().position(|f| f.out.is_none() && (f.x - x).abs() < 7.0 + f.sprite.w as f32 * 0.2 && (f.y - y).abs() < 7.0 + f.sprite.h as f32 * 0.2);
        if let Some(i) = hit {
            self.take_out(i, cursor, (0.0, 0.0));
            if let Some(o) = &mut self.fish[i].out {
                o.grab = Some((0.0, 0.0));
            }
            self.drag = Drag::Net(Some(i));
            self.sounds.push(Sfx::Splash);
            self.splash(x, 6);
            return;
        }
        for f in self.fish.iter_mut().filter(|f| !f.dead && f.out.is_none() && f.scared <= 0.0) {
            if (f.x - x).abs() < 16.0 && (f.y - y).abs() < 14.0 {
                f.scared = 0.5;
                f.goal = (f.x + (f.x - x).signum() * 25.0, f.y + (f.y - y).signum() * 10.0);
                f.goal_t = 0.6;
            }
        }
    }

    fn wipe(&mut self, x: f32, y: f32) {
        let w = self.cells.w / PATCH;
        let mut wiped = false;
        for (i, a) in self.algae.iter_mut().enumerate() {
            let (cx, cy) = ((i as i32 % w * PATCH + PATCH / 2) as f32, (i as i32 / w * PATCH + PATCH / 2) as f32);
            if *a > 0 && (cx - x).abs() < 7.0 && (cy - y).abs() < 5.0 {
                *a = 0;
                wiped = true;
            }
        }
        if wiped {
            self.sounds.push(Sfx::Sweep);
            self.changed = true;
        }
    }

    /// Index of the fish whose desktop window is `hwnd`.
    fn out_fish(&self, hwnd: usize) -> Option<usize> {
        self.fish.iter().position(|f| f.out.as_ref().and_then(|o| o.win.as_ref()).is_some_and(|w| w.hwnd as usize == hwnd))
    }

    pub fn owns(&self, hwnd: usize) -> bool {
        self.win.as_ref().is_some_and(|w| w.hwnd as usize == hwnd) || self.out_fish(hwnd).is_some()
    }

    /// A mouse event on one of the tank's windows.
    pub fn event(&mut self, hwnd: usize, kind: EvKind, c: (f32, f32)) -> Ui {
        if let Some(i) = self.out_fish(hwnd) {
            match kind {
                EvKind::LDown => {
                    self.drag = Drag::Fish { i, from: c, moved: false };
                }
                EvKind::Move => self.pull(c),
                EvKind::LUp | EvKind::CaptureLost => {
                    self.drag = Drag::None;
                    self.let_go();
                }
                EvKind::RUp => return Ui::Open(Tank::fish_level(i)),
                _ => {}
            }
            return Ui::None;
        }
        match kind {
            EvKind::RUp => {
                let (x, y) = self.to_cell(c);
                return Ui::Open(self.fish_at(x, y).map_or(LEVEL0, Tank::fish_level));
            }
            EvKind::LDown => {
                let (o, at) = (self.pos.unwrap_or((0, 0)), self.to_cell(c));
                self.drag = match self.tool {
                    Tool::Net => Drag::Net(None),
                    Tool::Sponge => Drag::Sponge,
                    Tool::None if self.fish_at(at.0, at.1).is_some() => Drag::Fish { i: self.fish_at(at.0, at.1).unwrap_or(0), from: c, moved: false },
                    Tool::None => Drag::Tank { off: (c.0 as i32 - o.0, c.1 as i32 - o.1), from: c, moved: false },
                };
            }
            EvKind::Move => {
                self.pull(c);
                if let Drag::Tank { off, from, moved } = &mut self.drag {
                    *moved |= (c.0 - from.0).abs() + (c.1 - from.1).abs() > 8.0;
                    if *moved {
                        let p = (c.0 as i32 - off.0, c.1 as i32 - off.1);
                        self.pos = Some(p);
                        if let Some(w) = &self.win {
                            w.move_to(p.0, p.1);
                        }
                    }
                }
            }
            EvKind::LUp | EvKind::CaptureLost => match std::mem::replace(&mut self.drag, Drag::None) {
                Drag::Tank { moved: true, .. } => {
                    self.frame_t = 0.0;
                    self.changed = true;
                }
                Drag::Tank { .. } | Drag::Fish { moved: false, .. } if kind == EvKind::LUp => {
                    let (x, y) = self.to_cell(c);
                    if !self.take_pearl(x, y) {
                        self.tap(x, y);
                    }
                }
                Drag::Net(Some(_)) | Drag::Fish { moved: true, .. } => self.let_go(),
                _ => {}
            },
            _ => {}
        }
        Ui::None
    }

    /// The mouse moved to `c` with a fish pressed: past a few pixels the fish comes along.
    fn pull(&mut self, c: (f32, f32)) {
        let Drag::Fish { i, from, moved: false } = self.drag else { return };
        if (c.0 - from.0).abs() + (c.1 - from.1).abs() <= 8.0 || i >= self.fish.len() {
            return;
        }
        self.drag = Drag::Fish { i, from, moved: true };
        if self.fish[i].out.is_none() {
            let (x, y) = (self.fish[i].x, self.fish[i].y);
            let at = self.to_screen(x, y);
            self.take_out(i, at, (0.0, 0.0));
            self.sounds.push(Sfx::Splash);
            self.splash(x, 6);
        }
        if let Some(o) = &mut self.fish[i].out {
            o.grab = Some((o.x.unwrap_or(from.0) - from.0, o.y - from.1));
        }
    }

    /// The carried fish is let go: back in the tank, or it stays where it was put. A dead one let
    /// go outside is taken away.
    fn let_go(&mut self) {
        let Some(i) = self.fish.iter().position(|f| f.out.as_ref().is_some_and(|o| o.grab.is_some())) else { return };
        let Some(o) = &mut self.fish[i].out else { return };
        o.grab = None;
        (o.vx, o.vy) = (0.0, 0.0);
        let at = (o.x.unwrap_or(0.0), o.y);
        if self.over(at) {
            self.put_in(i, at);
        } else if self.fish[i].dead {
            self.fish.remove(i);
        } else if let Some(o) = &mut self.fish[i].out {
            o.home = Some(at);
            o.landed = true;
            o.left = OUT_LIFE;
        }
        self.changed = true;
    }

    /// The fish swimming at cell (`x`, `y`), the front one when several do.
    fn fish_at(&self, x: f32, y: f32) -> Option<usize> {
        self.fish.iter().rposition(|f| f.out.is_none() && (f.x - x).abs() < f.sprite.w as f32 / 2.0 && (f.y - y).abs() < f.sprite.h as f32 / 2.0)
    }

    /// What the strips of `level` lie around: the fish it is about, else the tank.
    pub fn anchor(&self, level: u32) -> RECT {
        let fish = self.fish.get(level.wrapping_sub(Tank::fish_level(0)) as usize);
        let (x, y) = self.pos.unwrap_or_default();
        match fish {
            Some(f) if f.out.is_none() => {
                let ps = self.ps as f32;
                let (cx, cy, w, h) = (x as f32 + f.x * ps, y as f32 + f.y * ps, f.sprite.w as f32 * ps / 2.0, f.sprite.h as f32 * ps / 2.0);
                RECT { left: (cx - w) as i32, top: (cy - h) as i32, right: (cx + w) as i32, bottom: (cy + h) as i32 }
            }
            _ => {
                if let Some(w) = fish.and_then(|f| f.out.as_ref()?.win.as_ref()) {
                    return w.rect();
                }
                RECT { left: x, top: y, right: x + self.cells.w * self.ps, bottom: y + self.cells.h * self.ps }
            }
        }
    }

    /// Cell of the clam's top left corner.
    fn clam_at(&self) -> (i32, i32) {
        ((self.cells.w as f32 * 0.58) as i32, self.sand_top() as i32 - 5)
    }

    fn pearl_ready(&self) -> bool {
        self.has(Gear::Clam) && self.pearl_t >= PEARL_TIME
    }

    fn take_pearl(&mut self, x: f32, y: f32) -> bool {
        let (cx, cy) = self.clam_at();
        if !self.pearl_ready() || (x - cx as f32 - 4.0).abs() > 7.0 || (y - cy as f32 - 4.0).abs() > 7.0 {
            return false;
        }
        self.pearl_t = 0.0;
        self.pearls += PEARL_PRICE;
        self.sounds.push(Sfx::Coin);
        self.changed = true;
        true
    }

    /// Runs menu command `id`, spending from or adding to `coins`.
    pub fn command(&mut self, id: u32, coins: &mut u32) {
        self.changed = true;
        self.frame_t = 0.0;
        match id {
            TOGGLE => {
                self.on = !self.on;
                if !self.on {
                    self.close_windows();
                }
            }
            FEED => self.feed(),
            CHANGE if self.change.is_none() => {
                self.change = Some(0.0);
                self.change_from = self.dirt;
                self.sounds.push(Sfx::Splash);
            }
            NET | SPONGE => {
                let tool = if id == NET { Tool::Net } else { Tool::Sponge };
                self.tool = if self.tool == tool { Tool::None } else { tool };
                self.tool_idle = 0.0;
            }
            BURY => self.fish.retain(|f| !f.dead),
            LIGHT => {
                self.switch(!self.light);
            }
            c if (SIZE0..SIZE0 + 3).contains(&c) => {
                let (w, h) = (self.cells.w, self.cells.h);
                self.set_size((c - SIZE0) as usize);
                // It grows from the middle of its base.
                self.pos = self.pos.map(|p| (p.0 + (w - self.cells.w) * self.ps / 2, p.1 + (h - self.cells.h) * self.ps));
            }
            c if (BUY0..BUY0 + KINDS.len() as u32).contains(&c) => {
                let kind = (c - BUY0) as usize;
                let price = KINDS[kind].price;
                if self.fish.len() < MAX_FISH && *coins >= price {
                    *coins -= price;
                    let growth = self.rng.range(0.3, 0.8);
                    let i = self.add_fish(kind, growth);
                    self.bought = Some(self.fish[i].name.clone());
                    self.fish[i].y = self.bounds(i).2;
                    let x = self.fish[i].x;
                    self.splash(x, 8);
                    self.sounds.extend([Sfx::Coin, Sfx::Splash]);
                }
            }
            c if (GEAR0..GEAR0 + GEAR.len() as u32).contains(&c) => {
                let i = (c - GEAR0) as usize;
                if self.owned[i] {
                    self.placed[i] = !self.placed[i];
                } else if *coins >= GEAR[i].3 {
                    *coins -= GEAR[i].3;
                    self.owned[i] = true;
                    self.placed[i] = true;
                    self.sounds.push(Sfx::Coin);
                }
            }
            c if (SCENE0..SCENE0 + SCENES.len() as u32).contains(&c) => {
                let i = (c - SCENE0) as usize;
                if self.scenes[i] {
                    self.scene = if self.scene == Some(i) { None } else { Some(i) };
                } else if *coins >= SCENES[i].2 {
                    *coins -= SCENES[i].2;
                    self.scenes[i] = true;
                    self.scene = Some(i);
                    self.sounds.push(Sfx::Coin);
                }
            }
            c if (SELL0..SELL0 + self.fish.len() as u32).contains(&c) => {
                let f = self.fish.remove((c - SELL0) as usize);
                *coins += f.price();
                self.sounds.push(Sfx::Coin);
            }
            _ => {}
        }
    }

    fn close_windows(&mut self) {
        self.win = None;
        self.tool_win = None;
        self.tool = Tool::None;
        self.drag = Drag::None;
        for o in self.fish.iter_mut().filter_map(|f| f.out.as_mut()) {
            o.win = None;
            o.grab = None;
        }
    }

    /// Takes everything off the screen while a fullscreen app is in front; time stops then.
    pub fn set_hidden(&mut self, hidden: bool) {
        self.hidden = hidden;
        if hidden {
            self.close_windows();
        }
    }

    pub fn raise(&self) {
        if let Some(w) = &self.win {
            w.keep_on_top();
        }
        for w in self.fish.iter().filter_map(|f| f.out.as_ref()?.win.as_ref()) {
            w.keep_on_top();
        }
        if let Some(w) = &self.tool_win {
            w.keep_on_top();
        }
    }

    pub fn rects(&self) -> Vec<RECT> {
        self.win.iter().chain(self.fish.iter().filter_map(|f| f.out.as_ref()?.win.as_ref())).map(|w| w.rect()).collect()
    }
}

/// Two pictures of a little tank for the window a pet is chosen in, at most `w` px wide.
pub fn preview(w: usize) -> Vec<(usize, usize, Vec<u32>)> {
    let mut t = Tank::empty();
    t.rng = Rng::seeded(11);
    t.set_size(0);
    for id in ["clown", "guppy", "turtle", "angel"] {
        t.add_fish(fish::kind_index(id).unwrap_or(0), 1.0);
    }
    for _ in 0..60 {
        t.sim(0.1);
    }
    (0..2)
        .map(|_| {
            for _ in 0..4 {
                t.sim(0.1);
            }
            t.draw();
            let (cw, ch) = (t.cells.w as usize, t.cells.h as usize);
            let h = w * ch / cw;
            (w, h, (0..w * h).map(|i| t.cells.px[i / w * ch / h * cw + i % w * cw / w]).collect())
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tank(ids: &[&str]) -> Tank {
        let mut t = Tank::empty();
        t.rng = Rng::seeded(7);
        t.on = true;
        t.speed = 1.0;
        for id in ids {
            t.add_fish(fish::kind_index(id).unwrap(), 1.0);
        }
        t
    }

    fn run(t: &mut Tank, secs: f32) {
        for _ in 0..(secs * 10.0) as usize {
            t.sim(0.1);
        }
    }

    const AREA: RECT = RECT { left: 0, top: 0, right: 1920, bottom: 1040 };

    #[test]
    fn the_light_goes_out_for_the_night_and_a_knock_wakes_the_fish_drowsy() {
        let mut t = Tank::empty();
        t.add_fish(0, 1.0);
        t.set_night(true);
        assert!(!t.light);
        t.tap(t.fish[0].x + 1.0, t.fish[0].y);
        assert!(t.fish[0].groggy > 0.0 && t.fish[0].scared == 0.0, "drowsy, not darting off");
        let mut t = Tank::parse(&t.to_text());
        t.command(LIGHT, &mut 0);
        t.set_night(true);
        assert!(t.light, "stays on once the user put it on");
        t.command(LIGHT, &mut 0);
        t.set_night(false);
        assert!(t.light, "on again in the morning");
    }

    #[test]
    fn fish_grow_old_and_die_of_old_age_big_ones_later() {
        let mut t = tank(&["guppy", "arowana"]);
        for f in &mut t.fish {
            f.age = OLD_AT - 5.0;
        }
        run(&mut t, 10.0);
        assert!(t.fish[0].old() && !t.fish[1].old(), "a big fish ages later");
        assert!(t.notes.iter().any(|n| n.contains("già")));
        assert!(t.fish[0].price() < Fish::new(t.fish[0].kind, 0, "x".into(), 1.0).price());
        t.fish[0].age = LIFE_END - 5.0;
        t.fish[0].hunger = 0.0;
        run(&mut t, 10.0);
        assert!(t.fish[0].dead && !t.fish[1].dead);
        assert!(t.notes.iter().any(|n| n.contains("tuổi già")));
    }

    #[test]
    fn fish_age_is_saved_and_old_saves_count_from_their_size() {
        let mut t = tank(&["guppy"]);
        t.fish[0].age = 123_456.0;
        assert_eq!(Tank::parse(&t.to_text()).fish[0].age, 123_456.0);
        let old_line = "on=1\nfish=guppy|0|Mi|0.500|20.0|100.0|0|\n";
        assert_eq!(Tank::parse(old_line).fish[0].age, 0.5 * GROW_TIME);
    }

    #[test]
    fn fish_stay_in_the_water_and_eat() {
        let mut t = tank(&["arowana", "guppy", "angel", "seahorse", "cory"]);
        for f in &mut t.fish {
            f.hunger = 60.0;
        }
        t.feed();
        for _ in 0..600 {
            t.sim(0.1);
            for i in 0..t.fish.len() {
                let (x0, x1, y0, y1) = t.bounds(i);
                let f = &t.fish[i];
                assert!(f.x >= x0 - 0.01 && f.x <= x1 + 0.01 && f.y >= y0 - 0.01 && f.y <= y1 + 0.01, "{} at {},{}", f.info().id, f.x, f.y);
            }
        }
        assert!(t.fish.iter().any(|f| f.hunger < 50.0), "somebody ate");
    }

    #[test]
    fn fish_jump_only_out_of_filthy_water() {
        let mut t = tank(&["guppy", "goldfish", "betta"]);
        t.dirt = 60.0;
        run(&mut t, 600.0);
        assert!(t.fish.iter().all(|f| f.out.is_none()));
        t.dirt = 100.0;
        run(&mut t, 1800.0);
        assert!(t.fish.iter().any(|f| f.out.is_some()), "fish flee filthy water");
        assert!(t.notes.iter().any(|n| n.contains("nhảy ra ngoài")));
    }

    #[test]
    fn a_fish_put_back_lives_and_one_left_out_dies() {
        let mut t = tank(&["goldfish", "betta"]);
        t.pos = Some(t.inside((AREA.right, AREA.bottom), AREA));
        t.take_out(0, (500.0, 500.0), (0.0, 0.0));
        t.take_out(1, (700.0, 500.0), (0.0, 0.0));
        for f in &mut t.fish {
            f.out.as_mut().unwrap().left = 20.0;
        }
        t.fish[0].out.as_mut().unwrap().grab = Some((0.0, 0.0));
        let at = t.to_screen(60.0, 40.0);
        t.fish[0].out.as_mut().unwrap().x = Some(at.0);
        t.fish[0].out.as_mut().unwrap().y = at.1;
        t.let_go();
        assert!(t.fish[0].out.is_none());
        t.fish[1].out.as_mut().unwrap().left = 0.0001;
        t.move_out(0.1, (0.0, 0.0), &|_, _| AREA);
        assert!(t.fish[1].dead && !t.fish[0].dead);
        t.command(BURY, &mut 0);
        assert_eq!(t.fish.len(), 1);
    }

    #[test]
    fn a_fish_dragged_out_lives_where_it_is_put() {
        let mut t = tank(&["goldfish", "turtle"]);
        t.pos = Some(t.inside((AREA.right, AREA.bottom), AREA));
        for (i, put) in [(0, (500.0, 300.0)), (1, (800.0, 400.0))] {
            let from = t.to_screen(t.fish[i].x, t.fish[i].y);
            t.drag = Drag::Fish { i, from, moved: false };
            t.pull((from.0 + 3.0, from.1));
            assert!(t.fish[i].out.is_none(), "a click takes nothing out");
            t.pull((from.0 + 30.0, from.1));
            let o = t.fish[i].out.as_mut().unwrap();
            assert!(o.grab.is_some());
            (o.x, o.y) = (Some(put.0), put.1);
            t.drag = Drag::None;
            t.let_go();
        }
        t.fish[0].hunger = 80.0;
        for _ in 0..8000 {
            t.t += 0.05;
            t.move_out(0.05, (0.0, 0.0), &|_, _| AREA);
        }
        let o = t.fish[0].out.as_ref().unwrap();
        assert!(!t.fish[0].dead && (o.x.unwrap() - 500.0).abs() < 30.0 && (o.y - 300.0).abs() < 30.0, "lives on in its bubble");
        assert_eq!(t.fish[1].out.as_ref().unwrap().y, 400.0, "walks where it was put, does not fall");
        t.feed();
        assert!(t.fish[0].hunger < 50.0);
        let back = Tank::parse(&t.to_text());
        assert_eq!(back.fish[0].out.as_ref().unwrap().home, Some((500.0, 300.0)));
        assert_eq!(back.fish[1].out.as_ref().unwrap().y, 400.0);
    }

    /// Draws fish in their bubbles: `MPETS_PREVIEW=dir cargo test bubble_fish -- --ignored`
    #[test]
    #[ignore]
    fn bubble_fish() {
        let dir = std::env::var("MPETS_PREVIEW").expect("MPETS_PREVIEW");
        let mut x = 0;
        let mut img = image::RgbaImage::from_pixel(1200, 330, image::Rgba([120, 150, 130, 255]));
        for id in ["guppy", "goldfish", "betta", "koi", "jellyfish"] {
            let Some(k) = fish::kind_index(id) else { continue };
            let s = Fish::new(k, 0, String::new(), 1.0).sprite;
            let n = bubble_cells(&s);
            let mut c = Cells::new(n, n);
            view::water_bubble(&mut c);
            s.draw(&mut c, n as f32 / 2.0, n as f32 / 2.0, 1.0, 1.0, 1.0, false, (0, 0.0));
            for py in 0..(n * 4).min(330) {
                for px in 0..n * 4 {
                    let p = c.get(px / 4, py / 4);
                    let a = p >> 24;
                    if x + px < 1200 {
                        let d = img.get_pixel_mut((x + px) as u32, py as u32);
                        for (j, sh) in [16, 8, 0].into_iter().enumerate() {
                            d[j] = (((p >> sh) & 0xFF) + d[j] as u32 * (255 - a) / 255).min(255) as u8;
                        }
                    }
                }
            }
            x += n * 4 + 10;
        }
        img.save(format!("{dir}/bubble_fish.png")).unwrap();
    }

    #[test]
    fn a_bought_fish_keeps_its_suggested_name_or_takes_a_new_one() {
        let mut t = tank(&[]);
        let mut coins = 100;
        t.command(BUY0 + fish::kind_index("guppy").unwrap() as u32, &mut coins);
        let first = t.bought.clone().unwrap();
        assert_eq!(t.fish[0].name, first);
        let other = t.suggest_name(&first);
        assert_ne!(other, first);
        assert!(t.rename(&first, "Bông Xù"));
        assert_eq!(t.fish[0].name, "Bông Xù");
        assert!(t.to_text().contains("|Bông Xù|"));
    }

    #[test]
    fn buying_is_limited_by_coins_and_room() {
        let mut t = tank(&[]);
        let mut coins = 20;
        let guppy = BUY0 + fish::kind_index("guppy").unwrap() as u32;
        for _ in 0..5 {
            t.command(guppy, &mut coins);
        }
        assert_eq!((t.fish.len(), coins), (3, 2));
        coins = 1000;
        for _ in 0..20 {
            t.command(guppy, &mut coins);
        }
        assert_eq!((t.fish.len(), coins), (MAX_FISH, 1000 - 7 * 6));
        t.command(GEAR0, &mut coins);
        assert!(t.has(Gear::Filter));
        let rich = coins;
        t.command(GEAR0, &mut coins);
        assert!(!t.has(Gear::Filter) && coins == rich, "putting gear away is free");
    }

    #[test]
    fn a_water_change_cleans_and_the_tank_survives_saving() {
        let mut t = tank(&["koi", "danio"]);
        t.dirt = 90.0;
        t.algae[40] = 2;
        t.command(CHANGE, &mut 0);
        run(&mut t, CHANGE_TIME + 1.0);
        assert!(t.dirt < 1.0 && t.change.is_none());
        t.take_out(1, (10.0, 10.0), (0.0, 0.0));
        t.dirt = 12.5;
        let back = Tank::parse(&t.to_text());
        assert_eq!(back.to_text(), t.to_text());
        assert!(back.fish[1].out.is_some());
    }

    #[test]
    fn a_closed_app_kills_no_fish() {
        let mut t = tank(&["koi", "shark", "discus"]);
        t.offline(30.0 * 24.0 * HOUR);
        assert!(t.dirt < JUMP_DIRT && t.living().count() == 3 && t.fish.iter().all(|f| f.hunger <= 85.0));
    }

    /// Draws tanks in several states: `MPETS_PREVIEW=dir cargo test tank_preview -- --ignored`
    #[test]
    #[ignore]
    fn tank_preview() {
        let dir = std::env::var("MPETS_PREVIEW").expect("MPETS_PREVIEW");
        let save = |t: &mut Tank, name: &str| {
            t.draw();
            let img = image::RgbaImage::from_fn(t.cells.w as u32 * 4, t.cells.h as u32 * 4, |x, y| {
                let c = t.cells.get(x as i32 / 4, y as i32 / 4);
                let back = 255 - (c >> 24);
                let ch = |s: u32, b: u32| (((c >> s) & 0xFF) + b * back / 255).min(255) as u8;
                image::Rgba([ch(16, 235), ch(8, 238), ch(0, 245), 255])
            });
            img.save(format!("{dir}/{name}.png")).unwrap();
        };
        let mut t = tank(&["guppy", "guppy", "neon", "neon", "clown", "goldfish", "betta", "angel", "cory", "puffer"]);
        t.placed = [true; GEAR.len()];
        t.pearl_t = PEARL_TIME;
        run(&mut t, 30.0);
        t.feed();
        run(&mut t, 2.0);
        save(&mut t, "tank_clean");
        t.dirt = 85.0;
        t.fish[3].dead = true;
        t.placed[2] = false;
        for _ in 0..40 {
            t.grow_algae(300.0);
        }
        run(&mut t, 20.0);
        save(&mut t, "tank_dirty");
        let mut t = tank(&["koi", "arowana", "shark", "flowerhorn", "discus", "cichlid", "seahorse", "danio", "platy", "danio"]);
        t.set_size(2);
        run(&mut t, 30.0);
        save(&mut t, "tank_big");
        t.light = false;
        save(&mut t, "tank_night");
        let mut t = tank(&["guppy", "neon", "clown", "goldfish", "perch", "mudskipper", "angel", "betta"]);
        t.music = Some(Beat { groove: Groove::House, period: 0.5, phase: 0.2, energy: 0.8 });
        run(&mut t, 20.0);
        save(&mut t, "tank_dance");
        let mut c = Cells::new(220, 420);
        let mut y = 2;
        for k in KINDS {
            let mut x = 2;
            let mut tall = 0;
            for v in 0..k.varieties() + 1 {
                let s = Sprite::new(k, v.min(k.varieties() - 1), 1.0, false);
                let s = if v == k.varieties() { s.shaded() } else { s };
                s.draw(&mut c, (x + s.w / 2) as f32, y as f32 + s.h as f32 / 2.0, 1.0, 0.0, 0.0, false, (0, 0.0));
                x += s.w + 3;
                tall = tall.max(s.h);
            }
            y += tall + 3;
        }
        t.cells = c;
        let img = image::RgbaImage::from_fn(880, 1680, |x, y| {
            let c = t.cells.get(x as i32 / 4, y as i32 / 4);
            if c == 0 { image::Rgba([120, 190, 220, 255]) } else { image::Rgba([(c >> 16) as u8, (c >> 8) as u8, c as u8, 255]) }
        });
        img.save(format!("{dir}/fish.png")).unwrap();
        for i in 0..SCENES.len() {
            let mut t = tank(&["guppy", "clown", "angel"]);
            t.scene = Some(i);
            run(&mut t, 20.0);
            save(&mut t, &format!("scene_{i}"));
        }
    }

    #[test]
    fn fish_dance_to_music_some_in_sunglasses() {
        let mut t = tank(&["guppy", "guppy", "neon", "clown", "goldfish", "angel", "betta", "platy"]);
        t.music = Some(Beat { groove: Groove::Dance, period: 0.5, phase: 0.1, energy: 0.8 });
        run(&mut t, 2.0);
        assert!(t.dancing().is_some());
        assert!(t.fish.iter().any(|f| f.shades));
        assert!(t.fish.iter().any(|f| f.sprite_key.2));
        t.music = None;
        run(&mut t, 1.0);
        assert!(t.dancing().is_none());
        assert!(t.fish.iter().all(|f| !f.shades && !f.sprite_key.2));
    }

    #[test]
    fn fish_that_breathe_air_walk_about_outside() {
        let mut t = tank(&["mudskipper", "guppy"]);
        let area = RECT { left: 0, top: 0, right: 1600, bottom: 900 };
        t.take_out(0, (800.0, 880.0), (0.0, 0.0));
        t.take_out(1, (400.0, 880.0), (0.0, 0.0));
        let mut xs = Vec::new();
        for _ in 0..400 {
            t.move_out(0.05, (0.0, 0.0), &|_, _| area);
            xs.push(t.fish[0].out.as_ref().unwrap().x.unwrap());
        }
        let o = t.fish[0].out.as_ref().unwrap();
        assert!(o.landed && o.left == OUT_LIFE);
        assert!(xs.iter().any(|x| (x - 800.0).abs() > 20.0));
        // A fish that cannot breathe flops and runs out of time.
        assert!(t.fish[1].out.as_ref().unwrap().left < OUT_LIFE);
    }

    /// Draws the bubbles of every level: `MPETS_PREVIEW=dir cargo test tank_panels -- --ignored`
    #[test]
    #[ignore]
    fn tank_panels() {
        let dir = std::env::var("MPETS_PREVIEW").expect("MPETS_PREVIEW");
        let mut t = tank(&["koi", "guppy", "clown", "shark"]);
        t.fish[2].dead = true;
        t.take_out(1, (500.0, 900.0), (0.0, 0.0));
        for l in [0, 1, 2, 3, 4, 5, 6, 10, 11] {
            crate::bubble::BubbleMenu::open_dock(t.panel(LEVEL0 + l, 40), RECT { left: 1400, top: 500, right: 1760, bottom: 740 }, AREA, 1.25).shot(&format!("{dir}/panel_{l}.png"));
        }
    }

    #[test]
    fn the_tank_stays_where_it_is_put() {
        let mut t = tank(&["guppy"]);
        (t.ps, t.pos) = (3, Some((700, 300)));
        assert_eq!(Tank::parse(&t.to_text()).pos, Some((700, 300)));
        assert_eq!(t.inside((700, 300), AREA), (700, 300));
        assert_eq!(t.inside((5000, -90), AREA), (1920 - 360, 0), "never off the screen");
        let base = 300 + t.cells.h * 3;
        t.command(SIZE0 + 2, &mut 0);
        assert_eq!(t.pos.unwrap().1 + t.cells.h * 3, base);
    }

    #[test]
    fn a_starving_crocodile_eats_only_small_fish() {
        let mut t = tank(&["crocodile", "koi", "guppy"]);
        t.fish[0].hunger = 95.0;
        for _ in 0..4000 {
            t.hunt(1.0);
        }
        assert_eq!(t.fish.iter().map(|f| f.info().id).collect::<Vec<_>>(), ["crocodile", "koi"]);
        assert!(t.fish[0].hunger < 50.0);
    }

    #[test]
    fn landscapes_are_bought_once_and_put_away() {
        let mut t = tank(&[]);
        let mut coins = 20;
        t.command(SCENE0 + 1, &mut coins);
        assert_eq!((coins, t.scene), (5, Some(1)));
        t.command(SCENE0 + 2, &mut coins);
        assert_eq!((coins, t.scene), (5, Some(1)), "too dear");
        t.command(SCENE0 + 1, &mut coins);
        assert_eq!((coins, t.scene), (5, None));
        let back = Tank::parse(&t.to_text());
        assert!(back.scenes[1] && !back.scenes[2] && back.scene.is_none());
    }

    #[test]
    fn fish_spread_over_the_whole_tank() {
        let mut t = tank(&["koi", "clown", "betta", "angel", "goldfish", "discus"]);
        t.set_size(2);
        let (mut left, mut right) = (0, 0);
        for _ in 0..120 {
            run(&mut t, 2.0);
            left += t.fish.iter().filter(|f| f.x < 50.0).count();
            right += t.fish.iter().filter(|f| f.x > 110.0).count();
        }
        assert!(left > 100 && right > 100, "left {left}, right {right} of 720");
    }
}
