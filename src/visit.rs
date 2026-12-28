use super::*;
use crate::farm::{visit::Spot, Errand};

/// Seconds between two visits the pet makes to the animals by itself.
const EVERY: (f32, f32) = (70.0, 180.0);
/// How near the pet has to come before an animal stops and waits for it, in half widths of both.
const NOTICE: f32 = 5.0;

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
            Errand::Pat(n) | Errand::Chase(n) => self.farms[farm].spot(n),
            Errand::Tend => self.farms[farm].on.then(|| self.farms[farm].front()),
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
        let kind = match errand {
            Errand::Pat(_) => pet::Visiting::Pat,
            Errand::Chase(_) => pet::Visiting::Chase,
            Errand::Tend => pet::Visiting::Tend,
        };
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
        let errand = if self.pet.human && self.farms[farm].needs_care() && self.rng.chance(0.5) {
            Errand::Tend
        } else if self.rng.chance(if self.pet.human { 0.2 } else { 0.45 }) {
            Errand::Chase(name)
        } else {
            Errand::Pat(name)
        };
        self.start_visit(farm, errand, false);
    }

    /// Follows the pet's visit: the animal waits, answers or runs, and the pet sees where it is.
    pub(crate) fn visit_tick(&mut self, dt: f32) {
        let Some(mut v) = self.visit.take() else {
            self.visit_idea(dt);
            return;
        };
        let Some(Social::Visit(_)) = self.pet.social() else { return };
        let Some(s) = self.visit_spot(v.farm, &v.errand) else {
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
        v.done |= there;
        self.visit = Some(v);
        // Animals do not talk; their voice is heard instead.
        if let Some(l) = line.filter(|_| self.pet.human && self.cfg.talk > 0) {
            self.show_says(l);
        }
    }
}

fn pick(rng: &mut Rng, lines: &[&'static str]) -> &'static str {
    lines[(rng.next_u64() % lines.len() as u64) as usize]
}

/// The animal at `s` as the pet's playmate.
fn buddy_at(s: Spot, px: f32) -> pet::Buddy {
    pet::Buddy { x: s.x, y: s.y, half_w: s.half_w, toy: None, facing: if px < s.x { -1.0 } else { 1.0 }, human: false, female: false, social: None }
}
