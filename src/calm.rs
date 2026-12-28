use crate::win::RECT;
use crate::win::HFONT;

use crate::character::Key;
use crate::sound::Sfx;
use crate::win::{self, EvKind, PetWindow, WinKind};

/// Quiet things to do, alone or with the room: each is a scene in a strip above the taskbar
/// where the pets of everyone taking part sit together.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CalmKind {
    Pray,
    Meditate,
    Knock,
    Sunrise,
    Sea,
    Swing,
}

impl CalmKind {
    pub const ALL: [CalmKind; 6] = [CalmKind::Pray, CalmKind::Meditate, CalmKind::Knock, CalmKind::Sunrise, CalmKind::Sea, CalmKind::Swing];

    pub fn name(self) -> &'static str {
        match self {
            CalmKind::Pray => "Cầu nguyện",
            CalmKind::Meditate => "Ngồi thiền",
            CalmKind::Knock => "Gõ mõ",
            CalmKind::Sunrise => "Ngắm bình minh",
            CalmKind::Sea => "Ngắm biển",
            CalmKind::Swing => "Đu quay noel",
        }
    }

    /// The invitation reads "{who} rủ bạn {verb}".
    pub fn verb(self) -> &'static str {
        match self {
            CalmKind::Pray => "cùng cầu nguyện",
            CalmKind::Meditate => "cùng ngồi thiền",
            CalmKind::Knock => "cùng gõ mõ",
            CalmKind::Sunrise => "đi ngắm bình minh",
            CalmKind::Sea => "đi ngắm biển",
            CalmKind::Swing => "ngồi đu quay dưới cây thông noel",
        }
    }

    pub fn code(self) -> u8 {
        CalmKind::ALL.iter().position(|k| *k == self).unwrap_or(0) as u8
    }

    pub fn from_code(c: u8) -> Option<CalmKind> {
        CalmKind::ALL.get(c as usize).copied()
    }

    /// The sound running under the scene.
    pub fn ambience(self) -> Option<Sfx> {
        match self {
            CalmKind::Sunrise => Some(Sfx::Birds),
            CalmKind::Sea => Some(Sfx::Sea),
            CalmKind::Swing => Some(Sfx::Bells),
            _ => None,
        }
    }

    /// Poses the pets are drawn in (`Calm::seat` takes one picture per pose, in this order).
    pub fn keys(self) -> &'static [Key] {
        match self {
            CalmKind::Pray => &[Key::Kneel],
            CalmKind::Meditate => &[Key::SitBlink],
            CalmKind::Knock => &[Key::Pad0, Key::Pad1],
            // Each pet watches the view its own way, its back to us or sat back relaxed.
            CalmKind::Sunrise => &[Key::Back, Key::BackSit, Key::SitKnee],
            CalmKind::Sea => &[Key::Back, Key::BackSit, Key::SitBack],
            CalmKind::Swing => &[Key::Dangle0, Key::Dangle1],
        }
    }

    /// What clicking the scene does, shown over it.
    fn hint(self) -> Option<&'static str> {
        match self {
            CalmKind::Knock => Some("Bấm mõ hoặc chuông để gõ"),
            CalmKind::Swing => Some("Bấm để đẩy xích đu"),
            _ => None,
        }
    }
}

/// A pet picture: width, height, premultiplied pixels.
pub type Sprite = (usize, usize, Vec<u32>);

struct Seat {
    id: u8,
    /// One picture per `CalmKind::keys` entry; empty until the app supplies them.
    frames: Vec<Sprite>,
    /// Seconds since this member was last heard (ours stays 0).
    heard: f32,
    /// Seconds since the last knock on its wooden fish.
    knock: f32,
    /// What it plays in front of it: `MO_TOOL` or `BELL_TOOL` (0 before the first knock).
    tool: u8,
    /// How far the wooden fish and the bell have slid from their places to the middle (0..1).
    slide: [f32; 2],
    /// Swing height (radians) and its phase.
    amp: f32,
    phase: f32,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Btn {
    Hint,
    End,
}

struct Drag {
    from: f32,
    grab: f32,
    moved: bool,
}

pub enum CalmUi {
    None,
    End,
}

/// Seconds between the "still here" messages each member sends, and before a silent one leaves.
const BEAT: f32 = 3.0;
const GONE: f32 = 9.5;
const FPS: f32 = 15.0;
const SLIDE_FPS: f32 = 60.0;
/// How far (px at 100 %) the mouse goes before a press is a drag.
const DRAG_MIN: f32 = 6.0;
/// Corner scene height, its narrowest width, the cut of its inner top corner and the soft edge
/// (px at 100 %), and the pet picture size.
const STRIP_H: f32 = 150.0;
const MIN_W: f32 = 380.0;
const CHAMFER: f32 = 46.0;
const SOFT: f32 = 9.0;
pub const PET_PX: f32 = 66.0;

const MO: &[&str] = &["..KKKKK...", ".KeeeeeK..", "KeeKKeeeKK", "KeeeeeeeeK", ".KKKKKKKK."];
/// A singing bowl on its red cushion, struck now and then between the wooden fish knocks.
const BELL: &[&str] = &[
    "..KKKKKKKK..",
    ".KyyyyyyyyK.",
    ".KyYYyyyyyK.",
    ".KyYyyyyyyK.",
    "..KyyyyyyK..",
    "...KKKKKK...",
    ".KKrrrrrrKK.",
    "KrrrrrrrrrrK",
    ".KKKKKKKKKK.",
];
const MALLET: &[&str] = &["KK", "KK", ".b", ".b", ".b"];
const HANDS: &[&str] = &[".KK.", "KFFK", "KFFK", "KFFK", ".KK."];

pub struct Calm {
    pub kind: CalmKind,
    pub seed: u64,
    me: u8,
    /// The scene sits in the bottom left corner (else the bottom right).
    pub left: bool,
    win: PetWindow,
    panel: PetWindow,
    font: HFONT,
    area: RECT,
    k: f32,
    /// Size of a scene cell in px; the scene is drawn in cells, then scaled up.
    ps: i32,
    drag: Option<Drag>,
    slide_x: Option<f32>,
    /// Screen position of the scene window's top left corner.
    origin: (i32, i32),
    cw: i32,
    ch: i32,
    cells: Vec<u32>,
    t: f32,
    frame_t: f32,
    seats: Vec<Seat>,
    beat: f32,
    bowl: f32,
    buttons: Vec<(Btn, RECT)>,
    /// Messages for the room ("calm_in|seed", ...).
    pub out: Vec<String>,
    /// Sounds to play this tick.
    pub sounds: Vec<Sfx>,
}

impl Drop for Calm {
    fn drop(&mut self) {
        win::delete_font(self.font);
    }
}

impl Calm {
    /// Starts scene `kind` in a bottom corner of work area `area`; `me` is our member id (0 alone),
    /// `own` our pet's pictures.
    pub fn new(kind: CalmKind, area: RECT, k: f32, seed: u64, me: u8, own: Vec<Sprite>, left: bool) -> Calm {
        let ps = (3.0 * k).round().max(2.0) as i32;
        let (w, h) = ((MIN_W * k) as i32, (STRIP_H * k) as i32);
        let (cw, ch) = ((w + ps - 1) / ps, (h + ps - 1) / ps);
        let mut win = PetWindow::create(WinKind::Pet);
        win.resize(w, h);
        let panel = PetWindow::create(WinKind::Pet);
        let mut c = Calm {
            kind,
            seed,
            me,
            left,
            win,
            panel,
            font: win::font((13.0 * k) as i32, true),
            area,
            k,
            ps,
            drag: None,
            slide_x: None,
            origin: (0, 0),
            cw,
            ch,
            cells: vec![0; (cw * ch) as usize],
            t: 0.0,
            frame_t: 0.0,
            seats: Vec::new(),
            beat: 0.0,
            bowl: 4.0,
            buttons: Vec::new(),
            out: Vec::new(),
            sounds: Vec::new(),
        };
        c.join(me);
        c.seat(me, own);
        c.render();
        c.draw_panel();
        c
    }

    fn join(&mut self, id: u8) {
        if self.seats.iter().any(|s| s.id == id) {
            return;
        }
        let i = self.seats.len() as f32;
        self.seats.push(Seat { id, frames: Vec::new(), heard: 0.0, knock: 9.0, tool: 0, slide: [0.0; 2], amp: 0.45, phase: i * 1.3 });
        self.seats.sort_by_key(|s| s.id);
    }

    /// Gives member `id` its pictures (see `CalmKind::keys`).
    pub fn seat(&mut self, id: u8, frames: Vec<Sprite>) {
        if let Some(s) = self.seats.iter_mut().find(|s| s.id == id) {
            s.frames = frames;
        }
    }

    /// Members taking part whose pictures the app still has to give.
    pub fn missing(&self) -> Vec<u8> {
        self.seats.iter().filter(|s| s.frames.is_empty()).map(|s| s.id).collect()
    }

