use crate::scene::{Comp, Layer, Scene, View};
use crate::world::{Surface, World, PIN};

const GRAVITY: f32 = 2400.0;

pub const BOWL_FULL: &[&str] = &[
    "...bbbbbb...",
    ".bbbbbbbbbb.",
    "KKKKKKKKKKKK",
    "KUUUUUUUUUUK",
    ".KUUUUUUUUK.",
    "..KKKKKKKK..",
];
pub const BOWL_HALF: &[&str] = &[
    "............",
    "....bbbb....",
    "KKKbbbbbbKKK",
    "KUUUUUUUUUUK",
    ".KUUUUUUUUK.",
    "..KKKKKKKK..",
];
pub const BOWL_EMPTY: &[&str] = &[
    "............",
    "............",
    "KKKKKKKKKKKK",
    "KUUUUUUUUUUK",
    ".KUUUUUUUUK.",
    "..KKKKKKKK..",
];
pub const BALL: &[&str] = &["..KKK..", ".KRRRK.", "KRHRRRK", "KRRRRRK", "KWWWWWK", ".KRRRK.", "..KKK.."];
/// Yarn ball hanging on a string whose end is the mouse cursor.
pub const TOY: &[&str] = &[
    "...K...", "...K...", "...K...", "...K...", "...K...", "...K...", "...K...", "...K...", "..KKK..",
    ".KMmMK.", "KMMMmMK", "KmMMMmK", "KMmMMMK", ".KMMmK.", "..KKK..",
];
pub const LAPTOP: &[&str] = &[
    ".KKKKKKKKK.",
    ".KSSSSSSSK.",
    ".KSLLSSSSK.",
    ".KSSSLLLSK.",
    ".KSLLLSSSK.",
    ".KKKKKKKKK.",
    "KGGGGGGGGGK",
    "KKKKKKKKKKK",
];
pub const POOP: &[&str] = &["...K...", "..KbK..", ".KbbbK.", "KbbbbbK", "KKKKKKK"];
/// Old poop: stink lines and two flies buzzing around (2 frames).
pub const POOP_STINK: [&[&str]; 2] = [
    &[
        "k.K....l...",
        ".......l..k",
        ".l.....l.K.",
        "..l...l....",
        ".l...l.....",
        ".....K.....",
        "....KbK....",
        "...KbbbK...",
        "..KbbbbbK..",
        "..KKKKKKK..",
    ],
    &[
        "....l...l..",
        "Kk...l.l...",
        "....l...l..",
        "...l...l.kK",
        "....l.l....",
        ".....K.....",
        "....KbK....",
        "...KbbbK...",
        "..KbbbbbK..",
        "..KKKKKKK..",
    ],
];
/// Seconds before a poop starts to stink and attract flies.
pub const POOP_STINK_AFTER: f32 = 45.0;
pub const YARN: &[&str] = &["..KKK..", ".KMmMK.", "KMMMmMK", "KmMMMmK", "KMmMMMK", ".KMMmK.", "..KKK.."];
pub const TOY_MOUSE: &[&str] = &["......K.", ".KKKKKGK", "KGGGGGGK", "KGGGGGKK", ".KK.KK.."];
pub const BONE: &[&str] = &[".KK.....KK.", "KWWK...KWWK", "KWWWKKKWWWK", ".KWWWWWWWK.", "KWWWKKKWWWK", "KWWK...KWWK", ".KK.....KK."];
pub const CARROT: &[&str] = &["........LL.", ".......LlL.", "..KKKKKKLL.", ".KOOoOOOKK..", "KOoOOoOOK...", ".KKOOKKK....", "...KK......."];
pub const CRICKET: &[&str] = &["K.....K.", ".K...K..", "..KllK..", ".KlLllK.", "KlllllKK", ".K.K.K.K"];
pub const CRUMB: &[&str] = &[".KKKK.", "KwYwwK", "KwwYwK", ".KKKK."];
/// Mouse cursor copy the pet carries or throws (the real cursor is never moved).
pub const CURSOR: &[&str] = &[
    "K..........",
    "KK.........",
    "KHK........",
    "KHHK.......",
    "KHHHK......",
    "KHHHHK.....",
    "KHHHHHK....",
    "KHHHHHHK...",
    "KHHHHHHHK..",
    "KHHHHHHHHK.",
    "KHHHHHKKKKK",
    "KHHKHHK....",
    "KHK.KHHK...",
    "KK..KHHK...",
    "K....KHHK..",
    ".....KHHK..",
    "......KK...",
];
pub const GIFTS: [&[&str]; 3] = [
    &["..R.R..", "...R...", "KKKKKKK", "KMMRMMK", "KMMRMMK", "KMMRMMK", "KKKKKKK"],
    &[".M.M.", "MMYMM", ".MMM.", "..l..", ".ll..", "..l.."],
    &["..KKK.K", ".KUUUKK", "KUHUUUK", ".KUUUKK", "..KKK.K"],
];
pub const WC_FREE: &[&str] = &[
    "KKKKKKKKKKKK",
    "KUUUUUUUUUUK",
    "KUWWWWWWWWUK",
    "KUKWKWKWKKUK",
    "KUKWKWKWKWUK",
    "KUWKWKWWKKUK",
    "KUWWWWWWWWUK",
    "KUUUUUUUUUUK",
    "KUbbbbbbbbUK",
    "KUbbbbbbbbUK",
    "KUbbbbbbbbUK",
    "KUbbbbbbLbUK",
    "KUbbbbbbbbUK",
    "KUbbbbbbbbUK",
    "KUbbbbbbbbUK",
    "KUbbbbbbbbUK",
    "KKKKKKKKKKKK",
];
pub const WC_BUSY: &[&str] = &[
    "KKKKKKKKKKKK",
    "KUUUUUUUUUUK",
    "KUWWWWWWWWUK",
    "KUKWKWKWKKUK",
    "KUKWKWKWKWUK",
    "KUWKWKWWKKUK",
    "KUWWWWWWWWUK",
    "KUUUUUUUUUUK",
    "KUbbbbbbbbUK",
    "KUbbbbbbbbUK",
    "KUbbbbbbbbUK",
    "KUbbbbbbRbUK",
    "KUbbbbbbbbUK",
    "KUbbbbbbbbUK",
    "KUbbbbbbbbUK",
    "KUbbbbbbbbUK",
    "KKKKKKKKKKKK",
];

