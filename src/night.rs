use windows_sys::Win32::Foundation::RECT;

use crate::win::{DimWindow, PetWindow, WinKind};

/// Strongest darkening (fraction of black over the screen).
const MAX_DIM: f32 = 0.78;

/// Night mode while the pet sleeps: the screen fades to dark except a soft pool of light
/// around the bed. Only overlay windows are used; screen brightness is never touched.
pub struct Night {
    dim: Option<DimWindow>,
    glow: Option<PetWindow>,
    /// Current strength 0..1 (fades toward the target).
    level: f32,
    target: f32,
    glow_key: (u8, i32, i32, i32),
}

impl Night {
    pub fn new() -> Self {
        Night { dim: None, glow: None, level: 0.0, target: 0.0, glow_key: (0, 0, 0, 0) }
    }

    pub fn active(&self) -> bool {
        self.dim.is_some()
    }

    /// Still fading toward its target (needs frequent updates).
    pub fn busy(&self) -> bool {
        self.dim.is_some() && (self.level - self.target).abs() > 0.004
    }

    /// Closes everything at once (fullscreen app, exit).
    pub fn clear(&mut self) {
        self.dim = None;
        self.glow = None;
        self.level = 0.0;
    }

    /// `target` 0..1; `spot` = (center x, center y, radius) kept lit. Returns true if windows were created.
    pub fn update(&mut self, dt: f32, target: f32, spot: (f32, f32, f32), area: RECT) -> bool {
        self.target = target;
        // Darkens slowly, brightens a bit faster.
        let speed = if target > self.level { 0.12 } else { 0.3 };
        self.level += (target - self.level).clamp(-speed * dt, speed * dt);
        if self.level <= 0.004 && target <= 0.0 {
            self.clear();
            return false;
        }
        let mut created = false;
        let dim = self.dim.get_or_insert_with(|| {
            created = true;
            DimWindow::create(area)
        });
        let alpha = (self.level * MAX_DIM * 255.0) as u8;
        dim.set_alpha(alpha);
        let (cx, cy, r) = (spot.0.round() as i32, spot.1.round() as i32, spot.2.round().max(20.0) as i32);
        dim.set_hole(cx - r, cy - r, cx + r, cy + r);

        // Soft edge: the glow window fills the hole with a ring that fades from clear to the dim level.
        let key = (alpha / 6, cx, cy, r);
        if key != self.glow_key || self.glow.is_none() {
            let size = (r * 2) as usize;
            let glow = self.glow.get_or_insert_with(|| {
                created = true;
                let mut w = PetWindow::create(WinKind::Overlay);
                w.resize(size as i32, size as i32);
                w
            });
            if glow.w != size as i32 {
                glow.resize(size as i32, size as i32);
            }
            draw_glow(glow.buffer(), size, alpha);
            glow.present(cx - r, cy - r);
            self.glow_key = key;
        }
        created
    }

    /// Keeps the dark layer under the pet's own windows.
    pub fn lower(&self) {
        if let Some(d) = &self.dim {
            d.raise();
        }
        if let Some(g) = &self.glow {
            g.keep_on_top();
        }
    }
}

/// Clear warm center, then a ring darkening to `alpha` at the edge of the circle.
fn draw_glow(buf: &mut [u32], size: usize, alpha: u8) {
    let r = size as f32 / 2.0;
    let inner = r * 0.55;
    for y in 0..size {
        for x in 0..size {
            let d = ((x as f32 + 0.5 - r).powi(2) + (y as f32 + 0.5 - r).powi(2)).sqrt();
            buf[y * size + x] = if d >= r {
                0
            } else if d <= inner {
                // Faint warm lamp light (premultiplied).
                let k = 1.0 - d / inner;
                let a = (k * 22.0) as u32;
                a << 24 | (a * 255 / 255) << 16 | (a * 200 / 255) << 8 | (a * 120 / 255)
            } else {
                let t = (d - inner) / (r - inner);
                let a = (t * t * alpha as f32) as u32;
                a << 24
            };
        }
    }
}

#[cfg(test)]
mod live {
    use super::*;

    /// Briefly dims the primary screen and lifts it again: `cargo test night_live -- --ignored`
    #[test]
    #[ignore]
    fn night_live() {
        let area = RECT { left: 0, top: 0, right: 800, bottom: 600 };
        let mut n = Night::new();
        for _ in 0..4 {
            n.update(1.0, 1.0, (400.0, 300.0, 120.0), area);
            std::thread::sleep(std::time::Duration::from_millis(150));
        }
        assert!(n.active() && n.busy());
        for _ in 0..10 {
            n.update(1.0, 0.0, (400.0, 300.0, 120.0), area);
        }
        assert!(!n.active());
    }
}
