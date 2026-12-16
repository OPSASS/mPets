use windows_sys::Win32::Foundation::RECT;
use windows_sys::Win32::Graphics::Gdi::HFONT;

use crate::win::{self, EvKind, PetWindow, WinKind};

pub const COLORS: [u32; 10] = [0x1E1E1E, 0xFFFFFF, 0xE63946, 0xFF8C1A, 0xFFD60A, 0x2DC653, 0x00B4D8, 0x3A56E0, 0x9B5DE5, 0xFF70A6];
/// Pen widths, in thousandths of the screen height.
pub const SIZES: [u8; 4] = [3, 6, 12, 24];
const MAX_STROKES: usize = 3000;
const MAX_POINTS: usize = 6000;
/// Seconds between updates of the stroke being drawn.
const SEND_EVERY: f32 = 0.06;
/// Alpha of empty canvas while drawing, so the mouse lands on the canvas and not on what is under it.
const CATCH: u32 = 0x0100_0000;

const T_STROKE: u8 = 1;
const T_UNDO: u8 = 2;
const T_CLEAR: u8 = 3;
const T_WANT: u8 = 4;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tool {
    Pen,
    Line,
    Rect,
    Oval,
    Eraser,
}

const TOOLS: [(Tool, &str); 5] = [(Tool::Pen, "Bút"), (Tool::Line, "Thẳng"), (Tool::Rect, "Khung"), (Tool::Oval, "Tròn"), (Tool::Eraser, "Tẩy")];

impl Tool {
    fn code(self) -> u8 {
        TOOLS.iter().position(|t| t.0 == self).unwrap_or(0) as u8
    }

    fn from_code(c: u8) -> Tool {
        TOOLS.get(c as usize).map_or(Tool::Pen, |t| t.0)
    }

    fn shape(self) -> bool {
        matches!(self, Tool::Line | Tool::Rect | Tool::Oval)
    }
}

/// One stroke, its points across the screen from 0 to 65535 both ways.
#[derive(Clone, Debug, PartialEq)]
pub struct Stroke {
    pub owner: u8,
    pub seq: u16,
    pub tool: Tool,
    pub color: u32,
    pub size: u8,
    pub pts: Vec<(u16, u16)>,
}

/// A drawing message between the computers of a room.
#[derive(Clone, Debug, PartialEq)]
pub enum Msg {
    /// Points of a stroke from index `start` on (earlier ones kept, later ones replaced).
    Stroke { stroke: Stroke, start: u16 },
    Undo { owner: u8, seq: u16 },
    Clear,
    /// Asks for every stroke (after opening the canvas).
    Want,
}

impl Msg {
    pub fn encode(&self) -> Vec<u8> {
        match self {
            Msg::Stroke { stroke: s, start } => {
                let mut v = vec![T_STROKE, s.owner];
                v.extend_from_slice(&s.seq.to_le_bytes());
                v.push(s.tool.code());
                v.extend_from_slice(&[(s.color >> 16) as u8, (s.color >> 8) as u8, s.color as u8, s.size]);
                v.extend_from_slice(&start.to_le_bytes());
                for &(x, y) in s.pts.iter().skip(*start as usize) {
                    v.extend_from_slice(&x.to_le_bytes());
                    v.extend_from_slice(&y.to_le_bytes());
                }
                v
            }
            Msg::Undo { owner, seq } => {
                let mut v = vec![T_UNDO, *owner];
                v.extend_from_slice(&seq.to_le_bytes());
                v
            }
            Msg::Clear => vec![T_CLEAR],
            Msg::Want => vec![T_WANT],
        }
    }

