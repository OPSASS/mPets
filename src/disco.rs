use std::f32::consts::{PI, TAU};

use crate::win::RECT;

use crate::cells::{mix, noise, Cells};
use crate::music::Beat;
use crate::win::{self, PetWindow, WinKind};

/// Ball picture in cells: the string hangs from the top edge, the ball at the bottom.
const W: i32 = 30;
const H: i32 = 58;
const R: f32 = 11.5;
/// Seconds to come down from the top of the screen (and to go back up).
const DROP_TIME: f32 = 1.6;
/// Once down for party music, the ball stays at least this long, seconds, even if the music
/// calms down or stops.
const MIN_SHOW: f32 = 60.0;
const BALL_FPS: f32 = 15.0;
const BEAM_FPS: f32 = 10.0;
/// Party colors of the lights.
const COLORS: [u32; 8] = [0xFF3FD2, 0x3FE6FF, 0xFFE14A, 0x5CFF7A, 0xFF5A4A, 0x6A7BFF, 0xFF9A2E, 0xB45CFF];

/// A mirror ball that comes down from the top of the screen for party music, with colored
/// beams and light spots swept over the screen like in a club. Clicking the ball switches the
/// beams on or off.
pub struct Disco {
    ball: Option<PetWindow>,
    beams: Option<PetWindow>,
    /// 0 up out of sight .. 1 hanging down.
    drop: f32,
    t: f32,
    spin: f32,
    ball_t: f32,
    beam_t: f32,
    beats: u32,
    phase: f32,
    ps: i32,
    bp: i32,
    /// Middle of the ball on screen, and the area the beams cover.
    at: (i32, i32),
    area: RECT,
    /// Seconds since it came down.
    up: f32,
    pub restack: bool,
}

impl Disco {
    pub fn new() -> Disco {
        Disco {
            ball: None,
            beams: None,
            drop: 0.0,
            t: 0.0,
            spin: 0.0,
            ball_t: 0.0,
            beam_t: 0.0,
            beats: 0,
            phase: 0.0,
            ps: 3,
            bp: 5,
            at: (0, 0),
            area: RECT { left: 0, top: 0, right: 0, bottom: 0 },
            up: 0.0,
            restack: false,
        }
    }

    pub fn active(&self) -> bool {
        self.ball.is_some()
    }

    pub fn owns(&self, hwnd: usize) -> bool {
        self.ball.as_ref().is_some_and(|b| b.hwnd as usize == hwnd)
    }

    /// Takes everything down at once (a fullscreen app came up).
    pub fn clear(&mut self) {
        self.ball = None;
        self.beams = None;
        self.drop = 0.0;
        self.up = 0.0;
    }

    /// Goes back up as soon as the music says so, without waiting out `MIN_SHOW` (the user
    /// stopped listening for music).
    pub fn let_go(&mut self) {
        self.up = self.up.max(MIN_SHOW);
    }

    /// Keeps the beams under the pets and the ball just above them.
    pub fn raise(&self) {
        if let Some(b) = &self.beams {
            b.keep_on_top();
        }
        if let Some(b) = &self.ball {
            b.keep_on_top();
        }
    }

    /// Seconds until the next `tick` is needed.
    pub fn interval(&self) -> f32 {
        if self.ball.is_none() {
            f32::MAX
        } else if self.drop > 0.0 && self.drop < 1.0 {
            1.0 / 30.0
        } else {
            1.0 / BALL_FPS
        }
    }

