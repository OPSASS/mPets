mod cattle;

use crate::cells::{dim, mix, Cells};
use crate::sound::Sfx;

/// What an animal gives now and then, left on the ground to be picked up and sold.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Goods {
    Egg,
    Milk,
    Wool,
    /// Dug up by a pig.
    Truffle,
}

impl Goods {
    pub fn name(self) -> &'static str {
        match self {
            Goods::Egg => "trứng",
            Goods::Milk => "sữa",
            Goods::Wool => "len",
            Goods::Truffle => "nấm cục",
        }
    }
}

/// A kind of poultry or livestock. Art faces right and stands on its last row: `A`/`a` body and its shade,
/// `W`/`w` wing or tail, `C` comb, head or neck, `B` beak and feet, `E` eye, `H` white,
/// `h` horn, `1`-`3` rainbow, `4` gold.
pub struct Kind {
    pub id: &'static str,
    pub name: &'static str,
    /// Four-legged livestock, kept in the yard of its own.
    pub herd: bool,
    pub price: u32,
    /// Walking speed in cells per second.
    pub speed: f32,
    /// Goes into the pond to swim, or the mud to wallow.
    pub swims: bool,
    /// Seconds between two eggs (or pails of milk...) of a well kept grown animal; 0 gives none.
    pub lay: f32,
    pub goods: Goods,
    pub egg_price: u32,
    /// Egg shell (or pail, wool...) color and width in cells.
    pub egg: (u32, i32),
    pub sound: Sfx,
    stand: &'static [&'static str],
    step: &'static [&'static str],
    peck: &'static [&'static str],
    /// Body, wing, comb and beak colors of each variety.
    colors: &'static [[u32; 4]],
    /// Stand, step and peck pictures of its young, and their colors.
    young: [&'static [&'static str]; 3],
    chick: [u32; 4],
}

const CHICK_STAND: &[&str] = &["..AAA..", ".AAAEB.", ".AAAA..", "AAWWA..", ".AAAA..", "..B.B..", ".BB.BB."];
const CHICK_STEP: &[&str] = &["..AAA..", ".AAAEB.", ".AAAA..", "AAWWA..", ".AAAA..", "..BB...", ".B..B.."];
const CHICK_PECK: &[&str] = &[".......", ".......", "..AAA..", "AAWWAA.", ".AAAAEB", "..B.B..", ".BB.BB."];

const CHICK: [&[&str]; 3] = [CHICK_STAND, CHICK_STEP, CHICK_PECK];

