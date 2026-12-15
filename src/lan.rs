use std::collections::HashMap;
use std::io::{self, Read, Write};
use std::net::{IpAddr, Ipv4Addr, Shutdown, SocketAddr, TcpListener, TcpStream, UdpSocket};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use windows_sys::Win32::Security::Cryptography::{BCryptGenRandom, BCRYPT_USE_SYSTEM_PREFERRED_RNG};

use crate::win;
use crate::ws::Ws;

/// Pets in one room, the host's included.
pub const MAX_PETS: usize = 10;
/// UDP port rooms are announced on.
pub const DISCOVERY_PORT: u16 = 47821;
/// TCP port a room listens on (another free port when it is taken).
pub const ROOM_PORT: u16 = 47822;
/// Longest chat message, in characters.
pub const MAX_TEXT: usize = 250;

const MAGIC: &str = "MPETS1";
const MAX_NAME: usize = 24;
const MAX_STATUS: usize = 80;
/// Largest frame after joining (a visiting pet carries its pictures).
const MAX_FRAME: usize = 12 << 20;
/// Largest frame before the PIN is checked.
const MAX_HELLO: usize = 2048;
const PING_EVERY: Duration = Duration::from_secs(15);
const SILENCE: Duration = Duration::from_secs(45);
const HANDSHAKE: Duration = Duration::from_secs(8);
/// Wrong PINs from one address before it is shut out, and for how long.
const MAX_FAILS: u32 = 5;
const LOCKOUT: Duration = Duration::from_secs(60);
const HOST_ID: u8 = 1;
/// The PIN of the VIP room: a room that is always open on the local network while any
/// computer in it is on (see `Lan::host_with`).
pub const VIP_PIN: &str = "363636";

mod kind {
    pub const CHALLENGE: u8 = 1;
    pub const HELLO: u8 = 2;
    pub const WELCOME: u8 = 3;
    pub const REJECT: u8 = 4;
    pub const MEMBERS: u8 = 5;
    pub const STATUS: u8 = 6;
    pub const CHAT: u8 = 7;
    pub const ORDER: u8 = 8;
    pub const VISIT: u8 = 9;
    pub const VISIT_ANSWER: u8 = 10;
    pub const VISIT_OVER: u8 = 11;
    pub const PING: u8 = 12;
    pub const MOVIE: u8 = 13;
    pub const GAME: u8 = 14;
    pub const VOICE: u8 = 15;
    pub const SFX: u8 = 16;
    pub const STATE: u8 = 17;
    pub const LOOK: u8 = 18;
    pub const EFFECT: u8 = 19;
    pub const DRAG: u8 = 20;
    pub const HELD: u8 = 21;
    pub const SAY: u8 = 22;
    pub const PUZZLE: u8 = 23;
    pub const DRAW: u8 = 24;
    /// Opens an Internet room: `pin FIELD member`. The creator gets id 1.
    pub const CREATE: u8 = 25;
    /// The Internet room's creator sends member `to` away.
    pub const KICK: u8 = 26;
}

/// The Internet room server: the worker in `cloud/`, deployed with `npm run deploy`.
pub const CLOUD_SERVER: &str = "wss://mpets.pages.dev";

/// The Internet room server to use: `MPETS_ROOMS`, else the one in the settings, else `CLOUD_SERVER`.
pub fn cloud_server(configured: &str) -> Option<String> {
    let env = std::env::var("MPETS_ROOMS").unwrap_or_default();
    [env.trim(), configured.trim(), CLOUD_SERVER].into_iter().find(|s| !s.is_empty()).map(str::to_string)
}

/// A fresh Internet room code: 6 letters and digits, starting with a letter so it never reads as a PIN.
pub fn new_code() -> String {
    const LETTERS: &[u8] = b"abcdefghjkmnpqrstuvwxyz";
    const ALL: &[u8] = b"abcdefghjkmnpqrstuvwxyz23456789";
    let mut b = [0u8; 6];
    random(&mut b);
    b.iter().enumerate().map(|(i, x)| if i == 0 { LETTERS[*x as usize % LETTERS.len()] } else { ALL[*x as usize % ALL.len()] } as char).collect()
}

/// A public Internet room (one without a PIN), as the server's lobby lists it.
#[derive(Clone, Debug, PartialEq)]
pub struct PublicRoom {
    pub code: String,
    /// Its creator's pet.
    pub name: String,
    pub kind: String,
    pub count: usize,
}

/// Reads the lobby's list: `code FIELD name FIELD kind FIELD count` records.
fn parse_public(text: &str) -> Vec<PublicRoom> {
    text.split(RECORD)
        .filter_map(|r| {
            let mut it = r.split(FIELD);
            let code = read_code(it.next()?)?;
            let name = clean(it.next()?, MAX_NAME);
            let kind = clean(it.next()?, MAX_NAME);
            let count = it.next()?.parse::<usize>().ok()?.min(MAX_PETS);
            Some(PublicRoom { code, name: if name.is_empty() { "Pet".into() } else { name }, kind, count })
        })
        .take(50)
        .collect()
}

/// Keeps the list of public Internet rooms fresh while it lives, asking the server every few seconds.
pub struct Lobby {
    stop: Arc<AtomicBool>,
    rooms: Arc<Mutex<Vec<PublicRoom>>>,
}

impl Lobby {
    const EVERY: Duration = Duration::from_secs(5);

    pub fn start(server: &str) -> Lobby {
        let url = format!("{}/rooms", server.trim().trim_end_matches('/').replacen("wss://", "https://", 1).replacen("ws://", "http://", 1));
        let stop = Arc::new(AtomicBool::new(false));
        let rooms = Arc::new(Mutex::new(Vec::new()));
        {
            let (stop, rooms) = (stop.clone(), rooms.clone());
            std::thread::spawn(move || {
                while !stop.load(Ordering::Relaxed) {
                    if let Ok(body) = crate::update::http_get(&url) {
                        *rooms.lock().unwrap_or_else(|e| e.into_inner()) = parse_public(&String::from_utf8_lossy(&body));
                    }
                    let next = Instant::now() + Lobby::EVERY;
                    while Instant::now() < next && !stop.load(Ordering::Relaxed) {
                        std::thread::sleep(Duration::from_millis(100));
                    }
                }
            });
        }
        Lobby { stop, rooms }
    }

    /// The public rooms last heard of, newest first.
    pub fn rooms(&self) -> Vec<PublicRoom> {
        self.rooms.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }
}

impl Drop for Lobby {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

/// An Internet room code as typed: 3-32 letters, digits or '-', with at least one letter.
pub fn read_code(s: &str) -> Option<String> {
    let s = s.trim().to_ascii_lowercase();
    let ok = (3..=32).contains(&s.len()) && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') && s.chars().any(|c| c.is_ascii_lowercase());
    ok.then_some(s)
}

const FIELD: char = '\u{1f}';
const RECORD: char = '\u{1e}';

/// One message on the wire: `[u32 length][kind][from][to][data]`; `to` 0 means everyone.
#[derive(Clone, Debug, PartialEq)]
struct Frame {
    kind: u8,
    from: u8,
    to: u8,
    data: Vec<u8>,
}

impl Frame {
    fn new(kind: u8, to: u8, data: Vec<u8>) -> Self {
        Frame { kind, from: 0, to, data }
    }

    fn text(&self) -> String {
        String::from_utf8_lossy(&self.data).into_owned()
    }
}

fn write_frame(s: &mut impl Write, f: &Frame) -> io::Result<()> {
    let mut buf = Vec::with_capacity(7 + f.data.len());
    buf.extend_from_slice(&((3 + f.data.len()) as u32).to_le_bytes());
    buf.extend_from_slice(&[f.kind, f.from, f.to]);
    buf.extend_from_slice(&f.data);
    s.write_all(&buf)
}

fn read_frame(s: &mut impl Read, max: usize) -> io::Result<Frame> {
    let mut len = [0u8; 4];
    s.read_exact(&mut len)?;
    let len = u32::from_le_bytes(len) as usize;
    if !(3..=max).contains(&len) {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "bad frame size"));
    }
    let mut buf = vec![0u8; len];
    s.read_exact(&mut buf)?;
    Ok(Frame { kind: buf[0], from: buf[1], to: buf[2], data: buf[3..].to_vec() })
}

