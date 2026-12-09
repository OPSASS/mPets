use std::mem::{size_of, zeroed};
use std::ptr::null_mut;

use windows_sys::Win32::Foundation::RECT;
use windows_sys::Win32::Graphics::Gdi::*;

use crate::world::{Surface, World};

pub mod objects;
pub use objects::Kind;

const GRAVITY: f32 = 2400.0;
/// A moved element stays where the pet left it this long unless the user puts it back first.
const REST_TIME: f32 = 600.0;
/// Claw marks stay visible this long.
const SCRATCH_TIME: f32 = 90.0;
/// Dropping a dragged copy this close to its home snaps it back.
const SNAP: f32 = 40.0;
const RETURN_TIME: f32 = 0.8;

/// Captures a screen region (screen coordinates). Pixels are 0xAARRGGBB, alpha = 255.
/// The capture stays in RAM only and is never saved. Only a bit the pet picks up is shown to
/// the members of a LAN room.
pub fn capture(r: RECT) -> Option<Vec<u32>> {
    let (w, h) = (r.right - r.left, r.bottom - r.top);
    if w <= 0 || h <= 0 {
        return None;
    }
    unsafe {
        let screen = GetDC(null_mut());
        let mem = CreateCompatibleDC(screen);
        let mut bmi: BITMAPINFO = zeroed();
        bmi.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
        bmi.bmiHeader.biWidth = w;
        bmi.bmiHeader.biHeight = -h;
        bmi.bmiHeader.biPlanes = 1;
        bmi.bmiHeader.biBitCount = 32;
        bmi.bmiHeader.biCompression = BI_RGB;
        let mut bits = null_mut();
        let bmp = CreateDIBSection(mem, &bmi, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
        let old = SelectObject(mem, bmp);
        let ok = BitBlt(mem, 0, 0, w, h, screen, r.left, r.top, SRCCOPY) != 0;
        let out = if ok && !bits.is_null() {
            let src = std::slice::from_raw_parts(bits as *const u32, (w * h) as usize);
            Some(src.iter().map(|&c| c | 0xFF00_0000).collect())
        } else {
            None
        };
        SelectObject(mem, old);
        DeleteObject(bmp);
        DeleteDC(mem);
        ReleaseDC(null_mut(), screen);
        out
    }
}

#[inline]
fn diff(a: u32, b: u32) -> i32 {
    let d = |s: u32| (((a >> s) & 0xFF) as i32 - ((b >> s) & 0xFF) as i32).abs();
    d(16) + d(8) + d(0)
}

/// A text or icon element extracted from the screen.
pub struct Element {
    /// Top-left of the copy on screen.
    pub x0: i32,
    pub y0: i32,
    pub w: usize,
    pub h: usize,
    /// Copy (premultiplied ARGB, transparent background).
    pub sprite: Vec<u32>,
    pub patch_x: i32,
    pub patch_y: i32,
    pub patch_w: usize,
    pub patch_h: usize,
    /// Solid patch in the background color.
    pub patch: Vec<u32>,
    check_rect: RECT,
    check: Vec<u32>,
    /// A button or input box (opaque rectangle) rather than text or an icon.
    pub boxy: bool,
    /// A window corner (true = the right one): bites come off the outer corner.
    pub corner: Option<bool>,
    pub kind: Kind,
}

impl Element {
    /// A copy shown away from where it was taken (a pet of another computer picked it up):
    /// nothing to hide or watch on this screen.
    pub fn floating(x0: i32, y0: i32, w: usize, h: usize, sprite: Vec<u32>, boxy: bool) -> Element {
        Element {
            x0,
            y0,
            w,
            h,
            sprite,
            patch_x: x0,
            patch_y: y0,
            patch_w: 0,
            patch_h: 0,
            patch: Vec::new(),
            check_rect: RECT { left: 0, top: 0, right: 0, bottom: 0 },
            check: Vec::new(),
            boxy,
            corner: None,
            kind: if boxy { Kind::Button } else { Kind::Text },
        }
    }

    pub fn rect(&self) -> RECT {
        RECT {
            left: self.patch_x,
            top: self.patch_y,
            right: self.patch_x + self.patch_w as i32,
            bottom: self.patch_y + self.patch_h as i32,
        }
    }
}

fn intersects(a: &RECT, b: &RECT) -> bool {
    a.left < b.right && b.left < a.right && a.top < b.bottom && b.top < a.bottom
}

/// Captures `region` and finds text/icons. `avoid`: areas of the app's own windows (pet, props...).
pub fn scan(region: RECT, avoid: &[RECT]) -> Vec<Element> {
    let Some(px) = capture(region) else { return Vec::new() };
    detect(&px, (region.right - region.left) as usize, (region.bottom - region.top) as usize, region.left, region.top, avoid)
}

pub fn detect(px: &[u32], w: usize, h: usize, ox: i32, oy: i32, avoid: &[RECT]) -> Vec<Element> {
    const TILE: usize = 12;
    let (tw, th) = (w.div_ceil(TILE), h.div_ceil(TILE));
    // 1. Background color of each cell = most frequent color (quantized to 4 bits/channel).
    let mut tile_bg = vec![0u32; tw * th];
    let mut keys: Vec<u16> = Vec::with_capacity(TILE * TILE);
    for ty in 0..th {
        for tx in 0..tw {
            keys.clear();
            for y in ty * TILE..((ty + 1) * TILE).min(h) {
                for x in tx * TILE..((tx + 1) * TILE).min(w) {
                    let c = px[y * w + x];
                    keys.push((((c >> 20) & 0xF) << 8 | ((c >> 12) & 0xF) << 4 | ((c >> 4) & 0xF)) as u16);
                }
            }
            keys.sort_unstable();
            let (mut best, mut best_n, mut i) = (keys[0], 0, 0);
            while i < keys.len() {
                let mut j = i;
                while j < keys.len() && keys[j] == keys[i] {
                    j += 1;
                }
                if j - i > best_n {
                    best_n = j - i;
                    best = keys[i];
                }
                i = j;
            }
            // Average the real colors of the pixels in that bucket.
            let (mut r, mut g, mut b, mut n) = (0u32, 0u32, 0u32, 0u32);
            for y in ty * TILE..((ty + 1) * TILE).min(h) {
                for x in tx * TILE..((tx + 1) * TILE).min(w) {
                    let c = px[y * w + x];
                    let k = (((c >> 20) & 0xF) << 8 | ((c >> 12) & 0xF) << 4 | ((c >> 4) & 0xF)) as u16;
                    if k == best {
                        r += (c >> 16) & 0xFF;
                        g += (c >> 8) & 0xFF;
                        b += c & 0xFF;
                        n += 1;
                    }
                }
            }
            let n = n.max(1);
            tile_bg[ty * tw + tx] = 0xFF00_0000 | (r / n) << 16 | (g / n) << 8 | (b / n);
        }
    }
    let bg = |x: usize, y: usize| tile_bg[(y / TILE) * tw + x / TILE];
    let d: Vec<i32> = (0..w * h).map(|i| diff(px[i], bg(i % w, i / w))).collect();

    // 2. Foreground + dilation (2 horizontal, 1 vertical) to merge letters into words.
    let fg: Vec<bool> = d.iter().map(|&v| v > 60).collect();
    let mut dm = vec![false; w * h];
    for y in 0..h {
        for x in 0..w {
            if !fg[y * w + x] {
                continue;
            }
            for yy in y.saturating_sub(1)..(y + 2).min(h) {
                for xx in x.saturating_sub(2)..(x + 3).min(w) {
                    dm[yy * w + xx] = true;
                }
            }
        }
    }

    // 3. Connected components.
    let mut seen = vec![false; w * h];
    let mut out = Vec::new();
    for start in 0..w * h {
        if !dm[start] || seen[start] {
            continue;
        }
        let (mut x0, mut y0, mut x1, mut y1) = (w, h, 0, 0);
        let mut stack = vec![start];
        seen[start] = true;
        let mut raw = 0usize;
        while let Some(i) = stack.pop() {
            let (x, y) = (i % w, i / w);
            x0 = x0.min(x);
            y0 = y0.min(y);
            x1 = x1.max(x);
            y1 = y1.max(y);
            if fg[i] {
                raw += 1;
            }
            for yy in y.saturating_sub(1)..(y + 2).min(h) {
                for xx in x.saturating_sub(1)..(x + 2).min(w) {
                    let j = yy * w + xx;
                    if dm[j] && !seen[j] {
                        seen[j] = true;
                        stack.push(j);
                    }
                }
            }
        }
        let (bw, bh) = (x1 - x0 + 1, y1 - y0 + 1);
        if !(8..=180).contains(&bw) || !(7..=44).contains(&bh) {
            continue;
        }
        if x0 < 4 || y0 < 4 || x1 + 4 >= w || y1 + 4 >= h {
            continue; // touches the capture edge: may be cut off
        }
        let density = raw as f32 / (bw * bh) as f32;
        if !(0.06..=0.85).contains(&density) {
            continue;
        }
        // The surrounding border must be clean background.
        let (rx0, ry0, rx1, ry1) = (x0 - 2, y0 - 2, x1 + 2, y1 + 2);
        let (mut clean, mut total) = (0, 0);
        for y in ry0..=ry1 {
            for x in rx0..=rx1 {
                if x == rx0 || x == rx1 || y == ry0 || y == ry1 {
                    total += 1;
                    if d[y * w + x] < 30 {
                        clean += 1;
                    }
                }
            }
        }
        if clean * 100 < total * 85 {
            continue;
        }
        let screen_rect = RECT {
            left: ox + x0 as i32 - 3,
            top: oy + y0 as i32 - 3,
            right: ox + x1 as i32 + 4,
            bottom: oy + y1 as i32 + 4,
        };
        if avoid.iter().any(|a| intersects(a, &screen_rect)) {
            continue;
        }

        // Copy: 1px border, soft alpha from the difference to the background.
        let (sx0, sy0, sx1, sy1) = (x0 - 1, y0 - 1, x1 + 1, y1 + 1);
        let (sw, sh) = (sx1 - sx0 + 1, sy1 - sy0 + 1);
        let mut sprite = vec![0u32; sw * sh];
        for y in 0..sh {
            for x in 0..sw {
                let i = (sy0 + y) * w + sx0 + x;
                let a = ((d[i] - 30) as f32 / 90.0).clamp(0.0, 1.0);
                if a > 0.0 {
                    let c = px[i];
                    let m = |s: u32| ((((c >> s) & 0xFF) as f32) * a) as u32;
                    sprite[y * sw + x] = ((a * 255.0) as u32) << 24 | m(16) << 16 | m(8) << 8 | m(0);
                }
            }
        }
        // Patch: each row interpolates between the left and right background colors (handles gradients).
        let (px0, py0, px1, py1) = (x0 - 2, y0 - 2, x1 + 2, y1 + 2);
        let (pw, ph) = (px1 - px0 + 1, py1 - py0 + 1);
        let mut patch = vec![0u32; pw * ph];
        for y in 0..ph {
            let yy = py0 + y;
            let pick = |x: usize| {
                let i = yy * w + x;
                if d[i] < 30 { px[i] } else { bg(x, yy) }
            };
            let (l, r) = (pick(px0 - 1), pick(px1 + 1));
            for x in 0..pw {
                let t = x as f32 / (pw - 1).max(1) as f32;
                let mix = |s: u32| {
                    let a = ((l >> s) & 0xFF) as f32;
                    let b = ((r >> s) & 0xFF) as f32;
                    (a + (b - a) * t) as u32
                };
                patch[y * pw + x] = 0xFF00_0000 | mix(16) << 16 | mix(8) << 8 | mix(0);
            }
        }
        // Change-detection area (1px wider than the patch).
        let (cx0, cy0, cx1, cy1) = (x0 - 3, y0 - 3, x1 + 3, y1 + 3);
        let mut check = Vec::with_capacity((cx1 - cx0 + 1) * (cy1 - cy0 + 1));
        for y in cy0..=cy1 {
            for x in cx0..=cx1 {
                check.push(px[y * w + x]);
            }
        }
        out.push(Element {
            x0: ox + sx0 as i32,
            y0: oy + sy0 as i32,
            w: sw,
            h: sh,
            sprite,
            patch_x: ox + px0 as i32,
            patch_y: oy + py0 as i32,
            patch_w: pw,
            patch_h: ph,
            patch,
            check_rect: RECT {
                left: ox + cx0 as i32,
                top: oy + cy0 as i32,
                right: ox + cx1 as i32 + 1,
                bottom: oy + cy1 as i32 + 1,
            },
            check,
            boxy: false,
            corner: None,
            kind: Kind::Text,
        });
    }
    out.extend(detect_boxes(px, w, h, ox, oy, avoid));
    out
}

/// Buttons and input boxes: rectangles 40-260 px wide and 16-56 px tall whose four sides are
/// sharp edges against what is around them.
fn detect_boxes(px: &[u32], w: usize, h: usize, ox: i32, oy: i32, avoid: &[RECT]) -> Vec<Element> {
    let edge_h = |x: usize, y: usize| y > 0 && diff(px[y * w + x], px[(y - 1) * w + x]) > 45;
    let edge_v = |x: usize, y: usize| x > 0 && diff(px[y * w + x], px[y * w + x - 1]) > 45;
    // Horizontal edge runs per row.
    let mut runs: Vec<(usize, usize, usize)> = Vec::new();
    for y in 2..h.saturating_sub(2) {
        let mut start = None;
        for x in 0..=w {
            let on = x < w && edge_h(x, y);
            match (on, start) {
                (true, None) => start = Some(x),
                (false, Some(s)) => {
                    if x - s >= 40 && x - s <= 260 {
                        runs.push((y, s, x));
                    }
                    start = None;
                }
                _ => {}
            }
        }
    }
    let mut out: Vec<Element> = Vec::new();
    let mut taken: Vec<RECT> = Vec::new();
    for &(y0, a0, b0) in &runs {
        // The bottom edge: same span 16-56 px lower.
        let Some(&(y1, _, _)) = runs.iter().find(|&&(y1, a1, b1)| y1 >= y0 + 16 && y1 <= y0 + 56 && a1.abs_diff(a0) <= 3 && b1.abs_diff(b0) <= 3) else { continue };
        let (x0, x1) = (a0, b0 - 1);
        let sides = (y0..y1).filter(|&y| edge_v(x0, y) || edge_v(x0 + 1, y)).count() + (y0..y1).filter(|&y| edge_v(x1, y) || edge_v(x1 + 1, y)).count();
        if sides * 10 < (y1 - y0) * 2 * 6 || x0 < 3 || y0 < 3 || x1 + 3 >= w || y1 + 3 >= h {
            continue;
        }
        let rect = RECT { left: ox + x0 as i32 - 2, top: oy + y0 as i32 - 2, right: ox + x1 as i32 + 3, bottom: oy + y1 as i32 + 3 };
        if avoid.iter().chain(taken.iter()).any(|a| intersects(a, &rect)) {
            continue;
        }
        // Copy: the whole box, opaque. Patch: the colour just outside it.
        let (sx0, sy0, sw, sh) = (x0 - 1, y0 - 1, x1 - x0 + 3, y1 - y0 + 2);
        let sprite: Vec<u32> = (0..sw * sh).map(|i| px[(sy0 + i / sw) * w + sx0 + i % sw] | 0xFF00_0000).collect();
        let (px0, py0, pw, ph) = (x0 - 2, y0 - 2, sw + 2, sh + 2);
        let outside = px[(y0 - 3) * w + x0.saturating_sub(3)] | 0xFF00_0000;
        let patch = vec![outside; pw * ph];
        let (cx0, cy0, cx1, cy1) = (x0 - 3, y0 - 3, x1 + 3, y1 + 2);
        let mut check = Vec::with_capacity((cx1 - cx0 + 1) * (cy1 - cy0 + 1));
        for y in cy0..=cy1 {
            for x in cx0..=cx1 {
                check.push(px[y * w + x]);
            }
        }
        taken.push(rect);
        out.push(Element {
            x0: ox + sx0 as i32,
            y0: oy + sy0 as i32,
            w: sw,
            h: sh,
            sprite,
            patch_x: ox + px0 as i32,
            patch_y: oy + py0 as i32,
            patch_w: pw,
            patch_h: ph,
            patch,
            check_rect: RECT { left: ox + cx0 as i32, top: oy + cy0 as i32, right: ox + cx1 as i32 + 1, bottom: oy + cy1 as i32 + 1 },
            check,
            boxy: true,
            corner: None,
            kind: Kind::Button,
        });
        if out.len() >= 6 {
            break;
        }
    }
    out
}

/// The top corner of a window (`right` side) as an element the pet can bite a chunk out of.
pub fn window_corner(win: RECT, right: bool) -> Option<Element> {
    let (cw, ch) = (56i32, 44i32);
    let x0 = if right { win.right - cw } else { win.left };
    let r = RECT { left: x0, top: win.top, right: x0 + cw, bottom: win.top + ch };
    let px = capture(r)?;
    let sprite: Vec<u32> = px.iter().map(|c| c | 0xFF00_0000).collect();
    Some(Element {
        x0,
        y0: win.top,
        w: cw as usize,
        h: ch as usize,
        sprite: sprite.clone(),
        patch_x: x0,
        patch_y: win.top,
        patch_w: cw as usize,
        patch_h: ch as usize,
        patch: sprite,
        check_rect: r,
        check: px,
        boxy: true,
        corner: Some(right),
        kind: Kind::Corner,
    })
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum GrabState {
    /// Copy sits exactly at the original spot (looks like the real thing).
    Home,
    /// Held by the pet.
    Held,
    Flying,
    Resting,
    Returning,
}

pub struct Grab {
    pub id: u32,
    pub el: Element,
    /// Bottom center of the copy.
    pub x: f32,
    pub y: f32,
    vx: f32,
    vy: f32,
    pub state: GrabState,
    t: f32,
    ground: Option<Surface>,
    from: (f32, f32),
    pub dead: bool,
    /// Drawn rotated by this many degrees (knocked crooked).
    pub angle: f32,
    /// Seconds of claw marks left; while > 0 the original stays visible under the marks.
    pub scratched: f32,
    /// Spin speed in degrees per second (signed); slows down to a crooked stop.
    spin: f32,
    /// Seconds left of a bitten or scrambled look (the copy is changed in place).
    pub altered: f32,
    /// Bumped whenever the copy's pixels change, so the window is redrawn.
    pub rev: u32,
    /// Seconds of shaking left; the copy jiggles at home, then the original shows again.
    wiggle: f32,
    /// User drag in progress: offset from the cursor, and whether it moved.
    drag: Option<(f32, f32, bool)>,
    /// Thrown by the user's command: it lies where it lands until dragged home or the app
    /// underneath changes, instead of flying back after a while.
    keep: bool,
}

impl Grab {
    fn home(&self) -> (f32, f32) {
        (self.el.x0 as f32 + self.el.w as f32 / 2.0, (self.el.y0 + self.el.h as i32) as f32)
    }
    /// Top-left of a w x h image centered on the copy.
    pub fn sprite_pos(&self, w: usize, h: usize) -> (i32, i32) {
        let (cx, cy) = (self.x, self.y - self.el.h as f32 / 2.0);
        ((cx - w as f32 / 2.0).round() as i32, (cy - h as f32 / 2.0).round() as i32)
    }

    /// The user can drag the copy back only while it lies somewhere else.
    pub fn draggable(&self) -> bool {
        self.state == GrabState::Resting && self.scratched <= 0.0 && self.wiggle <= 0.0
    }

    /// Angle to draw at; snapped to 15 degree steps while spinning so the sprite is not
    /// re-rotated every frame.
    pub fn shown_angle(&self) -> f32 {
        if self.spin != 0.0 { (self.angle / 15.0).round() * 15.0 } else { self.angle }
    }
}

/// Rotates a premultiplied ARGB image (nearest neighbour) into a larger transparent one.
pub fn rotate_px(src: &[u32], w: usize, h: usize, deg: f32) -> (usize, usize, Vec<u32>) {
    let (s, c) = deg.to_radians().sin_cos();
    let ow = (w as f32 * c.abs() + h as f32 * s.abs()).ceil() as usize + 2;
    let oh = (w as f32 * s.abs() + h as f32 * c.abs()).ceil() as usize + 2;
    let (cx, cy, ocx, ocy) = (w as f32 / 2.0, h as f32 / 2.0, ow as f32 / 2.0, oh as f32 / 2.0);
    let mut out = vec![0u32; ow * oh];
    for y in 0..oh {
        for x in 0..ow {
            let (dx, dy) = (x as f32 + 0.5 - ocx, y as f32 + 0.5 - ocy);
            let sx = (c * dx + s * dy + cx).floor();
            let sy = (-s * dx + c * dy + cy).floor();
            if sx >= 0.0 && sy >= 0.0 && (sx as usize) < w && (sy as usize) < h {
                out[y * ow + x] = src[sy as usize * w + sx as usize];
            }
        }
    }
    (ow, oh, out)
}

/// Claw marks (three diagonal scratches) drawn over a w x h element.
pub fn claw_marks(w: usize, h: usize) -> Vec<u32> {
    let mut out = vec![0u32; w * h];
    let mut dot = |x: i32, y: i32, c: u32| {
        if x >= 0 && y >= 0 && (x as usize) < w && (y as usize) < h {
            out[y as usize * w + x as usize] = c;
        }
    };
    for k in 0..3 {
        let (x0, x1) = (w as f32 * (0.3 + 0.2 * k as f32), w as f32 * (0.12 + 0.2 * k as f32));
        for y in 1..h.saturating_sub(1) {
            let t = y as f32 / h as f32;
            let x = (x0 + (x1 - x0) * t) as i32;
            dot(x, y as i32, 0xC024_1818);
            dot(x + 1, y as i32, 0xC024_1818);
            dot(x + 2, y as i32, 0x9090_9090);
        }
    }
    out
}

/// Overlays that let the pet play with real app UI without touching the app:
/// a background-colored patch hides the original spot and a cut-out copy is moved around.
/// Both are click-through and are removed as soon as the content underneath changes.
pub struct Mischief {
    pub grabs: Vec<Grab>,
    next: u32,
    check_t: f32,
}

impl Mischief {
    pub fn new() -> Self {
        Mischief { grabs: Vec::new(), next: 1, check_t: 0.0 }
    }

    pub fn add(&mut self, el: Element) -> u32 {
        let id = self.next;
        self.next += 1;
        let mut g = Grab {
            id,
            el,
            x: 0.0,
            y: 0.0,
            vx: 0.0,
            vy: 0.0,
            state: GrabState::Home,
            t: 0.0,
            ground: None,
            from: (0.0, 0.0),
            dead: false,
            angle: 0.0,
            scratched: 0.0,
            altered: 0.0,
            rev: 0,
            spin: 0.0,
            wiggle: 0.0,
            drag: None,
            keep: false,
        };
        (g.x, g.y) = g.home();
        self.grabs.push(g);
        id
    }

    fn get(&mut self, id: u32) -> Option<&mut Grab> {
        self.grabs.iter_mut().find(|g| g.id == id && !g.dead)
    }

    pub fn state(&self, id: u32) -> Option<GrabState> {
        self.grabs.iter().find(|g| g.id == id && !g.dead).map(|g| g.state)
    }

    /// (state, center x, bottom y, half width)
    pub fn info(&self, id: u32) -> Option<(GrabState, f32, f32, f32)> {
        self.grabs
            .iter()
            .find(|g| g.id == id && !g.dead)
            .map(|g| (g.state, g.x, g.y, g.el.w as f32 / 2.0))
    }

    pub fn element(&self, id: u32) -> Option<&Element> {
        self.grabs.iter().find(|g| g.id == id && !g.dead).map(|g| &g.el)
    }

    pub fn velocity(&self, id: u32) -> (f32, f32) {
        self.grabs.iter().find(|g| g.id == id && !g.dead).map_or((0.0, 0.0), |g| (g.vx, g.vy))
    }

    pub fn pick(&mut self, id: u32) {
        if let Some(g) = self.get(id) {
            g.state = GrabState::Held;
        }
    }

    pub fn hold_at(&mut self, id: u32, x: f32, y: f32) {
        if let Some(g) = self.get(id) {
            g.x = x;
            g.y = y;
        }
    }

    /// Drops / throws. A copy that was never touched and is dropped without velocity is discarded.
    pub fn release(&mut self, id: u32, vx: f32, vy: f32) {
        if let Some(g) = self.get(id) {
            if g.state == GrabState::Home && vx == 0.0 && vy == 0.0 {
                g.dead = true;
                return;
            }
            g.state = GrabState::Flying;
            g.vx = vx;
            g.vy = vy;
            g.ground = None;
        }
    }

    /// Makes the copy stay where it ends up (see `Grab::keep`).
    pub fn keep(&mut self, id: u32) {
        if let Some(g) = self.get(id) {
            g.keep = true;
        }
    }

    /// Leaves the copy where it is (pushed along its line); it does not fall.
    pub fn rest(&mut self, id: u32) {
        if let Some(g) = self.get(id) {
            g.state = GrabState::Resting;
            g.ground = None;
            g.vx = 0.0;
            g.t = REST_TIME;
        }
    }

    /// Knocks the element crooked in place.
    pub fn tilt(&mut self, id: u32, deg: f32) {
        if let Some(g) = self.get(id) {
            g.angle = deg;
            g.state = GrabState::Resting;
            g.ground = None;
            g.t = REST_TIME;
        }
    }

    /// Sets the element spinning in place (`speed` degrees per second, sign = direction).
    pub fn spin(&mut self, id: u32, speed: f32) {
        if let Some(g) = self.get(id) {
            g.spin = speed;
            g.state = GrabState::Resting;
            g.ground = None;
            g.t = REST_TIME;
        }
    }

    /// Shakes the element in place for a moment.
    pub fn wiggle(&mut self, id: u32, secs: f32) {
        if let Some(g) = self.get(id) {
            g.wiggle = secs;
            g.state = GrabState::Resting;
            g.ground = None;
            g.t = REST_TIME;
        }
    }

    /// Leaves claw marks over the element (the original stays visible).
    /// A button or box (not text), which can't be scrambled.
    pub fn boxy(&self, id: u32) -> bool {
        self.grabs.iter().any(|g| g.id == id && g.el.boxy)
    }

    /// Bites a chunk out of the copy at the end nearer `from_x` (or the outer corner of a window
    /// corner): those pixels go see-through, showing the patch, with a ragged tooth edge.
    pub fn bite(&mut self, id: u32, from_x: f32) {
        let Some(g) = self.get(id) else { return };
        let (w, h) = (g.el.w as i32, g.el.h as i32);
        let (cx, cy, r) = match g.el.corner {
            Some(right) => (if right { w } else { 0 }, 0, (h as f32 * 0.75) as i32),
            None => {
                let left = from_x < g.el.x0 as f32 + w as f32 / 2.0;
                (if left { 0 } else { w }, h / 2, (h as f32 * 0.7).max(8.0) as i32)
            }
        };
        for y in 0..h {
            for x in 0..w {
                let (dx, dy) = ((x - cx) as f32, (y - cy) as f32);
                let ang = dy.atan2(dx);
                let rr = r as f32 * (1.0 + 0.16 * (ang * 9.0).sin());
                let d = (dx * dx + dy * dy).sqrt();
                let i = (y * w + x) as usize;
                if d < rr {
                    g.el.sprite[i] = if g.el.corner.is_some() { 0xFF3A_3440 } else { 0 };
                } else if d < rr + 1.5 && g.el.sprite[i] >> 24 != 0 {
                    // Bite edge: a darker rim.
                    let c = g.el.sprite[i];
                    let k = |s: u32| (((c >> s) & 0xFF) * 3 / 5) << s;
                    g.el.sprite[i] = 0xFF00_0000 | k(16) | k(8) | k(0);
                }
            }
        }
        g.altered = SCRATCH_TIME;
        g.rev += 1;
    }

    /// Jumbles a line of text: its words (or, for one word, its letters in thirds) swap places.
    pub fn scramble(&mut self, id: u32) {
        let Some(g) = self.get(id) else { return };
        let (w, h) = (g.el.w, g.el.h);
        let empty = |x: usize, s: &[u32]| (0..h).all(|y| s[y * w + x] >> 24 < 40);
        // Word chunks split by 2+ empty columns.
        let mut chunks: Vec<(usize, usize)> = Vec::new();
        let mut start = None;
        let mut gap = 0;
        for x in 0..=w {
            let blank = x == w || empty(x, &g.el.sprite);
            match (blank, start) {
                (false, None) => {
                    start = Some(x);
                    gap = 0;
                }
                (false, Some(_)) => gap = 0,
                (true, Some(s)) => {
                    gap += 1;
                    if gap >= 3 || x == w {
                        chunks.push((s, x + 1 - gap));
                        start = None;
                    }
                }
                _ => {}
            }
        }
        if chunks.len() < 2 {
            let third = w / 3;
            chunks = vec![(0, third), (third, 2 * third), (2 * third, w)];
        }
        // Rotate the order (always different from the original), then reverse every other pair.
        let mut order: Vec<usize> = (0..chunks.len()).collect();
        order.rotate_left(1 + (id as usize) % (chunks.len() - 1).max(1));
        let old = g.el.sprite.clone();
        let mut out = vec![0u32; w * h];
        let mut x = chunks[0].0;
        for &k in &order {
            let (a, b) = chunks[k];
            for col in a..b {
                if x >= w {
                    break;
                }
                for y in 0..h {
                    out[y * w + x] = old[y * w + col];
                }
                x += 1;
            }
            x += 4;
        }
        g.el.sprite = out;
        g.altered = SCRATCH_TIME;
        g.rev += 1;
    }

    pub fn scratch(&mut self, id: u32) {
        if let Some(g) = self.get(id) {
            g.scratched = SCRATCH_TIME;
        }
    }

    /// The user grabbed a moved copy.
    pub fn drag_start(&mut self, id: u32, c: (f32, f32)) {
        if let Some(g) = self.get(id) {
            if g.draggable() {
                g.drag = Some((g.x - c.0, g.y - c.1, false));
            }
        }
    }

    pub fn drag_to(&mut self, id: u32, c: (f32, f32)) {
        if let Some(g) = self.get(id) {
            if let Some((ox, oy, _)) = g.drag {
                g.x = c.0 + ox;
                g.y = c.1 + oy;
                g.drag = Some((ox, oy, true));
            }
        }
    }

    /// Dropped near its home (or just clicked): it goes back into place; otherwise it stays where dropped.
    pub fn drag_end(&mut self, id: u32) {
        if let Some(g) = self.get(id) {
            let Some((_, _, moved)) = g.drag.take() else { return };
            let (hx, hy) = g.home();
            let near = (g.x - hx).hypot(g.y - hy) < SNAP;
            if near || !moved {
                g.angle = 0.0;
                g.state = GrabState::Returning;
                g.from = (g.x, g.y);
                g.t = 0.0;
            } else {
                g.angle = 0.0;
                g.t = REST_TIME;
            }
        }
    }

    pub fn discard(&mut self, id: u32) {
        if let Some(g) = self.get(id) {
            g.dead = true;
        }
    }

    /// Screen areas currently covered (to avoid rescanning them).
    pub fn rects(&self) -> Vec<RECT> {
        self.grabs.iter().filter(|g| !g.dead).map(|g| g.el.rect()).collect()
    }

    pub fn active(&self) -> bool {
        self.grabs.iter().any(|g| !g.dead)
    }

    pub fn interval(&self) -> f32 {
        let moving = |g: &Grab| {
            matches!(g.state, GrabState::Flying | GrabState::Returning | GrabState::Held) || g.drag.is_some() || g.spin != 0.0 || g.wiggle > 0.0
        };
        if self.grabs.iter().any(|g| !g.dead && moving(g)) {
            1.0 / 60.0
        } else if self.active() {
            0.25
        } else {
            1.0
        }
    }

    /// `own`: the app's own windows, whose pixels are left out when checking that the app
    /// underneath is unchanged (the pet walking past must not undo anything).
    pub fn update(&mut self, dt: f32, world: &World, own: &[RECT]) {
        for g in &mut self.grabs {
            if g.dead {
                continue;
            }
            let half = g.el.w as f32 / 2.0;
            match g.state {
                GrabState::Home | GrabState::Held => {}
                GrabState::Flying => {
                    g.vy = (g.vy + GRAVITY * dt).min(2600.0);
                    let prev = g.y;
                    g.x += g.vx * dt;
                    g.y += g.vy * dt;
                    let v = world.virt;
                    if g.x - half < v.left as f32 {
                        g.x = v.left as f32 + half;
                        g.vx = g.vx.abs() * 0.5;
                    } else if g.x + half > v.right as f32 {
                        g.x = v.right as f32 - half;
                        g.vx = -g.vx.abs() * 0.5;
                    }
                    if g.vy >= 0.0 {
                        if let Some(s) = world.find_landing(g.x, prev, g.y) {
                            g.y = s.y as f32;
                            if g.vy > 300.0 {
                                g.vy = -g.vy * 0.35;
                                g.vx *= 0.7;
                            } else {
                                g.vy = 0.0;
                                g.ground = Some(s);
                                g.state = GrabState::Resting;
                                g.t = REST_TIME;
                            }
                        }
                    }
                    if g.y > v.bottom as f32 + 300.0 {
                        g.state = GrabState::Returning;
                        g.from = (g.x, v.bottom as f32);
                        g.t = 0.0;
                    }
                }
                GrabState::Resting if g.drag.is_some() => {}
                GrabState::Resting => {
                    if g.spin != 0.0 {
                        g.angle += g.spin * dt;
                        let left = (g.spin.abs() - 600.0 * dt).max(0.0);
                        g.spin = left * g.spin.signum();
                        if left == 0.0 {
                            g.spin = 0.0;
                            g.angle = (g.angle + 180.0).rem_euclid(360.0) - 180.0;
                        }
                    }
                    if g.wiggle > 0.0 {
                        g.wiggle -= dt;
                        let (hx, _) = g.home();
                        g.x = hx + (g.wiggle * 45.0).sin() * 4.0 * g.wiggle.min(1.0);
                        if g.wiggle <= 0.0 {
                            g.dead = true;
                        }
                        continue;
                    }
                    g.vx *= (1.0 - 4.0 * dt).max(0.0);
                    g.x += g.vx * dt;
                    if let Some(s) = g.ground {
                        if g.x < s.left as f32 || g.x > s.right as f32 {
                            g.state = GrabState::Flying;
                            g.ground = None;
                        }
                    }
                    if !g.keep {
                        g.t -= dt;
                    }
                    if g.t <= 0.0 {
                        g.state = GrabState::Returning;
                        g.from = (g.x, g.y);
                        g.t = 0.0;
                    }
                }
                GrabState::Returning => {
                    g.t += dt;
                    let k = (g.t / RETURN_TIME).min(1.0);
                    let e = k * k * (3.0 - 2.0 * k);
                    let (hx, hy) = g.home();
                    g.x = g.from.0 + (hx - g.from.0) * e;
                    g.y = g.from.1 + (hy - g.from.1) * e - (k * std::f32::consts::PI).sin() * 80.0;
                    if k >= 1.0 {
                        g.dead = true;
                    }
                }
            }
        }
        for g in &mut self.grabs {
            if g.scratched > 0.0 {
                g.scratched -= dt;
                if g.scratched <= 0.0 {
                    g.dead = true;
                }
            }
            if g.altered > 0.0 {
                g.altered -= dt;
                if g.altered <= 0.0 {
                    g.dead = true;
                }
            }
        }
        // Periodically compare the original area with the real screen; remove overlays as soon as it changes.
        self.check_t -= dt;
        if self.check_t <= 0.0 {
            self.check_t = 0.5;
            for g in &mut self.grabs {
                if g.dead {
                    continue;
                }
                let r = g.el.check_rect;
                if let Some(now) = capture(r) {
                    let w = (r.right - r.left).max(1);
                    let hidden = |i: usize| {
                        let (x, y) = (r.left + i as i32 % w, r.top + i as i32 / w);
                        own.iter().any(|o| x >= o.left && x < o.right && y >= o.top && y < o.bottom)
                    };
                    let (mut total, mut n) = (0i64, 0i64);
                    for (i, (&a, &b)) in now.iter().zip(&g.el.check).enumerate() {
                        if !hidden(i) {
                            total += diff(a, b) as i64;
                            n += 1;
                        }
                    }
                    if n > 0 && total / n > 6 {
                        g.dead = true;
                    }
                } else {
                    g.dead = true;
                }
            }
        }
        self.grabs.retain(|g| !g.dead);
    }

    /// Removes all overlays (on exit or when the feature is turned off).
    pub fn clear(&mut self) {
        self.grabs.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_words_and_icons_on_flat_background() {
        let (w, h) = (300usize, 60usize);
        let mut px = vec![0xFF1E_1E1Eu32; w * h];
        // "text": adjacent vertical strokes forming 2 words
        for (start, len) in [(40usize, 30usize), (90, 24)] {
            for x in (start..start + len).step_by(3) {
                for y in 25..35 {
                    px[y * w + x] = 0xFFDD_DDDD;
                }
            }
        }
        // solid 12x12 "icon" with a hole
        for y in 20..32 {
            for x in 200..212 {
                if !(204..208).contains(&x) {
                    px[y * w + x] = 0xFF3C_A0FF;
                }
            }
        }
        let els = detect(&px, w, h, 1000, 500, &[]);
        assert_eq!(els.len(), 3, "{:?}", els.iter().map(|e| (e.x0, e.w)).collect::<Vec<_>>());
        for e in &els {
            assert!(e.patch.iter().all(|&c| diff(c, 0xFF1E_1E1E) < 10), "miếng vá phải cùng màu nền");
            assert!(e.x0 >= 1000 && e.y0 >= 500);
        }
    }
}

#[cfg(test)]
mod live {
    use super::*;

    /// Captures the bottom strip of the primary screen and marks detected elements:
    /// `MPETS_PREVIEW=dir cargo test live_scan -- --ignored`
    #[test]
    #[ignore]
    fn live_scan() {
        let dir = std::env::var("MPETS_PREVIEW").expect("MPETS_PREVIEW");
        unsafe {
            windows_sys::Win32::UI::HiDpi::SetProcessDpiAwarenessContext(
                windows_sys::Win32::UI::HiDpi::DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
            );
        }
        let (w, h) = unsafe {
            use windows_sys::Win32::UI::WindowsAndMessaging::*;
            (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN))
        };
        let r = RECT { left: 0, top: h - 140, right: w, bottom: h };
        let px = capture(r).unwrap();
        let (cw, ch) = (w as usize, 140usize);
        let els = detect(&px, cw, ch, 0, r.top, &[]);
        let mut img = image::RgbaImage::new(cw as u32, ch as u32);
        for (i, c) in px.iter().enumerate() {
            img.put_pixel((i % cw) as u32, (i / cw) as u32, image::Rgba([(c >> 16) as u8, (c >> 8) as u8, *c as u8, 255]));
        }
        for e in &els {
            let (x0, y0) = (e.x0 as u32, (e.y0 - r.top) as u32);
            for x in x0..x0 + e.w as u32 {
                img.put_pixel(x, y0, image::Rgba([255, 0, 255, 255]));
                img.put_pixel(x, y0 + e.h as u32 - 1, image::Rgba([255, 0, 255, 255]));
            }
            for y in y0..y0 + e.h as u32 {
                img.put_pixel(x0, y, image::Rgba([255, 0, 255, 255]));
                img.put_pixel(x0 + e.w as u32 - 1, y, image::Rgba([255, 0, 255, 255]));
            }
        }
        img.save(format!("{dir}/live_scan.png")).unwrap();
        println!("found {} elements", els.len());
    }
}

#[cfg(test)]
mod bite_tests {
    use super::*;

    fn element(w: usize, h: usize, sprite: Vec<u32>) -> Element {
        Element {
            x0: 100,
            y0: 100,
            w,
            h,
            sprite,
            patch_x: 98,
            patch_y: 98,
            patch_w: w + 4,
            patch_h: h + 4,
            patch: vec![0xFFFF_FFFF; (w + 4) * (h + 4)],
            check_rect: RECT { left: 0, top: 0, right: 0, bottom: 0 },
            check: Vec::new(),
            boxy: false,
            corner: None,
            kind: Kind::Text,
        }
    }

    #[test]
    fn a_bite_eats_the_end_nearest_the_pet_and_scrambling_moves_words() {
        // Two "words" of solid ink with a gap between them.
        let (w, h) = (60, 14);
        let ink = |x: usize| (x < 25) || (x >= 32);
        let sprite: Vec<u32> = (0..w * h).map(|i| if ink(i % w) { 0xFF00_0000 | (i % w) as u32 } else { 0 }).collect();
        let mut m = Mischief::new();
        let a = m.add(element(w, h, sprite.clone()));
        m.bite(a, 0.0);
        let g = m.grabs.iter().find(|g| g.id == a).unwrap();
        assert_eq!(g.el.sprite[(h / 2) * w], 0, "the left end is bitten away");
        assert_ne!(g.el.sprite[(h / 2) * w + w - 1], 0, "the far end is intact");
        assert!(g.altered > 0.0);
        let b = m.add(element(w, h, sprite.clone()));
        m.scramble(b);
        let g = m.grabs.iter().find(|g| g.id == b).unwrap();
        assert_ne!(g.el.sprite, sprite, "the words swapped places");
        let inked = |s: &[u32]| s.iter().filter(|p| **p != 0).count();
        assert_eq!(inked(&g.el.sprite), inked(&sprite), "nothing lost, only moved");
    }
}
