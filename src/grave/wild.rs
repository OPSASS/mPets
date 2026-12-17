use windows_sys::Win32::Foundation::RECT;

use crate::cells::Cells;
use crate::rng::Rng;
use crate::sound::Sfx;
use crate::win::{PetWindow, WinKind};

/// Animals that settle in an overgrown place.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Beast {
    Butterfly,
    Bird,
    Rabbit,
    Squirrel,
    Frog,
    Hedgehog,
    Firefly,
}

/// Two frames each, facing right: at rest (or wings up) and moving (or wings down).
fn art(b: Beast, moving: bool) -> &'static [&'static str] {
    match (b, moving) {
        (Beast::Butterfly, false) => &["MM..MM", "MmMMmM", ".MKKM.", "mM..Mm"],
        (Beast::Butterfly, true) => &[".M..M.", ".mMMm.", "..KK..", ".m..m."],
        (Beast::Bird, false) => &["....BBB.", "...BBKBY", "BBBBBBB.", "UUBBWWB.", "..BWWW..", "...y.y.."],
        (Beast::Bird, true) => &[".UU......", "..UUBBB..", "BBUUBBKBY", "UBBBWWWB.", "..BWWW..."],
        (Beast::Rabbit, false) => &["...k.k..", "...kPk..", "...kkkk.", ".kkkkKkP", "kkkkkkk.", "Hkkkkkk.", ".kk.kkk."],
        (Beast::Rabbit, true) => &["....k.k..", "....kPkk.", ".kkkkkKkP", "Hkkkkkkk.", "kkkk..kk.", "k......k."],
        (Beast::Squirrel, false) => &[".eee.....", "eeee.ee..", "eee.eeKe.", "ee.eeeee.", ".eeeWWe..", "..eeeee..", "..ee.ee.."],
        (Beast::Squirrel, true) => &["eee......", "eeee..ee.", ".eeeeeeKe", "..eeeeee.", "..eWWWe..", ".ee...ee."],
        (Beast::Frog, false) => &[".ll.ll..", "lKlllKl.", "lllllll.", ".LLLLll.", "ll.ll.ll"],
        (Beast::Frog, true) => &["...lKlK.", "..llllll", ".llLLLl.", "ll...ll.", "l......."],
        (Beast::Hedgehog, _) => &["...hdhd..", ".hdhdhdh.", "hdhdhdhww", "dhdhdhwKw", "hdhdhwwwK", "..w...w.."],
        (Beast::Firefly, false) => &[".nn.", "nYYn", "nYYn", ".nn."],
        (Beast::Firefly, true) => &["....", ".YY.", ".YY.", "...."],
    }
}

/// Picture of a beast with a dark outline, so it shows on any background.
fn picture(b: Beast, moving: bool, right: bool) -> Cells {
    let rows = art(b, moving);
    let (w, h) = crate::character::rows_size(rows);
    let mut c = Cells::new(w as i32 + 2, h as i32 + 2);
    c.rows(rows, 1, 1, !right);
    if b != Beast::Firefly {
        let body = c.px.clone();
        let at = |x: i32, y: i32| x >= 0 && y >= 0 && x < c.w && y < c.h && body[(y * c.w + x) as usize] != 0;
        let edge: Vec<(i32, i32)> = (0..c.h).flat_map(|y| (0..c.w).map(move |x| (x, y))).filter(|&(x, y)| !at(x, y) && (at(x - 1, y) || at(x + 1, y) || at(x, y - 1) || at(x, y + 1))).collect();
        for (x, y) in edge {
            c.set(x, y, 0x2B2233);
        }
    }
    c
}

pub struct Critter {
    kind: Beast,
    /// Middle of its feet on the screen (px), and where it is going.
    x: f32,
    y: f32,
    goal: (f32, f32),
    /// Seconds left resting, or None while moving.
    rest: Option<f32>,
    visits: u32,
    right: bool,
    clock: f32,
    ps: i32,
    pub win: Option<PetWindow>,
    shown: Option<(bool, bool)>,
    pub gone: bool,
}

impl Critter {
    pub fn new(night: bool, wild: f32, grave: (i32, i32), area: RECT, ps: i32, rng: &mut Rng) -> Critter {
        let all: &[Beast] = match (night, wild > 0.3) {
            (true, true) => &[Beast::Firefly, Beast::Firefly, Beast::Firefly, Beast::Frog, Beast::Hedgehog],
            (true, false) => &[Beast::Firefly],
            (false, true) => &[Beast::Butterfly, Beast::Butterfly, Beast::Bird, Beast::Bird, Beast::Bird, Beast::Rabbit, Beast::Squirrel, Beast::Frog],
            (false, false) => &[Beast::Butterfly, Beast::Bird],
        };
        let kind = all[(rng.next_u64() % all.len() as u64) as usize];
        // Birds fly in from the side of the screen, the others come out of the bushes.
        let (x, y) = if kind == Beast::Bird {
            (if rng.chance(0.5) { area.left as f32 } else { area.right as f32 }, area.top as f32 + (area.bottom - area.top) as f32 * rng.range(0.1, 0.5))
        } else {
            (grave.0 as f32 + rng.range(-60.0, 60.0) * ps as f32, grave.1 as f32 - if matches!(kind, Beast::Butterfly | Beast::Firefly) { rng.range(10.0, 40.0) * ps as f32 } else { 0.0 })
        };
        Critter { kind, x, y, goal: (x, y), rest: Some(0.0), visits: 0, right: true, clock: rng.range(0.0, 10.0), ps, win: None, shown: None, gone: false }
    }