/// Text from another computer: no control characters, at most `max` characters.
fn clean(s: &str, max: usize) -> String {
    s.chars().filter(|c| !c.is_control()).take(max).collect::<String>().trim().to_string()
}

/// A pet in the room.
#[derive(Clone, Debug, PartialEq)]
pub struct Member {
    pub id: u8,
    pub name: String,
    /// What it is ("mèo", "người nữ"...).
    pub kind: String,
    /// How it is doing, shown in the room list.
    pub status: String,
}

impl Member {
    pub fn new(name: &str, kind: &str, status: &str) -> Self {
        Member { id: 0, name: clean(name, MAX_NAME), kind: clean(kind, MAX_NAME), status: clean(status, MAX_STATUS) }
    }

    fn encode(&self) -> String {
        format!("{}{FIELD}{}{FIELD}{}{FIELD}{}", self.id, self.name, self.kind, self.status)
    }

    fn decode(s: &str) -> Option<Member> {
        let mut it = s.split(FIELD);
        let id = it.next()?.parse().ok()?;
        let name = clean(it.next()?, MAX_NAME);
        let kind = clean(it.next().unwrap_or(""), MAX_NAME);
        let status = clean(it.next().unwrap_or(""), MAX_STATUS);
        Some(Member { id, name: if name.is_empty() { "Pet".into() } else { name }, kind, status })
    }
}

fn encode_members(m: &[Member]) -> Vec<u8> {
    m.iter().map(Member::encode).collect::<Vec<_>>().join(&RECORD.to_string()).into_bytes()
}

fn decode_members(data: &[u8]) -> Vec<Member> {
    let mut v: Vec<Member> = String::from_utf8_lossy(data).split(RECORD).filter_map(Member::decode).collect();
    v.truncate(MAX_PETS);
    v
}

/// What a user asks another user's pet to do: one of the app's pet commands (checked by the
/// pet's own app), or one of the remote-only gestures below.
pub type Order = u16;
pub const ORDER_PET: Order = 1000;
pub const ORDER_HEART: Order = 1001;

/// What happened in the room, for the app.
#[derive(Debug, PartialEq)]
pub enum Event {
    /// In the room (right away for the host) with this id.
    Ready { me: u8 },
    /// Could not get in.
    Failed(String),
    /// Everyone in the room, after anyone joins, leaves or changes.
    Members(Vec<Member>),
    /// The room is gone (host left, connection lost, sent away).
    Closed(String),
    Chat { from: u8, text: String, all: bool },
    Order { from: u8, order: Order },
    /// A video to watch together, opened after `delay_ms`.
    Movie { from: u8, url: String, delay_ms: u32 },
    /// A move in a game played between pets.
    Game { from: u8, text: String },
    /// Another pet asks to come over; `look` describes how it looks.
    Visit { from: u8, look: Vec<u8> },
    VisitAnswer { from: u8, ok: bool },
    /// A visit ends (the visitor goes home, or our pet is sent home).
    VisitOver { from: u8 },
    /// The owner's recorded voice of a pet (see `voice::pack`).
    Voice { from: u8, data: Vec<u8> },
    /// A sound another pet just made, for us to hear too: sound id and voice (`sound::Who::code`).
    Sfx { from: u8, sfx: u8, who: u8 },
    /// Where another pet is and how it stands, so it is shown here too (see `PetState`).
    State { from: u8, state: PetState },
    /// How another pet looks (see `Look`), for showing it here.
    Look { from: u8, look: Vec<u8> },
    /// Something another pet did that shows on our screen (giant hand, thrown poop, a hit).
    Effect { from: u8, data: Vec<u8> },
    /// Someone carries our pet on their screen: 0 picked up, 1 moved, 2 let go, at `at`
    /// (0..1 across and down their work area).
    Drag { from: u8, phase: u8, at: (f32, f32) },
    /// The bit of the screen another pet just picked up: `w` x `h` premultiplied pixels, a
    /// button or box with `boxy`.
    Held { from: u8, w: usize, h: usize, boxy: bool, px: Vec<u32> },
    /// What the pet we steer says on its own screen, shown here instead.
    Say { from: u8, text: String },
    /// A jigsaw message (see `puzzle::Msg`).
    Puzzle { from: u8, data: Vec<u8> },
    /// A drawing message (see `draw::Msg`).
    Draw { from: u8, data: Vec<u8> },
}

/// Most pixels of a picked-up bit of the screen sent to the room.
pub const MAX_HELD_PX: usize = 320_000;

/// A pet's place and pose, as sent to the room: its feet at `at` (0..1 across and down its
/// work area), the frame `key`, turned `yaw`, and whether it is shown and holding out a limb.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PetState {
    pub at: (f32, f32),
    pub key: u8,
    pub yaw: f32,
    pub visible: bool,
    pub reaching: bool,
}

fn put_unit(v: &mut Vec<u8>, f: f32) {
    v.extend_from_slice(&((f.clamp(0.0, 1.0) * 65535.0).round() as u16).to_le_bytes());
}

fn get_unit(d: &[u8], i: usize) -> Option<f32> {
    Some(u16::from_le_bytes(d.get(i..i + 2)?.try_into().ok()?) as f32 / 65535.0)
}

impl PetState {
    fn encode(&self) -> Vec<u8> {
        let mut v = Vec::with_capacity(8);
        put_unit(&mut v, self.at.0);
        put_unit(&mut v, self.at.1);
        v.push(self.key);
        v.extend_from_slice(&((self.yaw.rem_euclid(std::f32::consts::TAU) * 1000.0) as u16).to_le_bytes());
        v.push(self.visible as u8 | (self.reaching as u8) << 1);
        v
    }

    fn decode(d: &[u8]) -> Option<PetState> {
        let flags = *d.get(7)?;
        Some(PetState {
            at: (get_unit(d, 0)?, get_unit(d, 2)?),
            key: *d.get(4)?,
            yaw: u16::from_le_bytes(d.get(5..7)?.try_into().ok()?) as f32 / 1000.0,
            visible: flags & 1 != 0,
            reaching: flags & 2 != 0,
        })
    }
}

enum Ctl {
    Send(Frame),
    Kick(u8),
    Close,
}

/// Fills a buffer from the system's secure random generator.
pub(crate) fn random(buf: &mut [u8]) {
    // SAFETY: the buffer is valid for its length; the system RNG needs no algorithm handle.
    let st = unsafe { BCryptGenRandom(std::ptr::null_mut(), buf.as_mut_ptr(), buf.len() as u32, BCRYPT_USE_SYSTEM_PREFERRED_RNG) };
    if st != 0 {
        let t = Instant::now().elapsed().as_nanos() as u64 ^ std::process::id() as u64;
        for (i, b) in buf.iter_mut().enumerate() {
            *b = (t >> (i % 8 * 8)) as u8 ^ i as u8;
        }
    }
}

/// This computer's address on the local network (the route to the outside picks it; nothing is sent).
pub fn local_ip() -> Option<IpAddr> {
    let s = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).ok()?;
    s.connect((Ipv4Addr::new(10, 254, 254, 254), 9)).ok()?;
    let ip = s.local_addr().ok()?.ip();
    is_local(ip).then_some(ip)
}

/// A fresh 6-digit room PIN.
pub fn new_pin() -> String {
    let mut b = [0u8; 8];
    random(&mut b);
    format!("{:06}", u64::from_le_bytes(b) % 1_000_000)
}

/// Proof of the PIN for one challenge, so the PIN itself never crosses the network.
fn proof(nonce: &[u8], pin: &str) -> [u8; 32] {
    let mut d = nonce.to_vec();
    d.extend_from_slice(MAGIC.as_bytes());
    d.extend_from_slice(pin.trim().as_bytes());
    crate::update::sha256(&d).unwrap_or([0; 32])
}

/// Local network addresses only (home or office network, this computer).
pub fn is_local(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v) => v.is_private() || v.is_loopback() || v.is_link_local(),
        IpAddr::V6(v) => {
            if let Some(v4) = v.to_ipv4_mapped() {
                return is_local(IpAddr::V4(v4));
            }
            v.is_loopback() || (v.segments()[0] & 0xfe00) == 0xfc00 || (v.segments()[0] & 0xffc0) == 0xfe80
        }
    }
}

