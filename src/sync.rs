use super::*;
use crate::character::KEY_COUNT;
use crate::lan::{self, PetState};
use crate::nametag::NameTag;

/// Our pet's place goes out at most this often while it changes, and at least this often.
const SEND_EVERY: f64 = 0.08;
const KEEP_EVERY: f64 = 1.0;
/// A carried pet's place goes out at most this often.
const DRAG_EVERY: f64 = 0.04;
/// Effects our pet sends to the other screens: a giant hand (trick code, hold in tenths of a
/// second), a thrown poop, a hit (kick?), and the hand pulled back.
const FX_GIANT: u8 = 1;
const FX_THROW: u8 = 2;
const FX_HIT: u8 = 3;
const FX_LEAVE: u8 = 4;
/// What our pet held is dropped, thrown at this speed (logical px a second, i16 each).
const FX_DROP: u8 = 5;
/// A prank our pet plays on this member's screen (prank index after it), done there by our
/// pet's figure alone.
const FX_PRANK: u8 = 6;
/// A giant trick held out to one member only: our pet does not pose for it here.
const FX_GIFT: u8 = 7;
/// Our pet punched or kicked that member's pet: it is knocked away on its own screen.
const FX_KNOCK: u8 = 8;
const PRANK_WHAT: [&str; 5] = ["nghịch chuột", "phá màn hình", "đuổi chuột", "che màn hình", "ném phân vào"];
/// Seconds a pet's figure runs after the cursor, and carries it at most.
const CHASE_TIME: f32 = 6.0;
const CARRY_TIME: f32 = 5.0;
/// Trick code of the bouquet (the hand gestures go by their index in `Stunt::GESTURES`).
const FLOWERS: u8 = 100;
/// Drag phases (see `lan::Event::Drag`).
const PICK: u8 = 0;
const MOVE: u8 = 1;
const DROP: u8 = 2;

/// A pet of another computer in the room, shown here where and as its owner sees it.
pub(crate) struct Mirror {
    ch: Character,
    win: PetWindow,
    tag: NameTag,
    human: bool,
    state: Option<PetState>,
    /// Feet on screen, eased toward where the state puts them.
    x: f32,
    y: f32,
    last: Option<Content>,
    pos: (i32, i32),
    shown: bool,
    /// Carried by our user: cursor minus feet, and when its place last went out.
    drag: Option<((f32, f32), f64)>,
    giant: Option<giant::Giant>,
    /// The copy of what it picked up, held here in its hands.
    held: Option<u32>,
    /// Its own speech bubble: its user's chat and its lines while we steer it.
    speech: crate::speech::Speech,
    /// A prank it plays here on its own, away from where its owner's screen puts it.
    act: Option<Act>,
    /// Its giant hand is a prank played here: it stays until its time is up.
    own_giant: bool,
}

/// A pet's figure after our cursor: running after it, or carrying it around.
struct Act {
    carry: bool,
    t: f32,
    holding: bool,
    dir: f32,
    /// Where the cursor was put last, to tell when our user pulls it back.
    set: Option<(f32, f32)>,
    clock: f32,
    /// Done: walking back to where its owner's screen has it.
    back: bool,
    /// Moving mostly up or down (shown leaping).
    up: bool,
}

/// Keeping our pet and the room's other pets in step on every screen.
#[derive(Default)]
pub(crate) struct Sync {
    pub mirrors: HashMap<u8, Mirror>,
    /// Members our look went to.
    looked: Vec<u8>,
    /// Last state sent and when.
    sent: Option<(PetState, f64)>,
    /// Our pet's giant hand, out on the other screens, is due back then; its pose here ends
    /// with it.
    pub stunt_end: Option<f64>,
    /// What our pet holds, as last shown to the room.
    held_sent: Option<u32>,
    /// The next trick is for this member only (asked for at that time).
    pub stunt_to: Option<(u8, f64)>,
    /// Who the trick out now was shown to (0 = everyone).
    stunt_shown: u8,
}

fn trick_code(st: pet::Stunt) -> Option<u8> {
    if st == pet::Stunt::Flowers {
        return Some(FLOWERS);
    }
    pet::Stunt::GESTURES.iter().position(|g| *g == st).map(|i| i as u8)
}

