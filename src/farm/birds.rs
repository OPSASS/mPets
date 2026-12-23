use crate::cells::{dim, mix, Cells};
use crate::sound::Sfx;

/// A kind of poultry. Art faces right and stands on its last row: `A`/`a` body and its shade,
/// `W`/`w` wing or tail, `C` comb, head or neck, `B` beak and feet, `E` eye, `H` white.
pub struct Kind {
    pub id: &'static str,
    pub name: &'static str,
    pub price: u32,
    /// Walking speed in cells per second.
    pub speed: f32,
    /// Goes into the pond to swim.
    pub swims: bool,
    /// Seconds between two eggs of a well kept grown bird; 0 lays none.
    pub lay: f32,
    pub egg_price: u32,
    /// Egg shell color and width in cells.
    pub egg: (u32, i32),
    pub sound: Sfx,
    stand: &'static [&'static str],
    step: &'static [&'static str],
    peck: &'static [&'static str],
    /// Body, wing, comb and beak colors of each variety.
    colors: &'static [[u32; 4]],
    /// Colors of its young.
    chick: [u32; 4],
}

const CHICK_STAND: &[&str] = &["..AAA..", ".AAAEB.", ".AAAA..", "AAWWA..", ".AAAA..", "..B.B..", ".BB.BB."];
const CHICK_STEP: &[&str] = &["..AAA..", ".AAAEB.", ".AAAA..", "AAWWA..", ".AAAA..", "..BB...", ".B..B.."];
const CHICK_PECK: &[&str] = &[".......", ".......", "..AAA..", "AAWWAA.", ".AAAAEB", "..B.B..", ".BB.BB."];

pub const KINDS: &[Kind] = &[
    Kind {
        id: "hen",
        name: "Gà mái",
        price: 15,
        speed: 7.0,
        swims: false,
        lay: 40.0 * 60.0,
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
        chick: [0xFF_E066, 0xF2_C94C, 0xFF_E066, 0xF4_A259],
    },
    Kind {
        id: "rooster",
        name: "Gà trống",
        price: 18,
        speed: 7.5,
        swims: false,
        lay: 0.0,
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
        chick: [0xFF_E066, 0xF2_C94C, 0xFF_E066, 0xF4_A259],
    },
    Kind {
        id: "duck",
        name: "Vịt",
        price: 14,
        speed: 5.5,
        swims: true,
        lay: 50.0 * 60.0,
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
        chick: [0xFF_E066, 0xF2_C94C, 0xFF_E066, 0xF0_8A30],
    },
    Kind {
        id: "goose",
        name: "Ngỗng",
        price: 25,
        speed: 5.0,
        swims: true,
        lay: 90.0 * 60.0,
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
        chick: [0xD8_D49A, 0xB8_B47A, 0xD8_D49A, 0x5A_5A50],
    },
    Kind {
        id: "quail",
        name: "Chim cút",
        price: 8,
        speed: 6.5,
        swims: false,
        lay: 25.0 * 60.0,
        egg_price: 2,
        egg: (0xE8_DCC0, 2),
        sound: Sfx::Peep,
        stand: &["....CCC...", "...CAAEB..", "A..AAAAA..", "AAAAWAWA..", ".AAWAWAA..", "..aaaaa...", "...B.B....", "..BB.BB..."],
        step: &["....CCC...", "...CAAEB..", "A..AAAAA..", "AAAAWAWA..", ".AAWAWAA..", "..aaaaa...", "...BB.....", "..B..B...."],
        peck: &["..........", "..........", "A.........", "AAAAAAA...", ".AWAWAACC.", "..aaaaaCEB", "...B.B....", "..BB.BB..."],
        colors: &[[0xB0_8A5A, 0x5A_4430, 0x6A_4E34, 0xE0_A890], [0xE8_D8B8, 0x9A_8466, 0xA8_9070, 0xE0_A890]],
        chick: [0xC8_A070, 0x8A_6A48, 0xC8_A070, 0xE0_A890],
    },
];

