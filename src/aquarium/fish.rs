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
    Kind {
        id: "shrimp",
        name: "Tép cảnh",
        price: 5,
        speed: 8.0,
        zone: 1.0,
        school: true,
        wag: 0.6,
        art: &[
            "..........F.F",
            "...AAAAA..F.F",
            "..ACAACAAAAF.",
            "FAAAAAAAAEAA.",
            "FFa.aaCAAAAA.",
            "F...f.f.f.F..",
            ".....f.f.f...",
        ],
        colors: &[[0xE8453A, 0xFFB0A0, 0xFF8A7A], [0x3F7BE8, 0xBFE0FF, 0x7CB0FF], [0xFFD23D, 0xFFF3B0, 0xFFE78A]],
    },
    Kind {
        id: "crab",
        name: "Cua",
        price: 14,
        speed: 5.0,
        zone: 1.0,
        school: false,
        wag: 0.0,
        art: &[
            ".AA...........AA.",
            "AA.A.........A.AA",
            "AAAA..H...H..AAAA",
            ".AA...E...E...AA.",
            "..A..AAAAAAA..A..",
            "..AAAAAAAAAAAAA..",
            "....ACAAAAACA....",
            "..AAAAAAAAAAAAA..",
            ".A..AaaaaaaaA..A.",
            "A..A..A...A..A..A",
        ],
        colors: &[[0xE8552E, 0xFFB347, 0xE8552E], [0x3F8CC8, 0xFFD9A0, 0x3F8CC8]],
    },
    Kind {
        id: "jellyfish",
        name: "Sứa",
        price: 22,
        speed: 3.5,
        zone: 0.35,
        school: false,
        wag: 0.0,
        art: &[
            "...AAAAAA...",
            "..AHAAAAAA..",
            ".AHAAAAAAAA.",
            "AAACAACAACAA",
            "AAAAAAAAAAAA",
            "FAFFAFFAFFAF",
            ".F..F..F..F.",
            ".F..F..F..F.",
            "F..F..F..F..",
            "F..F..F..F..",
            ".F..F..F..F.",
            ".F..F..F..F.",
            "...F.....F..",
        ],
        colors: &[[0xF0A8E8, 0xFFFFFF, 0xD880D8], [0x9AD0FF, 0xFFFFFF, 0x6FB0F0], [0xFFC890, 0xFFFFFF, 0xF0A060]],
    },
    Kind {
        id: "eel",
        name: "Lươn",
        price: 30,
        speed: 8.0,
        zone: 0.95,
        school: false,
        wag: 2.4,
        art: &[
            "......................AAAA....",
            "FFAACAAACAAACAAACAAACAAAAAEA..",
            ".FFAAAAAAAAAAAAAAAAAAAAAAAAAA.",
            "..FFHHHHHHHHHHHHHHHHHHHHHHHH..",
        ],
        colors: &[[0x7A6A34, 0x4A3E1C, 0x8F7E44], [0xE8B83D, 0x5C4A1E, 0xF0CE70], [0x4A5068, 0x7CD8FF, 0x666E8C]],
    },
    Kind {
        id: "perch",
        name: "Cá rô đồng",
        price: 9,
        speed: 8.0,
        zone: 0.6,
        school: false,
        wag: 0.8,
        art: &["...FFFFF...", "..AAAAAAAF.", "FFAcAcAAAEA", "FFAAAAAAAAA", "..aaaaaaaa.", "...f..f...."],
        colors: &[[0x6E7A4A, 0x4A5432, 0xA89A5A], [0x8A7A4E, 0x5A4E30, 0xC0A060]],
    },
    Kind {
        id: "mudskipper",
        name: "Cá thòi lòi",
        price: 15,
        speed: 6.0,
        zone: 0.92,
        school: false,
        wag: 0.7,
        art: &["........E.E..", ".FF....AAAAA.", "FFAAcAAAcAAAA", ".FAAAAAAAAAAA", "..aaaaaaaaaa.", "....f..f....."],
        colors: &[[0x8C8A6A, 0x3E5A8A, 0x6AA0E0], [0x7A6E5A, 0x4E4232, 0xD08A4A]],
    },
    Kind {
        id: "turtle",
        name: "Rùa",
        price: 38,
        speed: 4.5,
        zone: 0.7,
        school: false,
        wag: 0.5,
        art: &[
            "......CCCCCCC.......",
            "....CCCcCCCcCCC.....",
            "...CCcCCCcCCCcCC.AAA",
            "..CCCCCcCCCcCCCCAAEA",
            "..CcCCCCCcCCCCcCAAAA",
            "AA.FFFFFFFFFFFFFAAA.",
            ".AAHHHHHHHHHHHHAA...",
            "...AAA......AAAA....",
            "..AAA........AAAA...",
            "..A............AA...",
        ],
        colors: &[[0x8CC864, 0x4E7A3A, 0xC8B26A], [0x9AD0A0, 0x8B5A2B, 0xE0C890]],
    },
    Kind {
        id: "axolotl",
        name: "Kỳ giông Mexico",
        price: 40,
        speed: 5.0,
        zone: 0.9,
        school: false,
        wag: 1.2,
        art: &[
            "..............F.F...",
            "..FFFFF......FFF.F..",
            ".FFFFFFFAAAA..FAAAA.",
            "FFFAAAAAAAAAAAAAAAAA",
            ".FAAAAAAAAAAAAAAEAAA",
            "...AAAAAAAAAAAAAACA.",
            "....A.A....A.A..F.F.",
            "....A.A....A.A......",
        ],
        colors: &[[0xFFC8D4, 0xE8607A, 0xFF7A9A], [0x6A6478, 0xC8B8D8, 0x9A88B0], [0xFFE9A8, 0xE8A03D, 0xFFB86A]],
    },
    Kind {
        id: "octopus",
        name: "Bạch tuộc",
        price: 45,
        speed: 5.0,
        zone: 0.85,
        school: false,
        wag: 0.0,
        art: &[
            "....AAAAAA....",
            "..AAAAAAAAAA..",
            ".AAAAAAAAAAAA.",
            ".AACAAAAAACAA.",
            ".AAAAAAAAAAAA.",
            ".AAHEAAAHEAAA.",
            ".AAHEAAAHEAAA.",
            "..AAAAAAAAAA..",
            "..AAAACCAAAA..",
            ".AAAAAAAAAAAA.",
            "AAaAA.AA.AAaAA",
            "Aa.AA.aA..AA.A",
            "A..Aa..A..aA.A",
            "AA..A..AA..A..",
            ".A..AA..A..AA.",
        ],
        colors: &[[0xE8604A, 0xFFB0A0, 0xE8604A], [0x8E6BD9, 0xC8B0FF, 0x8E6BD9], [0x2EB8A6, 0xA0F0E0, 0x2EB8A6]],
    },
    Kind {
        id: "stingray",
        name: "Cá đuối",
        price: 65,
        speed: 7.0,
        zone: 0.9,
        school: false,
        wag: 1.4,
        art: &[
            "..........AAAAA.......",
            "........AAAAAAAAA.....",
            "......AACAAAACAAAAA...",
            "FFFAAAAAAAACAAAAAAEAA.",
            "...FFFAACAAAAACAAAAAAA",
            "......AAAAAAAAAAAAEAA.",
            "........AAACAAAAAA....",
            "..........AAAAA.......",
        ],
        colors: &[[0xA8875C, 0x6FC0F0, 0x86683F], [0x3A3A4A, 0xF4F4FA, 0x55556A]],
    },
    Kind {
        id: "dolphin",
        name: "Cá heo",
        price: 100,
        speed: 15.0,
        zone: 0.35,
        school: false,
        wag: 1.8,
        art: &[
            "............FF...........",
            "...........FFF...........",
            ".......AAAAAAAAAAA.......",
            "FF...AAAAAAAAAAAAAAA.....",
            ".FFAAAAAAAAAAAAAAAEAAAAA.",
            ".FFAAHHHHHHHHHHHAAAAAAAAA",
            "FF...HHHHHHHHHHHHHHH.....",
            ".........FFF.............",
            "........FF...............",
        ],
        colors: &[[0x6F9CC8, 0xFFFFFF, 0x587FA8], [0xF0A8C0, 0xFFFFFF, 0xD888A4]],
    },
    Kind {
        id: "crocodile",
        name: "Cá sấu",
        price: 110,
        speed: 6.0,
        zone: 0.85,
        school: false,
        wag: 2.0,
        art: &[
            "........f.f.f.f.f.f...AA..........",
            ".....f.AAAAAAAAAAAAA.AAEA.........",
            "...f.AAAACAAACAAACAAAAAAAAAAAAA.A.",
            ".f.AAACAAAAAAAAAAAAACAAAAAAAAAAAAA",
            "AAAAAAAACAAACAAACAAAAAAHAHAHAHAHAH",
            "aAAaaaAAAAAAAAAAAAAAAAAAAAAAAAAAA.",
            "......HHHHHHHHHHHHHHHHaaaaaaaaaa..",
            ".......AAA.HHHHHHHH.AAA...........",
            "......aAAa.........aAAa...........",
            "......H.H.H........H.H.H..........",
        ],
        colors: &[[0x6A9A42, 0x3F6628, 0x4E7A34], [0xF4EAD0, 0xDCC898, 0xE8D9B4]],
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

    /// Fine out of the water too.
    pub fn amphibious(&self) -> bool {
        matches!(self.id, "turtle" | "crab" | "crocodile" | "mudskipper" | "perch")
    }

    /// Eats small neighbours when starving.
    pub fn hunter(&self) -> bool {
        self.id == "crocodile"
    }

    /// What to know before buying one, to go after its size.
    pub fn habit(&self) -> &'static str {
        if self.hunter() {
            ", đói quá sẽ đớp cá nhỏ, lên cạn được"
        } else if self.amphibious() {
            ", lên cạn được"
        } else {
            ""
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
    /// The whole body winds, not only the tail.
    snaky: bool,
    /// First row of the legs or belly fins at the bottom, if it has any.
    leg_top: i32,
    /// Leg cells, each in one of two sets that step in turn.
    legs: Vec<(i32, i32, bool)>,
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
        let (leg_top, legs) = find_legs(&px, w, h);
        Sprite { w, h, px, snaky: kind.id == "eel", leg_top, legs }
    }

    /// The same picture with sunglasses over the eyes.
    pub fn shaded(mut self) -> Sprite {
        const EYE: u32 = 0xFF1A_1A26;
        let eyes: Vec<(i32, i32)> = (0..self.w * self.h).filter(|&i| self.px[i as usize] == EYE).map(|i| (i % self.w, i / self.w)).collect();
        let Some(&(fx, _)) = eyes.iter().max_by_key(|e| e.0) else { return self };
        for &(x, y) in &eyes {
            for (dx, c) in [(-3, 0xFF3A_3A48), (-2, 0xFF3A_3A48), (-1, 0xFF10_1018), (0, 0xFF10_1018), (1, 0xFF10_1018)] {
                let (px, py) = (x + dx, y);
                if px >= 0 && px < self.w && self.px[(py * self.w + px) as usize] != 0 {
                    self.px[(py * self.w + px) as usize] = c;
                }
            }
            if x == fx && y > 0 && self.px[((y - 1) * self.w + x) as usize] != 0 {
                self.px[((y - 1) * self.w + x) as usize] = 0xFF10_1018;
            }
        }
        // A glint on the lens.
        let (x, y) = eyes[0];
        self.px[(y * self.w + x) as usize] = 0xFF9A_B4D8;
        self
    }

    /// Draws a fish walking on its legs, centered at (`cx`, `cy`) and facing right when `face` > 0:
    /// the body holds still but for a light sway of the tail, and the two sets of legs take
    /// turns to swing forward, each lifted as it passes under the body.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_walking(&self, out: &mut Cells, cx: f32, cy: f32, face: f32, phase: f32, wag: f32, tint: (u32, f32)) {
        let (x0, y0) = ((cx - self.w as f32 / 2.0).round() as i32, (cy - self.h as f32 / 2.0).round() as i32);
        let flip = |sx: i32| if face < 0.0 { self.w - 1 - sx } else { sx };
        for sx in 0..self.w {
            let back = 1.0 - sx as f32 / self.w as f32;
            let sway = ((phase * 0.5 - back * 2.5).sin() * back * back * wag).round() as i32;
            for sy in 0..self.leg_top {
                let c = self.px[(sy * self.w + sx) as usize];
                if c != 0 {
                    out.set(x0 + flip(sx), y0 + sy + sway, mix(c, tint.0, tint.1));
                }
            }
        }
        // Stride, swing, stride the other way, swing back.
        let beat = ((phase.rem_euclid(std::f32::consts::TAU) / std::f32::consts::TAU * 4.0) as i32).min(3);
        for &(sx, sy, odd) in &self.legs {
            let lead = if odd { beat == 2 } else { beat == 0 };
            let trail = if odd { beat == 0 } else { beat == 2 };
            let swing = if odd { beat == 3 } else { beat == 1 };
            let dx = if lead { 1 } else if trail { -1 } else { 0 };
            let dy = if swing { -1 } else { 0 };
            let (x, y) = (flip((sx + dx).clamp(0, self.w - 1)), sy + dy);
            out.set(x0 + x, y0 + y, mix(self.px[(sy * self.w + sx) as usize], tint.0, tint.1));
        }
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
            let bend = if self.snaky { (phase - back * 7.0).sin() * (0.35 + 0.65 * back) } else { (phase - back * 2.5).sin() * back * back };
            let sway = (bend * wag).round() as i32;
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

/// The legs of a picture: its sparse bottom rows (under half as full as the fullest row),
/// split into separate legs that alternate between two sets from front to back.
fn find_legs(px: &[u32], w: i32, h: i32) -> (i32, Vec<(i32, i32, bool)>) {
    let count = |y: i32| (0..w).filter(|&x| px[(y * w + x) as usize] != 0).count() as i32;
    let full = (0..h).map(count).max().unwrap_or(0);
    let mut top = h;
    while top > 1 && count(top - 1) * 2 <= full && count(top - 1) > 0 {
        top -= 1;
    }
    if top >= h - 1 {
        return (h, Vec::new());
    }
    // Columns with something in the leg rows, grouped into runs: one run per leg.
    let used: Vec<bool> = (0..w).map(|x| (top..h).any(|y| px[(y * w + x) as usize] != 0)).collect();
    let mut legs = Vec::new();
    let mut run = 0;
    let mut x = 0;
    while x < w {
        if !used[x as usize] {
            x += 1;
            continue;
        }
        let start = x;
        while x < w && used[x as usize] {
            x += 1;
        }
        for lx in start..x {
            for y in top..h {
                if px[(y * w + lx) as usize] != 0 {
                    legs.push((lx, y, run % 2 == 1));
                }
            }
        }
        run += 1;
    }
    (top, legs)
}
