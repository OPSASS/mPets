use super::*;
use crate::bubble::{self, Bar};
use crate::lan::{self, Event, Finder, Lan, Member, ORDER_HEART, ORDER_PET};
use crate::cinema::Cinema;
use crate::nametag::NameTag;

/// Menu ids for the LAN menu: `LAN0 + member * PER + action`; member 0 means everyone.
const LAN0: u32 = 300;
const PER: u32 = 40;
const A_CHAT: u32 = 0;
const A_PET: u32 = 1;
const A_HEART: u32 = 2;
const A_VISIT: u32 = 3;
const A_RPS: u32 = 4;
const A_KICK: u32 = 7;
const A_CONTROL: u32 = 8;
const A_EMOTE: u32 = 20;
pub(crate) const LAN_ROOM: u32 = 760;
const LAN_LEAVE: u32 = 761;
const LAN_HOME: u32 = 763;
const LAN_AUTO: u32 = 764;
const LAN_MANUAL: u32 = 765;
pub(crate) const LAN_CREATE: u32 = 766;
pub(crate) const LAN_QUICK: u32 = 767;
const LAN_MENU: u32 = 768;
pub(crate) const LAN_LAST: u32 = 769;

/// Orders `ORDER_EMOTE + i` show emote `i` on the other pet.
const ORDER_EMOTE: lan::Order = 2000;
/// What other users may make our pet do; nothing else is ever run from the network.
const REMOTE: [(u32, &str); 7] = [
    (cmd::FEED, "Cho ăn"),
    (cmd::BATH, "Tắm"),
    (cmd::SLEEP, "Đi ngủ"),
    (cmd::THROW_BALL, "Ném bóng"),
    (cmd::SIT, "Ngồi"),
    (cmd::LIE, "Nằm"),
    (cmd::PRAISE, "Khen"),
];
const RPS: [&str; 3] = ["Búa", "Kéo", "Bao"];
/// How long a pet stays when it visits another computer.
const VISIT_SECS: f64 = 120.0;
/// Sites a shared video opens from without asking.
const VIDEO_SITES: [&str; 8] = ["youtube.com", "youtu.be", "tiktok.com", "vimeo.com", "facebook.com", "fb.watch", "dailymotion.com", "twitch.tv"];

/// A pet from another computer staying on this screen for a while (shown as the friend pet).
pub(crate) struct Visitor {
    from: u8,
    until: f64,
    tag: NameTag,
}

/// LAN room state kept by the app.
#[derive(Default)]
pub(crate) struct Net {
    pub lan: Option<Lan>,
    status_t: f32,
    /// Where typed messages go while the chat bubble is open for a LAN message (0 = everyone).
    pub chat_to: Option<u8>,
    pub visitor: Option<Visitor>,
    /// Our pet is over at this member's screen until this time.
    pub away: Option<(u8, f64)>,
    /// A video to open at this time.
    movie: Option<(String, f64)>,
    /// Rate limit for affection coming in over the network.
    heart_t: f64,
    /// Member ids at the last update, to tell who came and went.
    seen: Vec<u8>,
    /// Listens for rooms on the network while the pet menu offers to join one.
    finder: Option<(Finder, f64)>,
    /// Quick join with a PIN only: the PIN, rooms already tried, give-up time, last error.
    join_try: Option<(String, Vec<std::net::SocketAddr>, f64, Option<String>)>,
    /// This computer's address while hosting.
    ip: Option<String>,
    /// The movie theater on screen, if a video is playing.
    pub cinema: Option<Cinema>,
}

fn host_of(url: &str) -> Option<String> {
    let rest = url.strip_prefix("https://").or_else(|| url.strip_prefix("http://"))?;
    let host = rest.split(['/', '?', '#']).next()?.split(':').next()?.to_ascii_lowercase();
    (!host.is_empty()).then_some(host)
}

fn trusted_video(url: &str) -> bool {
    host_of(url).is_some_and(|h| VIDEO_SITES.iter().any(|s| h == *s || h.ends_with(&format!(".{s}"))))
}

