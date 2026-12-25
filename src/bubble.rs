use std::f32::consts::PI;

use crate::win::RECT;

use crate::win::HFONT;

use crate::character::{blit_rows, rows_size};
use crate::win::{self, EvKind, PetWindow, WinKind};

pub const ICON_BATH: &[&str] = &[".B..B..B...", "..B..B..B..", "KKKKKKKKKKK", "KWWWWWWWWWK", ".KWWWWWWWK.", "..KK...KK.."];
pub const ICON_GEAR: &[&str] = &[
    "...KKK...", ".KKGGGKK.", ".KGGGGGK.", "KGGGKGGGK", "KGGK.KGGK", "KGGGKGGGK", ".KGGGGGK.", ".KKGGGKK.", "...KKK...",
];

pub const ICON_BACK: &[&str] = &["...K.....", "..KK.....", ".KHKKKKK.", "KHHHHHHHK", ".KHKKKKK.", "..KK.....", "...K....."];
pub const ICON_CARE: &[&str] = &[".KK.KK.", "KRRKRRK", "KRHRRRK", "KRRRRRK", ".KRRRK.", "..KRK..", "...K..."];
pub const ICON_TALK: &[&str] = &[".KKKKKKKK.", "KHHHHHHHHK", "KHKHKHKHHK", "KHHHHHHHHK", ".KKHKKKKK.", "..KK......", "..K......."];
/// A handheld game console: the pet playing games on its own.
pub const ICON_HANDHELD: &[&str] = &[".KKKKKKK.", "KHHHHHHHK", "KHuuuuuHK", "KHuuuuuHK", "KHuuuuuHK", "KHHHHHHHK", "KHKHHHRHK", "KHHHHHHHK", ".KKKKKKK."];
pub const ICON_MOVIE: &[&str] = &["KKKKKKKKKKK", "KHKHKHKHKHK", "KKKKKKKKKKK", "KRRRRRRRRRK", "KRRRHHRRRRK", "KRRRHHHRRRK", "KRRRHHRRRRK", "KRRRRRRRRRK", "KKKKKKKKKKK"];
pub const ICON_STAR: &[&str] = &["....K....", "...KYK...", "KKKKYKKKK", "KYYYYYYYK", ".KYYYYYK.", "..KYYYK..", ".KYYKYYK.", ".KKK.KKK."];
pub const ICON_MIRROR: &[&str] = &["..KKKKK..", ".KuuuuuK.", "KuHuuuuuK", "KuuHuuuuK", "KuuuuuuuK", ".KuuuuuK.", "..KKKKK..", "....K....", "..KKKKK.."];
pub const ICON_BED: &[&str] = &["K..........", "K.....HHHK.", "KvvvvvvvvvK", "KvMvvMvvvvK", "KKKKKKKKKKK", "K.........K"];
pub const ICON_DUMBBELL: &[&str] = &["KK.......KK", "KKK.....KKK", "KKKGGGGGKKK", "KKK.....KKK", "KK.......KK"];
pub const ICON_PAD: &[&str] = &[".KKKKKKKK.", "KgkggggRgK", "KkkkggRgBK", "KgkggggBgK", ".KK....KK."];
/// One icon per `Exercise::ALL` entry: yoga, run, rope, weights, squat, stretch, aerobic, bike.
pub const ICON_EXERCISE: [&[&str]; 8] = [
    &["...K...", "K.KKK.K", ".KKKKK.", "...K...", "..K.K..", "ttttttt"],
    &["...KK...", "..KRRK..", "..KRRRKK", ".KRRRRRK", ".KKKKKKK"],
    &[".K.....K.", "K.......K", "K.......K", ".K.....K.", "..KKKKK.."],
    &["KK.......KK", "KKK.....KKK", "KKKGGGGGKKK", "KKK.....KKK", "KK.......KK"],
    &["..KKK..", "..KKK..", "K..K..K", ".KKKKK.", ".K...K.", "KK...KK"],
    &["K..K..K", ".K.K.K.", "..KKK..", "...K...", "..K.K..", ".K...K."],
    &["...UU", "...U.U", "...U..", ".UUU..", "UUUU..", ".UU..."],
    &[".KKK...KKK.", "K...K.K...K", "K...KKK...K", ".KKK...KKK."],
];

pub enum Icon {
    Rows(&'static [&'static str]),
    Pixels(usize, usize, Vec<u32>),
}

/// One pet stat shown as a rounded progress arc around the pet.
pub struct Stat {
    /// 0..1
    pub value: f32,
    pub color: u32,
    /// Small picture riding on the tip of the filled part, telling which stat this is.
    pub icon: &'static [&'static str],
}

/// Stat icons: food, cleanliness, mood, affection.
pub const STAT_FOOD: &[&str] = &["..KKK.K", ".KOOOKK", "KOHOOOK", ".KOOOKK", "..KKK.K"];
pub const STAT_CLEAN: &[&str] = &["...K...", "..KBK..", ".KBBBK.", "KBHBBBK", "KBHBBBK", ".KBBBK.", "..KKK.."];
pub const STAT_MOOD: &[&str] = &[".KKKKK.", "KYYYYYK", "KYKYKYK", "KYYYYYK", "KYKKKYK", "KYYYYYK", ".KKKKK."];
pub const STAT_LOVE: &[&str] = &[".KK.KK.", "KRRKRRK", "KRHRRRK", "KRRRRRK", ".KRRRK.", "..KRK..", "...K..."];

/// Two friends: the LAN interaction group.
pub const ICON_FRIENDS: &[&str] = &[".KKK...KKK.", "KHHHK.KHHHK", "KHKHK.KHKHK", "KHHHK.KHHHK", ".KKK...KKK.", "..K.....K..", ".KHK...KHK.", "KHHHK.KHHHK", "KHHHK.KHHHK"];
/// Prank icons: a cursor, scratch marks, a running paw.
pub const ICON_CURSOR: &[&str] = &["K.......", "KK......", "KHK.....", "KHHK....", "KHHHK...", "KHHHHK..", "KHHHHHK.", "KHHKKKKK", "KHK.KHK.", "KK..KHK.", "K....KHK", ".....KK."];
pub const ICON_SCRATCH: &[&str] = &["K...K...K", ".K...K...K", "..K...K...", "...K...K..", "....K...K.", ".....K...K"];
pub const ICON_HAND: &[&str] = &[
    "...K.K.K.K.",
    "..KHKHKHKHK",
    "..KHKHKHKHK",
    "K.KHHHHHHHK",
    "KHKHHHHHHHK",
    ".KHHHHHHHHK",
    "..KHHHHHHK.",
    "...KHHHHK..",
    "...KKKKKK..",
];
pub const ICON_HI: &[&str] = &[
    "...KKK...",
    "..KHKHKK.",
    "..KHKHKHK",
    "..KHKHKHK",
    "K.KHHHHHK",
    "KHKHHHHHK",
    ".KHHHHHHK",
    "..KHHHHK.",
    "..KKKKKK.",
];
pub const ICON_FIST: &[&str] = &[
    ".KKKKKKK.",
    "KHKHKHKHK",
    "KHKHKHKHK",
    "KKKKKKHHK",
    "KHHHHHKHK",
    ".KKKKKHHK",
    "..KHHHHK.",
    "..KHHHHK.",
    "..KKKKKK.",
];
pub const ICON_POINT: &[&str] = &[
    "...KK....",
    "...KHK...",
    "...KHK...",
    "...KHKKK.",
    ".KKKHKHKK",
    "KHHKHKHKK",
    "KHHHHHHHK",
    ".KHHHHHK.",
    "..KKKKK..",
];
pub const ICON_SHUSH: &[&str] = &[
    "..KK.....",
    ".KHK..K..",
    ".KHK.KHK.",
    ".KHKKKHK.",
    "KKHKHKHKK",
    "KHHHHHHHK",
    "KHHHHHHHK",
    ".KHHHHHK.",
    "..KKKKK..",
];
pub const ICON_FOOT: &[&str] = &[
    ".KK.K.K..",
    "KHHKHKHK.",
    "KHHKHKHKK",
    ".KKHHHHHK",
    ".KHHHHHHK",
    ".KHHHHHK.",
    "..KHHHHK.",
    "..KHHHHK.",
    "...KKKK..",
];
pub const ICON_FLEX: &[&str] = &[
    "......KK.",
    ".....KHHK",
    ".....KHHK",
    "..KK.KHK.",
    ".KHHKKHK.",
    "KHHHHHHK.",
    "KHHHHHHK.",
    ".KHHHHK..",
    "..KKKK...",
];
pub const ICON_YOU: &[&str] = &[
    "..KKK....",
    ".KHHHK...",
    ".KHWHKKK.",
    ".KHHHKHKK",
    "KKKKKHKHK",
    "KHHHHHHHK",
    "KHHHHHHHK",
    ".KHHHHHK.",
    "..KKKKK..",
];
pub const ICON_SNAP: &[&str] = &[
    ".K.K..R.R",
    "KHKHK.RRR",
    ".KHK...R.",
    ".KHKKK...",
    "KHHKHKK..",
    "KHHHHHHK.",
    "KHHHHHHK.",
    ".KHHHHK..",
    "..KKKK...",
];
pub const ICON_OK: &[&str] = &[
    "....K.K..",
    ".KK.KHKHK",
    "KHHKKHKHK",
    "KH.HKHKHK",
    "KHHHHHHHK",
    ".KHHHHHHK",
    ".KHHHHHK.",
    "..KHHHHK.",
    "..KKKKK..",
];
pub const ICON_LIKE: &[&str] = &[
    "...KK....",
    "..KHK....",
    "..KHK....",
    ".KHHKKKK.",
    "KHHHHHHHK",
    "KHHHHKKKK",
    "KHHHHHHHK",
    "KHHHHKKKK",
    ".KKKKKKK.",
];
pub const ICON_DISLIKE: &[&str] = &[
    ".KKKKKKK.",
    "KHHHHKKKK",
    "KHHHHHHHK",
    "KHHHHKKKK",
    "KHHHHHHHK",
    ".KHHKKKK.",
    "..KHK....",
    "..KHK....",
    "...KK....",
];
pub const ICON_BACKHAND: &[&str] = &[
    "...KKK...",
    ".KKHKHK..",
    "KHKHKHK..",
    "KHKHKHK..",
    "KHHHHHK.K",
    "KHHHHHKHK",
    "KHHHHHHK.",
    ".KHHHHK..",
    ".KKKKKK..",
];
pub const ICON_BUMP: &[&str] = &[
    "K.......K",
    ".KKKKKKK.",
    "KHKHKHKHK",
    "KHKHKHKHK",
    "KHHHHHHHK",
    "KKKKKKHHK",
    "KHHHHHHHK",
    ".KHHHHHK.",
    "..KKKKK..",
];
pub const ICON_HEARTS: &[&str] = &[
    ".KKK.KKK.",
    "KHHHKHHHK",
    "KHK.K.KHK",
    "KHK...KHK",
    "KHHK.KHHK",
    "KHHHKHHHK",
    "KHHHHHHHK",
    "KHHHKHHHK",
    ".KKK.KKK.",
];
pub const ICON_PEACE: &[&str] = &[
    "..K...K..",
    ".KHK.KHK.",
    ".KHK.KHK.",
    "..KHKHK..",
    ".KKHHHKK.",
    "KHKKKKHHK",
    "KHHHHHHHK",
    ".KHHHHHK.",
    "..KKKKK..",
];
pub const ICON_FLOWER: &[&str] = &[
    "...RRR...",
    "..RRRRR..",
    ".RRRYRRR.",
    "..RRRRR..",
    "...RRR...",
    "....L....",
    ".LL.L....",
    "..LLL.LL.",
    "....LLL..",
    "....L....",
];
pub const ICON_CALM: &[&str] = &["....P....", "...PMP...", ".P.PMP.P.", "PMPPMPPMP", ".PMMMMMP.", "..lllll.."];
pub const ICON_PRAY: &[&str] = &["...KK...", "..KFFK..", "..KFFK..", ".KFFFFK.", ".KFFFFK.", "KFFKKFFK", "KKK..KKK"];
pub const ICON_MEDITATE: &[&str] = &["...KKK...", "..KFFFK..", "...KKK...", "..KBBBK..", ".KBBBBBK.", "KFKBBBKFK", "KKKKKKKKK"];
pub const ICON_MO: &[&str] = &["......KK", "..KKKKKb", ".KeeeeKb", "KeeKKeeK", "KeeeeeeK", ".KKKKKK."];
pub const ICON_SUNRISE: &[&str] = &["....Y....", ".Y..Y..Y.", "...YYY...", "Y.YYYYY.Y", "OOOOOOOOO", "lllllllll"];
pub const ICON_SEA: &[&str] = &["......Y..", ".....YYY.", "......Y..", "BB...BB..", "uBB.uBB.u", "uuuuuuuuu", "nnnnnnnnn"];
pub const ICON_NOEL: &[&str] = &["....Y....", "...lll...", "..llRll..", "...lll...", "..lYlll..", ".lllllBl.", "lllRlllll", "....b...."];
pub const ICON_PAW: &[&str] = &[".K..K.", "KKKKKK", ".KKKK.", "KKKKKK", "KKKKKK", ".KKKK."];