    pub fn decode(d: &[u8]) -> Option<Msg> {
        let u16at = |i: usize| d.get(i..i + 2).map(|b| u16::from_le_bytes([b[0], b[1]]));
        Some(match *d.first()? {
            T_STROKE => {
                let start = u16at(9)?;
                let pts: Vec<(u16, u16)> = d.get(11..)?.chunks_exact(4).take(MAX_POINTS).map(|c| (u16::from_le_bytes([c[0], c[1]]), u16::from_le_bytes([c[2], c[3]]))).collect();
                let color = (*d.get(5)? as u32) << 16 | (*d.get(6)? as u32) << 8 | *d.get(7)? as u32;
                let stroke = Stroke { owner: *d.get(1)?, seq: u16at(2)?, tool: Tool::from_code(*d.get(4)?), color, size: (*d.get(8)?).clamp(1, 60), pts };
                // On the wire only the new points travel: put them back after `start`.
                let mut s = stroke;
                let mut all = vec![(0, 0); start as usize];
                all.append(&mut s.pts);
                s.pts = all;
                Msg::Stroke { stroke: s, start }
            }
            T_UNDO => Msg::Undo { owner: *d.get(1)?, seq: u16at(2)? },
            T_CLEAR => Msg::Clear,
            T_WANT => Msg::Want,
            _ => return None,
        })
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Btn {
    Tool(Tool),
    Color(usize),
    Size(usize),
    Undo,
    Clear,
    Toggle,
    Close,
}

/// What the user did on the drawing tools.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Ui {
    None,
    Close,
}

/// A see-through canvas over the screen that the whole room draws on, with a toolbar.
pub struct Canvas {
    win: PetWindow,
    bar: PetWindow,
    area: RECT,
    k: f32,
    me: u8,
    seq: u16,
    strokes: Vec<Stroke>,
    tool: Tool,
    color: usize,
    size: usize,
    /// The mouse draws (else the canvas only shows the drawing and lets clicks through).
    pub drawing: bool,
    /// The stroke being drawn here (index in `strokes`) and how many of its points went out.
    cur: Option<(usize, usize)>,
    /// The canvas before the shape being dragged, to draw it again at each move.
    snap: Option<Vec<u32>>,
    full: bool,
    dirty: bool,
    send_t: f32,
    out: Vec<(u8, Vec<u8>)>,
    font: HFONT,
    bar_pos: (i32, i32),
    btns: Vec<(Btn, RECT)>,
    drag_bar: Option<(f32, f32)>,
    bar_dirty: bool,
}

impl Canvas {
    pub fn open(area: RECT, k: f32, me: u8, drawing: bool) -> Canvas {
        let mut win = PetWindow::create(WinKind::Pet);
        let (w, h) = (area.right - area.left, area.bottom - area.top);
        win.resize(w, h);
        let mut c = Canvas {
            win,
            bar: PetWindow::create(WinKind::Pet),
            area,
            k,
            me,
            seq: 0,
            strokes: Vec::new(),
            tool: Tool::Pen,
            color: 2,
            size: 1,
            drawing,
            cur: None,
            snap: None,
            full: true,
            dirty: true,
            send_t: 0.0,
            out: vec![(0, Msg::Want.encode())],
            font: win::font((12.5 * k) as i32, true),
            bar_pos: (0, 0),
            btns: Vec::new(),
            drag_bar: None,
            bar_dirty: true,
        };
        c.layout_bar();
        c.bar_pos = (area.left + (w - c.bar.w) / 2, area.top + (8.0 * k) as i32);
        c.tick(0.0);
        c
    }

    /// Lets the mouse draw on the open canvas.
    pub fn take_pen(&mut self) {
        self.set_drawing(true);
        self.bar_dirty = true;
    }

    pub fn owns(&self, hwnd: usize) -> bool {
        hwnd == self.win.hwnd as usize || hwnd == self.bar.hwnd as usize
    }

    /// Messages for the room: (member or 0 for everyone, data).
    pub fn take_out(&mut self) -> Vec<(u8, Vec<u8>)> {
        std::mem::take(&mut self.out)
    }

    fn blank(&self) -> u32 {
        if self.drawing { CATCH } else { 0 }
    }

    fn to_px(&self, p: (u16, u16)) -> (f32, f32) {
        let (w, h) = (self.win.w as f32 - 1.0, self.win.h as f32 - 1.0);
        (p.0 as f32 / 65535.0 * w, p.1 as f32 / 65535.0 * h)
    }

    fn to_unit(&self, c: (f32, f32)) -> (u16, u16) {
        let (w, h) = ((self.win.w - 1).max(1) as f32, (self.win.h - 1).max(1) as f32);
        let x = ((c.0 - self.area.left as f32) / w * 65535.0).clamp(0.0, 65535.0);
        let y = ((c.1 - self.area.top as f32) / h * 65535.0).clamp(0.0, 65535.0);
        (x as u16, y as u16)
    }

