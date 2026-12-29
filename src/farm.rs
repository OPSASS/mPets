pub mod birds;
mod panel;
mod roam;
mod view;
pub mod visit;

use std::path::PathBuf;

use crate::win::RECT;

use crate::cells::Cells;
use crate::music::{Beat, Groove};
use crate::rng::Rng;
use crate::sound::Sfx;
use crate::win::{self, EvKind, PetWindow, WinKind};
use birds::{Sprite, KINDS};
pub use panel::{LEVEL0, LEVEL_LAST};

pub const MAX_BIRDS: usize = 12;
/// Livestock is bigger: fewer fit in a yard.
const MAX_HERD: usize = 8;
const MAX_EGGS: usize = 10;
const MAX_POOP: usize = 40;
const HOUR: f32 = 3600.0;
/// A fed bird gets completely hungry (100) in six hours.
const HUNGER_RATE: f32 = 100.0 / (6.0 * HOUR);
const GROW_TIME: f32 = 4.0 * HOUR;
/// A fertile egg left in the yard this long hatches; an infertile one goes bad after `ROT_TIME`.
const HATCH_TIME: f32 = 30.0 * 60.0;
const ROT_TIME: f32 = 4.0 * HOUR;
/// Seconds between two births of a well kept animal that has a mate of its kind.
const BIRTH_TIME: f32 = 3.0 * HOUR;
/// Seconds between two droppings of a grown bird.
const POOP_TIME: f32 = 25.0 * 60.0;
/// How often a foal is a unicorn: of two horses, with a unicorn for a parent, and when bought.
const WONDER: (f32, f32, f32) = (0.12, 0.35, 0.08);
/// Mouthfuls of hay the trough holds.
const TROUGH: usize = 40;
/// Hunger one grain takes away.
const GRAIN: f32 = 9.0;
/// Seconds a bird woken at night stays up.
const GROGGY: f32 = 20.0;

/// Menu command ids of the poultry yard; the livestock yard has the same ones `HERD_SHIFT` higher.
pub const TOGGLE: u32 = 1700;
const FEED: u32 = 1701;
const EGGS: u32 = 1702;
pub const CLEAN: u32 = 1703;
const BURY: u32 = 1704;
const DOOR: u32 = 1708;
const LAMP: u32 = 1709;
const SIZE0: u32 = 1705;
const BUY0: u32 = 1710;
const SELL0: u32 = 1730;
/// What the user sends the pet to do: stroke or chase animal `id` - first, look after the yard.
const PAT0: u32 = 1800;
const CHASE0: u32 = 1820;
const TEND: u32 = 1840;
/// Ride or walk animal `id` - first (livestock), catch it (poultry).
const RIDE0: u32 = 1841;
const WALK0: u32 = RIDE0 + MAX_HERD as u32;
const CATCH0: u32 = 1841;
const FIRST: u32 = TOGGLE;
const LAST: u32 = 1859;
const HERD_SHIFT: u32 = 200;
pub const HERD_TOGGLE: u32 = TOGGLE + HERD_SHIFT;

/// Yard sizes in cells.
const SIZES: [(i32, i32); 3] = [(120, 46), (160, 50), (210, 54)];
const HERD_SIZES: [(i32, i32); 3] = [(150, 50), (195, 54), (245, 58)];
/// Rows of ground the birds walk on, and the dark base under it.
const GROUND: i32 = 12;
const BASE: i32 = 2;

const NAMES: [&str; 24] = [
    "Mơ", "Bông", "Vàng", "Na", "Lúa", "Thóc", "Ngô", "Cốm", "Mít", "Bột", "Kem", "Sữa", "Trứng", "Đậu", "Mè", "Mận", "Ổi", "Táo", "Gừng", "Nghệ", "Tiêu", "Bơ", "Cam", "Lạc",
];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Doing {
    Walk,
    Peck,
    Rest,
    /// Flapping and squawking after a click.
    Flap,
    /// Inside the coop for the night.
    Sleep,
}

struct Bird {
    kind: usize,
    variety: u8,
    name: String,
    /// 0 just hatched, 1 grown.
    growth: f32,
    hunger: f32,
    health: f32,
    dead: bool,
    /// Feet in the yard (cells), and where it is heading.
    x: f32,
    y: f32,
    goal: (f32, f32),
    /// Height above the ground while it hops, and its upward speed.
    z: f32,
    vz: f32,
    face: f32,
    doing: Doing,
    /// Seconds left of what it is doing.
    left: f32,
    phase: f32,
    lay_t: f32,
    poop_t: f32,
    /// Time toward its next young (livestock).
    birth_t: f32,
    /// Seconds a heart stays over it.
    love: f32,
    /// Wears sunglasses while the music plays.
    shades: bool,
    sprite: Sprite,
    sprite_key: (bool, bool),
    /// Out of the yard, on the screen.
    out: Option<roam::Out>,
    /// Walking to the open gate to go out.
    leaving: bool,
    /// Seconds it stays up half asleep after being woken at night.
    groggy: f32,
}

impl Bird {
    fn new(kind: usize, variety: u8, name: String, growth: f32) -> Bird {
        Bird {
            kind,
            variety,
            name,
            growth,
            hunger: 30.0,
            health: 100.0,
            dead: false,
            x: 40.0,
            y: 40.0,
            goal: (40.0, 40.0),
            z: 0.0,
            vz: 0.0,
            face: 1.0,
            doing: Doing::Rest,
            left: 1.0,
            phase: 0.0,
            lay_t: 0.0,
            poop_t: 0.0,
            birth_t: 0.0,
            love: 0.0,
            shades: false,
            sprite: Sprite::new(&KINDS[kind], variety as usize, growth < 0.5, false),
            sprite_key: (growth < 0.5, false),
            out: None,
            leaving: false,
            groggy: 0.0,
        }
    }

