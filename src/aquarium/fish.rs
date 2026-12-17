use crate::cells::{dim, mix, Cells};

/// A kind of fish. Art faces right; `A`/`a` body and its shade, `C`/`c` markings, `F`/`f` fins,
/// `E` eye, `H` white.
pub struct Kind {
    pub id: &'static str,
    pub name: &'static str,
    pub price: u32,
    /// Swimming speed in cells per second.
    pub speed: f32,
    /// Where it likes to be: 0 the surface, 1 the bottom.
    pub zone: f32,
    /// Stays close to others of its kind.
    pub school: bool,
    /// How far the tail swings, in cells.
    pub wag: f32,
    art: &'static [&'static str],
    /// Body, marking and fin colors of each variety.
    colors: &'static [[u32; 3]],
}

/// Drawn instead of the puffer's own art while it is blown up.
const PUFFED: &[&str] = &[
    "....A..A..A...",
    ".A..AAAAAA..A.",
    "...AACAACAA...",
    "A.AAAAAAAAAA..",
    ".FAACAACAAEA.A",
    "FFAAAAAAAAAAA.",
    "FFAAAAAAAAAAA.",
    ".FHHHHHHHHHH.A",
    "A.HHHHHHHHHH..",
    "...HHHHHHHH...",
    ".H..HHHHHH..H.",
    "....H..H..H...",
];

