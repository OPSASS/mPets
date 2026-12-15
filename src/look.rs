use crate::rng::Rng;

/// Clothes and hair of the built-in pixel person. Photo characters keep their own look.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Look {
    pub female: bool,
    /// Index into `HAIRS`.
    pub hair: u8,
    pub hair_color: u8,
    pub outfit: u8,
    pub hat: u8,
    pub glasses: bool,
    pub accessory: u8,
}

pub const HAIRS: [&str; 3] = ["Tóc ngắn", "Tóc dài", "Tóc buộc"];
pub const HAIR_COLORS: [(&str, u8); 5] = [("Nâu", b'h'), ("Đen", b'j'), ("Vàng", b'y'), ("Hồng", b'M'), ("Đỏ", b'e')];
pub const OUTFITS: [&str; 13] = [
    "Thường ngày", "Thể thao", "Áo khoác", "Công sở", "Váy hồng", "Đầm tím", "Áo len", "Áo dài", "Hoodie", "Đồ ngủ", "Sơ mi caro", "Áo phao",
    "Váy công chúa",
];
pub const HATS: [&str; 11] = ["Không đội", "Mũ lưỡi trai", "Mũ len", "Nơ", "Kẹp tóc", "Vương miện", "Mũ tiệc", "Vòng hoa", "Mũ phù thủy", "Tai mèo", "Mũ cao bồi"];
pub const ACCESSORIES: [&str; 8] = ["Không", "Vòng cổ", "Túi xách", "Hoa tai", "Khăn quàng", "Kính râm", "Ba lô", "Đồng hồ"];

/// Names of the animal and photo accessories by slot value (0 = none).
pub const NECKS: [&str; 6] = ["Không", "Vòng chuông", "Nơ cổ", "Khăn yếm", "Khăn len", "Vòng ngọc trai"];
pub const HEADS: [&str; 8] = ["Không", "Nơ hồng", "Mũ tiệc", "Vương miện", "Mũ len", "Mũ phù thủy", "Vòng hoa", "Mũ cao bồi"];
pub const FACES: [&str; 4] = ["Không", "Kính râm", "Kính tròn", "Kính tim"];

/// What a built-in animal wears (bought in the shop). 0 = nothing in that slot.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Wear {
    /// Index into `NECKS`.
    pub neck: u8,
    /// Index into `HEADS`.
    pub head: u8,
    /// Index into `FACES`.
    pub face: u8,
    /// Fur colour, see `voxel::Species::coats` (0 = the species' usual colour).
    pub coat: u8,
}

impl Wear {
    pub fn parse(s: &str) -> Self {
        let v: Vec<u8> = s.split(',').map(|x| x.trim().parse().unwrap_or(0)).collect();
        let g = |i: usize| v.get(i).copied().unwrap_or(0);
        let top = |n: usize| n as u8 - 1;
        Wear { neck: g(0).min(top(NECKS.len())), head: g(1).min(top(HEADS.len())), face: g(2).min(top(FACES.len())), coat: g(3).min(15) }
    }

    pub fn to_text(&self) -> String {
        format!("{},{},{},{}", self.neck, self.head, self.face, self.coat)
    }

    /// Wears any clothes (the fur colour is not clothing).
    pub fn dressed(&self) -> bool {
        self.neck != 0 || self.head != 0 || self.face != 0
    }
}

impl Default for Look {
    fn default() -> Self {
        Look::for_gender(false)
    }
}

impl Look {
    /// Default style for a gender.
    pub fn for_gender(female: bool) -> Self {
        if female {
            Look { female, hair: 1, hair_color: 0, outfit: 4, hat: 3, glasses: false, accessory: 0 }
        } else {
            Look { female, hair: 0, hair_color: 0, outfit: 0, hat: 0, glasses: false, accessory: 0 }
        }
    }

    pub fn parse(s: &str) -> Self {
        let v: Vec<u8> = s.split(',').map(|x| x.trim().parse().unwrap_or(0)).collect();
        let g = |i: usize| v.get(i).copied().unwrap_or(0);
        Look {
            female: g(0) == 1,
            hair: g(1) % HAIRS.len() as u8,
            hair_color: g(2) % HAIR_COLORS.len() as u8,
            outfit: g(3) % OUTFITS.len() as u8,
            hat: g(4) % HATS.len() as u8,
            glasses: g(5) == 1,
            accessory: g(6) % ACCESSORIES.len() as u8,
        }
    }