    fn info(&self) -> &'static birds::Kind {
        &KINDS[self.kind]
    }

    /// The sound it makes: chicks peep, everyone else speaks up.
    fn voice(&self) -> Sfx {
        if self.grown() || self.info().herd { self.info().sound } else { Sfx::Peep }
    }

    /// Cells from the middle of its body to its mouth when it eats off the ground.
    fn reach(&self) -> f32 {
        if self.info().herd { self.sprite.w as f32 * 0.38 } else { 0.0 }
    }

    fn grown(&self) -> bool {
        self.growth >= 1.0
    }

    /// Redraws its pictures when it grew up or put on sunglasses.
    fn resprite(&mut self) {
        let key = (self.growth < 0.5, self.shades && !self.dead);
        if key != self.sprite_key {
            self.sprite_key = key;
            self.sprite = Sprite::new(self.info(), self.variety as usize, key.0, key.1);
        }
    }

    fn price(&self) -> u32 {
        ((self.info().price as f32 * 0.5 * (0.4 + 0.6 * self.growth)) as u32).max(1)
    }

    fn state(&self) -> String {
        let who = format!("{}, {}", self.name, self.info().name.to_lowercase());
        if self.dead {
            return format!("{who}, đã chết");
        }
        let age = if self.growth < 0.5 {
            "còn bé"
        } else if !self.grown() {
            "đang lớn"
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

struct Egg {
    kind: usize,
    x: f32,
    y: f32,
    age: f32,
    fertile: bool,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Drag {
    None,
    /// Pressed on the yard: offset of the grab point, where the press was, and whether it moved.
    Yard { off: (i32, i32), from: (f32, f32), moved: bool },
    /// Pressed on bird `i`, in the yard or outside: where the press was, and whether it moved.
    Bird { i: usize, from: (f32, f32), moved: bool },
}

#[derive(PartialEq, Eq, Debug)]
pub enum Ui {
    None,
    /// Open this level of bubbles.
    Open(u32),
}

/// What the user sent the pet to do in a yard, by the name of the animal.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Errand {
    Pat(String),
    Chase(String),
    Tend,
    /// Rides on its back.
    Ride(String),
    /// Takes it for a walk on a lead.
    Walk(String),
    /// Runs it down and carries it about.
    Catch(String),
}

impl Errand {
    /// The animal it is about.
    pub fn animal(&self) -> Option<&str> {
        match self {
            Errand::Pat(n) | Errand::Chase(n) | Errand::Ride(n) | Errand::Walk(n) | Errand::Catch(n) => Some(n),
            Errand::Tend => None,
        }
    }
}

/// A yard of animals: poultry with a coop and a pond, or livestock with a barn and a mud hole.
pub struct Farm {
    pub on: bool,
    /// Livestock instead of poultry.
    herd: bool,
    /// The pet on the desktop, which the bubbles offer to send over: its name, and whether it is a person.
    pub keeper: Option<(String, bool)>,
    /// Name given to the animal just bought, until the user keeps it or picks another.
    pub bought: Option<String>,
    birds: Vec<Bird>,
    eggs: Vec<Egg>,
    grain: Vec<(f32, f32)>,
    poop: Vec<(f32, f32)>,
    size: usize,
    pos: Option<(i32, i32)>,
    shown_at: (i32, i32),
    cells: Cells,
    /// Fence, coop, ground and pond, drawn anew only when the size or the light changes.
    back: Cells,
    back_key: (i32, bool, bool),
    /// The gate in the fence is open: the birds go out on the screen as they like.
    door_open: bool,
    /// Droppings the birds outside left on the screen, for the app to show.
    pub screen_poop: Vec<(f32, f32)>,
    win: Option<PetWindow>,
    drag: Drag,
    /// Already warned about a dirty yard and hungry birds.
    warned: (bool, bool),
    /// Day of the month the rooster last crowed at dawn.
    crowed: u32,
    /// Dark, with everyone in bed: the lamp is off.
    night: bool,
    /// Whether it is night by the user's sleeping hours; None goes by the yard's own clock.
    pub bedtime: Option<bool>,
    /// It is night outside; the lamp goes off as it falls and on in the morning, and the user
    /// switches it at any time.
    late: bool,
    lamp: bool,
    ps: i32,
    k: f32,
    t: f32,
    frame_t: f32,
    hidden: bool,
    speed: f32,
    rng: Rng,
    /// The beat of the music playing, which the birds dance to.
    pub music: Option<Beat>,
    /// Beats danced since the music began, plus the part of the current one.
    dance: Option<f32>,
    /// News for the user, and sounds to play.
    pub notes: Vec<String>,
    pub sounds: Vec<Sfx>,
    /// The animal the mouse just let go of, and where.
    pub dropped: Option<(String, (f32, f32))>,
    /// Coins from eggs picked up, not yet handed over.
    pub coins: u32,
    /// New windows were made: the stacking order has to be renewed.
    pub restack: bool,
    /// Something worth saving happened.
    pub changed: bool,
}

fn file(herd: bool) -> PathBuf {
    crate::config::data_dir().join(if herd { "ranch.txt" } else { "farm.txt" })
}

fn number(v: &str, default: f32, hi: f32) -> f32 {
    v.parse::<f32>().ok().filter(|x| x.is_finite()).unwrap_or(default).clamp(0.0, hi)
}

/// The coop is shut and everyone sleeps from 20:00 to 6:00.
fn night_hour(h: u32) -> bool {
    !(6..20).contains(&h)
}

impl Farm {
    fn empty(herd: bool) -> Farm {
        let mut f = Farm {
            on: false,
            herd,
            keeper: None,
            birds: Vec::new(),
            eggs: Vec::new(),
            grain: Vec::new(),
            poop: Vec::new(),
            size: 1,
            pos: None,
            shown_at: (i32::MIN, 0),
            cells: Cells::new(1, 1),
            back: Cells::new(0, 0),
            back_key: (0, false, false),
            door_open: false,
            screen_poop: Vec::new(),
            win: None,
            drag: Drag::None,
            warned: (false, false),
            crowed: 0,
            night: false,
            bedtime: None,
            late: false,
            lamp: true,
            ps: 3,
            k: 1.0,
            t: 0.0,
            frame_t: 0.0,
            hidden: false,
            speed: std::env::var("MPETS_FAST").ok().and_then(|v| v.parse().ok()).unwrap_or(1.0),
            rng: Rng::new(),
            bought: None,
            music: None,
            dance: None,
            notes: Vec::new(),
            sounds: Vec::new(),
            coins: 0,
            dropped: None,
            restack: false,
            changed: false,
        };
        f.set_size(1);
        f
    }

    /// The saved yard, or a new one with a few animals. `offline` is how many seconds the app was closed.
    pub fn load(herd: bool, offline: f32) -> Farm {
        match std::fs::read_to_string(file(herd)) {
            Ok(text) => {
                let mut f = Farm::parse(herd, &text);
                if f.on {
                    f.offline(offline);
                }
                f
            }
            Err(_) => {
                let mut f = Farm::empty(herd);
                let first: &[&str] = if herd { &["pig", "cow", "goat"] } else { &["hen", "hen", "rooster", "duck"] };
                for id in first {
                    f.add_bird(birds::kind_index(id).unwrap_or(0), 1.0);
                }
                f
            }
        }
    }

    pub fn save(&self) {
        if self.on || file(self.herd).exists() {
            let _ = std::fs::create_dir_all(crate::config::data_dir());
            let _ = std::fs::write(file(self.herd), self.to_text());
        }
    }

    fn to_text(&self) -> String {
        let spots = |v: &[(f32, f32)]| v.iter().map(|p| format!("{:.0}:{:.0}", p.0, p.1)).collect::<Vec<_>>().join(",");
        let mut s = format!(
            "on={}\ndoor={}\nsize={}\npos={}\ncrowed={}\npoop={}\nhay={}\nlate={}\nlamp={}\n",
            self.on as u8,
            self.door_open as u8,
            self.size,
            self.pos.map_or(String::new(), |p| format!("{},{}", p.0, p.1)),
            self.crowed,
            spots(&self.poop),
            if self.herd { self.grain.len() } else { 0 },
            self.late as u8,
            self.lamp as u8,
        );
        for b in &self.birds {
            s += &format!(
                "bird={}|{}|{}|{:.3}|{:.1}|{:.1}|{}|{:.0}|{:.0}|{:.0}\n",
                b.info().id,
                b.variety,
                b.name.replace(['|', '\n'], " "),
                b.growth,
                b.hunger,
                b.health,
                b.dead as u8,
                b.lay_t,
                b.poop_t,
                b.birth_t
            );
        }
        for e in &self.eggs {
            s += &format!("egg={}|{:.0}|{:.0}|{:.0}|{}\n", KINDS[e.kind].id, e.x, e.y, e.age, e.fertile as u8);
        }
        s
    }

    fn parse(herd: bool, text: &str) -> Farm {
        let mut f = Farm::empty(herd);
        let mut hay = 0;
        for line in text.lines() {
            let Some((k, v)) = line.split_once('=') else { continue };
            match k {
                "on" => f.on = v == "1",
                "door" => f.door_open = v == "1",
                "size" => f.set_size(v.parse().unwrap_or(1)),
                "pos" => f.pos = v.split_once(',').and_then(|(x, y)| Some((x.parse().ok()?, y.parse().ok()?))),
                "late" => f.late = v == "1",
                "lamp" => f.lamp = v == "1",
                "hay" if herd => hay = v.parse().unwrap_or(0),
                "crowed" => f.crowed = v.parse().unwrap_or(0),
                "poop" => {
                    f.poop = v.split(',').filter_map(|p| p.split_once(':')).filter_map(|(x, y)| Some((x.parse().ok()?, y.parse().ok()?))).take(MAX_POOP).collect();
                }
                "bird" if f.birds.len() < f.max() => {
                    let p: Vec<&str> = v.split('|').collect();
                    let (Some(kind), true) = (birds::kind_index(p[0]), p.len() >= 7) else { continue };
                    let mut b = Bird::new(kind, p[1].parse().unwrap_or(0), p[2].to_string(), number(p[3], 1.0, 1.0));
                    b.hunger = number(p[4], 30.0, 100.0);
                    b.health = number(p[5], 100.0, 100.0);
                    b.dead = p[6] == "1";
                    b.lay_t = p.get(7).map_or(0.0, |v| number(v, 0.0, 10.0 * HOUR));
                    b.poop_t = p.get(8).map_or(0.0, |v| number(v, 0.0, POOP_TIME));
                    b.birth_t = p.get(9).map_or(0.0, |v| number(v, 0.0, BIRTH_TIME));
                    f.birds.push(b);
                    f.scatter(f.birds.len() - 1);
                }
                "egg" if f.eggs.len() < MAX_EGGS => {
                    let p: Vec<&str> = v.split('|').collect();
                    let (Some(kind), true) = (birds::kind_index(p[0]), p.len() >= 5) else { continue };
                    f.eggs.push(Egg { kind, x: number(p[1], 30.0, 999.0), y: number(p[2], 40.0, 999.0), age: number(p[3], 0.0, ROT_TIME), fertile: p[4] == "1" });
                }
                _ => {}
            }
        }
        f.fill_trough(hay);
        // The saved spots may lie outside a yard made smaller since.
        let (x0, x1, y0, y1) = f.walk_area();
        for e in &mut f.eggs {
            (e.x, e.y) = (e.x.clamp(x0, x1), e.y.clamp(y0, y1));
        }
        for p in &mut f.poop {
            *p = (p.0.clamp(x0, x1), p.1.clamp(y0, y1));
        }
        f
    }

    /// Time the app was closed: birds get hungry and the yard dirty, but nothing dies or hatches.
    fn offline(&mut self, secs: f32) {
        let secs = secs.max(0.0);
        for b in self.birds.iter_mut().filter(|b| !b.dead) {
            b.hunger = (b.hunger + secs * HUNGER_RATE).min(b.hunger.max(85.0));
        }
        let more = (secs / POOP_TIME * self.living().count() as f32 * 0.5) as usize;
        for _ in 0..more.min(MAX_POOP.saturating_sub(self.poop.len())) {
            let p = self.random_spot();
            self.poop.push(p);
        }
    }

    /// Most animals the yard holds.
    fn max(&self) -> usize {
        if self.herd { MAX_HERD } else { MAX_BIRDS }
    }

    fn shift(&self) -> u32 {
        if self.herd { HERD_SHIFT } else { 0 }
    }

    /// Bubble level or command `id` belongs to this yard.
    pub fn is_level(&self, id: u32) -> bool {
        (LEVEL0 + self.shift()..=LEVEL_LAST + self.shift()).contains(&id)
    }

    pub fn is_command(&self, id: u32) -> bool {
        !self.is_level(id) && (FIRST + self.shift()..=LAST + self.shift()).contains(&id)
    }

    pub fn is_clean(&self, id: u32) -> bool {
        id == CLEAN + self.shift()
    }

    /// The first level of the yard's bubbles.
    pub fn level0(&self) -> u32 {
        LEVEL0 + self.shift()
    }

    /// The errand command `id` sends the pet on.
    pub fn errand(&self, id: u32) -> Option<Errand> {
        match id.checked_sub(self.shift())? {
            TEND => Some(Errand::Tend),
            c @ PAT0..CHASE0 => self.name_at((c - PAT0) as usize).map(Errand::Pat),
            c @ CHASE0..TEND => self.name_at((c - CHASE0) as usize).map(Errand::Chase),
            c @ RIDE0..WALK0 if self.herd => self.name_at((c - RIDE0) as usize).map(|n| self.hands_on(n)),
            c @ WALK0..=LAST if self.herd => self.name_at((c - WALK0) as usize).map(Errand::Walk),
            c @ CATCH0..=LAST => self.name_at((c - CATCH0) as usize).map(Errand::Catch),
            _ => None,
        }
    }

    /// What the pet does with the animal called `name` when put right on it.
    pub fn hands_on(&self, name: String) -> Errand {
        if self.rideable(&name) { Errand::Ride(name) } else { Errand::Catch(name) }
    }

    fn set_size(&mut self, size: usize) {
        self.size = size.min(SIZES.len() - 1);
        let (w, h) = if self.herd { HERD_SIZES } else { SIZES }[self.size];
        self.cells = Cells::new(w, h);
        let hay = self.grain.len();
        self.grain.clear();
        if self.herd {
            self.fill_trough(hay);
        }
        self.frame_t = 0.0;
        let (x0, x1, y0, y1) = self.walk_area();
        for e in &mut self.eggs {
            (e.x, e.y) = (e.x.clamp(x0, x1), e.y.clamp(y0, y1));
        }
        for p in &mut self.poop {
            *p = (p.0.clamp(x0, x1), p.1.clamp(y0, y1));
        }
        for i in 0..self.birds.len() {
            if self.birds[i].out.is_none() {
                self.scatter(i);
            }
        }
    }

    /// Row where the ground starts.
    fn ground_top(&self) -> i32 {
        self.cells.h - BASE - GROUND
    }

    /// Where feet may be: left, right, top, bottom.
    fn walk_area(&self) -> (f32, f32, f32, f32) {
        let g = self.ground_top() as f32;
        let edge = if self.herd { 14.0 } else { 6.0 };
        (edge, self.cells.w as f32 - edge, g + 3.0, (self.cells.h - BASE - 1) as f32)
    }

    /// Middle and half sizes of the pond.
    fn pond(&self) -> (f32, f32, f32, f32) {
        let g = self.ground_top() as f32;
        (self.cells.w as f32 * 0.78, g + GROUND as f32 / 2.0 + 0.5, self.cells.w as f32 * 0.15, GROUND as f32 / 2.0 - 1.0)
    }

    fn in_pond(&self, x: f32, y: f32) -> bool {
        let (cx, cy, rx, ry) = self.pond();
        ((x - cx) / rx).powi(2) + ((y - cy) / ry).powi(2) < 1.0
    }

    /// Left edge, right edge and door of the coop or barn.
    fn coop(&self) -> (i32, i32, f32) {
        if self.herd { (3, 45, 24.0) } else { (3, 31, 17.0) }
    }

    /// Left and right end of the trough, and the row it stands on.
    fn trough(&self) -> (i32, i32, i32) {
        let left = self.coop().1 + 6;
        let right = (self.cells.w * 3 / 5).min(left + 56);
        (left, right, self.ground_top() + GROUND - 2)
    }

    /// Puts hay in the trough, spread along it, until it holds `n` mouthfuls.
    fn fill_trough(&mut self, n: usize) {
        let (l, r, y) = self.trough();
        while self.grain.len() < n.min(TROUGH) {
            let x = self.rng.range(l as f32 + 3.0, r as f32 - 3.0);
            self.grain.push((x, y as f32 - 3.0));
        }
    }

    fn random_spot(&mut self) -> (f32, f32) {
        let (x0, x1, y0, y1) = self.walk_area();
        for _ in 0..12 {
            let p = (self.rng.range(x0, x1), self.rng.range(y0, y1));
            if !self.in_pond(p.0, p.1) {
                return p;
            }
        }
        (x0 + 10.0, y1)
    }

    fn pond_spot(&mut self) -> (f32, f32) {
        let (cx, cy, rx, ry) = self.pond();
        let a = self.rng.range(0.0, std::f32::consts::TAU);
        let r = self.rng.range(0.0, 0.7);
        (cx + a.cos() * rx * r, cy + a.sin() * ry * r)
    }

    /// Puts bird `i` somewhere at random in the yard.
    fn scatter(&mut self, i: usize) {
        let p = self.random_spot();
        let face = self.rng.sign();
        let b = &mut self.birds[i];
        (b.x, b.y) = p;
        b.goal = p;
        b.face = face;
        b.doing = Doing::Rest;
        b.left = 0.5;
    }

    /// A name from the list that no bird has, other than `not`.
    pub fn suggest_name(&mut self, not: &str) -> String {
        let free: Vec<&str> = NAMES.iter().filter(|n| **n != not && !self.birds.iter().any(|b| b.name == **n)).copied().collect();
        if free.is_empty() { format!("Bé {}", self.birds.len() + 1) } else { free[(self.rng.next_u64() % free.len() as u64) as usize].to_string() }
    }

    /// Renames the bird called `old`; false when none is.
    pub fn rename(&mut self, old: &str, new: &str) -> bool {
        let Some(b) = self.birds.iter_mut().find(|b| b.name == old) else { return false };
        b.name = new.to_string();
        self.changed = true;
        true
    }

    fn add_bird(&mut self, kind: usize, growth: f32) -> usize {
        let name = self.suggest_name("");
        let variety = (self.rng.next_u64() % KINDS[kind].varieties() as u64) as u8;
        self.birds.push(Bird::new(kind, variety, name, growth));
        let i = self.birds.len() - 1;
        self.scatter(i);
        i
    }

    fn living(&self) -> impl Iterator<Item = &Bird> {
        self.birds.iter().filter(|b| !b.dead)
    }

    /// How dirty the yard is, 0..1.
    fn dirt(&self) -> f32 {
        (self.poop.len() as f32 / 30.0).min(1.0)
    }

    /// Whether an egg of `kind` can hatch: a grown male is about.
    fn fertile(&self, kind: usize) -> bool {
        let k = &KINDS[kind];
        match k.male() {
            Some(m) => self.living().any(|b| b.kind == m && b.grown()),
            None => self.living().filter(|b| b.info().family() == k.family() && b.grown()).count() >= 2,
        }
    }

    /// Everything that happens in the yard in `dt` seconds, its window aside.
    fn sim(&mut self, dt: f32, hour: (u32, u32)) {
        self.t += dt;
        let slow = dt * self.speed;
        let late = self.bedtime.unwrap_or_else(|| night_hour(hour.0));
        if late != self.late {
            self.late = late;
            self.lamp = !late;
            self.changed = true;
        }
        let night = !self.lamp;
        if night != self.night {
            self.night = night;
            for b in &mut self.birds {
                b.left = 0.0;
                b.groggy = 0.0;
            }
        }
        // The rooster greets the morning once a day.
        if hour.0 == 6 && self.crowed != hour.1 && self.living().any(|b| b.info().id == "rooster" && b.grown()) {
            self.crowed = hour.1;
            self.sounds.push(Sfx::Crow);
            self.changed = true;
        }
        self.groove();
        for i in 0..self.birds.len() {
            self.live(i, slow);
            self.birds[i].love -= dt;
            if self.birds[i].out.is_none() {
                self.act(i, dt);
            }
        }
        self.hatch(slow);
        self.births();
        let dirty = self.dirt() > 0.7;
        if dirty && !self.warned.0 {
            self.warned.0 = true;
            self.notes.push(format!("{} bẩn lắm rồi, dọn đi kẻo chúng ốm.", self.title()));
        } else if self.dirt() < 0.4 {
            self.warned.0 = false;
        }
        if !self.warned.1 && self.living().any(|b| b.hunger > 90.0) {
            self.warned.1 = true;
            self.notes.push(if self.herd { "Gia súc đói rồi, cho chúng ăn cỏ đi." } else { "Gà vịt đói rồi, rải thóc cho chúng ăn đi." }.into());
        } else if !self.living().any(|b| b.hunger > 60.0) {
            self.warned.1 = false;
        }
    }

    /// Follows the music: counts its beats, and hands out sunglasses when a song starts.
    fn groove(&mut self) {
        let Some(b) = self.music else {
            if self.dance.take().is_some() {
                for b in &mut self.birds {
                    b.shades = false;
                }
            }
            return;
        };
        let d = match self.dance {
            None => {
                for bird in &mut self.birds {
                    bird.shades = !bird.dead && self.rng.chance(0.5);
                }
                b.phase
            }
            Some(d) => (if b.phase < d.fract() - 0.3 { d.floor() + 1.0 } else { d.floor() }) + b.phase,
        };
        self.dance = Some(d);
    }

    /// How far the dance has come, in beats, while the birds are up to dance.
    fn dancing(&self) -> Option<f32> {
        self.dance.filter(|_| !self.night)
    }

    /// How hard they dance: a slow song only sways them.
    fn dance_strength(&self) -> f32 {
        match self.music.map(|b| b.groove) {
            Some(Groove::Calm) => 0.4,
            Some(Groove::Sway) => 0.7,
            _ => 1.0,
        }
    }

    /// Hunger, health, growth, laying and droppings.
    fn live(&mut self, i: usize, dt: f32) {
        let dirt = self.dirt();
        let (trough, front) = (self.herd.then(|| self.trough()), self.walk_area().3);
        let (in_pond, fertile) = {
            let b = &self.birds[i];
            (self.in_pond(b.x, b.y), self.fertile(b.kind) && b.grown())
        };
        let b = &mut self.birds[i];
        b.resprite();
        if b.dead {
            return;
        }
        b.hunger = (b.hunger + dt * HUNGER_RATE).min(100.0);
        if b.hunger >= 100.0 {
            b.health -= dt * 100.0 / (5.0 * HOUR);
        } else if dirt > 0.7 {
            b.health -= dt * 100.0 / (12.0 * HOUR);
        } else if b.hunger < 70.0 {
            b.health = (b.health + dt * 100.0 / (2.0 * HOUR)).min(100.0);
            b.growth = (b.growth + dt / GROW_TIME).min(1.0);
        }
        if b.health <= 0.0 {
            b.dead = true;
            let why = if b.hunger >= 100.0 { "bị bỏ đói" } else { "chuồng quá bẩn" };
            self.notes.push(format!("{} đã chết vì {why}.", b.name));
            self.changed = true;
            return;
        }
        let k = b.info();
        let outside = b.out.is_some();
        if k.herd && fertile && b.hunger < 60.0 && b.health > 50.0 {
            b.birth_t += dt;
        }
        if k.lay > 0.0 && b.grown() && b.hunger < 60.0 && b.health > 50.0 && b.doing != Doing::Sleep && !outside {
            b.lay_t += dt;
            if b.lay_t >= k.lay && !in_pond && self.eggs.len() < MAX_EGGS {
                b.lay_t = 0.0;
                // Behind the trough it would not be seen.
                let hidden = trough.is_some_and(|t| b.x > t.0 as f32 - 4.0 && b.x < t.1 as f32 + 4.0);
                self.eggs.push(Egg { kind: b.kind, x: b.x - b.face * 2.0, y: if hidden { front } else { b.y }, age: 0.0, fertile: fertile && !k.herd });
                self.sounds.push(k.sound);
                self.changed = true;
            }
        }
        b.poop_t += dt * if b.grown() { 1.0 } else { 0.5 };
        if b.poop_t >= POOP_TIME && b.doing != Doing::Sleep {
            b.poop_t = 0.0;
            if outside {
                self.drop_outside(i);
            } else if !in_pond && self.poop.len() < MAX_POOP {
                self.poop.push((b.x - b.face * 3.0, b.y));
            }
        }
    }

    /// Livestock with a mate and a full belly has young now and then.
    fn births(&mut self) {
        while let Some(i) = self.birds.iter().position(|b| b.birth_t >= BIRTH_TIME) {
            self.birds[i].birth_t = 0.0;
            if self.birds.len() >= self.max() {
                continue;
            }
            let b = &self.birds[i];
            let (mut kind, x, y, mother) = (b.kind, b.x, b.y, b.name.clone());
            // Of the horse family, a foal is mostly a horse and now and then a unicorn.
            if KINDS[kind].family() == "horse" {
                let magic = self.living().any(|b| b.info().rare() && b.grown());
                kind = self.horse_or_wonder(if magic { WONDER.1 } else { WONDER.0 });
            }
            let j = self.add_bird(kind, 0.0);
            (self.birds[j].x, self.birds[j].y) = (x, y);
            self.birds[j].goal = (x, y);
            let what = if KINDS[kind].rare() { "điều kỳ diệu là một chú kỳ lân" } else { "một con" };
            let kind_name = if KINDS[kind].rare() { String::new() } else { format!(" {}", KINDS[kind].name.to_lowercase()) };
            self.notes.push(format!("{mother} vừa sinh bé {}, {what}{kind_name} con!", self.birds[j].name));
            self.sounds.push(KINDS[kind].sound);
            self.changed = true;
        }
    }

    /// A horse, or with chance `p` a unicorn.
    fn horse_or_wonder(&mut self, p: f32) -> usize {
        let horse = birds::kind_index("horse").unwrap_or(0);
        if self.rng.chance(p) { KINDS[horse].wonder().unwrap_or(horse) } else { horse }
    }

    /// Eggs left lying about hatch when a male is around, or go bad.
    fn hatch(&mut self, dt: f32) {
        let mut i = 0;
        while i < self.eggs.len() {
            self.eggs[i].age += dt;
            let e = &self.eggs[i];
            if e.fertile && e.age >= HATCH_TIME && self.birds.len() < self.max() {
                let (x, y) = (e.x, e.y);
                let kind = match KINDS[e.kind].male() {
                    Some(m) if self.rng.chance(0.5) => m,
                    _ => e.kind,
                };
                self.eggs.swap_remove(i);
                let j = self.add_bird(kind, 0.0);
                (self.birds[j].x, self.birds[j].y) = (x, y);
                self.birds[j].goal = (x, y);
                self.notes.push(format!("Trứng vừa nở ra bé {}, {} con!", self.birds[j].name, KINDS[kind].name.to_lowercase()));
                self.sounds.push(Sfx::Peep);
                self.changed = true;
            } else if !e.fertile && e.age >= ROT_TIME {
                self.eggs.swap_remove(i);
                self.changed = true;
            } else {
                i += 1;
            }
        }
    }

    /// What bird `i` does next and how it moves: to grain, around the yard, into the pond or the coop.
    fn act(&mut self, i: usize, dt: f32) {
        if self.birds[i].dead {
            return;
        }
        let b = &mut self.birds[i];
        b.groggy = (b.groggy - dt).max(0.0);
        let groggy = b.groggy > 0.0;
        let (night, dancing) = (self.night && !groggy, self.dancing().is_some());
        let door = self.coop().2;
        let (x0, x1, y0, y1) = self.walk_area();
        {
            let b = &mut self.birds[i];
            // Hops after a click, and when the beat lifts it.
            if b.z > 0.0 || b.vz > 0.0 {
                b.vz -= 60.0 * dt;
                b.z = (b.z + b.vz * dt).max(0.0);
                if b.z <= 0.0 {
                    b.vz = 0.0;
                }
            }
            b.left -= dt;
        }
        let b = &self.birds[i];
        let (bx, by, hungry) = (b.x, b.y, b.hunger > 5.0);
        if night {
            let b = &mut self.birds[i];
            b.leaving = false;
            if b.doing == Doing::Sleep {
                return;
            }
            b.goal = (door, y0);
            b.doing = Doing::Walk;
            if (b.x - door).abs() < 1.5 && (b.y - y0).abs() < 1.5 {
                b.doing = Doing::Sleep;
                b.z = 0.0;
                return;
            }
        } else if self.birds[i].doing == Doing::Sleep {
            let b = &mut self.birds[i];
            b.doing = Doing::Walk;
            (b.x, b.y) = (door, y0);
            b.goal = (door + 10.0, y0 + 4.0);
        } else if let Some((j, side, stand, gy)) = self.nearest_food(i).filter(|_| hungry) {
            let b = &mut self.birds[i];
            let reach = b.reach();
            if b.doing != Doing::Flap {
                if (stand - b.x).abs() < 2.0 && (gy - b.y).abs() < 1.5 {
                    if reach > 0.0 {
                        b.face = side;
                    }
                    if b.doing != Doing::Peck {
                        b.doing = Doing::Peck;
                        b.left = 0.5;
                    } else if b.left <= 0.0 {
                        self.grain.swap_remove(j);
                        b.hunger = (b.hunger - GRAIN).max(0.0);
                        b.left = 0.0;
                        b.doing = Doing::Rest;
                    }
                } else {
                    b.goal = (stand, gy);
                    b.doing = Doing::Walk;
                }
            }
        } else if self.birds[i].left <= 0.0 && !(self.birds[i].doing == Doing::Walk && dist(&self.birds[i]) > 1.0) {
            let swims = self.birds[i].info().swims;
            let roll = self.rng.range(0.0, 1.0);
            let go_out = self.door_open && !dancing && !groggy && self.birds[i].hunger < 60.0 && self.rng.chance(0.25);
            let next = if groggy {
                // Stands there nodding off, a few unsteady steps at most.
                if roll < 0.35 { Doing::Walk } else { Doing::Rest }
            } else if go_out {
                Doing::Walk
            } else if dancing {
                // Dances where it stands, wandering a step now and then.
                if roll < 0.15 { Doing::Walk } else { Doing::Rest }
            } else if roll < 0.4 {
                Doing::Walk
            } else if roll < 0.75 {
                Doing::Peck
            } else {
                Doing::Rest
            };
            let goal = match next {
                Doing::Walk if go_out => self.gate_cell(),
                Doing::Walk if swims && self.rng.chance(0.4) => self.pond_spot(),
                Doing::Walk if dancing => {
                    let (dx, dy) = (self.rng.range(-6.0, 6.0), self.rng.range(-2.0, 2.0));
                    let p = ((bx + dx).clamp(x0, x1), (by + dy).clamp(y0, y1));
                    if self.in_pond(p.0, p.1) && !swims { (bx, by) } else { p }
                }
                Doing::Walk => self.random_spot(),
                _ => (bx, by),
            };
            let left = self.rng.range(1.5, 5.0);
            let b = &mut self.birds[i];
            b.leaving = go_out;
            b.doing = next;
            b.goal = goal;
            b.left = left;
        }
        let swim = self.in_pond(self.birds[i].x, self.birds[i].y);
        let b = &mut self.birds[i];
        if b.doing == Doing::Flap && b.left <= 0.0 {
            b.doing = Doing::Rest;
            b.left = 1.0;
        }
        let moving = matches!(b.doing, Doing::Walk | Doing::Flap);
        let (dx, dy) = (b.goal.0 - b.x, b.goal.1 - b.y);
        let d = (dx * dx + dy * dy).sqrt();
        if moving && d > 0.3 {
            let mut speed = b.info().speed * if b.grown() { 1.0 } else { 0.7 };
            if swim {
                speed *= 0.6;
            }
            if b.doing == Doing::Flap {
                speed *= 1.8;
            }
            if (dancing && !night) || groggy {
                speed *= 0.5;
            }
            let step = (speed * dt).min(d);
            b.x = (b.x + dx / d * step).clamp(x0, x1);
            b.y = (b.y + dy / d * step * 0.6).clamp(y0, y1);
            if dx.abs() > 0.4 {
                b.face = dx.signum();
            }
            b.phase = (b.phase + dt * speed * 0.9) % std::f32::consts::TAU;
        } else if b.doing == Doing::Walk {
            b.doing = Doing::Rest;
            if b.leaving {
                if self.door_open && !night {
                    self.leave(i);
                    return;
                }
                b.leaving = false;
            }
        }
        if b.doing == Doing::Peck {
            b.phase = (b.phase + dt * 5.0) % std::f32::consts::TAU;
        }
        // Now and then it makes itself heard.
        if !night && self.rng.chance(dt / 900.0) {
            self.sounds.push(b.voice());
        }
    }

    /// The food animal `i` has the shortest way to: its index, the side it lies on, and where to stand
    /// so that the mouth, not the middle of the body, is over it.
    fn nearest_food(&self, i: usize) -> Option<(usize, f32, f32, f32)> {
        let b = &self.birds[i];
        let (x0, x1, ..) = self.walk_area();
        let reach = b.reach();
        let sides: &[f32] = if reach > 0.0 { &[1.0, -1.0] } else { &[1.0] };
        let places = self.grain.iter().enumerate().flat_map(|(j, g)| sides.iter().map(move |&side| (j, side, g.0 - side * reach, g.1)));
        let way = |p: &(usize, f32, f32, f32)| (p.2 - b.x).powi(2) + (p.3 - b.y).powi(2);
        places.filter(|p| reach == 0.0 || (x0..=x1).contains(&p.2)).min_by(|p, q| way(p).total_cmp(&way(q))).map(|p| (p.0, p.1, p.2.clamp(x0, x1), p.3))
    }

    /// The user woke bird `i` at night: it comes out and stays up for a while, half asleep.
    fn rouse(&mut self, i: usize) {
        let b = &mut self.birds[i];
        if b.dead {
            return;
        }
        if b.groggy <= 0.0 {
            b.left = 0.0;
        }
        b.groggy = GROGGY;
        self.sounds.push(b.voice());
        self.frame_t = 0.0;
    }

    /// Whether cell (`x`, `y`) is on the coop.
    fn on_coop(&self, x: f32, y: f32) -> bool {
        let (l, r, _) = self.coop();
        let g = self.ground_top() as f32;
        x >= l as f32 && x < r as f32 && y >= g - 32.0 && y < g + 4.0
    }

    /// A click on bird `i`: it flaps, hops and squawks.
    fn startle(&mut self, i: usize) {
        if self.night {
            self.rouse(i);
            return;
        }
        let away = self.random_spot();
        let b = &mut self.birds[i];
        if b.dead || b.doing == Doing::Sleep {
            return;
        }
        b.doing = Doing::Flap;
        b.left = 0.8;
        b.vz = 14.0;
        b.goal = (b.x + (away.0 - b.x).signum() * 10.0, away.1);
        self.sounds.push(b.voice());
    }

    fn feed(&mut self) {
        if self.herd {
            self.fill_trough(TROUGH);
            self.sounds.extend([Sfx::Rustle, Sfx::Munch]);
            return;
        }
        let (x0, x1, y0, y1) = self.walk_area();
        let mid = self.rng.range(0.25, 0.55) * self.cells.w as f32;
        for _ in 0..16 {
            let p = ((mid + self.rng.range(-16.0, 16.0)).clamp(x0, x1), self.rng.range(y0, y1));
            if !self.in_pond(p.0, p.1) {
                self.grain.push(p);
            }
        }
        self.grain.truncate(60);
        self.sounds.push(Sfx::Rustle);
    }

    /// Picks up every egg, for coins.
    fn collect_eggs(&mut self) -> u32 {
        let coins: u32 = self.eggs.iter().map(|e| KINDS[e.kind].egg_price).sum();
        self.eggs.clear();
        if coins > 0 {
            self.sounds.push(Sfx::Coin);
        }
        coins
    }

    fn origin(&self) -> (f32, f32) {
        self.pos.map_or((0.0, 0.0), |p| (p.0 as f32, p.1 as f32))
    }

    fn to_cell(&self, c: (f32, f32)) -> (f32, f32) {
        let o = self.origin();
        ((c.0 - o.0) / self.ps as f32, (c.1 - o.1) / self.ps as f32)
    }

    /// `p` moved so that the whole yard lies inside `area`, its base on the bottom at most.
    fn inside(&self, p: (i32, i32), area: RECT) -> (i32, i32) {
        let (w, h) = (self.cells.w * self.ps, self.cells.h * self.ps);
        (p.0.clamp(area.left, (area.right - w).max(area.left)), p.1.clamp(area.top, (area.bottom - h).max(area.top)))
    }


    /// Runs the yard and its window. `cursor` is the mouse pointer, `area_at` gives the work
    /// area around a screen point, `away` is how long the user has not touched the computer.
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
        if !matches!(self.drag, Drag::Yard { moved: true, .. } | Drag::Bird { moved: true, .. }) {
            let p = self.pos.unwrap_or_else(|| {
                let a = win::work_area();
                // The livestock starts beside the poultry, not on top of it.
                (if self.herd { a.left + SIZES[1].0 * self.ps } else { a.left }, a.bottom)
            });
            let (w, h) = (self.cells.w * self.ps, self.cells.h * self.ps);
            let area = area_at((p.0 + w / 2) as f32, (p.1 + h / 2) as f32);
            let fit = self.inside(p, area);
            if fit != self.shown_at {
                self.shown_at = fit;
                self.frame_t = 0.0;
            }
            self.pos = Some(fit);
        }
        let (h, _, day, _, _) = win::local_time();
        self.sim(dt, (h, day));
        for i in 0..self.birds.len() {
            if self.birds[i].out.is_some() {
                self.roam(i, dt, cursor, area_at);
            }
        }
        self.frame_t -= dt;
        if self.frame_t <= 0.0 {
            self.frame_t = 1.0 / self.fps(away);
            self.draw();
            if let (Some(w), Some(p)) = (&mut self.win, self.pos) {
                self.cells.paint(w, self.ps);
                w.present(p.0, p.1);
            }
            self.show_out(false);
        } else if self.any_tame() {
            // Those with the pet move at its pace, not the yard's.
            self.show_out(true);
        }
    }

    fn fps(&self, away: f32) -> f32 {
        let busy = self.birds.iter().any(|b| !b.dead && (b.doing == Doing::Walk || b.doing == Doing::Flap || b.z > 0.0));
        if self.birds.iter().any(|b| b.out.is_some()) {
            // Birds outside walk across the screen, where a slow picture shows.
            return if busy { 20.0 } else if self.dancing().is_some() { 15.0 } else { 8.0 };
        }
        if self.dancing().is_some() {
            15.0
        } else if self.night || away > 120.0 {
            4.0
        } else if busy {
            12.0
        } else {
            6.0
        }
    }

    /// Seconds until the yard needs its next `tick`.
    pub fn interval(&self, away: f32) -> f32 {
        if !self.on || self.hidden {
            return f32::MAX;
        }
        if matches!(self.drag, Drag::Yard { moved: true, .. } | Drag::Bird { moved: true, .. }) {
            return 1.0 / 60.0;
        }
        if self.any_tame() {
            return 1.0 / 30.0;
        }
        1.0 / self.fps(away)
    }

    pub fn owns(&self, hwnd: usize) -> bool {
        self.win.as_ref().is_some_and(|w| w.hwnd as usize == hwnd) || self.out_bird(hwnd).is_some()
    }

    /// The bird at cell (`x`, `y`), the front one when several are.
    fn bird_at(&self, x: f32, y: f32) -> Option<usize> {
        let mut order: Vec<usize> = (0..self.birds.len()).filter(|&i| self.birds[i].doing != Doing::Sleep && self.birds[i].out.is_none()).collect();
        order.sort_by(|&a, &b| self.birds[b].y.total_cmp(&self.birds[a].y));
        order.into_iter().find(|&i| {
            let b = &self.birds[i];
            let s = &b.sprite;
            (b.x - x).abs() < s.w as f32 / 2.0 && y <= b.y - b.z + 1.0 && y >= b.y - b.z - s.h as f32
        })
    }

    fn egg_at(&self, x: f32, y: f32) -> Option<usize> {
        self.eggs.iter().position(|e| (e.x - x).abs() < 2.5 && (e.y - 1.5 - y).abs() < 2.5)
    }

    /// A mouse event on the yard's window or on a bird outside.
    pub fn event(&mut self, hwnd: usize, kind: EvKind, c: (f32, f32)) -> Ui {
        let outside = self.out_bird(hwnd);
        match kind {
            EvKind::RUp => {
                let (x, y) = self.to_cell(c);
                let bird = outside.or_else(|| self.bird_at(x, y));
                return Ui::Open(bird.map_or(LEVEL0, Farm::bird_level) + self.shift());
            }
            EvKind::LDown => {
                let (x, y) = self.to_cell(c);
                let bird = outside.or_else(|| self.bird_at(x, y).filter(|&i| !self.birds[i].dead));
                self.drag = match bird {
                    Some(i) => Drag::Bird { i, from: c, moved: false },
                    None => {
                        let o = self.pos.unwrap_or((0, 0));
                        Drag::Yard { off: (c.0 as i32 - o.0, c.1 as i32 - o.1), from: c, moved: false }
                    }
                };
            }
            EvKind::Move => match &mut self.drag {
                Drag::Yard { off, from, moved } => {
                    *moved |= (c.0 - from.0).abs() + (c.1 - from.1).abs() > 8.0;
                    if *moved {
                        let p = (c.0 as i32 - off.0, c.1 as i32 - off.1);
                        self.pos = Some(p);
                        if let Some(w) = &self.win {
                            w.move_to(p.0, p.1);
                        }
                    }
                }
                Drag::Bird { i, from, moved } => {
                    let i = *i;
                    if !*moved && (c.0 - from.0).abs() + (c.1 - from.1).abs() > 8.0 {
                        *moved = true;
                        self.lift(i, c);
                    } else if *moved {
                        self.hold_at(i, c);
                    }
                    self.frame_t = 0.0;
                }
                Drag::None => {}
            },
            EvKind::LUp | EvKind::CaptureLost => match std::mem::replace(&mut self.drag, Drag::None) {
                Drag::Yard { moved: true, .. } => {
                    self.frame_t = 0.0;
                    self.changed = true;
                }
                Drag::Bird { i, moved: true, .. } if i < self.birds.len() => {
                    self.let_go(i, c);
                    self.frame_t = 0.0;
                }
                Drag::Bird { i, .. } if kind == EvKind::LUp && outside.is_some() => {
                    self.hop(i);
                    self.frame_t = 0.0;
                }
                Drag::Yard { .. } | Drag::Bird { .. } if kind == EvKind::LUp => {
                    let (x, y) = self.to_cell(c);
                    if let Some(i) = self.egg_at(x, y) {
                        let e = self.eggs.swap_remove(i);
                        self.coins += KINDS[e.kind].egg_price;
                        self.sounds.push(Sfx::Coin);
                        self.changed = true;
                    } else if let Some(i) = self.bird_at(x, y) {
                        self.startle(i);
                    } else if self.night && self.on_coop(x, y) {
                        // A knock on the coop brings one of them out.
                        if let Some(i) = self.birds.iter().position(|b| b.doing == Doing::Sleep) {
                            self.rouse(i);
                        }
                    }
                    self.frame_t = 0.0;
                }
                _ => {}
            },
            _ => {}
        }
        Ui::None
    }

    pub fn title(&self) -> &'static str {
        if self.herd { "Chuồng gia súc" } else { "Chuồng gà vịt" }
    }

    /// The yard's place on the screen, which the bubbles lie around.
    pub fn anchor(&self) -> RECT {
        let (x, y) = self.pos.unwrap_or_default();
        // The empty sky above the coop is left out.
        let top = y + (self.ground_top() - if self.herd { 34 } else { 24 }).max(0) * self.ps;
        RECT { left: x, top, right: x + self.cells.w * self.ps, bottom: y + self.cells.h * self.ps }
    }

    /// Runs menu command `id`, spending from or adding to `coins`.
    pub fn command(&mut self, id: u32, coins: &mut u32) {
        self.changed = true;
        self.frame_t = 0.0;
        let Some(id) = id.checked_sub(self.shift()) else { return };
        match id {
            TOGGLE => {
                self.on = !self.on;
                if !self.on {
                    self.all_in();
                    self.close_windows();
                }
            }
            DOOR => {
                self.door_open = !self.door_open;
                self.sounds.push(Sfx::Rustle);
            }
            LAMP => self.lamp = !self.lamp,
            FEED => {
                self.feed();
                if self.night {
                    for i in 0..self.birds.len() {
                        self.rouse(i);
                    }
                }
            }
            EGGS => *coins += self.collect_eggs(),
            CLEAN => {
                if !self.poop.is_empty() {
                    self.poop.clear();
                    self.sounds.push(Sfx::Sweep);
                }
            }
            BURY => self.birds.retain(|b| !b.dead),
            c if (SIZE0..SIZE0 + SIZES.len() as u32).contains(&c) => {
                let (w, h) = (self.cells.w, self.cells.h);
                self.set_size((c - SIZE0) as usize);
                self.pos = self.pos.map(|p| (p.0 + (w - self.cells.w) * self.ps / 2, p.1 + (h - self.cells.h) * self.ps));
            }
            c if (BUY0..BUY0 + KINDS.len() as u32).contains(&c) => {
                let kind = (c - BUY0) as usize;
                let price = KINDS[kind].price;
                if KINDS[kind].herd == self.herd && !KINDS[kind].rare() && self.birds.len() < self.max() && *coins >= price {
                    *coins -= price;
                    let kind = if KINDS[kind].wonder().is_some() { self.horse_or_wonder(WONDER.2) } else { kind };
                    let i = self.add_bird(kind, 1.0);
                    if KINDS[kind].rare() {
                        self.notes.push("Bất ngờ chưa, con ngựa vừa mua là một chú kỳ lân!".into());
                    }
                    self.bought = Some(self.birds[i].name.clone());
                    self.startle(i);
                    self.sounds.push(Sfx::Coin);
                }
            }
            c if (SELL0..SELL0 + self.birds.len() as u32).contains(&c) => {
                let b = self.birds.remove((c - SELL0) as usize);
                if !b.dead {
                    *coins += b.price();
                    self.sounds.push(Sfx::Coin);
                }
            }
            _ => {}
        }
    }

    fn close_windows(&mut self) {
        self.win = None;
        self.drag = Drag::None;
        for b in &mut self.birds {
            if let Some(o) = &mut b.out {
                o.win = None;
                o.held = false;
            }
        }
    }

    /// Puts the animal in the pet's hands in front of the pet's window.
    pub fn raise_carried(&self) {
        let carried = |b: &&Bird| b.out.as_ref().is_some_and(|o| matches!(o.tame, Some((roam::Tame::Carried, _))));
        for w in self.birds.iter().filter(carried).filter_map(|b| b.out.as_ref()?.win.as_ref()) {
            w.keep_on_top();
        }
    }

    /// Takes the yard off the screen while a fullscreen app is in front; time stops then.
    pub fn set_hidden(&mut self, hidden: bool) {
        self.hidden = hidden;
        if hidden {
            self.close_windows();
        }
    }

    fn windows(&self) -> impl Iterator<Item = &PetWindow> {
        self.win.iter().chain(self.birds.iter().filter_map(|b| b.out.as_ref().and_then(|o| o.win.as_ref())))
    }

    pub fn raise(&self) {
        for w in self.windows() {
            w.keep_on_top();
        }
    }

    pub fn rects(&self) -> Vec<RECT> {
        self.windows().map(|w| w.rect()).collect()
    }
}