/// A paw reaching up for the mouse pointer.
pub const ICON_REACH: &[&str] = &["K..........", "KK....K.K..", "KHK..KWKWK.", "KHHK.KWWWWK", "KHHHKKWWWWK", "KHHKK.KWWK.", "KK.K..KOOK.", "......KOOK.", "......KOOK.", "......KOOK."];

/// A jigsaw piece, and the piece counts of `puzzle::SIZES`.
pub const ICON_PUZZLE: &[&str] = &["...KKK.....", "..KuBBK....", "..KBBBK....", "KKKKBKKK...", "KuBBBBBKKK.", "KKKBBBBKBBK", "..KBBBBBBBK", "KKKBBBBKBBK", "KBBBBBBKKK.", "KBBBBBBK...", "KKKKKKKK..."];
pub const ICON_PIECES: [&[&str]; 4] = [
    &[".K..KKK", "KK....K", ".K..KKK", ".K..K..", "KKK.KKK"],
    &["KKK.K.K", "..K.K.K", "KKK.KKK", "K.....K", "KKK...K"],
    &["K.K.KKK", "K.K.K.K", "KKK.KKK", "..K.K.K", "..K.KKK"],
    &["KKK.KKK", "K.K.K..", "KKK.KKK", "..K.K.K", "KKK.KKK"],
];

pub const ICON_PENCIL: &[&str] = &[".......KK..", "......KRRK.", ".....KORRRK", "....KOOORK.", "...KOOOOK..", "..KOOOOK...", ".KFOOOK....", ".KFFOK.....", "KKFFK......", "KKKK...uuuu", "....uuuu..."];

/// A fish tank.
pub const ICON_TANK: &[&str] = &["KKKKKKKKKKK", "KHuuuuuuuHK", "KuuuuuuuuuK", "KuOuuOOuuuK", "KuOOOOKOuuK", "KuOuuOOuulK", "KuuuuuuuluK", "KuluuuuuluK", "KyylyyyylyK", "KKKKKKKKKKK"];

/// Room bar icons: create, join, leave.
pub const ICON_CREATE: &[&str] = &["...KKK...", "...KHK...", "...KHK...", "KKKKHKKKK", "KHHHHHHHK", "KKKKHKKKK", "...KHK...", "...KHK...", "...KKK..."];
pub const ICON_JOIN: &[&str] = &["....K....", "....KK...", "KKKKKHK..", "KHHHHHHK.", "KHHHHHHHK", "KHHHHHHK.", "KKKKKHK..", "....KK...", "....K...."];
pub const ICON_LEAVE: &[&str] = &["KK.....KK", "KHK...KHK", ".KHK.KHK.", "..KHKHK..", "...KHK...", "..KHKHK..", ".KHK.KHK.", "KHK...KHK", "KK.....KK"];

/// Filled triangle, antialiased by 2x2 supersampling.
pub(crate) fn triangle(buf: &mut [u32], w: usize, h: usize, t: [(f32, f32); 3], color: u32) {
    let side = |p: (f32, f32), a: (f32, f32), b: (f32, f32)| (b.0 - a.0) * (p.1 - a.1) - (b.1 - a.1) * (p.0 - a.0);
    let inside = |p: (f32, f32)| {
        let (d0, d1, d2) = (side(p, t[0], t[1]), side(p, t[1], t[2]), side(p, t[2], t[0]));
        (d0 >= 0.0 && d1 >= 0.0 && d2 >= 0.0) || (d0 <= 0.0 && d1 <= 0.0 && d2 <= 0.0)
    };
    let (x0, x1) = (t.iter().map(|p| p.0).fold(f32::MAX, f32::min) as i32, t.iter().map(|p| p.0).fold(f32::MIN, f32::max).ceil() as i32);
    let (y0, y1) = (t.iter().map(|p| p.1).fold(f32::MAX, f32::min) as i32, t.iter().map(|p| p.1).fold(f32::MIN, f32::max).ceil() as i32);
    for y in y0.max(0)..=y1.min(h as i32 - 1) {
        for x in x0.max(0)..=x1.min(w as i32 - 1) {
            let n = [(0.25, 0.25), (0.75, 0.25), (0.25, 0.75), (0.75, 0.75)].iter().filter(|(ox, oy)| inside((x as f32 + ox, y as f32 + oy))).count();
            if n > 0 {
                blend(&mut buf[y as usize * w + x as usize], color, n as f32 / 4.0);
            }
        }
    }
}

/// Longest name the bar takes, in characters.
pub const NAME_LEN: usize = 16;

/// Name bar icons: accept, roll another suggestion.
pub const ICON_CHECK: &[&str] = &["........KK", ".......KHK", "......KHK.", "KK...KHK..", "KHK.KHK...", ".KHKHK....", "..KHK.....", "...K......"];
pub const ICON_DICE: &[&str] = &["KKKKKKKKK", "KHHHHHHHK", "KHKHHHKHK", "KHHHHHHHK", "KHHHKHHHK", "KHHHHHHHK", "KHKHHHKHK", "KHHHHHHHK", "KKKKKKKKK"];

/// A strip under the bubbles: an optional text field (or a line of info) and icon buttons.
pub struct Bar {
    /// Typing field with this hint, or None for a read-only info line.
    pub hint: Option<&'static str>,
    pub info: String,
    /// Clicking the read-only info line gives this id.
    pub tap: Option<u32>,
    /// (id, icon, color)
    pub buttons: Vec<(u32, &'static [&'static str], u32)>,
    /// The field takes a name: any letters, capitals and accents kept.
    pub name: bool,
}

pub struct BubbleItem {
    pub id: u32,
    pub icon: Icon,
    pub enabled: bool,
    pub color: u32,
}

/// A bubble of a `Panel`: `tip` shows on hover, `label` (a price, a name) always.
pub struct PanelItem {
    pub id: u32,
    pub icon: Icon,
    pub enabled: bool,
    pub color: u32,
    pub tip: String,
    pub label: String,
}

/// Bubbles round a point of the screen, with an info card beside them. The first line of the
/// card is its title.
pub struct Panel {
    pub items: Vec<PanelItem>,
    pub stats: Vec<Stat>,
    pub card: Vec<String>,
    /// Docked to a thing: this many of the items go along its top edge, the rest along the
    /// bottom one.
    pub split: usize,
}

struct Laid {
    item: BubbleItem,
    /// Final center, relative to the menu center.
    dx: f32,
    dy: f32,
    icon: (usize, usize, Vec<u32>),
    hover: f32,
}

/// Radial menu of bubbles that pop out around the pet.
pub struct BubbleMenu {
    win: PetWindow,
    items: Vec<Laid>,
    stats: Vec<Stat>,
    stat_icons: Vec<(usize, usize, Vec<u32>)>,
    /// Radius of the innermost stat arc, arc thickness, gap between arcs.
    bars: (f32, f32, f32),
    /// Menu center in window coordinates.
    cx: f32,
    cy: f32,
    r: f32,
    k: f32,
    t: f32,
    closing: Option<f32>,
    hovered: Option<usize>,
    dirty: bool,
    bar: Option<Bar>,
    /// Bar rectangle (window coordinates), text field rectangle and button centers.
    bar_rect: (f32, f32, f32, f32),
    field: (f32, f32, f32, f32),
    bar_buttons: Vec<(f32, f32)>,
    bar_icons: Vec<(usize, usize, Vec<u32>)>,
    hovered_bar: Option<usize>,
    /// Text typed in the bar's field.
    pub text: String,
    font: HFONT,
    /// What each bubble and bar button does, shown after resting the cursor on it.
    tips: Vec<String>,
    bar_tips: Vec<String>,
    /// Small text on each bubble.
    labels: Vec<String>,
    small: HFONT,
    card: Option<PetWindow>,
    /// Set when the items lie in strips along the edges of something instead of a ring.
    dock: Option<Dock>,
    /// The bubble (false) or bar button (true) under the cursor and how long it has been there.
    tip_on: Option<(bool, usize)>,
    tip_t: f32,
    tip_win: Option<PetWindow>,
    area: RECT,
}