    /// How many pets sit in the scene.
    #[cfg(test)]
    pub fn count(&self) -> usize {
        self.seats.len()
    }

    pub fn owns(&self, hwnd: usize) -> bool {
        hwnd == self.panel.hwnd as usize || hwnd == self.win.hwnd as usize
    }

    pub fn interval(&self) -> f32 {
        1.0 / if self.drag.is_some() || self.slide_x.is_some() { SLIDE_FPS } else { FPS }
    }

    /// We leave: the others drop our pet from their scene.
    pub fn leave(&mut self) {
        self.out.push(format!("calm_out|{}", self.seed));
    }

    /// A room message about this scene from member `from`: `in` (taking part), `out`, `k` (a knock),
    /// `p` (a push on the swing).
    pub fn remote(&mut self, from: u8, what: &str, seed: u64) {
        if seed != self.seed || from == self.me {
            return;
        }
        match what {
            "in" => {
                self.join(from);
                if let Some(s) = self.seats.iter_mut().find(|s| s.id == from) {
                    s.heard = 0.0;
                }
            }
            "out" => self.seats.retain(|s| s.id != from),
            "k" => self.knock(from, MO_TOOL),
            "b" => self.knock(from, BELL_TOOL),
            "p" => self.push(from),
            _ => {}
        }
    }

    /// Member `id` strikes `tool`, which comes to the middle in front of it if it was not there.
    fn knock(&mut self, id: u8, tool: u8) {
        if let Some(s) = self.seats.iter_mut().find(|s| s.id == id) {
            s.knock = 0.0;
            s.tool = tool;
            self.sounds.push(if tool == BELL_TOOL { Sfx::Bowl } else { Sfx::Knock });
        }
    }

    /// The instrument of our pet under window point `p`, if any.
    fn tool_at(&self, p: (f32, f32)) -> Option<u8> {
        let i = self.seats.iter().position(|s| s.id == self.me)?;
        let s = &self.seats[i];
        let (sw, _, _) = s.frames.first()?;
        let (gy, xs) = self.spots();
        let feet = (gy * self.ps) as f32;
        let cell = (2.0 * self.k).round().max(1.0) as i32;
        let pad = 2.0 * cell as f32;
        let spots = tool_spots(xs[i], *sw as f32, i, cell, s.slide);
        let hit = |(x, w, h): (f32, f32, f32)| (p.0 - x).abs() <= w / 2.0 + pad && p.1 >= feet - h - pad && p.1 <= feet + pad;
        // The one in front is on top, so it wins where they overlap.
        let order = if s.tool == BELL_TOOL { [(1, BELL_TOOL), (0, MO_TOOL)] } else { [(0, MO_TOOL), (1, BELL_TOOL)] };
        order.into_iter().find(|&(j, _)| hit(spots[j])).map(|(_, t)| t)
    }

    fn push(&mut self, id: u8) {
        if let Some(s) = self.seats.iter_mut().find(|s| s.id == id) {
            s.amp = (s.amp + 0.25).min(0.85);
            self.sounds.push(Sfx::Jingle);
        }
    }

    /// A click on the scene at window point `at`: our pet strikes the wooden fish or the bell
    /// (the one clicked, else the one in front of it) or gets pushed, on every screen.
    fn act(&mut self, at: Option<(f32, f32)>) {
        match self.kind {
            CalmKind::Knock => {
                let mine = self.seats.iter().find(|s| s.id == self.me).map_or(0, |s| s.tool);
                let tool = at.and_then(|p| self.tool_at(p)).unwrap_or(if mine == 0 { MO_TOOL } else { mine });
                self.knock(self.me, tool);
                self.out.push(format!("calm_{}|{}", if tool == BELL_TOOL { "b" } else { "k" }, self.seed));
            }
            CalmKind::Swing => {
                self.push(self.me);
                self.out.push(format!("calm_p|{}", self.seed));
            }
            _ => {}
        }
    }

    pub fn event(&mut self, hwnd: usize, kind: EvKind, c: (f32, f32)) -> CalmUi {
        match kind {
            EvKind::LDown if !self.on_end(hwnd, c) => {
                self.slide_x = None;
                self.drag = Some(Drag { from: c.0, grab: c.0 - self.origin.0 as f32, moved: false });
            }
            EvKind::Move => {
                let Some(d) = &mut self.drag else { return CalmUi::None };
                d.moved |= (c.0 - d.from).abs() >= DRAG_MIN * self.k;
                if d.moved {
                    let x = c.0 - d.grab;
                    self.drag_to(x);
                }
            }
            EvKind::LUp => match self.drag.take() {
                Some(d) if d.moved => self.slide_x = Some(self.origin.0 as f32),
                Some(_) if hwnd == self.win.hwnd as usize => {
                    self.act(Some((c.0 - self.origin.0 as f32, c.1 - self.origin.1 as f32)));
                }
                Some(_) => {}
                None if self.on_end(hwnd, c) => return CalmUi::End,
                None => {}
            },
            EvKind::CaptureLost => {
                if self.drag.take().is_some_and(|d| d.moved) {
                    self.slide_x = Some(self.origin.0 as f32);
                }
            }
            _ => {}
        }
        CalmUi::None
    }

    fn on_end(&self, hwnd: usize, c: (f32, f32)) -> bool {
        if hwnd != self.panel.hwnd as usize {
            return false;
        }
        let r = self.panel.rect();
        let (x, y) = (c.0 as i32 - r.left, c.1 as i32 - r.top);
        self.buttons.iter().any(|(b, r)| *b == Btn::End && x >= r.left && x < r.right && y >= r.top && y < r.bottom)
    }

    fn drag_to(&mut self, x: f32) {
        let (lo, hi) = (self.area.left, self.area.right - self.win.w);
        self.origin.0 = (x.round() as i32).clamp(lo, hi.max(lo));
        let left = self.origin.0 - lo < hi - self.origin.0;
        if left != self.left {
            self.left = left;
            self.render();
        }
        self.win.move_to(self.origin.0, self.origin.1);
        self.place_panel();
    }

    fn rest_x(&self) -> i32 {
        if self.left { self.area.left } else { self.area.right - self.win.w }
    }

    fn panel_at(&self) -> (i32, i32) {
        let m = (10.0 * self.k) as i32;
        let x = if self.left { self.origin.0 + m } else { self.origin.0 + self.win.w - self.panel.w - m };
        (x, self.origin.1 + (6.0 * self.k) as i32)
    }

    fn place_panel(&self) {
        let (x, y) = self.panel_at();
        self.panel.move_to(x, y);
    }

    pub fn update(&mut self, dt: f32) {
        self.t += dt;
        self.beat -= dt;
        if self.beat <= 0.0 {
            self.beat = BEAT;
            if self.me != 0 {
                self.out.push(format!("calm_in|{}", self.seed));
            }
        }
        let me = self.me;
        for s in &mut self.seats {
            if s.id != me {
                s.heard += dt;
            }
            s.knock += dt;
            for (j, t) in [MO_TOOL, BELL_TOOL].into_iter().enumerate() {
                let goal = (s.tool == t) as u8 as f32;
                s.slide[j] += (goal - s.slide[j]).clamp(-dt * 4.0, dt * 4.0);
            }
            s.amp = (s.amp - dt * 0.02).max(0.3);
        }
        self.seats.retain(|s| s.id == me || s.heard < GONE);
        match self.kind {
            CalmKind::Pray | CalmKind::Meditate => {
                self.bowl -= dt;
                if self.bowl <= 0.0 {
                    self.bowl = if self.kind == CalmKind::Pray { 14.0 } else { 24.0 };
                    self.sounds.push(Sfx::Bowl);
                }
            }
            _ => {}
        }
        if let Some(x) = self.slide_x {
            let to = self.rest_x() as f32;
            let x = x + (to - x) * (dt * 14.0).min(1.0);
            let there = (to - x).abs() < 1.0;
            self.slide_x = (!there).then_some(x);
            self.origin.0 = if there { to } else { x }.round() as i32;
            self.win.move_to(self.origin.0, self.origin.1);
            self.place_panel();
        }
        self.frame_t -= dt;
        if self.frame_t <= 0.0 {
            self.frame_t = 1.0 / FPS;
            self.render();
        }
    }

