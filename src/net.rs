use super::*;
use crate::bubble::{self, Bar};
use crate::lan::{self, Event, Finder, Lan, Member, ORDER_HEART, ORDER_PET};
use crate::cinema::{Cinema, Invite, Out};
use crate::pad::{Pad, PadKey, PadOut, KEYS_HELP};
use crate::control::HandAct;
use crate::pet::Stunt;
use crate::nametag::NameTag;
use crate::{draw, puzzle};

/// Menu ids for the LAN menu: `LAN0 + member * PER + action`; member 0 means everyone.
const LAN0: u32 = 300;
const PER: u32 = 50;
const A_CHAT: u32 = 0;
const A_PET: u32 = 1;
const A_HEART: u32 = 2;
const A_VISIT: u32 = 3;
const A_RPS: u32 = 4;
const A_KICK: u32 = 7;
const A_CONTROL: u32 = 8;
const A_EMOTE: u32 = 20;
pub(crate) const LAN_ROOM: u32 = 860;
const LAN_LEAVE: u32 = 861;
/// Joins the VIP room, or opens it when nobody has.
const LAN_VIP: u32 = 862;
/// Gives a member's pet a nickname shown only here: `NICK0 + member - 1` (every slot of the
/// per-member block is taken).
const NICK0: u32 = 850;
const LAN_HOME: u32 = 863;
/// Opens a room on the Internet room server.
const LAN_CLOUD: u32 = 864;
/// Opens a public Internet room: no PIN, listed for everyone.
const LAN_PUBLIC: u32 = 865;
pub(crate) const LAN_CREATE: u32 = 866;
pub(crate) const LAN_QUICK: u32 = 867;
const LAN_MENU: u32 = 868;
/// Toggles steering the pet by hand (also outside a room).
pub(crate) const LAN_STEER: u32 = 869;
/// A new jigsaw for the room: `LAN_PUZZLE + i` for `puzzle::SIZES[i]` pieces.
const LAN_PUZZLE: u32 = 870;
const LAN_PUZZLE_SHOW: u32 = 874;
pub(crate) const LAN_DRAW: u32 = 875;
pub(crate) const LAN_LAST: u32 = 875;

/// Steering another pet: walk left, walk right (each lasts a moment, resent while held), jump, sit.
const ORDER_LEFT: lan::Order = 1100;
const ORDER_RIGHT: lan::Order = 1101;
const ORDER_JUMP: lan::Order = 1102;
const ORDER_DOWN: lan::Order = 1103;
/// Steps of a pet steered from another computer: up, down (the other steering orders above
/// keep their old meaning so older builds still understand them).
const ORDER_NORTH: lan::Order = 1104;
const ORDER_SOUTH: lan::Order = 1105;
const ORDER_ROLL: lan::Order = 1106;
/// Pixels a pet moves per steering order from another computer (sent every 0.2 s).
const REMOTE_STEP: f32 = 40.0;
const A_STEER: u32 = 34;
/// Pranks on that pet's user: A_PRANK + i.
const A_PRANK: u32 = 35;
/// Orders `ORDER_PRANK + i` make the other pet play prank `i` on its own user.
const ORDER_PRANK: lan::Order = 1200;
const PRANKS: [&str; 5] = ["nghịch chuột", "phá màn hình", "đuổi chuột", "che màn hình", "ném phân"];
const PUZZLE_LABELS: [&str; 4] = ["Ảnh mới, 12 mảnh", "Ảnh mới, 24 mảnh", "Ảnh mới, 48 mảnh", "Ảnh mới, 96 mảnh"];
const PRANK_LABELS: [&str; 5] = ["Nghịch chuột", "Phá màn hình", "Đuổi chuột", "Che màn hình", "Ném phân"];
/// That pet's user gets a bouquet from our pet.
const A_FLOWERS: u32 = 16;
const ORDER_FLOWERS: lan::Order = 1107;
const ORDER_CRAWL: lan::Order = 1108;
const ORDER_FLIP: lan::Order = 1109;
const ORDER_GRAB: lan::Order = 1110;
const ORDER_TOSS: lan::Order = 1111;
const ORDER_KICK: lan::Order = 1112;
const ORDER_PUNCH: lan::Order = 1113;
/// Our pet hit the receiver's pet while it was visiting us: its owner's pet is upset.
const ORDER_HURT: lan::Order = 1114;
/// Our pet gives that member's user a bouquet, or holds out gesture `i`, on their screen: the
/// order only tells them who it is from (the picture comes with the trick, see `send_stunt`).
const ORDER_GIFT_FLOWERS: lan::Order = 1115;
const ORDER_GIFT_GESTURE: lan::Order = 1400;
/// Giant hand gestures: this plus the index into `Stunt::GESTURES`.
const ORDER_GESTURE: lan::Order = 1300;
/// Menu slots of the gestures (the free ones between the other actions), in `Stunt::GESTURES` order.
const A_GESTURES: [u32; 15] = [15, 17, 18, 19, 33, 40, 41, 42, 43, 44, 45, 46, 47, 48, 49];
const GESTURE_LABELS: [&str; 15] = [
    "Chào",
    "Nắm đấm",
    "Chỉ tay",
    "Suỵt",
    "Giơ chân",
    "Khoe cơ",
    "Chỉ vào bạn",
    "Bắn tim",
    "OK",
    "Like",
    "Dislike",
    "Vẫy mu bàn tay",
    "Đấm tới",
    "Tim hai tay",
    "Chữ V",
];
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
/// Seconds to listen for the VIP room before opening it here (plus up to `VIP_JITTER`, so two
/// computers starting together seldom both open it), and how long a VIP room that let us down
/// is skipped.
const VIP_LISTEN: f64 = 3.0;
const VIP_JITTER: f32 = 2.0;
const VIP_SKIP: f64 = 10.0;
/// How long a pet stays when it visits another computer.
const VISIT_SECS: f64 = 120.0;
/// Sites a shared video opens from without asking.
const VIDEO_SITES: [&str; 8] = ["youtube.com", "youtu.be", "tiktok.com", "vimeo.com", "facebook.com", "fb.watch", "dailymotion.com", "twitch.tv"];