pub struct Bowl {
    pub x: f32,
    pub y: f32,
    pub vy: f32,
    pub ground_y: f32,
    pub food: f32,
    pub fade: Option<f32>,
    /// Pet is carrying the bowl (begging for food).
    pub held: bool,
    /// The user is dragging the bowl.
    pub dragged: bool,
}

impl Bowl {
    pub fn new(x: f32, ground_y: f32) -> Self {
        Bowl { x, y: ground_y - 160.0, vy: 0.0, ground_y, food: 1.0, fade: None, held: false, dragged: false }
    }
    /// Bowl dropped from `from_y` (the cursor) onto the surface at `ground_y`.
    pub fn drop_from(x: f32, from_y: f32, ground_y: f32) -> Self {
        Bowl { x, y: from_y.min(ground_y), vy: 0.0, ground_y, food: 1.0, fade: None, held: false, dragged: false }
    }
    pub fn empty_held(x: f32, y: f32) -> Self {
        Bowl { x, y, vy: 0.0, ground_y: y, food: 0.0, fade: None, held: true, dragged: false }
    }
    pub fn falling(&self) -> bool {
        !self.held && !self.dragged && self.y < self.ground_y
    }
}

pub const BIN_CLOSED: &[&str] = &[
    "............",
    "............",
    ".....KK.....",
    "..KKKKKKKK..",
    ".KGGGGGGGGK.",
    "KKKKKKKKKKKK",
    ".KGGKGGKGGK.",
    ".KGGKGGKGGK.",
    ".KGGKGGKGGK.",
    ".KGGKGGKGGK.",
    ".KGGKGGKGGK.",
    ".KGGKGGKGGK.",
    ".KGGKGGKGGK.",
    "..KKKKKKKK..",
];
pub const BIN_OPEN: &[&str] = &[
    ".....KK.....",
    "..KKKKKKKK..",
    ".KGGGGGGGGK.",
    "..KKKKKKKK..",
    "............",
    "KKKKKKKKKKKK",
    "KSSSSSSSSSSK",
    ".KGGKGGKGGK.",
    ".KGGKGGKGGK.",
    ".KGGKGGKGGK.",
    ".KGGKGGKGGK.",
    ".KGGKGGKGGK.",
    ".KGGKGGKGGK.",
    "..KKKKKKKK..",
];

/// How long the cursor stinks (flies buzzing around it) after cleaning up poop.
pub const STINK_TIME: f32 = 10.0;

/// Poop on screen; the user drags it into the trash bin.
pub struct Poop {
    pub x: f32,
    /// Bottom y.
    pub y: f32,
    vy: f32,
    pub held: bool,
    grounded: bool,
    /// Seconds since it was dropped.
    pub age: f32,
}

impl Poop {
    pub fn new(x: f32, y: f32) -> Self {
        Poop { x, y, vy: 0.0, held: false, grounded: true, age: 0.0 }
    }
    pub fn stinky(&self) -> bool {
        self.age > POOP_STINK_AFTER
    }
}

/// Trash bin shown at the bottom-right of the screen while there is poop to clean.
pub struct Bin {
    pub x: f32,
    pub y: f32,
    pub open: bool,
}

pub struct Wc {
    pub x: f32,
    pub y: f32,
    pub busy: bool,
    pub fade: Option<f32>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum BallKind {
    Ball,
    /// Rolls far, barely bounces.
    Yarn,
    /// Toy mouse: slides and stops quickly.
    Mouse,
    /// Dog chew bone: tumbles end over end.
    Bone,
    /// Rabbit's carrot.
    Carrot,
    /// Lizard's cricket: hops around by itself.
    Cricket,
    /// Cockroach's bread crumb.
    Crumb,
}

impl BallKind {
    /// Turns as it moves (rolls or tumbles).
    fn rolls(self) -> bool {
        matches!(self, BallKind::Ball | BallKind::Yarn | BallKind::Bone | BallKind::Carrot)
    }

    fn rows(self) -> &'static [&'static str] {
        match self {
            BallKind::Ball => BALL,
            BallKind::Yarn => YARN,
            BallKind::Mouse => TOY_MOUSE,
            BallKind::Bone => BONE,
            BallKind::Carrot => CARROT,
            BallKind::Cricket => CRICKET,
            BallKind::Crumb => CRUMB,
        }
    }

    fn friction(self) -> f32 {
        match self {
            BallKind::Ball => 1.8,
            BallKind::Yarn => 0.9,
            BallKind::Mouse => 4.0,
            BallKind::Bone | BallKind::Carrot => 2.6,
            BallKind::Cricket => 3.0,
            BallKind::Crumb => 5.0,
        }
    }
}

/// Sprite turned by `step` eighths of a turn (nearest neighbour, empty rows trimmed so it
/// still rests on the ground). Made once per sprite and step.
fn spun(rows: &'static [&'static str], step: usize) -> &'static [&'static str] {
    use std::collections::HashMap;
    use std::sync::{Mutex, OnceLock};
    static CACHE: OnceLock<Mutex<HashMap<(usize, usize), &'static [&'static str]>>> = OnceLock::new();
    let step = step % 8;
    if step == 0 {
        return rows;
    }
    let mut cache = CACHE.get_or_init(Default::default).lock().unwrap();
    *cache.entry((rows.as_ptr() as usize, step)).or_insert_with(|| {
        let (w, h) = crate::character::rows_size(rows);
        let n = ((w * w + h * h) as f32).sqrt().ceil() as usize | 1;
        let (a, c) = (n as f32 / 2.0, (w as f32 / 2.0, h as f32 / 2.0));
        let (s, co) = (step as f32 * std::f32::consts::TAU / 8.0).sin_cos();
        let mut out: Vec<String> = (0..n)
            .map(|y| {
                (0..n)
                    .map(|x| {
                        let (dx, dy) = (x as f32 + 0.5 - a, y as f32 + 0.5 - a);
                        let (sx, sy) = (dx * co + dy * s + c.0, -dx * s + dy * co + c.1);
                        if sx < 0.0 || sy < 0.0 {
                            return '.';
                        }
                        rows.get(sy as usize).and_then(|r| r.as_bytes().get(sx as usize)).map(|&b| b as char).unwrap_or('.')
                    })
                    .collect()
            })
            .collect();
        while out.last().is_some_and(|r| r.bytes().all(|b| b == b'.')) {
            out.pop();
        }
        let mut trim = 0;
        while out.first().is_some_and(|r| r.bytes().all(|b| b == b'.')) {
            out.remove(0);
            trim += 1;
        }
        let leaked: Vec<&'static str> = out.into_iter().map(|r| &*Box::leak(r.into_boxed_str())).collect();
        let turned: &'static [&'static str] = Box::leak(leaked.into_boxed_slice());
        crate::mods::items::turned(turned, crate::mods::items::Turn { from: rows, step, size: n, trim });
        turned
    })
}

