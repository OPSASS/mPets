use super::birds::Pose;
use super::*;
use crate::cells::{HEART, ZED};

/// Downward pull on a dropped or hopping bird, pixels per second squared.
const GRAVITY: f32 = 1800.0;
/// Hunger that sends a bird outside back to the yard to eat.
const GO_EAT: f32 = 75.0;
/// How near the mouse pointer has to be for a bird outside to come and look at it, pixels.
const CURIOUS_REACH: f32 = 700.0;

/// Seconds an animal stays with the pet after it was last told to: nobody has to let it go.
const HOLD: f32 = 0.5;

/// What the pet has an animal outside do.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Tame {
    /// Carries the pet about; a pet this tall sits on it.
    Ridden(f32),
    /// Follows to this spot on a lead.
    Led(f32, f32),
    Carried,
}

/// A curved walk from `a` to `b` bending through `c`, `t` from 0 to 1 over `len` pixels.
#[derive(Clone, Copy)]
struct Path {
    a: (f32, f32),
    c: (f32, f32),
    b: (f32, f32),
    t: f32,
    len: f32,
}

impl Path {
    fn at(&self, t: f32) -> (f32, f32) {
        let u = 1.0 - t;
        (u * u * self.a.0 + 2.0 * u * t * self.c.0 + t * t * self.b.0, u * u * self.a.1 + 2.0 * u * t * self.c.1 + t * t * self.b.1)
    }
}

/// A bird out of the yard, wandering anywhere on the screen as seen from above. Positions are
/// screen pixels, (`x`, `y`) being the spot under its feet and `z` its height above it.
pub(super) struct Out {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    vz: f32,
    path: Option<Path>,
    /// Walking up to the mouse pointer to look at it.
    curious: bool,
    /// Held up by the mouse.
    pub held: bool,
    /// Went out through the open gate: it comes back when the gate shuts.
    pub by_gate: bool,
    pub win: Option<PetWindow>,
    /// Under the pet's hand, and for how many more seconds unless told again.
    pub tame: Option<(Tame, f32)>,
    /// Screen pixels per cell on top of the yard's, so that it is big enough for its rider.
    pub big: i32,
    big_t: f32,
}

impl Out {
    fn new(x: f32, y: f32, by_gate: bool) -> Out {
        Out { x, y, z: 0.0, vz: 0.0, path: None, curious: false, held: false, by_gate, win: None, tame: None, big: 0, big_t: 0.0 }
    }

    /// Stops where it is.
    pub fn stop(&mut self) {
        self.path = None;
        self.curious = false;
    }

    /// Runs off to (`x`, `y`), which `roam` keeps on the screen.
    pub fn run_to(&mut self, x: f32, y: f32) {
        self.curious = false;
        self.head_for(x, y, 0.2);
    }