pub fn kind_index(id: &str) -> Option<usize> {
    KINDS.iter().position(|k| k.id == id)
}

impl Kind {
    pub fn varieties(&self) -> usize {
        self.colors.len()
    }

    /// Wing color of a variety, or of its young.
    pub fn wing(&self, variety: usize, young: bool) -> u32 {
        if young { self.chick[1] } else { self.colors[variety % self.colors.len()][1] }
    }

    /// The kind a hatching egg of this kind turns into: a hen's egg may give a rooster.
    pub fn male(&self) -> Option<usize> {
        (self.id == "hen").then(|| kind_index("rooster")).flatten()
    }

}

/// The three poses a bird is drawn in.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Pose {
    Stand,
    Step,
    Peck,
}

/// A bird's picture in its three poses: opaque ARGB or 0, and the row of its eye.
#[derive(Clone)]
pub struct Sprite {
    pub w: i32,
    pub h: i32,
    px: [Vec<u32>; 3],
}

const EYE: u32 = 0xFF1A_1A26;

impl Sprite {
    /// Pictures of a bird of `kind`, a chick when `young`, with a dark outline.
    pub fn new(kind: &Kind, variety: usize, young: bool, shades: bool) -> Sprite {
        let [a, w, c, b] = if young { kind.chick } else { kind.colors[variety % kind.colors.len()] };
        let arts = if young { [CHICK_STAND, CHICK_STEP, CHICK_PECK] } else { [kind.stand, kind.step, kind.peck] };
        let color = |ch: u8| match ch {
            b'A' => Some(a),
            b'a' => Some(dim(a, 0.84)),
            b'W' => Some(w),
            b'w' => Some(dim(w, 0.8)),
            b'C' => Some(c),
            b'B' => Some(b),
            b'H' => Some(0xFFFFFF),
            b'E' => Some(EYE & 0xFF_FFFF),
            _ => None,
        };
        let sw = arts.iter().flat_map(|a| a.iter().map(|r| r.len())).max().unwrap_or(1) as i32;
        let sh = arts[0].len() as i32;
        let (pw, ph) = (sw + 2, sh + 2);
        let px = arts.map(|art| {
            let mut px = vec![0u32; (pw * ph) as usize];
            for (y, row) in art.iter().enumerate() {
                for (x, ch) in row.bytes().enumerate() {
                    if let Some(c) = color(ch) {
                        px[((y as i32 + 1) * pw + x as i32 + 1) as usize] = 0xFF00_0000 | c;
                    }
                }
            }
            let body = px.clone();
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
        Sprite { w: pw, h: ph, px }
    }

    /// Draws pose `pose` with its feet at (`cx`, `feet`), facing right when `face` > 0. Rows from
    /// `clip` down are left out (under water). `belly_up` turns it over; `tint` is laid over it.
    #[allow(clippy::too_many_arguments)]
    pub fn draw(&self, out: &mut Cells, cx: f32, feet: f32, face: f32, pose: Pose, clip: i32, belly_up: bool, tint: (u32, f32)) {
        let px = &self.px[pose as usize];
        let (x0, y0) = ((cx - self.w as f32 / 2.0).round() as i32, feet.round() as i32 - self.h + 1);
        for sy in 0..self.h.min(clip) {
            let row = if belly_up { self.h - 1 - sy } else { sy };
            for sx in 0..self.w {
                let c = px[(row * self.w + sx) as usize];
                if c != 0 {
                    let x = if face < 0.0 { self.w - 1 - sx } else { sx };
                    out.set(x0 + x, y0 + sy, mix(c, tint.0, tint.1));
                }
            }
        }
    }

    /// Row of the bottom of the body, above the legs: where the water line is while it swims.
    pub fn waterline(&self) -> i32 {
        let px = &self.px[0];
        (0..self.h).rev().find(|&y| (0..self.w).filter(|&x| px[(y * self.w + x) as usize] != 0).count() as i32 > self.w / 3).unwrap_or(self.h) - 1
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