pub const KINDS: &[Kind] = &[
    Kind {
        id: "hen",
        name: "Gà mái",
        herd: false,
        price: 15,
        speed: 7.0,
        swims: false,
        lay: 40.0 * 60.0,
        goods: Goods::Egg,
        egg_price: 4,
        egg: (0xF2_E2C4, 3),
        sound: Sfx::Cluck,
        stand: &[
            ".......CC...",
            "......AAAA..",
            "......AAEAB.",
            "A.....AAAAC.",
            "AA...AAAA...",
            "AAAAAAWWAA..",
            ".AAAAWWWWA..",
            "..AAAAWWAA..",
            "...aaaaaa...",
            ".....B.B....",
            "....BB.BB...",
        ],
        step: &[
            ".......CC...",
            "......AAAA..",
            "......AAEAB.",
            "A.....AAAAC.",
            "AA...AAAA...",
            "AAAAAAWWAA..",
            ".AAAAWWWWA..",
            "..AAAAWWAA..",
            "...aaaaaa...",
            "....B...B...",
            "...BB...BB..",
        ],
        peck: &[
            "............",
            "............",
            "............",
            "A...........",
            "AA..........",
            "AAAAAAAA....",
            ".AAAAWWAAC..",
            "..AAAWWWACC.",
            "...aaaaaAAEA",
            ".....B.B.AAB",
            "....BB.BB.C.",
        ],
        colors: &[[0xB8_6A3A, 0x8A_4A28, 0xE8_3A3A, 0xF2_B34A], [0xF4_F0E6, 0xDC_D6C8, 0xE8_3A3A, 0xF2_B34A], [0x3A_3640, 0x26_2430, 0xE8_3A3A, 0xD8_A040]],
        young: CHICK,
        chick: [0xFF_E066, 0xF2_C94C, 0xFF_E066, 0xF4_A259],
    },
    Kind {
        id: "rooster",
        name: "Gà trống",
        herd: false,
        price: 18,
        speed: 7.5,
        swims: false,
        lay: 0.0,
        goods: Goods::Egg,
        egg_price: 0,
        egg: (0, 0),
        sound: Sfx::Crow,
        stand: &[
            ".......CCC...",
            "......CCCC...",
            "WW.....AAAA..",
            "WWW....AAEAB.",
            ".WWW...AAAAC.",
            "..WW..AAAA.C.",
            "..WWAAAAAA...",
            "...WAWWWAA...",
            "...AAWWWWA...",
            "....AAWWAA...",
            ".....aaaa....",
            "......B.B....",
            ".....BB.BB...",
        ],
        step: &[
            ".......CCC...",
            "......CCCC...",
            "WW.....AAAA..",
            "WWW....AAEAB.",
            ".WWW...AAAAC.",
            "..WW..AAAA.C.",
            "..WWAAAAAA...",
            "...WAWWWAA...",
            "...AAWWWWA...",
            "....AAWWAA...",
            ".....aaaa....",
            ".....B...B...",
            "....BB...BB..",
        ],
        peck: &[
            ".............",
            ".............",
            "WW...........",
            "WWW..........",
            ".WWW.........",
            "..WW..AAA....",
            "..WWAAAAAA...",
            "...WAWWWAACC.",
            "...AAWWWWACCC",
            "....AAWWAAAAA",
            ".....aaaaAAEB",
            "......B.B.C..",
            ".....BB.BB...",
        ],
        colors: &[[0xD8_6A2A, 0x1E_5A4A, 0xE8_2A2A, 0xF2_C04A], [0xF4_F0E6, 0x3A_3A48, 0xE8_2A2A, 0xF2_C04A]],
        young: CHICK,
        chick: [0xFF_E066, 0xF2_C94C, 0xFF_E066, 0xF4_A259],
    },
    Kind {
        id: "duck",
        name: "Vịt",
        herd: false,
        price: 14,
        speed: 5.5,
        swims: true,
        lay: 50.0 * 60.0,
        goods: Goods::Egg,
        egg_price: 5,
        egg: (0xE6_F0EC, 3),
        sound: Sfx::Quack,
        stand: &[
            ".........CCC..",
            "........CCCCC.",
            "........CCECBB",
            ".........CCC..",
            "A........AA...",
            "AA.....AAAA...",
            ".AAAAAAWWWAA..",
            ".AAAAWWWWWAA..",
            "..AAAAAAAAA...",
            "...aaaaaaa....",
            "....B...B.....",
            "...BBB.BBB....",
        ],
        step: &[
            ".........CCC..",
            "........CCCCC.",
            "........CCECBB",
            ".........CCC..",
            "A........AA...",
            "AA.....AAAA...",
            ".AAAAAAWWWAA..",
            ".AAAAWWWWWAA..",
            "..AAAAAAAAA...",
            "...aaaaaaa....",
            ".....B.B......",
            "....BBBBBB....",
        ],
        peck: &[
            "..............",
            "..............",
            "..............",
            "..............",
            "A.............",
            "AA.....AAA....",
            ".AAAAAAWWAA...",
            ".AAAAWWWWAAC..",
            "..AAAAAAAACCC.",
            "...aaaaaaaCECC",
            "....B...B..CBB",
            "...BBB.BBB....",
        ],
        colors: &[[0xF6_F4EC, 0xDC_DAD0, 0xF6_F4EC, 0xF2_9A30], [0x9A_8268, 0x5A_6AA8, 0x2E_8A4A, 0xE8_C040]],
        young: CHICK,
        chick: [0xFF_E066, 0xF2_C94C, 0xFF_E066, 0xF0_8A30],
    },
    Kind {
        id: "goose",
        name: "Ngỗng",
        herd: false,
        price: 25,
        speed: 5.0,
        swims: true,
        lay: 90.0 * 60.0,
        goods: Goods::Egg,
        egg_price: 10,
        egg: (0xFA_F8F2, 4),
        sound: Sfx::Honk,
        stand: &[
            "..........CCC..",
            ".........CCECBB",
            "..........CC...",
            "..........CC...",
            "..........CC...",
            "..........CC...",
            "A........AAC...",
            "AA......AAAA...",
            ".AAAAAAAAAAA...",
            ".AAAAWWWWWAA...",
            "..AAAWWWWWAA...",
            "...AAAAAAAA....",
            "....aaaaaa.....",
            ".....B...B.....",
            "....BBB.BBB....",
        ],
        step: &[
            "..........CCC..",
            ".........CCECBB",
            "..........CC...",
            "..........CC...",
            "..........CC...",
            "..........CC...",
            "A........AAC...",
            "AA......AAAA...",
            ".AAAAAAAAAAA...",
            ".AAAAWWWWWAA...",
            "..AAAWWWWWAA...",
            "...AAAAAAAA....",
            "....aaaaaa.....",
            "......B.B......",
            ".....BBBBBB....",
        ],
        peck: &[
            "...............",
            "...............",
            "...............",
            "...............",
            "...............",
            "...............",
            "A..............",
            "AA.....AAA.....",
            ".AAAAAAAAAAC...",
            ".AAAAWWWWWAAC..",
            "..AAAWWWWWAAC..",
            "...AAAAAAAA.CC.",
            "....aaaaaa..CEC",
            ".....B...B..CBB",
            "....BBB.BBB....",
        ],
        colors: &[[0xF6_F6F0, 0xD8_D8D0, 0xF6_F6F0, 0xF2_8A2A], [0xA8_9A88, 0x7A_6E60, 0x6A_5E52, 0x2A_2630]],
        young: CHICK,
        chick: [0xD8_D49A, 0xB8_B47A, 0xD8_D49A, 0x5A_5A50],
    },
    Kind {
        id: "quail",
        name: "Chim cút",
        herd: false,
        price: 8,
        speed: 6.5,
        swims: false,
        lay: 25.0 * 60.0,
        goods: Goods::Egg,
        egg_price: 2,
        egg: (0xE8_DCC0, 2),
        sound: Sfx::Peep,
        stand: &["....CCC...", "...CAAEB..", "A..AAAAA..", "AAAAWAWA..", ".AAWAWAA..", "..aaaaa...", "...B.B....", "..BB.BB..."],
        step: &["....CCC...", "...CAAEB..", "A..AAAAA..", "AAAAWAWA..", ".AAWAWAA..", "..aaaaa...", "...BB.....", "..B..B...."],
        peck: &["..........", "..........", "A.........", "AAAAAAA...", ".AWAWAACC.", "..aaaaaCEB", "...B.B....", "..BB.BB..."],
        colors: &[[0xB0_8A5A, 0x5A_4430, 0x6A_4E34, 0xE0_A890], [0xE8_D8B8, 0x9A_8466, 0xA8_9070, 0xE0_A890]],
        young: CHICK,
        chick: [0xC8_A070, 0x8A_6A48, 0xC8_A070, 0xE0_A890],
    },
    cattle::PIG,
    cattle::COW,
    cattle::GOAT,
    cattle::SHEEP,
    cattle::HORSE,
    cattle::UNICORN,
];