/// The things drawn here a mod may repaint, by file name (without `.png`), with the scenes' furniture.
pub fn named_art() -> Vec<(String, &'static [&'static str])> {
    let mut out: Vec<(String, &'static [&'static str])> = [
        ("bowl_full", BOWL_FULL),
        ("bowl_half", BOWL_HALF),
        ("bowl_empty", BOWL_EMPTY),
        ("ball", BALL),
        ("yarn", YARN),
        ("yarn_string", TOY),
        ("toy_mouse", TOY_MOUSE),
        ("bone", BONE),
        ("carrot", CARROT),
        ("cricket", CRICKET),
        ("crumb", CRUMB),
        ("laptop", LAPTOP),
        ("poop", POOP),
        ("poop_stink_0", POOP_STINK[0]),
        ("poop_stink_1", POOP_STINK[1]),
        ("cursor", CURSOR),
        ("gift_0", GIFTS[0]),
        ("gift_1", GIFTS[1]),
        ("gift_2", GIFTS[2]),
        ("wc_free", WC_FREE),
        ("wc_busy", WC_BUSY),
        ("bin_closed", BIN_CLOSED),
        ("bin_open", BIN_OPEN),
        ("broom", BROOM),
        ("laser_pen", LASER_PEN_UP),
        ("laser_dot", LASER_DOT),
        ("puddle_new", PUDDLE_NEW),
        ("puddle", PUDDLE),
        ("puddle_dry", PUDDLE_DRY),
        ("hole", HOLE),
        ("hole_fade", HOLE_FADE),
    ]
    .into_iter()
    .map(|(n, r)| (n.to_string(), r))
    .collect();
    out.extend(crate::scene::named_art());
    out
}

pub struct Ball {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub ground: Option<Surface>,
    pub kind: BallKind,
    /// Turn angle (radians) from rolling.
    pub spin: f32,
    /// Picked up: by the user's cursor or in a dog's mouth (no physics then).
    pub held: bool,
}

impl Ball {
    pub fn new(x: f32, y: f32, vx: f32, vy: f32, kind: BallKind) -> Self {
        Ball { x, y, vx, vy, ground: None, kind, spin: 0.0, held: false }
    }

    pub fn grounded(&self) -> bool {
        self.ground.is_some()
    }
}

pub struct Toy {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CursorState {
    /// In the pet's mouth.
    Held,
    Flying,
    /// Lying where it landed, about to vanish.
    Resting,
}

/// A copy of the mouse cursor the pet plays with. Position = the arrow tip.
pub struct FakeCursor {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub state: CursorState,
    t: f32,
}

impl FakeCursor {
    pub fn held(x: f32, y: f32) -> Self {
        FakeCursor { x, y, vx: 0.0, vy: 0.0, state: CursorState::Held, t: 0.0 }
    }
    pub fn throw(&mut self, vx: f32, vy: f32) {
        self.state = CursorState::Flying;
        self.vx = vx;
        self.vy = vy;
    }
}

/// Dirt the pet leaves on the screen.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum MarkKind {
    /// A dug hole.
    Hole,
    /// A muddy paw print, toes pointing the way the pet walked (0 = up, then clockwise in 45° steps).
    Print(u8),
    /// A little puddle of pee; it dries up after a while.
    Puddle,
}

pub struct Mark {
    pub x: f32,
    pub y: f32,
    pub kind: MarkKind,
    pub age: f32,
}

/// Seconds a paw print lasts (it fades over the last 10).
pub const PRINT_LIFE: f32 = 30.0;
const HOLE_LIFE: f32 = 120.0;
const PUDDLE_LIFE: f32 = 90.0;
const PUDDLE_NEW: &[&str] = &["..nnnn..", ".nnnnnn.", "..nnnn.."];
const PUDDLE: &[&str] = &["....nnnnnn....", "..nnnnnnHnnn..", "nnnnynnnnnnnnn", ".nnnnnnnnynnn.", "....nnnnnn...."];
const PUDDLE_DRY: &[&str] = &["....n.n.n.....", "..n.n.n.n.n...", "n.n.y.n.n.n.n.", ".n.n.n.n.y.n..", "....n.n.n....."];
pub const MARK_SLOT: u32 = 3000;
pub const SLOT_BROOM: u32 = 8;

const HOLE: &[&str] = &["...bbbbbbbb...", ".bbdSSSSSSdbb.", "bdSSjjjjjjSSdb", ".bbdSSSSSSdbb.", "...bbbbbbbb..."];
const HOLE_FADE: &[&str] = &["...b.b.b.b....", ".b.d.S.S.S.b..", "b.S.j.j.j.S.d.", ".b.d.S.S.S.b..", "...b.b.b.b...."];
const PRINT: &[&str] = &["d.d", "...", "ddd", ".d."];
const PRINT_MID: &[&str] = &["d..", "...", ".dd", ".d."];
const PRINT_LOW: &[&str] = &["...", "...", ".d.", "..."];
/// Paw prints are drawn at this fraction of the props' dot size.
const PRINT_SCALE: f32 = 0.6;
pub const BROOM: &[&str] = &["..b..", "..b..", "..b..", "..b..", "..b..", "..b..", ".KKK.", "KyyyK", "yyyyy", "yyyyy", "y.y.y"];

