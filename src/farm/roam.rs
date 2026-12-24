use super::birds::Pose;
use super::*;

/// Downward pull on a dropped bird, pixels per second squared.
const GRAVITY: f32 = 1800.0;
/// Hunger that sends a bird outside back to the yard to eat.
const GO_EAT: f32 = 75.0;

/// A bird out of the yard, walking along the bottom of the screen. Positions are screen pixels,
/// `y` being its feet.
pub(super) struct Out {
    pub x: f32,
    pub y: f32,
    vy: f32,
    goal: f32,
    /// Held up by the mouse.
    pub held: bool,
    /// Went out through the open gate: it comes back when the gate shuts.
    pub by_gate: bool,
    pub win: Option<PetWindow>,
}

impl Out {
    fn new(x: f32, y: f32, by_gate: bool) -> Out {
        Out { x, y, vy: 0.0, goal: x, held: false, by_gate, win: None }
    }
}

impl Farm {
    /// The gate in the right-hand fence, as a cell where the birds walk out.
    pub(super) fn gate_cell(&self) -> (f32, f32) {
        let (gl, gr) = self.gate_span();
        ((gl + gr) as f32 / 2.0, self.walk_area().2)
    }

    /// Columns of the gate's two posts in the back fence, clear of the right side fence.
    pub(super) fn gate_span(&self) -> (i32, i32) {
        let w = self.cells.w;
        (w - 26, w - 15)
    }

    /// The gate's place on the screen, at ground level.
    fn gate_screen(&self) -> (f32, f32) {
        let o = self.origin();
        let ps = self.ps as f32;
        (o.0 + (self.cells.w as f32 - 1.0) * ps, o.1 + (self.cells.h - BASE) as f32 * ps)
    }

    /// Whether screen point `c` lies over the yard's ground.
    fn over_yard(&self, c: (f32, f32)) -> bool {
        let r = self.anchor();
        c.0 >= r.left as f32 && c.0 < r.right as f32 && c.1 >= r.top as f32 && c.1 < r.bottom as f32
    }

    /// Bird `i` steps out through the gate.
    pub(super) fn leave(&mut self, i: usize) {
        let (x, y) = self.gate_screen();
        let b = &mut self.birds[i];
        b.leaving = false;
        b.face = 1.0;
        b.doing = Doing::Walk;
        b.left = 0.0;
        b.out = Some(Out::new(x, y, true));
        self.restack = true;
    }

    /// Bird `i` comes back into the yard at cell `at`.
    fn enter(&mut self, i: usize, at: (f32, f32)) {
        let (x0, x1, y0, y1) = self.walk_area();
        let (x, y) = (at.0.clamp(x0, x1), at.1.clamp(y0, y1));
        let b = &mut self.birds[i];
        b.out = None;
        (b.x, b.y) = (x, y);
        b.goal = ((x - 12.0).max(x0), y);
        b.doing = Doing::Walk;
        b.left = 2.0;
        b.z = 0.0;
        self.frame_t = 0.0;
    }

    /// Lifts bird `i` out of the yard by the mouse at screen point `c`.
    pub(super) fn lift(&mut self, i: usize, c: (f32, f32)) {
        let by_gate = self.birds[i].out.as_ref().is_some_and(|o| o.by_gate);
        let b = &mut self.birds[i];
        if b.out.is_none() {
            b.out = Some(Out::new(c.0, c.1, false));
            self.restack = true;
        }
        if let Some(o) = &mut b.out {
            o.held = true;
            o.by_gate = by_gate;
        }
        b.doing = Doing::Flap;
        b.left = f32::MAX;
        self.hold_at(i, c);
    }

    /// Keeps a held bird hanging under the mouse.
    pub(super) fn hold_at(&mut self, i: usize, c: (f32, f32)) {
        let h = self.birds[i].sprite.h as f32 * self.ps as f32;
        if let Some(o) = &mut self.birds[i].out {
            (o.x, o.y) = (c.0, c.1 + h * 0.5);
            o.vy = 0.0;
        }
    }

    /// Lets go of a held bird: back into the yard when over it, else it drops to the floor.
    pub(super) fn let_go(&mut self, i: usize, c: (f32, f32)) {
        if self.over_yard(c) {
            let at = self.to_cell(c);
            self.enter(i, at);
            return;
        }
        let b = &mut self.birds[i];
        b.doing = Doing::Rest;
        b.left = 1.0;
        if let Some(o) = &mut b.out {
            o.held = false;
            o.goal = o.x;
        }
        self.sounds.push(if b.grown() { b.info().sound } else { Sfx::Peep });
    }

    /// Calls every bird outside back home, as the yard is put away.
    pub(super) fn all_in(&mut self) {
        for i in 0..self.birds.len() {
            if self.birds[i].out.is_some() {
                let at = self.gate_cell();
                self.enter(i, at);
            }
            self.birds[i].leaving = false;
        }
    }

