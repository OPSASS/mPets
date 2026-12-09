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
        let mut m = Mirror { ch, win, tag, human, state, x, y, last: None, pos: (i32::MIN, 0), shown: true, drag: None, giant: None, held, speech: crate::speech::Speech::new(self.win.dpi_scale()) };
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
        if !st.reaching {
            if let Some(g) = &mut m.giant {
                g.leave();
            }
        }
    }

    /// Something another pet did that shows here, from where it stands on our screen.
    pub(crate) fn mirror_effect(&mut self, from: u8, d: &[u8]) {
        let area = self.home_area();
        let hidden = self.hidden;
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
        if st == pet::Stunt::Throw {
            lan.effect(vec![FX_THROW]);
            return;
        }
        let Some(code) = trick_code(st) else { return };
        lan.effect(vec![FX_GIANT, code, (hold * 10.0).clamp(0.0, 255.0) as u8]);
        self.net.sync.stunt_end = Some(self.now() + hold as f64 + 1.5);
        self.net.sync.sent = None;
    }

    /// The trick shown on the other screens is over (or called off): the hand goes back there
    /// and our pet drops its pose here.
    pub(crate) fn end_sent_stunt(&mut self) {
        if self.net.sync.stunt_end.take().is_none() {
            return;
        }
        if let Some(lan) = &self.net.lan {
            lan.effect(vec![FX_LEAVE]);
        }
        self.pet.stunt_over();
        self.net.sync.sent = None;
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
        let area = self.home_area();
        let ease = 1.0 - (-dt * 14.0).exp();
        for m in self.net.sync.mirrors.values_mut() {
            if let (Some(s), None) = (m.state, m.drag) {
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

    /// The other pets need drawing often while they move or hold out a hand.
    pub(crate) fn mirrors_busy(&self) -> bool {
        let area = self.home_area();
        self.net.sync.mirrors.values().any(|m| {
            m.giant.is_some()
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
            let key: Key = if (s.key as usize) < KEY_COUNT { unsafe { std::mem::transmute::<u8, Key>(s.key) } } else { Key::Stand };
            let content = Content { key, view: m.ch.view_of(s.yaw), dirt: 0, parts: Vec::new(), sink: 0 };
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

