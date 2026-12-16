use std::path::Path;

use windows_sys::Win32::Foundation::RECT;
use windows_sys::Win32::Graphics::Gdi::HFONT;

use crate::rng::Rng;
use crate::win::{self, EvKind, PetWindow, WinKind};

/// Piece counts offered when making a puzzle.
pub const SIZES: [u32; 4] = [12, 24, 48, 96];
/// Longest side of the shared picture, in pixels.
const MAX_SIDE: f32 = 720.0;
const MAX_PIECES: usize = 160;
/// Share of the work area the picture and its loose pieces take at first, across and down.
const WINDOW_SHARE: f32 = 0.65;
/// Border of the picture frame; dragging it resizes the puzzle.
const FRAME: f32 = 8.0;
/// Narrowest title bar over the frame, and narrowest the picture gets.
const MIN_HEAD: f32 = 300.0;
const MIN_PIC: f32 = 285.0;
/// A lifted piece's shadow where it falls on the desktop.
const SHADOW: u32 = 0x7300_0000;
const FRAME_COLOR: u32 = 0xFF2B_2233;
/// The empty part of the frame, and the lines between its cells.
const TRAY: u32 = 0xFF1D_4A41;
const TRAY_LINE: u32 = 0xFF30_6358;
/// Seconds between position updates of a dragged piece.
const SEND_EVERY: f32 = 0.07;
/// A piece dropped this close to its place (fraction of the smaller cell side) snaps into it.
const SNAP: f32 = 0.3;
/// A piece held by someone who has said nothing for this long is let go.
const HOLD_LOST: f32 = 6.0;
/// Seconds over which the pieces of a new puzzle start falling, one after another.
const RAIN_TIME: f32 = 0.9;
/// Pull on a falling piece, in pixels per second squared at 100% scale.
const GRAVITY: f32 = 4200.0;
/// How fast a gathered piece closes in on its place, per second.
const SLIDE: f32 = 16.0;
/// Seconds the seams of the finished picture take to fade away.
const FADE_TIME: f32 = 1.6;
/// Seconds the confetti keeps falling after the end.
const PARTY_TIME: f32 = 7.0;

const T_START: u8 = 1;
const T_WANT: u8 = 2;
const T_STATE: u8 = 3;
const T_MOVE: u8 = 4;
const T_LEAVE: u8 = 5;

const GRAB: u8 = 0;
const DRAG: u8 = 1;
const DROP: u8 = 2;

/// A jigsaw message between the computers of a room.
#[derive(Clone, Debug, PartialEq)]
pub enum Msg {
    /// A new puzzle: the grid, the seed of the piece shapes and the picture.
    Start { id: u32, cols: u8, rows: u8, seed: u32, jpeg: Vec<u8> },
    /// Asks everyone for where the pieces are now.
    Want { id: u32 },
    /// Every piece: x, y, version and who moved it last.
    State { id: u32, pieces: Vec<(u16, u16, u16, u8)> },
    /// A piece picked up, moved or dropped (the version counts only on a drop).
    Move { id: u32, piece: u16, phase: u8, x: u16, y: u16, ver: u16 },
    /// Someone closed the puzzle: whatever they held is let go.
    Leave { id: u32 },
}

impl Msg {
    pub fn id(&self) -> u32 {
        match self {
            Msg::Start { id, .. } | Msg::Want { id } | Msg::State { id, .. } | Msg::Move { id, .. } | Msg::Leave { id } => *id,
        }
    }

    pub fn encode(&self) -> Vec<u8> {
        let mut v = Vec::new();
        let u16s = |v: &mut Vec<u8>, n: u16| v.extend_from_slice(&n.to_le_bytes());
        match self {
            Msg::Start { id, cols, rows, seed, jpeg } => {
                v.push(T_START);
                v.extend_from_slice(&id.to_le_bytes());
                v.extend_from_slice(&[*cols, *rows]);
                v.extend_from_slice(&seed.to_le_bytes());
                v.extend_from_slice(jpeg);
            }
            Msg::Want { id } => {
                v.push(T_WANT);
                v.extend_from_slice(&id.to_le_bytes());
            }
            Msg::State { id, pieces } => {
                v.push(T_STATE);
                v.extend_from_slice(&id.to_le_bytes());
                for &(x, y, ver, by) in pieces {
                    u16s(&mut v, x);
                    u16s(&mut v, y);
                    u16s(&mut v, ver);
                    v.push(by);
                }
            }
            Msg::Move { id, piece, phase, x, y, ver } => {
                v.push(T_MOVE);
                v.extend_from_slice(&id.to_le_bytes());
                u16s(&mut v, *piece);
                v.push(*phase);
                u16s(&mut v, *x);
                u16s(&mut v, *y);
                u16s(&mut v, *ver);
            }
            Msg::Leave { id } => {
                v.push(T_LEAVE);
                v.extend_from_slice(&id.to_le_bytes());
            }
        }
        v
    }

    pub fn decode(d: &[u8]) -> Option<Msg> {
        let u16at = |i: usize| d.get(i..i + 2).map(|b| u16::from_le_bytes([b[0], b[1]]));
        let id = u32::from_le_bytes(d.get(1..5)?.try_into().ok()?);
        Some(match *d.first()? {
            T_START => Msg::Start { id, cols: *d.get(5)?, rows: *d.get(6)?, seed: u32::from_le_bytes(d.get(7..11)?.try_into().ok()?), jpeg: d.get(11..)?.to_vec() },
            T_WANT => Msg::Want { id },
            T_STATE => Msg::State { id, pieces: d[5..].chunks_exact(7).map(|c| (u16::from_le_bytes([c[0], c[1]]), u16::from_le_bytes([c[2], c[3]]), u16::from_le_bytes([c[4], c[5]]), c[6])).collect() },
            T_MOVE => Msg::Move { id, piece: u16at(5)?, phase: *d.get(7)?, x: u16at(8)?, y: u16at(10)?, ver: u16at(12)? },
            T_LEAVE => Msg::Leave { id },
            _ => return None,
        })
    }
}

/// Columns and rows for about `n` pieces of a `w` x `h` picture, with cells close to square.
pub fn grid(n: u32, w: u32, h: u32) -> (u32, u32) {
    let mut best = (2, 2, f32::MAX);
    for rows in 2..=14u32 {
        let cols = ((n as f32 / rows as f32).round() as u32).clamp(2, 16);
        let off = (cols * rows).abs_diff(n) as f32 / n as f32;
        let aspect = ((w as f32 / cols as f32) / (h as f32 / rows as f32)).ln().abs();
        let score = off * 2.0 + aspect;
        if score < best.2 {
            best = (cols, rows, score);
        }
    }
    (best.0, best.1)
}

/// The picture at `path` made ready to share for about `n` pieces: columns, rows and JPEG bytes,
/// cut so every cell is a whole number of pixels.
pub fn prepare(path: &Path, n: u32) -> Result<(u8, u8, Vec<u8>), String> {
    let img = image::open(path).map_err(|e| format!("Không đọc được ảnh: {e}"))?;
    let (w, h) = (img.width().max(1), img.height().max(1));
    let scale = (MAX_SIDE / w.max(h) as f32).min(2.0);
    let (w, h) = (((w as f32 * scale) as u32).max(60), ((h as f32 * scale) as u32).max(60));
    let (cols, rows) = grid(n, w, h);
    let img = img.resize_exact(w, h, image::imageops::FilterType::CatmullRom).to_rgb8();
    let (cw, ch) = (w / cols, h / rows);
    let img = image::imageops::crop_imm(&img, (w - cw * cols) / 2, (h - ch * rows) / 2, cw * cols, ch * rows).to_image();
    let mut jpeg = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, 85).encode_image(&img).map_err(|e| format!("Không nén được ảnh: {e}"))?;
    Ok((cols as u8, rows as u8, jpeg))
}

#[derive(Clone, Debug)]
pub struct Piece {
    pub x: f32,
    pub y: f32,
    pub ver: u16,
    pub by: u8,
    /// Someone else has it in hand: who, where it is now, seconds since they last moved it.
    pub held: Option<(u8, f32, f32, f32)>,
    z: u32,
}

/// The pieces on the table, in picture pixels: the picture's place (`bx`, `by`) sits in the
/// middle of a `tw` x `th` table with the loose pieces around it.
pub struct Board {
    pub cols: usize,
    pub rows: usize,
    pub cw: f32,
    pub ch: f32,
    pub iw: f32,
    pub ih: f32,
    pub tw: f32,
    pub th: f32,
    pub bx: f32,
    pub by: f32,
    /// Tab of each edge between two pieces side by side (+1 out of the left one) and one above
    /// the other (+1 out of the top one).
    hz: Vec<i8>,
    vt: Vec<i8>,
    pub pieces: Vec<Piece>,
}