pub const KINDS: &[Kind] = &[
    Kind {
        id: "guppy",
        name: "Cá bảy màu",
        price: 6,
        speed: 11.0,
        zone: 0.3,
        school: true,
        wag: 1.0,
        art: &["FF...F...", "fFF.AAA..", "FfFAAAEAA", "fFF.aaa..", "FF......."],
        colors: &[[0xB8C4D0, 0x5AA9E6, 0xFF6B4A], [0xC9D6C0, 0x2EB8A6, 0x4A7BFF], [0xE8D9A0, 0xFFB703, 0xC04BE0]],
    },
    Kind {
        id: "neon",
        name: "Cá neon",
        price: 5,
        speed: 13.0,
        zone: 0.5,
        school: true,
        wag: 0.8,
        art: &["F..AAAA..", ".FCCCCEA.", ".FccccaA.", "F..aaa..."],
        colors: &[[0x8FA8B8, 0x35E0FF, 0xFF3B4E], [0x6E7C96, 0x5CFFB0, 0xFF7A2A]],
    },
    Kind {
        id: "platy",
        name: "Cá hồng kim",
        price: 7,
        speed: 9.0,
        zone: 0.5,
        school: false,
        wag: 0.8,
        art: &["....FF...", "F..AAAA..", "FFAAAAAEA", "FFAAAAAAa", "F..aaaa..", "....f...."],
        colors: &[[0xFF5A36, 0xFFB703, 0xFF8A5C], [0xFFC23D, 0xFF8A36, 0x2B2B3A], [0x4D5568, 0x8FA0B8, 0xE0E6F0]],
    },
    Kind {
        id: "danio",
        name: "Cá ngựa vằn",
        price: 6,
        speed: 17.0,
        zone: 0.25,
        school: true,
        wag: 0.9,
        art: &["F..CCCCCC..", ".FAAAAAAEA.", ".FCCCCCCCA.", "F..HHHHH..."],
        colors: &[[0xE6D8A0, 0x2F4B9A, 0xD8CFA8], [0xFFC9D8, 0xE0437A, 0xFFB0C4]],
    },
    Kind {
        id: "cory",
        name: "Cá chuột",
        price: 10,
        speed: 7.0,
        zone: 1.0,
        school: true,
        wag: 0.8,
        art: &[".....FF....", "F...AFAA...", "FFAAAAAAAA.", "FFACACAAEAA", "FAAaaaaaaa.", "....f..f..H"],
        colors: &[[0xC9A97A, 0x6B4A2C, 0xE0CBA4], [0xF2E6DA, 0xE8B8A8, 0xFFD8CC]],
    },
    Kind {
        id: "puffer",
        name: "Cá nóc",
        price: 18,
        speed: 7.0,
        zone: 0.6,
        school: false,
        wag: 0.6,
        art: &["...AAAAA..", "F.ACAACAA.", "FFAACAAEAA", "FFAAAAAAAA", "..HHHHHHH.", "...HHHHH.."],
        colors: &[[0xD9C24A, 0x5C4A1E, 0xF0DE8A], [0x86B86A, 0x2F5A34, 0xC4E0A0]],
    },
    Kind {
        id: "seahorse",
        name: "Cá ngựa",
        price: 28,
        speed: 3.5,
        zone: 0.7,
        school: false,
        wag: 0.0,
        art: &[
            "..A.AA..", ".AAAAAA.", ".AAAEAAA", ".AAAAAA.", "..AAA...", ".FAAAA..", "FFACCCA.", "FFACCCA.", ".FAACCA.", "..AAAA..", "..AAA...", "..AA....", "..AA..A.", "...AAAA.",
        ],
        colors: &[[0xF2A03D, 0xFFD98A, 0xFFE2A8], [0xB77BE8, 0xE2C4FF, 0xEBD6FF], [0xE86A7A, 0xFFC2C8, 0xFFD6DA]],
    },
    Kind {
        id: "clown",
        name: "Cá hề",
        price: 16,
        speed: 9.0,
        zone: 0.7,
        school: false,
        wag: 1.0,
        art: &["....fFFFf....", "...AAHAAAA...", "FF.AHHAAHHAA.", "FFFAHHAAHHEAA", "FFFAHHAAHHAAA", "FF.AHHAAHHAA.", "...AAHAAAA...", ".....fF......"],
        colors: &[[0xFF7A1F, 0xFFFFFF, 0xFF9A3D], [0x3A2E3E, 0xFFFFFF, 0x5A4860]],
    },
    Kind {
        id: "goldfish",
        name: "Cá vàng",
        price: 12,
        speed: 7.0,
        zone: 0.55,
        school: false,
        wag: 1.6,
        art: &[
            ".......FFF.....", "FF....FFFFF....", "fFFF.AAAAAAA...", ".fFFAAAAAAAAA..", "..fFAAACAAAEAA.", ".fFFAACCAAAAAa.", "FFFfAAAAAAAAa..", "FF...aaaaaaa...", "f.....ff.f.....",
        ],
        colors: &[[0xFF8A1E, 0xFFB347, 0xFFB05C], [0xF4F0EA, 0xFF5A36, 0xFFE6DC], [0x3B3844, 0x58556A, 0x6A667E], [0xFFD23D, 0xFFE78A, 0xFFE9A8]],
    },
    Kind {
        id: "betta",
        name: "Cá betta",
        price: 20,
        speed: 6.0,
        zone: 0.35,
        school: false,
        wag: 1.8,
        art: &[
            "FFF..FFFFFFF.....", "fFFFFFFFfFFF.....", "FfFFfFFfFFf......", "fFfFFFAAAAAAA....", "FFfFFAAAAAAAEA...", "fFFfFACACACAAAA..", "FfFFFaaaaaaaa....", "fFFFfFFfFFfF.....", "FF..FfFFfFF......", "F....fFF.fF......",
            "......F...f......",
        ],
        colors: &[[0x2F5BD8, 0x7CC4FF, 0x5A7BFF], [0xC42848, 0xFF8A9A, 0xFF4D6D], [0x7A3CC8, 0xC89AFF, 0xB77BE8], [0xF0F0F6, 0xFFC2D6, 0xFFD9E8]],
    },
    Kind {
        id: "cichlid",
        name: "Cá ali",
        price: 18,
        speed: 11.0,
        zone: 0.75,
        school: false,
        wag: 1.2,
        art: &["....FFFFFFF....", "F..AAAAAAAAA...", "FFAACACACAAAA..", "FFAACACACAAEAA.", "FFAACACACAAAAA.", "FFAACACACAAAA..", "F..aaaaaaaa....", ".....FFF......."],
        colors: &[[0x3F8CFF, 0x1F3FA8, 0x7CC4FF], [0xFFD23D, 0xC98A10, 0xFFE78A]],
    },
    Kind {
        id: "angel",
        name: "Cá thần tiên",
        price: 24,
        speed: 5.0,
        zone: 0.5,
        school: false,
        wag: 0.8,
        art: &[
            ".....FF......", "....FFF......", "....FFFF.....", ".....FFF.....", "....AACAA....", "...AACAAACA..", "FF.ACCAAACAA.", "FFFACAAAACEAA", "FF.ACCAAACAAa", "...AACAAACa..", "....aaCaa....", ".....FFF.....", "....FFFF.....", "....FFF..f...",
            "....FF....f..", ".....F.....f.",
        ],
        colors: &[[0xE8E4D8, 0x2F2B38, 0xD8D0B8], [0xFFD98A, 0xE08A2A, 0xFFE8B8], [0x4A4656, 0x23202C, 0x6E6880]],
    },
    Kind {
        id: "discus",
        name: "Cá đĩa",
        price: 35,
        speed: 5.0,
        zone: 0.5,
        school: false,
        wag: 0.8,
        art: &[
            ".....FFFF.....", "...FFFFFFFF...", "...FAACAAAF...", "..AACAACAACA..", "F.ACAACAACAA..", "FFACAACAACAEA.", "FFACAACAACAAAA", "FFACAACAACAAa.", "F.ACAACAACAA..", "..AACAACAACa..", "...FaaCaaaF...", "...FFFFFFFF...", ".....FFFF.....",
        ],
        colors: &[[0xFF6A3D, 0x3FC4D8, 0xFF9A6A], [0x35B0D0, 0xFFD23D, 0x7CE0F0], [0xFFC23D, 0xE0562A, 0xFFE08A]],
    },
    Kind {
        id: "flowerhorn",
        name: "Cá la hán",
        price: 55,
        speed: 7.0,
        zone: 0.6,
        school: false,
        wag: 1.2,
        art: &[
            "............AAA...", "....FFFFFFFAAAAA..", "...FFFFFFFAAAAAA..", "F...AAAAAAAAAAAA..", "FF.AAACAACAAAAAA..", "FFFAACCACCACAAEAA.", "FFFAAACAACAACAAAA.", "FFFAAAAAAAAACAAA..", "FF.AAAAAAAAAAAa...", "F...aaaaaaaaa.....", "...FFFFFFaa.......",
            "....FFFF..........",
        ],
        colors: &[[0xF0506A, 0x2B2233, 0xFF9AB0], [0xFF8A3D, 0x3A2A40, 0xFFC08A]],
    },
    Kind {
        id: "koi",
        name: "Cá koi",
        price: 60,
        speed: 9.0,
        zone: 0.6,
        school: true,
        wag: 1.8,
        art: &[
            ".........FFFF.........", "F.....AAAAAAAAAAA.....", "FFF.AACCCAAAACCCAAA...", ".FFAACCCCCAAACCCCAEAA.", ".FFAAACCCAAAAACCAAAAAA", "FFF.aaaaaaaaaaaaaaaaa.", "F......f..aaaa.f......", "........ff....ff......",
        ],
        colors: &[[0xFAF6F0, 0xFF4D2A, 0xFFE6DC], [0xFFC23D, 0xE08A10, 0xFFE08A], [0xF4F2F0, 0x35303C, 0xE0DCE4]],
    },
    Kind {
        id: "shark",
        name: "Cá mập cảnh",
        price: 90,
        speed: 12.0,
        zone: 0.6,
        school: false,
        wag: 1.8,
        art: &[
            "............FF............", "...........FFF............", "F.........FFFF............", "FF....AAAAAAAAAAAAAA......", ".FFAAAAAAAAAAAAAAAAAAAA...", "..FAAAAAAAAAAAAAAACACAEAA.", ".FFHHHHHHHHHHHHHHHCHCAAAAA", "FF....HHHHHHHHHHHHHHHHHH..", "F.........FFF.............",
            "...........FFF............",
        ],
        colors: &[[0x7A90A8, 0x4A5A70, 0x667C94], [0x4A4E5E, 0x2B2E3A, 0xE0453A]],
    },
    Kind {
        id: "arowana",
        name: "Cá rồng",
        price: 120,
        speed: 9.0,
        zone: 0.15,
        school: false,
        wag: 2.2,
        art: &[
            "...FFFFFFFF...................",
            "F..FFFFFFFFAAAAAAAAAAAAA......",
            "FFAACACACACACACACACAAAAAAAA...",
            "FFFAACACACACACACACAAAAAAAEAA..",
            "FFFACACACACACACACACAAAAAAAAAA.",
            "FFAACACACACACACACAAAAAAAAAA..H",
            "F..FFFFFFFFaaaaaaaaaaaaaaa..H.",
            "...FFFFFFF......f....ff.......",
            "..................f...........",
        ],
        colors: &[[0xE0453A, 0xFFB347, 0xC42848], [0xE8B83D, 0xFFE9A8, 0xD89A20], [0xC8D4E0, 0xF4FAFF, 0xA8B8CC]],
    },
];