    pub fn receive(&mut self, from: u8, msg: Msg) {
        match msg {
            Msg::Want => {
                for s in &self.strokes {
                    self.out.push((from, Msg::Stroke { stroke: s.clone(), start: 0 }.encode()));
                }
            }
            Msg::Stroke { stroke, start } => {
                let start = start as usize;
                if stroke.owner == self.me && self.cur.is_some_and(|c| self.strokes[c.0].seq == stroke.seq) {
                    return;
                }
                match self.strokes.iter().position(|s| s.owner == stroke.owner && s.seq == stroke.seq) {
                    Some(i) => {
                        let s = &mut self.strokes[i];
                        let had = s.pts.len();
                        if start > had {
                            return;
                        }
                        s.pts.truncate(start);
                        s.pts.extend_from_slice(&stroke.pts[start.min(stroke.pts.len())..]);
                        s.pts.truncate(MAX_POINTS);
                        if start < had || s.tool.shape() {
                            self.full = true;
                        } else {
                            self.paint(i, start.saturating_sub(1));
                        }
                    }
                    None => {
                        if start != 0 || self.strokes.len() >= MAX_STROKES {
                            return;
                        }
                        if stroke.owner == self.me {
                            self.seq = self.seq.max(stroke.seq.wrapping_add(1));
                        }
                        self.strokes.push(stroke);
                        self.paint(self.strokes.len() - 1, 0);
                    }
                }
                self.dirty = true;
            }
            Msg::Undo { owner, seq } => {
                let before = self.strokes.len();
                self.strokes.retain(|s| !(s.owner == owner && s.seq == seq));
                if self.strokes.len() != before {
                    self.cur = None;
                    self.full = true;
                }
            }
            Msg::Clear => {
                self.strokes.clear();
                self.cur = None;
                self.snap = None;
                self.full = true;
            }
        }
    }

    /// Draws stroke `i` from point `from` on onto the canvas.
    fn paint(&mut self, i: usize, from: usize) {
        let s = self.strokes[i].clone();
        let r = (s.size as f32 * self.win.h as f32 / 2000.0).max(1.0);
        let color = if s.tool == Tool::Eraser { self.blank() } else { 0xFF00_0000 | s.color };
        let pts: Vec<(f32, f32)> = s.pts.iter().map(|&p| self.to_px(p)).collect();
        let (w, h) = (self.win.w, self.win.h);
        let buf = self.win.buffer();
        let mut line = |a: (f32, f32), b: (f32, f32)| segment(buf, w, h, a, b, r, color);
        match s.tool {
            Tool::Pen | Tool::Eraser => {
                if pts.len() == 1 {
                    line(pts[0], pts[0]);
                }
                for j in from.max(1)..pts.len() {
                    line(pts[j - 1], pts[j]);
                }
            }
            _ if pts.len() < 2 => {}
            Tool::Line => line(pts[0], pts[1]),
            Tool::Rect => {
                let (a, b) = (pts[0], pts[1]);
                line(a, (b.0, a.1));
                line((b.0, a.1), b);
                line(b, (a.0, b.1));
                line((a.0, b.1), a);
            }
            Tool::Oval => {
                let (a, b) = (pts[0], pts[1]);
                let (cx, cy, rx, ry) = ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0, (b.0 - a.0).abs() / 2.0, (b.1 - a.1).abs() / 2.0);
                let n = ((rx + ry) * 0.6).clamp(24.0, 400.0) as usize;
                let at = |t: usize| {
                    let th = t as f32 / n as f32 * std::f32::consts::TAU;
                    (cx + rx * th.cos(), cy + ry * th.sin())
                };
                for t in 0..n {
                    line(at(t), at(t + 1));
                }
            }
        }
    }

    fn redraw(&mut self) {
        let blank = self.blank();
        self.win.buffer().fill(blank);
        for i in 0..self.strokes.len() {
            self.paint(i, 0);
        }
        self.full = false;
        self.dirty = true;
    }