/// Rock-paper-scissors: 1 if `a` beats `b`, -1 if it loses, 0 for a draw.
fn rps_result(a: usize, b: usize) -> i32 {
    match (a + 3 - b) % 3 {
        0 => 0,
        2 => 1,
        _ => -1,
    }
}

impl App {
    fn member_kind(&self) -> String {
        if self.pet.human {
            if self.cfg.female { "người nữ" } else { "người nam" }.into()
        } else {
            self.pet.species.name().to_lowercase()
        }
    }

    fn lan_status(&self) -> String {
        let n = &self.pet.needs;
        let mut s = format!(
            "No {:.0}%, sạch {:.0}%, vui {:.0}%, thân {:.0}%",
            100.0 - n.hunger,
            100.0 - n.dirt,
            n.mood,
            self.pet.brain.affection
        );
        let doing = self.status().doing;
        if self.net.away.is_some() {
            s += ", đang đi chơi";
        } else if !doing.is_empty() {
            s += ", ";
            s += doing;
        }
        s
    }

    /// How our pet looks, sent along when it visits another screen.
    fn my_look(&self) -> lan::Look {
        let c = &self.cfg;
        let mut l = lan::Look {
            kind: "animal".into(),
            species: c.species.id().into(),
            human: c.human,
            female: c.female,
            three_d: c.three_d,
            wear: c.wear.to_text(),
            look: c.look.to_text(),
            name: c.name.clone(),
            images: Vec::new(),
        };
        if is_builtin_person(c) {
            l.kind = "person".into();
        } else if let Some(p) = &c.character {
            l.kind = "photo".into();
            let files = if c.photo_3d { builder::sheet_views(p) } else { vec![p.clone()] };
            l.three_d = c.photo_3d && files.len() > 1;
            l.images = files.iter().filter_map(|f| std::fs::read(f).ok()).filter(|b| b.len() < 3 << 20).take(8).collect();
            if l.images.is_empty() {
                l.kind = "animal".into();
            }
        }
        l
    }

    /// Builds a visiting pet's character from its description.
    fn visitor_character(&self, l: &lan::Look) -> (Character, Companion) {
        let c = &self.cfg;
        match l.kind.as_str() {
            "photo" => {
                let imgs: Vec<image::RgbaImage> = l.images.iter().filter_map(|b| image::load_from_memory(b).ok()).map(|i| i.to_rgba8()).collect();
                let ch = if l.three_d && (imgs.len() == 4 || imgs.len() == 8) {
                    Some(Character::from_views(&imgs, c.style, c.size))
                } else {
                    imgs.first().map(|i| Character::from_cutout(i, c.style, c.size))
                };
                if let Some(ch) = ch {
                    return (ch, Companion::Person { female: l.female, photo: None, three_d: false });
                }
            }
            "person" => {
                let look = Look::parse(&l.look);
                let ch = if l.three_d { Character::person_3d(c.size, &look) } else { Character::person(c.size, &look) };
                return (ch, Companion::Person { female: l.female, photo: None, three_d: false });
            }
            _ => {}
        }
        let sp = Species::from_id(&l.species);
        let wear = Wear::parse(&l.wear);
        let ch = if l.three_d { Character::animal_3d(sp, c.size, wear) } else { Character::animal_2d(sp, c.size, wear) };
        (ch, Companion::Animal(sp))
    }

    fn lan_member(&self) -> Member {
        Member::new(&self.cfg.name, &self.member_kind(), &self.lan_status())
    }

    /// Opens the room window, then hosts or joins.
    pub(crate) fn lan_connect(&mut self) {
        let Some(choice) = room::run() else { return };
        let wake = self.win.hwnd as usize;
        match choice {
            room::Choice::Host => match Lan::host(self.lan_member(), wake) {
                Ok(l) => self.net.lan = Some(l),
                Err(e) => win::message(self.win.hwnd, &format!("Không mở được phòng: {e}")),
            },
            room::Choice::Join { addr, pin } => {
                self.net.lan = Some(Lan::join(addr, &pin, self.lan_member(), wake));
                self.pet_says("Đang vào phòng...".into());
            }
        }
    }

