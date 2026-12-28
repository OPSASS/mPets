use crate::voxel::Species;
use crate::win::{PetWindow, WinKind};
use crate::world::{Surface, World};

/// Which piece of the pet's own furniture.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Piece {
    /// Where it sleeps: a basket, a kennel, a hutch...
    Home,
    /// Where it climbs and plays: a cat tree, a jumping ramp...
    Gym,
}

impl Piece {
    pub fn name(self, sp: Species) -> &'static str {
        match (self, sp) {
            (Piece::Home, Species::Cat) => "Ổ mèo",
            (Piece::Home, Species::Dog) => "Nhà chó",
            (Piece::Home, Species::Rabbit) => "Chuồng thỏ",
            (Piece::Home, Species::Roach) => "Hộp giấy",
            (Piece::Home, Species::Parrot) => "Lồng vẹt",
            (Piece::Home, Species::Duck) => "Ao vịt",
            (Piece::Home, _) => "Hang đá",
            (Piece::Gym, Species::Cat) => "Trụ leo",
            (Piece::Gym, Species::Dog) => "Bục nhảy",
            (Piece::Gym, Species::Rabbit) => "Lâu đài gỗ",
            (Piece::Gym, Species::Parrot) => "Giá đậu",
            (Piece::Gym, Species::Duck) => "Cầu ao",
            (Piece::Gym, _) => "Cành cây",
        }
    }
}

/// A drawing in dots, ARGB (0 = clear), with the ledges a pet can stand on.
struct Art {
    w: usize,
    h: usize,
    px: Vec<u32>,
    /// Ledges, bottom to top: (left, right, top row) in dots.
    ledges: Vec<(usize, usize, usize)>,
}

impl Art {
    fn new(w: usize, h: usize) -> Self {
        Art { w, h, px: vec![0; w * h], ledges: Vec::new() }
    }

    fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, c: u32) {
        for yy in y.max(0)..(y + h).min(self.h as i32) {
            for xx in x.max(0)..(x + w).min(self.w as i32) {
                self.px[yy as usize * self.w + xx as usize] = c;
            }
        }
    }

    fn dot(&mut self, x: i32, y: i32, c: u32) {
        self.rect(x, y, 1, 1, c);
    }

    /// A filled ellipse inside the box (x, y, w, h).
    fn oval(&mut self, x: i32, y: i32, w: i32, h: i32, c: u32) {
        let (cx, cy, rx, ry) = (x as f32 + w as f32 / 2.0, y as f32 + h as f32 / 2.0, w as f32 / 2.0, h as f32 / 2.0);
        for yy in y..y + h {
            for xx in x..x + w {
                let (dx, dy) = ((xx as f32 + 0.5 - cx) / rx, (yy as f32 + 0.5 - cy) / ry);
                if dx * dx + dy * dy <= 1.0 {
                    self.dot(xx, yy, c);
                }
            }
        }
    }

    /// Dark outline round everything drawn so far.
    fn outline(&mut self) {
        let src = self.px.clone();
        for y in 0..self.h as i32 {
            for x in 0..self.w as i32 {
                if src[y as usize * self.w + x as usize] != 0 {
                    continue;
                }
                let solid = |dx: i32, dy: i32| {
                    let (a, b) = (x + dx, y + dy);
                    a >= 0 && b >= 0 && (a as usize) < self.w && (b as usize) < self.h && src[b as usize * self.w + a as usize] != 0
                };
                if solid(-1, 0) || solid(1, 0) || solid(0, -1) || solid(0, 1) {
                    self.px[y as usize * self.w + x as usize] = INK;
                }
            }
        }
    }

    /// A board to stand on, `y` its top row.
    fn ledge(&mut self, x: i32, y: i32, w: i32, top: u32, side: u32) {
        self.rect(x, y, w, 1, top);
        self.rect(x, y + 1, w, 2, side);
        self.ledges.push((x as usize, (x + w) as usize, y as usize));
    }
}