/// Reads "192.168.1.5" or "192.168.1.5:47822"; only local network addresses.
pub fn parse_addr(s: &str) -> Option<SocketAddr> {
    let s = s.trim();
    let addr = s.parse::<SocketAddr>().ok().or_else(|| s.parse::<IpAddr>().ok().map(|ip| SocketAddr::new(ip, ROOM_PORT)))?;
    is_local(addr.ip()).then_some(addr)
}

struct Peer {
    member: Member,
    out: TcpStream,
}

/// The host's view of the room.
struct Hub {
    me: Member,
    pin: String,
    peers: HashMap<u8, Peer>,
    fails: HashMap<IpAddr, (u32, Instant)>,
    events: Sender<Event>,
    wake: usize,
}

impl Hub {
    fn members(&self) -> Vec<Member> {
        let mut v = vec![self.me.clone()];
        let mut others: Vec<Member> = self.peers.values().map(|p| p.member.clone()).collect();
        others.sort_by_key(|m| m.id);
        v.extend(others);
        v
    }

    fn tell_app(&self, e: Event) {
        let _ = self.events.send(e);
        win::post_wake(self.wake);
    }

    fn send_to(&mut self, id: u8, f: &Frame) {
        let failed = self.peers.get_mut(&id).is_some_and(|p| write_frame(&mut p.out, f).is_err());
        if failed {
            self.drop_peer(id);
        }
    }

    fn drop_peer(&mut self, id: u8) {
        if let Some(p) = self.peers.remove(&id) {
            let _ = p.out.shutdown(Shutdown::Both);
            self.share_members();
        }
    }

    /// Sends the member list to everyone.
    fn share_members(&mut self) {
        let list = self.members();
        let f = Frame { kind: kind::MEMBERS, from: HOST_ID, to: 0, data: encode_members(&list) };
        let ids: Vec<u8> = self.peers.keys().copied().collect();
        for id in ids {
            self.send_to(id, &f);
        }
        self.tell_app(Event::Members(list));
    }

    /// Passes a frame on: to the host's app, to one pet, or to everyone but the sender.
    fn route(&mut self, f: Frame) {
        if f.kind == kind::STATUS {
            let status = clean(&f.text(), MAX_STATUS);
            if f.from == HOST_ID {
                self.me.status = status;
            } else if let Some(p) = self.peers.get_mut(&f.from) {
                p.member.status = status;
            }
            self.share_members();
            return;
        }
        if f.to == HOST_ID || (f.to == 0 && f.from != HOST_ID) {
            if let Some(e) = to_event(&f) {
                self.tell_app(e);
            }
        }
        let targets: Vec<u8> = if f.to == 0 { self.peers.keys().copied().filter(|id| *id != f.from).collect() } else { vec![f.to] };
        for id in targets.into_iter().filter(|id| *id != HOST_ID) {
            self.send_to(id, &f);
        }
    }
}

/// The app event for a frame from the room, if it is one the app cares about.
fn to_event(f: &Frame) -> Option<Event> {
    Some(match f.kind {
        kind::CHAT => Event::Chat { from: f.from, text: clean(&f.text(), MAX_TEXT), all: f.to == 0 },
        kind::ORDER => Event::Order { from: f.from, order: u16::from_le_bytes(f.data.get(..2)?.try_into().ok()?) },
        kind::MOVIE => {
            let delay_ms = u32::from_le_bytes(f.data.get(..4)?.try_into().ok()?).min(60_000);
            let url = clean(&String::from_utf8_lossy(&f.data[4..]), 600);
            (url.starts_with("https://") || url.starts_with("http://")).then_some(())?;
            Event::Movie { from: f.from, url, delay_ms }
        }
        kind::GAME => Event::Game { from: f.from, text: clean(&f.text(), 200) },
        kind::VISIT => Event::Visit { from: f.from, look: f.data.clone() },
        kind::VISIT_ANSWER => Event::VisitAnswer { from: f.from, ok: f.data.first() == Some(&1) },
        kind::VISIT_OVER => Event::VisitOver { from: f.from },
        kind::VOICE => Event::Voice { from: f.from, data: f.data.clone() },
        kind::SFX => Event::Sfx { from: f.from, sfx: *f.data.first()?, who: *f.data.get(1)? },
        kind::STATE => Event::State { from: f.from, state: PetState::decode(&f.data)? },
        kind::LOOK => Event::Look { from: f.from, look: f.data.clone() },
        kind::EFFECT => Event::Effect { from: f.from, data: f.data[..f.data.len().min(32)].to_vec() },
        kind::DRAG => Event::Drag { from: f.from, phase: *f.data.first()?, at: (get_unit(&f.data, 1)?, get_unit(&f.data, 3)?) },
        kind::HELD => {
            let num = |i: usize| f.data.get(i..i + 2).map(|b| u16::from_le_bytes([b[0], b[1]]) as usize);
            let (w, h) = (num(0)?, num(2)?);
            (w > 0 && h > 0 && w * h <= MAX_HELD_PX).then_some(())?;
            let px: Vec<u32> = f.data.get(5..5 + w * h * 4)?.chunks_exact(4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]])).collect();
            Event::Held { from: f.from, w, h, boxy: f.data[4] == 1, px }
        }
        kind::SAY => Event::Say { from: f.from, text: clean(&f.text(), MAX_TEXT) },
        kind::PUZZLE => Event::Puzzle { from: f.from, data: f.data.clone() },
        kind::DRAW => Event::Draw { from: f.from, data: f.data.clone() },
        kind::MEMBERS => Event::Members(decode_members(&f.data)),
        _ => return None,
    })
}

/// A connection to a room, as host or guest. Dropping it leaves the room.
pub struct Lan {
    ctl: Sender<Ctl>,
    events: Receiver<Event>,
    /// The room PIN (host only).
    pub pin: Option<String>,
    /// Our id in the room (0 until we are in).
    pub me: u8,
    pub members: Vec<Member>,
    pub hosting: bool,
    /// The port the room listens on (host only, 0 in an Internet room).
    pub port: u16,
    /// The room code of an Internet room.
    pub cloud: Option<String>,
    /// Last status sent, so only changes go out.
    status: String,
    stop: Arc<AtomicBool>,
}

impl Lan {
    /// Opens a room on this computer, announced on the local network.
    pub fn host(me: Member, wake: usize) -> io::Result<Lan> {
        Lan::host_with(me, wake, None)
    }