    /// `show`: party music is on. `lights`: the beams are wanted. `area`: work area of the
    /// screen the pet is on.
    pub fn tick(&mut self, dt: f32, show: bool, lights: bool, beat: Option<Beat>, area: RECT) {
        if !show && self.ball.is_none() {
            return;
        }
        self.up += dt;
        let show = show || self.up < MIN_SHOW;
        self.t += dt;
        let target = if show { 1.0 } else { 0.0 };
        self.drop += (target - self.drop).clamp(-dt / DROP_TIME, dt / DROP_TIME);
        if !show && self.drop <= 0.0 {
            self.clear();
            return;
        }
        if let Some(b) = beat {
            if b.phase < self.phase - 0.3 {
                self.beats += 1;
            }
            self.phase = b.phase;
        }
        self.spin += dt * 0.9;
        let k = win::system_scale();
        self.ps = ((2.5 * k).round() as i32).max(2);
        self.bp = ((5.0 * k).round() as i32).max(3);
        self.area = area;
        let ease = 1.0 - (1.0 - self.drop).powi(3);
        let hpx = H * self.ps;
        let x = area.left + (area.right - area.left) * 4 / 5;
        let top = area.top - ((1.0 - ease) * (hpx + 4) as f32) as i32;
        self.at = (x, top + ((H as f32 - R - 2.0) * self.ps as f32) as i32);

        self.ball_t -= dt;
        if self.ball_t <= 0.0 || (self.drop > 0.0 && self.drop < 1.0) {
            self.ball_t = 1.0 / BALL_FPS;
            let mut c = Cells::new(W, H);
            self.draw_ball(&mut c);
            let restack = &mut self.restack;
            let w = self.ball.get_or_insert_with(|| {
                *restack = true;
                PetWindow::create(WinKind::Pet)
            });
            c.paint(w, self.ps);
            w.present(x - W * self.ps / 2, top);
        }

        let beams = lights && self.drop >= 1.0;
        if !beams {
            self.beams = None;
            return;
        }
        self.beam_t -= dt;
        if self.beam_t <= 0.0 || self.beams.is_none() {
            self.beam_t = 1.0 / BEAM_FPS;
            // Rounded up, so the lights cover the whole screen to its edges.
            let (w, h) = ((area.right - area.left + self.bp - 1) / self.bp, (area.bottom - area.top + self.bp - 1) / self.bp);
            if w <= 0 || h <= 0 {
                return;
            }
            let mut c = Cells::new(w, h);
            self.draw_beams(&mut c);
            let restack = &mut self.restack;
            let win = self.beams.get_or_insert_with(|| {
                *restack = true;
                PetWindow::create(WinKind::Overlay)
            });
            c.paint(win, self.bp);
            win.present(area.left, area.top);
        }
    }

    /// How bright the lights are: a flash right on the beat.
    fn flash(&self) -> f32 {
        0.7 + 0.4 * (1.0 - self.phase).powi(4)
    }

    fn draw_ball(&self, c: &mut Cells) {
        let (cx, cy) = (W as f32 / 2.0, H as f32 - R - 2.0);
        // String and mount.
        for y in 0..(cy - R) as i32 {
            c.set(W / 2, y, 0x4A4E5C);
        }
        c.fill(W / 2 - 2, (cy - R) as i32 - 2, 5, 3, 0x2B2233, 1.0);
        // A soft halo pulsing with the beat.
        let glow = COLORS[self.beats as usize % COLORS.len()];
        for y in 0..H {
            for x in 0..W {
                let d = ((x as f32 + 0.5 - cx).powi(2) + (y as f32 + 0.5 - cy).powi(2)).sqrt();
                if d > R && d < R + 3.5 {
                    c.blend(x, y, glow, 0.18 * (1.0 - (d - R) / 3.5) * self.flash());
                }
            }
        }
        let flash = self.flash();
        for y in 0..H {
            for x in 0..W {
                let (nx, ny) = ((x as f32 + 0.5 - cx) / R, (y as f32 + 0.5 - cy) / R);
                let rr = nx * nx + ny * ny;
                if rr > 1.0 {
                    continue;
                }
                let nz = (1.0 - rr).sqrt();
                // Mirror tiles in rows and columns turning around the string, each catching
                // the light a little differently, with dark seams between the rows.
                let lon = (nx.atan2(nz) + self.spin).rem_euclid(TAU) / (TAU / 14.0);
                let lat = (ny.asin() + PI / 2.0) / (PI / 9.0);
                let (fi, fj) = (lon as i32, lat as i32);
                let light = (0.35 + 0.65 * (nz * 0.7 - nx * 0.25 - ny * 0.35)).clamp(0.15, 1.0);
                let tile = light * (0.7 + 0.5 * noise(fi * 7 + 3, fj * 13 + 1));
                let seam = lat.fract() < 0.16 || (lon.fract() < 0.12 && nz > 0.3);
                let rgb = if seam {
                    mix(0x1E2030, 0x4A5060, light)
                } else {
                    let base = mix(0x2E3444, 0xF2F5FC, tile.min(1.0));
                    let sparkle = noise(fi * 31 + fj, self.beats as i32 + (self.t * 3.0) as i32);
                    if sparkle > 0.86 {
                        mix(base, COLORS[(fi + fj).rem_euclid(COLORS.len() as i32) as usize], 0.8 * flash.min(1.0))
                    } else if sparkle > 0.81 {
                        0xFFFFFF
                    } else {
                        base
                    }
                };
                c.set(x, y, rgb);
            }
        }
    }

