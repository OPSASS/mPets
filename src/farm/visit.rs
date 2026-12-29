use super::roam::Tame;
use super::*;

/// How long an animal that was petted shows a heart, seconds.
const LOVE: f32 = 2.5;

/// An animal of a yard as the pet visiting it sees it, in screen pixels.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Spot {
    pub x: f32,
    pub y: f32,
    pub half_w: f32,
    pub h: f32,
}

impl Farm {
    fn index_of(&self, name: &str) -> Option<usize> {
        self.birds.iter().position(|b| b.name == name)
    }

    /// Where the animal called `name` is; None when it is dead, asleep or held by the mouse.
    pub fn spot(&self, name: &str) -> Option<Spot> {
        let b = &self.birds[self.index_of(name)?];
        if !self.on || self.hidden || b.dead || b.doing == Doing::Sleep || b.out.as_ref().is_some_and(|o| o.held) {
            return None;
        }
        let ps = (self.ps + b.out.as_ref().map_or(0, |o| o.big)) as f32;
        let (x, y) = match &b.out {
            Some(o) => (o.x, o.y),
            None => {
                let o = self.origin();
                (o.0 + b.x * ps, o.1 + b.y * ps)
            }
        };
        Some(Spot { x, y, half_w: b.sprite.w as f32 * ps / 2.0, h: b.sprite.h as f32 * ps })
    }

    /// The animal called `name` can carry the pet or walk on a lead: grown livestock. The others are
    /// small enough to be picked up.
    pub fn rideable(&self, name: &str) -> bool {
        self.herd && self.index_of(name).is_some_and(|i| self.birds[i].grown())
    }

    /// The animal whose body or back is at screen point (`x`, `y`).
    pub fn under(&self, x: f32, y: f32) -> Option<String> {
        let near = |b: &Bird| {
            let s = self.spot(&b.name)?;
            let inside = (x - s.x).abs() < s.half_w + 10.0 && y > s.y - s.h * 1.7 && y < s.y + s.h * 0.6;
            inside.then(|| ((x - s.x).hypot(y - s.y), b.name.clone()))
        };
        self.birds.iter().filter_map(near).min_by(|a, b| a.0.total_cmp(&b.0)).map(|n| n.1)
    }

    /// The animal carries a pet `rider` pixels tall about the screen. Returns where the pet sits,
    /// how high that is above the ground, and the way they are going.
    pub fn ridden(&mut self, name: &str, rider: f32) -> Option<(f32, f32, f32, f32)> {
        let i = self.index_of(name)?;
        self.spot(name)?;
        self.tame(i, Tame::Ridden(rider));
        let b = &self.birds[i];
        let o = b.out.as_ref()?;
        let ps = (self.ps + o.big) as f32;
        let bob = b.phase.sin().abs() * ps * 0.8;
        Some((o.x - b.face * b.sprite.w as f32 * ps * 0.1, o.y, b.sprite.back() as f32 * ps + bob, b.face))
    }

    /// The animal follows to (`x`, `y`). Returns where the lead is tied to it.
    pub fn led(&mut self, name: &str, x: f32, y: f32) -> Option<(f32, f32)> {
        let i = self.index_of(name)?;
        let s = self.spot(name)?;
        self.tame(i, Tame::Led(x, y));
        Some((s.x + self.birds[i].face * s.half_w * 0.55, s.y - s.h * 0.62))
    }

    /// The animal is held at (`x`, `y`), the middle of its body, over the floor at `floor`.
    pub fn carried(&mut self, name: &str, x: f32, y: f32, floor: f32, face: f32) {
        let (Some(i), Some(s)) = (self.index_of(name), self.spot(name)) else { return };
        self.tame(i, Tame::Carried);
        let b = &mut self.birds[i];
        b.face = face;
        if let Some(o) = &mut b.out {
            (o.x, o.y) = (x, floor);
            o.z = (floor - y - s.h * 0.5).max(0.1);
        }
    }

    /// Screen rectangle of the animal a bubble `level` is about; None for the yard itself, or one
    /// that cannot be seen.
    pub fn animal_rect(&self, level: u32) -> Option<RECT> {
        let b = self.birds.get(level.checked_sub(self.shift() + Farm::bird_level(0))? as usize)?;
        let (w, h) = (b.sprite.w as f32, b.sprite.h as f32);
        let (x, y, ps) = match &b.out {
            Some(o) => (o.x, o.y - o.z, (self.ps + o.big) as f32),
            None if b.doing == Doing::Sleep => return None,
            None => {
                let (o, ps) = (self.origin(), self.ps as f32);
                (o.0 + b.x * ps, o.1 + (b.y - b.z) * ps, ps)
            }
        };
        Some(RECT { left: (x - w * ps / 2.0) as i32, top: (y - (h + 5.0) * ps) as i32, right: (x + w * ps / 2.0) as i32, bottom: y as i32 })
    }