    /// Opens a room with this PIN (else a new one); the VIP room is announced as such.
    pub fn host_with(me: Member, wake: usize, pin: Option<&str>) -> io::Result<Lan> {
        let listener = TcpListener::bind((Ipv4Addr::UNSPECIFIED, ROOM_PORT)).or_else(|_| TcpListener::bind((Ipv4Addr::UNSPECIFIED, 0)))?;
        let port = listener.local_addr()?.port();
        let pin = pin.map_or_else(new_pin, str::to_string);
        let vip = if pin == VIP_PIN { format!("{FIELD}vip") } else { String::new() };
        let (etx, erx) = mpsc::channel();
        let (ctx, crx) = mpsc::channel();
        let stop = Arc::new(AtomicBool::new(false));
        let me = Member { id: HOST_ID, ..me };
        let hub = Arc::new(Mutex::new(Hub { me: me.clone(), pin: pin.clone(), peers: HashMap::new(), fails: HashMap::new(), events: etx, wake }));

        // Answer guests.
        {
            let (hub, stop) = (hub.clone(), stop.clone());
            std::thread::spawn(move || {
                for s in listener.incoming() {
                    if stop.load(Ordering::Relaxed) {
                        break;
                    }
                    let Ok(s) = s else { continue };
                    let hub = hub.clone();
                    std::thread::spawn(move || guest(s, hub));
                }
            });
        }
        // Tell the network the room is here.
        {
            let (hub, stop) = (hub.clone(), stop.clone());
            std::thread::spawn(move || {
                let Ok(sock) = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)) else { return };
                let _ = sock.set_broadcast(true);
                while !stop.load(Ordering::Relaxed) {
                    let (name, count) = {
                        let h = hub.lock().unwrap_or_else(|e| e.into_inner());
                        (h.me.name.clone(), h.peers.len() + 1)
                    };
                    let msg = format!("{MAGIC}{FIELD}{name}{FIELD}{port}{FIELD}{count}{vip}");
                    let _ = sock.send_to(msg.as_bytes(), (Ipv4Addr::BROADCAST, DISCOVERY_PORT));
                    std::thread::sleep(Duration::from_secs(2));
                }
            });
        }
        // The host's own messages, pings, and closing the room.
        {
            let (hub, stop) = (hub.clone(), stop.clone());
            std::thread::spawn(move || {
                loop {
                    match crx.recv_timeout(PING_EVERY) {
                        Ok(Ctl::Send(mut f)) => {
                            f.from = HOST_ID;
                            hub.lock().unwrap_or_else(|e| e.into_inner()).route(f);
                        }
                        Ok(Ctl::Kick(id)) => {
                            let mut h = hub.lock().unwrap_or_else(|e| e.into_inner());
                            let bye = Frame { kind: kind::REJECT, from: HOST_ID, to: id, data: "Chủ phòng đã mời bạn ra khỏi phòng.".as_bytes().to_vec() };
                            h.send_to(id, &bye);
                            h.drop_peer(id);
                        }
                        Err(RecvTimeoutError::Timeout) => {
                            let mut h = hub.lock().unwrap_or_else(|e| e.into_inner());
                            let ids: Vec<u8> = h.peers.keys().copied().collect();
                            for id in ids {
                                h.send_to(id, &Frame { kind: kind::PING, from: HOST_ID, to: id, data: Vec::new() });
                            }
                        }
                        Ok(Ctl::Close) | Err(RecvTimeoutError::Disconnected) => break,
                    }
                }
                stop.store(true, Ordering::Relaxed);
                let mut h = hub.lock().unwrap_or_else(|e| e.into_inner());
                for (_, p) in h.peers.drain() {
                    let _ = p.out.shutdown(Shutdown::Both);
                }
                // Wake the accept loop so it sees the stop flag.
                let _ = TcpStream::connect_timeout(&SocketAddr::from((Ipv4Addr::LOCALHOST, port)), Duration::from_millis(300));
            });
        }
        let lan = Lan { ctl: ctx, events: erx, pin: Some(pin), me: HOST_ID, members: vec![me.clone()], hosting: true, port, cloud: None, status: me.status.clone(), stop };
        hub.lock().unwrap_or_else(|e| e.into_inner()).tell_app(Event::Ready { me: HOST_ID });
        Ok(lan)
    }

    /// Joins the room at `addr` with its PIN; the outcome arrives as `Ready` or `Failed`.
    pub fn join(addr: SocketAddr, pin: &str, me: Member, wake: usize) -> Lan {
        let (etx, erx) = mpsc::channel();
        let (ctx, crx) = mpsc::channel::<Ctl>();
        let stop = Arc::new(AtomicBool::new(false));
        let pin = pin.trim().to_string();
        let status = me.status.clone();
        let tell = move |tx: &Sender<Event>, e: Event| {
            let _ = tx.send(e);
            win::post_wake(wake);
        };
        std::thread::spawn(move || {
            let (mut s, id, members) = match handshake(addr, &pin, &me) {
                Ok(v) => v,
                Err(msg) => return tell(&etx, Event::Failed(msg)),
            };
            tell(&etx, Event::Ready { me: id });
            tell(&etx, Event::Members(members));
            let Ok(mut reader) = s.try_clone() else { return tell(&etx, Event::Closed("Mất kết nối với phòng.".into())) };
            let _ = reader.set_read_timeout(Some(SILENCE));
            let etx2 = etx.clone();
            std::thread::spawn(move || {
                loop {
                    match read_frame(&mut reader, MAX_FRAME) {
                        Ok(f) if f.kind == kind::REJECT => return tell(&etx2, Event::Closed(clean(&f.text(), 120))),
                        Ok(f) => {
                            if let Some(e) = to_event(&f) {
                                tell(&etx2, e);
                            }
                        }
                        Err(_) => return tell(&etx2, Event::Closed("Mất kết nối với phòng.".into())),
                    }
                }
            });
            loop {
                match crx.recv_timeout(PING_EVERY) {
                    Ok(Ctl::Send(mut f)) => {
                        f.from = id;
                        if write_frame(&mut s, &f).is_err() {
                            break;
                        }
                    }
                    Ok(Ctl::Kick(_)) => {}
                    Err(RecvTimeoutError::Timeout) => {
                        if write_frame(&mut s, &Frame { kind: kind::PING, from: id, to: HOST_ID, data: Vec::new() }).is_err() {
                            break;
                        }
                    }
                    Ok(Ctl::Close) | Err(RecvTimeoutError::Disconnected) => break,
                }
            }
            let _ = s.shutdown(Shutdown::Both);
        });
        Lan { ctl: ctx, events: erx, pin: None, me: 0, members: Vec::new(), hosting: false, port: addr.port(), cloud: None, status, stop }
    }

    /// Opens (`create`) or joins the room `code` on the Internet room server at `server`; the
    /// outcome arrives as `Ready` or `Failed`. The server's hub works like the host's in a LAN room.
    pub fn cloud(server: &str, code: &str, pin: &str, create: bool, me: Member, wake: usize) -> Lan {
        let (etx, erx) = mpsc::channel();
        let (ctx, crx) = mpsc::channel::<Ctl>();
        let stop = Arc::new(AtomicBool::new(false));
        let pin = pin.trim().to_string();
        let status = me.status.clone();
        let host_pin = create.then(|| pin.clone());
        let url = format!("{}/room/{code}", server.trim().trim_end_matches('/'));
        // Reader and writer may both notice the end: only the first tells the app.
        let over = Arc::new(AtomicBool::new(false));
        let tell = move |tx: &Sender<Event>, e: Event| {
            let _ = tx.send(e);
            win::post_wake(wake);
        };
        let closed = move |tx: &Sender<Event>, over: &AtomicBool, why: String| {
            if !over.swap(true, Ordering::Relaxed) {
                tell(tx, Event::Closed(why));
            }
        };
        std::thread::spawn(move || {
            let (ws, id, members) = match cloud_handshake(&url, &pin, create, &me) {
                Ok(v) => v,
                Err(msg) => return tell(&etx, Event::Failed(msg)),
            };
            let ws = Arc::new(ws);
            tell(&etx, Event::Ready { me: id });
            tell(&etx, Event::Members(members));
            let heard = Arc::new(Mutex::new(Instant::now()));
            {
                let (ws, heard, etx, over) = (ws.clone(), heard.clone(), etx.clone(), over.clone());
                std::thread::spawn(move || loop {
                    match ws.recv(MAX_FRAME).and_then(|d| from_ws(&d)) {
                        Some(f) if f.kind == kind::REJECT => return closed(&etx, &over, clean(&f.text(), 120)),
                        Some(f) => {
                            *heard.lock().unwrap_or_else(|e| e.into_inner()) = Instant::now();
                            if let Some(e) = to_event(&f) {
                                tell(&etx, e);
                            }
                        }
                        None => return closed(&etx, &over, "Mất kết nối với phòng.".into()),
                    }
                });
            }
            let ping = Frame { kind: kind::PING, from: id, to: HOST_ID, data: Vec::new() };
            loop {
                let sent = match crx.recv_timeout(PING_EVERY) {
                    Ok(Ctl::Send(mut f)) => {
                        f.from = id;
                        ws.send(&to_ws(&f))
                    }
                    Ok(Ctl::Kick(to)) => ws.send(&to_ws(&Frame { kind: kind::KICK, from: id, to, data: Vec::new() })),
                    Err(RecvTimeoutError::Timeout) => ws.send(&to_ws(&ping)),
                    Ok(Ctl::Close) | Err(RecvTimeoutError::Disconnected) => break,
                };
                // The server answers every ping, so a long silence means the connection is dead.
                if !sent || heard.lock().unwrap_or_else(|e| e.into_inner()).elapsed() > SILENCE {
                    closed(&etx, &over, "Mất kết nối với phòng.".into());
                    break;
                }
            }
            ws.shutdown();
        });
        Lan { ctl: ctx, events: erx, pin: host_pin, me: 0, members: Vec::new(), hosting: create, port: 0, cloud: Some(code.to_string()), status, stop }
    }

    /// Takes what happened since the last call, keeping `me` and `members` up to date.
    pub fn poll(&mut self) -> Vec<Event> {
        let mut v = Vec::new();
        while let Ok(e) = self.events.try_recv() {
            match &e {
                Event::Ready { me } => self.me = *me,
                Event::Members(m) => self.members = m.clone(),
                _ => {}
            }
            v.push(e);
        }
        v
    }

    pub fn name_of(&self, id: u8) -> String {
        self.members.iter().find(|m| m.id == id).map(|m| m.name.clone()).unwrap_or_else(|| "Bạn".into())
    }

    /// The room's name: its host pet's.
    pub fn room_name(&self) -> String {
        self.name_of(HOST_ID)
    }

    fn send(&self, kind: u8, to: u8, data: Vec<u8>) {
        let _ = self.ctl.send(Ctl::Send(Frame::new(kind, to, data)));
    }

    /// A message to one pet's user, or to everyone (`to` 0).
    pub fn chat(&self, to: u8, text: &str) {
        self.send(kind::CHAT, to, clean(text, MAX_TEXT).into_bytes());
    }

    /// Shows everyone what our pet picked up (see `Event::Held`).
    pub fn held(&self, w: usize, h: usize, boxy: bool, px: &[u32]) {
        if w == 0 || h == 0 || w * h > MAX_HELD_PX || px.len() != w * h {
            return;
        }
        let mut data = Vec::with_capacity(5 + px.len() * 4);
        data.extend_from_slice(&(w as u16).to_le_bytes());
        data.extend_from_slice(&(h as u16).to_le_bytes());
        data.push(boxy as u8);
        for c in px {
            data.extend_from_slice(&c.to_le_bytes());
        }
        self.send(kind::HELD, 0, data);
    }

    /// A line of our pet for the member steering it (see `Event::Say`).
    pub fn say(&self, to: u8, text: &str) {
        self.send(kind::SAY, to, clean(text, MAX_TEXT).into_bytes());
    }

    /// A jigsaw message for one pet, or everyone (`to` 0).
    pub fn puzzle(&self, to: u8, data: Vec<u8>) {
        self.send(kind::PUZZLE, to, data);
    }

    /// A drawing message for one pet, or everyone (`to` 0).
    pub fn draw(&self, to: u8, data: Vec<u8>) {
        self.send(kind::DRAW, to, data);
    }

    pub fn order(&self, to: u8, o: Order) {
        self.send(kind::ORDER, to, o.to_le_bytes().to_vec());
    }

    /// Asks everyone to open a video in `delay_ms`.
    pub fn movie(&self, url: &str, delay_ms: u32) {
        let mut data = delay_ms.to_le_bytes().to_vec();
        data.extend_from_slice(url.trim().as_bytes());
        self.send(kind::MOVIE, 0, data);
    }

    /// A game message for one pet.
    pub fn game(&self, to: u8, text: &str) {
        self.send(kind::GAME, to, text.as_bytes().to_vec());
    }

    /// Asks to send our pet over; `look` describes it (see `look_blob`).
    pub fn visit(&self, to: u8, look: Vec<u8>) {
        self.send(kind::VISIT, to, look);
    }

    pub fn answer_visit(&self, to: u8, ok: bool) {
        self.send(kind::VISIT_ANSWER, to, vec![ok as u8]);
    }

    /// Sends our recorded voice to one pet's computer.
    pub fn voice(&self, to: u8, packed: Vec<u8>) {
        self.send(kind::VOICE, to, packed);
    }

    /// Lets one pet's user hear a sound our pet made.
    pub fn sfx(&self, to: u8, sfx: u8, who: u8) {
        self.send(kind::SFX, to, vec![sfx, who]);
    }

    /// Tells everyone where our pet is and how it stands.
    pub fn state(&self, st: &PetState) {
        self.send(kind::STATE, 0, st.encode());
    }

    /// Shows one pet's user (or everyone, `to` 0) how our pet looks (see `Look::encode`).
    pub fn look(&self, to: u8, look: Vec<u8>) {
        self.send(kind::LOOK, to, look);
    }

    /// Something our pet did that shows on everyone else's screen.
    pub fn effect(&self, data: Vec<u8>) {
        self.send(kind::EFFECT, 0, data);
    }

    /// Something our pet did that shows on one member's screen (or everyone's, `to` 0).
    pub fn effect_to(&self, to: u8, data: Vec<u8>) {
        self.send(kind::EFFECT, to, data);
    }

    /// We carry pet `to` on our screen: see `Event::Drag`.
    pub fn drag(&self, to: u8, phase: u8, at: (f32, f32)) {
        let mut v = vec![phase];
        put_unit(&mut v, at.0);
        put_unit(&mut v, at.1);
        self.send(kind::DRAG, to, v);
    }

    pub fn visit_over(&self, to: u8) {
        self.send(kind::VISIT_OVER, to, Vec::new());
    }

    /// Shares how our pet is doing, when it changed.
    pub fn set_status(&mut self, status: &str) {
        let status = clean(status, MAX_STATUS);
        if status != self.status && self.me != 0 {
            self.status = status.clone();
            self.send(kind::STATUS, HOST_ID, status.into_bytes());
        }
    }

    /// Sends a pet out of the room (host only).
    pub fn kick(&self, id: u8) {
        if self.hosting && id != HOST_ID {
            let _ = self.ctl.send(Ctl::Kick(id));
        }
    }
}