pub fn kind_index(id: &str) -> Option<usize> {
    KINDS.iter().position(|k| k.id == id)
}

impl Kind {
    pub fn varieties(&self) -> usize {
        self.colors.len()
    }

    /// The kind a hatching egg of this kind turns into: a hen's egg may give a rooster.
    pub fn male(&self) -> Option<usize> {
        (self.id == "hen").then(|| kind_index("rooster")).flatten()
    }

    /// The kind this one now and then turns out to be; it cannot be bought.
    pub fn wonder(&self) -> Option<usize> {
        (self.id == "horse").then(|| kind_index("unicorn")).flatten()
    }

    pub fn rare(&self) -> bool {
        self.id == "unicorn"
    }

    /// The kind it has young with, itself included: a unicorn is still a horse.
    pub fn family(&self) -> &'static str {
        if self.rare() { "horse" } else { self.id }
    }
}

/// The poses a bird is drawn in.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Pose {
    Stand,
    /// Legs apart, mid stride.
    Step,
    Peck,
    /// The back foot raised as it swings forward.
    LiftBack,
    /// The front foot raised.
    LiftFront,
    /// Its own wing raised over the back.
    WingUp,
    /// Its own wing lowered and spread.
    WingDown,
}

const POSES: usize = 7;

impl Pose {
    /// Frame of a four beat walk: stride, back foot up, stride, front foot up.
    pub fn walk(phase: f32) -> Pose {
        match beat(phase) {
            0 => Pose::Step,
            1 => Pose::LiftBack,
            2 => Pose::Step,
            _ => Pose::LiftFront,
        }
    }