    /// Mouse on the canvas or the toolbar, `c` on the screen.
    pub fn event(&mut self, hwnd: usize, kind: EvKind, c: (f32, f32)) -> Ui {
        if hwnd == self.bar.hwnd as usize {
            return self.bar_event(kind, c);
        }
        if !self.drawing {
            return Ui::None;
        }
        let p = self.to_unit(c);
        match kind {
            EvKind::LDown => {
                if self.strokes.len() >= MAX_STROKES {
                    return Ui::None;
                }
                let s = Stroke { owner: self.me, seq: self.seq, tool: self.tool, color: COLORS[self.color], size: if self.tool == Tool::Eraser { SIZES[self.size] * 3 } else { SIZES[self.size] }, pts: vec![p] };
                self.seq = self.seq.wrapping_add(1);
                if self.tool.shape() {
                    let mut s = s;
                    s.pts.push(p);
                    self.snap = Some(self.win.buffer().to_vec());
                    self.strokes.push(s);
                } else {
                    self.strokes.push(s);
                    self.paint(self.strokes.len() - 1, 0);
                }
                self.cur = Some((self.strokes.len() - 1, 0));
                self.dirty = true;
            }
            EvKind::Move => {
                let Some((i, _)) = self.cur else { return Ui::None };
                let s = &mut self.strokes[i];
                if s.tool.shape() {
                    s.pts[1] = p;
                    if let Some(snap) = &self.snap {
                        let snap = snap.clone();
                        self.win.buffer().copy_from_slice(&snap);
                    }
                    self.paint(i, 0);
                } else {
                    let last = *s.pts.last().unwrap_or(&p);
                    if last == p || s.pts.len() >= MAX_POINTS {
                        return Ui::None;
                    }
                    s.pts.push(p);
                    let n = s.pts.len();
                    self.paint(i, n - 1);
                }
                self.dirty = true;
            }
            EvKind::LUp | EvKind::CaptureLost => {
                if self.cur.is_some() {
                    self.flush(true);
                    self.cur = None;
                    if self.snap.take().is_some() {
                        self.full = true;
                    }
                }
            }
            _ => {}
        }
        Ui::None
    }

    /// Sends the new points of the stroke being drawn.
    fn flush(&mut self, end: bool) {
        let Some((i, sent)) = self.cur else { return };
        let s = &self.strokes[i];
        let start = if s.tool.shape() { 0 } else { sent };
        if start >= s.pts.len() && !end {
            return;
        }
        let start = start.min(s.pts.len());
        self.out.push((0, Msg::Stroke { stroke: s.clone(), start: start as u16 }.encode()));
        self.cur = Some((i, s.pts.len()));
    }

    fn bar_event(&mut self, kind: EvKind, c: (f32, f32)) -> Ui {
        let (lx, ly) = ((c.0 as i32) - self.bar_pos.0, (c.1 as i32) - self.bar_pos.1);
        let btn = self.btns.iter().find(|(_, r)| lx >= r.left && lx < r.right && ly >= r.top && ly < r.bottom).map(|b| b.0);
        match kind {
            EvKind::LDown if btn.is_none() => self.drag_bar = Some((lx as f32, ly as f32)),
            EvKind::Move => {
                if let Some((ox, oy)) = self.drag_bar {
                    self.bar_pos = ((c.0 - ox) as i32, (c.1 - oy) as i32);
                    self.bar.move_to(self.bar_pos.0, self.bar_pos.1);
                }
            }
            EvKind::LUp | EvKind::CaptureLost => {
                if self.drag_bar.take().is_some() || kind != EvKind::LUp {
                    return Ui::None;
                }
                match btn {
                    Some(Btn::Tool(t)) => {
                        self.tool = t;
                        self.set_drawing(true);
                    }
                    Some(Btn::Color(i)) => {
                        self.color = i;
                        if self.tool == Tool::Eraser {
                            self.tool = Tool::Pen;
                        }
                        self.set_drawing(true);
                    }
                    Some(Btn::Size(i)) => self.size = i,
                    Some(Btn::Undo) => {
                        if let Some(i) = self.strokes.iter().rposition(|s| s.owner == self.me) {
                            let s = self.strokes.remove(i);
                            self.out.push((0, Msg::Undo { owner: s.owner, seq: s.seq }.encode()));
                            self.cur = None;
                            self.full = true;
                        }
                    }
                    Some(Btn::Clear) => {
                        self.receive(self.me, Msg::Clear);
                        self.out.push((0, Msg::Clear.encode()));
                    }
                    Some(Btn::Toggle) => {
                        let on = !self.drawing;
                        self.set_drawing(on);
                    }
                    Some(Btn::Close) => return Ui::Close,
                    None => {}
                }
                self.bar_dirty = true;
            }
            _ => {}
        }
        Ui::None
    }