    /// Leaves the room and undoes everything it changed here.
    fn lan_leave(&mut self, why: Option<String>) {
        self.net.lan = None;
        self.net.chat_to = None;
        self.net.seen.clear();
        self.net.ip = None;
        self.set_manual(false);
        self.end_visitor(false);
        self.come_home();
        if let Some(w) = why {
            self.pet_says(w);
        }
    }

    /// Processes room events and timers; runs every tick, even while the pet is away.
    pub(crate) fn lan_tick(&mut self, dt: f32) {
        let now = self.now();
        if let Some((url, at)) = &self.net.movie {
            if now >= *at {
                let url = url.clone();
                self.net.movie = None;
                self.open_cinema(&url);
            }
        }
        if self.net.away.is_some_and(|(_, until)| now > until + 10.0) {
            self.come_home();
        }
        if let Some(v) = &self.net.visitor {
            if now > v.until || self.friend.is_none() {
                self.end_visitor(true);
            }
        }
        if let (Some(v), Some(f)) = (&mut self.net.visitor, &self.friend) {
            v.tag.place(f.pet.x, f.pet.y - f.pet.body_h() - 6.0);
        }
        self.quick_join_tick(now);
        if self.net.cinema.as_mut().is_some_and(|c| !c.tick()) {
            self.net.cinema = None;
        }
        let Some(lan) = &mut self.net.lan else { return };
        let events = lan.poll();
        self.net.status_t -= dt;
        if self.net.status_t <= 0.0 {
            self.net.status_t = 10.0;
            let st = self.lan_status();
            if let Some(lan) = &mut self.net.lan {
                lan.set_status(&st);
            }
        }
        for e in events {
            self.lan_event(e, now);
        }
    }

    fn lan_name(&self, id: u8) -> String {
        self.net.lan.as_ref().map(|l| l.name_of(id)).unwrap_or_default()
    }

    fn lan_event(&mut self, e: Event, now: f64) {
        let Some(lan) = &self.net.lan else { return };
        let (pin, room, me) = (lan.pin.clone(), lan.room_name(), lan.me);
        let members: Vec<(u8, String)> = lan.members.iter().map(|m| (m.id, m.name.clone())).collect();
        match e {
            Event::Ready { .. } => {
                self.net.join_try = None;
                self.net.finder = None;
                if let Some(pin) = pin {
                    self.net.ip = self.net.lan.as_ref().and_then(|l| {
                        let ip = lan::local_ip()?;
                        Some(if l.port == lan::ROOM_PORT { ip.to_string() } else { format!("{ip}:{}", l.port) })
                    });
                    self.pet_says(format!("Đã mở phòng! Mã PIN: {pin}"));
                    self.tray.notify("Phòng LAN đã mở", &format!("Mã PIN: {pin}. Máy khác mở Kết nối LAN, chọn phòng này và nhập mã."));
                } else {
                    self.pet_says(format!("Đã vào phòng của {room}!"));
                    let manual = win::ask(
                        self.win.hwnd,
                        &format!("Đã vào phòng của {room}.\n\nBạn muốn tự điều khiển pet không?\nCó: pet đứng yên, chỉ làm theo lệnh của bạn.\nKhông: pet tự di chuyển như thường.\n\nĐổi lại được trong menu Chơi qua mạng LAN."),
                    );
                    self.set_manual(manual);
                }
            }
            Event::Failed(msg) => {
                self.net.lan = None;
                match &mut self.net.join_try {
                    Some((_, _, _, err)) => *err = Some(msg),
                    None => win::message(self.win.hwnd, &msg),
                }
            }
            Event::Closed(msg) => self.lan_leave(Some(msg)),
            Event::Members(_) => {
                let ids: Vec<u8> = members.iter().map(|m| m.0).collect();
                let first = self.net.seen.is_empty();
                let joined = members.iter().find(|(id, _)| *id != me && !self.net.seen.contains(id)).map(|m| m.1.clone());
                let left = self.net.seen.iter().any(|id| !ids.contains(id));
                self.net.seen = ids.clone();
                if !first {
                    if let Some(n) = joined {
                        self.pet_says(format!("{n} vừa vào phòng!"));
                    } else if left {
                        self.pet_says("Có bạn vừa rời phòng.".into());
                    }
                }
                if self.net.visitor.as_ref().is_some_and(|v| !ids.contains(&v.from)) {
                    self.end_visitor(false);
                }
                if self.net.away.is_some_and(|(h, _)| !ids.contains(&h)) {
                    self.come_home();
                }
            }
            Event::Chat { from, text, all } => {
                let who = self.lan_name(from);
                self.pet_says(if all { format!("{who} nhắn cả phòng: {text}") } else { format!("{who}: {text}") });
            }
            Event::Order { from, order } => self.remote_order(from, order, now),
            Event::Movie { from, url, delay_ms } => {
                let who = self.lan_name(from);
                let ok = trusted_video(&url) || win::ask(self.win.hwnd, &format!("{who} muốn cả phòng cùng xem:\n{url}\n\nMở link này?"));
                if ok {
                    self.net.movie = Some((url, now + delay_ms as f64 / 1000.0));
                    self.pet_says(format!("{who} mời xem phim, sắp chiếu!"));
                }
            }
            Event::Game { from, text } => self.remote_game(from, &text),
            Event::Visit { from, look } => {
                let busy = self.net.visitor.is_some() || self.net.away.is_some() || self.hidden;
                let look = if busy { None } else { lan::Look::decode(&look) };
                lan.answer_visit(from, look.is_some());
                if let Some(l) = look {
                    let who = if l.name.trim().is_empty() { self.lan_name(from) } else { l.name.clone() };
                    self.start_visitor(from, &who, &l, now);
                }
            }
            Event::VisitAnswer { from, ok } => {
                let who = self.lan_name(from);
                if ok {
                    self.net.away = Some((from, now + VISIT_SECS));
                    self.pet_says(format!("Mình sang chơi với {who} đây!"));
                    self.fs_t = 0.0;
                } else {
                    self.pet_says(format!("{who} đang bận, lát sang sau nhé."));
                }
            }
            Event::VisitOver { from } => {
                if self.net.away.is_some_and(|(h, _)| h == from) {
                    self.come_home();
                } else if self.net.visitor.as_ref().is_some_and(|v| v.from == from) {
                    self.end_visitor(false);
                }
            }
        }
    }