    /// The small panel over the strip: what a click does, if anything, and the close button.
    fn draw_panel(&mut self) {
        let k = self.k;
        let (pad, gap, bh) = ((12.0 * k) as i32, (6.0 * k) as i32, (26.0 * k) as i32);
        let mut x = gap;
        self.buttons.clear();
        let hint = self.kind.hint();
        let hint_w = hint.map(|l| win::measure_text(self.win.dc(), self.font, l, 1000).0 + 2 * pad);
        for (b, w) in hint_w.map(|w| (Btn::Hint, w)).into_iter().chain([(Btn::End, bh)]) {
            self.buttons.push((b, RECT { left: x, top: gap, right: x + w, bottom: gap + bh }));
            x += w + gap;
        }
        let (w, h) = (x, bh + 2 * gap);
        self.panel.resize(w, h);
        let buf = self.panel.buffer();
        buf.fill(0);
        for (b, r) in &self.buttons {
            let color = match b {
                Btn::End => 0xFF6B_6377,
                Btn::Hint => 0xCC2B_2233,
            };
            round_rect(buf, w, h, *r, color);
            if *b == Btn::End {
                cross(buf, w, h, *r, k);
            }
        }
        let font = self.font;
        if let (Some(l), Some(&(_, r))) = (hint, self.buttons.first()) {
            let (_, th) = win::measure_text(self.panel.dc(), font, l, 1000);
            let tr = RECT { left: r.left + pad, top: r.top + (bh - th) / 2, right: r.right - pad + 1, bottom: r.top + (bh + th) / 2 + 1 };
            win::draw_text(self.panel.dc(), font, l, tr, 0xFFFFFF);
            // GDI clears the alpha of the pixels it draws: the buttons are opaque under the text.
            let buf = self.panel.buffer();
            for y in tr.top.max(0)..tr.bottom.min(h) {
                for x in tr.left.max(0)..tr.right.min(w) {
                    buf[(y * w + x) as usize] |= 0xFF00_0000;
                }
            }
        }
        let (x, y) = self.panel_at();
        self.panel.present(x, y);
    }

    /// Width (px) the scene needs for the pets sitting in it.
    fn want_w(&self) -> i32 {
        let (k, n) = (self.k, self.seats.len().max(1) as f32);
        let w = match self.kind {
            CalmKind::Swing => {
                let (x0, sp) = self.swing_frame();
                ((x0 + sp * n as i32 + 10) * self.ps) as f32
            }
            CalmKind::Pray => 2.0 * (82.0 + (n / 2.0).ceil() * 112.0) * k,
            CalmKind::Knock => 2.0 * (96.0 + (n / 2.0).ceil() * 136.0) * k,
            CalmKind::Meditate => (n * 104.0 + 230.0) * k,
            CalmKind::Sunrise => (n * 42.0 + 50.0) / 0.38 * k,
            CalmKind::Sea => (n * 42.0 + 50.0) / 0.42 * k,
        };
        (w.max(MIN_W * k) as i32).min(self.area.right - self.area.left)
    }

    /// Resizes the scene to fit the pets in it.
    fn fit(&mut self) {
        let w = self.want_w();
        if w == self.win.w {
            return;
        }
        self.win.resize(w, self.win.h);
        self.cw = (w + self.ps - 1) / self.ps;
        self.cells = vec![0; (self.cw * self.ch) as usize];
    }

    /// How opaque the scene is at (x, y): its top and inner side fade into the desktop, and the
    /// inner top corner is cut off.
    fn edge(&self, x: i32, y: i32) -> f32 {
        let (k, w) = (self.k, self.win.w);
        let inner = if self.left { (w - 1 - x) as f32 } else { x as f32 };
        let y = y as f32;
        let soft = SOFT * k;
        let diag = (inner + y - CHAMFER * k) / std::f32::consts::SQRT_2;
        (y / soft).min(inner / soft).min(diag / soft).clamp(0.0, 1.0)
    }

    fn render(&mut self) {
        self.fit();
        self.cells.fill(0xFF00_0000);
        match self.kind {
            CalmKind::Pray | CalmKind::Knock => self.temple(),
            CalmKind::Meditate => self.garden(),
            CalmKind::Sunrise => self.sunrise(),
            CalmKind::Sea => self.sea(),
            CalmKind::Swing => self.noel(),
        }
        let (w, h, ps) = (self.win.w, self.win.h, self.ps);
        let (cw, cells) = (self.cw, std::mem::take(&mut self.cells));
        {
            let buf = self.win.buffer();
            let mut row = vec![0u32; w as usize];
            for y in 0..h {
                let cy = (y / ps).min(self.ch - 1);
                if y % ps == 0 {
                    for (x, p) in row.iter_mut().enumerate() {
                        *p = cells[(cy * cw + x as i32 / ps) as usize];
                    }
                }
                buf[(y * w) as usize..((y + 1) * w) as usize].copy_from_slice(&row);
            }
        }
        // Only the band along the top and the inner side can be see-through.
        let band = (((CHAMFER + SOFT) * self.k) as i32 + 1).min(w);
        let soft = (SOFT * self.k) as i32 + 1;
        for y in 0..h {
            let xs: Box<dyn Iterator<Item = i32>> = if y < soft {
                Box::new(0..w)
            } else if self.left {
                Box::new(w - band..w)
            } else {
                Box::new(0..band)
            };
            for x in xs {
                let a = self.edge(x, y);
                if a < 1.0 {
                    let p = &mut self.win.buffer()[(y * w + x) as usize];
                    *p = scale(*p, a);
                }
            }
        }
        self.cells = cells;
        self.draw_pets();
        if self.drag.is_none() && self.slide_x.is_none() {
            self.origin.0 = self.rest_x();
        }
        self.origin.1 = self.area.bottom - h;
        self.win.present(self.origin.0, self.origin.1);
    }

    /// Ground line (cell row) the pets sit on, and their centers in px.
    fn spots(&self) -> (i32, Vec<f32>) {
        let w = self.win.w as f32;
        let k = self.k;
        let n = self.seats.len();
        let (gy, mid, gap) = match self.kind {
            CalmKind::Sunrise => (self.ch - 5, 0.62, 84.0),
            CalmKind::Sea => (self.ch - 3, 0.42, 84.0),
            CalmKind::Swing => (self.ch - 6, 0.0, 0.0),
            CalmKind::Meditate => (self.ch - 6, 0.5, 104.0),
            CalmKind::Pray => (self.ch - 7, 0.5, 112.0),
            CalmKind::Knock => (self.ch - 7, 0.5, 136.0),
        };
        if self.kind == CalmKind::Swing {
            return (gy, (0..n).map(|i| self.swing_x(i)).collect());
        }
        if matches!(self.kind, CalmKind::Pray | CalmKind::Knock) {
            // Kneeling either side of the altar, which stays in view in the middle.
            let hole = if self.kind == CalmKind::Knock { 96.0 } else { 82.0 } * k;
            let xs = (0..n)
                .map(|i| {
                    let j = (i / 2) as f32;
                    if i % 2 == 0 { w * mid + hole + j * gap * k } else { w * mid - hole - j * gap * k }
                })
                .collect();
            return (gy, xs);
        }
        (gy, (0..n).map(|i| w * mid + (i as f32 - (n as f32 - 1.0) / 2.0) * gap * k).collect())
    }

    /// Swing frame: left post (cell x) and the spacing of the swings (cells).
    fn swing_frame(&self) -> (i32, i32) {
        (34, (34.0 * self.k / self.ps as f32 * 3.0) as i32)
    }

    fn swing_x(&self, i: usize) -> f32 {
        let (x0, sp) = self.swing_frame();
        ((x0 + sp / 2 + i as i32 * sp) * self.ps) as f32
    }

    /// Swing rope length (cells): the seat hangs this far above the ground line, room for the legs.
    fn rope_len(&self, gy: i32) -> f32 {
        (gy - 12) as f32
    }

    /// Half the distance (px) between the ropes of swing `i`: on its pet's hands, or just past a
    /// lying animal.
    fn rope_half(&self, i: usize) -> f32 {
        let ps = self.ps as f32;
        match self.seats[i].frames.first() {
            None => 3.0 * ps,
            Some((sw, sh, px)) => match grips(*sw, *sh, px) {
                Some([(l, _, _), (r, _, _)]) => ((r - l) as f32 / 2.0 + 0.5 * ps).max(2.0 * ps),
                None => *sw as f32 / 2.0 + 0.5 * ps,
            },
        }
    }

    fn swing_angle(&self, i: usize) -> f32 {
        let s = &self.seats[i];
        s.amp * (1.7 * self.t + s.phase).sin()
    }