/// Lean of a stick-like item in degrees: 0 upright, positive leans the top to the right,
/// ±90 lies flat. Drawn in 45° steps.
#[derive(Clone, Copy, Default, Debug)]
pub struct Tilt {
    pub angle: f32,
    rate: f32,
    target: f32,
}

impl Tilt {
    pub fn leaning(angle: f32) -> Self {
        Tilt { angle, rate: 0.0, target: angle }
    }

    /// Held in a hand or mouth: swings quickly to `to`.
    fn hold(&mut self, to: f32, dt: f32) {
        self.angle += (to - self.angle) * (dt * 14.0).min(1.0);
        self.rate = 0.0;
        self.target = to;
    }

    /// Landed: tips over and lies flat, or leans at 45° on something next to it (`lean` -1/1).
    fn fall(&mut self, lean: f32, fallback: f32) {
        self.target = if lean != 0.0 {
            45.0 * lean
        } else {
            let side = if self.angle.abs() > 2.0 { self.angle.signum() } else { fallback };
            90.0 * side
        };
    }

    /// Toppling: speeds up like a falling stick, then bounces once and settles.
    fn update(&mut self, dt: f32) {
        let d = self.target - self.angle;
        if d.abs() < 0.5 && self.rate.abs() < 30.0 {
            self.angle = self.target;
            self.rate = 0.0;
            return;
        }
        self.rate += d.signum() * 900.0 * dt;
        self.angle += self.rate * dt;
        if (self.target - self.angle).signum() != d.signum() {
            self.angle = self.target;
            self.rate = -self.rate * 0.25;
        }
    }

    fn moving(&self) -> bool {
        self.rate != 0.0 || self.angle != self.target
    }

    fn step(&self) -> usize {
        (self.angle / 45.0).round().rem_euclid(8.0) as usize
    }
}

/// The broom: sweeps dirt and pet mischief away.
pub struct Broom {
    pub pos: (f32, f32),
    pub vy: f32,
    pub resting: bool,
    pub held: bool,
    pub tilt: Tilt,
    /// Brought out by itself because of dirt; it goes away once everything is clean.
    pub auto: bool,
}

/// Who has the laser pointer.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Holder {
    /// Lying where it fell.
    Nobody,
    /// In the user's hand: the red dot is at the cursor.
    User,
    /// In a pet's mouth: 0 the main pet, 1 the second pet.
    Pet(u8),
}

/// The cat's laser pointer: a pen and, while someone holds it, its red dot.
pub struct Laser {
    pub pen: (f32, f32),
    pub vy: f32,
    pub resting: bool,
    pub dot: Option<(f32, f32)>,
    pub holder: Holder,
    pub tilt: Tilt,
}

pub const LASER_PEN: &[&str] = &["KKKKKKKKK.", "KGGGGGGBKR", "KKKKKKKKK."];
/// The pen standing up, emitter on top.
const LASER_PEN_UP: &[&str] = &[".R.", "KKK", "KBK", "KGK", "KGK", "KGK", "KGK", "KGK", "KGK", "KKK"];
const LASER_DOT: &[&str] = &[".RR.", "RHHR", "RHHR", ".RR."];
pub const SLOT_PEN: u32 = 6;
pub const SLOT_DOT: u32 = 7;

/// A present the pet brings to the user; clicking it collects it.
pub struct Gift {
    pub x: f32,
    pub y: f32,
    pub kind: usize,
    pub held: bool,
    pub life: f32,
    pub vy: f32,
}

/// View slots from this number on are poops (clickable windows).
pub const POOP_SLOT: u32 = 1000;
pub const SLOT_CURSOR: u32 = 30;
pub const SLOT_GIFT: u32 = 31;

/// Where something falling from `prev` to `y` at `x` lands: the roam floor first, else a real edge.
fn land(floor: Option<(f32, f32, f32)>, world: &World, x: f32, prev: f32, y: f32) -> Option<Surface> {
    if let Some((fy, l, r)) = floor {
        if prev <= fy && y >= fy && x >= l && x <= r {
            return Some(Surface { hwnd: 0, left: l as i32, right: r as i32, y: fy.round() as i32 });
        }
    }
    world.find_landing(x, prev, y)
}

/// Half the width of the ledge under a ball in mid-air, px.
const BALL_PIN: f32 = 130.0;

/// The unseen ledge under a thing at (`x`, `y`).
pub fn pin(x: f32, y: f32, half: f32) -> Surface {
    Surface { hwnd: PIN, left: (x - half) as i32, right: (x + half) as i32, y: y.round() as i32 }
}

/// `y`, or the floor of the screen at `x` when that is higher up.
fn above_floor(world: &World, x: f32, y: f32) -> f32 {
    world.floor_at(x).map_or(y, |f| y.min(f.y as f32))
}

/// Data and physics only; the app draws each prop on its own small click-through window.
pub struct Props {
    pub bowl: Option<Bowl>,
    pub ball: Option<Ball>,
    pub toy: Option<Toy>,
    pub wc: Option<Wc>,
    pub cursor: Option<FakeCursor>,
    pub gift: Option<Gift>,
    /// Furniture of the current activity (desk, bed, tub...).
    pub scene: Option<Scene>,
    /// Screen px per dot for the cursor copy (matches the real cursor size).
    pub cursor_ps: f32,
    pub poops: Vec<Poop>,
    pub bin: Option<Bin>,
    /// Seconds left of "smelly cursor" (flies around it).
    pub stink: f32,
    /// Screen px per pixel-art dot.
    pub s: f32,
    clock: f32,
    /// Free-roam: an imaginary floor (y, left, right) at the pet's height that things land on.
    pub floor: Option<(f32, f32, f32)>,
    pub laser: Option<Laser>,
    pub marks: Vec<Mark>,
    pub broom: Option<Broom>,
    /// The user put the broom away while there was still dirt: don't bring it back until clean.
    broom_away: bool,
}