    /// Frame of a wing beat: up, level, down, level.
    pub fn flap(phase: f32) -> Pose {
        match beat(phase) {
            0 => Pose::WingUp,
            2 => Pose::WingDown,
            _ => Pose::Stand,
        }
    }
}

/// Quarter of the cycle `phase` (radians) is in.
fn beat(phase: f32) -> usize {
    ((phase.rem_euclid(std::f32::consts::TAU) / std::f32::consts::TAU * 4.0) as usize).min(3)
}

/// Empty rows above the body, room for a raised wing.
const TOP: i32 = 3;

/// A bird's picture in each pose: opaque ARGB or 0. `h` is the height of the body; every
/// frame has `TOP` more rows above it.
#[derive(Clone)]
pub struct Sprite {
    pub w: i32,
    pub h: i32,
    px: [Vec<u32>; POSES],
}

const EYE: u32 = 0xFF1A_1A26;

/// Pixel grid of one frame being built, colors without alpha, 0 for empty.
struct Grid {
    w: i32,
    h: i32,
    px: Vec<u32>,
}

impl Grid {
    fn get(&self, x: i32, y: i32) -> u32 {
        if x < 0 || y < 0 || x >= self.w || y >= self.h { 0 } else { self.px[(y * self.w + x) as usize] }
    }

    fn set(&mut self, x: i32, y: i32, c: u32) {
        if x >= 0 && y >= 0 && x < self.w && y < self.h {
            self.px[(y * self.w + x) as usize] = c;
        }
    }

    /// Rows at the bottom holding only feet, top row first.
    fn leg_rows(&self, feet: u32) -> Vec<i32> {
        let mut rows = Vec::new();
        for y in (0..self.h).rev() {
            let cells: Vec<u32> = (0..self.w).map(|x| self.get(x, y)).filter(|&c| c != 0).collect();
            if cells.is_empty() && rows.is_empty() {
                continue;
            }
            if cells.is_empty() || cells.iter().any(|&c| c != feet) {
                break;
            }
            rows.push(y);
        }
        rows.reverse();
        rows
    }

    /// Lifts one leg: its toes go up to the row above, a step forward (the art faces right).
    fn lift_leg(&mut self, feet: u32, front: bool) {
        let rows = self.leg_rows(feet);
        if rows.len() < 2 {
            return;
        }
        let top = rows[0];
        let xs: Vec<i32> = (0..self.w).filter(|&x| self.get(x, top) == feet).collect();
        let mid = xs.iter().sum::<i32>() as f32 / xs.len().max(1) as f32;
        let mine = |x: i32| if front { x as f32 > mid } else { (x as f32) < mid };
        let bottom = *rows.last().unwrap();
        let toes: Vec<i32> = (0..self.w).filter(|&x| mine(x) && self.get(x, bottom) == feet).collect();
        for &y in &rows {
            for x in 0..self.w {
                if mine(x) && self.get(x, y) == feet {
                    self.set(x, y, 0);
                }
            }
        }
        for x in toes {
            self.set(x + 1, bottom - 1, feet);
        }
    }

    /// The wing: wing colored cells clear of the tail at the back.
    fn wing(&self, wing: &[u32]) -> Vec<(i32, i32)> {
        let back = (self.w as f32 * 0.28).ceil() as i32;
        (0..self.h).flat_map(|y| (back..self.w).map(move |x| (x, y))).filter(|&(x, y)| wing.contains(&self.get(x, y))).collect()
    }