const OPEN_TIME: f32 = 0.28;
/// Seconds the cursor rests on a button before its tooltip shows.
const TIP_DELAY: f32 = 0.5;
/// How often a showing tooltip puts itself back on top of everything (s).
const TIP_RAISE: f32 = 0.25;
/// Stat arcs form a half ring over the pet's head (left to right).
const ARC_FROM: f32 = 180.0;
const ARC_TO: f32 = 360.0;
const STAGGER: f32 = 0.03;
const CLOSE_TIME: f32 = 0.14;

/// Strips of buttons along the edges of a thing, with a box of information. Rectangles are
/// (left, top, width, height) in the menu's window.
struct Dock {
    strips: Vec<(f32, f32, f32, f32)>,
    info: (f32, f32, f32, f32),
    lines: Vec<(String, i32)>,
    title: HFONT,
    /// Size of a button.
    tile: (f32, f32),
}

/// Width of a gauge in the box of information, and the height of its row.
const GAUGE: (f32, f32) = (74.0, 20.0);

impl Drop for Dock {
    fn drop(&mut self) {
        win::delete_font(self.title);
    }
}

impl Drop for BubbleMenu {
    fn drop(&mut self) {
        win::delete_font(self.font);
        win::delete_font(self.small);
    }
}

/// Room for the bubbles around a pet, measured from its center (px).
struct Space {
    left: f32,
    top: f32,
    right: f32,
    bottom: f32,
    /// How far a bubble's center stays from the edges.
    edge: f32,
    /// The bar under the pet (left, top, width, height), and how far a bubble's center stays from it.
    bar: Option<(f32, f32, f32, f32)>,
    gap: f32,
}

impl Space {
    /// Whether a bubble centered at `p` is on the screen and clear of the bar.
    fn free(&self, p: (f32, f32)) -> bool {
        let inside = p.0 >= self.left + self.edge && p.0 <= self.right - self.edge && p.1 >= self.top + self.edge && p.1 <= self.bottom - self.edge;
        inside
            && self.bar.is_none_or(|(x, y, w, h)| {
                let (nx, ny) = (p.0.clamp(x, x + w), p.1.clamp(y, y + h));
                (p.0 - nx).hypot(p.1 - ny) >= self.gap
            })
    }

    /// The longest free stretch of the circle of radius `r`: its first angle and its length.
    fn arc(&self, r: f32) -> Option<(f32, f32)> {
        const N: usize = 720;
        let step = 2.0 * PI / N as f32;
        // Measured from straight down, where the bar or the taskbar mostly is.
        let at = |i: usize| PI / 2.0 + i as f32 * step;
        let ok: Vec<bool> = (0..N).map(|i| self.free((at(i).cos() * r, at(i).sin() * r))).collect();
        let start = ok.iter().position(|o| !o)?;
        let (mut best, mut run) = ((0, 0), 0);
        for j in 1..=N {
            let i = start + j;
            if ok[i % N] {
                run += 1;
                if run > best.1 {
                    best = (i + 1 - run, run);
                }
            } else {
                run = 0;
            }
        }
        (best.1 > 0).then(|| (at(best.0), (best.1 - 1) as f32 * step))
    }

    /// Places for `n` bubbles, neighbours at least `spacing` apart and none closer than `inner`:
    /// an even ring when it fits, otherwise as few fans as possible toward the open side.
    fn arrange(&self, n: usize, inner: f32, spacing: f32) -> Vec<(f32, f32)> {
        let polar = |a: f32, r: f32| (a.cos() * r, a.sin() * r);
        let grow = spacing / 12.0;
        let tight = if n > 1 { spacing / (2.0 * (PI / n as f32).sin()) } else { 0.0 };
        let mut r = inner.max(tight);
        while r <= inner.max(tight) + spacing {
            let ring: Vec<_> = (0..n).map(|i| polar(-PI / 2.0 + 2.0 * PI * i as f32 / n as f32, r)).collect();
            if ring.iter().all(|&p| self.free(p)) {
                return ring;
            }
            r += grow;
        }
        // Angle between neighbours, a hair over `spacing` apart.
        let step = |r: f32| 2.0 * (spacing * 1.001 / (2.0 * r)).min(1.0).asin();
        for rows in 1..=12 {
            for more in 0..8 {
                let r0 = inner + more as f32 * grow;
                let arcs: Vec<(f32, f32, f32, usize)> = (0..rows)
                    .map(|i| {
                        let r = r0 + i as f32 * spacing;
                        let (from, span) = self.arc(r).unwrap_or((0.0, -1.0));
                        let fits = if span < 0.0 { 0 } else { ((span / step(r)) as usize + 1).min((2.0 * PI / step(r)) as usize) };
                        (r, from, span, fits)
                    })
                    .collect();
                let mut seats: usize = arcs.iter().map(|a| a.3).sum();
                if seats < n {
                    continue;
                }
                let (mut left, mut out) = (n, Vec::with_capacity(n));
                for (r, from, span, fits) in arcs {
                    // Each row takes its share, so they look equally full.
                    let m = (left * fits).div_ceil(seats.max(1));
                    seats -= fits;
                    left -= m;
                    let wide = if m > 1 { (span / (m - 1) as f32).min(step(r) * 1.25).max(step(r)) } else { 0.0 };
                    let mid = from + span / 2.0;
                    let first = mid - wide * m.saturating_sub(1) as f32 / 2.0;
                    out.extend((0..m).map(|j| polar(first + wide * j as f32, r)));
                }
                return out;
            }
        }
        // A screen too small for them all.
        (0..n).map(|i| polar(-PI / 2.0 + 2.0 * PI * i as f32 / n as f32, inner.max(tight))).collect()
    }
}

impl BubbleMenu {
    /// `center`: pet center on screen; `pet`: pet size; `area`: work area to stay inside.
    /// A pet size of zero stands for a bare point: the bubbles close in on it, and it moves away
    /// from the edges of `area` until they all fit.
    pub fn open(items: Vec<BubbleItem>, stats: Vec<Stat>, bar: Option<Bar>, mut center: (f32, f32), pet: (f32, f32), area: RECT, k: f32) -> Self {
        let n = items.len().max(1);
        let rb = 26.0 * k;
        // Center-to-center distance between neighbouring bubbles.
        let spacing = 2.0 * rb + 14.0 * k;
        // Wide enough gaps for the icon badges riding on the arcs.
        let (thick, gap) = (6.0 * k, 10.0 * k);
        let bare = pet == (0.0, 0.0);
        let r0 = if bare { 14.0 * k } else { 0.5 * (pet.0 * 0.9).max(pet.1) + 7.0 * k };
        let r_last = r0 + (stats.len().max(1) - 1) as f32 * (thick + gap);
        let inner = r_last + thick / 2.0 + rb + 10.0 * k;
        let ring_r = (spacing / (2.0 * (PI / n as f32).sin())).max(inner);
        // Too many bubbles for one ring around a point go on two.
        let rings = if bare && n > 12 { vec![(6, spacing), (n - 6, 2.0 * spacing)] } else { vec![(n, ring_r)] };
        if bare {
            let reach = rings.last().map_or(0.0, |r| r.1) + rb * 1.3 + 2.0;
            let fit = |c: f32, lo: i32, hi: i32| c.clamp(lo as f32 + reach, (hi as f32 - reach).max(lo as f32 + reach));
            center = (fit(center.0, area.left, area.right), fit(center.1, area.top, area.bottom));
        }
        // The room bar sits right under the pet's feet, kept inside the screen.
        let (bh, bpad) = (30.0 * k, 4.0 * k);
        let nb = bar.as_ref().map_or(0, |b| b.buttons.len()) as f32;
        // A read-only info line is only as wide as its text (about 6.6 px a character at 13 px).
        let field_w = match &bar {
            Some(b) if b.hint.is_none() => (b.info.chars().count() as f32 * 6.6 * k + 24.0 * k).max(80.0 * k),
            _ => 150.0 * k,
        };
        let bw = field_w + nb * (bh + bpad) + bpad;
        let feet = pet.1 / 2.0 + 3.0 * k;
        let under_feet = bar.is_some() && center.1 + feet + bh + 4.0 < area.bottom as f32;
        let edge = 4.0 * k;
        let bar_x = (-bw / 2.0).min(area.right as f32 - center.0 - bw - edge).max(area.left as f32 - center.0 + edge);
        let pos = if bare {
            let mut pos = Vec::with_capacity(n);
            for (m, r) in rings {
                for i in 0..m {
                    let a = -PI / 2.0 + 2.0 * PI * i as f32 / m as f32;
                    pos.push((a.cos() * r, a.sin() * r));
                }
            }
            pos
        } else {
            // A bar that does not fit under the feet goes over the bubbles: they leave it room.
            let over = if bar.is_some() && !under_feet { bh + 10.0 * k } else { 0.0 };
            let space = Space {
                left: area.left as f32 - center.0,
                top: area.top as f32 - center.1 + over,
                right: area.right as f32 - center.0,
                bottom: area.bottom as f32 - center.1,
                edge: rb + 8.0 * k,
                bar: under_feet.then_some((bar_x, feet, bw, bh)),
                gap: rb + 6.0 * k,
            };
            space.arrange(n, inner, spacing)
        };

        let laid: Vec<Laid> = items
            .into_iter()
            .zip(pos)
            .map(|(item, (dx, dy))| {
                let icon = icon_pixels(&item.icon, (rb * 1.15) as usize);
                Laid { dx, dy, icon, item, hover: 0.0 }
            })
            .collect();

        // Window bounds = all bubbles (room for hover growth and shadow) + stat arcs, kept on screen.
        let pad = rb * 1.3;
        let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
        for l in &laid {
            x0 = x0.min(l.dx - pad);
            x1 = x1.max(l.dx + pad);
            y0 = y0.min(l.dy - pad);
            y1 = y1.max(l.dy + pad);
        }
        let arc_out = r_last + 9.0 * k;
        x0 = x0.min(-arc_out - 2.0);
        x1 = x1.max(arc_out + 2.0);
        y0 = y0.min(-arc_out - 2.0);
        y1 = y1.max(thick * 2.0);
        // Under the feet, or over everything when the pet stands on the bottom edge of the screen.
        let mut bar_rect = (0.0, 0.0, 0.0, 0.0);
        if bar.is_some() {
            let by = if under_feet { feet } else { y0 - bh - 6.0 * k };
            bar_rect = (bar_x, by, bw, bh);
            x0 = x0.min(bar_x - 4.0);
            x1 = x1.max(bar_x + bw + 4.0);
            y0 = y0.min(by - 4.0);
            y1 = y1.max(by + bh + 6.0);
        }
        let (w, h) = ((x1 - x0).ceil() as i32, (y1 - y0).ceil() as i32);
        let mut left = (center.0 + x0).round() as i32;
        let mut top = (center.1 + y0).round() as i32;
        left = left.clamp(area.left, (area.right - w).max(area.left));
        top = top.clamp(area.top, (area.bottom - h).max(area.top));
        let cx = center.0 - left as f32;
        let cy = center.1 - top as f32;

        let mut win = PetWindow::create(WinKind::Menu);
        win.resize(w, h);
        let bar_rect = (bar_rect.0 + cx, bar_rect.1 + cy, bar_rect.2, bar_rect.3);
        let mut bar_buttons = Vec::new();
        let mut field = (0.0, 0.0, 0.0, 0.0);
        if let Some(b) = &bar {
            // A plain field on the left, the round buttons standing apart on its right.
            let r = bh / 2.0;
            let mut bx = bar_rect.0 + bar_rect.2 - r;
            for _ in &b.buttons {
                bar_buttons.push((bx, bar_rect.1 + bh / 2.0));
                bx -= 2.0 * r + bpad;
            }
            bar_buttons.reverse();
            let left = bar_rect.0;
            field = (left, bar_rect.1 + 2.0 * k, bx + r - 2.0 * bpad - left, bh - 4.0 * k);
        }
        let bar_icons = bar.as_ref().map_or(Vec::new(), |b| b.buttons.iter().map(|(_, ic, _)| icon_pixels(&Icon::Rows(ic), (16.0 * k) as usize)).collect());
        let mut m = BubbleMenu {
            win,
            items: laid,
            stat_icons: stats.iter().map(|st| icon_pixels(&Icon::Rows(st.icon), 7 * (1.6 * k).round().max(2.0) as usize)).collect(),
            stats,
            bars: (r0, thick, gap),
            cx,
            cy,
            r: rb,
            k,
            t: 0.0,
            closing: None,
            hovered: None,
            dirty: true,
            bar,
            bar_rect,
            field,
            bar_buttons,
            bar_icons,
            hovered_bar: None,
            text: String::new(),
            font: win::font((13.0 * k) as i32, false),
            tips: Vec::new(),
            bar_tips: Vec::new(),
            labels: Vec::new(),
            small: win::font((11.0 * k) as i32, true),
            card: None,
            dock: None,
            tip_on: None,
            tip_t: 0.0,
            tip_win: None,
            area,
        };
        m.render();
        m.win.present(left, top);
        m.win.activate();
        m
    }