    fn set_drawing(&mut self, on: bool) {
        if self.drawing == on {
            return;
        }
        let (from, to) = if on { (0, CATCH) } else { (CATCH, 0) };
        for c in self.win.buffer().iter_mut() {
            if *c == from {
                *c = to;
            }
        }
        self.drawing = on;
        self.dirty = true;
        self.bar_dirty = true;
    }

    pub fn tick(&mut self, dt: f32) {
        self.send_t -= dt;
        if self.send_t <= 0.0 && self.cur.is_some() {
            self.send_t = SEND_EVERY;
            self.flush(false);
        }
        if self.full && self.snap.is_none() {
            self.redraw();
        }
        if self.dirty {
            self.dirty = false;
            self.win.present(self.area.left, self.area.top);
            self.bar.keep_on_top();
        }
        if self.bar_dirty {
            self.bar_dirty = false;
            self.render_bar();
        }
    }

    /// Places the toolbar buttons and sizes its window.
    fn layout_bar(&mut self) {
        let k = self.k;
        let (pad, bh, gap) = ((8.0 * k) as i32, (26.0 * k) as i32, (4.0 * k) as i32);
        self.bar.resize(4, 4);
        let dc = self.bar.dc();
        let mut x = pad;
        self.btns.clear();
        let text_w = |t: &str| win::measure_text(dc, self.font, t, 2000).0 + (16.0 * k) as i32;
        let push = |b: Btn, w: i32, x: &mut i32, btns: &mut Vec<(Btn, RECT)>| {
            btns.push((b, RECT { left: *x, top: pad, right: *x + w, bottom: pad + bh }));
            *x += w + gap;
        };
        let mut btns = Vec::new();
        for (t, label) in TOOLS {
            push(Btn::Tool(t), text_w(label), &mut x, &mut btns);
        }
        x += pad;
        for i in 0..COLORS.len() {
            push(Btn::Color(i), bh - (2.0 * k) as i32, &mut x, &mut btns);
        }
        x += pad;
        for i in 0..SIZES.len() {
            push(Btn::Size(i), bh, &mut x, &mut btns);
        }
        x += pad;
        for (b, label) in [(Btn::Undo, "Hoàn tác"), (Btn::Clear, "Xóa hết"), (Btn::Toggle, "Thả chuột"), (Btn::Close, "Đóng")] {
            push(b, text_w(label), &mut x, &mut btns);
        }
        self.btns = btns;
        self.bar.resize(x - gap + pad, bh + 2 * pad);
    }