pub fn kind_index(id: &str) -> Option<usize> {
    KINDS.iter().position(|k| k.id == id)
}

impl Kind {
    fn len(&self) -> usize {
        self.art.iter().map(|r| r.len()).max().unwrap_or(0)
    }

    /// How much of the tank it takes up and dirties.
    pub fn load(&self) -> f32 {
        match self.len() {
            0..=9 => 1.0,
            10..=13 => 2.0,
            14..=18 => 3.0,
            _ => 5.0,
        }
    }

    pub fn size_name(&self) -> &'static str {
        match self.len() {
            0..=9 => "nhỏ",
            10..=13 => "vừa",
            14..=18 => "to",
            _ => "rất to",
        }
    }

    pub fn varieties(&self) -> usize {
        self.colors.len()
    }
}

/// A fish picture: opaque ARGB or 0.
#[derive(Clone)]
pub struct Sprite {
    pub w: i32,
    pub h: i32,
    px: Vec<u32>,
}

impl Sprite {
    /// Picture of a fish `scale` times its full size, with a dark outline.
    pub fn new(kind: &Kind, variety: usize, scale: f32, puffed: bool) -> Sprite {
        let art = if puffed && kind.id == "puffer" { PUFFED } else { kind.art };
        let [a, c, f] = kind.colors[variety % kind.colors.len()];
        let color = |ch: u8| match ch {
            b'A' => Some(a),
            b'a' => Some(dim(a, 0.82)),
            b'C' => Some(c),
            b'c' => Some(dim(c, 0.82)),
            b'F' => Some(f),
            b'f' => Some(dim(f, 0.8)),
            b'H' => Some(mix(0xFFFFFF, a, 0.08)),
            b'E' => Some(0x1A1A26),
            _ => None,
        };
        let (sw, sh) = (art.iter().map(|r| r.len()).max().unwrap_or(1), art.len());
        let (iw, ih) = (((sw as f32 * scale).round() as i32).max(5), ((sh as f32 * scale).round() as i32).max(3));
        let (w, h) = (iw + 2, ih + 2);
        let mut px = vec![0u32; (w * h) as usize];
        for y in 0..ih {
            for x in 0..iw {
                let (sx, sy) = ((x as f32 + 0.5) / iw as f32 * sw as f32, (y as f32 + 0.5) / ih as f32 * sh as f32);
                let ch = art[(sy as usize).min(sh - 1)].as_bytes().get(sx as usize).copied().unwrap_or(b'.');
                if let Some(c) = color(ch) {
                    px[((y + 1) * w + x + 1) as usize] = 0xFF00_0000 | c;
                }
            }
        }
        let body = px.clone();
        let edge = 0xFF00_0000 | dim(a, 0.38);
        for y in 0..h {
            for x in 0..w {
                let at = |x: i32, y: i32| x >= 0 && y >= 0 && x < w && y < h && body[(y * w + x) as usize] != 0;
                if !at(x, y) && (at(x - 1, y) || at(x + 1, y) || at(x, y - 1) || at(x, y + 1)) {
                    px[(y * w + x) as usize] = edge;
                }
            }
        }
        Sprite { w, h, px }
    }

