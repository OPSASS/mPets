use crate::bubble::{blend, disc, pill, triangle};
use crate::win::{EvKind, PetWindow, WinKind};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PadKey {
    Up,
    Down,
    Left,
    Right,
    Jump,
    Sit,
    Roll,
    Menu,
    /// Keyboard only: somersault, crawl, cover the screen, flowers, throw a poop, list the keys.
    Flip,
    Crawl,
    Cover,
    Flowers,
    Throw,
    Help,
    /// Keyboard only: pick up or drop a bit of the screen, throw it, kick, punch.
    Grab,
    Toss,
    Kick,
    Punch,
    /// Keyboard only: giant hand gestures 1..5 (hi, fist, point, shush, foot).
    Gesture(u8),
    /// Keyboard only: Enter opens the quick chat, Esc the pet menu.
    Chat,
    OpenMenu,
}

/// Keyboard shortcuts while the pad has the keyboard (shown by the help key).
pub const KEYS_HELP: &str = "Phím tắt: mũi tên đi, Space nhảy (bấm lần nữa trên không để nhào lộn), X nhào lộn, S ngồi rồi nằm, B bò, R lăn, C che màn hình, F tặng hoa, P ném phân, G nhặt hoặc thả chữ, nút, T ném đồ, K đá, J đấm, 1 chào, 2 nắm đấm, 3 chỉ tay, 4 suỵt, 5 giơ chân (bấm lại để thu tay), Enter chat nhanh, Esc mở menu, H xem phím.";

/// The pad button or shortcut for a virtual key code.
pub fn key_of(vk: u32) -> Option<PadKey> {
    Some(match vk {
        0x25 => PadKey::Left,
        0x26 => PadKey::Up,
        0x27 => PadKey::Right,
        0x28 => PadKey::Down,
        0x20 => PadKey::Jump,
        0x53 => PadKey::Sit,
        0x52 => PadKey::Roll,
        0x0D => PadKey::Chat,
        0x58 => PadKey::Flip,
        0x42 => PadKey::Crawl,
        0x43 => PadKey::Cover,
        0x46 => PadKey::Flowers,
        0x50 => PadKey::Throw,
        0x48 => PadKey::Help,
        0x47 => PadKey::Grab,
        0x54 => PadKey::Toss,
        0x4B => PadKey::Kick,
        0x4A => PadKey::Punch,
        0x31..=0x35 => PadKey::Gesture((vk - 0x31) as u8),
        _ => return None,
    })
}

impl PadKey {
    /// Direction of the arrows, None for the other buttons.
    pub fn dir(self) -> Option<(f32, f32)> {
        match self {
            PadKey::Up => Some((0.0, -1.0)),
            PadKey::Down => Some((0.0, 1.0)),
            PadKey::Left => Some((-1.0, 0.0)),
            PadKey::Right => Some((1.0, 0.0)),
            _ => None,
        }
    }
}

/// What the app should do after a mouse or key event on the gamepad.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum PadOut {
    Nothing,
    Press(PadKey),
    Release(PadKey),
    Drag(f32, f32),
    Drop(f32, f32),
}

const W: f32 = 150.0;
const H: f32 = 86.0;
const GRAVITY: f32 = 2200.0;
const DPAD: (f32, f32) = (40.0, 40.0);
const JUMP: (f32, f32) = (116.0, 32.0);
const SIT: (f32, f32) = (98.0, 50.0);
const ROLL: (f32, f32) = (131.0, 50.0);
const MENU: (f32, f32) = (75.0, 26.0);
const LED: (f32, f32) = (75.0, 44.0);

/// A gamepad that drops onto the screen: its buttons steer a pet, and once clicked it takes
/// the keyboard so the arrow keys steer too. Dragged like the other props.
pub struct Pad {
    win: PetWindow,
    k: f32,
    pressed: Option<PadKey>,
    focused: bool,
    x: f32,
    y: f32,
    vy: f32,
    falling: bool,
    /// Grab offset and press point while the mouse is down on the body.
    grab: Option<(f32, f32, f32, f32)>,
    dragging: bool,
    shown: (i32, i32),
}