    fn draw_pets(&mut self) {
        let (gy, xs) = self.spots();
        let (w, h, ps, k, t) = (self.win.w as usize, self.win.h as usize, self.ps as f32, self.k, self.t);
        let ground = gy as f32 * ps;
        let kind = self.kind;
        let swing: Vec<(f32, f32)> = (0..self.seats.len())
            .map(|i| {
                if kind != CalmKind::Swing {
                    return (0.0, 0.0);
                }
                let a = self.swing_angle(i);
                let len = self.rope_len(gy) * ps;
                (len * a.sin(), 6.0 * ps + len * a.cos() - ground)
            })
            .collect();
        let ropes: Vec<(f32, f32)> = (0..self.seats.len()).map(|i| if kind == CalmKind::Swing { (self.swing_angle(i), self.rope_half(i)) } else { (0.0, 0.0) }).collect();
        let seats: Vec<(f32, u8, [f32; 2])> = self.seats.iter().map(|s| (s.knock, s.tool, s.slide)).collect();
        let frames: Vec<Option<Sprite>> = self
            .seats
            .iter()
            .enumerate()
            .map(|(i, s)| {
                if s.frames.is_empty() {
                    return None;
                }
                let f = match kind {
                    CalmKind::Knock => (s.knock < 0.15) as usize,
                    // Legs out on the way forward, tucked in on the way back.
                    CalmKind::Swing => ((1.7 * t + s.phase).cos() < 0.0) as usize,
                    CalmKind::Sunrise | CalmKind::Sea => i % s.frames.len(),
                    _ => 0,
                };
                s.frames.get(f).cloned()
            })
            .collect();
        let buf = self.win.buffer();
        for (i, f) in frames.iter().enumerate() {
            let Some((sw, sh, px)) = f else { continue };
            let (dx, dy) = swing[i];
            let cx = xs[i] + dx;
            // On the swing the thighs rest on the plank and the shins hang below it.
            let feet = ground + dy + if kind == CalmKind::Swing { *sh as f32 * 0.25 } else { 0.0 };
            if kind == CalmKind::Meditate {
                // A soft light breathing around the pet.
                let pulse = 0.6 + 0.4 * (t * 1.2 + i as f32).sin();
                glow(buf, w, h, cx, feet - *sh as f32 * 0.45, *sh as f32 * 0.75, 0xFFFF_E9A8, 0.28 * pulse);
            }
            // The seat row of a swinging pet, which tilts with its swing around that point.
            let hip = (*sw as f32 / 2.0, *sh as f32 * 0.75);
            if kind == CalmKind::Swing {
                blit_turned(buf, w, h, px, *sw, *sh, hip, (cx, ground + dy), -ropes[i].0);
            } else {
                blit(buf, w, h, px, *sw, *sh, (cx - *sw as f32 / 2.0) as i32, (feet - *sh as f32) as i32);
            }
            let cell = (2.0 * k).round().max(1.0) as i32;
            match kind {
                CalmKind::Swing => {
                    // Drawn in the pet's own tilted frame, the seat point at the origin: the plank
                    // in front of the thighs, and each hand closed round its rope.
                    let (a, half) = ropes[i];
                    let at = (cx, ground + dy);
                    let c0 = cell as f32;
                    let p = half + ps;
                    fill_turned(buf, w, h, (-p, p, -c0 * 0.5, c0), at, -a, 0xFF8B_5A2B);
                    let Some(g) = grips(*sw, *sh, px) else { continue };
                    for (s, (gx, gy, c)) in [(-1.0, g[0]), (1.0, g[1])] {
                        let (hx, hy) = (gx as f32 - hip.0, gy as f32 - hip.1);
                        let rx = s * half;
                        let x0 = (rx - c0).min(hx + s * c0 * 0.5);
                        let x1 = (rx + c0).max(hx + s * c0 * 0.5);
                        fill_turned(buf, w, h, (x0, x1, hy - c0 * 1.5, hy + c0 * 0.5), at, -a, c);
                    }
                }
                CalmKind::Pray => {
                    let (hw, hh) = rows_px(HANDS, cell);
                    rows(buf, w, h, HANDS, cell, (cx - hw as f32 / 2.0) as i32, (feet - *sh as f32 * 0.45 - hh as f32 / 2.0) as i32);
                }
                CalmKind::Knock => {
                    let (knock, tool, slide) = seats[i];
                    let bell = tool == BELL_TOOL;
                    let [(mx, mw, mh), (bx, bw, bh)] = tool_spots(cx, *sw as f32, i, cell, slide);
                    let hop = if knock < 0.12 { cell as f32 } else { 0.0 };
                    let mo = |buf: &mut [u32]| rows(buf, w, h, MO, cell, (mx - mw / 2.0) as i32, (feet - mh + if bell { 0.0 } else { hop }) as i32);
                    let ring = |buf: &mut [u32]| {
                        if bell && knock < 1.2 {
                            glow(buf, w, h, bx, feet - bh * 0.7, bw * (0.6 + knock * 0.5), 0xFFFF_E9A8, 0.35 * (1.0 - knock / 1.2));
                        }
                        rows(buf, w, h, BELL, cell, (bx - bw / 2.0) as i32, (feet - bh) as i32);
                    };
                    // The one played sits in front, over the other on its way back.
                    if bell {
                        mo(buf);
                        ring(buf);
                    } else {
                        ring(buf);
                        mo(buf);
                    }
                    // The mallet strikes near the rim on the outer side, clear of the face.
                    let side = if i % 2 == 0 { 1.0 } else { -1.0 };
                    let (x, top) = if bell { (bx + side * bw * 0.3, feet - bh) } else { (mx + side * mw * 0.3, feet - mh) };
                    let up = if knock < 0.15 { 0.0 } else { 3.0 * cell as f32 };
                    let (_, lh) = rows_px(MALLET, cell);
                    rows(buf, w, h, MALLET, cell, (x - cell as f32) as i32, (top - lh as f32 - up + cell as f32) as i32);
                }
                _ => {}
            }
        }
    }

    fn at(&mut self, x: i32, y: i32) -> Option<&mut u32> {
        if x < 0 || y < 0 || x >= self.cw || y >= self.ch {
            return None;
        }
        self.cells.get_mut((y * self.cw + x) as usize)
    }

    fn put(&mut self, x: i32, y: i32, c: u32) {
        if let Some(p) = self.at(x, y) {
            *p = c;
        }
    }

    fn tint(&mut self, x: i32, y: i32, c: u32, a: f32) {
        if let Some(p) = self.at(x, y) {
            *p = mix(*p, c, a);
        }
    }

    fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, c: u32) {
        for yy in y..y + h {
            for xx in x..x + w {
                self.put(xx, yy, c);
            }
        }
    }

    fn disc(&mut self, cx: f32, cy: f32, r: f32, c: u32) {
        for y in (cy - r).floor() as i32..=(cy + r).ceil() as i32 {
            for x in (cx - r).floor() as i32..=(cx + r).ceil() as i32 {
                if (x as f32 - cx).powi(2) + (y as f32 - cy).powi(2) <= r * r {
                    self.put(x, y, c);
                }
            }
        }
    }

    fn halo(&mut self, cx: f32, cy: f32, r: f32, c: u32, a: f32) {
        for y in (cy - r).floor() as i32..=(cy + r).ceil() as i32 {
            for x in (cx - r).floor() as i32..=(cx + r).ceil() as i32 {
                let d = ((x as f32 - cx).powi(2) + (y as f32 - cy).powi(2)).sqrt() / r;
                if d < 1.0 {
                    self.tint(x, y, c, a * (1.0 - d) * (1.0 - d));
                }
            }
        }
    }

    fn line(&mut self, (x0, y0): (f32, f32), (x1, y1): (f32, f32), c: u32) {
        let n = (x1 - x0).abs().max((y1 - y0).abs()).ceil().max(1.0) as i32;
        for i in 0..=n {
            let f = i as f32 / n as f32;
            self.put((x0 + (x1 - x0) * f).round() as i32, (y0 + (y1 - y0) * f).round() as i32, c);
        }
    }

    fn sky(&mut self, top: u32, bottom: u32, to: i32) {
        for y in 0..to.min(self.ch) {
            let c = mix(top, bottom, (y as f32 / to.max(1) as f32).powf(1.3));
            for x in 0..self.cw {
                self.put(x, y, c);
            }
        }
    }

    fn stars(&mut self, n: u32, below: i32, a: f32) {
        if a <= 0.0 {
            return;
        }
        for i in 0..n * self.cw as u32 / 320 {
            let (x, y) = ((hash(i) % self.cw as u32) as i32, (hash(i + 777) % below.max(1) as u32) as i32);
            let tw = 0.5 + 0.5 * (self.t * 2.0 + i as f32).sin();
            self.tint(x, y, 0xFFFF_FFFF, a * (0.4 + 0.6 * tw));
        }
    }

    fn cloud(&mut self, x: f32, y: f32, a: f32) {
        for (dx, dy, r) in [(0.0, 0.0, 2.2), (2.5, -0.8, 2.8), (5.2, 0.0, 2.2), (2.6, 0.8, 2.0)] {
            for yy in (y + dy - r) as i32..=(y + dy + r) as i32 {
                for xx in (x + dx - r) as i32..=(x + dx + r) as i32 {
                    if (xx as f32 - x - dx).powi(2) + ((yy as f32 - y - dy) * 1.6).powi(2) <= r * r {
                        self.tint(xx, yy, 0xFFFF_FFFF, a);
                    }
                }
            }
        }
    }

    fn birds(&mut self, n: u32, y: f32, color: u32) {
        let span = self.cw as f32 + 40.0;
        for b in 0..n {
            let x = (self.t * (5.0 + b as f32) + b as f32 * 53.0) % span - 20.0;
            let yy = y + b as f32 * 2.5 + (self.t * 1.3 + b as f32).sin();
            let flap = ((self.t * 6.0 + b as f32) as i32 % 2) as f32;
            let (x, yy) = (x.round(), yy.round());
            self.put(x as i32, yy as i32, color);
            for s in [-1.0, 1.0] {
                self.put((x + s) as i32, (yy - 1.0 + flap) as i32, color);
                self.put((x + 2.0 * s) as i32, (yy - 1.0 - flap) as i32, color);
            }
        }
    }