fn trick_of(code: u8) -> Option<pet::Stunt> {
    if code == FLOWERS {
        return Some(pet::Stunt::Flowers);
    }
    pet::Stunt::GESTURES.get(code as usize).copied()
}

/// Where a pet of another computer holds what it picked up: in front, at chest height.
fn mirror_hands(m: &Mirror) -> (f32, f32) {
    let (bw, bh) = m.ch.body_px();
    let dir = if m.state.is_some_and(|s| s.yaw.cos() < 0.0) { -1.0 } else { 1.0 };
    (m.x + dir * bw * 0.3, m.y - bh * 0.25)
}

fn unit(area: RECT, p: (f32, f32)) -> (f32, f32) {
    let (w, h) = ((area.right - area.left).max(1) as f32, (area.bottom - area.top).max(1) as f32);
    (((p.0 - area.left as f32) / w).clamp(0.0, 1.0), ((p.1 - area.top as f32) / h).clamp(0.0, 1.0))
}

fn place(area: RECT, u: (f32, f32)) -> (f32, f32) {
    let (w, h) = ((area.right - area.left) as f32, (area.bottom - area.top) as f32);
    (area.left as f32 + u.0 * w, area.top as f32 + u.1 * h)
}

impl App {
    /// Pictures of member `id`'s pet in poses `keys`, fitted in a `px` box.
    pub(crate) fn mirror_minis(&self, id: u8, keys: &[crate::character::Key], px: usize) -> Option<Vec<(usize, usize, Vec<u32>)>> {
        let m = self.net.sync.mirrors.get(&id)?;
        Some(keys.iter().map(|&k| m.ch.mini(k, px)).collect())
    }

    /// Pets of other computers are shown here: what our pet does on screen lands on theirs.
    pub(crate) fn synced(&self) -> bool {
        !self.net.sync.mirrors.is_empty()
    }

    /// Where the room's other pets are shown: the main screen's work area.
    fn home_area(&self) -> RECT {
        self.world.monitor_at(0, 0).map_or(self.world.virt, |m| m.work)
    }

    /// Our pet's work area.
    fn own_area(&self) -> RECT {
        self.world.monitor_at(self.pet.x as i32, self.pet.y as i32 - 1).map_or(self.world.virt, |m| m.work)
    }

    /// The frame our pet shows here: holding out a limb that is only drawn on the other
    /// screens, it waves instead.
    pub(crate) fn local_key(&self, k: Key) -> Key {
        if !matches!(k, Key::Reach | Key::Leg) || self.giant.is_some() || self.net.sync.stunt_end.is_none() {
            return k;
        }
        if !self.pet.human {
            return Key::Paw;
        }
        if (self.now() * 3.0) as u64 % 2 == 0 { Key::Wave0 } else { Key::Wave1 }
    }

    /// Our look goes to members who have not had it, and pets that left are taken away.
    pub(crate) fn sync_members(&mut self, ids: &[u8], me: u8) {
        let s = &mut self.net.sync;
        for (_, m) in s.mirrors.extract_if(|id, _| !ids.contains(id)) {
            if let Some(h) = m.held {
                self.mis.discard(h);
            }
        }
        s.looked.retain(|id| ids.contains(id));
        let new: Vec<u8> = ids.iter().copied().filter(|id| *id != me && !s.looked.contains(id)).collect();
        if new.is_empty() {
            return;
        }
        s.looked.extend(&new);
        s.sent = None;
        let look = self.my_look().encode();
        if let Some(lan) = &self.net.lan {
            for id in new {
                lan.look(id, look.clone());
            }
        }
    }

    /// Our pet changed: everyone gets its new look.
    pub(crate) fn sync_look_all(&mut self) {
        let Some(lan) = &self.net.lan else { return };
        if lan.me == 0 {
            return;
        }
        lan.look(0, self.my_look().encode());
        self.net.sync.sent = None;
    }