impl Pad {
    pub fn new(k: f32) -> Pad {
        let mut win = PetWindow::create(WinKind::Menu);
        win.resize((W * k).ceil() as i32, (H * k).ceil() as i32);
        let mut p = Pad { win, k, pressed: None, focused: false, x: 0.0, y: -10000.0, vy: 0.0, falling: false, grab: None, dragging: false, shown: (i32::MIN, 0) };
        p.render();
        p
    }

    pub fn hwnd(&self) -> usize {
        self.win.hwnd as usize
    }

    pub fn width(&self) -> f32 {
        self.win.w as f32
    }

    pub fn height(&self) -> f32 {
        self.win.h as f32
    }

    /// Lets the pad fall from `top` with its center at `cx`, tossed up at `vy` (negative is up).
    pub fn drop_at(&mut self, cx: f32, top: f32, vy: f32) {
        self.x = cx - self.win.w as f32 / 2.0;
        self.y = top;
        self.vy = vy;
        self.falling = true;
        self.show();
    }

    pub fn pressed(&self) -> Option<PadKey> {
        self.pressed
    }

    pub fn dragging(&self) -> bool {
        self.dragging
    }

    /// Falling or held: the app should tick fast.
    pub fn busy(&self) -> bool {
        self.falling || self.dragging
    }

    /// Gravity with a small bounce. `land(cx, bottom0, bottom1)` gives the surface the bottom edge
    /// crosses while moving down.
    pub fn step(&mut self, dt: f32, land: impl Fn(f32, f32, f32) -> Option<f32>, floor: f32) {
        if !self.falling || self.dragging {
            return;
        }
        let h = self.win.h as f32;
        self.vy += GRAVITY * dt;
        let ny = self.y + self.vy * dt;
        let cx = self.x + self.win.w as f32 / 2.0;
        let ground = if self.vy > 0.0 { land(cx, self.y + h, ny + h).or((ny + h >= floor).then_some(floor)) } else { None };
        match ground {
            Some(g) => {
                self.y = g - h;
                if self.vy > 500.0 {
                    self.vy = -self.vy * 0.3;
                } else {
                    self.vy = 0.0;
                    self.falling = false;
                }
            }
            None => self.y = ny,
        }
        self.show();
    }

    fn show(&mut self) {
        let p = (self.x as i32, self.y as i32);
        if p != self.shown {
            self.shown = p;
            self.win.present(p.0, p.1);
        }
    }

    fn redraw(&mut self) {
        self.render();
        let (x, y) = (self.x as i32, self.y as i32);
        self.shown = (x, y);
        self.win.present(x, y);
    }

    /// The button under a point in window pixels.
    fn hit(&self, x: f32, y: f32) -> Option<PadKey> {
        let k = self.k;
        let (x, y) = (x / k, y / k);
        let near = |c: (f32, f32), r: f32| (x - c.0).powi(2) + (y - c.1).powi(2) < r * r;
        if near(JUMP, 11.0) {
            return Some(PadKey::Jump);
        }
        if near(SIT, 11.0) {
            return Some(PadKey::Sit);
        }
        if near(ROLL, 9.0) {
            return Some(PadKey::Roll);
        }
        if (x - MENU.0).abs() < 12.0 && (y - MENU.1).abs() < 8.0 {
            return Some(PadKey::Menu);
        }
        let (dx, dy) = (x - DPAD.0, y - DPAD.1);
        if dx.abs().max(dy.abs()) > 22.0 || dx.abs().min(dy.abs()) > 10.0 || dx.abs().max(dy.abs()) < 3.0 {
            return None;
        }
        Some(if dx.abs() > dy.abs() {
            if dx < 0.0 { PadKey::Left } else { PadKey::Right }
        } else if dy < 0.0 {
            PadKey::Up
        } else {
            PadKey::Down
        })
    }