    /// Opens a panel's bubbles round `at` and its card above them (below when there is no room).
    pub fn open_panel(panel: Panel, at: (f32, f32), area: RECT, k: f32) -> Self {
        let (mut tips, mut labels) = (Vec::new(), Vec::new());
        let items = panel
            .items
            .into_iter()
            .map(|i| {
                tips.push(i.tip);
                labels.push(i.label);
                BubbleItem { id: i.id, icon: i.icon, enabled: i.enabled, color: i.color }
            })
            .collect();
        let mut m = BubbleMenu::open(items, panel.stats, None, at, (0.0, 0.0), area, k);
        (m.tips, m.labels) = (tips, labels);
        m.show_card(&panel.card);
        m
    }

    /// Saves the opened bubbles with their card over them to a PNG.
    #[cfg(test)]
    pub fn shot(&mut self, path: &str) {
        self.t = 5.0;
        self.render();
        let card = self.card.as_mut().map(|c| (c.w as u32, c.h as u32, c.buffer().to_vec()));
        let (cw, ch, cpx) = card.unwrap_or_default();
        let (w, h) = (self.win.w as u32, self.win.h as u32);
        let px = self.win.buffer().to_vec();
        let img = image::RgbaImage::from_fn(w.max(cw), h + ch, |x, y| {
            let p = if y < ch { if x < cw { cpx[(y * cw + x) as usize] } else { 0 } } else if x < w { px[((y - ch) * w + x) as usize] } else { 0 };
            let back = 255 - (p >> 24);
            let c = |s: u32| (((p >> s) & 0xFF) + 180 * back / 255).min(255) as u8;
            image::Rgba([c(16), c(8), c(0), 255])
        });
        img.save(path).unwrap();
    }

    /// Opens a panel as strips along the top and bottom edges of `thing` (screen px).
    pub fn open_dock(panel: Panel, thing: RECT, area: RECT, k: f32) -> Self {
        let Panel { items, stats, card, split } = panel;
        let mut win = PetWindow::create(WinKind::Menu);
        let font = win::font((13.0 * k) as i32, false);
        let title = win::font((15.0 * k) as i32, true);
        let labelled = items.iter().any(|i| !i.label.is_empty());
        let tile = (44.0 * k, if labelled { 56.0 * k } else { 44.0 * k });
        let (gap, pad, between) = (5.0 * k, 7.0 * k, 5.0 * k);

        // Size of each block: the box of information, then the strips.
        let line_gap = 2.0 * k;
        let lines: Vec<(String, i32, i32)> = card
            .into_iter()
            .enumerate()
            .map(|(i, t)| {
                let (w, h) = win::measure_text(win.dc(), if i == 0 { title } else { font }, &t, (460.0 * k) as i32);
                (t, w, h)
            })
            .collect();
        let gauges = stats.len() as f32 * GAUGE.0 * k;
        let info_w = lines.iter().map(|l| l.1 as f32).fold(gauges, f32::max) + 4.0 * pad;
        let info_h = lines.iter().map(|l| l.2 as f32 + line_gap).sum::<f32>() + if stats.is_empty() { 0.0 } else { GAUGE.1 * k } + 2.0 * pad;
        let wide = (thing.right - thing.left) as f32;
        let most = (((wide - 2.0 * pad + gap) / (tile.0 + gap)) as usize).clamp(9, 12);
        let split = if split == 0 { items.len() } else { split.min(items.len()) };
        let shape = |n: usize| {
            let rows = n.div_ceil(most).max(1);
            let cols = n.div_ceil(rows);
            (cols, cols as f32 * (tile.0 + gap) - gap + 2.0 * pad, rows as f32 * (tile.1 + gap) - gap + 2.0 * pad)
        };
        let (upper, lower) = (shape(split), shape(items.len() - split));
        let has_lower = split < items.len();

        // Top and bottom edges first; what does not fit on one side moves to the other.
        let (top, bottom) = (thing.top as f32, thing.bottom as f32);
        let (a_top, a_bottom) = (area.top as f32, area.bottom as f32);
        let below = has_lower && bottom + between + lower.2 <= a_bottom;
        let mut stack = vec![(0, info_h)];
        if has_lower && !below {
            stack.push((2, lower.2));
        }
        stack.push((1, upper.2));
        let tall = stack.iter().map(|b| b.1 + between).sum::<f32>();
        let mut y = top - tall;
        if y < a_top {
            let start = bottom + between + if below { lower.2 + between } else { 0.0 };
            if start + tall <= a_bottom {
                stack.reverse();
                y = start;
            } else {
                y = a_top;
            }
        }
        let mid = (thing.left + thing.right) as f32 / 2.0;
        let place = |w: f32, h: f32, y: f32| {
            let lo = area.left as f32 + 4.0 * k;
            ((mid - w / 2.0).clamp(lo, (area.right as f32 - w - 4.0 * k).max(lo)), y, w, h)
        };
        let mut blocks = [(0.0f32, 0.0f32, 0.0f32, 0.0f32); 3];
        for (i, h) in stack {
            blocks[i] = place([info_w, upper.1, lower.1][i], h, y);
            y += h + between;
        }
        if below {
            blocks[2] = place(lower.1, lower.2, bottom + between);
        }

        let used = || blocks.iter().filter(|b| b.2 > 0.0);
        let edge = 6.0 * k;
        let left = used().map(|b| b.0).fold(f32::MAX, f32::min) - edge;
        let up = used().map(|b| b.1).fold(f32::MAX, f32::min) - edge;
        let right = used().map(|b| b.0 + b.2).fold(f32::MIN, f32::max) + edge;
        let down = used().map(|b| b.1 + b.3).fold(f32::MIN, f32::max) + edge;
        let (left, up) = (left.floor(), up.floor());
        win.resize((right - left).ceil() as i32, (down - up).ceil() as i32);
        let local = |b: (f32, f32, f32, f32)| (b.0 - left, b.1 - up, b.2, b.3);

        let (mut tips, mut labels) = (Vec::new(), Vec::new());
        let laid: Vec<Laid> = items
            .into_iter()
            .enumerate()
            .map(|(i, it)| {
                let (b, cols, j) = if i < split { (local(blocks[1]), upper.0, i) } else { (local(blocks[2]), lower.0, i - split) };
                let dx = b.0 + pad + tile.0 / 2.0 + (j % cols) as f32 * (tile.0 + gap);
                let dy = b.1 + pad + tile.1 / 2.0 + (j / cols) as f32 * (tile.1 + gap);
                tips.push(it.tip);
                labels.push(it.label);
                let icon = icon_pixels(&it.icon, (30.0 * k) as usize);
                Laid { dx, dy, icon, item: BubbleItem { id: it.id, icon: it.icon, enabled: it.enabled, color: it.color }, hover: 0.0 }
            })
            .collect();
        let mut strips = vec![local(blocks[1])];
        if has_lower {
            strips.push(local(blocks[2]));
        }
        let dock = Dock { strips, info: local(blocks[0]), lines: lines.into_iter().map(|l| (l.0, l.2)).collect(), title, tile };
        let mut m = BubbleMenu {
            win,
            items: laid,
            stat_icons: stats.iter().map(|st| icon_pixels(&Icon::Rows(st.icon), 7 * (1.6 * k).round().max(2.0) as usize)).collect(),
            stats,
            bars: (0.0, 0.0, 0.0),
            cx: 0.0,
            cy: 0.0,
            r: tile.1 / 2.0,
            k,
            t: 0.0,
            closing: None,
            hovered: None,
            dirty: true,
            bar: None,
            bar_rect: (0.0, 0.0, 0.0, 0.0),
            field: (0.0, 0.0, 0.0, 0.0),
            bar_buttons: Vec::new(),
            bar_icons: Vec::new(),
            hovered_bar: None,
            text: String::new(),
            font,
            tips,
            bar_tips: Vec::new(),
            labels,
            small: win::font((11.0 * k) as i32, true),
            card: None,
            dock: Some(dock),
            tip_on: None,
            tip_t: 0.0,
            tip_win: None,
            area,
        };
        m.render();
        m.win.present(left as i32, up as i32);
        m.win.activate();
        m
    }

