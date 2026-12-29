use super::*;
use crate::farm::{visit::Spot, Errand};

/// Seconds between two visits the pet makes to the animals by itself.
const EVERY: (f32, f32) = (70.0, 180.0);
/// How near the pet has to come before an animal stops and waits for it, in half widths of both.
const NOTICE: f32 = 5.0;

/// How much of a riding pet, its legs, hangs below the back it sits on.
const SADDLE: f32 = 0.2;

/// The pet is on its way to, or busy with, the animals of a yard.
pub(crate) struct Visit {
    farm: usize,
    errand: Errand,
    /// Leaves the ground to get there: the yard stands higher or lower than the pet does.
    pub climbs: bool,
    /// The pet got there and did what it came for.
    done: bool,
}

impl App {
    pub(crate) fn sync_keeper(&mut self) {
        let keeper = (!self.cfg.no_pet()).then(|| (self.pet_name(), self.pet.human));
        for f in &mut self.farms {
            f.keeper.clone_from(&keeper);
        }
    }

    fn visit_spot(&self, farm: usize, errand: &Errand) -> Option<Spot> {
        match errand {
            e if e.animal().is_some() => e.animal().and_then(|n| self.farms[farm].spot(n)),
            _ => self.farms[farm].on.then(|| self.farms[farm].front()),
        }
    }

    /// On the part of the screen the pet can walk to.
    fn in_reach(&self, s: Spot) -> bool {
        let a = self.world.roam_area(self.pet.x as i32, self.pet.y as i32);
        s.x >= a.left as f32 && s.x <= a.right as f32 && s.y >= a.top as f32 && s.y <= a.bottom as f32 + 4.0
    }

    /// Sends the pet over to the animals; `asked` by the user, or its own idea.
    pub(crate) fn start_visit(&mut self, farm: usize, errand: Errand, asked: bool) {
        if self.cfg.no_pet() || self.hidden || self.pet.ground().is_none() || !self.pet.visible() {
            return;
        }
        let Some(s) = self.visit_spot(farm, &errand) else { return };
        if !self.in_reach(s) {
            if asked {
                self.tray.notify("MPets", &format!("{} ở màn hình khác, kéo {} lại gần rồi thử lại nhé.", self.farms[farm].title(), self.pet_name()));
            }
            return;
        }
        let level = self.pet.ground().is_some_and(|g| g.hwnd == 0) && (s.y - self.pet.y).abs() < self.pet.body_h() * 0.7;
        if !level && !asked && !self.cfg.roam {
            return;
        }
        let kind = visiting(&errand);
        if self.game.is_some() {
            self.stop_game();
        }
        self.pet.buddy = Some(buddy_at(s, 0.0));
        if asked {
            self.pet.noticed();
        }
        self.pet.start_social(Social::Visit(kind), &mut self.props, &mut self.mis);
        self.visit = Some(Visit { farm, errand, climbs: !level, done: false });
    }

    /// The pet was put down on an animal: it rides it, or picks it up when it is a small one.
    pub(crate) fn drop_on_animal(&mut self) -> bool {
        if self.cfg.no_pet() || self.game.is_some() || self.pet.manual {
            return false;
        }
        let (x, y) = (self.pet.x, self.pet.y);
        let Some((farm, name)) = self.farms.iter().enumerate().find_map(|(i, f)| Some((i, f.under(x, y)?))) else { return false };
        let errand = self.farms[farm].hands_on(name);
        self.begin_visit(farm, errand);
        true
    }

    /// An animal was let go of over the pet: it takes it for a walk, or in its arms.
    fn animal_on_pet(&mut self) {
        let dropped: Vec<_> = self.farms.iter_mut().enumerate().filter_map(|(i, f)| Some((i, f.dropped.take()?))).collect();
        let p = &self.pet;
        if self.cfg.no_pet() || self.game.is_some() || p.manual || p.ground().is_none() || !p.visible() {
            return;
        }
        let over = |c: (f32, f32)| (c.0 - p.x).abs() < p.half_w + 12.0 && c.1 > p.y - p.body_h() * 1.15 && c.1 < p.y + 12.0;
        let Some((farm, (name, _))) = dropped.into_iter().find(|d| over(d.1 .1)) else { return };
        let errand = if self.farms[farm].rideable(&name) { Errand::Walk(name) } else { Errand::Catch(name) };
        self.begin_visit(farm, errand);
    }