const INK: u32 = 0xFF2B_2233;
const WOOD: u32 = 0xFFC8_9A5E;
const WOOD_DARK: u32 = 0xFF8B_5A2B;
const CARPET: u32 = 0xFFE8_D8C0;
const CARPET_DARK: u32 = 0xFFC2_A98A;
const SISAL: u32 = 0xFFD9_B77A;
const ROOF: u32 = 0xFFC8_4B3C;
const STONE: u32 = 0xFF9A_A0A6;
const LEAF: u32 = 0xFF5C_B85C;
const HOLE: u32 = 0xFF3A_2A2A;
const CUSHION: u32 = 0xFFFF_8FAB;
const CARD: u32 = 0xFFD8_A866;

fn home_art(sp: Species) -> Art {
    match sp {
        Species::Cat => {
            let mut a = Art::new(28, 10);
            a.oval(0, 1, 28, 9, WOOD);
            a.oval(3, 0, 22, 5, CUSHION);
            for x in (2..26).step_by(3) {
                a.rect(x, 5, 1, 4, WOOD_DARK);
            }
            a.outline();
            a
        }
        Species::Dog => {
            let mut a = Art::new(32, 28);
            for y in 0..12 {
                let half = 3 + y * 13 / 11;
                a.rect(16 - half, y, half * 2, 1, ROOF);
            }
            a.rect(4, 12, 24, 16, WOOD);
            for y in (14..28).step_by(4) {
                a.rect(4, y, 24, 1, WOOD_DARK);
            }
            a.oval(10, 15, 12, 10, HOLE);
            a.rect(10, 20, 12, 8, HOLE);
            a.rect(12, 12, 8, 3, 0xFFFF_F3E3);
            a.outline();
            a
        }
        Species::Rabbit => {
            let mut a = Art::new(34, 22);
            a.rect(0, 0, 34, 4, ROOF);
            a.rect(2, 4, 30, 18, WOOD);
            a.rect(4, 6, 16, 12, 0xFFFF_F3E3);
            for x in (4..20).step_by(3) {
                a.rect(x, 6, 1, 12, STONE);
            }
            for y in (6..18).step_by(3) {
                a.rect(4, y, 16, 1, STONE);
            }
            a.rect(22, 8, 8, 14, HOLE);
            a.rect(2, 19, 30, 3, 0xFFE8_C25A);
            a.outline();
            a
        }
        Species::Roach => {
            let mut a = Art::new(24, 14);
            a.rect(0, 3, 24, 11, CARD);
            a.rect(-1, 1, 7, 3, CARD);
            a.rect(18, 1, 7, 3, CARD);
            a.rect(10, 3, 4, 11, 0xFFE8_D8C0);
            a.rect(8, 8, 8, 6, HOLE);
            a.outline();
            a
        }
        Species::Parrot => {
            // A domed cage with its door wide open in front.
            let mut a = Art::new(34, 38);
            let brass = 0xFFE8_C25A;
            a.rect(16, 0, 2, 3, brass);
            a.oval(1, 2, 32, 18, brass);
            a.oval(3, 4, 28, 14, 0);
            a.rect(1, 11, 32, 23, 0);
            for x in (1..33).step_by(4) {
                if !(9..25).contains(&x) {
                    a.rect(x, 9, 1, 26, brass);
                } else {
                    a.rect(x, 9, 1, 6, brass);
                }
            }
            a.rect(1, 9, 32, 1, brass);
            a.rect(9, 15, 16, 1, brass);
            a.rect(0, 34, 34, 4, ROOF);
            a.outline();
            a
        }
        Species::Duck => {
            // A small pond with reeds, a lily pad and stones round the edge.
            let mut a = Art::new(38, 18);
            a.oval(0, 8, 38, 10, STONE);
            a.oval(2, 9, 34, 7, 0xFF5A_A9E6);
            a.rect(8, 11, 7, 1, 0xFF9A_D8FF);
            a.rect(18, 14, 8, 1, 0xFF9A_D8FF);
            a.oval(22, 10, 7, 3, LEAF);
            a.dot(25, 10, CUSHION);
            for (x, y) in [(30, 3), (32, 0), (34, 5)] {
                a.rect(x, y, 1, 13 - y, LEAF);
                a.rect(x, y, 2, 4, WOOD_DARK);
            }
            a.outline();
            a
        }
        _ => {
            let mut a = Art::new(30, 14);
            a.oval(0, 0, 30, 24, STONE);
            a.oval(4, 2, 10, 6, 0xFFB8_BEC6);
            a.oval(10, 6, 12, 14, HOLE);
            a.rect(24, 9, 2, 5, LEAF);
            a.rect(26, 7, 2, 7, LEAF);
            a.outline();
            a
        }
    }
}