    pub fn to_text(&self) -> String {
        format!(
            "{},{},{},{},{},{},{}",
            self.female as u8, self.hair, self.hair_color, self.outfit, self.hat, self.glasses as u8, self.accessory
        )
    }

    /// A new outfit (and sometimes hair or hat) for changing clothes by itself.
    pub fn shuffled(&self, rng: &mut Rng) -> Self {
        let mut l = *self;
        let pool: &[u8] = if self.female { &[0, 1, 2, 4, 5, 6] } else { &[0, 1, 2, 3, 6] };
        let mut pick = |n: usize| (rng.next_u64() % n as u64) as usize;
        let mut o = pool[pick(pool.len())];
        if o == self.outfit {
            o = pool[(pool.iter().position(|&x| x == o).unwrap_or(0) + 1) % pool.len()];
        }
        l.outfit = o;
        if pick(3) == 0 {
            l.hat = if self.female { [0, 3, 4, 2][pick(4)] } else { [0, 1, 2][pick(3)] };
        }
        if self.female && pick(3) == 0 {
            l.hair = [1, 2][pick(2)];
        }
        l
    }

    /// Pixel rows (14 x 28) of the standing person; `blush` adds rosy cheeks (shy face).
    pub fn rows(&self, blush: bool) -> Vec<Vec<u8>> {
        self.rows_with(blush, false)
    }

    /// Like `rows`, with the eyes shut (blinking, sleeping): short dark lid lines.
    pub fn rows_with(&self, blush: bool, closed: bool) -> Vec<Vec<u8>> {
        let mut g = self.open_rows(blush);
        if closed && !self.glasses && self.accessory != 5 {
            g[5][4] = b'F';
            g[5][9] = b'F';
            for c in [4, 5, 8, 9] {
                g[6][c] = b'K';
            }
        }
        g
    }

    /// Like `rows`, seen from behind: hair over the whole head down to the nape.
    pub fn back_rows(&self) -> Vec<Vec<u8>> {
        let mut g = self.open_rows(false);
        for row in g.iter_mut().take(9).skip(3) {
            let Some(lo) = row.iter().position(|&b| b != b'.') else { continue };
            let hi = row.iter().rposition(|&b| b != b'.').unwrap_or(lo);
            for c in row.iter_mut().take(hi).skip(lo + 1) {
                *c = b'h';
            }
        }
        g
    }