impl Props {
    pub fn new() -> Self {
        Props {
            bowl: None,
            ball: None,
            toy: None,
            wc: None,
            cursor: None,
            gift: None,
            scene: None,
            cursor_ps: 1.0,
            poops: Vec::new(),
            bin: None,
            stink: 0.0,
            s: 3.0,
            clock: 0.0,
            floor: None,
            laser: None,
            marks: Vec::new(),
            broom: None,
            broom_away: false,
        }
    }

    pub fn bowl_half(&self) -> f32 {
        6.0 * self.s
    }
    pub fn wc_half(&self) -> f32 {
        6.0 * self.s
    }
    pub fn ball_r(&self) -> f32 {
        3.5 * self.s
    }
    /// Screen rect of the bin opening area, enlarged so dropping is forgiving.
    pub fn bin_hit(&self, x: f32, y: f32) -> bool {
        let Some(b) = &self.bin else { return false };
        let (hw, h) = (6.0 * self.s + 24.0, 14.0 * self.s + 30.0);
        x > b.x - hw && x < b.x + hw && y > b.y - h && y < b.y + 10.0
    }

    fn toy_len(&self) -> f32 {
        TOY.len() as f32 * self.s
    }

    /// Drops the yarn ball right at the cursor.
    pub fn spawn_toy(&mut self, cursor: (f32, f32)) {
        let y = cursor.1 + self.toy_len();
        self.toy = Some(Toy { x: cursor.0, y, vx: 0.0, vy: 0.0 });
    }