fn gym_art(sp: Species) -> Art {
    match sp {
        Species::Cat => {
            let mut a = Art::new(36, 62);
            a.rect(15, 6, 6, 54, SISAL);
            for y in (8..58).step_by(3) {
                a.rect(15, y, 6, 1, WOOD);
            }
            a.rect(0, 59, 36, 3, CARPET_DARK);
            a.ledge(0, 42, 17, CARPET, CARPET_DARK);
            a.ledge(19, 26, 17, CARPET, CARPET_DARK);
            // A ball on a string under the middle ledge.
            a.rect(30, 29, 1, 6, INK);
            a.oval(28, 35, 5, 5, ROOF);
            a.ledge(7, 8, 22, CARPET, CARPET_DARK);
            a.rect(7, 5, 2, 3, CARPET_DARK);
            a.rect(27, 5, 2, 3, CARPET_DARK);
            a.outline();
            a
        }
        Species::Dog => {
            let mut a = Art::new(48, 26);
            a.rect(0, 21, 14, 5, WOOD_DARK);
            a.ledge(0, 18, 14, 0xFFFF_B703, 0xFFD9_803A);
            for x in 14..22 {
                let y = 18 - (x - 14);
                a.rect(x, y, 1, 26 - y, WOOD);
                if x % 3 == 0 {
                    a.rect(x, y, 1, 1, WOOD_DARK);
                }
            }
            a.rect(24, 13, 3, 13, WOOD_DARK);
            a.rect(42, 13, 3, 13, WOOD_DARK);
            a.ledge(22, 10, 26, 0xFF5A_A9E6, 0xFF3A_6FA8);
            a.oval(30, 18, 6, 6, 0xFFFF_B703);
            a.outline();
            a
        }
        Species::Rabbit => {
            let mut a = Art::new(38, 32);
            a.rect(0, 16, 38, 16, WOOD);
            a.oval(5, 22, 8, 10, HOLE);
            a.rect(5, 27, 8, 5, HOLE);
            a.oval(24, 22, 8, 10, HOLE);
            a.rect(24, 27, 8, 5, HOLE);
            a.ledge(0, 14, 9, WOOD, WOOD_DARK);
            a.rect(9, 4, 20, 12, WOOD);
            a.oval(15, 7, 8, 9, HOLE);
            a.ledge(8, 2, 22, WOOD, WOOD_DARK);
            a.outline();
            a
        }
        Species::Parrot => {
            // A perch stand: a low perch, a high one, a ring and beads to play with.
            let mut a = Art::new(40, 44);
            a.rect(8, 40, 24, 4, WOOD_DARK);
            a.rect(19, 6, 3, 34, WOOD);
            a.ledge(2, 24, 17, WOOD, WOOD_DARK);
            a.ledge(8, 6, 28, WOOD, WOOD_DARK);
            a.rect(33, 8, 1, 6, INK);
            a.oval(29, 14, 9, 9, 0xFF5A_A9E6);
            a.oval(31, 16, 5, 5, 0);
            for (i, c) in [ROOF, 0xFFFF_B703, LEAF, 0xFF5A_A9E6].into_iter().enumerate() {
                a.rect(5, 26 + i as i32 * 2, 2, 2, c);
            }
            a.outline();
            a
        }
        Species::Duck => {
            // A little jetty in two steps, water under it.
            let mut a = Art::new(44, 26);
            a.rect(0, 22, 44, 4, 0xFF5A_A9E6);
            a.rect(4, 23, 8, 1, 0xFF9A_D8FF);
            a.rect(26, 24, 9, 1, 0xFF9A_D8FF);
            for x in [2, 14, 23, 39] {
                a.rect(x, if x < 20 { 17 } else { 8 }, 3, 17, WOOD_DARK);
            }
            a.ledge(0, 15, 18, WOOD, WOOD_DARK);
            a.ledge(20, 6, 24, WOOD, WOOD_DARK);
            a.outline();
            a
        }
        _ => {
            let mut a = Art::new(42, 32);
            a.rect(0, 27, 42, 5, WOOD_DARK);
            for i in 0..20 {
                a.rect(8 + i, 26 - i, 3, 2, WOOD);
            }
            a.ledge(24, 12, 17, WOOD, WOOD_DARK);
            for i in 0..10 {
                a.rect(12 - i / 2, 14 - i, 2, 2, WOOD);
            }
            a.ledge(2, 4, 15, WOOD, WOOD_DARK);
            a.rect(36, 8, 2, 4, LEAF);
            a.rect(4, 1, 2, 3, LEAF);
            a.outline();
            a
        }
    }
}