    pub fn interval(&self) -> f32 {
        if self.rest.is_some() { 0.2 } else { 1.0 / 25.0 }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn tick(&mut self, dt: f32, grave: (i32, i32), reach: f32, area: RECT, perches: &[(f32, f32)], rng: &mut Rng, sounds: &mut Vec<Sfx>) {
        self.clock += dt;
        let ps = self.ps as f32;
        let ground = grave.1 as f32;
        let flies = matches!(self.kind, Beast::Butterfly | Beast::Firefly | Beast::Bird);
        match &mut self.rest {
            Some(t) => {
                *t -= dt;
                if *t <= 0.0 {
                    self.rest = None;
                    self.visits += 1;
                    let near = |rng: &mut Rng| (grave.0 as f32 + rng.range(-reach, reach)).clamp(area.left as f32 + 20.0, area.right as f32 - 20.0);
                    self.goal = match self.kind {
                        // After a few perches a bird flies off.
                        Beast::Bird if self.visits > 4 => (if rng.chance(0.5) { area.left as f32 - 40.0 } else { area.right as f32 + 40.0 }, area.top as f32 + rng.range(0.0, 200.0)),
                        Beast::Bird if !perches.is_empty() && rng.chance(0.75) => perches[(rng.next_u64() % perches.len() as u64) as usize],
                        Beast::Butterfly | Beast::Firefly => (near(rng), ground - rng.range(6.0, 70.0) * ps),
                        _ => (near(rng), ground),
                    };
                    self.right = self.goal.0 >= self.x;
                } else if self.kind == Beast::Bird && rng.chance(dt * 0.35) {
                    self.right = !self.right;
                    if rng.chance(0.3) {
                        sounds.push(Sfx::Chirp);
                    }
                }
            }
            None => {
                let speed = ps * match self.kind {
                    Beast::Bird => 75.0,
                    Beast::Rabbit => 34.0,
                    Beast::Squirrel => 40.0,
                    Beast::Butterfly => 16.0,
                    Beast::Firefly => 7.0,
                    Beast::Frog => 24.0,
                    Beast::Hedgehog => 8.0,
                };
                let (dx, dy) = (self.goal.0 - self.x, self.goal.1 - self.y);
                let d = (dx * dx + dy * dy).sqrt();
                let step = speed * dt;
                if d <= step.max(1.0) {
                    (self.x, self.y) = self.goal;
                    self.gone = self.kind == Beast::Bird && self.visits > 4;
                    let (a, b) = if matches!(self.kind, Beast::Butterfly | Beast::Firefly) { (0.2, 2.5) } else { (2.0, 9.0) };
                    self.rest = Some(rng.range(a, b));
                } else {
                    self.x += dx / d * step;
                    self.y += dy / d * step;
                }
            }
        }
        let still = self.rest.is_some() && self.kind != Beast::Butterfly && self.kind != Beast::Firefly;
        let beat = match self.kind {
            Beast::Firefly => (self.clock * 0.9).sin() > 0.2,
            Beast::Bird => (self.clock * 9.0).fract() > 0.5,
            Beast::Butterfly => (self.clock * 5.0).fract() > 0.5,
            _ => (self.clock * 3.0).fract() > 0.35,
        };
        // Hopping along the ground, fluttering in the air.
        let lift = match self.kind {
            _ if still => 0.0,
            Beast::Rabbit | Beast::Frog | Beast::Squirrel => ((self.clock * 3.0).fract() * std::f32::consts::PI).sin() * 5.0 * ps,
            Beast::Butterfly => (self.clock * 6.0).sin() * 2.5 * ps,
            Beast::Bird | Beast::Firefly => (self.clock * 3.0).sin() * 1.5 * ps,
            Beast::Hedgehog => 0.0,
        };
        let look = (!still && beat, self.right);
        let win = self.win.get_or_insert_with(|| PetWindow::create(WinKind::Overlay));
        if self.shown != Some(look) {
            self.shown = Some(look);
            picture(self.kind, look.0, look.1).paint(win, self.ps);
        }
        let base = if flies { 0 } else { self.ps };
        win.present(self.x as i32 - win.w / 2, (self.y - lift) as i32 - win.h + base);
    }
}

/// Every animal in both frames, for the preview.
#[cfg(test)]
pub fn sheet() -> Cells {
    let mut c = Cells::new(100, 26);
    for (i, b) in [Beast::Butterfly, Beast::Bird, Beast::Rabbit, Beast::Squirrel, Beast::Frog, Beast::Hedgehog, Beast::Firefly].into_iter().enumerate() {
        for m in [false, true] {
            let p = picture(b, m, true);
            for y in 0..p.h {
                for x in 0..p.w {
                    let v = p.get(x, y);
                    if v != 0 {
                        c.set(2 + i as i32 * 14 + x, 2 + m as i32 * 12 + y, v);
                    }
                }
            }
        }
    }
    c
}