    /// Moves the wing up over the back (`up`) or down and back, filling where it was with body.
    fn beat_wing(&mut self, wing: &[u32], body: u32, up: bool) {
        let cells = self.wing(wing);
        if cells.is_empty() {
            return;
        }
        let colors: Vec<u32> = cells.iter().map(|&(x, y)| self.get(x, y)).collect();
        let (x0, x1) = (cells.iter().map(|c| c.0).min().unwrap(), cells.iter().map(|c| c.0).max().unwrap());
        let (y0, y1) = (cells.iter().map(|c| c.1).min().unwrap(), cells.iter().map(|c| c.1).max().unwrap());
        for &(x, y) in &cells {
            self.set(x, y, body);
        }
        let (main, dark) = (wing[0], wing[1]);
        if up {
            // Rooted along the top of the wing and swept up past the line of the back, the
            // feather tips highest toward the tail. Eye, comb and beak stay in front of it.
            let span = (x1 - x0).max(1);
            let keep = |c: u32| c != 0 && c != body && c != dim(body, 0.84).max(1) && !wing.contains(&c);
            let backs: Vec<i32> = ((x0 - 1)..x1).map(|x| (0..self.h).find(|&y| self.get(x, y) != 0).unwrap_or(y0).min(y0)).collect();
            for (x, back) in ((x0 - 1)..x1).zip(backs) {
                let tip = (back - 2 - (x1 - x) * 2 / span).max(y0 - (span + 2).min(6)).max(0);
                for y in tip..=y0 {
                    if !keep(self.get(x, y)) {
                        self.set(x, y, if y <= tip + 1 { dark } else { main });
                    }
                }
            }
        } else {
            // Lowered a row and swept back, the tips spread below the belly.
            for (&(x, y), &c) in cells.iter().zip(&colors) {
                self.set(x - 1, y + 1, c);
            }
            for x in (x0 - 2)..=(x0 - 1) {
                self.set(x, y1 + 1, dark);
            }
        }
    }
}

impl Sprite {
    /// Pictures of a bird of `kind`, a chick when `young`, with a dark outline.
    pub fn new(kind: &Kind, variety: usize, young: bool, shades: bool) -> Sprite {
        let [a, w, c, b] = if young { kind.chick } else { kind.colors[variety % kind.colors.len()] };
        let arts = if young { kind.young } else { [kind.stand, kind.step, kind.peck] };
        let color = |ch: u8| match ch {
            b'A' => Some(a),
            b'a' => Some(dim(a, 0.84)),
            b'W' => Some(w),
            b'w' => Some(dim(w, 0.8)),
            b'C' => Some(c),
            b'B' => Some(b),
            b'H' => Some(0xFFFFFF),
            b'1' => Some(0xF4_8AC0),
            b'2' => Some(0xA8_8AF0),
            b'3' => Some(0x74_C4F4),
            b'4' => Some(0xFF_CF48),
            b'h' => Some(0xE4_D6B8),
            b'E' => Some(EYE & 0xFF_FFFF),
            _ => None,
        };
        let sw = arts.iter().flat_map(|a| a.iter().map(|r| r.len())).max().unwrap_or(1) as i32;
        let sh = arts[0].len() as i32;
        let (pw, ph) = (sw + 2, sh + 2 + TOP);
        let grid = |art: &[&str]| {
            let mut g = Grid { w: pw, h: ph, px: vec![0; (pw * ph) as usize] };
            for (y, row) in art.iter().enumerate() {
                for (x, ch) in row.bytes().enumerate() {
                    if let Some(c) = color(ch) {
                        g.set(x as i32 + 1, y as i32 + 1 + TOP, c.max(1));
                    }
                }
            }
            g
        };
        let wing = [w.max(1), dim(w, 0.8).max(1)];
        let stand = grid(arts[0]);
        let mut frames = [stand.px.clone(), grid(arts[1]).px, grid(arts[2]).px, Vec::new(), Vec::new(), Vec::new(), Vec::new()];
        if kind.herd {
            // Four legs walk and gallop by switching between standing and mid stride.
            for (i, from) in [(Pose::LiftBack, 0), (Pose::LiftFront, 0), (Pose::WingUp, 1), (Pose::WingDown, 1)] {
                frames[i as usize] = frames[from].clone();
            }
        }
        for (i, front) in [(Pose::LiftBack, false), (Pose::LiftFront, true)].into_iter().filter(|_| !kind.herd) {
            let mut g = Grid { px: stand.px.clone(), ..stand };
            g.lift_leg(b.max(1), front);
            frames[i as usize] = g.px;
        }
        for (i, up) in [(Pose::WingUp, true), (Pose::WingDown, false)].into_iter().filter(|_| !kind.herd) {
            let mut g = Grid { px: stand.px.clone(), ..stand };
            g.beat_wing(&wing, a.max(1), up);
            frames[i as usize] = g.px;
        }
        let px = frames.map(|body| {
            let mut px: Vec<u32> = body.iter().map(|&c| if c == 0 { 0 } else { 0xFF00_0000 | c }).collect();
            let edge = 0xFF00_0000 | mix(dim(a, 0.3), 0x2B2233, 0.5);
            for y in 0..ph {
                for x in 0..pw {
                    let at = |x: i32, y: i32| x >= 0 && y >= 0 && x < pw && y < ph && body[(y * pw + x) as usize] != 0;
                    if !at(x, y) && (at(x - 1, y) || at(x + 1, y) || at(x, y - 1) || at(x, y + 1)) {
                        px[(y * pw + x) as usize] = edge;
                    }
                }
            }
            if shades {
                put_on_shades(&mut px, pw);
            }
            px
        });
        Sprite { w: pw, h: ph - TOP, px }
    }