    fn set_pressed(&mut self, key: Option<PadKey>) {
        if key != self.pressed {
            self.pressed = key;
            self.redraw();
        }
    }

    fn set_focus(&mut self, on: bool) {
        if on != self.focused {
            self.focused = on;
            if on {
                self.win.activate();
            }
            self.redraw();
        }
    }

    /// Mouse and keyboard on the pad (`c` in screen pixels).
    pub fn event(&mut self, kind: EvKind, c: (f32, f32)) -> PadOut {
        let (lx, ly) = (c.0 - self.x, c.1 - self.y);
        match kind {
            EvKind::LDown => {
                self.set_focus(true);
                match self.hit(lx, ly) {
                    Some(key) => {
                        self.set_pressed(Some(key));
                        return PadOut::Press(key);
                    }
                    None => self.grab = Some((lx, ly, c.0, c.1)),
                }
            }
            EvKind::Move => {
                if let Some((ox, oy, sx, sy)) = self.grab {
                    if !self.dragging && (c.0 - sx).hypot(c.1 - sy) > 4.0 * self.k {
                        self.dragging = true;
                        self.falling = false;
                    }
                    if self.dragging {
                        self.x = c.0 - ox;
                        self.y = c.1 - oy;
                        self.show();
                        return PadOut::Drag(c.0, c.1);
                    }
                }
            }
            EvKind::LUp | EvKind::CaptureLost => {
                self.grab = None;
                if std::mem::take(&mut self.dragging) {
                    self.vy = 0.0;
                    return PadOut::Drop(c.0, c.1);
                }
                if let Some(key) = self.pressed {
                    self.set_pressed(None);
                    return PadOut::Release(key);
                }
            }
            EvKind::KeyDown(vk) => {
                let Some(key) = key_of(vk as u32) else { return PadOut::Nothing };
                // Held keys repeat: only the first press acts.
                if self.pressed != Some(key) {
                    self.set_pressed(Some(key));
                    return PadOut::Press(key);
                }
            }
            EvKind::KeyUp(_) => {
                if let Some(key) = self.pressed {
                    self.set_pressed(None);
                    return PadOut::Release(key);
                }
            }
            EvKind::Escape => {
                self.set_pressed(None);
                return PadOut::Press(PadKey::OpenMenu);
            }
            EvKind::Deactivate => {
                self.set_pressed(None);
                self.set_focus(false);
            }
            _ => {}
        }
        PadOut::Nothing
    }