impl Board {
    pub fn new(cols: usize, rows: usize, cw: u32, ch: u32, seed: u32) -> Board {
        let (iw, ih) = (cw * cols as u32, ch * rows as u32);
        let (tw, th) = (iw * 2, ih + ih * 3 / 10);
        let (bx, by) = ((tw - iw) / 2, (th - ih) / 2);
        let mut rng = Rng::seeded(seed as u64 | 1);
        let mut sign = || if rng.chance(0.5) { 1 } else { -1 };
        let hz = (0..(cols - 1) * rows).map(|_| sign()).collect();
        let vt = (0..cols * (rows - 1)).map(|_| sign()).collect();
        let mut b = Board {
            cols,
            rows,
            cw: cw as f32,
            ch: ch as f32,
            iw: iw as f32,
            ih: ih as f32,
            tw: tw as f32,
            th: th as f32,
            bx: bx as f32,
            by: by as f32,
            hz,
            vt,
            pieces: Vec::new(),
        };
        let tab = b.margin();
        let n = cols * rows;
        let mut order: Vec<usize> = (0..n).collect();
        for i in (1..n).rev() {
            order.swap(i, (rng.next_u64() % (i as u64 + 1)) as usize);
        }
        let strip = b.bx;
        b.pieces = (0..n)
            .map(|i| {
                let slot = order[i];
                let left = slot % 2 == 0;
                let span = (strip - b.cw - 2.0 * tab).max(0.0);
                let x = tab + rng.range(0.0, 1.0) * span + if left { 0.0 } else { b.bx + b.iw };
                let y = tab + rng.range(0.0, 1.0) * (b.th - b.ch - 2.0 * tab).max(0.0);
                Piece { x: x.round(), y: y.round(), ver: 0, by: 0, held: None, z: slot as u32 }
            })
            .collect();
        b
    }

    /// Radius of a tab.
    pub fn rad(&self) -> f32 {
        0.2 * self.cw.min(self.ch)
    }

    /// How far a tab reaches out of its cell.
    pub fn margin(&self) -> f32 {
        self.rad() * 1.8
    }

    pub fn home(&self, i: usize) -> (f32, f32) {
        (self.bx + (i % self.cols) as f32 * self.cw, self.by + (i / self.cols) as f32 * self.ch)
    }

    pub fn placed(&self, i: usize) -> bool {
        let (hx, hy) = self.home(i);
        let p = &self.pieces[i];
        (p.x - hx).abs() < 0.5 && (p.y - hy).abs() < 0.5
    }

    pub fn placed_count(&self) -> usize {
        (0..self.pieces.len()).filter(|&i| self.placed(i)).count()
    }

    pub fn done(&self) -> bool {
        self.placed_count() == self.pieces.len()
    }

    /// Tabs of piece `i`: top, right, bottom, left (+1 out, -1 in, 0 flat border).
    fn sides(&self, i: usize) -> [i8; 4] {
        let (c, r) = (i % self.cols, i / self.cols);
        let h = |c: usize, r: usize| self.hz[r * (self.cols - 1) + c];
        let v = |c: usize, r: usize| self.vt[r * self.cols + c];
        [
            if r > 0 { -v(c, r - 1) } else { 0 },
            if c + 1 < self.cols { h(c, r) } else { 0 },
            if r + 1 < self.rows { v(c, r) } else { 0 },
            if c > 0 { -h(c - 1, r) } else { 0 },
        ]
    }

    /// Whether the point (`lx`, `ly`), from the top-left of piece `i`'s cell, is on the piece.
    pub fn inside(&self, i: usize, lx: f32, ly: f32) -> bool {
        let (cw, ch, rad) = (self.cw, self.ch, self.rad());
        let mut on = lx >= 0.0 && lx < cw && ly >= 0.0 && ly < ch;
        let mids = [(cw / 2.0, 0.0, 0.0, -1.0), (cw, ch / 2.0, 1.0, 0.0), (cw / 2.0, ch, 0.0, 1.0), (0.0, ch / 2.0, -1.0, 0.0)];
        for (s, (mx, my, nx, ny)) in self.sides(i).into_iter().zip(mids) {
            if s == 0 {
                continue;
            }
            let off = 0.75 * rad * s as f32;
            let (dx, dy) = (lx - (mx + nx * off), ly - (my + ny * off));
            if dx * dx + dy * dy < rad * rad {
                on = s > 0;
            }
        }
        on
    }

    /// Where a piece let go at (`x`, `y`) ends up: in its place when close, else on the table.
    pub fn settle(&self, i: usize, x: f32, y: f32) -> (f32, f32) {
        let (hx, hy) = self.home(i);
        if (x - hx).hypot(y - hy) < SNAP * self.cw.min(self.ch) {
            return (hx, hy);
        }
        self.on_board(x, y)
    }

    /// The nearest place on the table, in whole pixels.
    pub fn on_board(&self, x: f32, y: f32) -> (f32, f32) {
        let m = self.margin() * 0.5;
        (x.clamp(-m, self.tw - self.cw + m).round(), y.clamp(-m, self.th - self.ch + m).round())
    }

    /// Takes a drop when it is newer than what the piece has (a higher version, or the same one
    /// from a higher member id), so every computer ends with the same table.
    pub fn apply(&mut self, i: usize, x: f32, y: f32, ver: u16, by: u8) -> bool {
        let Some(p) = self.pieces.get_mut(i) else { return false };
        if (ver, by) <= (p.ver, p.by) {
            return false;
        }
        (p.x, p.y, p.ver, p.by) = (x, y, ver, by);
        true
    }

    pub fn state(&self) -> Vec<(u16, u16, u16, u8)> {
        self.pieces.iter().map(|p| (unit(p.x), unit(p.y), p.ver, p.by)).collect()
    }
}

/// A table position on the wire (positions are whole pixels, a little below zero at most).
fn unit(v: f32) -> u16 {
    (v + 1000.0).round().clamp(0.0, 65535.0) as u16
}

fn from_unit(v: u16) -> f32 {
    v as f32 - 1000.0
}

/// Where `n` pieces of `cw` x `ch` come to rest, bottom ones first: a heap against the
/// bottom-right corner of `area`, off `frame`.
fn heap(n: usize, cw: f32, ch: f32, area: RECT, frame: RECT, rng: &mut Rng) -> Vec<(f32, f32)> {
    let (left, top) = (area.left as f32, area.top as f32);
    let (right, bottom) = ((area.right as f32 - cw).max(left), (area.bottom as f32 - ch).max(top));
    let off_frame = |x: f32, y: f32| x + cw <= frame.left as f32 || x >= frame.right as f32 || y + ch <= frame.top as f32 || y >= frame.bottom as f32;
    let base = (1..).find(|b| b * (b + 1) / 2 >= n).unwrap_or(1);
    let mut out = Vec::with_capacity(n);
    for row in 0.. {
        let y = bottom - row as f32 * 0.7 * ch;
        if y < top || out.len() >= n {
            break;
        }
        for col in 0..base.saturating_sub(row).max(1) {
            let x = right - (col as f32 * 0.85 + rng.range(0.0, 0.3)) * cw;
            let y = (y - if row > 0 { rng.range(0.0, 0.2) * ch } else { 0.0 }).max(top);
            if x >= left && off_frame(x, y) && out.len() < n {
                out.push((x, y));
            }
        }
    }
    while out.len() < n {
        out.push((rng.range(left, right), bottom));
    }
    out
}

/// Places of `n` pieces of `cw` x `ch` laid side by side in a block around `c`, kept in `area`
/// when `c` is in it. Big blocks overlap rather than cover the screen.
fn block(n: usize, c: (f32, f32), cw: f32, ch: f32, gap: f32, area: RECT) -> Vec<(f32, f32)> {
    let (l, t, r, b) = (area.left as f32, area.top as f32, area.right as f32, area.bottom as f32);
    let cols = ((n as f32 * ch / cw).sqrt().ceil() as usize).clamp(1, n.max(1));
    let rows = n.div_ceil(cols).max(1);
    let step = |count: usize, size: f32, room: f32| (size + gap).min(room / count as f32).max(size * 0.4);
    let (sx, sy) = (step(cols, cw, (r - l) * 0.4), step(rows, ch, (b - t) * 0.5));
    let (w, h) = (sx * (cols - 1) as f32 + cw, sy * (rows - 1) as f32 + ch);
    let (mut x, mut y) = (c.0 - w / 2.0, c.1 - h / 2.0);
    if c.0 >= l && c.0 < r && c.1 >= t && c.1 < b {
        x = x.min(r - w).max(l);
        y = y.min(b - h).max(t);
    }
    (0..n).map(|i| (x + (i % cols) as f32 * sx, y + (i / cols) as f32 * sy)).collect()
}

/// What the user did on the puzzle window.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Ui {
    None,
    /// Put away for now (Esc), the puzzle goes on.
    Hide,
    /// Left the puzzle, or closed it after the end.
    Close,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Hit {
    Leave,
    Edge(bool, bool, bool, bool),
    Head,
    Nothing,
}