    /// The strips, their buttons and the box of information.
    fn render_dock(&mut self) {
        const INK: u32 = 0xFF2B_2233;
        const PAPER: u32 = 0xFFFF_F7E6;
        let Some(dock) = self.dock.take() else { return };
        let k = self.k;
        let (w, h) = (self.win.w as usize, self.win.h as usize);
        let fade = (self.t / OPEN_TIME).min(1.0) * self.closing.map_or(1.0, |c| (1.0 - c / CLOSE_TIME).max(0.0));
        let grown = 1.0 - (1.0 - (self.t / (OPEN_TIME * 2.0)).min(1.0)).powi(3);
        let pops: Vec<f32> = (0..self.items.len()).map(|i| self.appear(i)).collect();
        let buf = self.win.buffer();
        buf.fill(0);
        for (x, y, bw, bh) in dock.strips.iter().chain([&dock.info]).copied() {
            rounded(buf, w, h, x + 1.5 * k, y + 2.5 * k, bw, bh, 12.0 * k, 0xFF00_0000, 0.22 * fade);
            rounded(buf, w, h, x, y, bw, bh, 12.0 * k, INK, fade);
            rounded(buf, w, h, x + 2.0 * k, y + 2.0 * k, bw - 4.0 * k, bh - 4.0 * k, 10.0 * k, PAPER, fade);
        }
        for (i, l) in self.items.iter().enumerate() {
            let pop = pops[i] * (1.0 + 0.08 * l.hover);
            if pop <= 0.01 {
                continue;
            }
            let (tw, th) = (dock.tile.0 * pop, dock.tile.1 * pop);
            let (x, y) = (l.dx - tw / 2.0, l.dy - th / 2.0);
            let fill = if l.item.enabled { 0xFFFF_FFFF } else { 0xFFDC_D8DC };
            rounded(buf, w, h, x, y, tw, th, 9.0 * k * pop, l.item.color, fade);
            rounded(buf, w, h, x + 2.5 * k, y + 2.5 * k, tw - 5.0 * k, th - 5.0 * k, 7.0 * k * pop, fill, fade);
            let (iw, ih, ipx) = &l.icon;
            let lift = if dock.tile.1 > dock.tile.0 { 6.0 * k } else { 0.0 };
            blit_scaled(buf, w, h, ipx, *iw, *ih, l.dx, l.dy - lift, pop, fade * if l.item.enabled { 1.0 } else { 0.45 });
        }
        let (ix, iy, _, ih) = dock.info;
        let pad = 14.0 * k;
        for (i, st) in self.stats.iter().enumerate() {
            let (x, y) = (ix + pad + i as f32 * GAUGE.0 * k, iy + ih - 7.0 * k - GAUGE.1 * k / 2.0);
            let (bx, bw, bh) = (x + 17.0 * k, 48.0 * k, 8.0 * k);
            pill(buf, w, h, bx, y - bh / 2.0, bw, bh, 0xFFD8_CCC0, fade);
            let v = (st.value * grown).clamp(0.0, 1.0);
            if v > 0.02 {
                pill(buf, w, h, bx, y - bh / 2.0, (bw * v).max(bh), bh, st.color, fade);
            }
            let (pw, ph, px) = &self.stat_icons[i];
            blit_scaled(buf, w, h, px, *pw, *ph, x + 7.0 * k, y, 1.0, fade);
        }
        if fade >= 1.0 {
            let mut y = (iy + 7.0 * k) as i32;
            for (i, (text, th)) in dock.lines.iter().enumerate() {
                let clip = RECT { left: (ix + pad) as i32, top: y, right: (ix + dock.info.2 - 4.0 * k) as i32, bottom: y + th };
                win::draw_text(self.win.dc(), if i == 0 { dock.title } else { self.font }, text, clip, if i == 0 { 0x2B2233 } else { 0x5A5266 });
                let buf = self.win.buffer();
                for yy in clip.top.max(0)..clip.bottom.min(h as i32) {
                    for xx in clip.left.max(0)..clip.right.min(w as i32) {
                        buf[yy as usize * w + xx as usize] |= 0xFF00_0000;
                    }
                }
                y += th + (2.0 * k) as i32;
            }
        }
        self.dock = Some(dock);
        self.render_labels();
    }

    fn show_card(&mut self, lines: &[String]) {
        if lines.is_empty() {
            return;
        }
        let k = self.k;
        let (pad, gap) = ((12.0 * k) as i32, (3.0 * k) as i32);
        let title = win::font((15.0 * k) as i32, true);
        let font = |i: usize| if i == 0 { title } else { self.font };
        let sizes: Vec<(i32, i32)> = lines.iter().enumerate().map(|(i, t)| win::measure_text(self.win.dc(), font(i), t, (420.0 * k) as i32)).collect();
        let w = sizes.iter().map(|s| s.0).max().unwrap_or(0) + 2 * pad;
        let h = sizes.iter().map(|s| s.1 + gap).sum::<i32>() + 2 * pad - gap;
        let mut card = PetWindow::create(WinKind::Overlay);
        card.resize(w, h);
        let (uw, uh, fw, fh) = (w as usize, h as usize, w as f32, h as f32);
        let buf = card.buffer();
        buf.fill(0);
        rounded(buf, uw, uh, 0.0, 0.0, fw, fh, 12.0 * k, 0xFF2B_2233, 1.0);
        rounded(buf, uw, uh, 2.0 * k, 2.0 * k, fw - 4.0 * k, fh - 4.0 * k, 10.0 * k, 0xFFFF_FFFF, 1.0);
        let mut y = pad;
        for (i, (t, s)) in lines.iter().zip(&sizes).enumerate() {
            let clip = RECT { left: pad, top: y, right: pad + s.0, bottom: y + s.1 };
            win::draw_text(card.dc(), font(i), t, clip, if i == 0 { 0x2B2233 } else { 0x5A5266 });
            y += s.1 + gap;
        }
        // GDI clears the alpha of the pixels it draws: the card is opaque under the text.
        let buf = card.buffer();
        for y in pad..h - pad {
            for x in pad..w - pad {
                buf[(y * w + x) as usize] |= 0xFF00_0000;
            }
        }
        win::delete_font(title);
        let ring = self.win.rect();
        let a = self.area;
        let left = ((ring.left + ring.right - w) / 2).clamp(a.left, (a.right - w).max(a.left));
        let top = if ring.top - h >= a.top { ring.top - h } else { ring.bottom.min(a.bottom - h) };
        card.present(left, top);
        self.card = Some(card);
    }

    pub fn hwnd(&self) -> usize {
        self.win.hwnd as usize
    }

    pub fn raise(&self) {
        self.win.keep_on_top();
        if let Some(c) = &self.card {
            c.keep_on_top();
        }
        if self.tip_shown() {
            if let Some(t) = &self.tip_win {
                t.keep_on_top();
            }
        }
    }

    fn tip_shown(&self) -> bool {
        self.tip_on.is_some() && self.tip_t >= TIP_DELAY
    }

    pub fn close(&mut self) {
        if self.closing.is_none() {
            self.closing = Some(0.0);
            self.card = None;
        }
    }

    pub fn done(&self) -> bool {
        self.closing.is_some_and(|c| c >= CLOSE_TIME)
    }

    pub fn interval(&self) -> f32 {
        let animating = self.t < OPEN_TIME + STAGGER * self.items.len() as f32
            || self.closing.is_some()
            || self.items.iter().any(|l| l.hover > 0.0 && l.hover < 1.0);
        if animating { 1.0 / 60.0 } else { 1.0 / 20.0 }
    }

    fn origin(&self) -> (f32, f32) {
        let r = self.win.rect();
        (r.left as f32, r.top as f32)
    }

    fn appear(&self, i: usize) -> f32 {
        let p = ((self.t - STAGGER * i as f32) / OPEN_TIME).clamp(0.0, 1.0);
        let c = self.closing.map(|c| 1.0 - (c / CLOSE_TIME).min(1.0)).unwrap_or(1.0);
        p * c
    }

    fn hit(&self, cursor: (f32, f32)) -> Option<usize> {
        let (ox, oy) = self.origin();
        let (x, y) = (cursor.0 - ox, cursor.1 - oy);
        let tile = self.dock.as_ref().map(|d| d.tile);
        self.items.iter().position(|l| {
            let (dx, dy) = (x - (self.cx + l.dx), y - (self.cy + l.dy));
            if let Some((w, h)) = tile {
                return dx.abs() < w / 2.0 && dy.abs() < h / 2.0;
            }
            dx * dx + dy * dy < (self.r * 1.15).powi(2)
        })
    }