    /// Something another user asked our pet to do; only the allowlisted commands run.
    fn remote_order(&mut self, from: u8, order: lan::Order, now: f64) {
        let who = self.net.lan.as_ref().map(|l| l.name_of(from)).unwrap_or_default();
        match order {
            ORDER_PET => {
                self.pet.set_happy(2.0);
                self.show_emote(Emote::Love);
                self.pet_says(format!("{who} vuốt ve mình!"));
            }
            ORDER_HEART => {
                self.show_emote(Emote::Heart);
                if now > self.net.heart_t {
                    self.net.heart_t = now + 60.0;
                    self.pet.brain.like(1.0);
                }
                self.pet_says(format!("{who} thả tim cho mình!"));
            }
            o if (ORDER_EMOTE..ORDER_EMOTE + Emote::ALL.len() as u16).contains(&o) => {
                if let Some(e) = Emote::from_index((o - ORDER_EMOTE) as usize) {
                    self.show_emote(e);
                    self.pet_says(format!("{who}: {}", e.name()));
                }
            }
            o => {
                if let Some((id, label)) = REMOTE.iter().find(|(id, _)| *id == o as u32) {
                    self.pet_says(format!("{who} bảo: {}", label.to_lowercase()));
                    self.act(*id);
                }
            }
        }
    }

    /// Rock-paper-scissors: a challenge gets an automatic answer from our pet.
    fn remote_game(&mut self, from: u8, text: &str) {
        let Some(lan) = &self.net.lan else { return };
        let who = lan.name_of(from);
        let mut it = text.split('|');
        match (it.next(), it.next().and_then(|v| v.parse::<usize>().ok()), it.next().and_then(|v| v.parse::<usize>().ok())) {
            (Some("rps"), Some(theirs), None) if theirs < 3 => {
                let mine = (self.rng.next_u64() % 3) as usize;
                lan.game(from, &format!("rps2|{mine}|{theirs}"));
                self.say_rps(&who, mine, theirs);
            }
            (Some("rps2"), Some(theirs), Some(mine)) if theirs < 3 && mine < 3 => self.say_rps(&who, mine, theirs),
            _ => {}
        }
    }