    pub(crate) fn mirror_look(&mut self, from: u8, look: &[u8]) {
        let Some(l) = lan::Look::decode(look) else { return };
        let (ch, kind) = self.visitor_character(&l);
        let who = self.lan_name(from);
        let (w, h) = ch.window_size();
        let mut win = PetWindow::create(WinKind::Pet);
        win.resize(w as i32, h as i32);
        let human = matches!(kind, Companion::Person { .. });
        let old = self.net.sync.mirrors.remove(&from);
        let (x, y, state, held) = old.as_ref().map_or((0.0, 0.0, None, None), |m| (m.x, m.y, m.state, m.held));
        let tag = NameTag::new(&who, 0x8E6BD9, self.win.dpi_scale());
        let mut m = Mirror { ch, win, tag, human, state, x, y, last: None, pos: (i32::MIN, 0), shown: true, drag: None, giant: None, held, speech: crate::speech::Speech::new(self.win.dpi_scale()), act: None, own_giant: false };
        m.win.set_visible(false);
        m.tag.show(false);
        m.shown = false;
        if old.is_none() {
            self.pet_says(format!("{who} đã có mặt trên màn hình!"));
        }
        self.net.sync.mirrors.insert(from, m);
    }

    /// Shows `text` in a bubble over the pet of member `id` when it is on screen here; false
    /// when it is not (the caller shows it some other way).
    pub(crate) fn mirror_says(&mut self, id: u8, text: &str) -> bool {
        match self.net.sync.mirrors.get_mut(&id) {
            Some(m) if m.shown && !self.hidden => {
                m.speech.say(text);
                true
            }
            _ => false,
        }
    }

    /// Shows another name over pet `id` (a nickname given here).
    pub(crate) fn rename_mirror(&mut self, id: u8, name: &str) {
        let k = self.win.dpi_scale();
        if let Some(m) = self.net.sync.mirrors.get_mut(&id) {
            m.tag = NameTag::new(name, 0x8E6BD9, k);
            m.tag.show(m.shown);
        }
    }

    pub(crate) fn mirror_state(&mut self, from: u8, st: PetState) {
        let area = self.home_area();
        let Some(m) = self.net.sync.mirrors.get_mut(&from) else { return };
        let first = m.state.is_none();
        m.state = Some(st);
        if first {
            (m.x, m.y) = place(area, st.at);
        }
        if !st.reaching && !m.own_giant {
            if let Some(g) = &mut m.giant {
                g.leave();
            }
        }
    }