    /// Sets off on a gently bent path to (`tx`, `ty`), the bend picked by `bend` in -1..1.
    fn head_for(&mut self, tx: f32, ty: f32, bend: f32) {
        let (dx, dy) = (tx - self.x, ty - self.y);
        let len = (dx * dx + dy * dy).sqrt();
        if len < 3.0 {
            self.path = None;
            return;
        }
        let k = bend * 0.3;
        let c = (self.x + dx * 0.5 - dy * k, self.y + dy * 0.5 + dx * k);
        self.path = Some(Path { a: (self.x, self.y), c, b: (tx, ty), t: 0.0, len: len * 1.08 });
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
            o.tame = None;
            o.by_gate = by_gate;
        }
        b.doing = Doing::Flap;
        b.left = f32::MAX;
        if self.night {
            b.groggy = GROGGY;
        }
        self.hold_at(i, c);
    }

    /// Keeps a held bird hanging under the mouse.
    pub(super) fn hold_at(&mut self, i: usize, c: (f32, f32)) {
        let h = self.birds[i].sprite.h as f32 * self.ps as f32;
        if let Some(o) = &mut self.birds[i].out {
            // It hangs under the pointer and drops onto the spot a little below when let go.
            let drop = h * 0.6;
            (o.x, o.y, o.z) = (c.0, c.1 + h * 0.5 + drop, drop);
            o.vz = 0.0;
            o.path = None;
        }
    }

    /// Lets go of a held bird: back into the yard when over it, else it drops to the floor.
    pub(super) fn let_go(&mut self, i: usize, c: (f32, f32)) {
        self.dropped = Some((self.birds[i].name.clone(), c));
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
            o.curious = false;
        }
        self.sounds.push(b.voice());
    }

    /// Puts animal `i` under the pet's hand, out of the yard if it was in it, for a moment.
    pub(super) fn tame(&mut self, i: usize, tame: Tame) {
        if self.birds[i].out.is_none() {
            let (o, ps) = (self.origin(), self.ps as f32);
            let b = &mut self.birds[i];
            // It belongs in the yard and goes back there when the pet is done with it.
            b.out = Some(Out::new(o.0 + b.x * ps, o.1 + b.y * ps, true));
            (b.leaving, b.z, b.vz) = (false, 0.0, 0.0);
            self.restack = true;
        }
        let Some(o) = &mut self.birds[i].out else { return };
        if o.tame.map(|t| std::mem::discriminant(&t.0)) != Some(std::mem::discriminant(&tame)) {
            o.stop();
            self.restack = true;
        }
        o.tame = Some((tame, HOLD));
        self.frame_t = self.frame_t.min(0.05);
    }

    pub(super) fn any_tame(&self) -> bool {
        self.birds.iter().any(|b| b.out.as_ref().is_some_and(|o| o.tame.is_some()))
    }

    /// Animal `i` does what the pet has it do; false once it is free again.
    fn obey(&mut self, i: usize, dt: f32, area: RECT) -> bool {
        let base = self.ps;
        let spot = (self.rng.range(0.0, 1.0), self.rng.range(0.0, 1.0), self.rng.range(-1.0, 1.0));
        let b = &mut self.birds[i];
        let speed = b.info().speed * base as f32 * 2.4;
        let (w, h) = (b.sprite.w as f32, b.sprite.h as f32);
        let Some(o) = &mut b.out else { return false };
        // Grows to carry its rider and shrinks back after, a pixel at a time.
        let want = match o.tame {
            Some((Tame::Ridden(rider), _)) => ((rider * 0.8 / h).ceil() as i32 - base).clamp(0, 4),
            _ => 0,
        };
        o.big_t -= dt;
        if o.big != want && o.big_t <= 0.0 {
            o.big += (want - o.big).signum();
            o.big_t = 0.08;
        }
        let Some((tame, left)) = &mut o.tame else { return false };
        *left -= dt;
        if *left <= 0.0 {
            let carried = *tame == Tame::Carried;
            o.tame = None;
            o.path = None;
            // Put down, it flutters to the floor.
            b.doing = if carried { Doing::Flap } else { Doing::Rest };
            b.left = 1.5;
            self.restack = true;
            return false;
        }
        let tame = *tame;
        let ps = (base + o.big) as f32;
        let (sw, sh) = (w * ps, h * ps);
        let mut go = |o: &mut Out, to: (f32, f32), speed: f32| {
            let (dx, dy) = (to.0 - o.x, to.1 - o.y);
            let d = dx.hypot(dy);
            if d < 2.0 {
                return false;
            }
            let k = (speed * dt / d).min(1.0);
            (o.x, o.y) = (o.x + dx * k, o.y + dy * k);
            if dx.abs() > 2.0 {
                b.face = dx.signum();
            }
            b.phase = (b.phase + dt * speed / ps * 0.9) % std::f32::consts::TAU;
            true
        };
        match tame {
            Tame::Carried => {
                b.phase = (b.phase + dt * 3.0) % std::f32::consts::TAU;
                b.doing = Doing::Rest;
            }
            Tame::Led(x, y) => {
                // It keeps up however fast it is led.
                let gap = (x - o.x).hypot(y - o.y);
                b.doing = if go(o, (x, y), speed.max(gap * 2.5)) { Doing::Walk } else { Doing::Rest };
            }
            Tame::Ridden(rider) => {
                let half = sw * 0.5;
                let (l, r) = (area.left as f32 + half, (area.right as f32 - half).max(area.left as f32 + half));
                let (t, btm) = (area.top as f32 + sh + rider, area.bottom as f32);
                let t = t.min(btm);
                let arrived = o.path.is_none_or(|p| (p.b.0 - o.x).hypot(p.b.1 - o.y) < 3.0);
                if arrived {
                    // Mostly across the screen, a little up or down.
                    let to = (l + spot.0 * (r - l), (o.y + (spot.1 - 0.5) * 500.0).clamp(t, btm));
                    o.head_for(to.0, to.1, spot.2);
                }
                if let Some(mut p) = o.path {
                    let speed = speed * 1.5;
                    p.t = (p.t + speed * dt / p.len).min(1.0);
                    let (nx, ny) = p.at(p.t);
                    if (nx - o.x).abs() > 0.05 {
                        b.face = (nx - o.x).signum();
                    }
                    (o.x, o.y) = (nx.clamp(l, r), ny.clamp(area.top as f32 + sh, btm));
                    b.phase = (b.phase + dt * speed / ps * 0.9) % std::f32::consts::TAU;
                    o.path = (p.t < 1.0).then_some(p);
                }
                b.doing = Doing::Walk;
            }
        }
        true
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

    /// Bird `i` outside: drops to the ground when let go, then wanders the screen on foot or
    /// at a flapping run, pecks, rests, comes to look at the mouse pointer now and then, and
    /// walks back to the gate at night, when hungry, or when the gate it left by is shut.
    pub(super) fn roam(&mut self, i: usize, dt: f32, cursor: (f32, f32), area_at: &dyn Fn(f32, f32) -> RECT) {
        let at = self.birds[i].out.as_ref().map_or((0.0, 0.0), |o| (o.x, o.y - 1.0));
        if self.obey(i, dt, area_at(at.0, at.1)) {
            return;
        }
        let gate = self.gate_screen();
        let ps = self.ps as f32;
        let (night, open) = (self.night, self.door_open);
        let dancing = self.dancing().is_some();
        let (roll, bend, wait) = (self.rng.range(0.0, 1.0), self.rng.range(-1.0, 1.0), self.rng.range(1.5, 5.0));
        let spot = (self.rng.range(-1.0, 1.0), self.rng.range(-1.0, 1.0));
        let b = &mut self.birds[i];
        let walk = b.info().speed * ps * if b.grown() { 2.4 } else { 1.7 };
        let (sw, sh) = (b.sprite.w as f32 * ps, b.sprite.h as f32 * ps);
        let Some(o) = &mut b.out else { return };
        if o.held {
            b.phase = (b.phase + dt * 12.0) % std::f32::consts::TAU;
            return;
        }
        if o.z > 0.0 || o.vz != 0.0 {
            o.vz += GRAVITY * dt;
            o.z -= o.vz * dt;
            if o.z <= 0.0 {
                (o.z, o.vz) = (0.0, 0.0);
            } else {
                b.doing = Doing::Flap;
                b.phase = (b.phase + dt * 14.0) % std::f32::consts::TAU;
                return;
            }
            if b.doing == Doing::Flap {
                b.doing = Doing::Rest;
                b.left = 0.6;
            }
        }
        b.groggy = (b.groggy - dt).max(0.0);
        let groggy = b.groggy > 0.0;
        let area = area_at(o.x, o.y - 1.0);
        let (l, r) = (area.left as f32 + sw * 0.5, area.right as f32 - sw * 0.5);
        let (t, btm) = (area.top as f32 + sh, area.bottom as f32);
        (o.x, o.y) = (o.x.clamp(l, r.max(l)), o.y.clamp(t, btm.max(t)));
        let home = b.dead || (night && !groggy) || b.hunger > GO_EAT || (o.by_gate && !open);
        let door = ((gate.0 + 4.0 * ps).clamp(l, r.max(l)), gate.1.clamp(t, btm.max(t)));
        b.left -= dt;
        if home {
            if (o.x - door.0).hypot(o.y - door.1) < 4.0 {
                let at = self.gate_cell();
                self.enter(i, at);
                return;
            }
            if o.path.is_none_or(|p| (p.b.0 - door.0).abs() > 1.0 || (p.b.1 - door.1).abs() > 1.0) {
                o.head_for(door.0, door.1, bend * 0.5);
            }
            o.curious = false;
            b.doing = Doing::Walk;
        } else if b.left <= 0.0 && o.path.is_none() {
            o.curious = false;
            let gap = (cursor.0 - o.x).hypot(cursor.1 - o.y);
            let wants_look = !groggy && gap < CURIOUS_REACH && gap > 60.0 && roll < 0.18;
            let wants_look = wants_look && !dancing;
            b.doing = if groggy || dancing && roll < 0.8 {
                // Half asleep it stands about nodding; to music it mostly dances on the spot.
                Doing::Rest
            } else if wants_look || roll < 0.5 {
                Doing::Walk
            } else if roll < 0.62 {
                Doing::Flap
            } else if roll < 0.85 {
                Doing::Peck
            } else {
                Doing::Rest
            };
            b.left = wait;
            if wants_look {
                // Stops just beside the pointer, facing it.
                let side = if cursor.0 > o.x { -1.0 } else { 1.0 };
                o.head_for((cursor.0 + side * sw * 0.6).clamp(l, r.max(l)), (cursor.1 + sh * 0.5).clamp(t, btm.max(t)), bend);
                o.curious = true;
            } else if matches!(b.doing, Doing::Walk | Doing::Flap) {
                let reach = if b.doing == Doing::Flap { 420.0 } else { 260.0 } * ps / 3.0;
                let to = ((o.x + spot.0 * reach).clamp(l, r.max(l)), (o.y + spot.1 * reach * 0.7).clamp(t, btm.max(t)));
                o.head_for(to.0, to.1, bend);
            }
        }
        let running = b.doing == Doing::Flap;
        if let Some(mut p) = o.path {
            let speed = if running { walk * 2.6 } else { walk };
            p.t = (p.t + speed * dt / p.len).min(1.0);
            let (nx, ny) = p.at(p.t);
            if (nx - o.x).abs() > 0.05 {
                b.face = (nx - o.x).signum();
            }
            (o.x, o.y) = (nx, ny);
            b.phase = (b.phase + dt * speed / ps * 0.9) % std::f32::consts::TAU;
            o.path = (p.t < 1.0).then_some(p);
            if o.path.is_none() {
                if o.curious {
                    b.face = if cursor.0 > o.x { 1.0 } else { -1.0 };
                    b.doing = Doing::Peck;
                    b.left = 2.0;
                    o.curious = false;
                    self.sounds.push(b.voice());
                    return;
                }
                if !home {
                    b.doing = Doing::Rest;
                    b.left = b.left.min(1.5);
                }
            }
        } else if matches!(b.doing, Doing::Walk | Doing::Flap) && !home {
            b.doing = Doing::Rest;
        }
        if b.doing == Doing::Peck {
            b.phase = (b.phase + dt * 5.0) % std::f32::consts::TAU;
        }
        if !night && self.rng.chance(dt / if running { 40.0 } else { 600.0 }) {
            self.sounds.push(b.voice());
        }
    }

    /// A click on a bird outside: it hops and squawks.
    pub(super) fn hop(&mut self, i: usize) {
        if self.night {
            self.rouse(i);
            return;
        }
        let b = &mut self.birds[i];
        if let Some(o) = b.out.as_mut().filter(|o| !o.held && o.z == 0.0) {
            o.z = 0.1;
            o.vz = -380.0;
            self.sounds.push(b.voice());
        }
    }

    /// Draws each bird outside on its own small window, or only those with the pet.
    pub(super) fn show_out(&mut self, only_tame: bool) {
        let t = self.t;
        let base = self.ps;
        let dance = self.dancing().map(|d| (d, self.dance_strength()));
        for b in &mut self.birds {
            let moves = b.dance_move(dance, Pose::walk(b.phase));
            let rare = b.info().rare() && !b.dead;
            let Some(o) = &mut b.out else { continue };
            if only_tame && o.tame.is_none() {
                continue;
            }
            let ps = base + o.big;
            let s = &b.sprite;
            let mut c = Cells::new(s.w + 6, s.h + 7);
            let pose = if o.tame.is_some_and(|t| t.0 == Tame::Carried) {
                // Held gently: a flutter now and then.
                if b.phase < 1.0 { Pose::flap(b.phase * 12.0) } else { Pose::Stand }
            } else if o.held || o.z > 0.0 {
                Pose::flap(b.phase)
            } else {
                match b.doing {
                    Doing::Flap => Pose::flap(b.phase * 2.0),
                    Doing::Walk => Pose::walk(b.phase),
                    Doing::Peck if b.phase.sin() > 0.3 => Pose::Peck,
                    _ => Pose::Stand,
                }
            };
            let (pose, up) = moves.filter(|_| !o.held && o.z <= 0.0 && o.tame.is_none()).unwrap_or((pose, 0.0));
            if b.love > 0.0 {
                c.rows(HEART, c.w / 2 - 2, 0, false);
            } else if b.groggy > 0.0 {
                c.rows(ZED, if b.face > 0.0 { c.w - 4 } else { 0 }, 0, false);
            }
            let (feet, cx) = ((c.h - 2) as f32, c.w as f32 / 2.0);
            s.draw(&mut c, cx, feet - up, b.face, pose, s.h, b.dead, (0, 0.0));
            if rare {
                super::view::twinkle(&mut c, cx, feet - s.h as f32 * 0.55, s.w as f32 * 0.5, t);
            }
            let w = o.win.get_or_insert_with(|| PetWindow::create(WinKind::Pet));
            c.paint(w, ps);
            let (wx, wy) = (o.x as i32 - c.w * ps / 2, (o.y - o.z) as i32 - (c.h - 1) * ps);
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