    fn say_rps(&mut self, who: &str, mine: usize, theirs: usize) {
        let r = rps_result(mine, theirs);
        let end = match r {
            1 => "Mình thắng rồi!",
            -1 => "Mình thua mất rồi...",
            _ => "Hòa nhau!",
        };
        self.pet_says(format!("Oẳn tù tì với {who}: mình ra {}, {who} ra {}. {end}", RPS[mine], RPS[theirs]));
        self.show_emote(match r {
            1 => Emote::Laugh,
            -1 => Emote::Sad,
            _ => Emote::Surprised,
        });
    }

    fn start_visitor(&mut self, from: u8, who: &str, l: &lan::Look, now: f64) {
        let (ch, kind) = self.visitor_character(l);
        self.friend = None;
        self.install_friend(kind, ch);
        if let Some(f) = &mut self.friend {
            f.pet.human = l.human;
            f.pet.female = l.female;
        }
        let tag = NameTag::new(who, 0x8E6BD9, self.win.dpi_scale());
        self.net.visitor = Some(Visitor { from, until: now + VISIT_SECS, tag });
        self.pet_says(format!("{who} sang chơi nè!"));
        self.show_emote(Emote::Happy);
    }

    /// Sends the visiting pet home and brings back our own friend pet.
    fn end_visitor(&mut self, tell: bool) {
        let Some(v) = self.net.visitor.take() else { return };
        if tell {
            if let Some(l) = &self.net.lan {
                l.visit_over(v.from);
            }
        }
        self.friend = None;
        self.make_friend();
    }

    /// Our pet is back from another screen.
    fn come_home(&mut self) {
        let Some((host, _)) = self.net.away.take() else { return };
        if let Some(l) = &self.net.lan {
            l.visit_over(host);
        }
        // The next fullscreen check shows the pet and its friend again; it drops in by the cursor.
        self.fs_t = 0.0;
        let (cx, cy) = win::cursor();
        let top = self.world.monitor_at(cx as i32, cy as i32).map(|m| m.work.top).unwrap_or(0);
        self.pet.summon(cx, top as f32);
        self.pet_says("Mình về rồi nè!".into());
    }

    /// Auto (the pet lives on its own) or manual (it stays put and only does what the user picks).
    pub(crate) fn set_manual(&mut self, on: bool) {
        if self.pet.manual == on {
            return;
        }
        self.pet.manual = on;
        if on {
            self.pet.command_pose(Mode::Sit, &mut self.props, &mut self.mis);
            self.pet_says("Mình đứng yên chờ lệnh nhé.".into());
        }
    }

    /// The room strip at the bottom of the pet menu: join with a PIN, or create a room; inside a
    /// room, its PIN and IP (host) or name, the room menu and leave.
    pub(crate) fn lan_bar(&mut self) -> Bar {
        let now = self.now();
        match &self.net.lan {
            None => {
                if self.net.finder.as_ref().is_none_or(|(_, until)| now > *until) {
                    self.net.finder = Some((Finder::start(), now + 120.0));
                }
                Bar {
                    hint: Some("Mã PIN hoặc IP + PIN"),
                    info: String::new(),
                    buttons: vec![(LAN_QUICK, bubble::ICON_JOIN, 0xFF5A_A9E6), (LAN_CREATE, bubble::ICON_CREATE, 0xFF3F_9E52)],
                }
            }
            Some(lan) if lan.me == 0 => Bar { hint: None, info: "Đang vào phòng".into(), buttons: vec![(LAN_LEAVE, bubble::ICON_LEAVE, 0xFFFF_4D6D)] },
            Some(lan) => {
                let info = match &lan.pin {
                    Some(pin) => format!("PIN {pin}   IP {}   {}/{}", self.net.ip.as_deref().unwrap_or("?"), lan.members.len(), lan::MAX_PETS),
                    None => format!("Phòng của {}   {}/{}", lan.room_name(), lan.members.len(), lan::MAX_PETS),
                };
                Bar { hint: None, info, buttons: vec![(LAN_MENU, bubble::ICON_ROOM, 0xFF8E_6BD9), (LAN_LEAVE, bubble::ICON_LEAVE, 0xFFFF_4D6D)] }
            }
        }
    }