/// How far a bird still has to go.
fn dist(b: &Bird) -> f32 {
    ((b.goal.0 - b.x).powi(2) + (b.goal.1 - b.y).powi(2)).sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn farm(ids: &[&str]) -> Farm {
        let mut f = Farm::empty(ids.first().is_some_and(|id| KINDS[birds::kind_index(id).unwrap()].herd));
        f.rng = Rng::seeded(5);
        for id in ids {
            f.add_bird(birds::kind_index(id).unwrap(), 1.0);
        }
        f
    }

    fn run(f: &mut Farm, secs: f32) {
        for _ in 0..(secs / 0.5) as usize {
            f.sim(0.5, (12, 1));
        }
    }

    #[test]
    fn hungry_birds_eat_the_grain() {
        let mut f = farm(&["hen", "duck"]);
        for b in &mut f.birds {
            b.hunger = 80.0;
        }
        f.feed();
        let grain = f.grain.len();
        run(&mut f, 120.0);
        assert!(f.grain.len() < grain);
        assert!(f.birds.iter().all(|b| b.hunger < 80.0));
    }

    #[test]
    fn hens_lay_eggs_that_hatch_only_with_a_rooster() {
        let mut f = farm(&["hen"]);
        f.speed = 60.0;
        f.birds[0].lay_t = KINDS[0].lay;
        run(&mut f, 2.0);
        assert_eq!(f.eggs.len(), 1);
        assert!(!f.eggs[0].fertile);
        let mut g = farm(&["hen", "rooster"]);
        g.birds[0].lay_t = KINDS[0].lay;
        run(&mut g, 1.0);
        assert!(g.eggs.iter().any(|e| e.fertile));
        g.eggs[0].age = HATCH_TIME;
        run(&mut g, 1.0);
        assert_eq!(g.birds.len(), 3);
        assert!(g.birds[2].growth < 0.1);
    }

    #[test]
    fn eggs_sell_and_the_yard_survives_saving() {
        let mut f = farm(&["duck", "goose", "quail"]);
        f.on = true;
        f.eggs.push(Egg { kind: birds::kind_index("goose").unwrap(), x: 30.0, y: 40.0, age: 10.0, fertile: false });
        f.poop.push((20.0, 40.0));
        let g = Farm::parse(false, &f.to_text());
        assert_eq!(g.birds.len(), 3);
        assert_eq!(g.eggs.len(), 1);
        assert_eq!(g.poop.len(), 1);
        let mut coins = 0;
        let mut g = g;
        g.command(EGGS, &mut coins);
        assert_eq!(coins, 10);
        g.command(CLEAN, &mut coins);
        assert!(g.poop.is_empty());
    }

    #[test]
    fn starving_birds_die_and_the_night_sends_them_to_the_coop() {
        let mut f = farm(&["hen", "goose"]);
        f.birds[0].hunger = 100.0;
        f.birds[0].health = 0.5;
        run(&mut f, 200.0);
        assert!(f.birds[0].dead);
        for _ in 0..400 {
            f.sim(0.5, (22, 1));
        }
        assert_eq!(f.birds[1].doing, Doing::Sleep);
        f.sim(0.5, (7, 2));
        assert_ne!(f.birds[1].doing, Doing::Sleep);
    }

    #[test]
    fn music_gets_them_dancing_some_in_sunglasses() {
        let mut f = farm(&["hen", "hen", "duck", "goose", "quail", "rooster"]);
        f.music = Some(Beat { groove: Groove::Dance, period: 0.5, phase: 0.1, energy: 0.8 });
        run(&mut f, 1.0);
        assert!(f.dancing().is_some());
        assert!(f.birds.iter().any(|b| b.shades));
        f.music = None;
        run(&mut f, 1.0);
        assert!(f.birds.iter().all(|b| !b.shades));
    }

    #[test]
    fn animals_out_of_the_yard_dance_too() {
        for ids in [&["hen"], &["cow"]] {
            let mut f = farm(ids);
            f.on = true;
            f.pos = Some((200, 700));
            f.lift(0, (900.0, 500.0));
            f.let_go(0, (900.0, 500.0));
            run_out(&mut f, 3.0, 12);
            f.music = Some(Beat { groove: Groove::House, period: 0.5, phase: 0.75, energy: 0.8 });
            let (mut danced, mut n) = (0, 0);
            for _ in 0..60 {
                run_out(&mut f, 0.25, 12);
                f.birds[0].hunger = 0.0;
                let dance = f.dancing().map(|d| (d, f.dance_strength()));
                n += 1;
                danced += (f.birds[0].doing != Doing::Walk && f.birds[0].dance_move(dance, birds::Pose::Stand).is_some_and(|m| m.1 > 0.5 && m.0 == birds::Pose::Peck)) as i32;
            }
            assert!(f.birds[0].out.is_some());
            assert!(danced * 2 > n, "{ids:?} danced on the spot {danced} of {n}");
            f.music = None;
            run_out(&mut f, 0.5, 12);
            assert!(f.dancing().is_none());
        }
    }

    const SCREEN: RECT = RECT { left: 0, top: 0, right: 1920, bottom: 1040 };

    /// Runs the yard and the birds outside on a 1920 x 1040 work area, the yard on its floor.
    fn run_out(f: &mut Farm, secs: f32, hour: u32) {
        f.pos = Some((200, SCREEN.bottom - f.cells.h * f.ps));
        for _ in 0..(secs / 0.25) as usize {
            f.sim(0.25, (hour, 1));
            for i in 0..f.birds.len() {
                if f.birds[i].out.is_some() {
                    f.roam(i, 0.25, (1800.0, 100.0), &|_, _| SCREEN);
                }
            }
        }
    }

    #[test]
    fn an_open_gate_lets_the_birds_out_and_shutting_it_calls_them_home() {
        let mut f = farm(&["hen", "duck", "goose"]);
        f.command(DOOR, &mut 0);
        run_out(&mut f, 300.0, 12);
        assert!(f.birds.iter().any(|b| b.out.is_some()), "someone went out");
        for o in f.birds.iter().filter_map(|b| b.out.as_ref()) {
            assert!(o.x >= 0.0 && o.x <= SCREEN.right as f32 && o.y > 0.0 && o.y <= SCREEN.bottom as f32, "stays on the screen");
        }
        f.command(DOOR, &mut 0);
        run_out(&mut f, 400.0, 12);
        assert!(f.birds.iter().all(|b| b.out.is_none()), "all back home");
    }

    #[test]
    fn a_bird_dragged_out_walks_the_screen_and_dropped_on_the_yard_goes_back_in() {
        let mut f = farm(&["hen"]);
        f.pos = Some((200, SCREEN.bottom - f.cells.h * f.ps));
        f.lift(0, (1200.0, 300.0));
        f.let_go(0, (1200.0, 300.0));
        run_out(&mut f, 0.5, 12);
        let o = f.birds[0].out.as_ref().expect("stays out");
        assert!(o.z == 0.0 && (o.y - 300.0).abs() < 120.0, "landed just under where it was let go, not on the floor");
        let mut ys = Vec::new();
        for _ in 0..60 {
            run_out(&mut f, 1.0, 12);
            ys.push(f.birds[0].out.as_ref().expect("a dragged bird stays out with the gate shut").y);
        }
        let (lo, hi) = ys.iter().fold((f32::MAX, f32::MIN), |(a, b), &y| (a.min(y), b.max(y)));
        assert!(hi - lo > 40.0, "wanders up and down the screen, not along one line");
        let yard = f.anchor();
        let mid = ((yard.left + yard.right) as f32 / 2.0, (yard.bottom - 10) as f32);
        f.lift(0, (1200.0, 900.0));
        f.let_go(0, mid);
        assert!(f.birds[0].out.is_none());
    }

    #[test]
    fn a_bird_lifted_out_is_no_longer_drawn_in_the_yard() {
        let mut empty = farm(&[]);
        empty.draw();
        let mut f = farm(&["hen"]);
        f.draw();
        assert!(f.cells.px != empty.cells.px, "drawn while in the yard");
        f.lift(0, (1200.0, 300.0));
        f.draw();
        assert!(f.cells.px == empty.cells.px, "gone while held");
        f.let_go(0, (1200.0, 300.0));
        f.draw();
        assert!(f.cells.px == empty.cells.px, "gone while outside");
    }

    #[test]
    fn birds_outside_leave_droppings_on_the_screen_and_come_home_at_night() {
        let mut f = farm(&["hen"]);
        f.pos = Some((200, SCREEN.bottom - f.cells.h * f.ps));
        f.lift(0, (1500.0, 900.0));
        f.let_go(0, (1500.0, 900.0));
        f.birds[0].poop_t = POOP_TIME;
        run_out(&mut f, 2.0, 12);
        assert_eq!(f.screen_poop.len(), 1);
        assert!(f.poop.is_empty(), "nothing in the yard");
        run_out(&mut f, 600.0, 22);
        assert!(f.birds[0].out.is_none(), "home for the night");
    }

    #[test]
    fn at_night_the_lamp_wakes_everyone_and_a_touch_only_one_for_a_while() {
        let mut f = farm(&["hen", "goose", "rooster"]);
        let pass = |f: &mut Farm, secs: f32| (0..(secs * 4.0) as usize).for_each(|_| f.sim(0.25, (12, 1)));
        f.bedtime = Some(true);
        pass(&mut f, 200.0);
        assert!(f.birds.iter().all(|b| b.doing == Doing::Sleep), "in bed by the user's clock");
        f.rouse(1);
        pass(&mut f, 5.0);
        assert!(f.birds[1].doing != Doing::Sleep && f.birds[0].doing == Doing::Sleep, "only the one touched is up");
        pass(&mut f, 200.0);
        assert_eq!(f.birds[1].doing, Doing::Sleep, "back to bed");
        f.command(LAMP, &mut 0);
        pass(&mut f, 60.0);
        assert!(!f.night && f.birds.iter().all(|b| b.doing != Doing::Sleep), "the lamp gets them all up");
        f.bedtime = Some(false);
        pass(&mut f, 1.0);
        f.bedtime = Some(true);
        pass(&mut f, 200.0);
        assert!(f.birds.iter().all(|b| b.doing == Doing::Sleep), "off again the next night");
    }

    #[test]
    fn the_gate_stays_open_after_saving() {
        let mut f = farm(&["hen"]);
        f.on = true;
        f.command(DOOR, &mut 0);
        assert!(Farm::parse(false, &f.to_text()).door_open);
    }

    #[test]
    fn livestock_eats_gives_milk_breeds_and_survives_saving() {
        let mut f = farm(&["cow", "cow", "pig", "goat", "sheep", "horse"]);
        f.on = true;
        for b in &mut f.birds {
            b.hunger = 80.0;
        }
        f.feed();
        let grain = f.grain.len();
        run(&mut f, 200.0);
        assert!(f.grain.len() < grain, "they get their mouths to the food");
        let hay = f.grain.len();
        assert_eq!(Farm::parse(true, &f.to_text()).grain.len(), hay, "what is left in the trough is kept");
        f.birds.iter_mut().for_each(|b| b.hunger = 10.0);
        f.birds[0].lay_t = f.birds[0].info().lay;
        (f.birds[0].x, f.birds[0].y) = (60.0, 48.0);
        run(&mut f, 1.0);
        assert!(f.eggs.iter().any(|e| KINDS[e.kind].goods == birds::Goods::Milk && !e.fertile), "a pail of milk");
        f.birds[1].birth_t = BIRTH_TIME;
        f.birds[5].birth_t = 0.0;
        run(&mut f, 1.0);
        assert_eq!(f.birds.len(), 7);
        assert!(f.birds[6].growth < 0.1 && f.birds[6].info().id == "cow", "a calf");
        assert_eq!(f.birds[5].birth_t, 0.0, "a horse alone has no foal");
        let g = Farm::parse(true, &f.to_text());
        assert_eq!((g.birds.len(), g.eggs.len()), (7, f.eggs.len()));
        assert!(g.birds[0].birth_t > 0.0);
    }

    #[test]
    fn the_two_yards_never_answer_to_each_others_buttons() {
        let (a, b) = (farm(&["hen"]), farm(&["cow"]));
        for id in 1400..2200 {
            let mine = |f: &Farm| f.is_level(id) as u8 + f.is_command(id) as u8;
            assert!(mine(&a) + mine(&b) <= 1, "{id}");
            assert!(!(crate::aquarium::FIRST..=crate::aquarium::LEVEL_LAST).contains(&id) || mine(&a) + mine(&b) == 0, "{id}");
        }
        for f in [&a, &b] {
            for level in [LEVEL0, LEVEL0 + 1, LEVEL0 + 2, LEVEL0 + 3, Farm::bird_level(0)] {
                for i in f.panel(level + f.shift(), 100).items {
                    assert!(f.is_level(i.id) || f.is_command(i.id), "{} of {}", i.id, f.title());
                }
            }
        }
        let mut coins = 500;
        let mut b = b;
        b.command(BUY0, &mut coins);
        b.command(BUY0 + HERD_SHIFT, &mut coins);
        assert_eq!((b.birds.len(), coins), (1, 500), "no hens among the cattle");
        b.command(BUY0 + HERD_SHIFT + birds::kind_index("pig").unwrap() as u32, &mut coins);
        assert_eq!((b.birds.len(), coins), (2, 460));
    }

    #[test]
    fn a_visitor_is_waited_for_loved_and_run_from() {
        let mut f = farm(&["cow", "goat"]);
        f.on = true;
        f.pos = Some((200, 800));
        run(&mut f, 5.0);
        let name = f.birds[0].name.clone();
        let at = f.spot(&name).unwrap();
        f.wait_for(&name, at.x + 100.0);
        f.sim(0.5, (12, 1));
        assert!((f.spot(&name).unwrap().x - at.x).abs() < 1.0 && f.birds[0].face > 0.0, "stands still, facing the visitor");
        f.sounds.clear();
        f.petted(&name);
        assert!(f.birds[0].love > 0.0 && f.sounds == vec![Sfx::Moo]);
        f.chased(&name, at.x + 20.0);
        run(&mut f, 1.5);
        assert!((f.spot(&name).unwrap().x - at.x).abs() > 10.0, "runs");
        f.eggs.push(Egg { kind: f.birds[0].kind, x: 60.0, y: 48.0, age: 0.0, fertile: false });
        assert!(f.needs_care());
        assert_eq!(f.tended(), f.birds[0].info().egg_price);
        assert!(f.eggs.is_empty() && f.poop.is_empty());
    }

    #[test]
    fn hay_goes_into_the_trough_and_no_further_than_it_holds() {
        for size in 0..3 {
            let mut f = farm(&["cow", "horse"]);
            f.set_size(size);
            f.feed();
            f.feed();
            let (l, r, _) = f.trough();
            assert_eq!(f.grain.len(), TROUGH);
            assert!(f.grain.iter().all(|g| g.0 > l as f32 && g.0 < r as f32));
            for b in &mut f.birds {
                b.hunger = 60.0;
            }
            f.on = true;
            run(&mut f, 60.0);
            assert!(f.birds.iter().all(|b| b.hunger < 30.0), "size {size}: everyone reaches it");
        }
    }

    #[test]
    fn a_horse_now_and_then_turns_out_a_unicorn() {
        let mut f = farm(&[]);
        let magic = (0..4000).filter(|_| KINDS[f.horse_or_wonder(0.1)].rare()).count();
        assert!((250..600).contains(&magic), "{magic}");
        let unicorn = birds::kind_index("unicorn").unwrap();
        let mut coins = 9999;
        f.command(BUY0 + HERD_SHIFT + unicorn as u32, &mut coins);
        assert!(f.birds.is_empty(), "never sold as such");
        f.add_bird(unicorn, 1.0);
        f.add_bird(birds::kind_index("horse").unwrap(), 1.0);
        assert!(f.fertile(unicorn), "it has foals with a horse");
        let g = Farm::parse(true, &f.to_text());
        assert_eq!(g.birds[0].info().id, "unicorn");
        assert!(g.birds[0].price() > g.birds[1].price());
    }

    #[test]
    fn a_ridden_animal_grows_leaves_the_yard_and_is_free_when_left_alone() {
        let mut f = farm(&["horse"]);
        f.on = true;
        f.pos = Some((200, 700));
        run(&mut f, 1.0);
        let name = f.birds[0].name.clone();
        assert!(f.rideable(&name));
        let from = f.spot(&name).unwrap();
        assert_eq!(f.under(from.x, from.y - from.h), Some(name.clone()));
        assert_eq!(f.under(from.x + 400.0, from.y), None);
        let mut far = 0.0f32;
        for _ in 0..80 {
            let (x, y, up, _) = f.ridden(&name, 112.0).unwrap();
            assert!(up > 20.0 && y - up > 100.0, "the rider stays on the screen");
            far = far.max((x - from.x).abs());
            run_out(&mut f, 0.25, 12);
        }
        assert!(far > 100.0, "goes about: {far}");
        assert!(f.birds[0].out.as_ref().unwrap().big > 0);
        run_out(&mut f, 2.0, 12);
        let o = f.birds[0].out.as_ref();
        assert!(o.is_none_or(|o| o.tame.is_none() && o.big == 0), "small and free again");
        run_out(&mut f, 90.0, 12);
        assert!(f.birds[0].out.is_none(), "back in the shut yard");
    }

    #[test]
    fn a_led_animal_follows_and_a_carried_one_is_put_down_on_the_floor() {
        let mut f = farm(&["cow"]);
        f.on = true;
        f.pos = Some((200, 700));
        let name = f.birds[0].name.clone();
        let at = f.spot(&name).unwrap();
        for _ in 0..100 {
            f.led(&name, at.x + 300.0, at.y + 20.0).unwrap();
            run_out(&mut f, 0.25, 12);
        }
        assert!((f.spot(&name).unwrap().x - at.x - 300.0).abs() < 5.0);

        let mut f = Farm::empty(false);
        f.on = true;
        f.pos = Some((200, 700));
        f.add_bird(birds::kind_index("hen").unwrap(), 1.0);
        f.door_open = true;
        let name = f.birds[0].name.clone();
        assert!(!f.rideable(&name));
        f.carried(&name, 900.0, 500.0, 560.0, 1.0);
        let r = f.animal_rect(f.level_of(&name).unwrap()).unwrap();
        assert!(r.left < 900 && r.right > 900 && r.top < 500 && r.bottom > 500 && r.bottom < 560, "bubbles go over it, not over the yard");
        run_out(&mut f, 1.5, 12);
        let o = f.birds[0].out.as_ref().unwrap();
        assert!(o.z == 0.0 && o.tame.is_none());
    }

    #[test]
    fn an_animal_stands_still_under_its_bubbles() {
        let mut f = farm(&["horse", "goat"]);
        f.on = true;
        f.pos = Some((200, 700));
        run(&mut f, 3.0);
        let level = f.level_of(&f.birds[1].name.clone()).unwrap();
        f.stay(level);
        let at = f.animal_rect(level).unwrap();
        for _ in 0..200 {
            f.stay(level);
            f.sim(0.05, (12, 1));
        }
        assert!((f.animal_rect(level).unwrap().left - at.left).abs() < 6);
        assert!(f.animal_rect(f.level0()).is_none());
        assert!(at.top > f.pos.unwrap().1, "right over its head");
    }

    /// Draws a person and a cat riding, leading and carrying: `MPETS_PREVIEW=dir cargo test ride_preview -- --ignored`
    #[test]
    #[ignore]
    fn ride_preview() {
        use crate::character::{Character, Key};
        use birds::Pose;
        let dir = std::env::var("MPETS_PREVIEW").unwrap_or_else(|_| ".".into());
        let (w, h) = (1500usize, 520usize);
        let mut img = image::RgbaImage::from_pixel(w as u32, h as u32, image::Rgba([200, 220, 200, 255]));
        let mut blit = |px: &[u32], pw: usize, left: i32, top: i32| {
            for (i, &p) in px.iter().enumerate() {
                let (x, y) = (left + (i % pw) as i32, top + (i / pw) as i32);
                if p >> 24 > 0x7F && x >= 0 && y >= 0 && (x as usize) < w && (y as usize) < h {
                    img.put_pixel(x as u32, y as u32, image::Rgba([(p >> 16) as u8, (p >> 8) as u8, p as u8, 255]));
                }
            }
        };
        let kinds = ["horse", "unicorn", "cow", "pig", "goat", "sheep"];
        for (row, ch) in [Character::person(1, &crate::look::Look::default()), Character::cat_3d(1)].iter().enumerate() {
            let floor = 240 + row as i32 * 250;
            let (bw, bh) = ch.body_px();
            let (cw, chh) = ch.window_size();
            for (i, id) in kinds.iter().enumerate() {
                let x = 110 + i as i32 * 210;
                let s = Sprite::new(&KINDS[birds::kind_index(id).unwrap()], 0, false, false);
                let ps = 3 + ((bh * 0.8 / s.h as f32).ceil() as i32 - 3).clamp(0, 4);
                let mut c = Cells::new(s.w + 6, s.h + 7);
                let (cx, feet) = (c.w as f32 / 2.0, (c.h - 2) as f32);
            s.draw(&mut c, cx, feet, 1.0, Pose::Step, s.h, false, (0, 0.0));
                let big: Vec<u32> = (0..c.w * ps * c.h * ps).map(|k| c.get(k % (c.w * ps) / ps, k / (c.w * ps) / ps)).collect();
                blit(&big, (c.w * ps) as usize, x - c.w * ps / 2, floor - (c.h - 1) * ps);
                let mut buf = vec![0; cw * chh];
                ch.compose(&mut buf, cw, chh, if i % 2 == 0 { Key::Dangle0 } else { Key::Dangle1 }, 2, &[], 0);
                let seat = floor as f32 - s.back() as f32 * ps as f32 + bh * 0.2;
                blit(&buf, cw, x - (s.w * ps) / 10 - cw as i32 / 2, seat as i32 - chh as i32);
            }
            let x = 1380;
            let mut buf = vec![0; cw * chh];
            ch.compose(&mut buf, cw, chh, Key::Stand, 2, &[], 0);
            blit(&buf, cw, x - cw as i32 / 2, floor - chh as i32);
            let s = Sprite::new(&KINDS[0], 0, false, false);
            let mut c = Cells::new(s.w + 6, s.h + 7);
            let (cx, feet) = (c.w as f32 / 2.0, (c.h - 2) as f32);
            s.draw(&mut c, cx, feet, 1.0, Pose::Stand, s.h, false, (0, 0.0));
            let big: Vec<u32> = (0..c.w * 3 * c.h * 3).map(|k| c.get(k % (c.w * 3) / 3, k / (c.w * 3) / 3)).collect();
            let hands = if row == 0 { (x as f32 + bw * 0.3, floor as f32 - bh * 0.4) } else { (x as f32 + bw * 0.3, floor as f32 - bh * 0.45) };
            blit(&big, (c.w * 3) as usize, hands.0 as i32 - c.w * 3 / 2, (hands.1 + s.h as f32 * 1.5) as i32 - (c.h - 1) * 3);
        }
        img.save(format!("{dir}/ride.png")).unwrap();
    }

    #[test]
    fn the_lamp_can_be_switched_by_day_and_is_remembered() {
        for id in ["cow", "hen"] {
            let mut f = farm(&[id, id]);
            f.herd = id == "cow";
            f.on = true;
            let lamp = f.shift() + LAMP;
            run(&mut f, 5.0);
            assert!(!f.night);
            assert!(f.panel(f.level0(), 0).items.iter().any(|i| i.id == lamp), "the switch is there by day too");
            f.command(lamp, &mut 0);
            run(&mut f, 120.0);
            assert!(f.night && f.birds.iter().all(|b| b.doing == Doing::Sleep), "{id}: dark, all to bed");
            let mut g = Farm::parse(f.herd, &f.to_text());
            run(&mut g, 1.0);
            assert!(g.night, "still off after a restart");
            f.command(lamp, &mut 0);
            run(&mut f, 5.0);
            assert!(!f.night && f.birds.iter().all(|b| b.doing != Doing::Sleep));
        }
    }

    /// Exports the yard by day, at a dance and at night: `MPETS_PREVIEW=dir cargo test farm_preview -- --ignored`
    #[test]
    #[ignore]
    fn farm_preview() {
        let dir = std::env::var("MPETS_PREVIEW").unwrap_or_else(|_| ".".into());
        let herd = std::env::var("MPETS_HERD").is_ok();
        let ids: &[&str] = if herd { &["pig", "cow", "goat", "sheep", "horse", "unicorn"] } else { &["hen", "hen", "rooster", "duck", "duck", "goose", "quail"] };
        let mut f = farm(ids);
        f.door_open = std::env::var("MPETS_GATE").is_ok();
        f.add_bird(birds::kind_index(ids[1]).unwrap(), 0.2);
        f.add_bird(birds::kind_index(ids[0]).unwrap(), 0.2);
        for (i, id) in ids.iter().take(4).enumerate() {
            f.eggs.push(Egg { kind: birds::kind_index(id).unwrap(), x: 50.0 + i as f32 * 12.0, y: 44.0, age: 0.0, fertile: false });
        }
        f.birds[0].love = 1e6;
        f.poop.extend([(50.0, 45.0), (90.0, 41.0)]);
        f.feed();
        run(&mut f, 20.0);
        let mut shots = Vec::new();
        f.draw();
        shots.push(f.cells.px.clone());
        f.music = Some(Beat { groove: Groove::House, period: 0.5, phase: 0.0, energy: 0.8 });
        run(&mut f, 1.2);
        f.draw();
        shots.push(f.cells.px.clone());
        f.music = None;
        for _ in 0..600 {
            f.sim(0.5, (22, 1));
        }
        f.draw();
        shots.push(f.cells.px.clone());
        let (w, h, s) = (f.cells.w as u32, f.cells.h as u32, 4u32);
        let mut img = image::RgbaImage::new(w * s, h * s * 3);
        for (k, px) in shots.iter().enumerate() {
            for y in 0..h * s {
                for x in 0..w * s {
                    let c = px[((y / s) * w + x / s) as usize];
                    let a = c >> 24;
                    let bg = [0xE8u32, 0xEC, 0xF0];
                    let ch = |sh: u32, i: usize| (((c >> sh) & 0xFF) + bg[i] * (255 - a) / 255).min(255) as u8;
                    img.put_pixel(x, y + k as u32 * h * s, image::Rgba([ch(16, 0), ch(8, 1), ch(0, 2), 255]));
                }
            }
        }
        img.save(format!("{dir}/farm.png")).unwrap();
    }

    /// Exports every kind and variety in all its poses, then its young, for visual inspection.
    #[test]
    #[ignore]
    fn animal_sheet() {
        let dir = std::env::var("MPETS_PREVIEW").unwrap_or_else(|_| ".".into());
        use birds::Pose;
        let poses = [Pose::Stand, Pose::Step, Pose::Peck, Pose::LiftBack, Pose::LiftFront];
        let mut c = Cells::new(34 * 7, 28 * 18);
        c.px.fill(0xFF9A_C878);
        for (row, (k, v)) in KINDS.iter().filter(|k| k.herd).flat_map(|k| (0..3).map(move |v| (k, v))).enumerate() {
            let feet = row as f32 * 28.0 + 26.0;
            for (i, pose) in poses.into_iter().enumerate() {
                Sprite::new(k, v, false, false).draw(&mut c, 17.0 + 34.0 * i as f32, feet, 1.0, pose, 99, false, (0, 0.0));
            }
            for (i, pose) in [Pose::Stand, Pose::Peck].into_iter().enumerate() {
                Sprite::new(k, v, true, false).draw(&mut c, 17.0 + 34.0 * (5 + i) as f32, feet, 1.0, pose, 99, false, (0, 0.0));
            }
        }
        let (w, s) = (c.w as u32, 4u32);
        let img = image::RgbaImage::from_fn(w * s, c.h as u32 * s, |x, y| {
            let p = c.px[((y / s) * w + x / s) as usize];
            image::Rgba([(p >> 16) as u8, (p >> 8) as u8, p as u8, 255])
        });
        img.save(format!("{dir}/animals.png")).unwrap();
    }
}