    /// The middle of the yard's front edge, where the pet stands to look after everyone.
    pub fn front(&self) -> Spot {
        let r = self.anchor();
        Spot { x: (r.left + r.right) as f32 / 2.0, y: r.bottom as f32, half_w: 1.0, h: 1.0 }
    }

    /// The names of the animals up and about.
    pub fn awake(&self) -> Vec<String> {
        self.birds.iter().filter(|b| self.spot(&b.name).is_some()).map(|b| b.name.clone()).collect()
    }

    /// The name of the animal bubble command `id` is about.
    pub(crate) fn name_at(&self, i: usize) -> Option<String> {
        self.birds.get(i).map(|b| b.name.clone())
    }

    /// The bubble level about the animal called `name`.
    pub fn level_of(&self, name: &str) -> Option<u32> {
        Some(self.shift() + Farm::bird_level(self.index_of(name)?))
    }

    /// The animal bubble `level` is about stands still while they are open.
    pub fn stay(&mut self, level: u32) {
        let Some(i) = level.checked_sub(self.shift() + Farm::bird_level(0)) else { return };
        if let Some((n, x)) = self.birds.get(i as usize).filter(|b| b.z <= 0.0 && b.out.as_ref().is_none_or(|o| o.tame.is_none())).and_then(|b| Some((b.name.clone(), self.spot(&b.name)?.x))) {
            self.wait_for(&n, x);
        }
    }

    /// The animal stands still and turns to the visitor at screen column `px`.
    pub fn wait_for(&mut self, name: &str, px: f32) {
        let (Some(i), Some(s)) = (self.index_of(name), self.spot(name)) else { return };
        let b = &mut self.birds[i];
        b.leaving = false;
        if b.doing != Doing::Flap {
            b.doing = Doing::Rest;
        }
        b.left = b.left.max(1.0);
        b.goal = (b.x, b.y);
        if let Some(o) = &mut b.out {
            o.stop();
        }
        if (px - s.x).abs() > 4.0 {
            b.face = (px - s.x).signum();
        }
    }

    /// The animal is stroked or sniffed at: it answers, shows a heart and feels a little better.
    pub fn petted(&mut self, name: &str) {
        let Some(i) = self.index_of(name) else { return };
        let b = &mut self.birds[i];
        b.love = LOVE;
        b.health = (b.health + 3.0).min(100.0);
        self.sounds.push(b.voice());
        self.frame_t = 0.0;
    }

    /// The animal runs away from the visitor at screen column `px`; nothing while it already does.
    pub fn chased(&mut self, name: &str, px: f32) {
        let (Some(i), Some(s)) = (self.index_of(name), self.spot(name)) else { return };
        if self.birds[i].doing == Doing::Flap {
            return;
        }
        let away = if s.x < px { -1.0 } else { 1.0 };
        let (x0, x1, y0, y1) = self.walk_area();
        let y = self.rng.range(y0, y1);
        let far = self.rng.range(180.0, 320.0);
        let voice = self.rng.chance(0.5);
        let b = &mut self.birds[i];
        b.doing = Doing::Flap;
        b.left = 1.6;
        b.leaving = false;
        if let Some(o) = &mut b.out {
            o.run_to(o.x + away * far, o.y + (y - y0) * 6.0 - 20.0);
        } else {
            // With its back to the fence it doubles back past the visitor.
            let room = if away < 0.0 { b.x - x0 } else { x1 - b.x };
            let dir = if room < 10.0 { -away } else { away };
            b.goal = ((b.x + dir * 45.0).clamp(x0, x1), y);
            b.vz = 12.0;
        }
        if voice {
            self.sounds.push(b.voice());
        }
    }

    /// Whether the yard needs looking after: hungry animals, goods to pick up or droppings.
    pub fn needs_care(&self) -> bool {
        self.living().any(|b| b.hunger > 35.0) || !self.eggs.is_empty() || self.poop.len() > 6
    }

    /// The visitor feeds the animals, picks up what they gave and cleans the yard. Returns the
    /// coins earned.
    pub fn tended(&mut self) -> u32 {
        if self.living().any(|b| b.hunger > 20.0) {
            self.feed();
        }
        if !self.poop.is_empty() {
            self.poop.clear();
            self.sounds.push(Sfx::Sweep);
        }
        let earned = self.collect_eggs();
        self.coins += earned;
        self.changed = true;
        self.frame_t = 0.0;
        earned
    }
}