/// What the mouse is doing to the frame itself.
#[derive(Clone, Copy)]
enum Drag {
    /// Moving it, by this point of it.
    Move(f32, f32),
    /// Resizing it: press point, the frame on the screen then, and the edges held (left, right,
    /// top, bottom).
    Resize { from: (f32, f32), frame: RECT, edges: (bool, bool, bool, bool) },
}

struct Sprite {
    w: usize,
    h: usize,
    m: i32,
    px: Vec<u32>,
}

impl Sprite {
    /// Puts the piece into `buf` (`w` x `h`) at (`x0`, `y0`), or just its shape in `flat`.
    fn put(&self, buf: &mut [u32], w: i32, h: i32, x0: i32, y0: i32, flat: Option<u32>) {
        for (y, row) in self.px.chunks_exact(self.w).enumerate() {
            let ty = y0 + y as i32;
            if ty < 0 || ty >= h {
                continue;
            }
            for (x, &c) in row.iter().enumerate() {
                let tx = x0 + x as i32;
                if c != 0 && tx >= 0 && tx < w {
                    buf[(ty * w + tx) as usize] = flat.unwrap_or(c);
                }
            }
        }
    }
}

/// A loose piece lying on the screen, in a window of its own.
struct Loose {
    win: PetWindow,
    /// What is drawn in it: which sizing of the pieces, lifted, and who holds it.
    look: (u32, bool, Option<String>),
    /// Where the piece's cell is in the window, and where the window is on the screen.
    cell: (i32, i32),
    at: (i32, i32),
}

/// A loose piece on its way to its spot.
#[derive(Clone, Copy)]
struct Fly {
    x: f32,
    y: f32,
    vy: f32,
    /// Seconds before it starts.
    wait: f32,
    /// Falls and bounces, instead of sliding there.
    falls: bool,
}

struct Bit {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    color: u32,
    spin: f32,
}

/// A jigsaw put together by the whole room: the frame in one window, the loose pieces anywhere
/// on the screen.
pub struct Puzzle {
    pub id: u32,
    pub owner: u8,
    me: u8,
    title: String,
    /// The `Start` message, sent again to members who come later.
    pub start: Vec<u8>,
    board: Board,
    names: Vec<(u8, String)>,
    /// Windows of the loose pieces; owned by `win`, so they go before it.
    loose: Vec<Option<Loose>>,
    /// Where each loose piece lies on this screen. The room only knows it relative to the
    /// frame and near it, as the other screens have their own sizes and frames.
    spots: Vec<(f32, f32)>,
    fly: Vec<Option<Fly>>,
    /// Pieces the user is sweeping together with the right button, and where the cursor is.
    /// Tidying up is only seen on this screen, so the room is not told.
    bunch: Vec<usize>,
    hand: (f32, f32),
    /// The user knows how to sweep pieces together.
    swept: bool,
    /// Counts the sizings of the pieces, so their windows are drawn again after one.
    sizing: u32,
    area: RECT,
    win: PetWindow,
    fonts: [HFONT; 2],
    k: f32,
    s: f32,
    /// Height of the title bar, and width of the frame's border.
    head: i32,
    edge: i32,
    pos: (i32, i32),
    /// Smallest and biggest scale the window may be dragged to.
    range: (f32, f32),
    /// The picture at full size, scaled again into `pic` whenever the window is resized.
    img: image::RgbaImage,
    pic: Vec<u32>,
    pw: usize,
    ph: usize,
    bg: Vec<u32>,
    sprites: Vec<Sprite>,
    /// The piece in the user's hand: index, grip offset, where it is on the screen now.
    mine: Option<(usize, f32, f32, f32, f32)>,
    moved: bool,
    send_t: f32,
    out: Vec<(u8, Vec<u8>)>,
    /// Seconds since the last piece went in.
    end: Option<f32>,
    cheered: bool,
    confetti: Vec<Bit>,
    dirty: bool,
    pub hidden: bool,
    zc: u32,
    drag_win: Option<Drag>,
    /// Scale the window is being dragged to, taken up once per tick.
    want: Option<f32>,
    leave_btn: RECT,
    /// A button press waiting for its release.
    pressed: bool,
    rng: Rng,
}

impl Puzzle {
    /// Opens the puzzle of a `Start` message from `owner` (named `owner_name`) on `area`.
    #[allow(clippy::too_many_arguments)]
    pub fn open(start: &[u8], owner: u8, owner_name: &str, me: u8, names: Vec<(u8, String)>, area: RECT, k: f32) -> Option<Puzzle> {
        let Some(Msg::Start { id, cols, rows, seed, jpeg }) = Msg::decode(start) else { return None };
        let (cols, rows) = (cols as usize, rows as usize);
        if !(2..=20).contains(&cols) || !(2..=20).contains(&rows) || cols * rows > MAX_PIECES {
            return None;
        }
        let img = image::load_from_memory(&jpeg).ok()?.to_rgba8();
        if img.width() > 2400 || img.height() > 2400 {
            return None;
        }
        let (cw, ch) = (img.width() / cols as u32, img.height() / rows as u32);
        if cw < 8 || ch < 8 {
            return None;
        }
        let board = Board::new(cols, rows, cw, ch, seed);
        let head = (34.0 * k) as i32;
        let (aw, ah) = ((area.right - area.left) as f32, (area.bottom - area.top) as f32);
        let edge = (FRAME * k) as i32;
        let around = (head + 2 * edge) as f32;
        let biggest = (aw / board.tw).min((ah - around) / board.th);
        let s = ((aw * WINDOW_SHARE) / board.tw).min((ah * WINDOW_SHARE - around) / board.th);
        let smallest = (MIN_PIC * k / board.iw).min(s);
        let img = image::imageops::crop_imm(&img, 0, 0, board.iw as u32, board.ih as u32).to_image();
        let win = PetWindow::create(WinKind::Dialog);
        let fonts = [win::font((14.0 * k) as i32, true), win::font((12.0 * k) as i32, true)];
        let mut p = Puzzle {
            id,
            owner,
            me,
            title: format!("Ghép hình - ảnh của {owner_name}"),
            start: start.to_vec(),
            board,
            names,
            loose: (0..cols * rows).map(|_| None).collect(),
            spots: vec![(0.0, 0.0); cols * rows],
            fly: vec![None; cols * rows],
            bunch: Vec::new(),
            hand: (0.0, 0.0),
            swept: false,
            sizing: 0,
            area,
            win,
            fonts,
            k,
            s,
            head,
            edge,
            pos: (0, 0),
            range: (smallest, biggest),
            img,
            pic: Vec::new(),
            pw: 0,
            ph: 0,
            bg: Vec::new(),
            sprites: Vec::new(),
            mine: None,
            moved: false,
            send_t: 0.0,
            out: Vec::new(),
            end: None,
            cheered: false,
            confetti: Vec::new(),
            dirty: true,
            hidden: false,
            zc: (cols * rows) as u32,
            drag_win: None,
            want: None,
            leave_btn: RECT { left: 0, top: 0, right: 0, bottom: 0 },
            pressed: false,
            rng: Rng::new(),
        };
        p.fit(s);
        p.pos = (area.left + (aw as i32 - p.win.w) / 2, area.top + ((ah as i32 - p.win.h) / 2).max(0));
        p.rain();
        p.render();
        p.win.activate();
        Some(p)
    }

    /// Sizes the window for scale `s` and redraws the table and the pieces at it.
    fn fit(&mut self, s: f32) {
        self.s = s;
        let (w, h) = ((self.board.tw * s).round() as i32, (self.board.th * s).round() as i32 + self.head + 2 * self.edge);
        self.win.resize(w, h);
        let (pw, ph) = (((self.board.iw * s).round() as u32).max(1), ((self.board.ih * s).round() as u32).max(1));
        let scaled = image::imageops::resize(&self.img, pw, ph, image::imageops::FilterType::Triangle);
        self.pic = scaled.pixels().map(|p| 0xFF00_0000 | (p[0] as u32) << 16 | (p[1] as u32) << 8 | p[2] as u32).collect();
        (self.pw, self.ph) = (pw as usize, ph as usize);
        self.bg = self.background(w as usize, h as usize);
        self.sprites = (0..self.board.pieces.len()).map(|i| self.sprite(i)).collect();
        self.sizing += 1;
        win::set_resize_frame(self.hwnd(), self.edge, self.frame());
        self.dirty = true;
    }

    fn on_screen(&self, x: f32, y: f32) -> (f32, f32) {
        (self.pos.0 as f32 + x * self.s, (self.pos.1 + self.top()) as f32 + y * self.s)
    }

    fn on_table(&self, x: f32, y: f32) -> (f32, f32) {
        ((x - self.pos.0 as f32) / self.s, (y - (self.pos.1 + self.top()) as f32) / self.s)
    }