    fn open_rows(&self, blush: bool) -> Vec<Vec<u8>> {
        let mut g: Vec<Vec<u8>> = BASE.iter().map(|r| r.as_bytes().to_vec()).collect();
        let put = |g: &mut Vec<Vec<u8>>, row: usize, col: usize, s: &str| {
            for (i, b) in s.bytes().enumerate() {
                if col + i < 14 && b != b' ' {
                    g[row][col + i] = b;
                }
            }
        };
        match self.hair {
            1 => {
                // Long hair framing the face, down to the shoulders.
                for (r, s) in [
                    (3, "..KhFFFFFFhK.."),
                    (4, "..KhFFFFFFhK.."),
                    (5, "..KhKFFFFKhK.."),
                    (6, "..KhFFFFFFhK.."),
                    (7, "..KhFFPPFFhK.."),
                    (8, "..KhKFFFFKhK.."),
                    (9, "..KhhKFFKhhK.."),
                ] {
                    put(&mut g, r, 0, s);
                }
            }
            2 => {
                for r in 2..7 {
                    g[r][12] = b'h';
                }
            }
            _ => {}
        }
        let skin = |g: &mut Vec<Vec<u8>>, cols: &[usize], rows: std::ops::Range<usize>| {
            for r in rows {
                for &c in cols {
                    g[r][c] = b'F';
                }
            }
        };
        let (top, bottom) = outfit_colors(self.outfit);
        for row in g.iter_mut().take(17).skip(10) {
            for c in row.iter_mut() {
                if *c == b'R' {
                    *c = top;
                }
            }
        }
        for row in g.iter_mut().take(26).skip(17) {
            for c in row.iter_mut() {
                if *c == b'U' {
                    *c = bottom;
                }
            }
        }
        match self.outfit {
            1 => {
                // Sports: stripe, shorts, sneakers.
                put(&mut g, 13, 4, "HHHHHH");
                skin(&mut g, &[4, 5, 8, 9], 21..26);
                put(&mut g, 26, 2, "KHHK  KHHK");
            }
            2 => {
                for r in 11..17 {
                    put(&mut g, r, 6, "WW");
                }
            }
            3 => {
                for r in 11..15 {
                    put(&mut g, r, 6, "rr");
                }
            }
            4 => {
                put(&mut g, 17, 0, ".KKMMMMMMMMKK.");
                put(&mut g, 18, 0, "..KMMMMMMMMK..");
                put(&mut g, 19, 0, ".KMMMMMMMMMMK.");
                put(&mut g, 20, 0, ".KMMHMMMMHMMK.");
                put(&mut g, 21, 0, ".KKKKKKKKKKKK.");
                skin(&mut g, &[4, 5, 8, 9], 22..26);
                put(&mut g, 26, 2, "KRRK  KRRK");
            }
            5 => {
                put(&mut g, 17, 0, ".KKvvvvvvvvKK.");
                for r in 18..24 {
                    put(&mut g, r, 0, if r % 2 == 0 { "..KvvvvvvvvK.." } else { "..KvvvMvvvvK.." });
                }
                put(&mut g, 24, 0, "..KKKKKKKKKK..");
                skin(&mut g, &[4, 5, 8, 9], 25..26);
            }
            6 => {
                put(&mut g, 12, 4, "wwwwww");
                put(&mut g, 14, 4, "wwwwww");
            }
            7 => {
                // Áo dài: the long front panel falls over the white trousers.
                for r in 17..24 {
                    put(&mut g, r, 5, "uuuu");
                }
                put(&mut g, 10, 6, "YY");
            }
            8 => {
                put(&mut g, 10, 2, "tt");
                put(&mut g, 10, 10, "tt");
                put(&mut g, 14, 5, "KKKK");
            }
            9 => {
                // Pajamas with blue dots.
                for (r, c) in [(11, 5), (11, 9), (13, 7), (15, 5), (15, 8), (18, 5), (20, 8), (22, 4), (24, 9)] {
                    g[r][c] = b'B';
                }
            }
            10 => {
                // Checked shirt.
                for (r, row) in g.iter_mut().enumerate().take(17).skip(10) {
                    for (c, px) in row.iter_mut().enumerate() {
                        if *px == b'r' && (r % 3 == 0 || c % 3 == 0) {
                            *px = b'R';
                        }
                    }
                }
            }
            11 => {
                // Puffer jacket: quilted lines and a high collar.
                put(&mut g, 10, 3, "KOOOOOOK");
                put(&mut g, 12, 1, "oo oooooo oo");
                put(&mut g, 14, 1, "oo oooooo oo");
            }
            12 => {
                // Ball gown down to the shoes, with sparkles.
                put(&mut g, 10, 5, "HuuH");
                put(&mut g, 17, 0, ".KKuuuuuuuuKK.");
                for r in 18..26 {
                    put(&mut g, r, 0, if r % 3 == 0 { ".KuuHuuuuHuuK." } else { ".KuuuuuuuuuuK." });
                }
            }
            _ => {}
        }
        match self.hat {
            1 => {
                put(&mut g, 0, 0, "....KKKKKK....");
                put(&mut g, 1, 0, "...KRRRRRRK...");
                put(&mut g, 2, 0, "..KRRRRRRRRKK.");
            }
            2 => {
                put(&mut g, 0, 0, "......KK......");
                put(&mut g, 1, 0, "...KUUUUUUK...");
                put(&mut g, 2, 0, "..KUUUUUUUUK..");
                put(&mut g, 3, 2, "KHHHHHHHHK");
            }
            3 => {
                put(&mut g, 0, 9, "MKM");
                put(&mut g, 1, 9, "MKM");
            }
            4 => put(&mut g, 2, 9, "YY"),
            _ => {}
        }
        match self.hat {
            5 => {
                // Crown on top of the hair.
                put(&mut g, 0, 0, "....Y.YY.Y....");
                put(&mut g, 1, 0, "....YYRYYY....");
            }
            6 => {
                // Brim of the party hat on the hair: its cone is stood on it in every pose frame
                // (see `PARTY_CONE`), above the head, so the body rows stay the same.
                put(&mut g, 0, 0, "    KMMYMMK   ");
            }
            7 => put(&mut g, 2, 3, "PLYMPLYM"),
            8 => {
                // Witch hat: a tall bent cone with a gold band.
                put(&mut g, 0, 0, "........Kv....");
                put(&mut g, 1, 0, "....KvvvvK....");
                put(&mut g, 2, 0, "..KKKYYYKKKK..");
            }
            9 => {
                // Cat ears headband.
                put(&mut g, 0, 0, "   KK    KK   ");
                put(&mut g, 1, 0, "   KPK  KPK   ");
            }
            10 => {
                // Cowboy hat: crown with a dark band on a wide brim.
                put(&mut g, 0, 0, "...KbbbbbbK...");
                put(&mut g, 1, 0, "KbbbbhhhhbbbbK");
            }
            _ => {}
        }
        if self.glasses {
            put(&mut g, 5, 3, "KggKKggK");
        }
        match self.accessory {
            1 => put(&mut g, 11, 5, "YyyY"),
            2 => {
                put(&mut g, 15, 12, "bb");
                put(&mut g, 16, 12, "bb");
            }
            3 => {
                g[7][2] = b'Y';
                g[7][11] = b'Y';
            }
            4 => {
                put(&mut g, 10, 3, "BBUBBUBB");
                put(&mut g, 11, 8, "BU");
                put(&mut g, 12, 8, "UB");
            }
            5 => put(&mut g, 5, 3, "KSSKKSSK"),
            6 => {
                // Backpack straps over the shoulders.
                for r in 10..16 {
                    g[r][4] = b'b';
                    g[r][9] = b'b';
                }
            }
            7 => {
                g[15][1] = b'Y';
                g[15][2] = b'K';
            }
            _ => {}
        }
        if blush {
            let (l, r) = if self.hair == 1 { (4, 9) } else { (3, 10) };
            g[6][l] = b'P';
            g[6][r] = b'P';
        }
        let hc = HAIR_COLORS[self.hair_color as usize % HAIR_COLORS.len()].1;
        for row in g.iter_mut().take(10) {
            for c in row.iter_mut() {
                if *c == b'h' {
                    *c = hc;
                }
            }
        }
        g
    }
}