/// One piece standing on the desktop, as its own window under the pet.
pub struct Furniture {
    pub piece: Piece,
    win: PetWindow,
    /// Screen position of its bottom centre (where it stands).
    pub at: (i32, i32),
    size: (i32, i32),
    /// Screen px per dot it was drawn at, and for which animal.
    s: i32,
    sp: Species,
    ledges: Vec<(usize, usize, usize)>,
    /// While dragged: where it was grabbed from its bottom centre, and whether it moved yet.
    grab: Option<((i32, i32), bool)>,
}

impl Furniture {
    /// Drawn for species `sp` at `s` screen px per dot, standing at `at`.
    pub fn new(piece: Piece, sp: Species, s: f32, at: (i32, i32)) -> Self {
        let art = match piece {
            Piece::Home => home_art(sp),
            Piece::Gym => gym_art(sp),
        };
        let s = (s.round() as i32).max(1);
        let (w, h) = (art.w as i32 * s, art.h as i32 * s);
        let mut win = PetWindow::create(WinKind::Pet);
        win.resize(w, h);
        let buf = win.buffer();
        for y in 0..h as usize {
            for x in 0..w as usize {
                buf[y * w as usize + x] = art.px[(y / s as usize) * art.w + x / s as usize];
            }
        }
        let mut f = Furniture { piece, win, at, size: (w, h), s, sp, ledges: art.ledges, grab: None };
        f.show();
        f
    }

    fn show(&mut self) {
        let (x, y) = self.top_left();
        self.win.present(x, y);
    }

    fn top_left(&self) -> (i32, i32) {
        (self.at.0 - self.size.0 / 2, self.at.1 - self.size.1)
    }

    pub fn hwnd(&self) -> usize {
        self.win.hwnd as usize
    }

    pub fn raise(&self) {
        self.win.keep_on_top();
    }

    /// The ledges as standing surfaces, bottom to top.
    pub fn surfaces(&self) -> Vec<Surface> {
        let (x0, y0) = self.top_left();
        self.ledges
            .iter()
            .map(|&(l, r, top)| Surface { hwnd: self.hwnd(), left: x0 + l as i32 * self.s, right: x0 + r as i32 * self.s, y: y0 + top as i32 * self.s })
            .collect()
    }

    /// The unseen ledge at its foot while it stands in mid-air.
    pub fn base(&self, world: &World) -> Option<Surface> {
        let (x, y) = (self.at.0 as f32, self.at.1 as f32);
        (!self.dragged() && !world.solid_at(x, y)).then(|| crate::props::pin(x, y, self.size.0 as f32 / 2.0 + 60.0))
    }