    fn sunrise(&mut self) {
        let p = (self.t / 50.0).min(1.0);
        let hy = self.ch * 3 / 5;
        let top = mix(0xFF1B_2240, 0xFF6F_B7F0, p);
        let horizon = if p < 0.6 { mix(0xFF3A_2E5C, 0xFFFF_9A5C, p / 0.6) } else { mix(0xFFFF_9A5C, 0xFFBF_E3FF, (p - 0.6) / 0.4) };
        self.sky(top, horizon, hy + 2);
        self.stars(70, hy, 1.0 - p / 0.55);
        let (sx, sy) = (self.cw as f32 * 0.3, hy as f32 + 6.0 - p * hy as f32 * 0.8);
        let sun = mix(0xFFFF_6A3D, 0xFFFF_E38A, p);
        self.halo(sx, sy, 16.0, sun, 0.55);
        self.disc(sx, sy, 5.0, sun);
        if p > 0.45 {
            let a = ((p - 0.45) * 2.0).min(1.0) * 0.85;
            for (i, y) in [(0, 6.0), (1, 11.0), (2, 4.0)] {
                let x = (self.t * (0.8 + i as f32 * 0.3) + i as f32 * 70.0) % (self.cw as f32 + 30.0) - 15.0;
                self.cloud(x, y, a);
            }
        }
        let far = mix(0xFF2A_2548, 0xFF6D_8FB0, p);
        let near = mix(0xFF1E_1B33, 0xFF4F_8F5A, p);
        for x in 0..self.cw {
            let xf = x as f32;
            let h1 = hy as f32 - 3.0 - 3.0 * (xf * 0.05).sin() - 2.0 * (xf * 0.13 + 1.0).sin();
            for y in h1 as i32..self.ch {
                self.put(x, y, far);
            }
            let h2 = hy as f32 + 3.0 - 2.5 * (xf * 0.03 + 2.0).sin() - (xf * 0.11).sin();
            for y in h2 as i32..self.ch {
                self.put(x, y, near);
            }
        }
        let grass = mix(0xFF2C_3B2A, 0xFF7C_C36B, p);
        let gy = self.ch - 5;
        for x in 0..self.cw {
            for y in gy..self.ch {
                self.put(x, y, if y == gy && hash(x as u32) % 3 == 0 { mix(grass, 0xFFFF_FFFF, 0.2) } else { grass });
            }
        }
        if p > 0.3 {
            self.birds(4, hy as f32 * 0.35, 0xFF2B_2233);
        }
    }

    fn sea(&mut self) {
        let hy = self.ch * 2 / 5;
        let shore = self.ch - 9;
        self.sky(0xFF5F_B4EE, 0xFFD6_EEFF, hy);
        let (sx, sy) = (self.cw as f32 * 0.8, hy as f32 * 0.4);
        self.halo(sx, sy, 12.0, 0xFFFF_F4C0, 0.6);
        self.disc(sx, sy, 3.5, 0xFFFF_F4C0);
        for i in 0..3 {
            let x = (self.t * (0.6 + i as f32 * 0.25) + i as f32 * 90.0) % (self.cw as f32 + 30.0) - 15.0;
            self.cloud(x, 3.0 + i as f32 * 3.0, 0.85);
        }
        let t = self.t;
        for y in hy..shore {
            let d = (y - hy) as f32 / (shore - hy) as f32;
            let base = mix(0xFF2E_7FC2, 0xFF2F_B5C6, d);
            for x in 0..self.cw {
                let ph = x as f32 * (0.12 + 0.1 * d) + (hash(y as u32) % 628) as f32 / 100.0 - t * (0.6 + 1.4 * d);
                let mut c = base;
                if ph.sin() > 0.9 - 0.06 * d {
                    c = mix(base, 0xFFFF_FFFF, 0.35 + 0.3 * d);
                }
                if hash(x as u32 * 131 + y as u32 * 977 + (t * 3.0) as u32) % 211 == 0 {
                    c = 0xFFFF_FFFF;
                }
                self.put(x, y, c);
            }
        }
        for x in 0..self.cw {
            self.put(x, hy, 0xFFA8_D8F0);
        }
        let foam = shore as f32 + (t * 0.9).sin() * 1.2;
        for x in 0..self.cw {
            let edge = foam + (x as f32 * 0.21 + t).sin() * 0.8;
            for y in shore - 1..self.ch {
                let c = if (y as f32) < edge {
                    mix(0xFF2F_B5C6, 0xFFFF_FFFF, 0.55)
                } else if (y as f32) < edge + 1.0 {
                    0xFFFF_FFFF
                } else if (y as f32) < edge + 2.0 {
                    0xFFD8_C08A
                } else if hash(x as u32 * 7 + y as u32 * 13) % 11 == 0 {
                    0xFFE0_C48A
                } else {
                    0xFFF2_D9A0
                };
                self.put(x, y, c);
            }
        }
        let bx = (t * 1.2) % (self.cw as f32 + 30.0) - 15.0;
        let by = hy as f32 + 2.0;
        self.rect(bx as i32 - 3, by as i32, 7, 1, 0xFF8B_5A2B);
        for i in 0..4 {
            self.line((bx, by - 1.0 - i as f32), (bx + 3.0 - i as f32, by - 1.0 - i as f32), 0xFFFF_FFFF);
        }
        self.birds(3, hy as f32 * 0.5, 0xFFFF_FFFF);
    }

    fn noel(&mut self) {
        let gy = self.ch - 6;
        self.sky(0xFF0B_1230, 0xFF23_386A, self.ch);
        self.stars(90, gy - 4, 0.9);
        let (mx, my) = (self.cw as f32 * 0.88, 7.0);
        self.halo(mx, my, 10.0, 0xFFFF_F6D0, 0.35);
        self.disc(mx, my, 3.5, 0xFFFF_F6D0);
        self.put(mx as i32 - 1, my as i32, 0xFFE8_DFB0);
        for x in 0..self.cw {
            let bump = ((x as f32 * 0.09).sin() * 1.2) as i32;
            for y in gy + bump..self.ch {
                self.put(x, y, if y - (gy + bump) < 1 { 0xFFFF_FFFF } else { 0xFFE4_ECFA });
            }
        }
        self.tree(16.0, gy);
        let (x0, sp) = self.swing_frame();
        let n = self.seats.len().max(1) as i32;
        let x1 = x0 + sp * n;
        let wood = 0xFF8B_5A2B;
        self.line((x0 as f32, 5.0), (x0 as f32 - 3.0, gy as f32), wood);
        self.line((x0 as f32 + 1.0, 5.0), (x0 as f32 + 4.0, gy as f32), wood);
        self.line((x1 as f32, 5.0), (x1 as f32 - 3.0, gy as f32), wood);
        self.line((x1 as f32 + 1.0, 5.0), (x1 as f32 + 4.0, gy as f32), wood);
        self.rect(x0 - 2, 4, x1 - x0 + 5, 2, 0xFF6B_4420);
        // Garland with blinking bulbs along the beam.
        for x in x0 - 1..=x1 + 2 {
            let y = 6 + ((x as f32 * 0.6).sin().abs() * 1.5) as i32;
            self.put(x, y, 0xFF1F_7A3A);
            if x % 4 == 0 {
                let c = [0xFFFF_4D6D, 0xFFFF_D25A, 0xFF5A_A9E6, 0xFF7C_E38B][((x / 4) as usize + (self.t * 2.0) as usize) % 4];
                self.put(x, y + 1, c);
            }
        }
        for i in 0..self.seats.len() {
            let a = self.swing_angle(i);
            let pivot = ((x0 + sp / 2 + i as i32 * sp) as f32, 6.0);
            // One rigid pendulum from a hook on the beam: hook, spreader bar, two parallel ropes
            // and the plank all turn together, so the ropes stay along the rider's sides.
            let len = self.rope_len(gy);
            let half = self.rope_half(i) / self.ps as f32;
            let (down, right) = ((a.sin(), a.cos()), (a.cos(), -a.sin()));
            let at = |d: f32, r: f32| (pivot.0 + d * down.0 + r * right.0, pivot.1 + d * down.1 + r * right.1);
            let hook = half * 1.2;
            self.line(pivot, at(hook, 0.0), 0xFF4A_4F55);
            self.line(at(hook, -half - 0.5), at(hook, half + 0.5), wood);
            for r in [-half, half] {
                self.line(at(hook, r), at(len, r), 0xFFC8_9A5E);
            }
            self.line(at(len, -half - 1.0), at(len, half + 1.0), wood);
        }
        for i in 0..110u32 {
            let x = (hash(i) % self.cw as u32) as f32 + (self.t * 0.8 + i as f32).sin() * 2.0;
            let y = ((hash(i * 7 + 3) % self.ch as u32) as f32 + self.t * (2.0 + (i % 4) as f32)) % self.ch as f32;
            self.tint(x as i32, y as i32, 0xFFFF_FFFF, 0.9);
        }
    }