/// Top and bottom colors of an outfit (palette letters).
pub fn outfit_colors(outfit: u8) -> (u8, u8) {
    match outfit {
        1 => (b'L', b'L'),
        2 => (b'G', b'S'),
        3 => (b'H', b'S'),
        4 => (b'M', b'M'),
        5 => (b'v', b'v'),
        6 => (b'y', b'b'),
        7 => (b'u', b'H'),
        8 => (b't', b'S'),
        9 => (b'p', b'p'),
        10 => (b'r', b'S'),
        11 => (b'O', b'S'),
        12 => (b'u', b'u'),
        _ => (b'R', b'U'),
    }
}

/// The party hat's cone, bottom row last, centered on its brim.
pub const PARTY_CONE: [&str; 3] = ["..H..", ".KMK.", "KYMYK"];

const BASE: [&str; 28] = [
    "....KKKKKK....",
    "...KhhhhhhK...",
    "..KhhhhhhhhK..",
    "..KhFFFFFFhK..",
    "..KFFFFFFFFK..",
    "..KFKFFFFKFK..",
    "..KFFFFFFFFK..",
    "..KFFFPPFFFK..",
    "...KFFFFFFK...",
    "....KKFFKK....",
    "..KKRRRRRRKK..",
    ".KRRRRRRRRRRK.",
    "KRRKRRRRRRKRRK",
    "KRRKRRRRRRKRRK",
    "KRRKRRRRRRKRRK",
    "KFFKRRRRRRKFFK",
    "KFFKRRRRRRKFFK",
    ".KKKUUUUUUKKK.",
    "...KUUUUUUK...",
    "...KUUKKUUK...",
    "...KUUKKUUK...",
    "...KUUKKUUK...",
    "...KUUKKUUK...",
    "...KUUKKUUK...",
    "...KUUKKUUK...",
    "...KUUKKUUK...",
    "..KKKK..KKKK..",
    "..KKKK..KKKK..",
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_look_keeps_the_body_shape() {
        for female in [false, true] {
            for hair in 0..HAIRS.len() as u8 {
                for outfit in 0..OUTFITS.len() as u8 {
                    for hat in 0..HATS.len() as u8 {
                        let l = Look { female, hair, hair_color: 1, outfit, hat, glasses: true, accessory: 2 };
                        let g = l.rows(true);
                        assert_eq!(g.len(), 28);
                        assert!(g.iter().all(|r| r.len() == 14));
                        // The head must stay narrower than the shoulders so the arms are found.
                        for r in g.iter().take(10).skip(2) {
                            assert!(r.iter().filter(|&&c| c != b'.').count() <= 11, "{l:?}");
                        }
                        assert_eq!(Look::parse(&l.to_text()), l);
                    }
                }
            }
        }
    }
}