impl Drop for Lan {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        let _ = self.ctl.send(Ctl::Close);
    }
}

/// Connects, proves the PIN and gets an id and the member list.
fn handshake(addr: SocketAddr, pin: &str, me: &Member) -> Result<(TcpStream, u8, Vec<Member>), String> {
    let unreachable = || format!("Không kết nối được tới {addr}. Kiểm tra hai máy cùng mạng và phòng còn mở.");
    let mut s = TcpStream::connect_timeout(&addr, Duration::from_secs(4)).map_err(|_| unreachable())?;
    let _ = s.set_nodelay(true);
    let _ = s.set_read_timeout(Some(HANDSHAKE));
    let ch = read_frame(&mut s, MAX_HELLO).map_err(|_| unreachable())?;
    if ch.kind == kind::REJECT {
        return Err(clean(&ch.text(), 120));
    }
    if ch.kind != kind::CHALLENGE || ch.data.len() != 16 {
        return Err("Máy này không phải phòng MPets.".into());
    }
    let mut data = proof(&ch.data, pin).to_vec();
    data.extend_from_slice(me.encode().as_bytes());
    write_frame(&mut s, &Frame::new(kind::HELLO, HOST_ID, data)).map_err(|_| unreachable())?;
    let r = read_frame(&mut s, MAX_FRAME).map_err(|_| unreachable())?;
    match r.kind {
        kind::WELCOME if (2..=MAX_PETS as u8).contains(&r.to) => Ok((s, r.to, decode_members(&r.data))),
        kind::REJECT => Err(clean(&r.text(), 120)),
        _ => Err("Phòng trả lời không đúng.".into()),
    }
}

/// A frame as an Internet room carries it: one WebSocket message `[kind][from][to][data]`.
fn to_ws(f: &Frame) -> Vec<u8> {
    let mut v = Vec::with_capacity(3 + f.data.len());
    v.extend_from_slice(&[f.kind, f.from, f.to]);
    v.extend_from_slice(&f.data);
    v
}

fn from_ws(d: &[u8]) -> Option<Frame> {
    (d.len() >= 3).then(|| Frame { kind: d[0], from: d[1], to: d[2], data: d[3..].to_vec() })
}