    pub fn update(&mut self, dt: f32, world: &World, cursor: (f32, f32)) {
        self.clock += dt;
        let self_floor = self.floor;
        if self.scene.as_mut().is_some_and(|sc| !sc.update(dt)) {
            self.scene = None;
        }
        if let Some(b) = &mut self.bowl {
            if b.falling() {
                b.vy += GRAVITY * dt;
                b.y = (b.y + b.vy * dt).min(b.ground_y);
            }
            if let Some(f) = &mut b.fade {
                *f -= dt;
                if *f <= 0.0 {
                    self.bowl = None;
                }
            }
        }

        if let Some(w) = &mut self.wc {
            if let Some(f) = &mut w.fade {
                *f -= dt;
                if *f <= 0.0 {
                    self.wc = None;
                }
            }
        }

        self.stink = (self.stink - dt).max(0.0);
        let v = world.virt;
        for p in &mut self.poops {
            p.age += dt;
            if p.held || p.grounded {
                continue;
            }
            p.vy = (p.vy + GRAVITY * dt).min(2600.0);
            let prev = p.y;
            p.y += p.vy * dt;
            if let Some(s) = land(self_floor, world, p.x, prev, p.y) {
                p.y = s.y as f32;
                p.vy = 0.0;
                p.grounded = true;
            } else if p.y > v.bottom as f32 {
                p.y = v.bottom as f32;
                p.grounded = true;
            }
        }

        for m in &mut self.marks {
            m.age += dt;
        }
        self.marks.retain(|m| {
            m.age
                < match m.kind {
                    MarkKind::Hole => HOLE_LIFE,
                    MarkKind::Puddle => PUDDLE_LIFE,
                    MarkKind::Print(_) => PRINT_LIFE,
                }
        });
        // Holes or prints on screen: the broom waits in the bottom-right corner of the main monitor.
        if self.marks.is_empty() {
            self.broom_away = false;
            if self.broom.as_ref().is_some_and(|b| b.auto && !b.held) {
                self.broom = None;
            }
        } else if self.broom.is_none() && !self.broom_away {
            let work = world.monitor_at(0, 0).or_else(|| world.monitors.first().copied()).map_or(world.virt, |m| m.work);
            // Propped against the screen edge.
            self.broom = Some(Broom { pos: (work.right as f32 - 6.0 * self.s, work.bottom as f32), vy: 0.0, resting: true, held: false, tilt: Tilt::leaning(45.0), auto: true });
        }
        let mut broom_landed = None;
        if let Some(b) = &mut self.broom {
            if b.held {
                b.tilt.hold(0.0, dt);
            } else if !b.resting {
                b.vy = (b.vy + GRAVITY * dt).min(2600.0);
                let prev = b.pos.1;
                b.pos.1 += b.vy * dt;
                if let Some(s) = land(self_floor, world, b.pos.0, prev, b.pos.1) {
                    b.pos.1 = s.y as f32;
                    b.resting = true;
                } else if b.pos.1 > world.virt.bottom as f32 {
                    b.pos.1 = world.virt.bottom as f32;
                    b.resting = true;
                }
                if b.resting {
                    broom_landed = Some(b.pos);
                }
            }
            b.tilt.update(dt);
        }
        // The laser pen falls when nobody holds it.
        let mut pen_landed = None;
        if let Some(l) = &mut self.laser {
            match l.holder {
                Holder::User => l.tilt.hold(0.0, dt),
                // In a pet's mouth it lies along the beam.
                Holder::Pet(_) => {
                    let side = l.dot.map_or(1.0, |d| if d.0 < l.pen.0 { -1.0 } else { 1.0 });
                    l.tilt.hold(90.0 * side, dt);
                }
                Holder::Nobody if !l.resting => {
                    l.dot = None;
                    l.vy = (l.vy + GRAVITY * dt).min(2600.0);
                    let prev = l.pen.1;
                    l.pen.1 += l.vy * dt;
                    if let Some(s) = land(self_floor, world, l.pen.0, prev, l.pen.1) {
                        l.pen.1 = s.y as f32;
                        l.resting = true;
                    } else if l.pen.1 > world.virt.bottom as f32 {
                        l.pen.1 = world.virt.bottom as f32;
                        l.resting = true;
                    }
                    if l.resting {
                        pen_landed = Some(l.pen);
                    }
                }
                Holder::Nobody => {}
            }
            l.tilt.update(dt);
        }
        if let Some(at) = broom_landed {
            let lean = self.lean_side(at, BROOM.len() as f32 * self.s, world, SLOT_BROOM);
            if let Some(b) = &mut self.broom {
                b.tilt.fall(lean, if (at.0 * 0.37).sin() < 0.0 { -1.0 } else { 1.0 });
            }
        }
        if let Some(at) = pen_landed {
            let lean = self.lean_side(at, LASER_PEN_UP.len() as f32 * self.s, world, SLOT_PEN);
            if let Some(l) = &mut self.laser {
                l.tilt.fall(lean, if (at.0 * 0.37).sin() < 0.0 { -1.0 } else { 1.0 });
            }
        }
        let r = self.ball_r();
        if let Some(b) = self.ball.as_mut().filter(|b| !b.held) {
            let v = world.virt;
            if let Some(g) = b.ground {
                b.vx *= (1.0 - b.kind.friction() * dt).max(0.0);
                if b.vx.abs() < 4.0 {
                    b.vx = 0.0;
                }
                b.x += b.vx * dt;
                if b.kind.rolls() {
                    b.spin += b.vx * dt / r;
                }
                // The cricket hops off now and then.
                if b.kind == BallKind::Cricket && g.hwnd != PIN && b.vx == 0.0 && (self.clock * 0.7).fract() < dt * 0.7 {
                    let dir = if (self.clock * 3.1).sin() > 0.0 { 1.0 } else { -1.0 };
                    b.vx = dir * 160.0;
                    b.vy = -300.0;
                    b.ground = None;
                }
                if b.x < g.left as f32 || b.x > g.right as f32 {
                    b.ground = None; // rolled off the edge
                }
            } else {
                b.vy = (b.vy + GRAVITY * dt).min(2600.0);
                let prev = b.y;
                b.x += b.vx * dt;
                b.y += b.vy * dt;
                if b.kind.rolls() {
                    b.spin += b.vx * dt / r * 0.6;
                }
                if b.y - 2.0 * r < v.top as f32 {
                    b.y = v.top as f32 + 2.0 * r;
                    b.vy = b.vy.abs() * 0.5;
                }
                if b.vy >= 0.0 {
                    if let Some(s) = land(self_floor, world, b.x, prev, b.y) {
                        b.y = s.y as f32;
                        let bouncy = if b.kind == BallKind::Ball { 220.0 } else { 600.0 };
                        if b.vy > bouncy {
                            b.vy = -b.vy * 0.5;
                            b.vx *= 0.85;
                        } else {
                            b.vy = 0.0;
                            b.ground = Some(s);
                        }
                    }
                }
                // Fell through a gap: it comes to rest on the floor (the taskbar top) of its monitor
                // instead of vanishing, where the pet can still reach it.
                let floor = world.floor_at(b.x).unwrap_or(Surface { hwnd: 0, left: v.left, right: v.right, y: v.bottom });
                if b.y > floor.y as f32 + 40.0 {
                    b.y = floor.y as f32;
                    b.vy = 0.0;
                    b.ground = Some(floor);
                }
            }
            if b.x - r < v.left as f32 {
                b.x = v.left as f32 + r;
                b.vx = b.vx.abs() * 0.7;
            } else if b.x + r > v.right as f32 {
                b.x = v.right as f32 - r;
                b.vx = -b.vx.abs() * 0.7;
            }
        }

        let mut gone = false;
        if let Some(c) = &mut self.cursor {
            match c.state {
                CursorState::Held => {}
                CursorState::Flying => {
                    c.vy = (c.vy + GRAVITY * dt).min(2600.0);
                    let prev = c.y;
                    c.x = (c.x + c.vx * dt).clamp(v.left as f32, v.right as f32 - 4.0);
                    c.y += c.vy * dt;
                    let tall = CURSOR.len() as f32 * self.cursor_ps;
                    if c.vy >= 0.0 {
                        if let Some(s) = land(self_floor, world, c.x, prev + tall, c.y + tall) {
                            c.y = s.y as f32 - tall;
                            c.state = CursorState::Resting;
                            c.t = 2.5;
                        }
                    }
                    if c.y > v.bottom as f32 + 200.0 {
                        gone = true;
                    }
                }
                CursorState::Resting => {
                    c.t -= dt;
                    gone = c.t <= 0.0;
                }
            }
        }
        if gone {
            self.cursor = None;
        }
        if let Some(g) = &mut self.gift {
            g.life -= dt;
            if !g.held && g.vy != 0.0 {
                g.vy = (g.vy + GRAVITY * dt).min(2600.0);
                let prev = g.y;
                g.y += g.vy * dt;
                if let Some(s) = land(self_floor, world, g.x, prev, g.y) {
                    g.y = s.y as f32;
                    g.vy = 0.0;
                } else if g.y > v.bottom as f32 {
                    g.life = 0.0;
                }
            }
            if g.life <= 0.0 {
                self.gift = None;
            }
        }

        // Yarn ball swings after the cursor like it hangs on a spring.
        let len = self.toy_len();
        if let Some(t) = &mut self.toy {
            let (tx, ty) = (cursor.0, cursor.1 + len);
            let (k, c) = (140.0, 11.0);
            t.vx += (k * (tx - t.x) - c * t.vx) * dt;
            t.vy += (k * (ty - t.y) - c * t.vy) * dt;
            t.x += t.vx * dt;
            t.y += t.vy * dt;
        }
    }

    /// Picks up / puts down a poop (user drag). It stays where it was put.
    pub fn hold_poop(&mut self, i: usize, held: bool) {
        if let Some(p) = self.poops.get_mut(i) {
            p.held = held;
            p.grounded = !held;
            p.vy = 0.0;
        }
    }

    /// Rechecks where things rest after the window list changes.
    pub fn revalidate(&mut self, world: &World) {
        let self_floor = self.floor;
        // Everything else stays where it is, even when the window it was on moves away.
        if let Some(b) = &mut self.ball {
            if let Some(g) = b.ground.filter(|g| g.hwnd != PIN && self_floor.is_none()) {
                b.ground = world.surface_at(b.x, g.y, g.hwnd).or((b.vx == 0.0).then(|| pin(b.x, b.y, BALL_PIN)));
            }
        }
    }

    /// The user let go of the bowl: it stays right there.
    pub fn settle_bowl(&mut self, world: &World) {
        if let Some(b) = &mut self.bowl {
            b.y = above_floor(world, b.x, b.y);
            b.ground_y = b.y;
            b.vy = 0.0;
        }
    }