    /// Creates a room right away.
    fn lan_create(&mut self) {
        if self.net.lan.is_some() {
            return;
        }
        match Lan::host(self.lan_member(), self.win.hwnd as usize) {
            Ok(l) => self.net.lan = Some(l),
            Err(e) => win::message(self.win.hwnd, &format!("Không mở được phòng: {e}")),
        }
    }

    /// Joins from the pet menu: "123456" tries the rooms found on the network, "192.168.1.5 123456"
    /// goes straight to that computer.
    pub(crate) fn quick_join(&mut self, text: &str) {
        if self.net.lan.is_some() {
            return;
        }
        let parts: Vec<&str> = text.split_whitespace().collect();
        let pin = parts.iter().rev().find(|p| p.len() == 6 && p.chars().all(|c| c.is_ascii_digit()));
        let Some(pin) = pin.map(|p| p.to_string()) else {
            self.pet_says("Nhập mã PIN 6 số của phòng nhé.".into());
            return;
        };
        if let Some(addr) = parts.iter().find_map(|p| lan::parse_addr(p)) {
            self.net.lan = Some(Lan::join(addr, &pin, self.lan_member(), self.win.hwnd as usize));
            self.pet_says("Đang vào phòng...".into());
            return;
        }
        if parts.len() > 1 {
            self.pet_says("IP phải thuộc mạng nội bộ, vd 192.168.1.5".into());
            return;
        }
        if self.net.finder.is_none() {
            self.net.finder = Some((Finder::start(), self.now() + 120.0));
        }
        self.net.join_try = Some((pin, Vec::new(), self.now() + 6.0, None));
        self.pet_says("Đang tìm phòng...".into());
    }

    /// Tries the rooms found on the network one by one with the PIN until one lets us in.
    fn quick_join_tick(&mut self, now: f64) {
        let Some((pin, tried, until, err)) = &mut self.net.join_try else { return };
        if self.net.lan.is_some() {
            return;
        }
        let next = self.net.finder.as_ref().and_then(|(f, _)| f.rooms().into_iter().map(|r| r.addr).find(|a| !tried.contains(a)));
        match next {
            Some(addr) => {
                tried.push(addr);
                *until = until.max(now + 4.0);
                let pin = pin.clone();
                self.net.lan = Some(Lan::join(addr, &pin, self.lan_member(), self.win.hwnd as usize));
            }
            None if now > *until => {
                let msg = err.take().unwrap_or_else(|| "Không tìm thấy phòng nào trong mạng. Thử nhập IP + PIN, vd 192.168.1.5 123456".into());
                self.net.join_try = None;
                self.pet_says(msg);
            }
            None => {}
        }
    }