    pub fn update(&mut self, dt: f32, cursor: (f32, f32)) {
        self.t += dt;
        if let Some(c) = &mut self.closing {
            *c += dt;
        }
        self.hovered = if self.closing.is_none() { self.hit(cursor) } else { None };
        self.hovered_bar = if self.closing.is_none() { self.bar_hit(cursor) } else { None };
        for (i, l) in self.items.iter_mut().enumerate() {
            let target = if Some(i) == self.hovered && l.item.enabled { 1.0 } else { 0.0 };
            let step = dt * 8.0;
            l.hover += (target - l.hover).clamp(-step, step);
        }
        self.dirty = true;
        self.update_tip(dt);
    }

    /// Gives each bubble and bar button its tooltip text, looked up by command id.
    pub fn set_tips(&mut self, tip: impl Fn(u32) -> String) {
        self.tips = self.items.iter().map(|l| tip(l.item.id)).collect();
        self.bar_tips = self.bar.as_ref().map_or(Vec::new(), |b| b.buttons.iter().map(|(id, _, _)| tip(*id)).collect());
    }

    fn update_tip(&mut self, dt: f32) {
        let on = self.hovered.map(|i| (false, i)).or(self.hovered_bar.map(|i| (true, i)));
        if on != self.tip_on {
            self.tip_on = on;
            self.tip_t = 0.0;
            if let Some(t) = &mut self.tip_win {
                t.set_visible(false);
            }
            return;
        }
        let Some((bar, i)) = on else { return };
        // The clock only runs once the menu has popped out, so the tip never shows mid-animation.
        if self.closing.is_some() || self.t < OPEN_TIME + STAGGER * self.items.len() as f32 {
            return;
        }
        let was = self.tip_t;
        self.tip_t += dt;
        if was < TIP_DELAY && self.tip_t >= TIP_DELAY {
            self.show_tip(bar, i);
        } else if self.tip_t >= TIP_DELAY && (self.tip_t / TIP_RAISE).floor() != (was / TIP_RAISE).floor() {
            // Other windows (speech, room mirrors, overlays) raise themselves too: stay above them.
            if let Some(t) = &self.tip_win {
                t.keep_on_top();
            }
        }
    }

    /// Dark label with the button's text, above the button (below it at the top of the screen).
    fn show_tip(&mut self, bar: bool, i: usize) {
        let text = if bar { self.bar_tips.get(i) } else { self.tips.get(i) };
        let Some(text) = text.filter(|t| !t.is_empty()).cloned() else { return };
        let k = self.k;
        let (ox, oy) = self.origin();
        let (bx, by, r) = if bar {
            let (x, y) = self.bar_buttons[i];
            (ox + x, oy + y, self.bar_rect.3 / 2.0)
        } else {
            let l = &self.items[i];
            (ox + self.cx + l.dx, oy + self.cy + l.dy, self.r * 1.15)
        };
        let (pw, ph) = ((10.0 * k).round() as i32, (5.0 * k).round() as i32);
        let (tw, th) = win::measure_text(self.win.dc(), self.font, &text, (360.0 * k) as i32);
        let (w, h) = (tw + 2 * pw, th + 2 * ph);
        let a = self.area;
        let left = ((bx - w as f32 / 2.0).round() as i32).clamp(a.left, (a.right - w).max(a.left));
        let mut top = (by - r - 4.0 * k).round() as i32 - h;
        if top < a.top {
            top = (by + r + 4.0 * k).round() as i32;
        }
        let tip = self.tip_win.get_or_insert_with(|| PetWindow::create(WinKind::Overlay));
        tip.resize(w, h);
        let buf = tip.buffer();
        buf.fill(0);
        let (uw, uh) = (w as usize, h as usize);
        pill(buf, uw, uh, 0.0, 0.0, w as f32, h as f32, 0xFF2B_2233, 1.0);
        let clip = RECT { left: pw, top: ph, right: pw + tw, bottom: ph + th };
        win::draw_text(tip.dc(), self.font, &text, clip, 0xFFFFFF);
        // GDI clears the alpha of the pixels it draws: the label is opaque under the text.
        let buf = tip.buffer();
        for y in clip.top.max(0)..clip.bottom.min(h) {
            for x in clip.left.max(0)..clip.right.min(w) {
                buf[(y * w + x) as usize] |= 0xFF00_0000;
            }
        }
        tip.present(left, top);
        tip.set_visible(true);
        tip.keep_on_top();
    }

    fn bar_hit(&self, cursor: (f32, f32)) -> Option<usize> {
        let (ox, oy) = self.origin();
        let (x, y) = (cursor.0 - ox, cursor.1 - oy);
        let r = self.bar_rect.3 / 2.0;
        self.bar_buttons.iter().position(|(bx, by)| (x - bx).powi(2) + (y - by).powi(2) < r * r)
    }

    fn on_bar(&self, cursor: (f32, f32)) -> bool {
        let (ox, oy) = self.origin();
        let (x, y) = (cursor.0 - ox, cursor.1 - oy);
        let (bx, by, bw, bh) = self.bar_rect;
        self.bar.is_some() && x >= bx && x < bx + bw && y >= by && y < by + bh
    }

    /// A key typed while the menu has focus: edits the bar's field; Enter gives its first button.
    pub fn key(&mut self, kind: EvKind) -> Option<u32> {
        if !self.bar.as_ref().is_some_and(|b| b.hint.is_some()) {
            return None;
        }
        self.dirty = true;
        let name = self.bar.as_ref().is_some_and(|b| b.name);
        match kind {
            EvKind::Char(0x0D) => return self.bar.as_ref().and_then(|b| b.buttons.first()).map(|b| b.0),
            EvKind::Char(0x08) => {
                self.text.pop();
            }
            EvKind::Char(0x16) => {
                if let Some(t) = win::clipboard_text() {
                    for ch in t.trim().chars() {
                        self.type_char(name, ch);
                    }
                }
            }
            EvKind::Char(c) => {
                if let Some(ch) = char::from_u32(c as u32) {
                    self.type_char(name, ch);
                }
            }
            _ => {}
        }
        None
    }

    fn type_char(&mut self, name: bool, ch: char) {
        let (ch, ok, most) = if name { (ch, ch.is_alphanumeric() || " -'.".contains(ch), NAME_LEN) } else { (ch.to_ascii_lowercase(), bar_char(ch.to_ascii_lowercase()), 40) };
        if ok && self.text.chars().count() < most && !(ch == ' ' && (self.text.is_empty() || self.text.ends_with(' '))) {
            self.text.push(ch);
        }
    }

    /// Click inside the menu: returns the chosen item id, or None (closes on empty area).
    pub fn click(&mut self, cursor: (f32, f32)) -> Option<u32> {
        if let Some(i) = self.bar_hit(cursor) {
            let id = self.bar.as_ref().map(|b| b.buttons[i].0);
            self.close();
            return id;
        }
        if self.on_bar(cursor) {
            let tap = self.bar.as_ref().filter(|b| b.hint.is_none()).and_then(|b| b.tap);
            if tap.is_some() {
                self.close();
            }
            return tap;
        }
        let hit = self.hit(cursor);
        self.close();
        let i = hit?;
        let l = &self.items[i];
        l.item.enabled.then_some(l.item.id)
    }

    pub fn present(&mut self) {
        if !self.dirty {
            return;
        }
        self.dirty = false;
        self.render();
        let r = self.win.rect();
        self.win.present(r.left, r.top);
    }

    fn render(&mut self) {
        if self.dock.is_some() {
            self.render_dock();
            return;
        }
        let (w, h) = (self.win.w as usize, self.win.h as usize);
        let k = self.k;
        let rb = self.r;
        let items: Vec<(f32, f32, f32, f32, usize)> = self
            .items
            .iter()
            .enumerate()
            .map(|(i, l)| {
                let p = self.appear(i);
                let ease = 1.0 - (1.0 - p).powi(3);
                let back = if p <= 0.0 { 0.0 } else { 1.0 + 2.7 * (p - 1.0).powi(3) + 1.7 * (p - 1.0).powi(2) };
                let scale = back * (1.0 + 0.15 * l.hover);
                (self.cx + l.dx * ease, self.cy + l.dy * ease, scale, p, i)
            })
            .collect();
        let status_alpha = (self.t / OPEN_TIME).min(1.0) * self.closing.map(|c| 1.0 - c / CLOSE_TIME).unwrap_or(1.0);
        let fill = 1.0 - (1.0 - (self.t / (OPEN_TIME * 2.0)).min(1.0)).powi(3);
        let (cx, cy) = (self.cx, self.cy);
        let (r0, thick, gap) = self.bars;
        let buf = self.win.buffer();
        buf.fill(0);
        if status_alpha > 0.0 {
            // Stat arcs: dark track, then the filled part growing in.
            let (a0, a1) = (ARC_FROM.to_radians(), ARC_TO.to_radians());
            for (i, st) in self.stats.iter().enumerate() {
                let r = r0 + i as f32 * (thick + gap);
                arc(buf, w, h, cx, cy, r, thick + 2.0 * k, a0, a1, 0xFF2B_2233, 0.55 * status_alpha);
                let v = (st.value * fill).clamp(0.0, 1.0);
                if v > 0.0 {
                    arc(buf, w, h, cx, cy, r, thick, a0, a0 + (a1 - a0) * v, st.color, status_alpha);
                }
            }
            // Icon badges on the tips, drawn after all arcs so none is cut by a neighbour.
            for (i, st) in self.stats.iter().enumerate() {
                let r = r0 + i as f32 * (thick + gap);
                let a = a0 + (a1 - a0) * (st.value * fill).clamp(0.0, 1.0);
                let (x, y) = (cx + a.cos() * r, cy + a.sin() * r);
                let br = 8.5 * k;
                disc(buf, w, h, x + k, y + 1.5 * k, br, 0xFF00_0000, 0.25 * status_alpha);
                disc(buf, w, h, x, y, br, st.color, status_alpha);
                disc(buf, w, h, x, y, br - 1.5 * k, 0xFFFF_FFFF, status_alpha);
                let (iw, ih, ipx) = &self.stat_icons[i];
                blit_scaled(buf, w, h, ipx, *iw, *ih, x, y, 1.0, status_alpha);
            }
        }
        for (x, y, scale, p, i) in items {
            if scale <= 0.01 {
                continue;
            }
            let l = &self.items[i];
            let r = rb * scale;
            let alpha = p.min(1.0);
            disc(buf, w, h, x + 2.0 * k, y + 3.0 * k, r, 0xFF00_0000, 0.25 * alpha);
            disc(buf, w, h, x, y, r, l.item.color, alpha);
            let fill = if l.item.enabled { 0xFFFF_FFFF } else { 0xFFC8_C8CC };
            disc(buf, w, h, x, y, r - 3.0 * k, fill, alpha);
            let (iw, ih, ipx) = (&l.icon.0, &l.icon.1, &l.icon.2);
            blit_scaled(buf, w, h, ipx, *iw, *ih, x, y, scale, if l.item.enabled { 1.0 } else { 0.45 });
        }
        self.render_labels();
        self.render_bar(status_alpha);
    }