    fn render(&mut self) {
        let (w, h, k) = (self.win.w as usize, self.win.h as usize, self.k);
        let (pressed, focused) = (self.pressed, self.focused);
        let buf = self.win.buffer();
        buf.fill(0);
        // Body: a bar with two round grips, as a signed distance in k units.
        let body = |x: f32, y: f32| {
            let (qx, qy) = ((x - 75.0).abs() - 48.0, (y - 34.0).abs() - 4.0);
            let bar = qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - 24.0;
            let grip = |gx: f32| (x - gx).hypot(y - 54.0) - 26.0;
            bar.min(grip(36.0)).min(grip(114.0))
        };
        let edge = if focused { 0xFFFF_B703 } else { 0xFF2B_2233 };
        for py in 0..h {
            for px in 0..w {
                let (x, y) = ((px as f32 + 0.5) / k, (py as f32 + 0.5) / k);
                let d = body(x, y) * k;
                let shadow = body(x - 1.0, y - 2.5) * k;
                let p = &mut buf[py * w + px];
                blend(p, 0xFF00_0000, (0.5 - shadow).clamp(0.0, 1.0) * 0.22);
                blend(p, edge, (0.5 - d).clamp(0.0, 1.0));
                let inner = d + 2.5 * k;
                let shade = if y > 50.0 { 0xFFE4_DCF0 } else { 0xFFF6_F2FB };
                blend(p, shade, (0.5 - inner).clamp(0.0, 1.0));
            }
        }
        let at = |c: (f32, f32)| (c.0 * k, c.1 * k);
        // D-pad.
        let (dx, dy) = at(DPAD);
        let (arm, half) = (21.0 * k, 9.0 * k);
        disc(buf, w, h, dx, dy + 1.5 * k, 22.0 * k, 0xFF00_0000, 0.12);
        // Plus shape with rounded ends.
        let r = (arm + 2.0) as usize;
        for py in (dy as usize).saturating_sub(r)..((dy as usize) + r).min(h) {
            for px in (dx as usize).saturating_sub(r)..((dx as usize) + r).min(w) {
                let (x, y) = ((px as f32 + 0.5 - dx).abs(), (py as f32 + 0.5 - dy).abs());
                let bar = |a: f32, b: f32| {
                    let (qx, qy) = (a - (arm - half), b);
                    qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - half
                };
                let d = bar(x, y).min(bar(y, x));
                blend(&mut buf[py * w + px], 0xFF2B_2233, (0.5 - d).clamp(0.0, 1.0));
            }
        }
        let lit = 0xFFFF_D25A;
        let a = 4.5 * k;
        for (key, ox, oy) in [(PadKey::Up, 0.0, -1.0), (PadKey::Down, 0.0, 1.0), (PadKey::Left, -1.0, 0.0), (PadKey::Right, 1.0, 0.0)] {
            let (cx, cy) = (dx + ox * 13.0 * k, dy + oy * 13.0 * k);
            if pressed == Some(key) {
                disc(buf, w, h, cx, cy, 7.5 * k, lit, 1.0);
            }
            let color = if pressed == Some(key) { 0xFF2B_2233 } else { 0xFFFF_FFFF };
            let (fx, fy) = (ox * a, oy * a);
            let (sx, sy) = (-oy * a, ox * a);
            triangle(buf, w, h, [(cx + fx, cy + fy), (cx - fx * 0.6 + sx, cy - fy * 0.6 + sy), (cx - fx * 0.6 - sx, cy - fy * 0.6 - sy)], color);
        }
        // Jump and sit buttons.
        for (c, key, color, up) in [(JUMP, PadKey::Jump, 0xFF3F_9E52, true), (SIT, PadKey::Sit, 0xFF5A_A9E6, false)] {
            let (cx, cy) = at(c);
            let down = pressed == Some(key);
            let o = if down { 1.5 * k } else { 0.0 };
            disc(buf, w, h, cx, cy + 2.0 * k, 10.5 * k, 0xFF00_0000, 0.25);
            disc(buf, w, h, cx, cy + o, 10.5 * k, 0xFF2B_2233, 1.0);
            disc(buf, w, h, cx, cy + o, 8.5 * k, if down { lit } else { color }, 1.0);
            let s = if up { -1.0 } else { 1.0 };
            let cy = cy + o;
            triangle(buf, w, h, [(cx, cy + s * 4.5 * k), (cx - 4.5 * k, cy - s * 3.0 * k), (cx + 4.5 * k, cy - s * 3.0 * k)], 0xFFFF_FFFF);
        }
        // Roll button: an orange disc with a ring.
        let (cx, cy) = at(ROLL);
        let down = pressed == Some(PadKey::Roll);
        let cy = cy + if down { 1.5 * k } else { 0.0 };
        disc(buf, w, h, cx, cy + 2.0 * k - if down { 1.5 * k } else { 0.0 }, 8.0 * k, 0xFF00_0000, 0.25);
        disc(buf, w, h, cx, cy, 8.0 * k, 0xFF2B_2233, 1.0);
        let fill = if down { lit } else { 0xFFF0_8A3C };
        disc(buf, w, h, cx, cy, 6.2 * k, fill, 1.0);
        disc(buf, w, h, cx, cy, 3.6 * k, 0xFFFF_FFFF, 1.0);
        disc(buf, w, h, cx, cy, 2.2 * k, fill, 1.0);
        // Menu button with three dots.
        let (mx, my) = at(MENU);
        let on = pressed == Some(PadKey::Menu);
        pill(buf, w, h, mx - 12.0 * k, my - 6.5 * k, 24.0 * k, 13.0 * k, 0xFF2B_2233, 1.0);
        pill(buf, w, h, mx - 10.0 * k, my - 4.5 * k, 20.0 * k, 9.0 * k, if on { lit } else { 0xFFFF_7EB6 }, 1.0);
        for i in [-1.0, 0.0, 1.0] {
            disc(buf, w, h, mx + i * 4.5 * k, my, 1.4 * k, 0xFFFF_FFFF, 1.0);
        }
        // Lit while the arrow keys steer.
        let (lx, ly) = at(LED);
        disc(buf, w, h, lx, ly, 3.2 * k, 0xFF2B_2233, 1.0);
        disc(buf, w, h, lx, ly, 2.0 * k, if focused { 0xFF5B_E37A } else { 0xFF9A_90A6 }, 1.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn buttons_are_where_they_are_drawn() {
        let mut p = Pad::new(1.0);
        assert_eq!(p.hit(DPAD.0, DPAD.1 - 14.0), Some(PadKey::Up));
        assert_eq!(p.hit(DPAD.0 - 14.0, DPAD.1), Some(PadKey::Left));
        assert_eq!(p.hit(DPAD.0 + 14.0, DPAD.1), Some(PadKey::Right));
        assert_eq!(p.hit(DPAD.0, DPAD.1 + 14.0), Some(PadKey::Down));
        assert_eq!(p.hit(JUMP.0, JUMP.1), Some(PadKey::Jump));
        assert_eq!(p.hit(SIT.0, SIT.1), Some(PadKey::Sit));
        assert_eq!(p.hit(ROLL.0, ROLL.1), Some(PadKey::Roll));
        assert_eq!(p.hit(MENU.0, MENU.1), Some(PadKey::Menu));
        assert_eq!(p.hit(75.0, 70.0), None);
        assert_eq!(p.event(EvKind::KeyDown(0x43), (0.0, 0.0)), PadOut::Press(PadKey::Cover));
        assert_eq!(p.event(EvKind::KeyUp(0x43), (0.0, 0.0)), PadOut::Release(PadKey::Cover));
        assert_eq!(key_of(0x58), Some(PadKey::Flip));
        assert_eq!(key_of(0x41), None);
        // Falls onto the floor and stays.
        p.drop_at(100.0, 0.0, 0.0);
        for _ in 0..200 {
            p.step(1.0 / 60.0, |_, _, _| None, 500.0);
        }
        assert!(!p.busy());
        assert_eq!((p.y + H) as i32, 500);
        // Dragged into the air it stays there.
        p.event(EvKind::LDown, (p.x + 75.0, p.y + 70.0));
        p.event(EvKind::Move, (100.0, 270.0));
        p.event(EvKind::LUp, (100.0, 270.0));
        let y = p.y;
        p.step(1.0, |_, _, _| None, 500.0);
        assert!(!p.busy() && p.y == y && y < 300.0, "{y}");
    }

    #[test]
    #[ignore]
    fn pad_preview() {
        let mut p = Pad::new(2.0);
        p.focused = true;
        p.pressed = Some(PadKey::Right);
        p.render();
        let (w, h) = (p.win.w as u32, p.win.h as u32);
        let buf = p.win.buffer().to_vec();
        let mut img = image::RgbaImage::from_pixel(w, h, image::Rgba([60, 70, 90, 255]));
        for (i, c) in buf.iter().enumerate() {
            let a = (c >> 24) as f32 / 255.0;
            let mix = |s: u32, b: f32| (((c >> s) & 0xFF) as f32 + b * (1.0 - a)) as u8;
            img.put_pixel(i as u32 % w, i as u32 / w, image::Rgba([mix(16, 60.0), mix(8, 70.0), mix(0, 90.0), 255]));
        }
        img.save(std::env::temp_dir().join("pad.png")).unwrap();
    }
}