    fn draw_beams(&self, c: &mut Cells) {
        let ox = ((self.at.0 - self.area.left) / self.bp) as f32;
        let oy = ((self.at.1 - self.area.top) / self.bp) as f32;
        let reach = (c.w as f32).hypot(c.h as f32);
        let flash = self.flash();
        // Moving-head beams sweeping back and forth across the room.
        let beams: Vec<(f32, u32)> = (0..8)
            .map(|i| {
                let fi = i as f32;
                let a = PI / 2.0 + 1.15 * (self.t * (0.35 + 0.07 * fi) + fi * 1.7).sin();
                (a, COLORS[(i + self.beats as usize / 2) % COLORS.len()])
            })
            .collect();
        for y in 0..c.h {
            for x in 0..c.w {
                let (dx, dy) = (x as f32 - ox, y as f32 - oy);
                if dy <= 0.0 {
                    continue;
                }
                let d = dx.hypot(dy);
                let ang = dy.atan2(dx);
                let fade = (1.0 - d / reach).max(0.0);
                for &(a, rgb) in &beams {
                    let width = 0.03 + 0.012 * (d / reach);
                    let off = (ang - a).abs();
                    if off < width {
                        c.blend(x, y, rgb, 0.42 * (1.0 - off / width) * fade * flash);
                    }
                }
            }
        }
        // Spots of light thrown off the mirrors, drifting across the screen.
        for j in 0..36 {
            let fj = j as f32;
            let sx = ((fj * 0.618 + self.spin * 0.08 * (1.0 + (j % 3) as f32)).fract()) * c.w as f32;
            let sy = (0.08 + 0.85 * (fj * 0.371).fract()) * c.h as f32 + (self.t * 0.7 + fj).sin() * 3.0;
            let rgb = if j % 3 == 0 { 0xFFFFFF } else { COLORS[(j + self.beats as usize) % COLORS.len()] };
            let twinkle = 0.35 + 0.3 * (self.t * 4.0 + fj * 1.3).sin().abs();
            for (ddx, ddy, a) in [(0, 0, 1.0), (1, 0, 0.6), (-1, 0, 0.6), (0, 1, 0.6), (0, -1, 0.6)] {
                c.blend(sx as i32 + ddx, sy as i32 + ddy, rgb, twinkle * a * flash);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::music::Groove;

    #[test]
    fn ball_comes_down_and_goes_back_up() {
        let mut d = Disco::new();
        let area = RECT { left: 0, top: 0, right: 1600, bottom: 900 };
        let beat = Beat { groove: Groove::House, period: 0.48, phase: 0.1, energy: 0.8 };
        for _ in 0..60 {
            d.tick(0.05, true, true, Some(beat), area);
        }
        assert!(d.drop >= 1.0 && d.ball.is_some() && d.beams.is_some());
        d.tick(0.05, true, false, Some(beat), area);
        assert!(d.beams.is_none(), "the lights can be switched off");
        for _ in 0..60 {
            d.tick(0.05, false, true, None, area);
        }
        assert!(d.active() && d.drop >= 1.0, "stays a minute even when the music calms down");
        for _ in 0..1200 {
            d.tick(0.05, false, true, None, area);
        }
        assert!(!d.active(), "then goes back up");
        for _ in 0..60 {
            d.tick(0.05, true, true, Some(beat), area);
        }
        d.let_go();
        for _ in 0..60 {
            d.tick(0.05, false, true, None, area);
        }
        assert!(!d.active(), "straight back up when listening is switched off");
    }

    #[test]
    fn the_ball_and_beams_light_up() {
        let mut d = Disco::new();
        d.drop = 1.0;
        d.area = RECT { left: 0, top: 0, right: 800, bottom: 600 };
        d.bp = 5;
        d.at = (640, 40);
        let mut ball = Cells::new(W, H);
        d.draw_ball(&mut ball);
        assert!(ball.px.iter().filter(|p| **p >> 24 != 0).count() > 300);
        let mut beams = Cells::new(160, 108);
        d.draw_beams(&mut beams);
        assert!(beams.px.iter().filter(|p| **p >> 24 != 0).count() > 400);
    }
}