    fn tree(&mut self, cx: f32, gy: i32) {
        let top = 4.0;
        let hgt = gy as f32 - top;
        self.rect(cx as i32 - 2, gy - 4, 5, 4, 0xFF6B_4420);
        for l in 0..4 {
            let t0 = top + l as f32 * hgt * 0.18;
            let t1 = t0 + hgt * 0.36;
            for y in t0 as i32..t1 as i32 {
                let half = (y as f32 - t0 + 1.0) * (0.55 + l as f32 * 0.12);
                for x in (cx - half) as i32..=(cx + half) as i32 {
                    let edge = (x as f32 - (cx - half)).abs() < 1.0 || (x as f32 - (cx + half)).abs() < 1.0;
                    let c = if edge && y as f32 > t1 - 3.0 { 0xFFFF_FFFF } else if edge { 0xFF15_5A2A } else { 0xFF1F_7A3A };
                    self.put(x, y, c);
                }
            }
        }
        for i in 0..34u32 {
            let v = (hash(i * 31) % 1000) as f32 / 1000.0;
            let y = top + 3.0 + v * (hgt - 8.0);
            let half = (y - top) * 0.62;
            let u = (hash(i * 17 + 5) % 1000) as f32 / 1000.0 * 2.0 - 1.0;
            let c = [0xFFFF_4D6D, 0xFFFF_D25A, 0xFF5A_A9E6, 0xFFFF_7EB6, 0xFF7C_E38B][((i as usize) + (self.t * 1.5) as usize) % 5];
            let on = (self.t * 2.0 + i as f32 * 0.7).sin() > -0.3;
            if on {
                self.halo(cx + u * half * 0.85, y, 1.8, c, 0.5);
                self.put((cx + u * half * 0.85) as i32, y as i32, c);
            }
        }
        let glow = 0.5 + 0.5 * (self.t * 3.0).sin();
        self.halo(cx, top, 4.0, 0xFFFF_E38A, 0.6 * glow);
        for (dx, dy) in [(0, -1), (-1, 0), (0, 0), (1, 0), (0, 1)] {
            self.put(cx as i32 + dx, top as i32 + dy, 0xFFFF_D25A);
        }
        for (dx, w, c) in [(-9, 4, 0xFFFF_4D6D), (5, 5, 0xFF5A_A9E6), (-3, 3, 0xFF8E_6BD9)] {
            self.rect(cx as i32 + dx, gy - 3, w, 3, c);
            self.rect(cx as i32 + dx + w / 2, gy - 3, 1, 3, 0xFFFF_D25A);
        }
    }

    fn temple(&mut self) {
        let gy = self.ch - 7;
        self.sky(0xFF3A_1414, 0xFF6E_2A1E, gy);
        for x in [5, self.cw - 9] {
            self.rect(x, 0, 4, gy, 0xFF8C_2B1F);
            self.rect(x - 1, 0, 6, 2, 0xFFD9_A441);
        }
        let n = (self.cw / 36).max(2);
        for i in 0..n {
            let x = self.cw as f32 * (i as f32 + 0.5) / n as f32 + (self.t * 0.8 + i as f32).sin();
            self.line((x, 0.0), (x, 4.0), 0xFF2B_2233);
            self.halo(x, 7.0, 6.0, 0xFFFF_B05A, 0.3);
            for (dy, w) in [(5, 3), (6, 5), (7, 5), (8, 5), (9, 3)] {
                self.rect(x as i32 - w / 2, dy, w, 1, 0xFFE0_3A2E);
            }
            self.rect(x as i32, 10, 1, 2, 0xFFFF_D25A);
        }
        // Altar in the middle: incense with smoke, candles either side.
        let cx = self.cw / 2;
        self.rect(cx - 9, gy - 6, 19, 6, 0xFF5A_1E14);
        self.rect(cx - 10, gy - 7, 21, 1, 0xFFD9_A441);
        self.rect(cx - 2, gy - 9, 5, 2, 0xFFD9_A441);
        for i in -1..=1 {
            let x = (cx + i * 2) as f32;
            self.line((x, gy as f32 - 14.0), (x, gy as f32 - 10.0), 0xFF8B_5A2B);
            self.put(x as i32, gy - 15, 0xFFFF_6A3D);
            for s in 0..12 {
                let y = gy as f32 - 16.0 - s as f32;
                let dx = (y * 0.5 + self.t * 1.5 + i as f32).sin() * (s as f32 * 0.25);
                self.tint((x + dx) as i32, y as i32, 0xFFE8_E0E8, 0.45 * (1.0 - s as f32 / 12.0));
            }
        }
        for x in [cx - 8, cx + 8] {
            self.rect(x, gy - 11, 1, 4, 0xFFFF_F3E3);
            let f = (hash(x as u32 + (self.t * 10.0) as u32) % 2) as i32;
            self.halo(x as f32, (gy - 12 - f) as f32, 4.0, 0xFFFF_B05A, 0.5);
            self.put(x, gy - 12 - f, 0xFFFF_D25A);
        }
        for x in 0..self.cw {
            for y in gy..self.ch {
                let c = if y == gy { 0xFF8B_5A2B } else if x % 9 == 0 { 0xFF4A_2C1A } else { 0xFF5A_341C };
                self.put(x, y, c);
            }
        }
        // A cushion under each pet.
        let (_, xs) = self.spots();
        for x in xs {
            let c = (x / self.ps as f32) as i32;
            self.rect(c - 6, gy - 1, 13, 2, 0xFFB8_323F);
            self.rect(c - 5, gy - 2, 11, 1, 0xFFD9_4F5C);
        }
    }

    fn garden(&mut self) {
        let gy = self.ch - 6;
        self.sky(0xFF2B_2350, 0xFFE8_9A7A, gy);
        self.halo(self.cw as f32 * 0.7, gy as f32 - 8.0, 14.0, 0xFFFF_D8A8, 0.5);
        self.disc(self.cw as f32 * 0.7, gy as f32 - 8.0, 4.0, 0xFFFF_E6C0);
        for x in 0..self.cw {
            let xf = x as f32;
            let h = gy as f32 - 7.0 - 5.0 * (xf * 0.04).sin().abs() - 2.0 * (xf * 0.17).sin();
            for y in h as i32..gy {
                self.put(x, y, 0xFF4A_3A6E);
            }
        }
        for x in 0..self.cw {
            for y in gy..self.ch {
                let ripple = ((x as f32 * 0.3 + self.t * 1.2 + y as f32).sin() > 0.9) as u32 as f32;
                self.put(x, y, mix(0xFF3A_5C8C, 0xFFE8_9A7A, 0.15 + 0.2 * ripple));
            }
        }
        for i in 0..8u32 {
            let x = (hash(i * 13) % self.cw as u32) as i32;
            let y = gy + 1 + (hash(i * 5) % 4) as i32;
            self.rect(x - 2, y, 5, 1, 0xFF3F_9E52);
            if i % 2 == 0 {
                self.put(x, y - 1, 0xFFFF_8FAB);
                self.put(x - 1, y - 1, 0xFFFF_7EB6);
                self.put(x + 1, y - 1, 0xFFFF_7EB6);
            }
        }
        // Bamboo at both ends, swaying.
        for (i, base) in [2, 6, 10, self.cw - 12, self.cw - 7, self.cw - 3].into_iter().enumerate() {
            let sway = (self.t * 0.7 + i as f32).sin() * 1.5;
            for y in 0..gy {
                let x = base as f32 + sway * (1.0 - y as f32 / gy as f32);
                let c = if y % 7 == 0 { 0xFF2E_6B3A } else { 0xFF4F_9A5A };
                self.put(x as i32, y, c);
                if y % 7 == 3 {
                    self.put(x as i32 + 1 + (i as i32 % 2), y, 0xFF3F_9E52);
                    self.put(x as i32 + 2 + (i as i32 % 2), y - 1, 0xFF3F_9E52);
                }
            }
        }
        let (_, xs) = self.spots();
        for x in xs {
            let c = (x / self.ps as f32) as i32;
            self.rect(c - 6, gy - 1, 13, 2, 0xFF8A_7F6A);
            self.rect(c - 5, gy - 2, 11, 1, 0xFFA8_9F8A);
        }
        for i in 0..24u32 {
            let x = (hash(i * 3) % self.cw as u32) as f32 + (self.t * 0.5 + i as f32).sin() * 4.0;
            let y = (hash(i * 11) % gy.max(1) as u32) as f32 + (self.t * 0.7 + i as f32 * 2.0).cos() * 2.0;
            let a = 0.5 + 0.5 * (self.t * 2.0 + i as f32).sin();
            self.halo(x, y, 2.5, 0xFFFF_F08A, 0.5 * a);
            self.tint(x as i32, y as i32, 0xFFFF_F8C0, a);
        }
    }
}