    /// The user let go of the furniture: it stays right there.
    pub fn settle_scene(&mut self, world: &World) {
        if let Some(sc) = &mut self.scene {
            sc.place_at(sc.x, above_floor(world, sc.x, sc.y), 0);
        }
    }

    /// The user let go of the broom: it tips over and lies where it is.
    pub fn settle_broom(&mut self, world: &World) {
        let Some(at) = self.broom.as_ref().map(|b| b.pos) else { return };
        let lean = self.lean_side(at, BROOM.len() as f32 * self.s, world, SLOT_BROOM);
        if let Some(b) = &mut self.broom {
            (b.held, b.resting) = (false, true);
            b.tilt.fall(lean, 1.0);
        }
    }

    /// The user let go of the laser pen: it tips over and lies where it is.
    pub fn settle_pen(&mut self, world: &World) {
        let Some(at) = self.laser.as_ref().map(|l| l.pen) else { return };
        let lean = self.lean_side(at, LASER_PEN_UP.len() as f32 * self.s, world, SLOT_PEN);
        if let Some(l) = &mut self.laser {
            (l.holder, l.dot, l.resting, l.vy) = (Holder::Nobody, None, true, 0.0);
            l.tilt.fall(lean, 1.0);
        }
    }

    /// Ledges under the things in mid-air, wide enough for a pet `half_w` to either side to use them.
    pub fn pins(&self, world: &World, half_w: f32) -> Vec<Surface> {
        let mut v = Vec::new();
        let mut add = |x: f32, y: f32, half: f32| {
            if !world.solid_at(x, y) {
                v.push(pin(x, y, half + 2.0 * half_w));
            }
        };
        if let Some(b) = self.bowl.as_ref().filter(|b| !b.held && !b.dragged && !b.falling()) {
            add(b.x, b.ground_y, self.bowl_half());
        }
        if let Some(sc) = self.scene.as_ref().filter(|sc| sc.hwnd() == 0) {
            let (l, r) = Scene::extent(sc.kind);
            add(sc.x, sc.y, l.max(r) * self.s);
        }
        v.extend(self.ball.as_ref().and_then(|b| b.ground).filter(|g| g.hwnd == PIN));
        v
    }

    /// The dangling yarn was let go: it becomes a yarn ball lying right there.
    pub fn drop_toy(&mut self) {
        if let Some(t) = self.toy.take() {
            self.ball = Some(Ball::new(t.x, t.y, 0.0, 0.0, BallKind::Yarn));
            self.rest_ball();
        }
    }

    /// Leaves the ball lying where it is, in mid-air too.
    pub fn rest_ball(&mut self) {
        if let Some(b) = &mut self.ball {
            (b.held, b.vx, b.vy) = (false, 0.0, 0.0);
            b.ground = Some(pin(b.x, b.y, BALL_PIN));
        }
    }

    /// Leaves a hole or paw print at (x, y) (feet level).
    pub fn mark(&mut self, x: f32, y: f32, kind: MarkKind) {
        if self.marks.len() >= 64 {
            self.marks.remove(0);
        }
        self.marks.push(Mark { x, y, kind, age: 0.0 });
    }

    /// Sweeps the dirt within `r` of (x, y); returns how much was swept.
    pub fn sweep(&mut self, x: f32, y: f32, r: f32) -> usize {
        let n = self.marks.len();
        self.marks.retain(|m| (m.x - x).abs() > r || (m.y - y).abs() > r * 0.8);
        n - self.marks.len()
    }

    /// Which way a stick of length `len` standing at `at` leans: -1 or 1 toward the nearest thing
    /// within reach on the same floor (another item or the screen edge), 0 when nothing is there.
    fn lean_side(&self, at: (f32, f32), len: f32, world: &World, skip: u32) -> f32 {
        let mut things: Vec<(f32, f32)> = Vec::new();
        things.extend(self.bowl.as_ref().map(|b| (b.x, b.y)));
        things.extend(self.ball.as_ref().filter(|b| !b.held).map(|b| (b.x, b.y)));
        things.extend(self.bin.as_ref().map(|b| (b.x, b.y)));
        things.extend(self.wc.as_ref().map(|w| (w.x, w.y)));
        things.extend(self.gift.as_ref().map(|g| (g.x, g.y)));
        things.extend(self.poops.iter().map(|p| (p.x, p.y)));
        if skip != SLOT_PEN {
            things.extend(self.laser.as_ref().filter(|l| l.holder == Holder::Nobody).map(|l| l.pen));
        }
        if skip != SLOT_BROOM {
            things.extend(self.broom.as_ref().filter(|b| !b.held).map(|b| b.pos));
        }
        let reach = len * 0.8;
        let near = things
            .into_iter()
            .filter(|&(x, y)| (y - at.1).abs() < 16.0 && (x - at.0).abs() < reach)
            .min_by(|a, b| (a.0 - at.0).abs().total_cmp(&(b.0 - at.0).abs()));
        if let Some((x, _)) = near {
            return if x < at.0 { -1.0 } else { 1.0 };
        }
        let edge = world.monitor_at(at.0 as i32, at.1 as i32 - 1).map_or(world.virt, |m| m.work);
        if at.0 - (edge.left as f32) < reach * 0.6 {
            -1.0
        } else if (edge.right as f32) - at.0 < reach * 0.6 {
            1.0
        } else {
            0.0
        }
    }

    /// The user puts the broom away (menu or bin).
    pub fn put_broom_away(&mut self) {
        self.broom = None;
        self.broom_away = !self.marks.is_empty();
    }

    /// Puts the laser pointer down at `at`.
    pub fn spawn_laser(&mut self, at: (f32, f32), world: &World) {
        self.laser = Some(Laser { pen: at, vy: 0.0, resting: false, dot: None, holder: Holder::Nobody, tilt: Tilt::default() });
        self.settle_pen(world);
    }