    /// Starts `errand` with the animal already at hand.
    fn begin_visit(&mut self, farm: usize, errand: Errand) {
        let Some(s) = self.visit_spot(farm, &errand) else { return };
        self.pet.buddy = Some(buddy_at(s, 0.0));
        // Off its ledge only when it has to be: put on an animal, or already free to roam.
        let climbs = self.pet.ground().is_none() || matches!(errand, Errand::Ride(_));
        self.pet.begin_there(visiting(&errand), climbs, &mut self.props, &mut self.mis);
        self.visit = Some(Visit { farm, errand, climbs, done: false });
    }

    /// Now and then the pet goes to see the animals by itself: a person strokes or looks after
    /// them, an animal sniffs at them or runs after them.
    fn visit_idea(&mut self, dt: f32) {
        self.visit_cd -= dt;
        if self.visit_cd > 0.0 {
            return;
        }
        self.visit_cd = 5.0;
        let p = &self.pet;
        let free = p.activity == Activity::None && p.ground().is_some() && p.calm() && !p.manual && !p.needs.hungry() && !p.brain.tired();
        if !free || self.bedtime() || self.game.is_some() || self.calm.is_some() || self.giant.is_some() || self.net.sync.meet.is_some() || self.fighting {
            return;
        }
        let near: Vec<(usize, String)> = (0..self.farms.len())
            .flat_map(|i| self.farms[i].awake().into_iter().map(move |n| (i, n)))
            .filter(|(i, n)| self.farms[*i].spot(n).is_some_and(|s| self.in_reach(s)))
            .collect();
        if near.is_empty() {
            return;
        }
        let k = [1.6, 1.0, 0.6][self.cfg.autonomy.min(2) as usize];
        self.visit_cd = self.rng.range(EVERY.0, EVERY.1) * k;
        let (farm, name) = near[(self.rng.next_u64() % near.len() as u64) as usize].clone();
        let big = self.farms[farm].rideable(&name);
        let errand = if self.pet.human && self.farms[farm].needs_care() && self.rng.chance(0.5) {
            Errand::Tend
        } else if self.rng.chance(0.4) {
            match big {
                true if self.pet.human && self.rng.chance(0.5) => Errand::Walk(name),
                true => Errand::Ride(name),
                false => Errand::Catch(name),
            }
        } else if self.rng.chance(if self.pet.human { 0.2 } else { 0.45 }) {
            Errand::Chase(name)
        } else {
            Errand::Pat(name)
        };
        self.start_visit(farm, errand, false);
    }