    fn render_bar(&mut self) {
        let k = self.k;
        let (w, h) = (self.bar.w, self.bar.h);
        let buf = self.bar.buffer();
        buf.fill(0);
        round_rect(buf, w, h, RECT { left: 0, top: 0, right: w, bottom: h }, 10.0 * k, 0xF02B_2233);
        let mut texts: Vec<(&str, RECT, u32)> = Vec::new();
        let toggle = if self.drawing { "Thả chuột" } else { "Vẽ tiếp" };
        for &(b, r) in &self.btns {
            let rad = (r.bottom - r.top) as f32 / 2.0;
            match b {
                Btn::Tool(t) => {
                    let on = self.drawing && self.tool == t;
                    round_rect(buf, w, h, r, 7.0 * k, if on { 0xFFFF_D166 } else { 0xFF4A_4057 });
                    let label = TOOLS.iter().find(|x| x.0 == t).map_or("", |x| x.1);
                    texts.push((label, r, if on { 0x2B2233 } else { 0xFFFFFF }));
                }
                Btn::Color(i) => {
                    if self.color == i && self.tool != Tool::Eraser {
                        round_rect(buf, w, h, r, rad, 0xFFFF_FFFF);
                    }
                    let inset = RECT { left: r.left + (3.0 * k) as i32, top: r.top + (3.0 * k) as i32, right: r.right - (3.0 * k) as i32, bottom: r.bottom - (3.0 * k) as i32 };
                    round_rect(buf, w, h, inset, rad, 0xFF00_0000 | COLORS[i]);
                }
                Btn::Size(i) => {
                    round_rect(buf, w, h, r, 7.0 * k, if self.size == i { 0xFF6B_6377 } else { 0xFF4A_4057 });
                    let d = (2.0 + i as f32 * 3.5) * k;
                    let (cx, cy) = ((r.left + r.right) as f32 / 2.0, (r.top + r.bottom) as f32 / 2.0);
                    let dot = RECT { left: (cx - d / 2.0) as i32, top: (cy - d / 2.0) as i32, right: (cx + d / 2.0).ceil() as i32, bottom: (cy + d / 2.0).ceil() as i32 };
                    round_rect(buf, w, h, dot, d / 2.0, 0xFFFF_FFFF);
                }
                Btn::Undo | Btn::Clear | Btn::Toggle | Btn::Close => {
                    let color = match b {
                        Btn::Close => 0xFFFF_4D6D,
                        Btn::Toggle if !self.drawing => 0xFF06_D6A0,
                        _ => 0xFF4A_4057,
                    };
                    round_rect(buf, w, h, r, 7.0 * k, color);
                    let label = match b {
                        Btn::Undo => "Hoàn tác",
                        Btn::Clear => "Xóa hết",
                        Btn::Toggle => toggle,
                        _ => "Đóng",
                    };
                    texts.push((label, r, 0xFFFFFF));
                }
            }
        }
        let dc = self.bar.dc();
        for (t, r, color) in &texts {
            let (tw, th) = win::measure_text(dc, self.font, t, 2000);
            let (cx, cy) = ((r.left + r.right) / 2, (r.top + r.bottom) / 2);
            win::draw_text(dc, self.font, t, RECT { left: cx - tw / 2, top: cy - th / 2, right: cx + tw / 2 + 2, bottom: cy + th / 2 + 2 }, *color);
        }
        for (_, r, _) in &texts {
            for y in r.top.max(0)..r.bottom.min(h) {
                for x in r.left.max(0)..r.right.min(w) {
                    let c = &mut self.bar.buffer()[(y * w + x) as usize];
                    *c |= 0xFF00_0000;
                }
            }
        }
        self.bar.present(self.bar_pos.0, self.bar_pos.1);
        self.bar.keep_on_top();
    }
}

impl Drop for Canvas {
    fn drop(&mut self) {
        win::delete_font(self.font);
    }
}

/// A round-capped line of radius `r` from `a` to `b`.
fn segment(buf: &mut [u32], w: i32, h: i32, a: (f32, f32), b: (f32, f32), r: f32, color: u32) {
    let len = (b.0 - a.0).hypot(b.1 - a.1);
    let steps = (len / (r * 0.5).max(1.0)).ceil().max(1.0) as usize;
    let ri = r.ceil() as i32;
    let r2 = r * r;
    for s in 0..=steps {
        let t = s as f32 / steps as f32;
        let (cx, cy) = (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t);
        let (ix, iy) = (cx.round() as i32, cy.round() as i32);
        for dy in -ri..=ri {
            let y = iy + dy;
            if y < 0 || y >= h {
                continue;
            }
            for dx in -ri..=ri {
                let x = ix + dx;
                if x >= 0 && x < w && (dx * dx + dy * dy) as f32 <= r2 + 0.5 {
                    buf[(y * w + x) as usize] = color;
                }
            }
        }
    }
}