    /// Drops all the pieces from the top of the screen onto a heap in its corner.
    fn rain(&mut self) {
        let (cw, ch) = (self.board.cw * self.s, self.board.ch * self.s);
        let f = self.frame();
        let (x, y) = self.pos;
        let frame = RECT { left: f.left + x, top: f.top + y, right: f.right + x, bottom: f.bottom + y };
        let n = self.board.pieces.len();
        let spots = heap(n, cw, ch, self.area, frame, &mut self.rng);
        let mut order: Vec<usize> = (0..n).collect();
        order.sort_by_key(|&i| self.board.pieces[i].z);
        for (rank, (i, spot)) in order.into_iter().zip(spots).enumerate() {
            self.spots[i] = spot;
            let y = self.area.top as f32 - 2.0 * ch;
            self.fly[i] = Some(Fly { x: spot.0, y, vy: 0.0, wait: RAIN_TIME * rank as f32 / n as f32, falls: true });
        }
    }

    /// Where loose piece `i` is on the screen right now.
    fn lies(&self, i: usize) -> (f32, f32) {
        self.fly[i].map_or(self.spots[i], |f| (f.x, f.y))
    }

    fn fly_step(&mut self, dt: f32) {
        let (g, k) = (GRAVITY * self.k, self.k);
        for (fly, &(x, y)) in self.fly.iter_mut().zip(&self.spots) {
            let Some(f) = fly else { continue };
            if f.wait > 0.0 {
                f.wait -= dt;
                continue;
            }
            if f.falls {
                f.x = x;
                f.vy += g * dt;
                f.y += f.vy * dt;
                if f.y >= y {
                    (f.y, f.vy) = (y, -0.25 * f.vy);
                    if f.vy > -120.0 * k {
                        *fly = None;
                    }
                }
            } else {
                let t = 1.0 - (-SLIDE * dt).exp();
                (f.x, f.y) = (f.x + (x - f.x) * t, f.y + (y - f.y) * t);
                if (x - f.x).hypot(y - f.y) < 1.0 {
                    *fly = None;
                }
            }
        }
    }

    /// Sends piece `i` sliding from where it is to `spot`.
    fn slide(&mut self, i: usize, spot: (f32, f32)) {
        let (x, y) = self.lies(i);
        self.spots[i] = spot;
        self.fly[i] = Some(Fly { x, y, vy: 0.0, wait: 0.0, falls: false });
    }

    /// Moves the sweeping hand to `c`, taking along every free piece on its way.
    fn sweep(&mut self, c: (f32, f32)) {
        let from = self.hand;
        self.hand = c;
        let (cw, ch) = (self.board.cw * self.s, self.board.ch * self.s);
        let steps = ((c.0 - from.0).hypot(c.1 - from.1) / (0.2 * cw.min(ch)).max(1.0)).ceil().clamp(1.0, 400.0);
        for i in 0..self.board.pieces.len() {
            if self.loose[i].is_none() || self.board.pieces[i].held.is_some() || self.bunch.contains(&i) {
                continue;
            }
            let (x, y) = self.lies(i);
            let touched = (0..=steps as usize).any(|n| {
                let t = n as f32 / steps;
                let (px, py) = (from.0 + (c.0 - from.0) * t, from.1 + (c.1 - from.1) * t);
                self.board.inside(i, (px - x) / self.s, (py - y) / self.s)
            });
            if touched {
                self.zc += 1;
                self.board.pieces[i].z = self.zc;
                self.bunch.push(i);
                self.slide(i, (x, y));
            }
        }
        // A pile around the cursor, the pieces turned out like sunflower seeds.
        for (n, &i) in self.bunch.iter().enumerate() {
            let (a, r) = (n as f32 * 2.4, 0.14 * cw.min(ch) * (n as f32).sqrt());
            self.spots[i] = (c.0 - cw / 2.0 + r * a.cos(), c.1 - ch / 2.0 + r * a.sin());
        }
    }

    /// Lays the swept pieces out where the hand is.
    fn lay_bunch(&mut self) {
        let bunch = std::mem::take(&mut self.bunch);
        if bunch.is_empty() {
            return;
        }
        let (cw, ch) = (self.board.cw * self.s, self.board.ch * self.s);
        let places = block(bunch.len(), self.hand, cw, ch, self.board.margin() * self.s * 1.2, self.area);
        self.swept |= bunch.len() > 1;
        for (i, at) in bunch.into_iter().zip(places) {
            self.slide(i, at);
        }
        self.dirty = true;
    }

    /// Lays piece `i` where the room has it, kept on the screen.
    fn find_spot(&mut self, i: usize) {
        self.fly[i] = None;
        self.bunch.retain(|&b| b != i);
        let (x, y) = self.on_screen(self.board.pieces[i].x, self.board.pieces[i].y);
        let (a, cw, ch) = (self.area, self.board.cw * self.s, self.board.ch * self.s);
        self.spots[i] = (x.min(a.right as f32 - cw).max(a.left as f32), y.min(a.bottom as f32 - ch).max(a.top as f32));
    }

    /// How far down the window the top of the table is.
    fn top(&self) -> i32 {
        self.head + self.edge
    }

    /// The frame with its title bar, in the window.
    fn frame(&self) -> RECT {
        let (x, y) = ((self.board.bx * self.s).round() as i32, (self.board.by * self.s).round() as i32 + self.top());
        RECT { left: x - self.edge, top: y - self.edge - self.head, right: x + self.pw as i32 + self.edge, bottom: y + self.ph as i32 + self.edge }
    }

    /// The title bar: as wide as the frame, or a little wider over a narrow one.
    fn title_bar(&self) -> RECT {
        let f = self.frame();
        let more = (((MIN_HEAD * self.k) as i32).min(self.win.w) - (f.right - f.left)).max(0) / 2;
        RECT { left: f.left - more, top: f.top, right: f.right + more, bottom: f.top + self.head }
    }

    /// What is under (`x`, `y`) of the frame's window.
    fn under(&self, x: f32, y: f32) -> Hit {
        let (ix, iy) = (x as i32, y as i32);
        let within = |r: &RECT| ix >= r.left && ix < r.right && iy >= r.top && iy < r.bottom;
        if within(&self.leave_btn) {
            return Hit::Leave;
        }
        let f = self.frame();
        if within(&f) {
            let (l, r, t, b) = win::resize_zone(ix - f.left, iy - f.top, f.right - f.left, f.bottom - f.top, self.edge);
            if l || r || t || b {
                return Hit::Edge(l, r, t, b);
            }
        }
        if within(&self.title_bar()) { Hit::Head } else { Hit::Nothing }
    }

    /// The scale that brings the held edges to the cursor `c`, the picture keeping its shape.
    fn dragged_scale(&self, c: (f32, f32), from: (f32, f32), frame: RECT, edges: (bool, bool, bool, bool)) -> f32 {
        let (l, r, t, b) = edges;
        let (dx, dy) = (c.0 - from.0, c.1 - from.1);
        let (w, h) = (frame.right - frame.left - 2 * self.edge, frame.bottom - frame.top - 2 * self.edge - self.head);
        let across = (w as f32 + if l { -dx } else { dx }) / self.board.iw;
        let down = (h as f32 + if t { -dy } else { dy }) / self.board.ih;
        let s = match (l || r, t || b) {
            (true, true) => across.max(down),
            (true, false) => across,
            _ => down,
        };
        s.clamp(self.range.0, self.range.1)
    }

    pub fn hwnd(&self) -> usize {
        self.win.hwnd as usize
    }

    /// Whether `hwnd` is the frame's window or a piece's.
    pub fn owns(&self, hwnd: usize) -> bool {
        self.hwnd() == hwnd || self.piece_of(hwnd).is_some()
    }

    fn piece_of(&self, hwnd: usize) -> Option<usize> {
        self.loose.iter().position(|l| l.as_ref().is_some_and(|l| l.win.hwnd as usize == hwnd))
    }

    /// Messages for the room: (member or 0 for everyone, data).
    pub fn take_out(&mut self) -> Vec<(u8, Vec<u8>)> {
        std::mem::take(&mut self.out)
    }

    /// True once, when the last piece goes in.
    pub fn cheer(&mut self) -> bool {
        if self.end.is_some() && !self.cheered {
            self.cheered = true;
            return true;
        }
        false
    }

    pub fn finished(&self) -> bool {
        self.end.is_some()
    }

    /// Asks the room where the pieces are (after joining late).
    pub fn ask_state(&mut self) {
        self.out.push((0, Msg::Want { id: self.id }.encode()));
    }

    pub fn leave(&mut self) {
        self.out.push((0, Msg::Leave { id: self.id }.encode()));
    }

    pub fn show(&mut self) {
        self.hidden = false;
        win::show_window(self.hwnd(), true);
        self.dirty = true;
        self.render();
        self.win.activate();
    }