    /// Draws the fish centered at (`cx`, `cy`). `turn` goes from -1 (facing left) to 1 (right) and
    /// narrows the picture in between; the tail end waves by up to `wag` cells with `phase`.
    /// `tint` is a color laid over the fish with the given strength.
    #[allow(clippy::too_many_arguments)]
    pub fn draw(&self, out: &mut Cells, cx: f32, cy: f32, turn: f32, phase: f32, wag: f32, belly_up: bool, tint: (u32, f32)) {
        let k = turn.abs().max(0.3);
        let half = (self.w as f32 * k / 2.0).ceil() as i32;
        let (x0, y0) = (cx.round() as i32, (cy - self.h as f32 / 2.0).round() as i32);
        for dx in -half..=half {
            let u = (dx as f32 + 0.0) / k * turn.signum();
            let sx = (u + self.w as f32 / 2.0).floor() as i32;
            if sx < 0 || sx >= self.w {
                continue;
            }
            // The wave grows toward the tail (the left end of the art).
            let back = 1.0 - sx as f32 / self.w as f32;
            let sway = ((phase - back * 2.5).sin() * wag * back * back).round() as i32;
            for sy in 0..self.h {
                let row = if belly_up { self.h - 1 - sy } else { sy };
                let c = self.px[(row * self.w + sx) as usize];
                if c != 0 {
                    out.set(x0 + dx, y0 + sy + sway, mix(c, tint.0, tint.1));
                }
            }
        }
    }
}