    /// Mouse on the piece: dragged along, and left standing where it is let go. Returns
    /// true for a click that did not move it.
    pub fn event(&mut self, down: bool, up: bool, c: (f32, f32), world: &World) -> bool {
        let c = (c.0 as i32, c.1 as i32);
        if down {
            self.grab = Some(((c.0 - self.at.0, c.1 - self.at.1), false));
            return false;
        }
        let Some((off, moved)) = self.grab else { return false };
        let to = (c.0 - off.0, c.1 - off.1);
        let moved = moved || (to.0 - self.at.0).abs() + (to.1 - self.at.1).abs() > 4;
        if up {
            self.grab = None;
            if !moved {
                return true;
            }
            self.at = keep_on_screen(world, to, self.size);
            self.show();
            return false;
        }
        if moved {
            self.at = to;
            self.grab = Some((off, true));
            self.win.move_to(self.at.0 - self.size.0 / 2, self.at.1 - self.size.1);
        }
        false
    }

    /// Already drawn for this species at this size.
    pub fn drawn_for(&self, sp: Species, s: f32) -> bool {
        self.sp == sp && self.s == (s.round() as i32).max(1)
    }

    pub fn dragged(&self) -> bool {
        self.grab.is_some_and(|g| g.1)
    }
}

/// `at` (bottom centre of a piece of `size`), moved only as far as it takes to keep the piece on
/// the screen it was let go on.
fn keep_on_screen(world: &World, at: (i32, i32), size: (i32, i32)) -> (i32, i32) {
    let Some(a) = world.monitor_at(at.0, at.1 - size.1 / 2).map(|m| m.work) else { return at };
    let half = size.0 / 2;
    (at.0.clamp(a.left + half, (a.right - half).max(a.left + half)), at.1.clamp(a.top + size.1, a.bottom.max(a.top + size.1)))
}

/// Where a new piece at `at` comes to stand: on the bottom edge of the screen under it.
pub fn settle(world: &World, at: (i32, i32)) -> (i32, i32) {
    let floor = world.floor_at(at.0 as f32).or_else(|| world.surfaces.iter().find(|s| s.hwnd == 0).copied());
    floor.map_or(at, |f| (at.0.clamp(f.left + 20, f.right - 20), f.y))
}

/// Ledges of a set of pieces, as `(x, y)` spots to stand on, bottom to top.
pub fn spots(f: &Furniture) -> Vec<(f32, f32)> {
    f.surfaces().iter().map(|s| ((s.left + s.right) as f32 / 2.0, s.y as f32)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_species_has_a_home_and_a_gym_with_ledges_going_up() {
        for sp in Species::ALL {
            let h = home_art(sp);
            assert!(h.px.iter().any(|&p| p != 0), "{sp:?} home");
            let g = gym_art(sp);
            assert!(g.ledges.len() >= 2, "{sp:?} gym has ledges");
            assert!(g.ledges.windows(2).all(|w| w[1].2 < w[0].2), "{sp:?} ledges go up");
            assert!(g.ledges.iter().all(|l| l.1 - l.0 >= 9), "{sp:?} ledges are wide enough");
        }
    }

    /// Writes every species' home and play tower side by side to furniture.png for a look.
    #[test]
    #[ignore]
    fn furniture_sheet() {
        let arts: Vec<Art> = Species::ALL.iter().flat_map(|&sp| [home_art(sp), gym_art(sp)]).collect();
        let k = 4;
        let cw = arts.iter().map(|a| a.w).max().unwrap_or(1) + 4;
        let ch = arts.iter().map(|a| a.h).max().unwrap_or(1) + 4;
        let mut img = image::RgbaImage::from_pixel((cw * arts.len() * k) as u32, (ch * k) as u32, image::Rgba([225, 228, 235, 255]));
        for (i, a) in arts.iter().enumerate() {
            let (ox, oy) = (i * cw + 2, ch - 2 - a.h);
            for y in 0..a.h {
                for x in 0..a.w {
                    let p = a.px[y * a.w + x];
                    if p >> 24 == 0 {
                        continue;
                    }
                    let c = image::Rgba([(p >> 16) as u8, (p >> 8) as u8, p as u8, 255]);
                    for dy in 0..k {
                        for dx in 0..k {
                            img.put_pixel(((ox + x) * k + dx) as u32, ((oy + y) * k + dy) as u32, c);
                        }
                    }
                }
            }
        }
        img.save("furniture.png").unwrap();
    }
}