    /// Draws pose `pose` with its feet at (`cx`, `feet`), facing right when `face` > 0. Body rows
    /// from `clip` down are left out (under water). `belly_up` turns it over; `tint` is laid over it.
    #[allow(clippy::too_many_arguments)]
    pub fn draw(&self, out: &mut Cells, cx: f32, feet: f32, face: f32, pose: Pose, clip: i32, belly_up: bool, tint: (u32, f32)) {
        let px = &self.px[pose as usize];
        let full = self.h + TOP;
        let (x0, y0) = ((cx - self.w as f32 / 2.0).round() as i32, feet.round() as i32 - full + 1);
        for sy in 0..full.min(clip + TOP) {
            let row = if belly_up { full - 1 - sy } else { sy };
            for sx in 0..self.w {
                let c = px[(row * self.w + sx) as usize];
                if c != 0 {
                    let x = if face < 0.0 { self.w - 1 - sx } else { sx };
                    out.set(x0 + x, y0 + sy, mix(c, tint.0, tint.1));
                }
            }
        }
    }

    /// Rows from the feet up to the back in the middle of the body, where a rider sits.
    pub fn back(&self) -> i32 {
        let px = &self.px[0];
        let full = self.h + TOP;
        let mid = self.w * 2 / 5;
        full - (0..full).find(|&y| px[(y * self.w + mid) as usize] != 0).unwrap_or(full)
    }

    /// Row of the bottom of the body, above the legs: where the water line is while it swims.
    pub fn waterline(&self) -> i32 {
        let px = &self.px[0];
        let full = self.h + TOP;
        (0..full).rev().find(|&y| (0..self.w).filter(|&x| px[(y * self.w + x) as usize] != 0).count() as i32 > self.w / 3).unwrap_or(full) - 1 - TOP
    }
}

/// Sunglasses over the eye of a picture facing right.
fn put_on_shades(px: &mut [u32], w: i32) {
    let h = px.len() as i32 / w;
    let eyes: Vec<(i32, i32)> = (0..w * h).filter(|&i| px[i as usize] == EYE).map(|i| (i % w, i / w)).collect();
    for &(x, y) in &eyes {
        for (dx, c) in [(-2, 0xFF3A_3A48), (-1, 0xFF10_1018), (0, 0xFF10_1018)] {
            if x + dx >= 0 && px[(y * w + x + dx) as usize] != 0 {
                px[(y * w + x + dx) as usize] = c;
            }
        }
    }
}