    fn hide(&mut self) {
        self.hidden = true;
        (self.drag_win, self.want) = (None, None);
        self.drop_mine();
        self.lay_bunch();
        self.fly.fill(None);
        self.loose.iter_mut().for_each(|l| *l = None);
        win::show_window(self.hwnd(), false);
    }

    /// The members still in the room: holds of those who left are let go.
    pub fn members(&mut self, names: Vec<(u8, String)>) {
        for p in &mut self.board.pieces {
            if p.held.is_some_and(|h| !names.iter().any(|n| n.0 == h.0)) {
                p.held = None;
                self.dirty = true;
            }
        }
        self.names = names;
    }

    pub fn receive(&mut self, from: u8, msg: Msg) {
        if msg.id() != self.id {
            return;
        }
        match msg {
            Msg::Want { .. } => self.out.push((from, Msg::State { id: self.id, pieces: self.board.state() }.encode())),
            Msg::State { pieces, .. } => {
                for (i, (x, y, ver, by)) in pieces.into_iter().enumerate() {
                    if self.mine.is_some_and(|m| m.0 == i) {
                        continue;
                    }
                    if self.board.apply(i, from_unit(x), from_unit(y), ver, by) {
                        self.find_spot(i);
                    }
                }
                self.dirty = true;
            }
            Msg::Move { piece, phase, x, y, ver, .. } => {
                let i = piece as usize;
                if i >= self.board.pieces.len() {
                    return;
                }
                let (x, y) = (from_unit(x), from_unit(y));
                if phase == DROP {
                    self.board.pieces[i].held = None;
                    if self.board.apply(i, x, y, ver, from) {
                        self.find_spot(i);
                    }
                } else {
                    if self.mine.is_some_and(|m| m.0 == i) && from > self.me {
                        // Both picked it up at once: the higher member id keeps it.
                        self.mine = None;
                    }
                    if self.mine.is_none_or(|m| m.0 != i) {
                        self.bunch.retain(|&b| b != i);
                        self.zc += 1;
                        let p = &mut self.board.pieces[i];
                        p.held = Some((from, x, y, 0.0));
                        p.z = self.zc;
                    }
                }
                self.dirty = true;
            }
            Msg::Leave { .. } => {
                for p in &mut self.board.pieces {
                    if p.held.is_some_and(|h| h.0 == from) {
                        p.held = None;
                    }
                }
                self.dirty = true;
            }
            Msg::Start { .. } => {}
        }
        self.check_end();
    }

    fn check_end(&mut self) {
        if self.end.is_none() && self.mine.is_none() && self.board.done() {
            self.end = Some(0.0);
            let w = self.win.w as f32;
            let colors = [0xFFFF_4D6D, 0xFFFF_D166, 0xFF06_D6A0, 0xFF11_8AB2, 0xFFEF_476F, 0xFFFF_FFFF, 0xFF9B_5DE5];
            self.confetti = (0..140)
                .map(|i| Bit {
                    x: self.rng.range(0.0, w),
                    y: -self.rng.range(0.0, 400.0 * self.k),
                    vx: self.rng.range(-40.0, 40.0) * self.k,
                    vy: self.rng.range(60.0, 160.0) * self.k,
                    color: colors[i % colors.len()],
                    spin: self.rng.range(0.0, 6.28),
                })
                .collect();
            if self.hidden {
                self.show();
            }
        }
    }

    fn drop_mine(&mut self) {
        let Some((i, _, _, x, y)) = self.mine.take() else { return };
        self.spots[i] = (x, y);
        let (x, y) = self.on_table(x, y);
        let (x, y) = self.board.settle(i, x, y);
        let ver = self.board.pieces[i].ver.wrapping_add(1).max(1);
        self.board.apply(i, x, y, ver, self.me);
        self.out.push((0, Msg::Move { id: self.id, piece: i as u16, phase: DROP, x: unit(x), y: unit(y), ver }.encode()));
        self.dirty = true;
        self.check_end();
    }

    /// Mouse and keys on `hwnd`, the frame or a piece, `c` on the screen.
    pub fn event(&mut self, hwnd: usize, kind: EvKind, c: (f32, f32)) -> Ui {
        let (lx, ly) = (c.0 - self.pos.0 as f32, c.1 - self.pos.1 as f32);
        match kind {
            EvKind::LDown => {
                if let Some(i) = self.piece_of(hwnd) {
                    if self.board.pieces[i].held.is_none() {
                        let (x, y) = self.lies(i);
                        self.fly[i] = None;
                        self.mine = Some((i, c.0 - x, c.1 - y, x, y));
                        self.say_mine(GRAB);
                        self.place_loose();
                    }
                    return Ui::None;
                }
                match self.under(lx, ly) {
                    Hit::Leave => self.pressed = true,
                    Hit::Edge(l, r, t, b) => {
                        let f = self.frame();
                        let (x, y) = self.pos;
                        let frame = RECT { left: f.left + x, top: f.top + y, right: f.right + x, bottom: f.bottom + y };
                        self.drag_win = Some(Drag::Resize { from: c, frame, edges: (l, r, t, b) });
                    }
                    Hit::Head => self.drag_win = Some(Drag::Move(lx, ly)),
                    Hit::Nothing => {}
                }
            }
            EvKind::Move => {
                if let Some(Drag::Resize { from, frame, edges }) = self.drag_win {
                    self.want = Some(self.dragged_scale(c, from, frame, edges));
                } else if let Some(Drag::Move(ox, oy)) = self.drag_win {
                    self.pos = ((c.0 - ox) as i32, (c.1 - oy) as i32);
                    self.win.move_to(self.pos.0, self.pos.1);
                } else if let Some((i, ox, oy, _, _)) = self.mine {
                    self.mine = Some((i, ox, oy, c.0 - ox, c.1 - oy));
                    self.moved = true;
                    self.place_loose();
                } else if !self.bunch.is_empty() {
                    self.sweep(c);
                    self.place_loose();
                }
            }
            EvKind::RDown => {
                if self.piece_of(hwnd).is_some() && self.mine.is_none() && self.drag_win.is_none() {
                    self.hand = c;
                    self.sweep(c);
                    // By the frame's window: a piece's one goes when someone puts it in its place.
                    win::capture_mouse(self.hwnd());
                }
            }
            EvKind::RUp => {
                self.lay_bunch();
                win::release_mouse(self.hwnd());
            }
            EvKind::LUp | EvKind::CaptureLost => {
                self.lay_bunch();
                if self.drag_win.is_some() {
                    self.resize_step();
                    self.drag_win = None;
                    return Ui::None;
                }
                if self.mine.is_some() {
                    self.drop_mine();
                    return Ui::None;
                }
                if std::mem::take(&mut self.pressed) && kind == EvKind::LUp && self.under(lx, ly) == Hit::Leave {
                    return Ui::Close;
                }
            }
            EvKind::Escape => {
                if self.end.is_some() {
                    return Ui::Close;
                }
                self.hide();
                return Ui::Hide;
            }
            _ => {}
        }
        Ui::None
    }

    /// Tells the room where the piece in hand is, as near the frame as their tables reach.
    fn say_mine(&mut self, phase: u8) {
        let Some((i, _, _, x, y)) = self.mine else { return };
        let (x, y) = self.on_table(x, y);
        let (x, y) = self.board.on_board(x, y);
        let ver = if phase == GRAB { self.board.pieces[i].ver } else { 0 };
        self.out.push((0, Msg::Move { id: self.id, piece: i as u16, phase, x: unit(x), y: unit(y), ver }.encode()));
    }

    /// Takes up the size the frame was last dragged to, the edges across from the held ones
    /// staying where they are.
    fn resize_step(&mut self) {
        let (Some(s), Some(Drag::Resize { frame, edges, .. })) = (self.want.take(), self.drag_win) else { return };
        if (s - self.s).abs() * self.board.tw < 0.5 {
            return;
        }
        // The loose pieces grow or shrink about their middles.
        let (dx, dy) = ((self.s - s) * self.board.cw / 2.0, (self.s - s) * self.board.ch / 2.0);
        self.spots.iter_mut().for_each(|p| *p = (p.0 + dx, p.1 + dy));
        self.fit(s);
        let f = self.frame();
        let x = if edges.0 { frame.right - f.right } else { frame.left - f.left };
        let y = if edges.2 { frame.bottom - f.bottom } else { frame.top - f.top };
        self.pos = (x, y);
    }

    pub fn tick(&mut self, dt: f32) {
        self.resize_step();
        self.fly_step(dt);
        self.send_t -= dt;
        if self.moved && self.send_t <= 0.0 {
            self.say_mine(DRAG);
            self.moved = false;
            self.send_t = SEND_EVERY;
        }
        for p in &mut self.board.pieces {
            if let Some(h) = &mut p.held {
                h.3 += dt;
                if h.3 > HOLD_LOST {
                    p.held = None;
                    self.dirty = true;
                }
            }
        }
        if let Some(t) = &mut self.end {
            *t += dt;
            if *t < PARTY_TIME + 0.5 {
                self.dirty = true;
            }
            let (h, g) = (self.win.h as f32, 90.0 * self.k);
            for b in &mut self.confetti {
                b.vy += g * dt * 0.3;
                b.x += b.vx * dt;
                b.y += b.vy * dt;
                b.spin += dt * 5.0;
                if b.y > h && *t < PARTY_TIME - 2.0 {
                    b.y = -10.0;
                }
            }
        }
        if self.hidden {
            return;
        }
        if self.dirty {
            self.render();
        } else {
            self.place_loose();
        }
    }