    /// Something another pet did that shows here, from where it stands on our screen.
    pub(crate) fn mirror_effect(&mut self, from: u8, d: &[u8]) {
        let area = self.home_area();
        let hidden = self.hidden;
        let who = self.lan_name(from);
        let Some(m) = self.net.sync.mirrors.get_mut(&from) else { return };
        if d.first() == Some(&FX_DROP) {
            if let Some(id) = m.held.take() {
                let v = |i: usize| d.get(i..i + 2).map_or(0.0, |b| i16::from_le_bytes([b[0], b[1]]) as f32);
                let k = self.win.dpi_scale();
                self.mis.keep(id);
                self.mis.release(id, v(1) * k, v(3) * k);
            }
            return;
        }
        if d.first() == Some(&FX_KNOCK) {
            // Our own pet takes the hit, whatever shows of theirs here.
            let kick = d.get(1) == Some(&1);
            let dir = if d.get(2) == Some(&1) { 1.0 } else { -1.0 };
            if !hidden && self.pet.visible() {
                self.pet.knocked(dir, &mut self.props, &mut self.mis);
                self.show_emote(crate::scene::Emote::Angry);
                self.show_says(format!("Pet của {who} {} pet của bạn văng đi!", if kick { "đá" } else { "đấm" }));
            }
            return;
        }
        if hidden || !m.shown {
            return;
        }
        let mid = (area.left + area.right) as f32 / 2.0;
        let toward = if m.x < mid { 1.0 } else { -1.0 };
        match d.first().copied() {
            Some(FX_GIANT) => {
                let (Some(st), Some(&hold)) = (d.get(1).and_then(|c| trick_of(*c)), d.get(2)) else { return };
                m.giant = Some(make_giant(&m.ch, m.human, st, (m.x, m.y), toward, area, hold as f32 / 10.0));
                // The pet stays in front of its own arm.
                m.win.keep_on_top();
            }
            Some(FX_GIFT) => {
                let (Some(st), Some(&hold)) = (d.get(1).and_then(|c| trick_of(*c)), d.get(2)) else { return };
                m.giant = Some(make_giant(&m.ch, m.human, st, (m.x, m.y), toward, area, hold as f32 / 10.0));
                m.own_giant = true;
                m.win.keep_on_top();
            }
            Some(FX_LEAVE) => {
                if let Some(g) = &mut m.giant {
                    g.leave();
                }
            }
            Some(FX_THROW) => {
                if self.splats.len() >= MAX_SPLATS {
                    return;
                }
                let shoulder = stunt_shoulder(&m.ch, m.human, pet::Stunt::Throw, (m.x, m.y), toward);
                let (aw, ah) = ((area.right - area.left) as f32, (area.bottom - area.top) as f32);
                let to = (mid + toward * aw * self.rng.range(-0.15, 0.35), area.top as f32 + ah * self.rng.range(0.2, 0.6));
                self.splats.push(giant::Splat::new(area, shoulder, to));
                self.sound.play(Sfx::Drop);
            }
            Some(FX_PRANK) => {
                let i = d.get(1).copied().unwrap_or(0);
                let (_, bh) = m.ch.body_px();
                match i {
                    0 | 2 => m.act = Some(Act { carry: i == 0, t: if i == 0 { CARRY_TIME * 2.0 } else { CHASE_TIME }, holding: false, dir: toward, set: None, clock: 0.0, back: false, up: false }),
                    3 => {
                        m.giant = Some(make_giant(&m.ch, m.human, pet::Stunt::Cover, (m.x, m.y), toward, area, pet::STUNT_HOLD_USER));
                        m.own_giant = true;
                        m.win.keep_on_top();
                    }
                    4 => {
                        if self.splats.len() < MAX_SPLATS {
                            let shoulder = stunt_shoulder(&m.ch, m.human, pet::Stunt::Throw, (m.x, m.y), toward);
                            let (aw, ah) = ((area.right - area.left) as f32, (area.bottom - area.top) as f32);
                            let to = (mid + toward * aw * self.rng.range(-0.15, 0.35), area.top as f32 + ah * self.rng.range(0.2, 0.6));
                            self.splats.push(giant::Splat::new(area, shoulder, to));
                            self.sound.play(Sfx::Drop);
                        }
                    }
                    _ => {
                        // Breaks the screen: cracks where it hits and a glitch across it.
                        let (aw, ah) = ((area.right - area.left) as f32, (area.bottom - area.top) as f32);
                        let size = (bh * 2.4).clamp(140.0, 340.0);
                        for _ in 0..2 {
                            let at = (mid + toward * aw * self.rng.range(-0.1, 0.35), area.top as f32 + ah * self.rng.range(0.2, 0.7));
                            if self.cracks.len() >= crate::control::MAX_CRACKS {
                                self.cracks.remove(0);
                            }
                            self.cracks.push(giant::Crack::new(at, size, self.rng.next_u64()));
                        }
                        let x = mid + toward * aw * 0.2;
                        let full = self.world.monitor_at(x as i32, area.top + 1).map_or(self.world.virt, |m| m.full);
                        self.glitch = Some(giant::Glitch::new(x, full, self.rng.next_u64()));
                        self.sound.play(Sfx::Drop);
                    }
                }
                let what = PRANK_WHAT.get(i as usize).copied().unwrap_or("phá");
                self.show_says(format!("Pet của {who} sang {what} bạn nè!"));
            }
            Some(FX_HIT) => {
                let kick = d.get(1) == Some(&1);
                let (bw, bh) = m.ch.body_px();
                let dir = if m.state.is_some_and(|s| s.yaw.cos() < 0.0) { -1.0 } else { 1.0 };
                let hit = (m.x + dir * (bw / 2.0 + 6.0), m.y - bh * if kick { 0.25 } else { 0.6 });
                let Some(x) = self.edge_near(hit, dir) else { return };
                let size = (bh * 2.4).clamp(140.0, 340.0);
                if self.cracks.len() >= crate::control::MAX_CRACKS {
                    self.cracks.remove(0);
                }
                self.cracks.push(giant::Crack::new((x, hit.1), size, self.rng.next_u64()));
                if kick {
                    let full = self.world.monitor_at(x as i32, hit.1 as i32).map_or(self.world.virt, |m| m.full);
                    self.glitch = Some(giant::Glitch::new(x, full, self.rng.next_u64()));
                }
                self.sound.play(Sfx::Drop);
            }
            _ => {}
        }
    }