    /// The LAN submenu.
    pub(crate) fn lan_items(&self) -> Vec<Item<'_>> {
        let Some(lan) = &self.net.lan else {
            return vec![
                Item::Info("Chơi cùng pet trên các máy chung mạng".into()),
                Item::Cmd(LAN_ROOM, "Tạo phòng hoặc vào phòng", false),
            ];
        };
        if lan.me == 0 {
            return vec![Item::Info("Đang vào phòng".into()), Item::Cmd(LAN_LEAVE, "Hủy", false)];
        }
        let mut v = vec![Item::Info(format!("Phòng của {}, {}/{} pet", lan.room_name(), lan.members.len(), lan::MAX_PETS))];
        if let Some(pin) = &lan.pin {
            v.push(Item::Info(format!("Mã PIN: {pin}")));
            if let Some(ip) = lan::local_ip() {
                let addr = if lan.port == lan::ROOM_PORT { ip.to_string() } else { format!("{ip}:{}", lan.port) };
                v.push(Item::Info(format!("IP máy này: {addr}")));
            }
        }
        v.push(Item::Sep);
        let emotes = |m: u32| -> Vec<Item<'static>> {
            Emote::ALL.iter().enumerate().map(|(i, e)| Item::Cmd(LAN0 + m * PER + A_EMOTE + i as u32, e.name(), false)).collect()
        };
        for m in lan.members.iter().filter(|m| m.id != lan.me) {
            let id = m.id as u32;
            let base = LAN0 + id * PER;
            let mut sub: Vec<Item> = vec![Item::Info(format!("{}, {}", m.kind, m.status)), Item::Sep];
            sub.extend([
                Item::Cmd(base + A_CHAT, "Nhắn tin", false),
                Item::Sub("Gửi biểu cảm", emotes(id)),
                Item::Cmd(base + A_PET, "Vuốt ve", false),
                Item::Cmd(base + A_HEART, "Thả tim", false),
                Item::Sub("Điều khiển", REMOTE.iter().enumerate().map(|(i, (_, t))| Item::Cmd(base + A_CONTROL + i as u32, t, false)).collect()),
                Item::Sub("Oẳn tù tì", RPS.iter().enumerate().map(|(i, t)| Item::Cmd(base + A_RPS + i as u32, t, false)).collect()),
                Item::Cmd(base + A_VISIT, "Sang chơi máy này", false),
            ]);
            if lan.hosting {
                sub.extend([Item::Sep, Item::Cmd(base + A_KICK, "Mời ra khỏi phòng", false)]);
            }
            v.push(Item::Sub(&m.name, sub));
        }
        if lan.members.len() <= 1 {
            v.push(Item::Info("Chưa có ai khác trong phòng".into()));
        }
        let manual = self.pet.manual;
        v.extend([Item::Sep, Item::Cmd(LAN_AUTO, "Pet tự di chuyển", !manual), Item::Cmd(LAN_MANUAL, "Tự điều khiển pet", manual)]);
        if self.net.away.is_some() {
            v.push(Item::Cmd(LAN_HOME, "Gọi pet về", false));
        }
        if lan.hosting && lan.members.len() > 1 {
            let kick = lan.members.iter().filter(|m| m.id != lan.me).map(|m| Item::Cmd(LAN0 + m.id as u32 * PER + A_KICK, &m.name, false)).collect();
            v.push(Item::Sub("Mời ra khỏi phòng", kick));
        }
        v.extend([Item::Sep, Item::Cmd(LAN_LEAVE, if lan.hosting { "Đóng phòng" } else { "Rời phòng" }, false)]);
        v
    }

    /// Runs a LAN menu command.
    pub(crate) fn lan_command(&mut self, id: u32) {
        match id {
            LAN_ROOM => return self.lan_connect(),
            LAN_LEAVE => return self.lan_leave(Some("Đã rời phòng.".into())),
            LAN_HOME => return self.come_home(),
            LAN_AUTO => return self.set_manual(false),
            LAN_CREATE => return self.lan_create(),
            LAN_MENU => {
                let id = {
                    let items = self.lan_items();
                    win::popup_menu(self.win.hwnd, &items)
                };
                if id != 0 && id != LAN_MENU {
                    self.lan_command(id);
                }
                return;
            }
            LAN_MANUAL => return self.set_manual(true),
            _ => {}
        }
        let Some(lan) = &self.net.lan else { return };
        let (member, action) = ((id - LAN0) / PER, (id - LAN0) % PER);
        let to = member as u8;
        let who = if to == 0 { "cả phòng".to_string() } else { lan.name_of(to) };
        match action {
            A_CHAT => {
                self.net.chat_to = Some(to);
                self.speech.open_input();
                self.pet_says(format!("Gõ tin nhắn gửi {who} nhé."));
            }
            A_PET => lan.order(to, ORDER_PET),
            A_HEART => {
                lan.order(to, ORDER_HEART);
                self.show_emote(Emote::Heart);
            }
            A_VISIT => {
                if self.net.away.is_some() {
                    return;
                }
                lan.visit(to, self.my_look().encode());
                self.pet_says(format!("Đang hỏi {who} cho sang chơi..."));
            }
            a if (A_RPS..A_RPS + 3).contains(&a) => {
                lan.game(to, &format!("rps|{}", a - A_RPS));
                self.pet_says(format!("Oẳn tù tì với {who}... ra {}!", RPS[(a - A_RPS) as usize]));
            }
            A_KICK => {
                lan.kick(to);
                self.pet_says(format!("Đã mời {who} ra khỏi phòng."));
            }
            a if (A_CONTROL..A_CONTROL + REMOTE.len() as u32).contains(&a) => {
                let (cmd, label) = REMOTE[(a - A_CONTROL) as usize];
                lan.order(to, cmd as u16);
                self.pet_says(format!("Đã bảo {who}: {}", label.to_lowercase()));
            }
            a if (A_EMOTE..A_EMOTE + Emote::ALL.len() as u32).contains(&a) => {
                let i = (a - A_EMOTE) as usize;
                lan.order(to, ORDER_EMOTE + i as u16);
                if let Some(e) = Emote::from_index(i) {
                    self.show_emote(e);
                }
            }
            _ => {}
        }
    }

    /// A link typed in the chat: the theater opens here, and for the whole room when in one.
    pub(crate) fn play_link(&mut self, text: &str) -> bool {
        let url = text.trim();
        if host_of(url).is_none() || url.len() > 400 || url.contains(char::is_whitespace) {
            return false;
        }
        self.speech.user_said(url);
        match self.net.lan.as_ref().filter(|l| l.me != 0) {
            Some(lan) => {
                lan.movie(url, 4000);
                self.net.movie = Some((url.to_string(), self.now() + 4.0));
                self.pet_says("Mời cả phòng xem phim, 4 giây nữa chiếu!".into());
            }
            None => self.open_cinema(url),
        }
        true
    }

    /// Opens the theater (or the browser when it cannot) and the pet settles in to watch.
    fn open_cinema(&mut self, url: &str) {
        self.net.cinema = None;
        let area = self.world.monitor_at(self.pet.x as i32, self.pet.y as i32 - 1).map_or(self.world.virt, |m| m.work);
        match Cinema::open(url, area, self.win.dpi_scale()) {
            Some(c) => self.net.cinema = Some(c),
            None => win::open_url(url),
        }
        self.show_emote(Emote::Happy);
        self.pet_says("Xem phim nào!".into());
    }

    /// An emote picked in the pet's menu: shown here, and to everyone when in a room.
    pub(crate) fn emote_chosen(&mut self, e: Emote) {
        self.show_emote(e);
        if let Some(lan) = self.net.lan.as_ref().filter(|l| l.me != 0) {
            lan.order(0, ORDER_EMOTE + e.index() as u16);
        }
    }

    /// Text typed in the chat bubble: in a room it goes to everyone (or the one member picked).
    pub(crate) fn lan_send(&mut self, text: &str) -> bool {
        let Some(lan) = self.net.lan.as_ref().filter(|l| l.me != 0) else { return false };
        let to = self.net.chat_to.unwrap_or(0);
        lan.chat(to, text);
        let who = if to == 0 { "cả phòng".to_string() } else { lan.name_of(to) };
        self.speech.user_said(&format!("Gửi {who}: {text}"));
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_video_sites_open_without_asking() {
        assert!(trusted_video("https://www.youtube.com/watch?v=x"));
        assert!(trusted_video("https://youtu.be/abc"));
        assert!(trusted_video("https://vt.tiktok.com/xyz/"));
        assert!(!trusted_video("https://youtube.com.evil.example/x"));
        assert!(!trusted_video("http://example.com"));
        assert!(!trusted_video("file:///C:/x"));
    }

    #[test]
    fn rock_paper_scissors() {
        assert_eq!(rps_result(0, 1), 1);
        assert_eq!(rps_result(1, 2), 1);
        assert_eq!(rps_result(2, 0), 1);
        assert_eq!(rps_result(1, 0), -1);
        assert_eq!(rps_result(2, 2), 0);
    }

    #[test]
    fn menu_ids_fit_their_range() {
        let top = LAN0 + lan::MAX_PETS as u32 * PER + A_EMOTE + Emote::ALL.len() as u32;
        assert!(top < LAN_ROOM);
        assert!(A_EMOTE + (Emote::ALL.len() as u32) < PER);
        assert!(A_CONTROL + (REMOTE.len() as u32) <= A_EMOTE);
    }
}