    pub fn interval(&self) -> f32 {
        if self.laser.as_ref().is_some_and(|l| l.dot.is_some() || !l.resting || l.tilt.moving()) || self.broom.as_ref().is_some_and(|b| b.tilt.moving()) {
            return 1.0 / 60.0;
        }
        let moving_ball = self.ball.as_ref().is_some_and(|b| !b.grounded() || b.vx != 0.0);
        let falling_bowl = self.bowl.as_ref().is_some_and(|b| b.falling());
        let falling_poop = self.poops.iter().any(|p| !p.grounded || p.held);
        let flying_cursor = self.cursor.as_ref().is_some_and(|c| c.state != CursorState::Resting);
        // Anything dropped falls at full frame rate, whatever pace the pet keeps.
        let falling_broom = self.broom.as_ref().is_some_and(|b| !b.held && !b.resting);
        let falling_gift = self.gift.as_ref().is_some_and(|g| !g.held && g.vy != 0.0);
        let scene = self.scene.as_ref().map(|s| s.interval()).unwrap_or(1.0);
        if self.toy.is_some() || moving_ball || falling_bowl || falling_poop || flying_cursor || falling_broom || falling_gift {
            1.0 / 60.0
        } else if self.stink > 0.0 {
            1.0 / 30.0
        } else if self.poops.iter().any(|p| p.stinky()) {
            (1.0f32 / 6.0).min(scene)
        } else {
            scene
        }
    }

    /// Props to draw, each in a fixed "slot" (slot = one window).
    pub fn views(&self) -> Vec<(u32, View)> {
        let mut v = Vec::new();
        if let Some(b) = &self.bowl {
            let (rows, key) = if b.food > 0.5 {
                (BOWL_FULL, 0)
            } else if b.food > 0.0 {
                (BOWL_HALF, 1)
            } else {
                (BOWL_EMPTY, 2)
            };
            // The bowl can be picked up and moved (or binned) with the mouse.
            v.push((0, View::single(rows, key, b.x, b.y).clickable()));
        }
        if let Some(b) = &self.ball {
            let step = if b.kind.rolls() { (b.spin / (std::f32::consts::TAU / 8.0)).round().rem_euclid(8.0) as usize } else { 0 };
            // The ball can be picked up with the mouse and thrown.
            v.push((1, View::single(spun(b.kind.rows(), step), step as u32, b.x, b.y).clickable()));
        }
        if let Some(t) = &self.toy {
            // Click to let go of the dangling yarn.
            v.push((2, View::single(TOY, 0, t.x, t.y).clickable()));
        }
        for (i, m) in self.marks.iter().enumerate() {
            let view = match m.kind {
                MarkKind::Hole => {
                    let (rows, stage) = if m.age < HOLE_LIFE - 12.0 { (HOLE, 0) } else { (HOLE_FADE, 1) };
                    View::single(rows, stage, m.x, m.y + self.s * 1.5)
                }
                MarkKind::Puddle => {
                    let (rows, stage) = if m.age < 1.2 {
                        (PUDDLE_NEW, 0)
                    } else if m.age < PUDDLE_LIFE - 15.0 {
                        (PUDDLE, 1)
                    } else {
                        (PUDDLE_DRY, 2)
                    };
                    View::single(rows, stage, m.x, m.y + self.s)
                }
                MarkKind::Print(dir) => {
                    let rows = if m.age < PRINT_LIFE - 10.0 {
                        PRINT
                    } else if m.age < PRINT_LIFE - 5.0 {
                        PRINT_MID
                    } else {
                        PRINT_LOW
                    };
                    let mut view = View::single(spun(rows, dir as usize), 0, m.x, m.y + self.s);
                    view.ps = self.s * PRINT_SCALE;
                    view
                }
            };
            v.push((MARK_SLOT + i as u32, view));
        }
        if let Some(b) = &self.broom {
            let step = b.tilt.step();
            let mut view = View::single(spun(BROOM, step), step as u32, b.pos.0, b.pos.1).clickable();
            view.layer = Layer::Front;
            v.push((SLOT_BROOM, view));
        }
        if let Some(l) = &self.laser {
            let step = l.tilt.step();
            let mut pen = View::single(spun(LASER_PEN_UP, step), step as u32, l.pen.0, l.pen.1).clickable();
            pen.layer = Layer::Front;
            v.push((SLOT_PEN, pen));
            if let Some((x, y)) = l.dot {
                let mut dot = View::single(LASER_DOT, (self.clock * 8.0) as u32 % 2, x, y + 2.0 * self.s);
                dot.layer = Layer::Front;
                v.push((SLOT_DOT, dot));
            }
        }
        if let Some(w) = &self.wc {
            let (rows, key) = if w.busy { (WC_BUSY, 1) } else { (WC_FREE, 0) };
            v.push((4, View::single(rows, key, w.x, w.y)));
        }
        if let Some(b) = &self.bin {
            let (rows, key) = if b.open { (BIN_OPEN, 1) } else { (BIN_CLOSED, 0) };
            v.push((5, View::single(rows, key, b.x, b.y)));
        }
        let fly = (self.clock * 6.0) as usize % 2;
        for (i, p) in self.poops.iter().enumerate() {
            let rows = if p.stinky() { POOP_STINK[fly] } else { POOP };
            v.push((POOP_SLOT + i as u32, View::single(rows, 0, p.x, p.y).clickable()));
        }
        if let Some(c) = &self.cursor {
            let ps = self.cursor_ps;
            let mut comp = Comp::new(4);
            comp.add(CURSOR, CURSOR[0].len() as i32 / 2, CURSOR.len() as i32);
            if let Some(mut view) = comp.view(c.x, c.y, ps, Layer::Front) {
                view.ps = ps;
                v.push((SLOT_CURSOR, view));
            }
        }
        if let Some(sc) = &self.scene {
            // Furniture can be dragged elsewhere or into the bin too.
            v.extend(sc.views(self.s).into_iter().map(|(slot, view)| (slot, view.clickable())));
        }
        if let Some(g) = &self.gift {
            let mut view = View::single(GIFTS[g.kind % GIFTS.len()], g.held as u32, g.x, g.y).clickable();
            view.layer = if g.held { Layer::Front } else { Layer::Back };
            v.push((SLOT_GIFT, view));
        }
        v
    }
}