/// Connects to an Internet room, opens it or proves its PIN, and gets an id and the member list.
fn cloud_handshake(url: &str, pin: &str, create: bool, me: &Member) -> Result<(Ws, u8, Vec<Member>), String> {
    let ws = Ws::connect(url, SILENCE)?;
    let lost = || "Mất kết nối với máy chủ phòng.".to_string();
    let ch = ws.recv(MAX_HELLO).and_then(|d| from_ws(&d)).ok_or_else(lost)?;
    if ch.kind == kind::REJECT {
        return Err(clean(&ch.text(), 120));
    }
    if ch.kind != kind::CHALLENGE || ch.data.len() != 16 {
        return Err("Đây không phải máy chủ phòng MPets.".into());
    }
    let hello = if create {
        Frame::new(kind::CREATE, HOST_ID, format!("{}{FIELD}{}", pin.trim(), me.encode()).into_bytes())
    } else {
        let mut data = proof(&ch.data, pin).to_vec();
        data.extend_from_slice(me.encode().as_bytes());
        Frame::new(kind::HELLO, HOST_ID, data)
    };
    if !ws.send(&to_ws(&hello)) {
        return Err(lost());
    }
    let r = ws.recv(MAX_FRAME).and_then(|d| from_ws(&d)).ok_or_else(lost)?;
    let id_ok = if create { r.to == HOST_ID } else { (2..=MAX_PETS as u8).contains(&r.to) };
    match r.kind {
        kind::WELCOME if id_ok => Ok((ws, r.to, decode_members(&r.data))),
        kind::REJECT => Err(clean(&r.text(), 120)),
        _ => Err("Phòng trả lời không đúng.".into()),
    }
}

/// Serves one guest of the host's room: checks the PIN, then passes its messages on.
fn guest(mut s: TcpStream, hub: Arc<Mutex<Hub>>) {
    let Ok(peer) = s.peer_addr() else { return };
    let ip = peer.ip();
    let reject = |s: &mut TcpStream, why: &str| {
        let _ = write_frame(s, &Frame { kind: kind::REJECT, from: HOST_ID, to: 0, data: why.as_bytes().to_vec() });
        let _ = s.shutdown(Shutdown::Both);
    };
    if !is_local(ip) {
        let _ = s.shutdown(Shutdown::Both);
        return;
    }
    let _ = s.set_nodelay(true);
    let _ = s.set_read_timeout(Some(HANDSHAKE));
    let _ = s.set_write_timeout(Some(Duration::from_secs(5)));
    let locked = {
        let mut h = hub.lock().unwrap_or_else(|e| e.into_inner());
        h.fails.retain(|_, (_, t)| t.elapsed() < LOCKOUT);
        h.fails.get(&ip).is_some_and(|(n, _)| *n >= MAX_FAILS)
    };
    if locked {
        return reject(&mut s, "Nhập sai PIN quá nhiều lần. Thử lại sau 1 phút.");
    }
    let mut nonce = [0u8; 16];
    random(&mut nonce);
    if write_frame(&mut s, &Frame { kind: kind::CHALLENGE, from: HOST_ID, to: 0, data: nonce.to_vec() }).is_err() {
        return;
    }
    let Ok(hello) = read_frame(&mut s, MAX_HELLO) else { return };
    if hello.kind != kind::HELLO || hello.data.len() < 32 {
        return reject(&mut s, "Lời chào không hợp lệ.");
    }
    let id = {
        let mut h = hub.lock().unwrap_or_else(|e| e.into_inner());
        let want = proof(&nonce, &h.pin);
        // Compares every byte so the time taken does not hint at the PIN.
        let ok = hello.data[..32].iter().zip(want.iter()).fold(0u8, |acc, (a, b)| acc | (a ^ b)) == 0;
        if !ok {
            let e = h.fails.entry(ip).or_insert((0, Instant::now()));
            e.0 += 1;
            e.1 = Instant::now();
            drop(h);
            return reject(&mut s, "Sai mã PIN.");
        }
        h.fails.remove(&ip);
        if h.peers.len() + 1 >= MAX_PETS {
            drop(h);
            return reject(&mut s, "Phòng đã đủ 10 pet.");
        }
        let Some(id) = (2..=MAX_PETS as u8).find(|i| !h.peers.contains_key(i)) else { return };
        let Ok(out) = s.try_clone() else { return };
        let mut member = Member::decode(&String::from_utf8_lossy(&hello.data[32..])).unwrap_or_else(|| Member::new("Pet", "", ""));
        member.id = id;
        h.peers.insert(id, Peer { member, out });
        let list = h.members();
        if write_frame(&mut s, &Frame { kind: kind::WELCOME, from: HOST_ID, to: id, data: encode_members(&list) }).is_err() {
            h.peers.remove(&id);
            return;
        }
        h.share_members();
        id
    };
    let _ = s.set_read_timeout(Some(SILENCE));
    loop {
        match read_frame(&mut s, MAX_FRAME) {
            Ok(mut f) => {
                if f.kind == kind::PING {
                    continue;
                }
                if !matches!(
                    f.kind,
                    kind::STATUS
                        | kind::CHAT
                        | kind::ORDER
                        | kind::VISIT
                        | kind::VISIT_ANSWER
                        | kind::VISIT_OVER
                        | kind::MOVIE
                        | kind::GAME
                        | kind::VOICE
                        | kind::SFX
                        | kind::STATE
                        | kind::LOOK
                        | kind::EFFECT
                        | kind::DRAG
                        | kind::HELD
                        | kind::SAY
                        | kind::PUZZLE
                        | kind::DRAW
                ) {
                    continue;
                }
                f.from = id;
                let mut h = hub.lock().unwrap_or_else(|e| e.into_inner());
                if !h.peers.contains_key(&id) {
                    break;
                }
                if f.to != 0 && f.to != HOST_ID && !h.peers.contains_key(&f.to) {
                    continue;
                }
                h.route(f);
            }
            Err(_) => break,
        }
    }
    hub.lock().unwrap_or_else(|e| e.into_inner()).drop_peer(id);
}

/// A UDP socket on `port` that other sockets may bind too (SO_REUSEADDR): every listener on this
/// computer (another window, a second copy of the app) hears the room broadcasts.
fn shared_udp(port: u16) -> Option<UdpSocket> {
    use std::os::windows::io::FromRawSocket;
    use windows_sys::Win32::Networking::WinSock::{
        bind, closesocket, setsockopt, socket, AF_INET, INVALID_SOCKET, IPPROTO_UDP, SOCKADDR, SOCKADDR_IN, SOCK_DGRAM, SOL_SOCKET,
        SO_REUSEADDR,
    };
    // Creating a std socket first makes std start WinSock.
    drop(UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)));
    unsafe {
        let s = socket(AF_INET as i32, SOCK_DGRAM, IPPROTO_UDP);
        if s == INVALID_SOCKET {
            return None;
        }
        let on: i32 = 1;
        setsockopt(s, SOL_SOCKET, SO_REUSEADDR, (&on as *const i32).cast(), 4);
        let mut addr: SOCKADDR_IN = std::mem::zeroed();
        addr.sin_family = AF_INET;
        addr.sin_port = port.to_be();
        if bind(s, (&addr as *const SOCKADDR_IN).cast::<SOCKADDR>(), std::mem::size_of::<SOCKADDR_IN>() as i32) != 0 {
            closesocket(s);
            return None;
        }
        // SAFETY: `s` is a bound socket we own, handed over to the UdpSocket.
        Some(UdpSocket::from_raw_socket(s as u64))
    }
}

/// A room heard on the local network.
#[derive(Clone, Debug)]
pub struct Found {
    pub name: String,
    pub addr: SocketAddr,
    pub count: usize,
    /// The VIP room.
    pub vip: bool,
    seen: Instant,
}

/// Listens for rooms announced on the local network while it lives.
pub struct Finder {
    stop: Arc<AtomicBool>,
    found: Arc<Mutex<Vec<Found>>>,
    /// The listening port was free (another program may hold it).
    pub listening: bool,
}