    /// The labels, once their bubbles have popped out.
    fn render_labels(&mut self) {
        let k = self.k;
        let (w, h) = (self.win.w, self.win.h);
        let drop = if self.dock.is_some() { self.r - 11.0 * k } else { self.r * 0.9 };
        for i in 0..self.labels.len().min(self.items.len()) {
            if self.labels[i].is_empty() || self.appear(i) < 1.0 {
                continue;
            }
            let (tw, th) = win::measure_text(self.win.dc(), self.small, &self.labels[i], 1000);
            let l = &self.items[i];
            let (cx, cy) = (self.cx + l.dx, self.cy + l.dy + drop * (1.0 + 0.1 * l.hover));
            let (pw, ph) = (tw as f32 + 12.0 * k, th as f32 + k);
            let color = if l.item.enabled { 0xFF2B_2233 } else { 0xFF8A_8494 };
            pill(self.win.buffer(), w as usize, h as usize, cx - pw / 2.0, cy - ph / 2.0, pw, ph, color, 1.0);
            let (x, y) = ((cx - tw as f32 / 2.0) as i32, (cy - th as f32 / 2.0) as i32);
            win::draw_text(self.win.dc(), self.small, &self.labels[i], RECT { left: x, top: y, right: x + tw + 2, bottom: y + th }, 0xFFFFFF);
            let buf = self.win.buffer();
            for y in y.max(0)..(y + th).min(h) {
                for x in x.max(0)..(x + tw).min(w) {
                    buf[(y * w + x) as usize] |= 0xFF00_0000;
                }
            }
        }
    }

    fn render_bar(&mut self, alpha: f32) {
        let Some(bar) = &self.bar else { return };
        if alpha <= 0.0 {
            return;
        }
        let (w, h) = (self.win.w as usize, self.win.h as usize);
        let k = self.k;
        let (bx, by, bw, bh) = self.bar_rect;
        let _ = (bx, by, bw);
        let r = bh / 2.0;
        let buf = self.win.buffer();
        let (fx, fy, fw, fh) = self.field;
        pill(buf, w, h, fx + 1.5 * k, fy + 2.5 * k, fw, fh, 0xFF00_0000, 0.25 * alpha);
        pill(buf, w, h, fx, fy, fw, fh, 0xFF2B_2233, alpha);
        pill(buf, w, h, fx + 2.0 * k, fy + 2.0 * k, fw - 4.0 * k, fh - 4.0 * k, 0xFFFF_FFFF, alpha);
        let rb = r - 1.0 * k;
        for (i, (cx, cy)) in self.bar_buttons.iter().enumerate() {
            let hot = self.hovered_bar == Some(i);
            let color = bar.buttons[i].2;
            let grow = if hot { 1.5 * k } else { 0.0 };
            disc(buf, w, h, *cx + 1.5 * k, *cy + 2.5 * k, rb, 0xFF00_0000, 0.25 * alpha);
            disc(buf, w, h, *cx, *cy, rb + grow, 0xFFFF_FFFF, alpha);
            disc(buf, w, h, *cx, *cy, rb + grow - 2.5 * k, color, alpha);
            let (iw, ih, ipx) = &self.bar_icons[i];
            blit_scaled(buf, w, h, ipx, *iw, *ih, *cx, *cy, 1.0, alpha);
        }
        let (text, color) = match bar.hint {
            Some(hint) if self.text.is_empty() => (hint.to_string(), 0x9A90A6),
            Some(_) => (format!("{}{}", self.text, if (self.t * 2.0) as i32 % 2 == 0 { "|" } else { "" }), 0x2B2233),
            None => (bar.info.clone(), 0x2B2233),
        };
        let (_, th) = win::measure_text(self.win.dc(), self.font, &text, 2000);
        let tx = (fx + 10.0 * k) as i32;
        let ty = (fy + (fh - th as f32) / 2.0) as i32;
        let clip = RECT { left: tx, top: ty, right: (fx + fw - 4.0 * k) as i32, bottom: ty + th + 1 };
        win::draw_text(self.win.dc(), self.font, &text, clip, color);
        // GDI clears the alpha of the pixels it draws: the field area is opaque.
        let buf = self.win.buffer();
        for y in clip.top.max(0)..clip.bottom.min(h as i32) {
            for x in clip.left.max(0)..clip.right.min(w as i32) {
                buf[y as usize * w + x as usize] |= 0xFF00_0000;
            }
        }
    }
}

/// Antialiased arc stroke with round caps, angles in radians (screen coords, clockwise).
#[allow(clippy::too_many_arguments)]
/// A character the room bar's field takes: a PIN, a LAN address or an Internet room code.
fn bar_char(c: char) -> bool {
    c.is_ascii_lowercase() || c.is_ascii_digit() || ".:- ".contains(c)
}

fn arc(buf: &mut [u32], w: usize, h: usize, cx: f32, cy: f32, r: f32, thick: f32, a0: f32, a1: f32, color: u32, alpha: f32) {
    let half = thick / 2.0;
    let ro = r + half + 1.0;
    let (x0, x1) = (((cx - ro).floor() as i32).max(0), ((cx + ro).ceil() as i32).min(w as i32 - 1));
    let (y0, y1) = (((cy - ro).floor() as i32).max(0), ((cy + ro).ceil() as i32).min(h as i32 - 1));
    let caps = [(cx + a0.cos() * r, cy + a0.sin() * r), (cx + a1.cos() * r, cy + a1.sin() * r)];
    let tau = 2.0 * PI;
    for y in y0..=y1 {
        for x in x0..=x1 {
            let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
            let (dx, dy) = (px - cx, py - cy);
            let d = (dx * dx + dy * dy).sqrt();
            // Angle mapped into [a0, a0 + 2pi) so spans past 360 degrees work.
            let mut a = dy.atan2(dx);
            while a < a0 {
                a += tau;
            }
            while a >= a0 + tau {
                a -= tau;
            }
            let cov = if a <= a1 {
                half - (d - r).abs() + 0.5
            } else {
                caps.iter().map(|(ex, ey)| half - ((px - ex).powi(2) + (py - ey).powi(2)).sqrt() + 0.5).fold(f32::MIN, f32::max)
            };
            let cov = cov.clamp(0.0, 1.0);
            if cov > 0.0 {
                blend(&mut buf[y as usize * w + x as usize], color, cov * alpha);
            }
        }
    }
}

fn icon_pixels(icon: &Icon, boxpx: usize) -> (usize, usize, Vec<u32>) {
    match icon {
        Icon::Pixels(w, h, px) => (*w, *h, px.clone()),
        Icon::Rows(rows) => {
            let (rw, rh) = rows_size(rows);
            let ps = (boxpx / rw.max(rh).max(1)).max(1);
            let (w, h) = (rw * ps, rh * ps);
            let mut px = vec![0u32; w * h];
            blit_rows(&mut px, w, h, rows, 0, 0, ps as i32);
            (w, h, px)
        }
    }
}

/// Premultiplied "source over" blend of a straight color with coverage `a`.
#[inline]
pub(crate) fn blend(dst: &mut u32, color: u32, a: f32) {
    if a <= 0.0 {
        return;
    }
    let a = a.min(1.0);
    let inv = 1.0 - a;
    let ch = |s: u32| -> u32 {
        let src = ((color >> s) & 0xFF) as f32 * a;
        let d = ((*dst >> s) & 0xFF) as f32 * inv;
        ((src + d).min(255.0)) as u32
    };
    let da = ((*dst >> 24) & 0xFF) as f32 * inv + 255.0 * a;
    *dst = ((da.min(255.0)) as u32) << 24 | ch(16) << 16 | ch(8) << 8 | ch(0);
}

/// Antialiased rounded strip (fully rounded ends).
#[allow(clippy::too_many_arguments)]
pub(crate) fn pill(buf: &mut [u32], w: usize, h: usize, x: f32, y: f32, pw: f32, ph: f32, color: u32, alpha: f32) {
    rounded(buf, w, h, x, y, pw, ph, ph / 2.0, color, alpha);
}

/// Antialiased rectangle with corners of radius `r`.
#[allow(clippy::too_many_arguments)]
fn rounded(buf: &mut [u32], w: usize, h: usize, x: f32, y: f32, pw: f32, ph: f32, r: f32, color: u32, alpha: f32) {
    let (x0, x1) = ((x.floor() as i32).max(0), ((x + pw).ceil() as i32).min(w as i32 - 1));
    let (y0, y1) = ((y.floor() as i32).max(0), ((y + ph).ceil() as i32).min(h as i32 - 1));
    for py in y0..=y1 {
        for px in x0..=x1 {
            let (fx, fy) = (px as f32 + 0.5, py as f32 + 0.5);
            let cx = fx.clamp(x + r, (x + pw - r).max(x + r));
            let cy = fy.clamp(y + r, (y + ph - r).max(y + r));
            let d = ((fx - cx).powi(2) + (fy - cy).powi(2)).sqrt();
            let cov = (r - d + 0.5).clamp(0.0, 1.0);
            if cov > 0.0 {
                blend(&mut buf[py as usize * w + px as usize], color, cov * alpha);
            }
        }
    }
}

/// Antialiased filled circle.
#[allow(clippy::too_many_arguments)]
pub(crate) fn disc(buf: &mut [u32], w: usize, h: usize, cx: f32, cy: f32, r: f32, color: u32, alpha: f32) {
    let (x0, x1) = (((cx - r - 1.0).floor() as i32).max(0), ((cx + r + 1.0).ceil() as i32).min(w as i32 - 1));
    let (y0, y1) = (((cy - r - 1.0).floor() as i32).max(0), ((cy + r + 1.0).ceil() as i32).min(h as i32 - 1));
    for y in y0..=y1 {
        for x in x0..=x1 {
            let (dx, dy) = (x as f32 + 0.5 - cx, y as f32 + 0.5 - cy);
            let cov = (r - (dx * dx + dy * dy).sqrt() + 0.5).clamp(0.0, 1.0);
            if cov > 0.0 {
                blend(&mut buf[y as usize * w + x as usize], color, cov * alpha);
            }
        }
    }
}