/// A pet from another computer staying on this screen for a while (shown as the friend pet).
pub(crate) struct Visitor {
    pub(crate) from: u8,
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
    /// The member whose pet the typed text names (a nickname), while the bubble is open for it.
    pub nick_for: Option<u8>,
    /// The member steering our pet and when its last order came: our pet's lines go to them.
    pub steered: Option<(u8, f64)>,
    pub visitor: Option<Visitor>,
    /// Our pet is over at this member's screen until this time.
    pub away: Option<(u8, f64)>,
    /// A video to open at this time.
    pub invite: Option<Invite>,
    /// The jigsaw being put together here.
    pub puzzle: Option<puzzle::Puzzle>,
    /// A jigsaw another member started: the note, who, and its `Start` message.
    puzzle_invite: Option<(Invite, u8, Vec<u8>)>,
    /// The room's drawing canvas, while open here.
    pub canvas: Option<draw::Canvas>,
    /// The user closed the canvas: drawings from the room no longer open it.
    canvas_off: bool,
    /// Our pet goes over to wave at this member's pet: who, give-up time, started.
    pub greet: Option<(u8, f64, bool)>,
    /// A match another member asked us to: the note, who, the game, level and seed.
    duel: Option<(Invite, u8, GameKind, u32, u64)>,
    /// Asks whether to go into the VIP room someone just opened.
    vip_card: Option<Invite>,
    /// A quiet scene another member asked the room to: the note, the scene and its seed.
    calm_card: Option<(Invite, crate::calm::CalmKind, u64)>,
    /// Rate limit for affection coming in over the network.
    heart_t: f64,
    /// Member ids at the last update, to tell who came and went.
    seen: Vec<u8>,
    /// Recorded voices of the other pets, by member (sent when a pet comes to visit).
    pub voices: HashMap<u8, HashMap<Sfx, std::sync::Arc<[i16]>>>,
    /// Sounds our pet makes go back to this member until then: (member, until, sent, loop).
    echo: Option<(u8, f64, u8, Option<Sfx>)>,
    /// The pet the interaction bubbles act on.
    pub target: u8,
    /// PIN typed to join the current room (guests are not told the PIN by the host).
    pub room_pin: Option<String>,
    /// Until then our pet may grab the real cursor even when that is off (a prank from the room).
    pub prank_until: f64,
    /// Steering pad beside the pet in manual mode.
    pub pad: Option<Pad>,
    /// Pad steering another member's pet, and when the held arrow was last sent.
    pub remote_pad: Option<(u8, Pad, f64)>,
    /// Listens for rooms on the network while the pet menu offers to join one.
    finder: Option<(Finder, f64)>,
    /// Quick join with a PIN only: the PIN, rooms already tried, give-up time, last error.
    join_try: Option<(String, Vec<std::net::SocketAddr>, f64, Option<String>)>,
    /// This computer's address while hosting.
    ip: Option<String>,
    /// The movie theater on screen, if a video is playing.
    pub cinema: Option<Cinema>,
    /// Seconds before the pet goes over to watch the theater again.
    movie_cd: f32,
    /// The other pets of the room, shown and kept in step here.
    pub sync: crate::sync::Sync,
    /// We are in the VIP room (or asked to be): rejoined, or opened again here, whenever we are
    /// put out of it, until we leave it ourselves.
    pub vip: bool,
    /// A VIP room was heard on the network at the last look, while we were out of any room.
    vip_heard: bool,
    /// When to look at the VIP room next.
    vip_t: f64,
    /// VIP rooms that could not be joined lately, skipped until then.
    vip_skip: Vec<(std::net::SocketAddr, f64)>,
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

/// The steering order for an arrow of the gamepad.
fn move_order(key: PadKey) -> Option<lan::Order> {
    match key {
        PadKey::Left => Some(ORDER_LEFT),
        PadKey::Right => Some(ORDER_RIGHT),
        PadKey::Up => Some(ORDER_NORTH),
        PadKey::Down => Some(ORDER_SOUTH),
        _ => None,
    }
}

impl Net {
    /// The user holds the pen on the room's canvas.
    pub fn drawing(&self) -> bool {
        self.canvas.as_ref().is_some_and(|c| c.drawing)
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
    pub(crate) fn my_look(&self) -> lan::Look {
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
    pub(crate) fn visitor_character(&self, l: &lan::Look) -> (Character, Companion) {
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
        let Some(choice) = room::run(lan::cloud_server(&self.cfg.rooms)) else { return };
        let wake = self.win.hwnd as usize;
        match choice {
            room::Choice::Host => match Lan::host(self.lan_member(), wake) {
                Ok(l) => self.net.lan = Some(l),
                Err(e) => win::message(self.win.hwnd, &format!("Không mở được phòng: {e}")),
            },
            room::Choice::Vip => self.set_vip(true),
            room::Choice::Cloud { code, pin } => self.cloud_join(&code, &pin),
            room::Choice::Join { addr, pin } => {
                self.net.room_pin = Some(pin.clone());
                self.net.lan = Some(Lan::join(addr, &pin, self.lan_member(), wake));
                self.pet_says("Đang vào phòng...".into());
            }
        }
    }

    /// Leaves the room and undoes everything it changed here.
    pub(crate) fn lan_leave(&mut self, why: Option<String>) {
        self.net.lan = None;
        self.net.room_pin = None;
        self.net.sync = Default::default();
        self.net.chat_to = None;
        self.net.seen.clear();
        self.net.ip = None;
        self.net.puzzle_invite = None;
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
        if self.net.invite.as_ref().is_some_and(|i| now > i.until) {
            self.net.invite = None;
        }
        if self.net.duel.as_ref().is_some_and(|d| now > d.0.until) {
            self.net.duel = None;
        }
        if self.net.calm_card.as_ref().is_some_and(|c| now > c.0.until || self.net.lan.is_none()) {
            self.net.calm_card = None;
        }
        if self.net.vip_card.as_ref().is_some_and(|c| now > c.until || self.net.lan.is_some()) {
            self.net.vip_card = None;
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
        self.vip_tick(now);
        self.vip_watch();
        if self.net.cinema.as_mut().is_some_and(|c| !c.tick(dt)) {
            self.net.cinema = None;
        }
        self.movie_tick(dt);
        self.room_play_tick(dt, now);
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

    /// What we call a member's pet here: the nickname our user gave it, else its name.
    pub(crate) fn lan_name(&self, id: u8) -> String {
        let name = self.net.lan.as_ref().map(|l| l.name_of(id)).unwrap_or_default();
        self.nickname(&name).map_or(name, str::to_string)
    }

    pub(crate) fn nickname(&self, name: &str) -> Option<&str> {
        self.cfg.nicknames.iter().find(|(n, _)| n == name).map(|(_, nick)| nick.as_str())
    }

    /// Saves (or, for "-", clears) the nickname typed for member `id`'s pet.
    fn set_nickname(&mut self, id: u8, text: &str) {
        let Some(name) = self.net.lan.as_ref().map(|l| l.name_of(id)) else { return };
        // '|' and '=' separate the saved nicknames.
        let nick: String = text.chars().filter(|c| !matches!(c, '|' | '=') && !c.is_control()).take(24).collect::<String>().trim().to_string();
        let nick = if nick == "-" { String::new() } else { nick };
        let key: String = name.chars().filter(|c| !matches!(c, '|' | '=')).collect();
        self.cfg.nicknames.retain(|(n, _)| *n != key);
        if nick.is_empty() {
            self.pet_says(format!("Đã bỏ biệt danh, gọi lại là {name}."));
        } else {
            self.pet_says(format!("Từ giờ gọi {name} là {nick} nhé!"));
            self.cfg.nicknames.push((key, nick));
        }
        self.save();
        let shown = self.lan_name(id);
        self.rename_mirror(id, &shown);
        if self.net.visitor.as_ref().is_some_and(|v| v.from == id) {
            if let Some(v) = &mut self.net.visitor {
                v.tag = NameTag::new(&shown, 0x8E6BD9, self.win.dpi_scale());
            }
        }
    }

    fn lan_event(&mut self, e: Event, now: f64) {
        let Some(lan) = &self.net.lan else { return };
        let (pin, room, me, cloud) = (lan.pin.clone(), lan.room_name(), lan.me, lan.cloud.clone());
        let members: Vec<(u8, String)> = lan.members.iter().map(|m| (m.id, m.name.clone())).collect();
        match e {
            Event::Ready { .. } => {
                self.net.join_try = None;
                // Whoever is in the VIP room keeps it open while anyone is left in it.
                let vip_room = self.in_vip_room();
                if vip_room {
                    self.net.vip = true;
                }
                // The VIP room keeps listening, to merge with another VIP room opened at once.
                if !self.net.vip {
                    self.net.finder = None;
                }
                if vip_room && pin.is_some() {
                    self.pet_says(format!("Đã mở phòng VIP, mã {}.", lan::VIP_PIN));
                } else if vip_room {
                    self.pet_says("Đã vào phòng VIP!".into());
                } else if let (Some(""), Some(_)) = (pin.as_deref(), &cloud) {
                    self.pet_says("Đã mở phòng công khai! Ai cũng thấy và vào được.".into());
                    self.tray.notify("Phòng công khai đã mở", "Phòng hiện trong danh sách Chơi qua mạng của mọi người, không cần PIN.");
                } else if let (Some(pin), Some(code)) = (&pin, &cloud) {
                    self.pet_says(format!("Đã mở phòng Internet! Mã phòng {code}, PIN {pin}"));
                    self.tray.notify("Phòng Internet đã mở", &format!("Bạn bè ở đâu cũng vào được: nhập \"{code} {pin}\" vào ô mã PIN cạnh pet."));
                } else if let Some(pin) = pin {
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
                        &format!("Đã vào phòng của {room}.\n\nBạn muốn tự điều khiển pet không?\nCó: pet đứng yên, chỉ làm theo lệnh của bạn.\nKhông: pet tự di chuyển như thường.\n\nĐổi lại được trong menu Chơi qua mạng."),
                    );
                    self.set_manual(manual);
                }
            }
            Event::Failed(msg) => {
                self.net.lan = None;
                if self.net.vip {
                    if let Some(a) = self.net.vip_skip.last_mut() {
                        a.1 = now + VIP_SKIP;
                    }
                    self.net.vip_t = now + 1.0;
                    return;
                }
                match &mut self.net.join_try {
                    Some((_, _, _, err)) => *err = Some(msg),
                    None => win::message(self.win.hwnd, &msg),
                }
            }
            Event::Closed(msg) => {
                self.lan_leave(Some(msg));
                if self.net.vip {
                    // Whoever had the room left: someone else opens it again in a moment.
                    self.net.vip_t = now + 1.0 + self.rng.range(0.0, VIP_JITTER) as f64;
                }
            }
            Event::Members(_) => {
                let ids: Vec<u8> = members.iter().map(|m| m.0).collect();
                let first = self.net.seen.is_empty();
                let joined = members.iter().find(|(id, _)| *id != me && !self.net.seen.contains(id)).map(|m| m.1.clone());
                let left = self.net.seen.iter().any(|id| !ids.contains(id));
                let fresh: Vec<u8> = ids.iter().copied().filter(|id| *id != me && !self.net.seen.contains(id)).collect();
                // Pets wave hello: ours at whoever came in, or, when we just came in, at the host's.
                let hello = if first { members.iter().map(|m| m.0).filter(|id| *id != me).min() } else { fresh.first().copied() };
                if let Some(id) = hello {
                    self.net.greet = Some((id, now + 15.0, false));
                }
                if let Some(p) = &mut self.net.puzzle {
                    p.members(members.clone());
                    // Members who come later get the puzzle too, while it is not done.
                    if p.owner == me && !p.finished() && !first {
                        for id in &fresh {
                            lan.puzzle(*id, p.start.clone());
                        }
                    }
                }
                self.net.seen = ids.clone();
                if !first {
                    if let Some(n) = joined {
                        // In the VIP room every computer also gets a notice, the pet may be out of sight.
                        if self.in_vip_room() {
                            let total = ids.len();
                            self.tray.notify("Phòng VIP", &format!("{n} vừa vào phòng VIP. Phòng có {total}/{} pet.", lan::MAX_PETS));
                        }
                        self.pet_says(format!("{n} vừa vào phòng!"));
                    } else if left {
                        self.pet_says("Có bạn vừa rời phòng.".into());
                    }
                }
                self.net.voices.retain(|id, _| ids.contains(id));
                self.sync_members(&ids, me);
                if self.net.visitor.as_ref().is_some_and(|v| !ids.contains(&v.from)) {
                    self.end_visitor(false);
                }
                if self.net.away.is_some_and(|(h, _)| !ids.contains(&h)) {
                    self.come_home();
                }
            }
            Event::Chat { from, text, all } => {
                let who = self.lan_name(from);
                let _ = all;
                if !self.mirror_says(from, &text) {
                    self.show_says(format!("{who}: {text}"));
                }
            }
            Event::Say { from, text } => {
                let who = self.lan_name(from);
                if !self.mirror_says(from, &text) {
                    self.show_says(format!("Pet của {who}: {text}"));
                }
            }
            Event::Held { from, w, h, boxy, px } => self.mirror_held(from, w, h, boxy, px),
            Event::Order { from, order } => self.remote_order(from, order, now),
            Event::Movie { from, url, delay_ms } => {
                // Each computer decides: a note with a tick to watch and a cross to skip.
                let who = self.lan_name(from);
                let area = self.world.monitor_at(self.pet.x as i32, self.pet.y as i32 - 1).map_or(self.world.virt, |m| m.work);
                let head = (self.pet.x, self.pet.y - self.pet.body_h());
                self.net.invite = Some(Invite::new(&who, &url, delay_ms == 1, trusted_video(&url), head, area, self.win.dpi_scale(), now + 60.0));
                self.show_emote(Emote::Surprised);
            }
            Event::Game { from, text } => self.remote_game(from, &text),
            Event::Puzzle { from, data } => self.remote_puzzle(from, &data, now),
            Event::Draw { from, data } => self.remote_draw(from, &data),
            Event::Visit { from, look } => {
                let busy = self.net.visitor.is_some() || self.net.away.is_some() || self.hidden;
                let look = if busy { None } else { lan::Look::decode(&look) };
                lan.answer_visit(from, look.is_some());
                if let Some(l) = look {
                    let who = self.lan_name(from);
                    self.start_visitor(from, &who, &l, now);
                }
            }
            Event::VisitAnswer { from, ok } => {
                let who = self.lan_name(from);
                if ok {
                    // Our recorded voice goes along, so the pet sounds like itself over there.
                    let clips = voice::load_all();
                    if !clips.is_empty() {
                        lan.voice(from, voice::pack(&clips));
                    }
                    self.net.away = Some((from, now + VISIT_SECS));
                    self.pet_says(format!("Mình sang chơi với {who} đây!"));
                    self.fs_t = 0.0;
                } else {
                    self.pet_says(format!("{who} đang bận, lát sang sau nhé."));
                }
            }
            Event::Voice { from, data } => {
                let clips: HashMap<Sfx, std::sync::Arc<[i16]>> = voice::unpack(&data).into_iter().collect();
                self.net.voices.insert(from, clips);
            }
            Event::Sfx { from, sfx, who } => {
                if let (Some(s), Some(who)) = (Sfx::from_u8(sfx), sound::Who::from_code(who)) {
                    let rec = self.net.voices.get(&from).and_then(|m| m.get(&s)).cloned();
                    self.sound.play_other(who, s, rec);
                }
            }
            Event::State { from, state } => self.mirror_state(from, state),
            Event::Look { from, look } => self.mirror_look(from, &look),
            Event::Effect { from, data } => self.mirror_effect(from, &data),
            Event::Drag { from, phase, at } => self.carried(from, phase, at, now),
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
        let who = self.lan_name(from);
        // Whoever did this hears how our pet reacts for a few seconds.
        self.net.echo = Some((from, now + 3.0, 0, None));
        let steering = matches!(order, ORDER_LEFT..=ORDER_PUNCH) || (ORDER_GESTURE..ORDER_GESTURE + Stunt::GESTURES.len() as u16).contains(&order);
        if steering && order != ORDER_FLOWERS {
            self.net.steered = Some((from, now));
        }
        match order {
            o if (ORDER_PRANK..ORDER_PRANK + PRANKS.len() as u16).contains(&o) => {
                let i = o - ORDER_PRANK;
                if i == 0 {
                    self.net.prank_until = now + 40.0;
                }
                self.pet.prank(i as u8, &mut self.props, &mut self.mis);
                self.show_emote(Emote::Laugh);
                self.show_says(format!("{who} xúi mình {} nè, hihi!", PRANKS[i as usize]));
            }
            ORDER_LEFT => self.pet.steer_step(-1.0, 0.0, REMOTE_STEP),
            ORDER_RIGHT => self.pet.steer_step(1.0, 0.0, REMOTE_STEP),
            ORDER_NORTH => self.pet.steer_step(0.0, -1.0, REMOTE_STEP),
            ORDER_SOUTH => self.pet.steer_step(0.0, 1.0, REMOTE_STEP),
            ORDER_JUMP => self.pet.steer_jump(),
            ORDER_DOWN => self.pet.steer_down(),
            ORDER_ROLL => self.pet.steer_roll(),
            ORDER_CRAWL => self.pet.steer_crawl(),
            ORDER_FLIP => self.pet.steer_flip(),
            o if (ORDER_GESTURE..ORDER_GESTURE + Stunt::GESTURES.len() as u16).contains(&o) => {
                self.pet.want_stunt(Stunt::GESTURES[(o - ORDER_GESTURE) as usize], &mut self.props, &mut self.mis);
            }
            ORDER_GRAB => self.hand_act(HandAct::Grab),
            ORDER_TOSS => self.hand_act(HandAct::Toss),
            ORDER_KICK => self.hand_act(HandAct::Kick),
            ORDER_PUNCH => self.hand_act(HandAct::Punch),
            ORDER_HURT => {
                self.pet.brain.like(-3.0);
                self.pet.needs.bump(-5.0);
                self.show_emote(Emote::Angry);
                self.show_says(format!("Pet của {who} đánh mình văng đi, đau quá!"));
            }
            ORDER_FLOWERS => {
                self.pet.want_stunt(Stunt::Flowers, &mut self.props, &mut self.mis);
                self.show_says(format!("{who} gửi tặng bạn bó hoa nè!"));
            }
            ORDER_GIFT_FLOWERS => {
                self.show_emote(Emote::Love);
                self.show_says(format!("Pet của {who} tặng bạn bó hoa nè!"));
            }
            o if (ORDER_GIFT_GESTURE..ORDER_GIFT_GESTURE + GESTURE_LABELS.len() as u16).contains(&o) => {
                self.show_says(format!("Pet của {who} gửi bạn: {}", GESTURE_LABELS[(o - ORDER_GIFT_GESTURE) as usize].to_lowercase()));
            }
            ORDER_PET => {
                self.pet.set_happy(2.0);
                self.show_emote(Emote::Love);
                self.show_says(format!("{who} vuốt ve mình!"));
            }
            ORDER_HEART => {
                self.show_emote(Emote::Heart);
                if now > self.net.heart_t {
                    self.net.heart_t = now + 60.0;
                    self.pet.brain.like(1.0);
                }
                self.show_says(format!("{who} thả tim cho mình!"));
            }
            o if (ORDER_EMOTE..ORDER_EMOTE + Emote::ALL.len() as u16).contains(&o) => {
                if let Some(e) = Emote::from_index((o - ORDER_EMOTE) as usize) {
                    self.show_emote(e);
                    self.show_says(format!("{who}: {}", e.name()));
                }
            }
            o => {
                if let Some((id, label)) = REMOTE.iter().find(|(id, _)| *id == o as u32) {
                    self.show_says(format!("{who} bảo: {}", label.to_lowercase()));
                    self.act(*id);
                }
            }
        }
    }

    /// Rock-paper-scissors: a challenge gets an automatic answer from our pet.
    fn remote_game(&mut self, from: u8, text: &str) {
        if text.starts_with("duel") {
            self.remote_duel(from, text);
            return;
        }
        if text.starts_with("calm") {
            self.remote_calm(from, text);
            return;
        }
        let Some(lan) = &self.net.lan else { return };
        let who = self.lan_name(from);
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

    /// Quiet scenes with the room: `calm|kind|seed` invites everyone. Each member taking part sends
    /// `calm_in|seed` every few seconds, `calm_out|seed` on leaving, `calm_k|seed` for a knock on the
    /// wooden fish and `calm_p|seed` for a push on the swing.
    fn remote_calm(&mut self, from: u8, text: &str) {
        let f: Vec<&str> = text.split('|').collect();
        let num = |i: usize| f.get(i).and_then(|v| v.parse::<u64>().ok());
        if f[0] == "calm" {
            let (Some(kind), Some(seed)) = (num(1).and_then(|c| crate::calm::CalmKind::from_code(c as u8)), num(2)) else { return };
            if self.calm.as_ref().is_some_and(|c| c.seed == seed) {
                return;
            }
            let who = self.lan_name(from);
            let area = self.world.monitor_at(self.pet.x as i32, self.pet.y as i32 - 1).map_or(self.world.virt, |m| m.work);
            let head = (self.pet.x, self.pet.y - self.pet.body_h());
            let now = self.now();
            let line = format!("{who} rủ bạn {}", kind.verb());
            let card = Invite::card(&line, "Bấm dấu tích để vào cùng.", 0x2E8B7A, head, area, self.win.dpi_scale(), now + 60.0);
            self.net.calm_card = Some((card, kind, seed));
            self.tray.notify("Có lời mời thư giãn", &format!("{line}."));
            return;
        }
        let (Some(what), Some(seed)) = (f[0].strip_prefix("calm_"), num(1)) else { return };
        if let Some(c) = &mut self.calm {
            c.remote(from, what, seed);
        }
    }

    /// Arcade matches between two computers: `duel|game|level|seed` invites everyone, then
    /// `duel_ok|seed` to join, `duel_full|seed` when someone else got it first, `duel_s|seed|
    /// score|done` while playing and `duel_q|seed` to leave.
    fn remote_duel(&mut self, from: u8, text: &str) {
        let who = self.lan_name(from);
        let f: Vec<&str> = text.split('|').collect();
        let num = |i: usize| f.get(i).and_then(|v| v.parse::<u64>().ok());
        match (f[0], num(1)) {
            ("duel", _) => {
                let kind = match f.get(1) {
                    Some(&"s") => GameKind::Shooter,
                    Some(&"b") => GameKind::Blocks,
                    Some(&"c") => GameKind::Badminton,
                    _ => return,
                };
                let (Some(level), Some(seed)) = (num(2), num(3)) else { return };
                let level = (level as u32).clamp(1, games::LEVELS);
                let name = match kind {
                    GameKind::Shooter => "Bắn máy bay",
                    GameKind::Badminton => "Cầu lông",
                    _ => "Xếp hình",
                };
                let area = self.world.monitor_at(self.pet.x as i32, self.pet.y as i32 - 1).map_or(self.world.virt, |m| m.work);
                let head = (self.pet.x, self.pet.y - self.pet.body_h());
                let now = self.now();
                let detail = if kind == GameKind::Badminton { "Bấm dấu tích để vào sân đánh với nhau.".to_string() } else { format!("Bàn {level}. Bấm dấu tích để vào trận.") };
                let card = Invite::card(&format!("{who} rủ đấu {name}"), &detail, 0x6B6377, head, area, self.win.dpi_scale(), now + 30.0);
                self.net.duel = Some((card, from, kind, level, seed));
                self.tray.notify("Có người rủ đấu game", &format!("{who} rủ đấu {name}."));
                self.show_emote(Emote::Surprised);
            }
            ("duel_ok", Some(seed)) => {
                let got = self.game.as_mut().is_some_and(|g| g.rival_joined(from, &who, seed));
                if got {
                    self.pet_says(format!("{who} vào trận rồi!"));
                } else if let Some(lan) = &self.net.lan {
                    lan.game(from, &format!("duel_full|{seed}"));
                }
            }
            ("duel_full", Some(seed)) => {
                if let Some(g) = &mut self.game {
                    g.refused(seed);
                }
            }
            ("duel_s", Some(seed)) => {
                if let (Some(g), Some(score)) = (&mut self.game, num(2)) {
                    g.rival_score(from, seed, score as u32, f.get(3) == Some(&"1"));
                }
            }
            ("bm", Some(seed)) => {
                if let Some(g) = &mut self.game {
                    g.court_msg(from, seed, &f[2..]);
                }
            }
            ("duel_q", Some(seed)) => {
                if let Some(g) = &mut self.game {
                    g.rival_quit(from, seed);
                }
            }
            _ => {}
        }
    }

    /// Sends what the arcade has for the other player of a match.
    pub(crate) fn send_duel(&self, outs: Vec<games::Out>) {
        let Some(lan) = &self.net.lan else { return };
        for o in outs {
            match o {
                games::Out::Invite { kind, level, seed } => {
                    let k = match kind {
                        GameKind::Shooter => "s",
                        GameKind::Badminton => "c",
                        _ => "b",
                    };
                    lan.game(0, &format!("duel|{k}|{level}|{seed}"));
                }
                games::Out::Score { to, seed, score, done } => lan.game(to, &format!("duel_s|{seed}|{score}|{}", done as u8)),
                games::Out::Quit { to, seed } => lan.game(to, &format!("duel_q|{seed}")),
                games::Out::Court { to, seed, text } => lan.game(to, &format!("bm|{seed}|{text}")),
            }
        }
    }

    /// Someone else of the room is there to play a match against.
    pub(crate) fn can_duel(&self) -> bool {
        self.net.lan.as_ref().is_some_and(|l| l.me != 0 && l.members.iter().any(|m| m.id != l.me))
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
            let mut pad = Pad::new(self.win.dpi_scale());
            let side = self.ch.body_px().0 / 2.0 + pad.width() / 2.0 + 10.0 * self.win.dpi_scale();
            self.drop_pad(&mut pad, side);
            self.net.pad = Some(pad);
            self.pet_says("Bấm nút trên tay cầm, hoặc bấm vào nó rồi dùng phím: mũi tên, Space, S, R, B, X, C, F, P. Bấm H để xem phím tắt.".into());
        } else {
            self.net.pad = None;
        }
    }

    /// The room strip at the bottom of the pet menu: join with a PIN, or create a room; inside a
    /// room, its PIN and IP (host) or name, the room menu and leave.
    pub(crate) fn lan_bar(&mut self) -> Bar {
        let now = self.now();
        // Auto / steer-by-hand switch, lit while steering.
        let steer = (LAN_STEER, bubble::ICON_PAD, if self.pet.manual { 0xFFFF_B703 } else { 0xFFC8_C8CC });
        match &self.net.lan {
            None => {
                if self.net.finder.as_ref().is_none_or(|(_, until)| now > *until) {
                    self.net.finder = Some((Finder::start(), now + 120.0));
                }
                Bar {
                    hint: Some("Mã PIN hoặc mã phòng"),
                    info: String::new(),
                    tap: None,
                    name: false,
                    buttons: vec![(LAN_QUICK, bubble::ICON_JOIN, 0xFF5A_A9E6), (LAN_CREATE, bubble::ICON_CREATE, 0xFF3F_9E52)],
                }
            }
            Some(lan) if lan.me == 0 => Bar { hint: None, info: "Đang vào phòng".into(), tap: None, name: false, buttons: vec![(LAN_LEAVE, bubble::ICON_LEAVE, 0xFFFF_4D6D)] },
            Some(lan) => {
                // The PIN box keeps showing the room's PIN; clicking it opens the room menu.
                let pin = lan.pin.clone().or_else(|| self.net.room_pin.clone()).unwrap_or_default();
                let info = match &lan.cloud {
                    Some(code) if pin.is_empty() => format!("{code}  {}/{}", lan.members.len(), lan::MAX_PETS),
                    Some(code) => format!("{code} {pin}  {}/{}", lan.members.len(), lan::MAX_PETS),
                    None => format!("PIN {pin}  {}/{}", lan.members.len(), lan::MAX_PETS),
                };
                Bar { hint: None, info, tap: Some(LAN_MENU), name: false, buttons: vec![steer, (LAN_LEAVE, bubble::ICON_LEAVE, 0xFFFF_4D6D)] }
            }
        }
    }

    /// Tells a member that our pet hit theirs while it visited us.
    pub(crate) fn send_hurt(&self, to: u8) {
        if let Some(lan) = &self.net.lan {
            lan.order(to, ORDER_HURT);
        }
    }

    /// Tosses the gamepad out of the pet: it pops up from the pet's middle and lands beside it.
    fn drop_pad(&self, pad: &mut Pad, side: f32) {
        let area = self.world.monitor_at(self.pet.x as i32, self.pet.y as i32 - 1).map_or(self.world.virt, |m| m.work);
        let half = pad.width() / 2.0;
        let (_, body_h) = self.ch.body_px();
        let x = (self.pet.x + side).clamp(area.left as f32 + half, area.right as f32 - half);
        let top = (self.pet.y - body_h * 0.6 - pad.height() / 2.0).max(area.top as f32);
        pad.drop_at(x, top, -650.0 * self.win.dpi_scale());
    }

    /// Lets the gamepads fall, and keeps the pet walking while an arrow is held.
    pub(crate) fn steer_tick(&mut self, dt: f32) {
        let now = self.now();
        if self.net.remote_pad.is_some() && self.net.lan.as_ref().is_none_or(|l| l.me == 0) {
            self.net.remote_pad = None;
        }
        if !self.pet.manual {
            self.net.pad = None;
        }
        let floor = self.world.monitor_at(self.pet.x as i32, self.pet.y as i32 - 1).map_or(self.world.virt, |m| m.work).bottom as f32;
        let world = &self.world;
        let land = |x: f32, b0: f32, b1: f32| world.find_landing(x, b0, b1).map(|s| s.y as f32);
        if let Some((to, pad, sent)) = &mut self.net.remote_pad {
            pad.step(dt, land, floor);
            let order = pad.pressed().and_then(move_order);
            if let (Some(o), Some(lan)) = (order.filter(|_| now - *sent > 0.2), &self.net.lan) {
                lan.order(*to, o);
                *sent = now;
            }
        }
        if let Some(pad) = &mut self.net.pad {
            pad.step(dt, land, floor);
            if let Some((dx, dy)) = pad.pressed().and_then(PadKey::dir) {
                self.pet.steer_step(dx, dy, 24.0);
            }
        }
    }

    /// Sends the sounds our pet just made to the member who interacted with it, so they hear
    /// the reaction too (a few bytes each, at most 12 per interaction).
    pub(crate) fn echo_sounds(&mut self, played: &[Sfx], looping: Option<Sfx>) {
        let now = self.now();
        let Some((to, until, sent, last_loop)) = &mut self.net.echo else { return };
        let Some(lan) = self.net.lan.as_ref().filter(|_| now < *until) else {
            self.net.echo = None;
            return;
        };
        let who = who_of(&self.cfg).code();
        let fresh_loop = looping.filter(|l| *last_loop != Some(*l));
        *last_loop = looping;
        for &s in played.iter().chain(fresh_loop.iter()).filter(|s| **s != Sfx::Step) {
            if *sent >= 12 {
                break;
            }
            lan.sfx(*to, s as u8, who);
            *sent += 1;
        }
    }

    /// A gamepad needs smooth frames while it falls or is dragged.
    pub(crate) fn pads_busy(&self) -> bool {
        self.net.pad.as_ref().is_some_and(|p| p.busy()) || self.net.remote_pad.as_ref().is_some_and(|p| p.1.busy())
    }

    pub(crate) fn pad_dragging(&self) -> bool {
        self.net.pad.as_ref().is_some_and(|p| p.dragging()) || self.net.remote_pad.as_ref().is_some_and(|p| p.1.dragging())
    }

    /// Opens the trash bin lid under a dragged gamepad; true when it was let go into the bin.
    fn pad_bin(&mut self, out: PadOut) -> bool {
        match out {
            PadOut::Drag(x, y) => {
                let open = self.props.bin_hit(x, y);
                if let Some(b) = &mut self.props.bin {
                    b.open = open;
                }
                false
            }
            PadOut::Drop(x, y) => {
                if let Some(b) = &mut self.props.bin {
                    b.open = false;
                }
                let binned = self.props.bin_hit(x, y);
                if binned {
                    self.sound.play(Sfx::Drop);
                }
                binned
            }
            _ => false,
        }
    }

    /// Picks which pet of the room the interaction bubbles act on: asks by name when there are
    /// several. False when nobody was picked.
    pub(crate) fn pick_friend(&mut self) -> bool {
        let Some(lan) = self.net.lan.as_ref().filter(|l| l.me != 0) else { return false };
        let others: Vec<(u8, String)> = lan.members.iter().filter(|m| m.id != lan.me).map(|m| (m.id, m.name.clone())).collect();
        let to = match others.len() {
            0 => {
                self.pet_says("Phòng chưa có ai khác.".into());
                return false;
            }
            1 => others[0].0,
            _ => {
                let mut items = vec![Item::Info("Tương tác với ai?".into()), Item::Sep];
                items.extend(others.iter().map(|(id, name)| Item::Cmd(*id as u32, name.as_str(), self.net.target == *id)));
                match win::popup_menu(self.win.hwnd, &items) {
                    0 => return false,
                    id => id as u8,
                }
            }
        };
        self.net.target = to;
        true
    }

    /// Tooltips of the room bar buttons and of the bubbles acting on another member's pet.
    pub(crate) fn net_tip(&self, id: u32) -> String {
        match id {
            LAN_QUICK => return "Vào nhanh phòng đang mở".into(),
            LAN_CREATE => return "Tạo phòng mới".into(),
            LAN_LEAVE => return "Rời phòng".into(),
            LAN_STEER if self.pet.manual => return "Đang tự điều khiển pet, bấm để pet tự đi lại".into(),
            LAN_STEER => return "Tự điều khiển pet bằng phím mũi tên".into(),
            LAN_PUZZLE_SHOW => return "Mở lại bức đang ghép".into(),
            c if (LAN_PUZZLE..LAN_PUZZLE + PUZZLE_LABELS.len() as u32).contains(&c) => return PUZZLE_LABELS[(c - LAN_PUZZLE) as usize].into(),
            _ => {}
        }
        let Some(lan) = &self.net.lan else { return String::new() };
        if !(LAN0..LAN0 + PER * 256).contains(&id) {
            return String::new();
        }
        let who = lan.name_of(((id - LAN0) / PER) as u8);
        let control = |c: u32| A_CONTROL + REMOTE.iter().position(|r| r.0 == c).unwrap_or(0) as u32;
        match (id - LAN0) % PER {
            A_PET => format!("Vuốt ve pet của {who}"),
            A_HEART => format!("Thả tim cho {who}"),
            a if a == control(cmd::FEED) => format!("Cho pet của {who} ăn"),
            a if a == control(cmd::BATH) => format!("Tắm cho pet của {who}"),
            a if a == control(cmd::SLEEP) => format!("Cho pet của {who} đi ngủ"),
            a if a == control(cmd::THROW_BALL) => format!("Ném bóng cho pet của {who}"),
            A_STEER => format!("Điều khiển pet của {who}"),
            a if (A_PRANK..A_PRANK + PRANK_LABELS.len() as u32).contains(&a) => format!("{} - pet sang trêu {who}", PRANK_LABELS[(a - A_PRANK) as usize]),
            A_FLOWERS => format!("Tặng hoa cho {who}"),
            A_CHAT => format!("Nhắn tin cho {who}"),
            _ => String::new(),
        }
    }

    /// Bubbles of the jigsaw: back to the one put away, or a new picture cut in so many pieces.
    pub(crate) fn puzzle_items(&self) -> Vec<bubble::BubbleItem> {
        let item = |id: u32, icon: &'static [&'static str], color: u32| bubble::BubbleItem { id, icon: Icon::Rows(icon), enabled: true, color };
        let mut v = Vec::new();
        if self.net.puzzle.is_some() {
            v.push(item(LAN_PUZZLE_SHOW, bubble::ICON_PUZZLE, 0xFFFF_B703));
        }
        v.extend(bubble::ICON_PIECES.iter().zip([0xFF7C_E38B, 0xFF5A_A9E6, 0xFFF4_A259, 0xFFFF_7EB6]).enumerate().map(|(i, (icon, color))| item(LAN_PUZZLE + i as u32, icon, color)));
        v
    }

    /// Bubbles for the picked pet: pet, heart, feed, bath, bed, ball, steer, pranks, flowers, chat.
    pub(crate) fn friend_items(&self) -> Vec<bubble::BubbleItem> {
        let base = LAN0 + self.net.target as u32 * PER;
        let item = |a: u32, icon: &'static [&'static str], color: u32| bubble::BubbleItem { id: base + a, icon: Icon::Rows(icon), enabled: true, color };
        let control = |c: u32| A_CONTROL + REMOTE.iter().position(|r| r.0 == c).unwrap_or(0) as u32;
        vec![
            item(A_PET, bubble::ICON_CARE, 0xFFFF_7EB6),
            item(A_HEART, scene::emote_rows(Emote::Heart), 0xFFFF_4D6D),
            item(control(cmd::FEED), props::BOWL_FULL, 0xFFF4_A259),
            item(control(cmd::BATH), bubble::ICON_BATH, 0xFF5A_A9E6),
            item(control(cmd::SLEEP), bubble::ICON_BED, 0xFF9A_7BD0),
            item(control(cmd::THROW_BALL), props::BALL, 0xFFFF_B703),
            item(A_STEER, bubble::ICON_PAD, 0xFF7C_E38B),
            item(A_PRANK, bubble::ICON_CURSOR, 0xFF5A_A9E6),
            item(A_PRANK + 1, bubble::ICON_SCRATCH, 0xFFFF_4D6D),
            item(A_PRANK + 2, bubble::ICON_PAW, 0xFFF4_A259),
            item(A_PRANK + 3, bubble::ICON_HAND, 0xFFF4_A259),
            item(A_PRANK + 4, props::POOP, 0xFFC8_9A5E),
            item(A_FLOWERS, bubble::ICON_FLOWER, 0xFFFF_8FAB),
            item(A_CHAT, bubble::ICON_TALK, 0xFF5A_A9E6),
        ]
    }

    /// The line under the interaction bubbles: who they act on; clicking it picks another pet.
    pub(crate) fn friend_bar(&self) -> Option<Bar> {
        let lan = self.net.lan.as_ref()?;
        let many = lan.members.len() > 2;
        Some(Bar { hint: None, info: format!("Với: {}", lan.name_of(self.net.target)), tap: many.then_some(cmd::GROUP_FRIEND), name: false, buttons: Vec::new() })
    }

    /// Mouse or keys on the gamepad that steers another member's pet.
    pub(crate) fn remote_pad_event(&mut self, kind: EvKind, c: (f32, f32)) {
        let Some((to, pad, sent)) = &mut self.net.remote_pad else { return };
        let out = pad.event(kind, c);
        let order = match out {
            PadOut::Press(PadKey::Jump) => Some(ORDER_JUMP),
            PadOut::Press(PadKey::Sit) => Some(ORDER_DOWN),
            PadOut::Press(PadKey::Roll) => Some(ORDER_ROLL),
            PadOut::Press(PadKey::Crawl) => Some(ORDER_CRAWL),
            PadOut::Press(PadKey::Flip) => Some(ORDER_FLIP),
            PadOut::Press(PadKey::Gesture(i)) => Some(ORDER_GESTURE + i as u16),
            PadOut::Press(PadKey::Grab) => Some(ORDER_GRAB),
            PadOut::Press(PadKey::Toss) => Some(ORDER_TOSS),
            PadOut::Press(PadKey::Kick) => Some(ORDER_KICK),
            PadOut::Press(PadKey::Punch) => Some(ORDER_PUNCH),
            PadOut::Press(PadKey::Cover) => Some(ORDER_PRANK + 3),
            PadOut::Press(PadKey::Throw) => Some(ORDER_PRANK + 4),
            PadOut::Press(PadKey::Flowers) => Some(ORDER_FLOWERS),
            PadOut::Press(key) => move_order(key),
            _ => None,
        };
        if let (Some(o), Some(lan)) = (order, &self.net.lan) {
            lan.order(*to, o);
            *sent = self.start.elapsed().as_secs_f64();
        }
        if out == PadOut::Release(PadKey::Menu) || self.pad_bin(out) {
            self.net.remote_pad = None;
        }
        match out {
            PadOut::Press(PadKey::Help) => self.pet_says(KEYS_HELP.into()),
            PadOut::Press(PadKey::OpenMenu) => self.open_bubble(),
            PadOut::Press(PadKey::Chat) => {
                let to = self.net.remote_pad.as_ref().map(|r| r.0);
                self.quick_chat(to);
            }
            _ => {}
        }
    }

    /// Opens the typing bubble: to member `to`, else to the room (or our pet, out of a room).
    fn quick_chat(&mut self, to: Option<u8>) {
        if to.is_none() && self.net.lan.is_none() && !self.pet.human {
            self.pet_says("Pet chỉ trò chuyện được khi ở trong phòng.".into());
            return;
        }
        self.net.chat_to = to;
        self.speech.open_input();
    }

    /// Mouse or keys on our own gamepad.
    pub(crate) fn pad_event(&mut self, kind: EvKind, c: (f32, f32)) {
        let Some(pad) = &mut self.net.pad else { return };
        let out = pad.event(kind, c);
        match out {
            PadOut::Press(PadKey::Jump) => self.pet.steer_jump(),
            PadOut::Press(PadKey::Sit) => self.pet.steer_down(),
            PadOut::Press(PadKey::Roll) => self.pet.steer_roll(),
            PadOut::Press(PadKey::Crawl) => self.pet.steer_crawl(),
            PadOut::Press(PadKey::Flip) => self.pet.steer_flip(),
            PadOut::Press(PadKey::Cover) => self.pet.want_stunt(Stunt::Cover, &mut self.props, &mut self.mis),
            PadOut::Press(PadKey::Flowers) => self.pet.want_stunt(Stunt::Flowers, &mut self.props, &mut self.mis),
            PadOut::Press(PadKey::Throw) => self.pet.want_stunt(Stunt::Throw, &mut self.props, &mut self.mis),
            PadOut::Press(PadKey::Help) => self.pet_says(KEYS_HELP.into()),
            PadOut::Press(PadKey::Gesture(i)) => {
                if let Some(&g) = Stunt::GESTURES.get(i as usize) {
                    self.pet.want_stunt(g, &mut self.props, &mut self.mis);
                }
            }
            PadOut::Press(PadKey::Grab) => self.hand_act(HandAct::Grab),
            PadOut::Press(PadKey::Toss) => self.hand_act(HandAct::Toss),
            PadOut::Press(PadKey::Kick) => self.hand_act(HandAct::Kick),
            PadOut::Press(PadKey::Punch) => self.hand_act(HandAct::Punch),
            PadOut::Press(PadKey::OpenMenu) => self.open_bubble(),
            PadOut::Press(PadKey::Chat) => self.quick_chat(None),
            PadOut::Press(key) => {
                if let Some((dx, dy)) = key.dir() {
                    self.pet.steer_step(dx, dy, 24.0);
                }
            }
            PadOut::Release(PadKey::Menu) => self.open_bubble(),
            _ => {}
        }
        // Put away in the bin: the pet lives on its own again.
        if self.pad_bin(out) {
            self.set_manual(false);
            self.pet_says("Cất tay cầm rồi, mình tự đi chơi nha.".into());
        }
    }

    /// Creates a room right away.
    /// Turns staying in the VIP room on (looked for right away) or off.
    pub(crate) fn set_vip(&mut self, on: bool) {
        self.net.vip = on;
        if !on {
            return;
        }
        let now = self.now();
        // A VIP room already heard is joined right away; else listen a moment before opening it here.
        let heard = self.net.finder.as_ref().is_some_and(|(f, _)| f.rooms().iter().any(|r| r.vip));
        self.net.vip_t = if heard { now } else { now + VIP_LISTEN + self.rng.range(0.0, VIP_JITTER) as f64 };
        if self.net.lan.is_none() {
            self.pet_says("Đang tìm phòng VIP...".into());
        }
    }

    /// Keeps us in the VIP room: joins one heard on the network, else opens it here; of two
    /// opened at once, the one on the lower address stays.
    fn vip_tick(&mut self, now: f64) {
        if !self.net.vip {
            return;
        }
        match &mut self.net.finder {
            Some((_, until)) => *until = f64::MAX,
            None => self.net.finder = Some((Finder::start(), f64::MAX)),
        }
        if self.net.vip_t == 0.0 {
            // Back in the VIP room at start: first listen for it.
            self.net.vip_t = now + VIP_LISTEN + self.rng.range(0.0, VIP_JITTER) as f64;
        }
        if now < self.net.vip_t {
            return;
        }
        self.net.vip_skip.retain(|(_, t)| now < *t);
        let me = lan::local_ip();
        let mut rooms: Vec<std::net::SocketAddr> = self
            .net
            .finder
            .as_ref()
            .map(|(f, _)| f.rooms())
            .unwrap_or_default()
            .into_iter()
            .filter(|r| r.vip && r.count < lan::MAX_PETS && Some(r.addr.ip()) != me && !self.net.vip_skip.iter().any(|(a, _)| *a == r.addr))
            .map(|r| r.addr)
            .collect();
        rooms.sort();
        // A second copy on this computer (see `second_copy`) joins the first one's room here.
        if crate::second_copy() {
            let local = std::net::SocketAddr::new(std::net::Ipv4Addr::LOCALHOST.into(), lan::ROOM_PORT);
            rooms = if self.net.vip_skip.iter().any(|(a, _)| *a == local) { Vec::new() } else { vec![local] };
        }
        self.net.vip_t = now + 3.0;
        match &self.net.lan {
            None => {
                let wake = self.win.hwnd as usize;
                if let Some(&addr) = rooms.first() {
                    self.net.room_pin = Some(lan::VIP_PIN.into());
                    // Skipped for a while if it does not let us in (see `Event::Failed`).
                    self.net.vip_skip.push((addr, now));
                    self.net.lan = Some(Lan::join(addr, lan::VIP_PIN, self.lan_member(), wake));
                    self.net.vip_t = now + 10.0;
                } else {
                    match Lan::host_with(self.lan_member(), wake, Some(lan::VIP_PIN)) {
                        Ok(l) => self.net.lan = Some(l),
                        Err(_) => self.net.vip_t = now + 10.0,
                    }
                }
            }
            Some(l) if l.hosting && l.pin.as_deref() == Some(lan::VIP_PIN) && l.members.len() <= 1 => {
                if rooms.iter().any(|a| me.is_some_and(|me| a.ip() < me)) {
                    self.net.lan = None;
                    self.net.sync = Default::default();
                    self.net.vip_t = now;
                }
            }
            _ => {}
        }
    }

    /// Out of any room: listens for the VIP room, and tells the user when someone opens it.
    fn vip_watch(&mut self) {
        if self.net.lan.is_some() || self.net.vip {
            self.net.vip_heard = true;
            return;
        }
        match &mut self.net.finder {
            Some((_, until)) => *until = f64::MAX,
            None => self.net.finder = Some((Finder::start(), f64::MAX)),
        }
        let open = self.net.finder.as_ref().is_some_and(|(f, _)| f.rooms().iter().any(|r| r.vip));
        if open && !self.net.vip_heard {
            self.tray.notify("Phòng VIP đã mở", "Có người vừa vào phòng VIP. Bấm dấu tích trên thẻ cạnh pet để vào cùng.");
            let area = self.world.monitor_at(self.pet.x as i32, self.pet.y as i32 - 1).map_or(self.world.virt, |m| m.work);
            let head = (self.pet.x, self.pet.y - self.pet.body_h());
            let until = self.now() + 60.0;
            self.net.vip_card = Some(Invite::card("Phòng VIP vừa mở", "Bạn có muốn vào phòng VIP không? Bấm dấu tích để vào.", 0xB8860B, head, area, self.win.dpi_scale(), until));
            self.show_emote(Emote::Surprised);
        }
        self.net.vip_heard = open;
    }

    /// We are in the VIP room: hosting it under its PIN, or joined with that PIN.
    fn in_vip_room(&self) -> bool {
        let Some(lan) = &self.net.lan else { return false };
        let pin = if lan.hosting { lan.pin.as_deref() } else { self.net.room_pin.as_deref() };
        pin == Some(lan::VIP_PIN)
    }

    /// The Internet room server, or a word from the pet that there is none.
    fn cloud_server(&mut self) -> Option<String> {
        let s = lan::cloud_server(&self.cfg.rooms);
        if s.is_none() {
            self.pet_says("Chưa có máy chủ phòng Internet. Thêm dòng rooms=<địa chỉ> vào file cài đặt.".into());
        }
        s
    }

    /// Opens a room on the Internet room server with a new room code, and a PIN unless it is public.
    fn cloud_create(&mut self, public: bool) {
        if self.net.lan.is_some() {
            return;
        }
        let Some(server) = self.cloud_server() else { return };
        let (code, pin) = (lan::new_code(), if public { String::new() } else { lan::new_pin() });
        self.net.lan = Some(Lan::cloud(&server, &code, &pin, true, self.lan_member(), self.win.hwnd as usize));
        self.pet_says("Đang mở phòng Internet...".into());
    }

    /// Joins the Internet room `code` with its PIN.
    fn cloud_join(&mut self, code: &str, pin: &str) {
        let Some(server) = self.cloud_server() else { return };
        self.net.room_pin = Some(pin.to_string());
        self.net.lan = Some(Lan::cloud(&server, code, pin, false, self.lan_member(), self.win.hwnd as usize));
        self.pet_says("Đang vào phòng Internet...".into());
    }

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
    /// goes straight to that computer, "k7m2qx 123456" joins that Internet room.
    pub(crate) fn quick_join(&mut self, text: &str) {
        if self.net.lan.is_some() {
            return;
        }
        let parts: Vec<&str> = text.split_whitespace().collect();
        // A room code alone: a public Internet room, which has no PIN.
        if let [only] = parts[..] {
            if let Some(code) = lan::read_code(only) {
                return self.cloud_join(&code, "");
            }
        }
        let pin = parts.iter().rev().find(|p| p.len() == 6 && p.chars().all(|c| c.is_ascii_digit()));
        let Some(pin) = pin.map(|p| p.to_string()) else {
            self.pet_says("Nhập mã PIN 6 số của phòng nhé.".into());
            return;
        };
        if let Some(code) = parts.iter().find_map(|p| lan::read_code(p)) {
            return self.cloud_join(&code, &pin);
        }
        self.net.room_pin = Some(pin.clone());
        if let Some(addr) = parts.iter().find_map(|p| lan::parse_addr(p)) {
            self.net.lan = Some(Lan::join(addr, &pin, self.lan_member(), self.win.hwnd as usize));
            self.pet_says("Đang vào phòng...".into());
            return;
        }
        if parts.len() > 1 {
            self.pet_says("Nhập IP mạng nội bộ hoặc mã phòng Internet kèm PIN, vd 192.168.1.5 123456".into());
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
                Item::Info("Chơi cùng pet qua mạng LAN hoặc Internet".into()),
                Item::Cmd(LAN_ROOM, "Tạo phòng hoặc vào phòng", false),
                Item::Cmd(LAN_CLOUD, "Tạo phòng Internet", false),
                Item::Cmd(LAN_PUBLIC, "Tạo phòng công khai", false),
                Item::Cmd(LAN_VIP, if self.net.vip { "Đang tìm phòng VIP" } else { "Vào phòng VIP" }, self.net.vip),
            ];
        };
        if lan.me == 0 {
            return vec![Item::Info("Đang vào phòng".into()), Item::Cmd(LAN_LEAVE, "Hủy", false)];
        }
        let vip = self.in_vip_room();
        let open = lan.cloud.is_some() && lan.pin.as_deref().or(self.net.room_pin.as_deref()) == Some("");
        let title = match &lan.cloud {
            _ if vip => format!("Phòng VIP, {}/{} pet", lan.members.len(), lan::MAX_PETS),
            Some(_) if open => format!("Phòng công khai của {}, {}/{} pet", lan.room_name(), lan.members.len(), lan::MAX_PETS),
            Some(_) => format!("Phòng Internet của {}, {}/{} pet", lan.room_name(), lan.members.len(), lan::MAX_PETS),
            None => format!("Phòng của {}, {}/{} pet", lan.room_name(), lan.members.len(), lan::MAX_PETS),
        };
        let mut v = vec![Item::Info(title)];
        if let Some(code) = &lan.cloud {
            v.push(Item::Info(format!("Mã phòng: {code}")));
        }
        if let Some(pin) = lan.pin.as_ref().filter(|p| !p.is_empty()) {
            v.push(Item::Info(format!("Mã PIN: {pin}")));
            if let Some(ip) = lan::local_ip().filter(|_| lan.cloud.is_none()) {
                let addr = if lan.port == lan::ROOM_PORT { ip.to_string() } else { format!("{ip}:{}", lan.port) };
                v.push(Item::Info(format!("IP máy này: {addr}")));
            }
        }
        v.push(Item::Sep);
        let emotes = |m: u32| -> Vec<Item<'static>> {
            // The heart has its own item ("Thả tim").
            Emote::ALL.iter().enumerate().filter(|(_, e)| **e != Emote::Heart).map(|(i, e)| Item::Cmd(LAN0 + m * PER + A_EMOTE + i as u32, e.name(), false)).collect()
        };
        for m in lan.members.iter().filter(|m| m.id != lan.me) {
            let id = m.id as u32;
            let base = LAN0 + id * PER;
            let mut sub: Vec<Item> = vec![Item::Info(format!("{}, {}", m.kind, m.status)), Item::Sep];
            sub.extend([
                Item::Cmd(base + A_CHAT, "Nhắn tin", false),
                Item::Cmd(NICK0 + id - 1, "Đặt biệt danh", false),
                Item::Sub("Gửi biểu cảm", emotes(id)),
                Item::Cmd(base + A_PET, "Vuốt ve", false),
                Item::Cmd(base + A_HEART, "Thả tim", false),
                Item::Cmd(base + A_FLOWERS, "Tặng hoa", false),
                Item::Cmd(base + A_STEER, "Di chuyển pet này", false),
                Item::Sub("Cử chỉ tay", GESTURE_LABELS.iter().zip(A_GESTURES).map(|(t, a)| Item::Cmd(base + a, t, false)).collect()),
                Item::Sub("Phá hoại", PRANK_LABELS.iter().enumerate().map(|(i, t)| Item::Cmd(base + A_PRANK + i as u32, t, false)).collect()),
                Item::Sub("Điều khiển", REMOTE.iter().enumerate().map(|(i, (_, t))| Item::Cmd(base + A_CONTROL + i as u32, t, false)).collect()),
                Item::Sub("Oẳn tù tì", RPS.iter().enumerate().map(|(i, t)| Item::Cmd(base + A_RPS + i as u32, t, false)).collect()),
            ]);
            if lan.hosting {
                sub.extend([Item::Sep, Item::Cmd(base + A_KICK, "Mời ra khỏi phòng", false)]);
            }
            v.push(Item::Sub(self.nickname(&m.name).unwrap_or(&m.name), sub));
        }
        if lan.members.len() <= 1 {
            v.push(Item::Info("Chưa có ai khác trong phòng".into()));
        }
        let mut jigsaw = Vec::new();
        if self.net.puzzle.as_ref().is_some_and(|p| p.hidden) {
            jigsaw.extend([Item::Cmd(LAN_PUZZLE_SHOW, "Mở lại bức đang ghép", false), Item::Sep]);
        }
        jigsaw.extend(PUZZLE_LABELS.iter().enumerate().map(|(i, t)| Item::Cmd(LAN_PUZZLE + i as u32, t, false)));
        v.extend([Item::Sep, Item::Sub("Ghép hình cả phòng", jigsaw), Item::Cmd(LAN_DRAW, "Vẽ lên màn hình", self.net.drawing())]);

        v.extend([Item::Sep, Item::Cmd(LAN_LEAVE, if lan.hosting { "Đóng phòng" } else { "Rời phòng" }, false)]);
        v
    }