impl Finder {
    pub fn start() -> Finder {
        let stop = Arc::new(AtomicBool::new(false));
        let found = Arc::new(Mutex::new(Vec::<Found>::new()));
        let sock = shared_udp(DISCOVERY_PORT);
        let listening = sock.is_some();
        if let Some(sock) = sock {
            let _ = sock.set_read_timeout(Some(Duration::from_millis(400)));
            let (stop, found) = (stop.clone(), found.clone());
            std::thread::spawn(move || {
                let mut buf = [0u8; 256];
                while !stop.load(Ordering::Relaxed) {
                    if let Ok((n, from)) = sock.recv_from(&mut buf) {
                        if let Some(room) = parse_announce(&buf[..n], from) {
                            let mut v = found.lock().unwrap_or_else(|e| e.into_inner());
                            v.retain(|r| r.addr != room.addr);
                            v.push(room);
                        }
                    }
                    found.lock().unwrap_or_else(|e| e.into_inner()).retain(|r| r.seen.elapsed() < Duration::from_secs(7));
                }
            });
        }
        Finder { stop, found, listening }
    }

    /// Rooms heard in the last few seconds, by name.
    pub fn rooms(&self) -> Vec<Found> {
        let mut v = self.found.lock().unwrap_or_else(|e| e.into_inner()).clone();
        v.sort_by(|a, b| a.name.cmp(&b.name).then(a.addr.cmp(&b.addr)));
        v
    }
}

impl Drop for Finder {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

fn parse_announce(data: &[u8], from: SocketAddr) -> Option<Found> {
    if !is_local(from.ip()) {
        return None;
    }
    let text = std::str::from_utf8(data).ok()?;
    let mut it = text.split(FIELD);
    (it.next()? == MAGIC).then_some(())?;
    let name = clean(it.next()?, MAX_NAME);
    let port: u16 = it.next()?.parse().ok()?;
    let count: usize = it.next()?.parse().ok()?;
    let vip = it.next() == Some("vip");
    Some(Found { name, addr: SocketAddr::new(from.ip(), port), count: count.min(MAX_PETS), vip, seen: Instant::now() })
}

/// How a visiting pet looks: a text header and up to 8 PNG pictures.
pub struct Look {
    /// "animal", "person" or "photo".
    pub kind: String,
    pub species: String,
    pub human: bool,
    pub female: bool,
    pub three_d: bool,
    pub wear: String,
    pub look: String,
    pub name: String,
    pub images: Vec<Vec<u8>>,
}

const MAX_IMAGES: usize = 8;
const MAX_IMAGE: usize = 3 << 20;

impl Look {
    pub fn encode(&self) -> Vec<u8> {
        let head = [self.kind.as_str(), &self.species, if self.human { "1" } else { "0" }, if self.female { "1" } else { "0" }, if self.three_d { "1" } else { "0" }, &self.wear, &self.look, &self.name].join(&FIELD.to_string());
        let mut out = Vec::new();
        out.extend_from_slice(&(head.len() as u32).to_le_bytes());
        out.extend_from_slice(head.as_bytes());
        for img in self.images.iter().take(MAX_IMAGES) {
            out.extend_from_slice(&(img.len() as u32).to_le_bytes());
            out.extend_from_slice(img);
        }
        out
    }