/// Fills a rounded rectangle (`color` premultiplied, alpha in the top byte).
fn round_rect(buf: &mut [u32], w: i32, h: i32, r: RECT, rad: f32, color: u32) {
    let rad = rad.min((r.right - r.left) as f32 / 2.0).min((r.bottom - r.top) as f32 / 2.0);
    let (mx, my) = ((r.left + r.right) as f32 / 2.0, (r.top + r.bottom) as f32 / 2.0);
    let (hw, hh) = ((r.right - r.left) as f32 / 2.0 - rad, (r.bottom - r.top) as f32 / 2.0 - rad);
    for y in r.top.max(0)..r.bottom.min(h) {
        for x in r.left.max(0)..r.right.min(w) {
            let qx = ((x as f32 + 0.5 - mx).abs() - hw).max(0.0);
            let qy = ((y as f32 + 0.5 - my).abs() - hh).max(0.0);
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
        let s = Stroke { owner: 3, seq: 9, tool: Tool::Oval, color: 0x3A56E0, size: 12, pts: vec![(1, 2), (60000, 500)] };
        for m in [Msg::Stroke { stroke: s.clone(), start: 0 }, Msg::Undo { owner: 3, seq: 9 }, Msg::Clear, Msg::Want] {
            assert_eq!(Msg::decode(&m.encode()), Some(m));
        }
        // Only the new points travel; the rest are placeholders the receiver already has.
        let mut long = s.clone();
        long.tool = Tool::Pen;
        long.pts = vec![(1, 1), (2, 2), (3, 3)];
        let got = Msg::decode(&Msg::Stroke { stroke: long.clone(), start: 2 }.encode()).unwrap();
        let Msg::Stroke { stroke, start } = got else { panic!() };
        assert_eq!(start, 2);
        assert_eq!(stroke.pts[2], (3, 3));
        assert_eq!(stroke.pts.len(), 3);
    }

    #[test]
    #[ignore]
    fn draw_preview() {
        let dir = std::env::var("MPETS_PREVIEW").expect("MPETS_PREVIEW");
        let area = RECT { left: 0, top: 0, right: 1400, bottom: 500 };
        let mut c = Canvas::open(area, 1.25, 1, true);
        let wave: Vec<(u16, u16)> = (0..60).map(|i| ((i * 900) as u16, (30000.0 + 9000.0 * (i as f32 / 6.0).sin()) as u16)).collect();
        let strokes = [
            Stroke { owner: 2, seq: 0, tool: Tool::Pen, color: COLORS[2], size: 12, pts: wave },
            Stroke { owner: 2, seq: 1, tool: Tool::Rect, color: COLORS[6], size: 6, pts: vec![(40000, 20000), (60000, 50000)] },
            Stroke { owner: 2, seq: 2, tool: Tool::Oval, color: COLORS[4], size: 24, pts: vec![(5000, 40000), (25000, 60000)] },
            Stroke { owner: 2, seq: 3, tool: Tool::Eraser, color: 0, size: 36, pts: vec![(20000, 20000), (20000, 60000)] },
        ];
        for s in strokes {
            c.receive(2, Msg::Stroke { stroke: s, start: 0 });
        }
        c.tick(0.0);
        let (w, h) = (c.win.w, c.win.h);
        let mut img = image::RgbaImage::from_pixel(w as u32, h as u32, image::Rgba([200, 210, 220, 255]));
        for (i, &p) in c.win.buffer().iter().enumerate() {
            if p >> 24 > 2 {
                img.put_pixel(i as u32 % w as u32, i as u32 / w as u32, image::Rgba([(p >> 16) as u8, (p >> 8) as u8, p as u8, 255]));
            }
        }
        let bw = c.bar.w;
        for (i, &p) in c.bar.buffer().iter().enumerate() {
            if p >> 24 > 0 {
                img.put_pixel(10 + i as u32 % bw as u32, 10 + i as u32 / bw as u32, image::Rgba([(p >> 16) as u8, (p >> 8) as u8, p as u8, 255]));
            }
        }
        img.save(format!("{dir}/draw.png")).unwrap();
    }

    #[test]
    fn a_segment_stays_inside_the_buffer() {
        let (w, h) = (40, 30);
        let mut buf = vec![0u32; (w * h) as usize];
        segment(&mut buf, w, h, (-10.0, -10.0), (60.0, 50.0), 4.0, 0xFF00_00FF);
        assert!(buf.iter().any(|&c| c != 0));
        segment(&mut buf, w, h, (20.0, 15.0), (20.0, 15.0), 1.0, 0xFFFF_0000);
        assert_eq!(buf[(15 * w + 20) as usize], 0xFFFF_0000);
    }
}