    /// The empty frame with its cells; everything around it is see-through, clicks included.
    fn background(&self, w: usize, h: usize) -> Vec<u32> {
        let mut bg = vec![0u32; w * h];
        let mut fill = |r: RECT, color: u32| {
            for y in r.top.max(0)..r.bottom.min(h as i32) {
                for x in r.left.max(0)..r.right.min(w as i32) {
                    bg[y as usize * w + x as usize] = color;
                }
            }
        };
        let f = self.frame();
        fill(f, FRAME_COLOR);
        fill(self.title_bar(), FRAME_COLOR);
        let (x0, y0) = (f.left + self.edge, f.top + self.head + self.edge);
        let (x1, y1) = (x0 + self.pw as i32, y0 + self.ph as i32);
        fill(RECT { left: x0, top: y0, right: x1, bottom: y1 }, TRAY);
        for c in 1..self.board.cols {
            let x = x0 + (c as f32 * self.board.cw * self.s).round() as i32;
            fill(RECT { left: x, top: y0, right: x + 1, bottom: y1 }, TRAY_LINE);
        }
        for r in 1..self.board.rows {
            let y = y0 + (r as f32 * self.board.ch * self.s).round() as i32;
            fill(RECT { left: x0, top: y, right: x1, bottom: y + 1 }, TRAY_LINE);
        }
        bg
    }

    /// Piece `i` cut out of the picture at window scale, with an outline and a bevel.
    fn sprite(&self, i: usize) -> Sprite {
        let b = &self.board;
        let s = self.s;
        let m = (b.margin() * s).ceil() as i32 + 1;
        let (w, h) = ((b.cw * s).ceil() as i32 + 2 * m, (b.ch * s).ceil() as i32 + 2 * m);
        let (ox, oy) = (((i % b.cols) as f32 * b.cw * s).round() as i32, ((i / b.cols) as f32 * b.ch * s).round() as i32);
        let mask: Vec<bool> = (0..h).flat_map(|y| (0..w).map(move |x| (x, y))).map(|(x, y)| b.inside(i, (x - m) as f32 / s + 0.5 / s, (y - m) as f32 / s + 0.5 / s)).collect();
        let at = |x: i32, y: i32| x >= 0 && y >= 0 && x < w && y < h && mask[(y * w + x) as usize];
        let mut px = vec![0u32; (w * h) as usize];
        for y in 0..h {
            for x in 0..w {
                if !at(x, y) {
                    continue;
                }
                let sx = (ox + x - m).clamp(0, self.pw as i32 - 1) as usize;
                let sy = (oy + y - m).clamp(0, self.ph as i32 - 1) as usize;
                let c = self.pic[sy * self.pw + sx];
                let edge = !at(x - 1, y) || !at(x + 1, y) || !at(x, y - 1) || !at(x, y + 1);
                px[(y * w + x) as usize] = if edge {
                    shade(c, 0.4)
                } else if !at(x - 2, y) || !at(x, y - 2) {
                    mix(c, 0xFFFF_FFFF, 0.35)
                } else if !at(x + 2, y) || !at(x, y + 2) {
                    shade(c, 0.72)
                } else {
                    c
                };
            }
        }
        Sprite { w: w as usize, h: h as usize, m, px }
    }

    /// Windows of the loose pieces: opened, drawn again, moved or closed as needed.
    fn place_loose(&mut self) {
        let mut order: Vec<usize> = (0..self.board.pieces.len()).collect();
        order.sort_by_key(|&i| self.board.pieces[i].z);
        for i in order {
            let mine = self.mine.filter(|m| m.0 == i);
            let held = self.board.pieces[i].held;
            if self.end.is_some() || (self.board.placed(i) && mine.is_none() && held.is_none()) {
                self.loose[i] = None;
                continue;
            }
            let (x, y) = match (mine, held) {
                (Some(m), _) => (m.3, m.4),
                (_, Some((_, x, y, _))) => self.on_screen(x, y),
                _ => self.lies(i),
            };
            let lifted = mine.is_some() || held.is_some() || self.bunch.contains(&i);
            let name = if mine.is_some() { None } else { held.map(|h| self.name(h.0)) };
            let look = (self.sizing, lifted, name);
            let fresh = self.loose[i].is_none();
            let mut l = self.loose[i].take().unwrap_or_else(|| {
                let win = PetWindow::create(WinKind::Pet);
                win::set_owner(win.hwnd as usize, self.hwnd());
                Loose { win, look: (0, false, None), cell: (0, 0), at: (0, 0) }
            });
            let redraw = fresh || l.look != look;
            if redraw {
                if lifted && !l.look.1 {
                    l.win.keep_on_top();
                }
                l.look = look;
                self.draw_loose(i, &mut l);
            }
            let at = (x.round() as i32 - l.cell.0, y.round() as i32 - l.cell.1);
            if redraw {
                l.win.present(at.0, at.1);
            } else if at != l.at {
                l.win.move_to(at.0, at.1);
            }
            l.at = at;
            self.loose[i] = Some(l);
        }
    }

    /// Draws piece `i` in its window, with its shadow when lifted and its holder's name above.
    fn draw_loose(&self, i: usize, l: &mut Loose) {
        let k = self.k;
        let sp = &self.sprites[i];
        let pad = (6.0 * k) as i32;
        let tag = l.look.2.as_ref().map(|n| {
            let (tw, th) = win::measure_text(self.win.dc(), self.fonts[1], n, 4000);
            (n.clone(), tw + (12.0 * k) as i32, th + (4.0 * k) as i32)
        });
        let (tag_w, tag_h) = tag.as_ref().map_or((0, 0), |t| (t.1, t.2));
        let (w, h) = ((sp.w as i32 + 2 * pad).max(tag_w), sp.h as i32 + 2 * pad + tag_h);
        l.win.resize(w, h);
        let (x0, y0) = ((w - sp.w as i32) / 2, tag_h + pad);
        l.cell = (x0 + sp.m, y0 + sp.m);
        let mut out = vec![0u32; (w * h) as usize];
        if l.look.1 {
            let (lift, d) = ((4.0 * k) as i32, (1.0 * k).ceil() as i32);
            sp.put(&mut out, w, h, x0 + d, y0 + d, Some(SHADOW));
            sp.put(&mut out, w, h, x0 - lift, y0 - lift, None);
        } else {
            sp.put(&mut out, w, h, x0, y0, None);
        }
        let mut texts = Vec::new();
        if let Some((name, tw, th)) = tag {
            let r = RECT { left: (w - tw) / 2, top: 0, right: (w + tw) / 2, bottom: th };
            pill(&mut out, w, h, r, FRAME_COLOR);
            texts.push((1, name, r, 0xFFD166, true));
        }
        write_texts(&mut l.win, &self.fonts, &mut out, &texts);
        l.win.buffer().copy_from_slice(&out);
    }

    fn name(&self, id: u8) -> String {
        self.names.iter().find(|n| n.0 == id).map(|n| n.1.clone()).unwrap_or_else(|| "Bạn".into())
    }