    /// Follows the pet's visit: the animal waits, answers or runs, and the pet sees where it is.
    pub(crate) fn visit_tick(&mut self, dt: f32) {
        self.animal_on_pet();
        self.lead = None;
        let Some(mut v) = self.visit.take() else {
            self.visit_idea(dt);
            return;
        };
        let Some(Social::Visit(_)) = self.pet.social() else {
            // Off the animal's back, down to where it stands.
            if let (Errand::Ride(_), true, Some(s)) = (&v.errand, v.done && self.pet.ground().is_some(), self.visit_spot(v.farm, &v.errand)) {
                self.pet.y = s.y;
            }
            return;
        };
        // Taken off its back, or picked up with the animal: that is the end of it.
        let lifted = self.pet.mode == Mode::Drag && matches!(v.errand, Errand::Ride(_) | Errand::Walk(_) | Errand::Catch(_));
        let Some(s) = self.visit_spot(v.farm, &v.errand).filter(|_| !lifted) else {
            // Gone to bed, sold or picked up by the user.
            self.pet.end_activity(&mut self.props, &mut self.mis);
            return;
        };
        self.pet.buddy = Some(buddy_at(s, self.pet.x));
        let gap = (s.x - self.pet.x).hypot(s.y - self.pet.y);
        let close = gap < (s.half_w + self.pet.half_w) * NOTICE;
        let there = self.pet.visit_there() && !v.done;
        let f = &mut self.farms[v.farm];
        let mut line = None;
        match &v.errand {
            Errand::Ride(n) | Errand::Walk(n) if !self.pet.visit_there() => {
                if close {
                    f.wait_for(n, self.pet.x);
                }
            }
            Errand::Ride(n) => {
                if let Some((x, y, up, face)) = f.ridden(n, self.pet.body_h()) {
                    v.climbs = true;
                    self.pet.roam = true;
                    self.pet.sit_on(x, y - up + self.pet.body_h() * SADDLE, face);
                }
                if there {
                    f.petted(n);
                    line = Some(pick(&mut self.rng, &["Đi nào {}!", "{} phi nước đại nào!", "Cưỡi {} thích quá!"]).replace("{}", n));
                }
            }
            Errand::Walk(n) => {
                let gap = (self.pet.half_w + s.half_w) * 1.25;
                let to = (self.pet.x - self.pet.facing * gap, self.pet.y);
                // It only sets off once the lead is taut, so turning round does not drag it along.
                let to = if (s.x - self.pet.x).hypot(s.y - self.pet.y) > gap * 1.1 || (s.x - self.pet.x).abs() < gap * 0.6 { to } else { (s.x, s.y) };
                if let Some(at) = f.led(n, to.0, to.1) {
                    self.lead = Some((self.pet.lead_point(), at));
                }
                if there {
                    f.petted(n);
                    line = Some(pick(&mut self.rng, &["{} ơi, đi dạo thôi!", "Đi chậm thôi {} nhé!", "Dắt {} đi hóng gió nào."]).replace("{}", n));
                }
            }
            Errand::Catch(n) => {
                if self.pet.carrying_animal() {
                    let (x, y) = self.pet.arms();
                    f.carried(n, x, y, self.pet.y, self.pet.facing);
                    if !v.done {
                        v.done = true;
                        f.petted(n);
                        line = Some(pick(&mut self.rng, &["Bắt được {} rồi!", "{} ngoan, để mình bế nào.", "Tóm được {} nhé!"]).replace("{}", n));
                    }
                } else if self.pet.catching() {
                    f.wait_for(n, self.pet.x);
                } else if close {
                    f.chased(n, self.pet.x);
                }
            }
            Errand::Pat(n) => {
                if close {
                    f.wait_for(n, self.pet.x);
                }
                if there {
                    f.petted(n);
                    line = Some(pick(&mut self.rng, &["{} ngoan quá!", "Chào {} nhé!", "{} hôm nay khỏe không?", "Để mình gãi đầu cho {} nào."]).replace("{}", n));
                }
            }
            Errand::Chase(n) => {
                if close {
                    f.chased(n, self.pet.x);
                }
                if there {
                    line = Some(pick(&mut self.rng, &["{} ơi, đứng lại!", "Bắt được {} rồi nhé!", "Chạy đi {} ơi!"]).replace("{}", n));
                }
            }
            Errand::Tend => {
                if there {
                    let earned = f.tended();
                    line = Some(if earned > 0 { format!("Cho ăn, dọn chuồng xong, bán được {earned} xu!") } else { "Cho ăn, dọn chuồng xong rồi!".into() });
                }
            }
        }
        v.done |= there && !matches!(v.errand, Errand::Catch(_));
        self.visit = Some(v);
        // Animals do not talk; their voice is heard instead.
        if let Some(l) = line.filter(|_| self.pet.human && self.cfg.talk > 0) {
            self.show_says(l);
        }
    }
}

fn visiting(e: &Errand) -> pet::Visiting {
    match e {
        Errand::Pat(_) => pet::Visiting::Pat,
        Errand::Chase(_) => pet::Visiting::Chase,
        Errand::Tend => pet::Visiting::Tend,
        Errand::Ride(_) => pet::Visiting::Ride,
        Errand::Walk(_) => pet::Visiting::Walk,
        Errand::Catch(_) => pet::Visiting::Catch,
    }
}

fn pick(rng: &mut Rng, lines: &[&'static str]) -> &'static str {
    lines[(rng.next_u64() % lines.len() as u64) as usize]
}

/// The animal at `s` as the pet's playmate.
fn buddy_at(s: Spot, px: f32) -> pet::Buddy {
    pet::Buddy { x: s.x, y: s.y, half_w: s.half_w, toy: None, facing: if px < s.x { -1.0 } else { 1.0 }, human: false, female: false, social: None }
}