    /// Bird `i` outside: falls when dropped, wanders along the floor, or walks back to the gate
    /// at night, when hungry, or when the gate it left by is shut.
    pub(super) fn roam(&mut self, i: usize, dt: f32, area_at: &dyn Fn(f32, f32) -> RECT) {
        let gate = self.gate_screen();
        let ps = self.ps as f32;
        let (night, open) = (self.night, self.door_open);
        let roll = self.rng.range(0.0, 1.0);
        let pick = self.rng.range(-1.0, 1.0);
        let wait = self.rng.range(1.5, 5.0);
        let b = &mut self.birds[i];
        let speed = b.info().speed * ps * if b.grown() { 1.6 } else { 1.1 };
        let Some(o) = &mut b.out else { return };
        if o.held {
            b.phase = (b.phase + dt * 12.0) % std::f32::consts::TAU;
            return;
        }
        let area = area_at(o.x, o.y - 1.0);
        let floor = area.bottom as f32;
        if o.y < floor {
            o.vy += GRAVITY * dt;
            o.y = (o.y + o.vy * dt).min(floor);
            if o.y >= floor {
                o.vy = 0.0;
            }
            return;
        }
        o.y = floor;
        let home = b.dead || night || b.hunger > GO_EAT || (o.by_gate && !open);
        b.left -= dt;
        if home {
            o.goal = gate.0 + 4.0 * ps;
            b.doing = Doing::Walk;
        } else if b.left <= 0.0 && !(b.doing == Doing::Walk && (o.goal - o.x).abs() > 2.0) {
            b.doing = if roll < 0.45 { Doing::Walk } else if roll < 0.75 { Doing::Peck } else { Doing::Rest };
            b.left = wait;
            if b.doing == Doing::Walk {
                let (l, r) = (area.left as f32 + 30.0, area.right as f32 - 30.0);
                o.goal = (o.x + pick * 90.0 * ps).clamp(l, r.max(l));
            }
        }
        let d = o.goal - o.x;
        if b.doing == Doing::Walk && d.abs() > 1.0 {
            let step = (speed * dt).min(d.abs());
            o.x += d.signum() * step;
            b.face = d.signum();
            b.phase = (b.phase + dt * speed / ps * 0.9) % std::f32::consts::TAU;
        } else if b.doing == Doing::Walk {
            b.doing = Doing::Rest;
            if home {
                let at = self.gate_cell();
                self.enter(i, at);
                return;
            }
        }
        if b.doing == Doing::Peck {
            b.phase = (b.phase + dt * 5.0) % std::f32::consts::TAU;
        }
        if !night && self.rng.chance(dt / 600.0) {
            self.sounds.push(if b.grown() { b.info().sound } else { Sfx::Peep });
        }
    }

    /// A click on a bird outside: it hops and squawks.
    pub(super) fn hop(&mut self, i: usize) {
        let b = &mut self.birds[i];
        if let Some(o) = b.out.as_mut().filter(|o| !o.held) {
            o.y -= 1.0;
            o.vy = -380.0;
            self.sounds.push(if b.grown() { b.info().sound } else { Sfx::Peep });
        }
    }

    /// Draws each bird outside on its own small window.
    pub(super) fn show_out(&mut self) {
        let ps = self.ps;
        for b in &mut self.birds {
            let Some(o) = &mut b.out else { continue };
            let s = &b.sprite;
            let mut c = Cells::new(s.w + 6, s.h + 4);
            let pose = match b.doing {
                Doing::Walk | Doing::Flap if b.phase.sin() > 0.0 => Pose::Step,
                Doing::Peck if b.phase.sin() > 0.3 => Pose::Peck,
                _ => Pose::Stand,
            };
            let (feet, cx) = ((c.h - 2) as f32, c.w as f32 / 2.0);
            s.draw(&mut c, cx, feet, b.face, pose, s.h, b.dead, (0, 0.0));
            if o.held {
                // Wings flapping while it dangles.
                let up = if b.phase.sin() > 0.0 { 2.0 } else { 0.0 };
                let wing = KINDS[b.kind].wing(b.variety as usize, b.growth < 0.5);
                let (x, y) = (cx - b.face, feet - s.h as f32 * 0.55 - up);
                for (dx, dy) in [(0, 0), (-1, 0), (1, 0), (-1, -1), (-2, -1), (0, -1), (-2, -2), (-3, -2)] {
                    c.set((x + dx as f32 * b.face) as i32, (y + dy as f32) as i32, wing);
                }
            }
            let w = o.win.get_or_insert_with(|| PetWindow::create(WinKind::Pet));
            c.paint(w, ps);
            let (wx, wy) = (o.x as i32 - c.w * ps / 2, o.y as i32 - (c.h - 1) * ps);
            w.present(wx, wy);
        }
    }

    /// The bird outside whose window `hwnd` is.
    pub(super) fn out_bird(&self, hwnd: usize) -> Option<usize> {
        self.birds.iter().position(|b| b.out.as_ref().and_then(|o| o.win.as_ref()).is_some_and(|w| w.hwnd as usize == hwnd))
    }

    /// Droppings of the birds outside, on the screen floor.
    pub(super) fn drop_outside(&mut self, i: usize) {
        let b = &self.birds[i];
        if let Some(o) = b.out.as_ref().filter(|o| !o.held) {
            let x = o.x - b.face * b.sprite.w as f32 * self.ps as f32 * 0.4;
            self.screen_poop.push((x, o.y));
        }
    }
}