/// Integer hash for scenery that stays put from frame to frame.
fn hash(n: u32) -> u32 {
    let mut x = n.wrapping_mul(0x9E37_79B9) ^ 0x85EB_CA6B;
    x ^= x >> 15;
    x = x.wrapping_mul(0x2C1B_3C6D);
    x ^= x >> 12;
    x
}

/// Opaque blend of two colors (`t` = 0 gives `a`).
fn mix(a: u32, b: u32, t: f32) -> u32 {
    let t = t.clamp(0.0, 1.0);
    let ch = |s: u32| {
        let (x, y) = (((a >> s) & 0xFF) as f32, ((b >> s) & 0xFF) as f32);
        ((x + (y - x) * t).round() as u32) << s
    };
    0xFF00_0000 | ch(16) | ch(8) | ch(0)
}

/// A premultiplied pixel with its alpha scaled by `f`.
fn scale(c: u32, f: f32) -> u32 {
    let s = |sh: u32| ((((c >> sh) & 0xFF) as f32 * f) as u32) << sh;
    s(24) | s(16) | s(8) | s(0)
}

fn over(d: &mut u32, s: u32) {
    let a = s >> 24;
    if a == 0 {
        return;
    }
    if a == 255 {
        *d = s;
        return;
    }
    let inv = 255 - a;
    let ch = |sh: u32| (((s >> sh) & 0xFF) + (((*d >> sh) & 0xFF) * inv + 127) / 255).min(255) << sh;
    *d = ch(24) | ch(16) | ch(8) | ch(0);
}

/// The hands of an upright sitting pet picture: the outermost opaque pixel on each side above
/// the lap, with the first light color just inside it (the dark outline is skipped). None for a
/// picture wider than tall, an animal lying down.
fn grips(sw: usize, sh: usize, px: &[u32]) -> Option<[(i32, i32, u32); 2]> {
    if sw * 10 > sh * 9 {
        return None;
    }
    let lap = sh * 72 / 100;
    let solid = |x: usize, y: usize| px[y * sw + x] >> 24 >= 0x80;
    let used = |x: &usize| (0..lap).any(|y| solid(*x, y));
    let side = |x: Option<usize>, step: i32| {
        let x = x?;
        let y = (0..lap).rev().find(|&y| solid(x, y))?;
        let light = |c: u32| ((c >> 16 & 0xFF) + (c >> 8 & 0xFF) + (c & 0xFF)) > 240;
        let c = (0..4)
            .flat_map(|d| [y, y.saturating_sub(1)].map(|yy| ((x as i32 - step * d).clamp(0, sw as i32 - 1) as usize, yy)))
            .map(|(xx, yy)| px[yy * sw + xx])
            .find(|&c| c >> 24 >= 0x80 && light(c))
            .unwrap_or(0xFFF1_C27D);
        Some((x as i32, y as i32, c | 0xFF00_0000))
    };
    Some([side((0..sw).find(used), -1)?, side((0..sw).rev().find(used), 1)?])
}

const MO_TOOL: u8 = 1;
const BELL_TOOL: u8 = 2;

/// Where the wooden fish and the bell of seat `i` stand (center x, width, height in px): the
/// fish on the outer side, the bell on the altar side, each sliding to the middle of the lap by
/// its `slide`.
fn tool_spots(cx: f32, sw: f32, i: usize, cell: i32, slide: [f32; 2]) -> [(f32, f32, f32); 2] {
    let side = if i % 2 == 0 { 1.0 } else { -1.0 };
    let reach = sw / 2.0 + cell as f32;
    let ease = |t: f32| t * t * (3.0 - 2.0 * t);
    let at = |r: &[&str], s: f32, t: f32| {
        let (w, h) = rows_px(r, cell);
        let home = cx + s * (reach + w as f32 / 2.0);
        (home + (cx - home) * ease(t), w as f32, h as f32)
    };
    [at(MO, side, slide[0]), at(BELL, -side, slide[1])]
}

/// `p` turned by `a` radians (y points down, so a positive angle turns clockwise on screen).
fn turn(p: (f32, f32), a: f32) -> (f32, f32) {
    let (s, c) = a.sin_cos();
    (p.0 * c - p.1 * s, p.0 * s + p.1 * c)
}

/// Screen box (x0, y0, x1, y1) holding the local box `r` (x0, x1, y0, y1) turned by `a` around `at`.
fn turned_box(r: (f32, f32, f32, f32), at: (f32, f32), a: f32, w: usize, h: usize) -> (i32, i32, i32, i32) {
    let pts = [(r.0, r.2), (r.1, r.2), (r.0, r.3), (r.1, r.3)].map(|p| turn(p, a));
    let lo = |f: fn(&(f32, f32)) -> f32| pts.iter().map(f).fold(f32::MAX, f32::min);
    let hi = |f: fn(&(f32, f32)) -> f32| pts.iter().map(f).fold(f32::MIN, f32::max);
    (
        ((at.0 + lo(|p| p.0)).floor() as i32).max(0),
        ((at.1 + lo(|p| p.1)).floor() as i32).max(0),
        ((at.0 + hi(|p| p.0)).ceil() as i32).min(w as i32 - 1),
        ((at.1 + hi(|p| p.1)).ceil() as i32).min(h as i32 - 1),
    )
}

/// Draws a picture turned by `a` around its point `pivot`, which lands on `at` (nearest pixel).
#[allow(clippy::too_many_arguments)]
fn blit_turned(buf: &mut [u32], w: usize, h: usize, px: &[u32], sw: usize, sh: usize, pivot: (f32, f32), at: (f32, f32), a: f32) {
    let (x0, y0, x1, y1) = turned_box((-pivot.0, sw as f32 - pivot.0, -pivot.1, sh as f32 - pivot.1), at, a, w, h);
    for y in y0..=y1 {
        for x in x0..=x1 {
            let (lx, ly) = turn((x as f32 + 0.5 - at.0, y as f32 + 0.5 - at.1), -a);
            let (sx, sy) = ((lx + pivot.0).floor() as i32, (ly + pivot.1).floor() as i32);
            if sx >= 0 && sy >= 0 && (sx as usize) < sw && (sy as usize) < sh {
                over(&mut buf[y as usize * w + x as usize], px[sy as usize * sw + sx as usize]);
            }
        }
    }
}

/// An outlined block over the local box `r` (x0, x1, y0, y1), turned by `a` around `at`.
fn fill_turned(buf: &mut [u32], w: usize, h: usize, r: (f32, f32, f32, f32), at: (f32, f32), a: f32, c: u32) {
    let (x0, y0, x1, y1) = turned_box(r, at, a, w, h);
    for y in y0..=y1 {
        for x in x0..=x1 {
            let (lx, ly) = turn((x as f32 + 0.5 - at.0, y as f32 + 0.5 - at.1), -a);
            if lx < r.0 || lx > r.1 || ly < r.2 || ly > r.3 {
                continue;
            }
            let edge = lx - r.0 < 1.0 || r.1 - lx < 1.0 || ly - r.2 < 1.0 || r.3 - ly < 1.0;
            buf[y as usize * w + x as usize] = if edge { 0xFF2B_2233 } else { c };
        }
    }
}

fn blit(buf: &mut [u32], w: usize, h: usize, px: &[u32], sw: usize, sh: usize, x: i32, y: i32) {
    for sy in 0..sh {
        let dy = y + sy as i32;
        if dy < 0 || dy >= h as i32 {
            continue;
        }
        for sx in 0..sw {
            let dx = x + sx as i32;
            if dx >= 0 && dx < w as i32 {
                over(&mut buf[dy as usize * w + dx as usize], px[sy * sw + sx]);
            }
        }
    }
}

fn rows_px(rows: &[&str], cell: i32) -> (i32, i32) {
    let (w, h) = crate::character::rows_size(rows);
    (w as i32 * cell, h as i32 * cell)
}

fn rows(buf: &mut [u32], w: usize, h: usize, rows: &[&str], cell: i32, x: i32, y: i32) {
    for (ry, row) in rows.iter().enumerate() {
        for (rx, b) in row.bytes().enumerate() {
            let c = crate::character::palette(b);
            if c == 0 {
                continue;
            }
            for yy in 0..cell {
                for xx in 0..cell {
                    let (px, py) = (x + rx as i32 * cell + xx, y + ry as i32 * cell + yy);
                    if px >= 0 && py >= 0 && (px as usize) < w && (py as usize) < h {
                        over(&mut buf[py as usize * w + px as usize], c);
                    }
                }
            }
        }
    }
}