/// Nearest-neighbour blit of premultiplied pixels centered at (cx, cy).
#[allow(clippy::too_many_arguments)]
fn blit_scaled(buf: &mut [u32], w: usize, h: usize, px: &[u32], iw: usize, ih: usize, cx: f32, cy: f32, scale: f32, alpha: f32) {
    let (dw, dh) = ((iw as f32 * scale) as i32, (ih as f32 * scale) as i32);
    let (x0, y0) = ((cx - dw as f32 / 2.0) as i32, (cy - dh as f32 / 2.0) as i32);
    for y in 0..dh {
        let py = y0 + y;
        if py < 0 || py >= h as i32 {
            continue;
        }
        let sy = ((y as f32 / scale) as usize).min(ih - 1);
        for x in 0..dw {
            let pxx = x0 + x;
            if pxx < 0 || pxx >= w as i32 {
                continue;
            }
            let sx = ((x as f32 / scale) as usize).min(iw - 1);
            let c = px[sy * iw + sx];
            let a = ((c >> 24) & 0xFF) as f32 / 255.0;
            if a <= 0.0 {
                continue;
            }
            // Un-premultiply then blend with the extra alpha.
            let un = |s: u32| ((((c >> s) & 0xFF) as f32 / a).min(255.0)) as u32;
            let straight = 0xFF00_0000 | un(16) << 16 | un(8) << 8 | un(0);
            blend(&mut buf[py as usize * w + pxx as usize], straight, a * alpha);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bubbles_never_overlap_wherever_the_pet_stands() {
        let (w, h) = (1366.0f32, 728.0f32);
        for k in [1.0f32, 1.25] {
            let (rb, spacing) = (26.0 * k, 66.0 * k);
            for pet in [40.0f32, 68.0, 140.0] {
                let inner = pet / 2.0 + 91.0 * k;
                for n in 1..=16 {
                    for x in [20.0, 200.0, w / 2.0, w - 20.0] {
                        for y in [pet / 2.0, 200.0, h / 2.0, h - 90.0, h - pet / 2.0] {
                            let feet = pet / 2.0 + 3.0 * k;
                            let bw = 222.0 * k;
                            let bar_x = (-bw / 2.0).min(w - x - bw).max(-x);
                            let bar = (y + feet + 30.0 * k < h).then_some((bar_x, feet, bw, 30.0 * k));
                            let space = Space { left: -x, top: -y, right: w - x, bottom: h - y, edge: rb + 8.0 * k, bar, gap: rb + 6.0 * k };
                            let pos = space.arrange(n, inner, spacing);
                            let place = format!("{n} bubbles, pet {pet} at {x},{y}, scale {k}");
                            assert_eq!(pos.len(), n, "{place}");
                            // Rounding may put a bubble a hair past the line it was fitted to.
                            let space = Space { edge: space.edge - 0.1, gap: space.gap - 0.1, ..space };
                            for (i, &p) in pos.iter().enumerate() {
                                assert!(space.free(p), "{place}: bubble {i} off the screen or on the bar");
                                assert!(p.0.hypot(p.1) > inner - 1.0, "{place}: bubble {i} on the pet");
                                for q in &pos[..i] {
                                    assert!((p.0 - q.0).hypot(p.1 - q.1) > spacing * 0.98, "{place}: bubble {i} on another");
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod preview {
    use super::*;
    use crate::character::{Character, Key};

    /// Renders the opened menu to a PNG: `MPETS_PREVIEW=dir cargo test bubble_preview -- --ignored`
    #[test]
    #[ignore]
    fn bubble_preview() {
        let dir = std::env::var("MPETS_PREVIEW").expect("MPETS_PREVIEW");
        let ch = Character::cat(1);
        let mini = |k: Key| {
            let (w, h, px) = ch.mini(k, 30);
            Icon::Pixels(w, h, px)
        };
        let it = |id, _name: &str, icon, enabled, color| BubbleItem { id, icon, enabled, color };
        let items = vec![
            it(101, "Chăm sóc !", Icon::Rows(ICON_CARE), true, 0xFFFF_4D6D),
            it(5, "Chơi cùng", Icon::Rows(&crate::props::TOY[8..]), true, 0xFFFF_7EB6),
            it(103, "Tư thế", mini(Key::Sit), true, 0xFF7C_E38B),
            it(11, "Cài đặt", Icon::Rows(ICON_GEAR), true, 0xFF9A_A0A6),
            it(1, "Cho ăn", Icon::Rows(crate::props::BOWL_FULL), true, 0xFFF4_A259),
            it(2, "Tắm", Icon::Rows(ICON_BATH), true, 0xFF5A_A9E6),
            it(100, "Quay lại", Icon::Rows(ICON_BACK), true, 0xFF9A_A0A6),
            it(176, "Ghép hình", Icon::Rows(ICON_PUZZLE), true, 0xFF5A_A9E6),
            it(875, "Vẽ", Icon::Rows(ICON_PENCIL), true, 0xFFFF_8FAB),
            it(870, "12", Icon::Rows(ICON_PIECES[0]), true, 0xFF7C_E38B),
            it(871, "24", Icon::Rows(ICON_PIECES[1]), true, 0xFF5A_A9E6),
            it(872, "48", Icon::Rows(ICON_PIECES[2]), true, 0xFFF4_A259),
            it(873, "96", Icon::Rows(ICON_PIECES[3]), true, 0xFFFF_7EB6),
        ];
        let area = RECT { left: 0, top: 0, right: 1920, bottom: 1040 };
        for (name, center, range) in [
            ("bubble_top", (900.0, 1010.0), 0..4),
            ("bubble_care", (900.0, 1010.0), 4..7),
            ("bubble_puzzle", (900.0, 1010.0), 7..13),
            ("bubble_left", (40.0, 1000.0), 0..7),
            ("bubble_right", (1890.0, 600.0), 0..7),
            ("bubble_topleft", (50.0, 40.0), 0..7),
            ("bubble_top_edge", (900.0, 60.0), 0..7),
            ("bubble_middle", (900.0, 500.0), 0..7),
            ("bubble_full", (900.0, 500.0), 0..11),
            ("bubble_full_bottom", (900.0, 1000.0), 0..11),
            ("bubble_full_low", (900.0, 900.0), 0..11),
            ("bubble_full_corner", (60.0, 1000.0), 0..11),
        ] {
            let mut its = Vec::new();
            for i in &items[range] {
                let icon = match &i.icon {
                    Icon::Rows(r) => Icon::Rows(r),
                    Icon::Pixels(w, h, p) => Icon::Pixels(*w, *h, p.clone()),
                };
                its.push(BubbleItem { id: i.id, icon, enabled: i.enabled, color: i.color });
            }
            let stats = vec![
                Stat { value: 0.55, color: 0xFFF4_A259, icon: STAT_FOOD },
                Stat { value: 0.9, color: 0xFF5A_A9E6, icon: STAT_CLEAN },
                Stat { value: 0.3, color: 0xFFFF_7EB6, icon: STAT_MOOD },
                Stat { value: 0.7, color: 0xFFFF_4D6D, icon: STAT_LOVE },
            ];
            let bar = Bar { hint: Some("Nhập mã PIN"), info: String::new(), tap: None, name: false, buttons: vec![(1, ICON_JOIN, 0xFF5A_A9E6), (2, ICON_CREATE, 0xFF3F_9E52)] };
            let mut m = BubbleMenu::open(its, stats, Some(bar), center, (96.0, 68.0), area, 1.25);
            m.t = 5.0;
            m.items[1].hover = 1.0;
            m.render();
            let (w, h) = (m.win.w as u32, m.win.h as u32);
            let buf = m.win.buffer().to_vec();
            let mut img = image::RgbaImage::from_pixel(w, h, image::Rgba([60, 70, 90, 255]));
            for (i, c) in buf.iter().enumerate() {
                let a = (c >> 24) as f32 / 255.0;
                let bg = img.get_pixel(i as u32 % w, i as u32 / w).0;
                let mix = |s: u32, b: u8| (((c >> s) & 0xFF) as f32 + b as f32 * (1.0 - a)) as u8;
                img.put_pixel(i as u32 % w, i as u32 / w, image::Rgba([mix(16, bg[0]), mix(8, bg[1]), mix(0, bg[2]), 255]));
            }
            img.save(format!("{dir}/{name}.png")).unwrap();
        }
    }

    /// Draws the naming bubble: `MPETS_PREVIEW=dir cargo test name_bubble -- --ignored`
    #[test]
    #[ignore]
    fn name_bubble() {
        let Ok(dir) = std::env::var("MPETS_PREVIEW") else { return };
        let area = RECT { left: 0, top: 0, right: 1920, bottom: 1040 };
        let bar = Bar { hint: Some("Đặt tên"), info: String::new(), tap: None, name: true, buttons: vec![(1, ICON_CHECK, 0xFF3F_9E52)] };
        let dice = BubbleItem { id: 2, icon: Icon::Rows(ICON_DICE), enabled: true, color: 0xFFFF_B703 };
        let mut m = BubbleMenu::open(vec![dice], Vec::new(), Some(bar), (900.0, 700.0), (0.0, 0.0), area, 1.25);
        m.t = 5.0;
        for c in "Bông Xù".encode_utf16() {
            m.key(EvKind::Char(c));
        }
        assert_eq!(m.text, "Bông Xù");
        m.render();
        let (w, h) = (m.win.w as u32, m.win.h as u32);
        let buf = m.win.buffer().to_vec();
        let img = image::RgbaImage::from_fn(w, h, |x, y| {
            let c = buf[(y * w + x) as usize];
            let a = (c >> 24) as f32 / 255.0;
            let mix = |s: u32, b: f32| (((c >> s) & 0xFF) as f32 + b * (1.0 - a)) as u8;
            image::Rgba([mix(16, 60.0), mix(8, 70.0), mix(0, 90.0), 255])
        });
        img.save(format!("{dir}/name_bubble.png")).unwrap();
    }
}