    /// Another pet picked up a bit of its screen: a copy of it goes into its hands here.
    pub(crate) fn mirror_held(&mut self, from: u8, w: usize, h: usize, boxy: bool, px: Vec<u32>) {
        let Some(m) = self.net.sync.mirrors.get_mut(&from) else { return };
        if let Some(old) = m.held.take() {
            self.mis.discard(old);
        }
        if self.hidden || !m.shown {
            return;
        }
        let (x, y) = mirror_hands(m);
        let el = mischief::Element::floating(x as i32 - w as i32 / 2, y as i32 - h as i32, w, h, px, boxy);
        let id = self.mis.add(el);
        self.mis.pick(id);
        self.mis.hold_at(id, x, y);
        m.held = Some(id);
    }

    /// What our pet picks up shows in its hands on the other screens, and goes down there
    /// when it lets go.
    fn sync_held(&mut self) {
        let held = self.pet.held.filter(|&id| self.mis.state(id) == Some(mischief::GrabState::Held));
        if held == self.net.sync.held_sent {
            return;
        }
        let Some(lan) = &self.net.lan else { return };
        if let Some(old) = self.net.sync.held_sent {
            let k = self.win.dpi_scale().max(0.1);
            let (vx, vy) = self.mis.velocity(old);
            let mut d = vec![FX_DROP];
            for v in [vx / k, vy / k] {
                d.extend_from_slice(&(v.clamp(-32000.0, 32000.0) as i16).to_le_bytes());
            }
            lan.effect(d);
        }
        if let Some(e) = held.and_then(|id| self.mis.element(id)) {
            lan.held(e.w, e.h, e.boxy, &e.sprite);
        }
        self.net.sync.held_sent = held;
    }

    /// Our pet's trick shows on the other screens; here it holds the pose until the hand is
    /// due back.
    pub(crate) fn send_stunt(&mut self, st: pet::Stunt, hold: f32) {
        let Some(lan) = &self.net.lan else { return };
        let now = self.now();
        let to = self.net.sync.stunt_to.take().filter(|t| now - t.1 < 5.0).map_or(0, |t| t.0);
        if st == pet::Stunt::Throw {
            lan.effect_to(to, vec![FX_THROW]);
            return;
        }
        let Some(code) = trick_code(st) else { return };
        lan.effect_to(to, vec![FX_GIANT, code, (hold * 10.0).clamp(0.0, 255.0) as u8]);
        self.net.sync.stunt_shown = to;
        self.net.sync.stunt_end = Some(now + hold as f64 + 1.5);
        self.net.sync.sent = None;
    }

    /// The trick shown on the other screens is over (or called off): the hand goes back there
    /// and our pet drops its pose here.
    pub(crate) fn end_sent_stunt(&mut self) {
        if self.net.sync.stunt_end.take().is_none() {
            return;
        }
        if let Some(lan) = &self.net.lan {
            lan.effect_to(self.net.sync.stunt_shown, vec![FX_LEAVE]);
        }
        self.pet.stunt_over();
        self.net.sync.sent = None;
    }

    /// Holds out giant trick `st` on member `to`'s screen only, from our pet's figure there.
    pub(crate) fn send_gift(&self, to: u8, st: pet::Stunt) {
        let (Some(lan), Some(code)) = (&self.net.lan, trick_code(st)) else { return };
        lan.effect_to(to, vec![FX_GIFT, code, (pet::STUNT_HOLD_USER * 10.0) as u8]);
    }

    /// Plays prank `i` on member `to`'s screen with our pet's figure there.
    pub(crate) fn send_prank(&self, to: u8, i: u8) {
        if let Some(lan) = &self.net.lan {
            lan.effect_to(to, vec![FX_PRANK, i]);
        }
    }