/// A soft round light (premultiplied, fading out from the middle).
#[allow(clippy::too_many_arguments)]
fn glow(buf: &mut [u32], w: usize, h: usize, cx: f32, cy: f32, r: f32, c: u32, a: f32) {
    for y in ((cy - r) as i32).max(0)..((cy + r) as i32).min(h as i32) {
        for x in ((cx - r) as i32).max(0)..((cx + r) as i32).min(w as i32) {
            let d = ((x as f32 - cx).powi(2) + (y as f32 - cy).powi(2)).sqrt() / r;
            if d < 1.0 {
                let p = &mut buf[y as usize * w + x as usize];
                *p = mix(*p | 0xFF00_0000, c, a * (1.0 - d) * (1.0 - d)) & 0x00FF_FFFF | (*p & 0xFF00_0000);
            }
        }
    }
}

fn round_rect(buf: &mut [u32], w: i32, h: i32, r: RECT, color: u32) {
    let rad = ((r.bottom - r.top) as f32 / 2.0).max(1.0);
    for y in r.top.max(0)..r.bottom.min(h) {
        for x in r.left.max(0)..r.right.min(w) {
            let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
            let cx = fx.clamp(r.left as f32 + rad, r.right as f32 - rad);
            let cy = (r.top + r.bottom) as f32 / 2.0;
            let d = ((fx - cx).powi(2) + (fy - cy).powi(2)).sqrt();
            let cov = (rad - d + 0.5).clamp(0.0, 1.0);
            if cov > 0.0 {
                buf[(y * w + x) as usize] = scale(color, cov);
            }
        }
    }
}

fn cross(buf: &mut [u32], w: i32, h: i32, r: RECT, k: f32) {
    let (cx, cy) = ((r.left + r.right) as f32 / 2.0, (r.top + r.bottom) as f32 / 2.0);
    let (arm, thick) = (5.0 * k, 1.1 * k);
    for y in r.top.max(0)..r.bottom.min(h) {
        for x in r.left.max(0)..r.right.min(w) {
            let (dx, dy) = ((x as f32 + 0.5 - cx).abs(), (y as f32 + 0.5 - cy).abs());
            let along = ((dx + dy) / 2.0).min(arm);
            let cov = (thick - (dx - along).hypot(dy - along) + 0.5).clamp(0.0, 1.0);
            if cov > 0.0 {
                let d = &mut buf[(y * w + x) as usize];
                *d = mix(*d, 0xFF_FFFF, cov) | 0xFF00_0000;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kinds_round_trip_their_codes() {
        for k in CalmKind::ALL {
            assert_eq!(CalmKind::from_code(k.code()), Some(k));
        }
    }

    #[test]
    fn a_click_brings_the_wooden_fish_or_the_bell_to_the_middle() {
        let area = RECT { left: 0, top: 0, right: 800, bottom: 600 };
        let mut c = Calm::new(CalmKind::Knock, area, 1.0, 7, 1, vec![(30, 40, vec![0xFFFF_FFFF; 1200]); 2], false);
        c.sounds.clear();
        let (gy, xs) = c.spots();
        let feet = (gy * c.ps) as f32;
        let [(mx, _, mh), (bx, _, bh)] = tool_spots(xs[0], 30.0, 0, 2, [0.0; 2]);
        c.act(Some((bx, feet - bh / 2.0)));
        assert_eq!(c.sounds, vec![Sfx::Bowl], "a click on the bell rings it");
        assert!(c.out.iter().any(|m| m == "calm_b|7"));
        c.act(None);
        assert_eq!(c.sounds.last(), Some(&Sfx::Bowl), "a click elsewhere plays the one in front");
        for _ in 0..10 {
            c.update(0.1);
        }
        assert_eq!(c.seats[0].slide, [0.0, 1.0], "the bell came to the middle");
        c.act(Some((mx, feet - mh / 2.0)));
        assert_eq!(c.sounds.last(), Some(&Sfx::Knock));
        for _ in 0..10 {
            c.update(0.1);
        }
        assert_eq!(c.seats[0].slide, [1.0, 0.0], "the wooden fish took its place");
    }

    #[test]
    fn a_silent_member_leaves_the_scene() {
        let area = RECT { left: 0, top: 0, right: 800, bottom: 600 };
        let mut c = Calm::new(CalmKind::Knock, area, 1.0, 7, 1, vec![(2, 2, vec![0xFFFF_FFFF; 4]); 2], false);
        c.remote(3, "in", 7);
        c.remote(4, "in", 8);
        assert_eq!(c.count(), 2, "only the same scene's members join");
        assert_eq!(c.missing(), vec![3]);
        for _ in 0..(GONE as i32 + 1) * 10 {
            c.update(0.1);
        }
        assert_eq!(c.count(), 1);
        c.remote(3, "k", 7);
        assert!(c.sounds.is_empty(), "a member who left knocks no more");
        let hwnd = c.win.hwnd as usize;
        c.event(hwnd, EvKind::LDown, (10.0, 10.0));
        assert!(c.sounds.is_empty(), "a press may still become a drag");
        c.event(hwnd, EvKind::LUp, (10.0, 10.0));
        assert_eq!(c.sounds, vec![Sfx::Knock], "a click on the scene knocks our wooden fish");
        assert!(c.out.iter().any(|m| m == "calm_k|7"));
        assert!(c.out.iter().any(|m| m == "calm_in|7"));
    }

    #[test]
    fn the_scene_is_dragged_from_side_to_side_and_closed_with_the_cross() {
        let area = RECT { left: 0, top: 0, right: 1600, bottom: 600 };
        let mut c = Calm::new(CalmKind::Knock, area, 1.0, 7, 1, vec![(2, 2, vec![0xFFFF_FFFF; 4]); 2], false);
        c.sounds.clear();
        let hwnd = c.win.hwnd as usize;
        let settle = |c: &mut Calm| (0..60).for_each(|_| c.update(1.0 / 60.0));
        let right = c.origin.0;
        assert_eq!(right, 1600 - c.win.w);
        let y = c.origin.1 as f32 + 60.0;
        let x = right as f32 + 50.0;

        c.event(hwnd, EvKind::LDown, (x, y));
        c.event(hwnd, EvKind::Move, (x - 100.0, y));
        assert_eq!(c.origin.0, right - 100, "it follows the mouse");
        c.event(hwnd, EvKind::LUp, (x - 100.0, y));
        settle(&mut c);
        assert_eq!((c.left, c.origin.0), (false, right), "a short drag goes back");

        c.event(hwnd, EvKind::LDown, (x, y));
        c.event(hwnd, EvKind::Move, (100.0, y));
        c.event(hwnd, EvKind::LUp, (100.0, y));
        settle(&mut c);
        assert_eq!((c.left, c.origin.0), (true, 0), "a long one takes it to the other side");
        assert!(c.sounds.is_empty(), "dragging knocks nothing");

        let end = c.buttons.last().map(|b| b.1).unwrap();
        let p = c.panel.rect();
        let at = ((p.left + (end.left + end.right) / 2) as f32, (p.top + (end.top + end.bottom) / 2) as f32);
        let panel = c.panel.hwnd as usize;
        assert!(matches!(c.event(panel, EvKind::LDown, at), CalmUi::None));
        assert!(matches!(c.event(panel, EvKind::LUp, at), CalmUi::End));
    }

    #[test]
    #[ignore]
    fn calm_preview() {
        let dir = std::env::var("MPETS_PREVIEW").expect("MPETS_PREVIEW");
        let area = RECT { left: 0, top: 0, right: 1280, bottom: 720 };
        let woman = crate::character::Character::person(1, &crate::look::Look::for_gender(true));
        let cat = crate::character::Character::person(1, &crate::look::Look::for_gender(false));
        let px = (PET_PX * 1.25) as usize;
        for kind in CalmKind::ALL {
            let mini = |ch: &crate::character::Character| -> Vec<Sprite> { kind.keys().iter().map(|&k| ch.mini(k, px)).collect() };
            let mut c = Calm::new(kind, area, 1.25, 1, 1, mini(&woman), kind.code() % 2 == 0);
            c.remote(2, "in", 1);
            c.seat(2, mini(&cat));
            c.knock(1, BELL_TOOL);
            c.knock(2, MO_TOOL);
            for i in 0..300 {
                if i % 20 == 0 {
                    c.remote(2, "in", 1);
                }
                c.update(0.1);
            }
            let (w, h) = (c.win.w as u32, c.win.h as u32);
            let mut px = c.win.buffer().to_vec();
            let (r, (pw, ph)) = (c.panel.rect(), (c.panel.w as usize, c.panel.h as usize));
            let panel = c.panel.buffer().to_vec();
            blit(&mut px, w as usize, h as usize, &panel, pw, ph, r.left - c.origin.0, r.top - c.origin.1);
            let img = image::RgbaImage::from_fn(w, h, |x, y| {
                let p = px[(y * w + x) as usize];
                image::Rgba([(p >> 16) as u8, (p >> 8) as u8, p as u8, 255])
            });
            img.save(format!("{dir}/calm_{}.png", kind.code())).unwrap();
        }
    }
}