    /// Runs a LAN menu command.
    pub(crate) fn lan_command(&mut self, id: u32) {
        if (NICK0..NICK0 + lan::MAX_PETS as u32).contains(&id) {
            let to = (id - NICK0 + 1) as u8;
            self.net.nick_for = Some(to);
            self.net.chat_to = None;
            self.speech.open_input();
            self.pet_says(format!("Gõ biệt danh cho {}, gõ - để bỏ biệt danh.", self.lan_name(to)));
            return;
        }
        match id {
            LAN_ROOM => return self.lan_connect(),
            LAN_LEAVE => {
                self.set_vip(false);
                return self.lan_leave(Some("Đã rời phòng.".into()));
            }
            LAN_VIP => return self.set_vip(true),
            LAN_HOME => return self.come_home(),
            LAN_STEER => return self.set_manual(!self.pet.manual),
            LAN_CLOUD => return self.cloud_create(false),
            LAN_PUBLIC => return self.cloud_create(true),
            LAN_CREATE => return self.lan_create(),
            LAN_PUZZLE_SHOW => {
                if let Some(p) = &mut self.net.puzzle {
                    p.show();
                }
                return;
            }
            LAN_DRAW => {
                match &mut self.net.canvas {
                    // Open to show someone else's drawing: the user gets a pen too.
                    Some(c) if !c.drawing => c.take_pen(),
                    Some(_) => {
                        self.net.canvas = None;
                        self.net.canvas_off = true;
                    }
                    None => {
                        self.net.canvas_off = false;
                        self.open_canvas(true);
                        self.pet_says("Vẽ gì cũng được, cả phòng cùng thấy. Bấm Đóng để cất bút.".into());
                    }
                }
                return;
            }
            c if (LAN_PUZZLE..LAN_PUZZLE + puzzle::SIZES.len() as u32).contains(&c) => return self.new_puzzle(puzzle::SIZES[(c - LAN_PUZZLE) as usize]),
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
            _ => {}
        }
        let Some(lan) = &self.net.lan else { return };
        let (member, action) = ((id - LAN0) / PER, (id - LAN0) % PER);
        let to = member as u8;
        let who = if to == 0 { "cả phòng".to_string() } else { self.lan_name(to) };
        match action {
            A_CHAT => {
                self.net.chat_to = Some(to);
                self.speech.open_input();
                self.pet_says(format!("Gõ tin nhắn gửi {who} nhé."));
            }
            A_PET => {
                lan.order(to, ORDER_PET);
                self.show_says(format!("Đã vuốt ve pet của {who}"));
            }
            A_HEART => {
                lan.order(to, ORDER_HEART);
                self.show_says(format!("Đã thả tim cho {who}"));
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
            A_STEER => {
                let k = self.win.dpi_scale();
                let mut pad = Pad::new(k);
                let side = -(self.ch.body_px().0 / 2.0 + pad.width() / 2.0 + 10.0 * k);
                self.drop_pad(&mut pad, side);
                self.net.remote_pad = Some((to, pad, 0.0));
                self.pet_says(format!("Tay cầm cho pet của {who} rơi xuống rồi, nút giữa hoặc thùng rác để cất."));
            }
            // Shown by our pet's figure on that member's screen only: here just a notice.
            a if A_GESTURES.contains(&a) => {
                let i = A_GESTURES.iter().position(|&g| g == a).unwrap_or(0);
                lan.order(to, ORDER_GIFT_GESTURE + i as u16);
                self.send_gift(to, Stunt::GESTURES[i]);
                self.show_says(format!("Đã gửi {who}: {}", GESTURE_LABELS[i].to_lowercase()));
            }
            A_FLOWERS => {
                lan.order(to, ORDER_GIFT_FLOWERS);
                self.send_gift(to, Stunt::Flowers);
                self.show_says(format!("Đã tặng {who} bó hoa"));
            }
            a if (A_PRANK..A_PRANK + PRANKS.len() as u32).contains(&a) => {
                let i = (a - A_PRANK) as usize;
                self.send_prank(to, i as u8);
                self.show_says(format!("Pet đã sang {} {who}", PRANKS[i]));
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
        // The movie field's delay carries 1 when the sender switches from a video already playing.
        let change = self.net.cinema.is_some() as u32;
        if let Some(lan) = self.net.lan.as_ref().filter(|l| l.me != 0) {
            lan.movie(url, change);
        }
        self.open_cinema(url);
        true
    }

    /// The monitor work area the pet is on.
    fn pet_area(&self) -> RECT {
        self.world.monitor_at(self.pet.x as i32, self.pet.y as i32 - 1).map_or(self.world.virt, |m| m.work)
    }

    /// Timers of the jigsaw and the canvas, and what they send to the room.
    fn room_play_tick(&mut self, dt: f32, now: f64) {
        if self.net.puzzle_invite.as_ref().is_some_and(|p| now > p.0.until) {
            self.net.puzzle_invite = None;
        }
        let mut sends: Vec<(bool, u8, Vec<u8>)> = Vec::new();
        let mut cheer = false;
        if let Some(p) = &mut self.net.puzzle {
            p.tick(dt);
            sends.extend(p.take_out().into_iter().map(|(to, d)| (true, to, d)));
            cheer = p.cheer();
        }
        if let Some(c) = &mut self.net.canvas {
            c.tick(dt);
            sends.extend(c.take_out().into_iter().map(|(to, d)| (false, to, d)));
        }
        if let Some(lan) = self.net.lan.as_ref().filter(|l| l.me != 0) {
            for (jigsaw, to, d) in sends {
                if jigsaw {
                    lan.puzzle(to, d);
                } else {
                    lan.draw(to, d);
                }
            }
        }
        if cheer {
            self.show_emote(Emote::Love);
            self.sound.play(Sfx::Happy);
            self.pet_says("Ghép xong rồi, đẹp quá!".into());
        }
    }

    fn remote_puzzle(&mut self, from: u8, data: &[u8], now: f64) {
        let Some(msg) = puzzle::Msg::decode(data) else { return };
        if let puzzle::Msg::Start { id, cols, rows, .. } = &msg {
            if self.net.puzzle.as_ref().is_some_and(|p| p.id == *id) {
                return;
            }
            let who = self.lan_name(from);
            let n = *cols as usize * *rows as usize;
            let head = (self.pet.x, self.pet.y - self.pet.body_h());
            let card = Invite::card(&format!("{who} rủ cả phòng ghép hình"), &format!("{n} mảnh. Bấm dấu tích để cùng ghép."), 0x6B6377, head, self.pet_area(), self.win.dpi_scale(), now + 120.0);
            self.net.puzzle_invite = Some((card, from, data.to_vec()));
            self.tray.notify("Ghép hình cả phòng", &format!("{who} rủ cả phòng ghép hình {n} mảnh."));
            self.show_emote(Emote::Surprised);
            return;
        }
        if let Some(p) = &mut self.net.puzzle {
            p.receive(from, msg);
        }
    }

    fn remote_draw(&mut self, from: u8, data: &[u8]) {
        let Some(msg) = draw::Msg::decode(data) else { return };
        if self.net.canvas.is_none() {
            if self.net.canvas_off || !matches!(msg, draw::Msg::Stroke { .. }) {
                return;
            }
            self.open_canvas(false);
            let who = self.lan_name(from);
            self.pet_says(format!("{who} đang vẽ lên màn hình!"));
        }
        if let Some(c) = &mut self.net.canvas {
            c.receive(from, msg);
        }
    }

    fn open_canvas(&mut self, drawing: bool) {
        let me = self.net.lan.as_ref().map_or(0, |l| l.me);
        self.net.canvas = Some(draw::Canvas::open(self.pet_area(), self.win.dpi_scale(), me, drawing));
    }

    /// A new jigsaw of about `n` pieces from a picture the user picks, for the whole room.
    fn new_puzzle(&mut self, n: u32) {
        let Some(me) = self.net.lan.as_ref().map(|l| l.me).filter(|&m| m != 0) else { return };
        let Some(path) = win::open_image_dialog(self.win.hwnd) else { return };
        match puzzle::prepare(&path, n) {
            Ok((cols, rows, jpeg)) => {
                let start = puzzle::Msg::Start { id: self.rng.next_u64() as u32, cols, rows, seed: self.rng.next_u64() as u32, jpeg }.encode();
                if let Some(lan) = &self.net.lan {
                    lan.puzzle(0, start.clone());
                }
                self.open_puzzle(me, &start);
                self.pet_says("Đã gửi ảnh cho cả phòng, cùng ghép nào!".into());
            }
            Err(e) => self.pet_says(e),
        }
    }

    /// Opens the jigsaw of `start` made by `owner`, in place of any other one.
    fn open_puzzle(&mut self, owner: u8, start: &[u8]) {
        let Some(lan) = &self.net.lan else { return };
        let me = lan.me;
        let names: Vec<(u8, String)> = lan.members.iter().map(|m| (m.id, m.name.clone())).collect();
        self.close_puzzle();
        let owner_name = if owner == me { "bạn".to_string() } else { self.lan_name(owner) };
        match puzzle::Puzzle::open(start, owner, &owner_name, me, names, self.pet_area(), self.win.dpi_scale()) {
            Some(mut p) => {
                if owner != me {
                    p.ask_state();
                }
                self.net.puzzle = Some(p);
            }
            None => self.pet_says("Không mở được bức ghép hình này.".into()),
        }
    }

    fn close_puzzle(&mut self) {
        let Some(mut p) = self.net.puzzle.take() else { return };
        p.leave();
        if let Some(lan) = self.net.lan.as_ref().filter(|l| l.me != 0) {
            for (to, d) in p.take_out() {
                lan.puzzle(to, d);
            }
        }
    }

    /// Mouse on the jigsaw, its invitation or the drawing canvas.
    fn room_play_event(&mut self, hwnd: usize, kind: EvKind, c: (f32, f32)) -> bool {
        if let Some((card, from, start)) = self.net.puzzle_invite.as_ref().filter(|p| p.0.hwnd() == hwnd) {
            if kind == EvKind::LUp {
                match card.click(c) {
                    Some(true) => {
                        let (from, start) = (*from, start.clone());
                        self.net.puzzle_invite = None;
                        self.open_puzzle(from, &start);
                    }
                    Some(false) => self.net.puzzle_invite = None,
                    None => {}
                }
            }
            return true;
        }
        if let Some(p) = self.net.puzzle.as_mut().filter(|p| p.owns(hwnd)) {
            match p.event(hwnd, kind, c) {
                puzzle::Ui::Close => self.close_puzzle(),
                puzzle::Ui::Hide => self.pet_says("Bức ghép hình vẫn chờ đó, mở lại trong Vui chơi, Ghép hình nhé.".into()),
                puzzle::Ui::None => {}
            }
            return true;
        }
        if let Some(cv) = self.net.canvas.as_mut().filter(|cv| cv.owns(hwnd)) {
            if cv.event(hwnd, kind, c) == draw::Ui::Close {
                self.net.canvas = None;
                self.net.canvas_off = true;
            }
            return true;
        }
        false
    }

    /// Mouse on the theater, the record player, or a video invitation.
    /// While the theater is open the pet walks over to watch it, now and again when it is free.
    fn movie_tick(&mut self, dt: f32) {
        self.pet.movie = self.net.cinema.as_ref().and_then(|c| c.screen_x());
        self.net.movie_cd -= dt;
        let free = self.pet.activity == crate::pet::Activity::None && matches!(self.pet.mode, crate::pet::Mode::Idle | crate::pet::Mode::Sit | crate::pet::Mode::Walk);
        if self.pet.movie.is_some() && free && self.net.movie_cd <= 0.0 && self.net.steered.is_none() {
            self.net.movie_cd = crate::pet::Pet::MOVIE_TIME + 30.0;
            self.pet.start_play(crate::pet::PlayKind::Movie, &mut self.props, &mut self.mis);
        }
    }

    pub(crate) fn cinema_event(&mut self, hwnd: usize, kind: EvKind, c: (f32, f32)) -> bool {
        if self.room_play_event(hwnd, kind, c) {
            return true;
        }
        if let Some((card, from, game, level, seed)) = self.net.duel.as_ref().filter(|d| d.0.hwnd() == hwnd) {
            if kind == EvKind::LUp {
                match card.click(c) {
                    Some(true) => {
                        let (from, game, level, seed) = (*from, *game, *level, *seed);
                        self.net.duel = None;
                        self.join_duel(from, game, level, seed);
                    }
                    Some(false) => self.net.duel = None,
                    None => {}
                }
            }
            return true;
        }
        if let Some((card, calm, seed)) = self.net.calm_card.as_ref().filter(|c| c.0.hwnd() == hwnd) {
            if kind == EvKind::LUp {
                match card.click(c) {
                    Some(true) => {
                        let (calm, seed) = (*calm, *seed);
                        self.net.calm_card = None;
                        self.start_calm(calm, Some(seed));
                    }
                    Some(false) => self.net.calm_card = None,
                    None => {}
                }
            }
            return true;
        }
        if let Some(card) = self.net.vip_card.as_ref().filter(|c| c.hwnd() == hwnd) {
            if kind == EvKind::LUp {
                match card.click(c) {
                    Some(true) => {
                        self.net.vip_card = None;
                        self.set_vip(true);
                    }
                    Some(false) => self.net.vip_card = None,
                    None => {}
                }
            }
            return true;
        }
        if let Some(inv) = self.net.invite.as_ref().filter(|i| i.hwnd() == hwnd) {
            if kind == EvKind::LUp {
                match inv.click(c) {
                    Some(true) => {
                        let url = inv.url.clone();
                        self.net.invite = None;
                        self.open_cinema(&url);
                    }
                    Some(false) => self.net.invite = None,
                    None => {}
                }
            }
            return true;
        }
        let Some(cin) = self.net.cinema.as_mut().filter(|cin| cin.owns(hwnd)) else { return false };
        match cin.event(kind, c) {
            Out::Nothing => {}
            Out::Closed => self.net.cinema = None,
            Out::Drag(x, y) => {
                let open = self.props.bin_hit(x, y);
                if let Some(b) = &mut self.props.bin {
                    b.open = open;
                }
            }
            Out::Drop(x, y) => {
                if self.props.bin_hit(x, y) {
                    self.net.cinema = None;
                    self.sound.play(Sfx::Drop);
                }
                if let Some(b) = &mut self.props.bin {
                    b.open = false;
                }
            }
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
        if let Some(id) = self.net.nick_for.take() {
            self.set_nickname(id, text);
            return true;
        }
        let to = self.net.chat_to.unwrap_or(0);
        lan.chat(to, text);
        let who = if to == 0 { "cả phòng".to_string() } else { self.lan_name(to) };
        self.speech.user_said(&if to == 0 { text.to_string() } else { format!("Gửi {who}: {text}") });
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
        assert!(A_EMOTE + (Emote::ALL.len() as u32) <= A_STEER && A_STEER < PER);
        assert!(A_CONTROL + (REMOTE.len() as u32) <= A_FLOWERS && A_FLOWERS < A_EMOTE);
        assert!(A_PRANK + (PRANKS.len() as u32) <= PER);
        // Gesture slots take no other action's id.
        let taken = |a: u32| {
            [A_CHAT, A_PET, A_HEART, A_VISIT, A_KICK, A_FLOWERS, A_STEER].contains(&a)
                || (A_RPS..A_RPS + 3).contains(&a)
                || (A_CONTROL..A_CONTROL + REMOTE.len() as u32).contains(&a)
                || (A_EMOTE..A_EMOTE + Emote::ALL.len() as u32).contains(&a)
                || (A_PRANK..A_PRANK + PRANKS.len() as u32).contains(&a)
        };
        assert!(A_GESTURES.iter().all(|&a| a < PER && !taken(a)));
        assert_eq!(A_GESTURES.len(), Stunt::GESTURES.len());
    }
}