    /// The member whose pet stands right in front of ours here (facing `dir`), in reach of a hit.
    pub(crate) fn mirror_in_reach(&self, dir: f32, reach: f32) -> Option<u8> {
        let (bw, bh) = self.ch.body_px();
        let (x, y) = (self.pet.x, self.pet.y);
        self.net
            .sync
            .mirrors
            .iter()
            .filter(|(_, m)| m.shown && m.state.is_some() && m.act.is_none())
            .map(|(id, m)| (*id, (m.x - x) * dir, (m.y - y).abs()))
            .filter(|(_, gap, dy)| *gap > -bw * 0.2 && *gap < bw * 1.2 + reach && *dy < bh)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(id, _, _)| id)
    }

    /// Knocks member `to`'s pet away from ours on their screen.
    pub(crate) fn send_knock(&self, to: u8, dir: f32, kick: bool) {
        if let Some(lan) = &self.net.lan {
            lan.effect_to(to, vec![FX_KNOCK, kick as u8, (dir > 0.0) as u8]);
        }
    }

    pub(crate) fn send_hit(&self, kick: bool) {
        if let Some(lan) = &self.net.lan {
            lan.effect(vec![FX_HIT, kick as u8]);
        }
    }

    /// Sends our pet's place and pose when they change, eases the other pets toward theirs and
    /// moves their giant hands along.
    pub(crate) fn sync_tick(&mut self, dt: f32) {
        if self.net.lan.as_ref().is_none_or(|l| l.me == 0) {
            for (_, m) in self.net.sync.mirrors.drain() {
                if let Some(h) = m.held {
                    self.mis.discard(h);
                }
            }
            self.net.sync.held_sent = None;
            return;
        }
        let now = self.now();
        let st = PetState {
            at: unit(self.own_area(), (self.pet.x, self.pet.y)),
            key: self.pet.key() as u8,
            yaw: self.pet.yaw,
            visible: self.pet.visible() && !self.hidden,
            reaching: self.net.sync.stunt_end.is_some(),
        };
        let due = match self.net.sync.sent {
            None => true,
            Some((last, t)) => now - t > KEEP_EVERY || (last != st && now - t > SEND_EVERY),
        };
        if due {
            if let Some(lan) = &self.net.lan {
                lan.state(&st);
            }
            self.net.sync.sent = Some((st, now));
        }
        self.sync_held();
        self.greet_tick(now);
        let area = self.home_area();
        let ease = 1.0 - (-dt * 14.0).exp();
        let k = self.win.dpi_scale();
        for m in self.net.sync.mirrors.values_mut() {
            if m.act.is_some() && (m.drag.is_some() || !m.shown) {
                m.act = None;
            }
            if let Some(a) = &mut m.act {
                let (bw, bh) = m.ch.body_px();
                let c = win::cursor();
                let (l, r) = (area.left as f32 + bw / 2.0, area.right as f32 - bw / 2.0);
                let (top, floor) = (area.top as f32 + bh, area.bottom as f32);
                let home = m.state.map(|s| place(area, s.at)).unwrap_or((m.x, m.y));
                let step = 320.0 * k * dt;
                a.t -= dt;
                a.clock += dt;
                // Heads for: back where its owner's screen has it, the cursor, or around with it.
                let goal = if a.t <= 0.0 && !a.back {
                    a.back = true;
                    home
                } else if a.back {
                    home
                } else if a.holding {
                    let hand = (m.x + a.dir * bw * 0.3, m.y - bh * 0.25);
                    if a.set.is_some_and(|p| (p.0 - c.0).abs() + (p.1 - c.1).abs() > 60.0 * k) {
                        // Our user pulled the cursor away: it lets go and goes back.
                        a.back = true;
                        home
                    } else {
                        win::set_cursor_pos(hand.0, hand.1);
                        a.set = Some(hand);
                        if m.x <= l + 1.0 || m.x >= r - 1.0 {
                            a.dir = -a.dir;
                        }
                        (m.x + a.dir * 200.0, floor.min(home.1))
                    }
                } else {
                    (c.0, c.1 + bh * 0.45)
                };
                let (dx, dy) = (goal.0 - m.x, goal.1 - m.y);
                let dist = dx.hypot(dy);
                if dist > 0.5 {
                    let f = (step / dist).min(1.0);
                    m.x = (m.x + dx * f).clamp(l, r);
                    m.y = (m.y + dy * f).clamp(top, floor);
                }
                if dx.abs() > 1.0 {
                    a.dir = dx.signum();
                }
                a.up = dy.abs() > dx.abs() * 0.5 && dist > bh * 0.3;
                if a.back {
                    if dist < 3.0 {
                        m.act = None;
                    }
                } else if !a.holding && dist < bw * 0.5 {
                    if a.carry {
                        a.holding = true;
                        a.t = CARRY_TIME;
                        a.dir = if m.x < (l + r) / 2.0 { 1.0 } else { -1.0 };
                    } else {
                        // Bats the cursor away, and runs after it again.
                        let to = (c.0 + a.dir * 140.0 * k).clamp(area.left as f32 + 4.0, area.right as f32 - 4.0);
                        let up = if a.clock as u32 % 2 == 0 { -60.0 } else { 40.0 };
                        win::set_cursor_pos(to, (c.1 + up * k).clamp(area.top as f32 + 4.0, area.bottom as f32 - 4.0));
                    }
                }
            } else if let (Some(s), None) = (m.state, m.drag) {
                let (tx, ty) = place(area, s.at);
                if (tx - m.x).abs() + (ty - m.y).abs() > 600.0 {
                    (m.x, m.y) = (tx, ty);
                } else {
                    m.x += (tx - m.x) * ease;
                    m.y += (ty - m.y) * ease;
                }
            }
            if m.giant.as_mut().is_some_and(|g| !g.tick(dt)) {
                m.giant = None;
                m.own_giant = false;
            }
            m.speech.update(dt);
            if let Some(id) = m.held {
                if self.mis.state(id) == Some(mischief::GrabState::Held) {
                    let (x, y) = mirror_hands(m);
                    self.mis.hold_at(id, x, y);
                } else {
                    m.held = None;
                }
            }
        }
    }

    /// Our pet walks over to the pet of the member in `net.greet` and waves, once it shows here.
    fn greet_tick(&mut self, now: f64) {
        let Some((id, until, started)) = self.net.greet else { return };
        if now > until {
            self.net.greet = None;
            return;
        }
        let Some(m) = self.net.sync.mirrors.get(&id).filter(|m| m.shown && m.act.is_none()) else { return };
        let Some(s) = m.state else { return };
        let buddy = pet::Buddy { x: m.x, y: m.y, half_w: m.ch.body_px().0 / 2.0, toy: None, facing: if s.yaw.cos() < 0.0 { -1.0 } else { 1.0 }, human: m.human, female: false, social: Some(pet::Social::Wave) };
        if started {
            if self.pet.social() == Some(pet::Social::Wave) {
                self.pet.buddy = Some(buddy);
            } else {
                self.net.greet = None;
            }
        } else if self.pet.activity == pet::Activity::None && self.pet.ground().is_some() && self.pet.calm() && !self.pet.manual && !self.hidden {
            self.pet.buddy = Some(buddy);
            self.pet.start_social(pet::Social::Wave, &mut self.props, &mut self.mis);
            self.net.greet = Some((id, until.max(now + 10.0), true));
            let who = self.lan_name(id);
            self.pet_says(format!("Chào {who}!"));
        }
    }

    /// The other pets need drawing often while they move or hold out a hand.
    pub(crate) fn mirrors_busy(&self) -> bool {
        let area = self.home_area();
        self.net.sync.mirrors.values().any(|m| {
            m.act.is_some()
                || m.giant.is_some()
                || m.speech.active()
                || m.state.is_some_and(|s| {
                    let (tx, ty) = place(area, s.at);
                    (tx - m.x).abs() + (ty - m.y).abs() > 0.5
                })
        })
    }

    pub(crate) fn hide_mirrors(&mut self) {
        let k = self.win.dpi_scale();
        for m in self.net.sync.mirrors.values_mut() {
            m.speech = crate::speech::Speech::new(k);
            m.win.set_visible(false);
            m.tag.show(false);
            m.shown = false;
            m.last = None;
        }
    }

    pub(crate) fn render_mirrors(&mut self) {
        let hidden = self.hidden;
        let k = self.win.dpi_scale();
        let area = self.home_area();
        for m in self.net.sync.mirrors.values_mut() {
            let visible = !hidden && m.state.is_some_and(|s| s.visible);
            if visible != m.shown {
                m.shown = visible;
                m.win.set_visible(visible);
                m.tag.show(visible);
                m.last = None;
                if !visible {
                    m.speech = crate::speech::Speech::new(k);
                }
            }
            let Some(s) = m.state.filter(|_| visible) else { continue };
            let mut key: Key = if (s.key as usize) < KEY_COUNT { unsafe { std::mem::transmute::<u8, Key>(s.key) } } else { Key::Stand };
            let mut yaw = s.yaw;
            if let Some(a) = &m.act {
                key = if a.up { Key::Air } else { [Key::Walk0, Key::Walk1, Key::Walk2, Key::Walk3][(a.clock * 10.0) as usize % 4] };
                yaw = if a.dir < 0.0 { std::f32::consts::PI - 0.3 } else { 0.3 };
            }
            let content = Content { key, view: m.ch.view_of(yaw), dirt: 0, parts: Vec::new(), sink: 0 };
            let pos = (m.x.round() as i32 - m.win.w / 2, m.y.round() as i32 - m.win.h);
            if m.last.as_ref() != Some(&content) {
                let (w, h) = (m.win.w as usize, m.win.h as usize);
                let buf = m.win.buffer();
                m.ch.compose(buf, w, h, content.key, content.view, &content.parts, 0);
                m.win.present(pos.0, pos.1);
                m.last = Some(content);
                m.pos = pos;
            } else if pos != m.pos {
                m.win.move_to(pos.0, pos.1);
                m.pos = pos;
            }
            let (bw, bh) = m.ch.body_px();
            m.tag.place(m.x, m.y - bh - 6.0);
            if m.speech.active() {
                // Above the name tag.
                m.speech.layout((m.x, m.y - bh - 26.0 * k), bw / 2.0, area);
            }
        }
    }

    /// Our user carries another pet here: it moves on its owner's screen too.
    pub(crate) fn mirror_event(&mut self, ev: &Ev, c: (f32, f32), now: f64) -> bool {
        let Some((&id, _)) = self.net.sync.mirrors.iter().find(|(_, m)| m.win.hwnd as usize == ev.hwnd) else { return false };
        let area = self.home_area();
        let Some(lan) = &self.net.lan else { return true };
        let Some(m) = self.net.sync.mirrors.get_mut(&id) else { return true };
        match ev.kind {
            EvKind::LDown => {
                m.drag = Some(((c.0 - m.x, c.1 - m.y), now));
                lan.drag(id, PICK, unit(area, (m.x, m.y)));
            }
            EvKind::Move => {
                if let Some((off, t)) = m.drag {
                    let (l, r) = (area.left as f32, area.right as f32);
                    let (top, b) = (area.top as f32 + m.ch.body_px().1, area.bottom as f32);
                    m.x = (c.0 - off.0).clamp(l, r);
                    m.y = (c.1 - off.1).clamp(top.min(b), b);
                    if now - t > DRAG_EVERY {
                        lan.drag(id, MOVE, unit(area, (m.x, m.y)));
                        m.drag = Some((off, now));
                    }
                }
            }
            EvKind::LUp | EvKind::CaptureLost => {
                if m.drag.take().is_some() {
                    lan.drag(id, DROP, unit(area, (m.x, m.y)));
                }
            }
            _ => {}
        }
        true
    }

    /// Someone carries our pet on their screen: it is picked up, moved and dropped here too.
    pub(crate) fn carried(&mut self, _from: u8, phase: u8, at: (f32, f32), now: f64) {
        let area = self.own_area();
        let p = place(area, at);
        match phase {
            PICK => self.pet.press((self.pet.x, self.pet.y)),
            MOVE => {
                self.pet.drag_move(p, now, area);
            }
            DROP => {
                self.pet.drag_move(p, now, area);
                self.pet.release(p, now, &self.world, &mut self.props, &mut self.mis, &mut self.rng);
                if self.pet.mode == Mode::Air {
                    self.world.refresh();
                }
            }
            _ => {}
        }
    }
}