    pub fn decode(data: &[u8]) -> Option<Look> {
        let take = |pos: &mut usize, max: usize| -> Option<&[u8]> {
            let len = u32::from_le_bytes(data.get(*pos..*pos + 4)?.try_into().ok()?) as usize;
            if len > max {
                return None;
            }
            let s = data.get(*pos + 4..*pos + 4 + len)?;
            *pos += 4 + len;
            Some(s)
        };
        let mut pos = 0;
        let head = String::from_utf8_lossy(take(&mut pos, 1024)?).into_owned();
        let f: Vec<&str> = head.split(FIELD).collect();
        if f.len() < 8 || !matches!(f[0], "animal" | "person" | "photo") {
            return None;
        }
        let mut images = Vec::new();
        while pos < data.len() && images.len() < MAX_IMAGES {
            images.push(take(&mut pos, MAX_IMAGE)?.to_vec());
        }
        Some(Look {
            kind: f[0].to_string(),
            species: clean(f[1], 16),
            human: f[2] == "1",
            female: f[3] == "1",
            three_d: f[4] == "1",
            wear: clean(f[5], 64),
            look: clean(f[6], 128),
            name: clean(f[7], MAX_NAME),
            images,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pet_state_survives_the_wire() {
        let st = PetState { at: (0.25, 1.0), key: 70, yaw: 3.0, visible: true, reaching: true };
        let back = PetState::decode(&st.encode()).unwrap();
        assert!((back.at.0 - 0.25).abs() < 1e-4 && back.at.1 == 1.0);
        assert_eq!((back.key, back.visible, back.reaching), (70, true, true));
        assert!((back.yaw - 3.0).abs() < 1e-3);
        assert!(PetState::decode(&[1, 2, 3]).is_none());
    }

    #[test]
    fn two_listeners_share_the_discovery_port() {
        let port = 47_000 + (std::process::id() % 900) as u16;
        let a = shared_udp(port).expect("first");
        let b = shared_udp(port).expect("second");
        drop((a, b));
    }

    #[test]
    fn vip_rooms_are_announced_as_such() {
        let from: SocketAddr = "192.168.1.9:5000".parse().unwrap();
        let vip = parse_announce(format!("{MAGIC}{FIELD}Mimi{FIELD}47822{FIELD}2{FIELD}vip").as_bytes(), from).unwrap();
        let plain = parse_announce(format!("{MAGIC}{FIELD}Mimi{FIELD}47822{FIELD}2").as_bytes(), from).unwrap();
        assert!(vip.vip && !plain.vip);
    }

    fn wait(lan: &mut Lan, want: impl Fn(&Event) -> bool) -> Event {
        let end = Instant::now() + Duration::from_secs(5);
        while Instant::now() < end {
            for e in lan.poll() {
                if want(&e) {
                    return e;
                }
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        panic!("event did not arrive");
    }

    #[test]
    fn frames_and_members_round_trip() {
        let f = Frame { kind: kind::CHAT, from: 3, to: 0, data: b"xin chao".to_vec() };
        let mut buf = Vec::new();
        write_frame(&mut buf, &f).unwrap();
        assert_eq!(read_frame(&mut buf.as_slice(), 100).unwrap(), f);
        assert!(read_frame(&mut buf.as_slice(), 5).is_err(), "oversized frames are refused");
        let m = vec![Member { id: 1, name: "Mèo\u{7}".into(), kind: "mèo".into(), status: "vui".into() }, Member::new("Bin", "người nam", "đang làm việc")];
        let back = decode_members(&encode_members(&m));
        assert_eq!(back[0].name, "Mèo");
        assert_eq!(back[1].status, "đang làm việc");
    }

    #[test]
    fn only_local_addresses() {
        assert!(parse_addr("192.168.1.20").is_some());
        assert_eq!(parse_addr("10.0.0.5:5000").unwrap().port(), 5000);
        assert!(parse_addr("8.8.8.8").is_none());
        assert!(parse_addr("abc").is_none());
        assert!(is_local("127.0.0.1".parse().unwrap()));
    }

    #[test]
    fn pins_are_six_digits_and_proofs_depend_on_them() {
        let p = new_pin();
        assert!(p.len() == 6 && p.chars().all(|c| c.is_ascii_digit()));
        let n = [7u8; 16];
        assert_ne!(proof(&n, "123456"), proof(&n, "123457"));
        assert_ne!(proof(&n, "123456"), proof(&[8u8; 16], "123456"));
    }

    #[test]
    fn looks_round_trip() {
        let l = Look { kind: "photo".into(), species: "cat".into(), human: true, female: true, three_d: true, wear: "".into(), look: "".into(), name: "Na".into(), images: vec![vec![1, 2, 3], vec![4]] };
        let b = Look::decode(&l.encode()).unwrap();
        assert_eq!((b.kind.as_str(), b.female, b.images.len(), b.images[1].clone()), ("photo", true, 2, vec![4]));
        assert!(Look::decode(&[1, 2, 3]).is_none());
    }

    /// A room on this computer: wrong PIN refused, two guests chat, order, visit and leave.
    #[test]
    #[ignore]
    fn a_room_on_this_computer() {
        let mut host = Lan::host(Member::new("Chủ", "mèo", "vui"), 0).unwrap();
        let pin = host.pin.clone().unwrap();
        let port = host.port;
        let addr = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
        let mut bad = Lan::join(addr, "000000x", Member::new("Lạ", "chó", ""), 0);
        assert!(matches!(wait(&mut bad, |e| matches!(e, Event::Failed(_))), Event::Failed(m) if m.contains("PIN")));
        let mut a = Lan::join(addr, &pin, Member::new("An", "người nữ", "khỏe"), 0);
        wait(&mut a, |e| matches!(e, Event::Ready { .. }));
        let mut b = Lan::join(addr, &pin, Member::new("Bin", "chó", ""), 0);
        wait(&mut b, |e| matches!(e, Event::Ready { .. }));
        wait(&mut host, |e| matches!(e, Event::Members(m) if m.len() == 3));
        assert_eq!((a.me, b.me), (2, 3));
        let names: Vec<_> = host.members.iter().map(|m| (m.id, m.name.as_str(), m.kind.as_str())).collect();
        assert_eq!(names, [(1, "Chủ", "mèo"), (2, "An", "người nữ"), (3, "Bin", "chó")]);
        a.chat(0, "chào cả nhà");
        wait(&mut host, |e| matches!(e, Event::Chat { from: 2, all: true, .. }));
        wait(&mut b, |e| matches!(e, Event::Chat { from: 2, text, .. } if text == "chào cả nhà"));
        b.order(2, ORDER_HEART);
        wait(&mut a, |e| *e == Event::Order { from: 3, order: ORDER_HEART });
        a.sfx(3, 12, 101);
        wait(&mut b, |e| *e == Event::Sfx { from: 2, sfx: 12, who: 101 });
        b.voice(2, vec![7, 1, 0, 0, 0, 200]);
        wait(&mut a, |e| *e == Event::Voice { from: 3, data: vec![7, 1, 0, 0, 0, 200] });
        host.movie("https://youtu.be/abc", 3000);
        wait(&mut a, |e| *e == Event::Movie { from: 1, url: "https://youtu.be/abc".into(), delay_ms: 3000 });
        a.game(3, "rps|go");
        wait(&mut b, |e| *e == Event::Game { from: 2, text: "rps|go".into() });
        host.visit(3, vec![9, 9]);
        wait(&mut b, |e| *e == Event::Visit { from: 1, look: vec![9, 9] });
        b.answer_visit(1, true);
        wait(&mut host, |e| *e == Event::VisitAnswer { from: 3, ok: true });
        b.set_status("đang ngủ");
        wait(&mut a, |e| matches!(e, Event::Members(m) if m.iter().any(|m| m.id == 3 && m.status == "đang ngủ")));
        host.kick(3);
        wait(&mut b, |e| matches!(e, Event::Closed(_)));
        wait(&mut a, |e| matches!(e, Event::Members(m) if m.len() == 2));
        drop(host);
        wait(&mut a, |e| matches!(e, Event::Closed(_)));
    }

    #[test]
    fn internet_room_codes_and_frames() {
        for _ in 0..50 {
            let c = new_code();
            assert_eq!(c.len(), 6);
            assert_eq!(read_code(&c).as_deref(), Some(c.as_str()));
        }
        assert_eq!(read_code(" Nha-Minh ").as_deref(), Some("nha-minh"));
        assert!(read_code("123456").is_none(), "a PIN is not a room code");
        assert!(read_code("192.168.1.5").is_none());
        assert!(read_code("ab").is_none());
        let f = Frame { kind: kind::CHAT, from: 3, to: 0, data: b"hi".to_vec() };
        assert_eq!(from_ws(&to_ws(&f)), Some(f));
        assert_eq!(from_ws(&[1, 2]), None);
        let list = format!("k7m2qx{FIELD}Mun{FIELD}mèo{FIELD}3{RECORD}bad code{FIELD}X{FIELD}{FIELD}1{RECORD}ab3d{FIELD}{FIELD}chó{FIELD}99");
        let rooms = parse_public(&list);
        assert_eq!(rooms.len(), 2);
        assert_eq!(rooms[0], PublicRoom { code: "k7m2qx".into(), name: "Mun".into(), kind: "mèo".into(), count: 3 });
        assert_eq!((rooms[1].name.as_str(), rooms[1].count), ("Pet", MAX_PETS));
        assert!(parse_public("").is_empty());
    }

    /// An Internet room on the server in `MPETS_ROOMS` (`npx wrangler dev` in `cloud/` gives
    /// ws://127.0.0.1:8787): open, wrong PIN, chat, order, status, kick, and closing.
    #[test]
    #[ignore]
    fn an_internet_room() {
        let server = cloud_server("").expect("MPETS_ROOMS");
        let code = new_code();
        let mut host = Lan::cloud(&server, &code, "4321", true, Member::new("Chủ", "mèo", "vui"), 0);
        wait(&mut host, |e| matches!(e, Event::Ready { me: 1 }));
        assert!(host.hosting && host.cloud.as_deref() == Some(code.as_str()));
        let mut bad = Lan::cloud(&server, &code, "0000", false, Member::new("Lạ", "chó", ""), 0);
        assert!(matches!(wait(&mut bad, |e| matches!(e, Event::Failed(_))), Event::Failed(m) if m.contains("PIN")));
        let mut a = Lan::cloud(&server, &code, "4321", false, Member::new("An", "người nữ", "khỏe"), 0);
        wait(&mut a, |e| matches!(e, Event::Ready { .. }));
        let mut b = Lan::cloud(&server, &code, "4321", false, Member::new("Bin", "chó", ""), 0);
        wait(&mut b, |e| matches!(e, Event::Ready { .. }));
        wait(&mut host, |e| matches!(e, Event::Members(m) if m.len() == 3));
        assert_eq!((a.me, b.me), (2, 3));
        let names: Vec<_> = host.members.iter().map(|m| (m.id, m.name.as_str(), m.kind.as_str())).collect();
        assert_eq!(names, [(1, "Chủ", "mèo"), (2, "An", "người nữ"), (3, "Bin", "chó")]);
        a.chat(0, "chào cả nhà");
        wait(&mut host, |e| matches!(e, Event::Chat { from: 2, all: true, .. }));
        wait(&mut b, |e| matches!(e, Event::Chat { from: 2, text, .. } if text == "chào cả nhà"));
        b.order(2, ORDER_HEART);
        wait(&mut a, |e| *e == Event::Order { from: 3, order: ORDER_HEART });
        host.movie("https://youtu.be/abc", 3000);
        wait(&mut a, |e| *e == Event::Movie { from: 1, url: "https://youtu.be/abc".into(), delay_ms: 3000 });
        let big = vec![7u8; 2 << 20];
        a.look(3, big.clone());
        wait(&mut b, |e| *e == Event::Look { from: 2, look: big.clone() });
        b.set_status("đang ngủ");
        wait(&mut a, |e| matches!(e, Event::Members(m) if m.iter().any(|m| m.id == 3 && m.status == "đang ngủ")));
        host.kick(3);
        wait(&mut b, |e| matches!(e, Event::Closed(m) if m.contains("mời")));
        wait(&mut a, |e| matches!(e, Event::Members(m) if m.len() == 2));
        drop(host);
        wait(&mut a, |e| matches!(e, Event::Closed(m) if m.contains("đóng phòng")));
    }

    /// A public Internet room (no PIN) shows in the lobby and anyone joins it without a PIN.
    #[test]
    #[ignore]
    fn a_public_internet_room() {
        let server = cloud_server("").expect("MPETS_ROOMS");
        let code = new_code();
        let mut host = Lan::cloud(&server, &code, "", true, Member::new("Mở", "thỏ", ""), 0);
        wait(&mut host, |e| matches!(e, Event::Ready { me: 1 }));
        let lobby = Lobby::start(&server);
        let end = Instant::now() + Duration::from_secs(10);
        while !lobby.rooms().iter().any(|r| r.code == code && r.name == "Mở" && r.count == 1) {
            assert!(Instant::now() < end, "the room shows in the lobby");
            std::thread::sleep(Duration::from_millis(100));
        }
        let mut a = Lan::cloud(&server, &code, "", false, Member::new("Khách", "mèo", ""), 0);
        wait(&mut a, |e| matches!(e, Event::Ready { me: 2 }));
        wait(&mut host, |e| matches!(e, Event::Members(m) if m.len() == 2));
    }
}