    fn render(&mut self) {
        self.dirty = false;
        let (w, h) = (self.win.w, self.win.h);
        let k = self.k;
        let mut out = self.bg.clone();
        let mut texts: Vec<(usize, String, RECT, u32, bool)> = Vec::new();
        let placed = self.board.placed_count();
        let n = self.board.pieces.len();

        let bar = self.title_bar();
        let pad = (10.0 * k) as i32;
        let bh = (24.0 * k) as i32;
        let mut right = bar.right - pad;
        let top = bar.top + (self.head - bh) / 2 + self.edge / 4;
        let btn = RECT { left: right - (78.0 * k) as i32, top, right, bottom: top + bh };
        let (title, label, color) = if self.end.is_some() { ("Hoàn thành!".to_string(), "Xong", 0xFF06_D6A0) } else { (self.title.clone(), "Rời bàn", 0xFFFF_4D6D) };
        pill(&mut out, w, h, btn, color);
        texts.push((1, label.into(), btn, 0xFFFFFF, true));
        self.leave_btn = btn;
        right = btn.left - pad;
        let count = format!("{placed}/{n} mảnh");
        let (cw, _) = win::measure_text(self.win.dc(), self.fonts[1], &count, 4000);
        texts.push((1, count, RECT { left: right - cw, top, right: right + 2, bottom: top + bh }, 0xFFD166, false));
        texts.push((0, title, RECT { left: bar.left + pad, top, right: right - cw - pad, bottom: top + bh }, if self.end.is_some() { 0xFFD166 } else { 0xFFFFFF }, false));
        if placed == 0 && !self.swept && self.end.is_none() {
            let f = self.frame();
            let hint = "Giữ chuột phải quét qua các mảnh để gom";
            if win::measure_text(self.win.dc(), self.fonts[1], hint, 4000).0 < self.pw as i32 {
                texts.push((1, hint.into(), RECT { top: f.top + self.head, ..f }, 0xBFE3D8, true));
            }
        }
        write_texts(&mut self.win, &self.fonts, &mut out, &texts);

        for i in (0..n).filter(|&i| self.board.placed(i) && self.board.pieces[i].held.is_none()) {
            let (hx, hy) = self.board.home(i);
            let sp = &self.sprites[i];
            let (x, y) = ((hx * self.s).round() as i32 - sp.m, (hy * self.s).round() as i32 - sp.m + self.top());
            sp.put(&mut out, w, h, x, y, None);
        }

        if let Some(t) = self.end {
            let fade = (t / FADE_TIME).min(1.0);
            let f = self.frame();
            let (x0, y0) = ((f.left + self.edge) as usize, (f.top + self.head + self.edge) as usize);
            for y in 0..self.ph {
                for x in 0..self.pw {
                    if let Some(o) = out.get_mut((y0 + y) * w as usize + x0 + x) {
                        *o = mix(*o, self.pic[y * self.pw + x], fade);
                    }
                }
            }
            for b in &self.confetti {
                let (cw, ch) = ((5.0 * k) as i32, ((3.0 + 3.0 * b.spin.sin().abs()) * k) as i32);
                for y in (b.y as i32).max(0)..(b.y as i32 + ch).min(h) {
                    for x in (b.x as i32).max(0)..(b.x as i32 + cw).min(w) {
                        out[(y * w + x) as usize] = b.color;
                    }
                }
            }
        }
        self.win.buffer().copy_from_slice(&out);
        self.win.present(self.pos.0, self.pos.1);
        self.place_loose();
    }
}

/// Writes `texts` (font, text, box, color, centered) into `out`, over opaque parts of it, using
/// `win` of the same size to draw them.
fn write_texts(win: &mut PetWindow, fonts: &[HFONT; 2], out: &mut [u32], texts: &[(usize, String, RECT, u32, bool)]) {
    if texts.is_empty() {
        return;
    }
    win.buffer().copy_from_slice(out);
    let dc = win.dc();
    for (f, text, r, color, center) in texts {
        let (tw, th) = win::measure_text(dc, fonts[*f], text, 4000);
        let (cx, cy) = ((r.left + r.right) / 2, (r.top + r.bottom) / 2);
        let r = if *center { RECT { left: cx - tw / 2, right: cx + tw / 2 + 2, top: cy - th / 2, bottom: cy + th / 2 + 2 } } else { RECT { top: cy - th / 2, bottom: cy + th / 2 + 2, ..*r } };
        win::draw_text(dc, fonts[*f], text, r, *color);
    }
    // GDI leaves the alpha of the text at 0: the alpha from before it is kept.
    for (o, c) in out.iter_mut().zip(win.buffer().iter()) {
        *o = (*o & 0xFF00_0000) | (c & 0x00FF_FFFF);
    }
}

impl Drop for Puzzle {
    fn drop(&mut self) {
        self.loose.clear();
        win::set_resize_grip(self.hwnd(), 0);
        for f in self.fonts {
            win::delete_font(f);
        }
    }
}

fn shade(c: u32, f: f32) -> u32 {
    let ch = |s: u32| (((c >> s) & 0xFF) as f32 * f).clamp(0.0, 255.0) as u32;
    (c & 0xFF00_0000) | ch(16) << 16 | ch(8) << 8 | ch(0)
}

fn mix(a: u32, b: u32, t: f32) -> u32 {
    let ch = |s: u32| ((((a >> s) & 0xFF) as f32) * (1.0 - t) + (((b >> s) & 0xFF) as f32) * t) as u32;
    0xFF00_0000 | ch(16) << 16 | ch(8) << 8 | ch(0)
}

/// A rounded button.
fn pill(buf: &mut [u32], w: i32, h: i32, r: RECT, color: u32) {
    let rad = ((r.bottom - r.top) as f32 / 2.0).min(10.0);
    for y in r.top.max(0)..r.bottom.min(h) {
        for x in r.left.max(0)..r.right.min(w) {
            let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
            let qx = ((fx - (r.left + r.right) as f32 / 2.0).abs() - ((r.right - r.left) as f32 / 2.0 - rad)).max(0.0);
            let qy = ((fy - (r.top + r.bottom) as f32 / 2.0).abs() - ((r.bottom - r.top) as f32 / 2.0 - rad)).max(0.0);
            if qx * qx + qy * qy <= rad * rad {
                buf[(y * w + x) as usize] = color;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn messages_survive_the_wire() {
        let all = [
            Msg::Start { id: 7, cols: 6, rows: 4, seed: 99, jpeg: vec![1, 2, 3] },
            Msg::Want { id: 7 },
            Msg::State { id: 7, pieces: vec![(1, 2, 3, 4), (500, 600, 7, 2)] },
            Msg::Move { id: 7, piece: 12, phase: DROP, x: 1200, y: 1300, ver: 5 },
            Msg::Leave { id: 7 },
        ];
        for m in all {
            assert_eq!(Msg::decode(&m.encode()), Some(m));
        }
    }

    #[test]
    fn the_grid_has_about_the_asked_pieces_and_square_cells() {
        for n in SIZES {
            for (w, h) in [(720, 480), (480, 720), (720, 720), (720, 300)] {
                let (c, r) = grid(n, w, h);
                assert!((c * r).abs_diff(n) as f32 <= n as f32 * 0.35, "{n} {w}x{h}: {c}x{r}");
                let aspect = (w as f32 / c as f32) / (h as f32 / r as f32);
                assert!((0.5..2.0).contains(&aspect), "{n} {w}x{h}: {c}x{r}");
            }
        }
    }

    #[test]
    fn neighbouring_pieces_fit_together() {
        let b = Board::new(5, 4, 40, 30, 1234);
        // Every point of the picture belongs to exactly one piece.
        for y in 0..(b.ih as i32) {
            for x in 0..(b.iw as i32) {
                let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
                let owners = (0..b.pieces.len())
                    .filter(|&i| {
                        let (hx, hy) = (b.cw * (i % b.cols) as f32, b.ch * (i / b.cols) as f32);
                        b.inside(i, fx - hx, fy - hy)
                    })
                    .count();
                assert_eq!(owners, 1, "at {x},{y}");
            }
        }
    }

    #[test]
    fn pieces_start_off_the_picture_and_snap_in_when_close() {
        let mut b = Board::new(6, 4, 40, 40, 5);
        assert_eq!(b.placed_count(), 0);
        for (i, p) in b.pieces.iter().enumerate() {
            let inside_board = p.x + b.cw > b.bx && p.x < b.bx + b.iw;
            assert!(!inside_board, "piece {i} starts on the picture");
            assert!(p.y >= 0.0 && p.y + b.ch <= b.th);
        }
        let (hx, hy) = b.home(3);
        let (x, y) = b.settle(3, hx + 5.0, hy - 4.0);
        assert_eq!((x, y), (hx, hy));
        assert!(b.apply(3, x, y, 1, 2));
        assert!(b.placed(3));
        let (x, y) = b.settle(4, 10.0, 10.0);
        assert_eq!((x, y), (10.0, 10.0));
    }

    #[test]
    fn two_computers_agree_after_moves_arrive_in_any_order() {
        let mut a = Board::new(4, 3, 30, 30, 8);
        let mut b = Board::new(4, 3, 30, 30, 8);
        let moves = [(2usize, 10.0, 20.0, 1u16, 2u8), (2, 50.0, 60.0, 1, 3), (5, 70.0, 10.0, 1, 2), (2, 5.0, 5.0, 2, 2)];
        for m in moves {
            a.apply(m.0, m.1, m.2, m.3, m.4);
        }
        for m in moves.iter().rev() {
            b.apply(m.0, m.1, m.2, m.3, m.4);
        }
        assert_eq!(a.state(), b.state());
        let mut c = Board::new(4, 3, 30, 30, 8);
        for (i, (x, y, ver, by)) in a.state().into_iter().enumerate() {
            c.apply(i, from_unit(x), from_unit(y), ver, by);
        }
        assert_eq!(c.state(), a.state());
    }

    #[test]
    fn new_pieces_heap_up_in_the_corner_off_the_frame() {
        let area = RECT { left: 100, top: 0, right: 2020, bottom: 1040 };
        let frame = RECT { left: 660, top: 230, right: 1460, bottom: 810 };
        for (n, cw, ch) in [(12, 190.0, 170.0), (24, 130.0, 130.0), (48, 95.0, 90.0), (96, 66.0, 65.0)] {
            let spots = heap(n, cw, ch, area, frame, &mut Rng::seeded(3));
            assert_eq!(spots.len(), n);
            for &(x, y) in &spots {
                assert!(x >= 100.0 && x + cw <= 2020.0 && y >= 0.0 && y + ch <= 1040.0, "{n}: {x},{y} is off the screen");
                assert!(x >= 1460.0 || y >= 810.0 || x + cw <= 660.0 || y + ch <= 230.0, "{n}: {x},{y} is on the frame");
            }
            let mid = spots.iter().fold((0.0, 0.0), |m, p| (m.0 + p.0 / n as f32, m.1 + p.1 / n as f32));
            assert!(mid.0 > 1300.0 && mid.1 > 600.0, "{n}: the heap is around {mid:?}");
        }
    }

    #[test]
    fn swept_pieces_lie_side_by_side_on_the_screen() {
        let area = RECT { left: 0, top: 0, right: 1920, bottom: 1040 };
        let at = block(6, (900.0, 500.0), 100.0, 90.0, 30.0, area);
        for (i, a) in at.iter().enumerate() {
            for b in &at[..i] {
                assert!((a.0 - b.0).abs() >= 100.0 || (a.1 - b.1).abs() >= 90.0, "{a:?} covers {b:?}");
            }
        }
        for n in [1, 2, 24, 96] {
            for (x, y) in block(n, (1910.0, 1030.0), 66.0, 65.0, 25.0, area) {
                assert!(x >= 0.0 && x + 66.0 <= 1920.5 && y >= 0.0 && y + 65.0 <= 1040.5, "{n}: {x},{y}");
            }
        }
    }

    impl Puzzle {
        fn piece_hwnd(&self, i: usize) -> usize {
            self.loose[i].as_ref().unwrap().win.hwnd as usize
        }
    }

    /// The frame and the loose pieces as they lie on a 1920x1040 screen.
    fn save_screen(p: &mut Puzzle, path: String) {
        let mut img = image::RgbaImage::from_pixel(1920, 1040, image::Rgba([150, 180, 220, 255]));
        let mut put = |win: &mut PetWindow, at: (i32, i32)| {
            let (w, h) = (win.w as u32, win.h as u32);
            let buf = win.buffer();
            let part = image::RgbaImage::from_fn(w, h, |x, y| {
                let c = buf[(y * w + x) as usize];
                image::Rgba([(c >> 16) as u8, (c >> 8) as u8, c as u8, (c >> 24) as u8])
            });
            image::imageops::overlay(&mut img, &part, at.0 as i64, at.1 as i64);
        };
        put(&mut p.win, p.pos);
        for l in p.loose.iter_mut().flatten() {
            put(&mut l.win, l.at);
        }
        img.save(path).unwrap();
    }

    #[test]
    #[ignore]
    fn puzzle_preview() {
        let dir = std::env::var("MPETS_PREVIEW").expect("MPETS_PREVIEW");
        let path = std::path::Path::new(&dir).join("src.png");
        image::RgbImage::from_fn(800, 560, |x, y| {
            let d = ((x as f32 - 400.0).hypot(y as f32 - 280.0) / 40.0) as u32;
            image::Rgb([(x / 4) as u8, (120 + d * 20 % 120) as u8, (255 - y / 3) as u8])
        })
        .save(&path)
        .unwrap();
        let (cols, rows, jpeg) = prepare(&path, 24).unwrap();
        let start = Msg::Start { id: 1, cols, rows, seed: 42, jpeg }.encode();
        let area = RECT { left: 0, top: 0, right: 1920, bottom: 1040 };
        let mut p = Puzzle::open(&start, 2, "Mèo", 1, vec![(1, "Tôi".into()), (2, "Mèo".into())], area, 1.25).unwrap();
        for (frames, name) in [(18, "fall"), (60, "heap")] {
            for _ in 0..frames {
                p.tick(1.0 / 40.0);
            }
            save_screen(&mut p, format!("{dir}/puzzle_{name}.png"));
        }
        assert!(p.fly.iter().all(Option::is_none), "the pieces have landed");
        // A sweep from the bottom right corner to the left, let go at the left of the screen.
        let first = (0..24).max_by(|&a, &b| p.spots[a].0.total_cmp(&p.spots[b].0)).unwrap();
        let (hwnd, (x, y)) = (p.piece_hwnd(first), p.spots[first]);
        p.take_out();
        p.event(hwnd, EvKind::RDown, (x + 30.0, y + 30.0));
        p.event(p.hwnd(), EvKind::Move, (1300.0, y + 30.0));
        p.event(p.hwnd(), EvKind::Move, (250.0, 500.0));
        let n = p.bunch.len();
        assert!(n >= 4, "{n} pieces swept");
        for _ in 0..20 {
            p.tick(1.0 / 40.0);
        }
        save_screen(&mut p, format!("{dir}/puzzle_sweep.png"));
        let taken = p.bunch[0];
        p.receive(2, Msg::Move { id: 1, piece: taken as u16, phase: GRAB, x: unit(50.0), y: unit(50.0), ver: 0 });
        assert!(!p.bunch.contains(&taken), "someone else took it");
        p.receive(2, Msg::Leave { id: 1 });
        p.event(p.hwnd(), EvKind::RUp, (250.0, 500.0));
        for _ in 0..40 {
            p.tick(1.0 / 40.0);
        }
        assert!(p.bunch.is_empty() && p.take_out().is_empty());
        assert_eq!(p.spots.iter().filter(|s| s.0 < 700.0).count(), n, "all of them lie there");
        save_screen(&mut p, format!("{dir}/puzzle_swept.png"));
        for i in 0..8 {
            let (x, y) = p.board.home(i);
            p.board.apply(i, x, y, 1, 1);
        }
        p.board.pieces[10].held = Some((2, p.board.bx + 30.0, p.board.by + 200.0, 0.0));
        let far = p.piece_hwnd(12);
        let (x, y) = p.spots[12];
        for (kind, c) in [(EvKind::LDown, (x + 9.0, y + 9.0)), (EvKind::Move, (109.0, 809.0)), (EvKind::LUp, (109.0, 809.0))] {
            p.event(far, kind, c);
        }
        assert_eq!(p.spots[12], (100.0, 800.0), "a piece stays where it is put");
        let (x, y) = p.on_screen(p.board.bx + 220.0, p.board.by + 120.0);
        p.mine = Some((11, 0.0, 0.0, x, y));
        p.render();
        save_screen(&mut p, format!("{dir}/puzzle_play.png"));
        p.mine = None;
        // Dragging the bottom-right corner in, as small as it goes.
        let (w, h) = (p.win.w, p.win.h);
        let f = p.frame();
        let corner = ((p.pos.0 + f.right - 2) as f32, (p.pos.1 + f.bottom - 2) as f32);
        let left_top = |p: &Puzzle| (p.pos.0 + p.frame().left, p.pos.1 + p.frame().top);
        p.event(p.hwnd(), EvKind::LDown, corner);
        for far in [300.0, 5000.0] {
            let at = left_top(&p);
            p.event(p.hwnd(), EvKind::Move, (corner.0 - far, corner.1 - far));
            let t = std::time::Instant::now();
            p.tick(0.02);
            println!("{}x{} in {:?}", p.win.w, p.win.h, t.elapsed());
            assert_eq!(left_top(&p), at, "the top-left corner stays");
            assert!(p.win.w < w && p.win.h < h);
        }
        p.event(p.hwnd(), EvKind::LUp, corner);
        assert_eq!(p.loose.iter().flatten().count(), p.board.pieces.len() - 8);
        save_screen(&mut p, format!("{dir}/puzzle_small.png"));
        for i in 0..p.board.pieces.len() {
            let (x, y) = p.board.home(i);
            p.board.apply(i, x, y, 2, 1);
        }
        p.board.pieces[10].held = None;
        p.check_end();
        for _ in 0..60 {
            p.tick(1.0 / 30.0);
        }
        assert!(p.loose.iter().all(Option::is_none));
        save_screen(&mut p, format!("{dir}/puzzle_done.png"));
    }

    #[test]
    fn a_picture_is_made_ready_to_share() {
        let dir = std::env::temp_dir().join("mpets-puzzle-test");
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("pic.png");
        image::RgbImage::from_fn(900, 600, |x, y| image::Rgb([(x % 256) as u8, (y % 256) as u8, 90])).save(&path).unwrap();
        let (cols, rows, jpeg) = prepare(&path, 24).unwrap();
        let img = image::load_from_memory(&jpeg).unwrap();
        assert_eq!(img.width() % cols as u32, 0);
        assert_eq!(img.height() % rows as u32, 0);
        assert!(img.width().max(img.height()) <= MAX_SIDE as u32);
        assert!(jpeg.len() < 400_000);
    }
}
