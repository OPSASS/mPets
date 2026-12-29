#![windows_subsystem = "windows"]

mod about;
mod aquarium;
mod brain;
mod bubble;
mod builder;
mod calm;
mod cells;
mod cinema;
mod character;
mod editor;
mod import;
mod life;
mod lan;
mod config;
mod control;
mod death;
mod games;
mod look;
mod mischief;
mod mods;
mod nametag;
mod net;
mod puzzle;
mod draw;
mod sync;
mod giant;
mod grave;
mod home;
mod pad;
mod needs;
mod night;
mod pet;
mod props;
mod room;
mod rng;
mod scene;
mod setup;
mod shop;
mod sound;
mod speech;
mod tabs;
mod talk;
mod update;
mod voice;
mod win;
mod voxel;
mod world;
mod ws;
mod parrot;
mod music;
mod disco;
mod party;
mod farm;
mod visit;

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

use crate::win::RECT;

use brain::{Brain, Personality};
use bubble::{BubbleItem, BubbleMenu, Icon};
use look::Look;
use character::{Character, Glyph, Key, Style};
use config::{Companion, Config};
use games::{GameKind, Session};
use mischief::{Grab, Mischief};
use needs::FOOD_PRICE;
use night::Night;
use pet::{Activity, Input, Mode, Outing, Pet, Social, State};
use props::{Props, POOP_SLOT, SLOT_GIFT, STINK_TIME};
use rng::Rng;
use scene::{Emote, Exercise, Layer, SLOT_LAMP};
use setup::Profile;
use sound::{Sfx, Sound};
use speech::{InputAction, Speech};
use talk::{Act, Persona, Status, Talker, Topic};
use win::{Ev, EvKind, Item, PetWindow, Tray, Waiter, WinKind};
use look::Wear;
use voxel::Species;
use world::World;

/// The second pet: its own character, window and toys.
struct Friend {
    pet: Pet,
    ch: Character,
    win: PetWindow,
    props: Props,
    kind: Companion,
    last: Option<Content>,
    pos: (i32, i32),
    shown: bool,
}

/// Prop windows of the second pet use slots from here on.
const FRIEND_SLOT: u32 = 1_000_000;

#[derive(PartialEq)]
struct Content {
    key: Key,
    view: u8,
    dirt: u8,
    parts: Vec<(Glyph, i32, i32)>,
    sink: i32,
}

/// A piece of mod furniture on the desktop, dragged around by the user.
struct Decor {
    key: String,
    win: PetWindow,
    pos: (i32, i32),
    /// While dragged: where it was grabbed, from its top left corner.
    grab: Option<(i32, i32)>,
}

/// A click-through window showing one prop or UI patch; redrawn only when `key` changes.
struct Overlay {
    win: PetWindow,
    key: u64,
    pos: (i32, i32),
    layer: Layer,
    click: bool,
}

impl Overlay {
    fn new(w: usize, h: usize) -> Self {
        Overlay::with_kind(w, h, WinKind::Overlay)
    }

    fn with_kind(w: usize, h: usize, kind: WinKind) -> Self {
        let mut win = PetWindow::create(kind);
        win.resize(w as i32, h as i32);
        Overlay { win, key: u64::MAX, pos: (i32::MIN, i32::MIN), layer: Layer::Back, click: kind != WinKind::Overlay }
    }

    fn fits(&self, w: usize, h: usize) -> bool {
        self.win.w == w as i32 && self.win.h == h as i32
    }

    fn show(&mut self, key: u64, x: i32, y: i32, draw: impl FnOnce(&mut [u32], usize, usize)) {
        if key != self.key {
            let (w, h) = (self.win.w as usize, self.win.h as usize);
            draw(self.win.buffer(), w, h);
            self.win.present(x, y);
            self.key = key;
            self.pos = (x, y);
        } else if (x, y) != self.pos {
            self.win.move_to(x, y);
            self.pos = (x, y);
        }
    }
}

/// Overlays for one UI element the pet plays with: a patch hiding the original and the copy on top
/// (possibly rotated), or just claw marks over the untouched original.
struct GrabView {
    patch: Option<Overlay>,
    top: Overlay,
    px: Vec<u32>,
    /// 1 = claw marks; otherwise 2 + tilt angle.
    look: i32,
}

impl GrabView {
    fn new(g: &Grab, look: i32) -> Self {
        let e = &g.el;
        let (w, h, px) = if look == 1 {
            (e.w, e.h, mischief::claw_marks(e.w, e.h))
        } else if g.shown_angle() != 0.0 {
            mischief::rotate_px(&e.sprite, e.w, e.h, g.shown_angle())
        } else {
            (e.w, e.h, e.sprite.clone())
        };
        let patch = (look != 1 && e.patch_w > 0).then(|| Overlay::new(e.patch_w, e.patch_h));
        GrabView { patch, top: Overlay::new(w, h), px, look }
    }

    /// Switches to another rotation, reusing the windows (spinning changes it many times).
    fn relook(&mut self, g: &Grab, look: i32) {
        let e = &g.el;
        let (w, h, px) = mischief::rotate_px(&e.sprite, e.w, e.h, g.shown_angle());
        if !self.top.fits(w, h) {
            self.top.win.resize(w as i32, h as i32);
        }
        self.px = px;
        self.look = look;
        self.top.key = u64::MAX;
    }
}

/// Slot of the pet's gear overlay (rope, barbell, gamepad, dream bubble).
const SLOT_GEAR: u32 = 32;
/// Slot of the lead between a person and the animal they walk.
const SLOT_LEAD: u32 = 33;
/// Slot of the emote bubble above the pet.
const SLOT_EMOTE: u32 = 35;
/// Screen px per dot of the emote bubble.
const EMOTE_PS: f32 = 2.0;
/// Longest the pet may carry the real mouse pointer in one go (seconds).
const CURSOR_GRAB: f32 = pet::CARRY_TIME;
/// Seconds after another member's last steering order that our pet's lines still go to them.
const STEER_SAY: f64 = 4.0;
/// Most thrown poops stuck on the screen at once.
const MAX_SPLATS: usize = 5;

fn state_name(s: State) -> &'static str {
    match s {
        State::Idle => "nghỉ",
        State::Walking => "đi dạo",
        State::Running => "chạy",
        State::Playing => "chơi",
        State::Eating => "ăn",
        State::Bathing => "tắm",
        State::Sleeping => "ngủ",
        State::WakingUp => "thức dậy",
        State::Working => "làm việc",
        State::Gaming => "chơi game",
        State::Exercising => "tập thể dục",
        State::Interacting => "chơi với bạn",
        State::Mischief => "nghịch ngợm",
        State::Toilet => "đi vệ sinh",
            State::Cleaning => "được tắm",
        State::Beauty => "làm đẹp",
        State::Talking => "nói chuyện",
        State::Thinking => "suy nghĩ",
        State::Sad => "buồn",
        State::Crying => "khóc",
        State::Dancing => "nhảy múa",
    }
}

mod cmd {
    pub const FEED: u32 = 1;
    pub const BATH: u32 = 2;
    pub const WORK: u32 = 4;
    pub const TOY: u32 = 5;
    pub const BALL: u32 = 6;
    pub const SIT: u32 = 8;
    pub const LIE: u32 = 9;
    pub const SLEEP: u32 = 10;
    pub const SETTINGS: u32 = 11;
    pub const GAME_BADMINTON: u32 = 12;
    pub const GAME_BLOCKS: u32 = 13;
    pub const GAME_SHOOTER: u32 = 14;
    pub const GAME_RUNNER: u32 = 15;
    pub const MOVIE: u32 = 168;
    /// Quiet scenes: praying, meditating, the wooden fish, sunrise, the sea, the Christmas swing.
    pub const GROUP_CALM: u32 = 169;
    pub const CALM0: u32 = 170;
    pub const CALM_LAST: u32 = 175;
    pub const THROW_BALL: u32 = 16;
    pub const GAMING: u32 = 17;
    pub const EX0: u32 = 50;
    pub const EX_LAST: u32 = 57;
    pub const EX_RANDOM: u32 = 58;
    pub const SOUND_TOGGLE: u32 = 70;
    pub const VOL0: u32 = 71;
    pub const VOL_LAST: u32 = 74;
    pub const NIGHT_TOGGLE: u32 = 75;
    pub const TALK: u32 = 18;
    pub const PRAISE: u32 = 19;
    pub const BEAUTY: u32 = 24;
    pub const PROFILE: u32 = 76;
    pub const AUTO_OUTFIT: u32 = 77;
    pub const VIEW_3D: u32 = 108;
    pub const SPECIES0: u32 = 110;
    pub const SPECIES_LAST: u32 = 117;
    pub const FRIEND_NONE: u32 = 120;
    pub const HOME_TOGGLE: u32 = 230;
    pub const GYM_TOGGLE: u32 = 231;
    pub const MIC_TOGGLE: u32 = 232;
    pub const DANCE: u32 = 233;
    pub const DANCE_TOGGLE: u32 = 234;
    pub const BEAMS: u32 = 235;
    pub const DISCO: u32 = 236;
    pub const LIGHT: u32 = 237;
    pub const FRIEND0: u32 = 190;
    pub const FRIEND_LAST: u32 = 197;
    pub const SHOP: u32 = 126;
    pub const ROAM: u32 = 127;
    pub const VOICE: u32 = 128;
    pub const LASER: u32 = 129;
    pub const BROOM: u32 = 140;
    pub const SWEEP_POOP: u32 = 187;
    pub const NAME_OK: u32 = 188;
    pub const NAME_DICE: u32 = 189;
    pub const COVER: u32 = 146;
    pub const FLOWERS: u32 = 147;
    pub const THROW_POOP: u32 = 148;
    /// Big tricks over the screen: hand gestures, flowers, a thrown poop.
    pub const GROUP_TRICKS: u32 = 149;
    pub const HI: u32 = 150;
    pub const FIST: u32 = 151;
    pub const POINT: u32 = 152;
    pub const SHUSH: u32 = 153;
    pub const FOOT: u32 = 154;
    pub const PUNCH: u32 = 155;
    pub const KICK: u32 = 156;
    /// The giant hand gestures (under the big tricks).
    pub const GROUP_GESTURES: u32 = 157;
    pub const FLEX: u32 = 158;
    pub const YOU: u32 = 159;
    pub const FINGER_HEART: u32 = 160;
    pub const OK_HAND: u32 = 161;
    pub const THUMB_UP: u32 = 162;
    pub const THUMB_DOWN: u32 = 163;
    pub const BACK_HAND: u32 = 164;
    pub const BUMP: u32 = 165;
    pub const HEART_HANDS: u32 = 166;
    pub const PEACE: u32 = 167;
    pub const TOY_MOUSE: u32 = 141;
    pub const FRIEND_MAN: u32 = 142;
    pub const FRIEND_WOMAN: u32 = 143;
    pub const FRIEND_PHOTO_MAN: u32 = 144;
    pub const FRIEND_PHOTO_WOMAN: u32 = 145;
    pub const AUTOSTART: u32 = 78;
    pub const DRESS: u32 = 79;
    pub const TALK0: u32 = 80;
    pub const TALK_LAST: u32 = 83;
    pub const AUTO0: u32 = 84;
    pub const AUTO_LAST: u32 = 86;
    pub const SAD0: u32 = 87;
    pub const SAD_LAST: u32 = 89;
    pub const SLEEP_OFF: u32 = 90;
    pub const SLEEP0: u32 = 91;
    pub const SLEEP_LAST: u32 = 94;
    pub const WAKE0: u32 = 95;
    pub const WAKE_LAST: u32 = 98;
    pub const BACK: u32 = 100;
    pub const GROUP_GAMES: u32 = 104;
    pub const GROUP_CARE: u32 = 101;
    pub const GROUP_EMOTE: u32 = 102;
    pub const GROUP_POSE: u32 = 103;
    pub const GROUP_PLAY: u32 = 105;
    pub const GROUP_EXERCISE: u32 = 106;
    /// Things to do with another pet in the LAN room.
    pub const GROUP_FRIEND: u32 = 109;
    /// The room's jigsaw.
    pub const GROUP_PUZZLE: u32 = 176;
    /// The fish tank: set up, or its menu opened.
    pub const TANK: u32 = 177;
    /// The poultry yard: set up, or its menu opened.
    pub const FARM: u32 = 239;
    /// The livestock yard: set up, or its menu opened.
    pub const RANCH: u32 = 240;
    pub const MORTAL: u32 = 178;
    /// Opens the bubbles of the dead pet's grave.
    pub const GRAVE: u32 = 185;
    /// Makes the fish tank the pet.
    pub const TANK_PET: u32 = 186;
    pub const FOLLOW: u32 = 238;
    pub const SKELETON: u32 = 179;
    pub const SUMMON: u32 = 20;
    pub const CHASE: u32 = 21;
    pub const STEAL: u32 = 22;
    pub const MISCHIEF_TOGGLE: u32 = 23;
    pub const SIZE0: u32 = 30;
    pub const STYLE_PIXEL: u32 = 40;
    pub const STYLE_DETAIL: u32 = 41;
    pub const IMPORT: u32 = 42;
    pub const KIND_ANIMAL: u32 = 44;
    pub const KIND_HUMAN: u32 = 45;
    pub const DEFAULT_PERSON: u32 = 46;
    pub const EXIT: u32 = 99;
    /// Mods: turning each on or off, their characters, their gestures (as bubbles).
    pub const MOD_TOGGLE0: u32 = 1000;
    pub const MOD_TOGGLE_LAST: u32 = 1099;
    pub const MODCHAR0: u32 = 1100;
    pub const MODCHAR_LAST: u32 = 1199;
    pub const MODGEST0: u32 = 1200;
    pub const MODGEST_LAST: u32 = 1299;
    pub const MOD_OPEN: u32 = 1300;
    pub const MOD_RELOAD: u32 = 1301;
    pub const MOD_EDIT: u32 = 1302;
    pub const ABOUT: u32 = 107;
    pub const UPDATE_CHECK: u32 = 130;
    pub const UPDATE_AUTO: u32 = 131;
    pub const UPDATE_INSTALL: u32 = 132;
    pub const RUN: u32 = 180;
    pub const SPRAWL: u32 = 181;
    pub const PLEAD: u32 = 182;
    pub const TURN_BACK: u32 = 183;
    pub const CORNER: u32 = 184;
    pub const EMOTE0: u32 = 280;
    pub const EMOTE_LAST: u32 = 292;
    pub const LAN0: u32 = 300;
}

/// Menu entries for every emote.
fn emote_items() -> Vec<Item<'static>> {
    Emote::ALL.iter().enumerate().map(|(i, e)| Item::Cmd(cmd::EMOTE0 + i as u32, e.name(), false)).collect()
}

struct App {
    win: PetWindow,
    tray: Tray,
    world: World,
    pet: Pet,
    ch: Character,
    friend: Option<Friend>,
    /// Seconds until the two pets may do something together again.
    social_cd: f32,
    /// Both pets are in a fight that still needs a winner.
    fighting: bool,
    /// How long the two pets have been next to each other, and the wait until that sets them
    /// off again (none right after the user put one there).
    close_t: f32,
    close_cd: f32,
    cfg: Config,
    rng: Rng,
    props: Props,
    mis: Mischief,
    prop_views: HashMap<u32, Overlay>,
    grab_views: HashMap<u32, GrabView>,
    bubble: Option<BubbleMenu>,
    /// Giant hand or bouquet held out over the screen, and a poop thrown at it.
    giant: Option<giant::Giant>,
    /// The pet's limb reaching up to the mouse pointer (see `reach_tick`), and
    /// whether it is still catching up with it.
    reach: Option<giant::Reach>,
    reach_moving: bool,
    /// A mod gesture asked for (index into `mods::current().gestures`) and when.
    mod_gesture: Option<(usize, f64)>,
    /// Mod furniture standing on the desktop.
    decor: Vec<Decor>,
    /// An animal's home and play tower on the desktop.
    furniture: Vec<home::Furniture>,
    /// The parrot's microphone, open while a parrot may listen.
    ear: Option<parrot::Ear>,
    /// Phrases the parrot picked up this session (kept in memory only).
    phrases: Vec<std::sync::Arc<[i16]>>,
    /// A phrase about to be repeated, after the delay.
    mimic: Option<(f32, std::sync::Arc<[i16]>)>,
    mimic_cd: f32,
    /// Seconds until the parrot comes out with something it picked up earlier.
    babble_t: f32,
    /// Seconds the ear stays shut, so the parrot does not copy its own sounds.
    deaf_t: f32,
    mic_warned: bool,
    splats: Vec<giant::Splat>,
    cracks: Vec<giant::Crack>,
    glitch: Option<giant::Glitch>,
    /// When the pet last used its hands on a key (see `control::HAND_GAP`).
    hand_t: f64,
    /// Last screen capture for the pet's hands: area, time, and the elements not yet taken.
    scan_cache: Option<(RECT, f64, Vec<mischief::Element>)>,
    /// Poop being dragged by the user: (index, offset from cursor).
    drag_poop: Option<(usize, f32, f32)>,
    /// The ball is in the user's hand: recent cursor samples (time, x, y) for the throw.
    drag_ball: Option<Vec<(f64, f32, f32)>>,
    /// Bowl, furniture or laser pen in the user's hand: (slot, offset from the cursor).
    drag_item: Option<(u32, f32, f32)>,
    /// The pet is moving the real mouse pointer: (seconds so far, where it was put).
    grab_real: Option<(f32, (f32, f32))>,
    /// The user took the pointer back (or the time is up): no more until the copy is gone.
    grab_block: bool,
    /// Pets playing laser: seconds left, where the dot is heading, seconds to the next turn.
    laser_game: Option<(f32, (f32, f32), f32)>,
    /// The chat box is open for a video link (see `cmd::MOVIE`).
    movie_ask: bool,
    flies: Option<Overlay>,
    game: Option<Session>,
    /// The quiet scene along the bottom of the screen, alone or with the room.
    calm: Option<calm::Calm>,
    /// The quiet scene goes in the bottom left corner (else the right), as the user last put it.
    calm_left: bool,
    start: Instant,
    last_content: Option<Content>,
    last_pos: (i32, i32),
    pet_shown: bool,
    world_t: f32,
    top_t: f32,
    fs_t: f32,
    save_t: f32,
    hidden: bool,
    importing: Option<Receiver<(Result<PathBuf, String>, bool, bool)>>,
    /// A pose sheet redrawn by AI being fitted to its template (see `import::Request::sheet`).
    importing_sheet: Option<Receiver<Result<mods::Base, String>>>,
    /// Local server of the mod art editor, started the first time it is opened.
    editor: Option<editor::Server>,
    /// The photo being imported is for the friend (a woman when true), not the pet itself.
    import_friend: Option<bool>,
    updater: update::Updater,
    /// Unix time of the next automatic update check.
    update_at: u64,
    update_failed: bool,
    /// The user started this check or install, so "already up to date" and errors are reported too.
    update_manual: bool,
    /// A version found by itself waits until the user is done playing or leaves the room.
    update_waits: bool,
    quit: bool,
    sound: Sound,
    night: Night,
    /// Local late-night hours.
    late: bool,
    /// Inside the pets' sleeping hours, and whether the user put the light on meanwhile.
    sleepy: bool,
    lit: bool,
    /// Seconds of care since the personality was last checked against the user's handling.
    temper_t: f32,
    last_fg: usize,
    fg_t: f32,
    speech: Speech,
    talker: Talker,
    /// Seconds until the pet starts a conversation by itself.
    chat_t: f32,
    /// Seconds the user has been using the computer without a break.
    usage_t: f32,
    water_t: f32,
    greeted: bool,
    /// Show the introduction once the pet has landed (right after creating it).
    intro: bool,
    last_sys_idle: f32,
    /// Seconds since the pet last spoke on its own (keeps it from chattering).
    said_t: f32,
    /// Affection last shown, and until when the hearts stay up after it changed.
    /// The hearts are up (the speech bubble sits above them).
    /// Emote bubble above the head and when it disappears.
    emote: Option<(Emote, f64)>,
    /// Next time the pet may show how it feels on its own.
    emote_next: f64,
    net: net::Net,
    tank: aquarium::Tank,
    /// The poultry yard and the livestock yard.
    farms: [farm::Farm; 2],
    /// What the pet is up to with the animals of a yard, and seconds until it thinks of it again.
    visit: Option<visit::Visit>,
    visit_cd: f32,
    /// Both ends of the lead the pet has an animal of a yard on.
    lead: Option<((f32, f32), (f32, f32))>,
    /// The animal the open bubbles are about, as their level.
    told: Option<u32>,
    /// The tank has taken the pet's place (follows `cfg.tank_pet`).
    tank_main: bool,
    graves: grave::Graves,
    /// Listens to the music the computer plays.
    music: music::Music,
    /// The mirror ball and its lights, for party music.
    disco: disco::Disco,
}

/// Bedside hours: inside [sleep, wake) wrapping around midnight.
fn in_bedtime(cfg: &Config, hour: u32) -> bool {
    match cfg.sleep_hour {
        None => false,
        Some(s) if s <= cfg.wake_hour => hour >= s && hour < cfg.wake_hour,
        Some(s) => hour >= s || hour < cfg.wake_hour,
    }
}

/// Speed of the hand, px per second, from which letting go of a ball throws it.
const THROW_SPEED: f32 = 350.0;

/// Whose voice the sounds use.
fn who_of(cfg: &Config) -> sound::Who {
    if cfg.human {
        sound::Who::Person { female: cfg.female }
    } else {
        sound::Who::Animal(if cfg.character.is_none() { cfg.species } else { Species::Cat })
    }
}

fn persona(cfg: &Config) -> Persona {
    Persona {
        name: cfg.name.clone(),
        user: cfg.address.clone(),
        me: cfg.self_word.clone(),
        animal: !cfg.human,
        species: if cfg.character.is_none() { cfg.species } else { Species::Cat },
        personality: Personality::from_index(cfg.personality.unwrap_or(0)),
    }
}

fn profile_of(cfg: &Config) -> Profile {
    let kind = if cfg.tank_pet {
        3
    } else if is_builtin_person(cfg) {
        0
    } else if cfg.character.is_none() {
        1
    } else {
        2
    };
    Profile {
        name: cfg.name.clone(),
        kind,
        species: cfg.species,
        three_d: cfg.three_d,
        wear: cfg.wear,
        owned: cfg.owned.clone(),
        female: cfg.female,
        look: cfg.look,
        personality: cfg.personality.unwrap_or(0),
        address: cfg.address.clone(),
        self_word: cfg.self_word.clone(),
    }
}

/// Stores a profile from the creation dialog in the config.
fn apply_profile(cfg: &mut Config, p: &Profile) {
    let before = profile_of(cfg);
    if before.kind != p.kind || (p.kind == 1 && before.species != p.species) {
        cfg.fresh_character();
    }
    cfg.name = p.name.clone();
    cfg.female = p.female;
    cfg.look = Look { female: p.female, ..p.look };
    cfg.personality = Some(p.personality);
    cfg.address = p.address.clone();
    cfg.self_word = p.self_word.clone();
    match p.kind {
        0 => {
            cfg.character = Some(PathBuf::from(BUILTIN_PERSON));
            cfg.human = true;
        }
        1 => {
            cfg.character = None;
            cfg.human = false;
            cfg.species = p.species;
            cfg.wear.coat = p.wear.coat;
        }
        3 => cfg.tank_pet = true,
        _ => {}
    }
    cfg.three_d = p.three_d;
    cfg.created = true;
}

/// Stored in the config instead of an image path for the built-in person.
const BUILTIN_PERSON: &str = "builtin:person";

fn is_builtin_person(cfg: &Config) -> bool {
    cfg.character.as_ref().is_some_and(|p| p.as_os_str() == BUILTIN_PERSON)
}

/// Where a giant arm (or leg) leaves a pet with feet at `p` holding out trick `st` toward
/// `toward` (-1 left, 1 right): the shoulder (or hip) its pose left bare, in one straight line,
/// else the tip of its raised hand, hidden under it.
fn stunt_shoulder(ch: &Character, human: bool, st: pet::Stunt, p: (f32, f32), toward: f32) -> (f32, f32) {
    let (bw, bh) = ch.body_px();
    let (px, py) = p;
    let at = |(x, y): (f32, f32)| (px + toward * x, py - y);
    // A photo whose arms do not move keeps them down: the arm leaves from the shoulder, never
    // from a leg or a coat tail taken for the hand.
    let shoulder = human.then(|| ch.shoulder());
    let low = |y: f32| shoulder.is_some_and(|s| y < s.1 - bh * 0.15);
    match (st, human) {
        (pet::Stunt::Throw, _) => (px + toward * bw * 0.3, py - bh * 0.55),
        (pet::Stunt::Foot, true) => ch.leg_from.map_or((px + toward * bh * 0.12, py - bh * 0.3), at),
        (pet::Stunt::Foot, false) => (px, py - bh * 0.35),
        _ => ch.reach_from.filter(|p| !low(p.1)).map_or_else(
            || {
                // A pixel back from the tip, so the arm's thin end hides under the pet's hand.
                let (hx, hy) = ch.hand_tip(Key::Reach);
                if let Some(s) = shoulder.filter(|_| low(hy)) {
                    return at(s);
                }
                let back = ch.scale as f32;
                (px + toward * (hx - back), py - hy + back)
            },
            at,
        ),
    }
}

/// Seconds between two automatic looks for a new version while the app stays open.
const UPDATE_EVERY: u64 = 6 * 3600;
/// Seconds before a check that failed (no network yet, say) is tried again.
const UPDATE_RETRY: u64 = 600;

/// Seconds two pets stand side by side before they fight or kiss.
const CLOSE_TIME: f32 = 1.0;

/// The giant limb (or, for the bouquet, the zoomed head) a pet with feet at `p` holds out at
/// the viewer for trick `st`, toward `toward`.
fn make_giant(ch: &Character, human: bool, st: pet::Stunt, p: (f32, f32), toward: f32, area: RECT, hold: f32) -> giant::Giant {
    // An animal runs to get the bouquet and brings it in its mouth; a person holds it out in a giant hand.
    if st == pet::Stunt::Flowers && !human {
        return giant::Giant::fetch(ch, area, p, hold, false);
    }
    let shoulder = stunt_shoulder(ch, human, st, p, toward);
    let (skin, sleeve) = limb_colors(ch, human, st);
    giant::Giant::new(stunt_show(st, human), area, shoulder, skin, sleeve, hold, ch.scale)
}

/// What the pet says as it does trick `st`.
fn stunt_line(st: pet::Stunt) -> Option<&'static str> {
    match st {
        pet::Stunt::Hi => Some("Hi!"),
        pet::Stunt::Fist => Some("Cố lên nào!"),
        pet::Stunt::Point => Some("Bạn đó!"),
        pet::Stunt::Shush => Some("Suỵt!"),
        pet::Stunt::Foot => Some("Hihi, chân nè!"),
        pet::Stunt::Flex => Some("Khỏe chưa!"),
        pet::Stunt::You => Some("Chính bạn đó!"),
        pet::Stunt::FingerHeart => Some("Thương bạn!"),
        pet::Stunt::Ok => Some("Ổn áp!"),
        pet::Stunt::ThumbUp => Some("Tuyệt vời!"),
        pet::Stunt::ThumbDown => Some("Chán ghê!"),
        pet::Stunt::Back => Some("Bye bye!"),
        pet::Stunt::Bump => Some("Bùm!"),
        pet::Stunt::Heart => Some("Yêu bạn nhiều!"),
        pet::Stunt::Peace => Some("Yeah!"),
        _ => None,
    }
}

/// What a pet holds out for trick `st`: a person's hand, an animal's paw, or the bouquet.
fn stunt_show(st: pet::Stunt, human: bool) -> giant::Show {
    let g = match st {
        pet::Stunt::Hi => giant::Gesture::Hi,
        pet::Stunt::Fist => giant::Gesture::Fist,
        pet::Stunt::Point => giant::Gesture::Point,
        pet::Stunt::Shush => giant::Gesture::Shush,
        pet::Stunt::Foot => giant::Gesture::Foot,
        pet::Stunt::Flex => giant::Gesture::Flex,
        pet::Stunt::You => giant::Gesture::You,
        pet::Stunt::FingerHeart => giant::Gesture::FingerHeart,
        pet::Stunt::Ok => giant::Gesture::Ok,
        pet::Stunt::ThumbUp => giant::Gesture::ThumbUp,
        pet::Stunt::ThumbDown => giant::Gesture::ThumbDown,
        pet::Stunt::Back => giant::Gesture::Back,
        pet::Stunt::Bump => giant::Gesture::Punch,
        pet::Stunt::Heart => giant::Gesture::Heart,
        pet::Stunt::Peace => giant::Gesture::Peace,
        _ => giant::Gesture::Spread,
    };
    match st {
        pet::Stunt::Flowers => giant::Show::Flowers,
        _ if human => giant::Show::Hand(g),
        _ => giant::Show::Paw(g),
    }
}

/// The giant limb's skin (hand or fur) and, for people, the sleeve (or trouser leg) it comes
/// out of: its color, else a dark red one.
fn limb_colors(ch: &Character, human: bool, st: pet::Stunt) -> (u32, Option<u32>) {
    let skin = if human { giant::HAND_SKIN } else { fur_color(ch) };
    // A turning (3D) figure's arm is too thin and shaded to read its sleeve from: its shirt is.
    let cloth = match st {
        pet::Stunt::Foot => ch.leg_cloth.or_else(|| ch.pants_color()),
        _ if ch.turns() => ch.shirt_color(),
        _ => ch.reach_cloth.or_else(|| ch.shirt_color()),
    };
    (skin, human.then(|| cloth.unwrap_or(0xFF8C_2F3A)))
}

/// The most common bright color of a standing pet (its fur).
fn fur_color(ch: &Character) -> u32 {
    let f = ch.frame(Key::Stand);
    let mut count: HashMap<u32, usize> = HashMap::new();
    for &c in &f.px {
        if c >> 24 == 0xFF {
            let (r, g, b) = ((c >> 16) & 255, (c >> 8) & 255, c & 255);
            if r + g + b > 180 {
                *count.entry(c).or_default() += 1;
            }
        }
    }
    count.into_iter().max_by_key(|(_, n)| *n).map_or(0xFFF4_A259, |(c, _)| c)
}

/// The two main fur colors of a pet: the most common bright one, and a clearly different
/// second one for the patches on the limb reaching for the pointer, if it has one.
fn fur_colors(ch: &Character, sp: Species) -> (u32, Option<u32>) {
    let f = ch.frame(Key::Stand);
    // A snake's belly shows more than its back: its colors are read from the raised head and neck.
    let rows = if sp == Species::Snake { f.h / 2 } else { f.h };
    // A cat's dark outline makes the black patches of a calico; others only have real markings.
    let outline = character::palette(b'K') & 0xFF_FFFF;
    let mut count: HashMap<u32, usize> = HashMap::new();
    for &c in f.px[..rows * f.w].iter().filter(|&&c| c >> 24 == 0xFF) {
        *count.entry(c & 0xFF_FFFF).or_default() += 1;
    }
    let bright = |c: u32| (c >> 16 & 255) + (c >> 8 & 255) + (c & 255) > 180;
    let main = if sp == Species::Snake {
        count.iter().filter(|(c, _)| bright(**c)).max_by_key(|(_, n)| **n).map_or(0x3F_9E52, |(c, _)| *c)
    } else {
        fur_color(ch) & 0xFF_FFFF
    };
    let rgb = |c: u32| [(c >> 16) & 255, (c >> 8) & 255, c & 255].map(|v| v as i32);
    let far = |a: u32, b: u32| rgb(a).iter().zip(rgb(b)).map(|(x, y)| (x - y).abs()).sum::<i32>() > 120;
    let total = count.values().sum::<usize>().max(1);
    let patch = count
        .into_iter()
        .filter(|&(c, n)| n * 12 > total && (sp == Species::Cat || c != outline) && far(c, main) && rgb(c).iter().sum::<i32>() > 90 && far(c, 0xF6_F2EA))
        .max_by_key(|&(_, n)| n)
        .map(|(c, _)| c);
    (main, patch)
}

/// The friend as a person: from its photo, else a built-in figure dressed unlike the pet.
fn friend_character(cfg: &Config, female: bool, photo: Option<&PathBuf>, three_d: bool) -> Character {
    if let Some(p) = photo {
        if three_d {
            let views: Vec<image::RgbaImage> = builder::sheet_views(p).iter().filter_map(|v| image::open(v).ok()).map(|i| i.to_rgba8()).collect();
            if views.len() == 4 || views.len() == 8 {
                return Character::from_views(&views, cfg.style, cfg.size);
            }
        }
        if let Ok(img) = image::open(p) {
            return Character::from_cutout(&img.to_rgba8(), cfg.style, cfg.size);
        }
    }
    let mut look = Look::for_gender(female);
    look.hair_color = (cfg.look.hair_color + 2) % look::HAIR_COLORS.len() as u8;
    look.outfit = match (female, cfg.look.outfit) {
        (true, 5) => 7,
        (true, _) => 5,
        (false, 8) => 1,
        (false, _) => 8,
    };
    if cfg.three_d { Character::person_3d(cfg.size, &look) } else { Character::person(cfg.size, &look) }
}

/// The photo a photo character is shown with in the shop: its front view or its only picture.
fn photo_source(cfg: &Config, p: &PathBuf) -> Option<image::RgbaImage> {
    let path = if cfg.photo_3d { builder::sheet_views(p).into_iter().next().unwrap_or_else(|| p.clone()) } else { p.clone() };
    image::open(path).ok().map(|i| i.to_rgba8())
}

/// The user's pet at its stage of life.
fn load_character(cfg: &Config) -> Character {
    let stage = cfg.stage();
    let mut ch = pet_character(cfg);
    // A built-in person's hair goes white with age; other figures only fade.
    if stage == life::Stage::Elder && is_builtin_person(cfg) && cfg.mod_char.is_none() {
        let hair = look::HAIR_COLORS[cfg.look.hair_color as usize % look::HAIR_COLORS.len()].1;
        ch = ch.swap_head_color(character::palette(hair), character::palette(b'k'));
    }
    ch.for_stage(stage)
}

/// The user's pet grown up, its poses replaced by a drawn sheet of them when there is one (see
/// `sheet_name`).
fn pet_character(cfg: &Config) -> Character {
    if cfg.skeleton {
        let animal = (!cfg.human).then_some(if cfg.character.is_none() { cfg.species } else { Species::Cat });
        return Character::skeleton(animal, cfg.size, cfg.three_d);
    }
    if let Some(ch) = mod_character(cfg) {
        return ch;
    }
    let Some(img) = sheet_name(cfg).and_then(|n| mods::art::image(&n)) else { return build_character(cfg) };
    if is_builtin_person(cfg) {
        Character::person_with_sheet(cfg.size, &Look { female: cfg.female, ..cfg.look }, &img)
    } else {
        Character::animal_with_sheet(cfg.species, cfg.size, cfg.wear, &img)
    }
}

/// The mod character chosen, drawn over the built-in pet it is based on, while its mod is on
/// and no photo character is chosen.
fn mod_character(cfg: &Config) -> Option<Character> {
    if cfg.character.is_some() && !is_builtin_person(cfg) {
        return None;
    }
    let mods = mods::current();
    let m = mods.char(cfg.mod_char.as_deref()?)?;
    let sheet = image::open(&m.sheet).ok()?.to_rgba8();
    Some(match m.base {
        mods::Base::Animal(sp) => Character::animal_with_sheet(sp, cfg.size, look::Wear { coat: 0, ..cfg.wear }, &sheet),
        mods::Base::Person { female } => Character::person_with_sheet(cfg.size, &Look { female, ..cfg.look }, &sheet),
    })
}

/// The art file with every pose of a flat built-in pet: `pets/man.png` or `pets/woman.png`
/// for a person, else the animal's (`pets/cat.png`...). Shop accessories are drawn over it.
fn sheet_name(cfg: &Config) -> Option<String> {
    if cfg.three_d {
        return None;
    }
    if is_builtin_person(cfg) {
        return Some(format!("pets/{}.png", if cfg.female { "woman" } else { "man" }));
    }
    cfg.character.is_none().then(|| format!("pets/{}.png", mods::art::snake(&format!("{:?}", cfg.species))))
}

fn build_character(cfg: &Config) -> Character {
    if is_builtin_person(cfg) {
        return if cfg.three_d { Character::person_3d(cfg.size, &cfg.look) } else { Character::person(cfg.size, &cfg.look) };
    }
    if let Some(p) = &cfg.character {
        // Accessories bought in the shop are drawn onto the photos (glasses only where a face shows).
        if cfg.photo_3d {
            let views: Vec<image::RgbaImage> = builder::sheet_views(p)
                .iter()
                .filter_map(|v| image::open(v).ok())
                .enumerate()
                .map(|(i, img)| character::dress_photo(&img.to_rgba8(), cfg.wear, i == 0))
                .collect();
            if views.len() == 4 || views.len() == 8 {
                return Character::from_views(&views, cfg.style, cfg.size);
            }
        }
        if let Ok(img) = image::open(p) {
            return Character::from_cutout(&character::dress_photo(&img.to_rgba8(), cfg.wear, true), cfg.style, cfg.size);
        }
    }
    if cfg.three_d { Character::animal_3d(cfg.species, cfg.size, cfg.wear) } else { Character::animal_2d(cfg.species, cfg.size, cfg.wear) }
}

/// The lead hanging from the hand at `from` to the collar at `to`, `s` pixels a dot.
fn lead_view(from: (f32, f32), to: (f32, f32), s: f32) -> scene::View {
    let (dx, dy) = (((to.0 - from.0) / s).round() as i32, ((to.1 - from.1) / s).round() as i32);
    let (art, ox, oy) = scene::lead(dx, dy);
    let (w, h) = (art.first().map_or(0, |r| r.len()) as f32, art.len() as f32);
    let (left, top) = (from.0 - ox as f32 * s, from.1 - oy as f32 * s);
    let mut v = scene::View::single(art, 0, left + w * s / 2.0, top + h * s);
    v.layer = Layer::Front;
    v
}

impl App {
    fn new() -> Self {
        let mut cfg = Config::load();
        mods::reload(&cfg.mods_off);
        // First run (or first run of this version): create the pet before it appears.
        let first = !cfg.created;
        if first {
            if cfg.personality.is_none() {
                cfg.personality = Some((Rng::new().next_u64() % Personality::ALL.len() as u64) as usize);
            }
            if cfg.name.is_empty() && cfg.character.is_none() {
                // A brand new user starts with a person; old cat owners keep their cat preselected.
                cfg.character = if config::data_dir().join("config.txt").exists() { None } else { Some(PathBuf::from(BUILTIN_PERSON)) };
                cfg.human = cfg.character.is_some();
            }
            let photo = (cfg.character.is_some() && !is_builtin_person(&cfg))
                .then(|| load_character(&cfg).mini(Key::Stand, (170.0 * win::system_scale()) as usize));
            if let (Some(p), _) = setup::run(&profile_of(&cfg), photo, true, None) {
                apply_profile(&mut cfg, &p);
            }
            cfg.created = true;
            cfg.save();
        }
        if !second_copy() {
            win::set_autostart(cfg.autostart);
        }
        let cfg = cfg;
        let win = PetWindow::create(WinKind::Pet);
        let world = World::new(win.hwnd as usize);
        let ch = load_character(&cfg);
        let tray = Tray::new(win.hwnd, win::make_icon(&ch.icon_pixels()), "MPets");
        let (cx, _) = win::cursor();
        let top = world.monitor_at(cx as i32, 0).map(|m| m.work.top).unwrap_or(0);

        let mut pet = Pet::new(cx, 0.0);
        pet.chase_enabled = cfg.chase;
        pet.follow_cursor = cfg.follow;
        pet.steal_enabled = cfg.steal;
        pet.mischief_enabled = cfg.mischief;
        pet.human = cfg.human;
        pet.female = cfg.female;
        pet.auto_outfit = cfg.auto_outfit;
        pet.autonomy = cfg.autonomy;
        pet.sadness = cfg.sadness;
        pet.needs.hunger = cfg.hunger;
        pet.needs.dirt = cfg.dirt;
        pet.needs.mood = cfg.mood;
        pet.needs.coins = cfg.coins;
        let offline = if cfg.saved_at > 0 { config::now_secs().saturating_sub(cfg.saved_at) as f32 } else { 0.0 };
        if cfg.saved_at > 0 {
            pet.needs.offline(config::now_secs().saturating_sub(cfg.saved_at) as f32);
        }
        let mut rng = Rng::new();
        let mut cfg = cfg;
        // A few coins for the first visit of each day.
        let today = config::now_secs() / 86_400;
        if cfg.bonus_day != today {
            if cfg.bonus_day != 0 {
                pet.needs.coins += 5;
            }
            cfg.bonus_day = today;
        }
        // Each pet gets its own character the first time it runs.
        let pers = *cfg.personality.get_or_insert((rng.next_u64() % Personality::ALL.len() as u64) as usize);
        pet.brain = Brain::new(Personality::from_index(pers), cfg.energy, cfg.affection);
        pet.brain.stage = cfg.stage();
        if let Some(t) = cfg.temper {
            pet.brain.temper = t;
        }
        if cfg.saved_at > 0 {
            // A few points of fondness lost per hour the app was closed, 30 at most.
            let hours = config::now_secs().saturating_sub(cfg.saved_at) as f32 / 3600.0;
            pet.brain.like(-(hours * 4.0).min(30.0));
        }
        let mut sound = Sound::new(cfg.sound, cfg.volume as f32 / 100.0);
        sound.who = who_of(&cfg);
        for (sfx, data) in voice::load_all() {
            sound.set_custom(sfx, Some(data));
        }
        let speech = Speech::new(win::system_scale());
        let talker = Talker::new(persona(&cfg));
        let chat_t = rng.range(4.0, 8.0);

        let mut app = App {
            win,
            tray,
            world,
            pet,
            ch,
            friend: None,
            social_cd: 20.0,
            fighting: false,
            close_t: 0.0,
            close_cd: 0.0,
            cfg,
            rng,
            props: Props::new(),
            mis: Mischief::new(),
            prop_views: HashMap::new(),
            grab_views: HashMap::new(),
            bubble: None,
            giant: None,
            reach: None,
            reach_moving: false,
            mod_gesture: None,
            decor: Vec::new(),
            furniture: Vec::new(),
            ear: None,
            phrases: Vec::new(),
            mimic: None,
            mimic_cd: 0.0,
            babble_t: 240.0,
            deaf_t: 0.0,
            mic_warned: false,
            splats: Vec::new(),
            cracks: Vec::new(),
            glitch: None,
            hand_t: -1.0,
            scan_cache: None,
            drag_poop: None,
            drag_ball: None,
            drag_item: None,
            grab_real: None,
            grab_block: false,
            laser_game: None,
            movie_ask: false,
            flies: None,
            game: None,
            calm: None,
            calm_left: false,
            start: Instant::now(),
            last_content: None,
            last_pos: (i32::MIN, i32::MIN),
            pet_shown: true,
            world_t: 0.0,
            top_t: 0.0,
            fs_t: 0.0,
            save_t: 60.0,
            hidden: false,
            importing: None,
            importing_sheet: None,
            editor: None,
            import_friend: None,
            updater: update::Updater::new(),
            // Once at every start, but not right after an update: a release that still calls
            // itself old would be installed over and over.
            update_at: config::now_secs() + if std::env::args().any(|a| a == update::UPDATED_FLAG) { UPDATE_EVERY } else { 5 },
            update_failed: false,
            update_manual: false,
            update_waits: false,
            quit: false,
            sound,
            night: Night::new(),
            late: false,
            sleepy: false,
            lit: false,
            temper_t: 0.0,
            last_fg: 0,
            fg_t: 0.0,
            speech,
            talker,
            chat_t,
            usage_t: 0.0,
            water_t: 0.0,
            greeted: false,
            intro: first,
            last_sys_idle: 0.0,
            said_t: 0.0,
            emote: None,
            emote_next: 20.0,
            net: net::Net::default(),
            tank: aquarium::Tank::load(offline),
            farms: [false, true].map(|herd| farm::Farm::load(herd, offline)),
            visit: None,
            visit_cd: 60.0,
            lead: None,
            told: None,
            tank_main: false,
            graves: grave::Graves::load(),
            music: music::Music::new(),
            disco: disco::Disco::new(),
        };
        app.tray.set_tip(&app.tray_tip());
        if std::mem::take(&mut app.cfg.reborn) && !app.cfg.no_pet() {
            let name = app.pet_name();
            app.tray.notify("MPets", &format!("{name} trở lại làm em bé. Hãy chăm sóc để {name} lớn lên nhé!"));
            app.save();
        }
        app.apply_character();
        app.pet.summon(cx, top as f32);
        app.sync_decor();
        app.init_graves();
        app.settle_kind();
        app
    }

    fn now(&self) -> f64 {
        self.start.elapsed().as_secs_f64()
    }

    fn apply_character(&mut self) {
        let (w, h) = self.ch.window_size();
        self.win.resize(w as i32, h as i32);
        let (bw, bh) = self.ch.body_px();
        self.pet.set_body(bw, bh);
        self.pet.set_eyes(self.ch.eyes);
        let climb = self.ch.frame(Key::Climb0);
        let sc = self.ch.scale as f32;
        self.pet.set_climb_size(climb.w as f32 * sc, climb.h as f32 * sc);
        // Furniture is drawn for a pet about 22 dots tall: sized for the grown-up pet, so a
        // baby is small among full-size things.
        self.props.s = (self.ch.grown_height() / 22.0).round().clamp(1.0, 9.0);
        if let Some(sc) = &mut self.props.scene {
            sc.fit(bh);
        }
        self.props.cursor_ps = self.win.dpi_scale().round().max(1.0);
        self.prop_views.clear();
        self.last_content = None;
        self.reach = None;
        self.pet.species = if self.cfg.character.is_none() { self.cfg.species } else { Species::Cat };
        self.sync_furniture();
        self.sync_ear();
        self.make_friend();
    }

    fn is_parrot(&self) -> bool {
        self.pet.species == Species::Parrot && self.cfg.character.is_none() && !self.cfg.human && !self.cfg.no_pet()
    }

    /// Opens or closes the parrot's microphone to match the pet, asking once before it is
    /// ever used.
    fn sync_ear(&mut self) {
        let parrot = self.is_parrot();
        if parrot && self.cfg.mic.is_none() {
            let yes = win::ask(
                self.win.hwnd,
                "Vẹt có thể nhại lại giọng bạn. Để nghe được, MPets cần dùng micro của máy.\n\n\
                 Tiếng thu được chỉ nằm trong bộ nhớ khi ứng dụng đang chạy, không lưu ra file và không gửi đi đâu.\n\n\
                 Cho phép vẹt dùng micro?\n(Đổi lại bất cứ lúc nào trong Cài đặt > Âm thanh > Vẹt nhại tiếng)",
            );
            self.cfg.mic = Some(yes);
            self.save();
        }
        if !(parrot && self.cfg.mic == Some(true)) {
            self.ear = None;
            self.mimic = None;
            self.phrases.clear();
            return;
        }
        if self.ear.is_none() {
            self.ear = parrot::Ear::open();
            if self.ear.is_none() {
                self.mic_trouble();
            }
        }
    }

    /// The microphone cannot be opened or gives only silence: says so once and offers the
    /// Windows privacy page where apps are let use it.
    fn mic_trouble(&mut self) {
        if std::mem::replace(&mut self.mic_warned, true) {
            return;
        }
        #[cfg(windows)]
        let (text, page) = (
            "Vẹt không nghe được gì từ micro.\n\n\
             Có thể máy chưa có micro, micro đang tắt tiếng, hoặc Windows chưa cho ứng dụng dùng micro.\n\n\
             Mở trang cài đặt micro của Windows?\n(Bật \"Cho phép ứng dụng truy cập micro\" và \"Cho phép ứng dụng máy tính truy cập micro\")",
            "ms-settings:privacy-microphone",
        );
        #[cfg(not(windows))]
        let (text, page) = (
            "Vẹt không nghe được gì từ micro.\n\n\
             Có thể máy chưa có micro, micro đang tắt tiếng, hoặc macOS chưa cho MPets dùng micro.\n\n\
             Mở trang quyền Micro trong Cài đặt hệ thống?\n(Bật MPets trong danh sách)",
            "x-apple.systempreferences:com.apple.preference.security?Privacy_Microphone",
        );
        if win::ask(self.win.hwnd, text) {
            win::open_url(page);
        }
    }

    /// Listens, and has the parrot repeat what it heard in its own voice: right away now and
    /// then, and later on out of the blue.
    fn tick_ear(&mut self, dt: f32) {
        let Some(ear) = self.ear.as_mut() else { return };
        self.deaf_t -= dt;
        self.mimic_cd -= dt;
        if self.sound.busy() {
            self.deaf_t = self.deaf_t.max(0.3);
        }
        let heard = ear.poll(self.deaf_t > 0.0 || self.hidden);
        if ear.blocked() {
            self.ear = None;
            self.mic_trouble();
            return;
        }
        let awake = self.pet.activity != Activity::Sleep && self.pet.visible();
        if let Some(clip) = heard {
            if self.phrases.len() >= 6 {
                self.phrases.remove(0);
            }
            self.phrases.push(clip.clone());
            if awake && self.mimic.is_none() && self.mimic_cd <= 0.0 && self.rng.chance(0.8) {
                self.mimic = Some((self.rng.range(0.5, 1.2), clip));
            }
        }
        self.babble_t -= dt;
        if self.babble_t <= 0.0 {
            self.babble_t = self.rng.range(180.0, 480.0);
            if awake && self.mimic.is_none() && !self.phrases.is_empty() {
                let i = self.rng.range(0.0, self.phrases.len() as f32) as usize;
                self.mimic = Some((0.0, self.phrases[i.min(self.phrases.len() - 1)].clone()));
            }
        }
        if let Some((t, _)) = &mut self.mimic {
            *t -= dt;
            if *t <= 0.0 {
                let Some((_, clip)) = self.mimic.take() else { return };
                let secs = self.sound.mimic(clip, parrot::PITCH);
                if secs > 0.0 {
                    self.pet.talking(secs.max(0.6));
                    self.deaf_t = secs + 0.5;
                    self.mimic_cd = 2.0;
                }
            }
        }
    }

    /// Puts up, redraws or takes away the animal's home and play tower to match the pet: drawn
    /// for its species at its furniture size, so a baby's are small.
    fn sync_furniture(&mut self) {
        let animal = !self.cfg.human && !self.cfg.no_pet();
        let want = [(home::Piece::Home, animal && self.cfg.home_on), (home::Piece::Gym, animal && self.cfg.gym_on)];
        let sp = self.pet.species;
        let s = self.props.s;
        let area = self.world.monitor_at(self.pet.x as i32, self.pet.y as i32 - 1).map_or(self.world.virt, |m| m.work);
        self.furniture.retain(|f| want.iter().any(|w| w.0 == f.piece && w.1));
        let mut changed = false;
        for (piece, on) in want {
            if !on {
                continue;
            }
            let at = match piece {
                home::Piece::Home => &mut self.cfg.home_at,
                home::Piece::Gym => &mut self.cfg.gym_at,
            };
            let spot = at.unwrap_or_else(|| {
                let k = if piece == home::Piece::Home { 0.12 } else { 0.88 };
                home::settle(&self.world, (area.left + ((area.right - area.left) as f32 * k) as i32, area.bottom))
            });
            if at.is_none() {
                *at = Some(spot);
                changed = true;
            }
            let fresh = |f: &home::Furniture| f.piece == piece && f.drawn_for(sp, s);
            if !self.furniture.iter().any(fresh) {
                self.furniture.retain(|f| f.piece != piece);
                self.furniture.push(home::Furniture::new(piece, sp, s, spot));
            }
        }
        self.world.set_extra(self.furniture.iter().flat_map(|f| f.surfaces()).collect());
        if changed {
            self.save();
        }
        self.restack();
    }

    /// Tells the pet where its home and tower stand.
    fn furniture_to_pet(&mut self) {
        let still = |f: &&home::Furniture| !f.dragged();
        self.pet.home = self.furniture.iter().filter(still).find(|f| f.piece == home::Piece::Home).map(|f| (f.at.0 as f32, f.at.1 as f32));
        self.pet.gym = self.furniture.iter().filter(still).find(|f| f.piece == home::Piece::Gym).map(home::spots).unwrap_or_default();
    }

    /// Gives everything put down in mid-air a ledge the pets can stand on.
    fn pin_things(&mut self) {
        let mut pins = self.props.pins(&self.world, self.pet.half_w);
        if let Some(f) = &self.friend {
            pins.extend(f.props.pins(&self.world, f.pet.half_w));
        }
        pins.extend(self.furniture.iter().filter_map(|f| f.base(&self.world)));
        self.world.set_pins(pins);
    }

    /// Mouse on the home or tower: dragged about; a click sends the pet to bed or up the tower.
    fn furniture_event(&mut self, i: usize, kind: EvKind, c: (f32, f32)) {
        let (down, up) = (kind == EvKind::LDown, matches!(kind, EvKind::LUp | EvKind::CaptureLost));
        if !matches!(kind, EvKind::LDown | EvKind::Move | EvKind::LUp | EvKind::CaptureLost) {
            return;
        }
        let was = self.furniture[i].at;
        let clicked = self.furniture[i].event(down, up, c, &self.world);
        let f = &self.furniture[i];
        let (piece, at) = (f.piece, f.at);
        if up && at != was {
            match piece {
                home::Piece::Home => self.cfg.home_at = Some(at),
                home::Piece::Gym => self.cfg.gym_at = Some(at),
            }
            self.world.set_extra(self.furniture.iter().flat_map(|f| f.surfaces()).collect());
            self.save();
        }
        if clicked {
            self.furniture_to_pet();
            match piece {
                home::Piece::Home => self.act(cmd::SLEEP),
                home::Piece::Gym => {
                    self.pet.end_activity(&mut self.props, &mut self.mis);
                    self.pet.start_play(pet::PlayKind::Gym, &mut self.props, &mut self.mis);
                }
            }
        }
    }

    /// Creates, rebuilds or removes the second pet to match the settings.
    fn make_friend(&mut self) {
        let Some(kind) = self.cfg.friend.clone() else {
            self.friend = None;
            return;
        };
        let ch = match &kind {
            Companion::Animal(sp) => {
                // Same species as the main pet: a different fur colour, so the two are told apart.
                let sp = *sp;
                let n = voxel::coats(sp).len() as u8;
                let coat = if self.cfg.character.is_none() && self.cfg.species == sp && n > 1 { (self.cfg.wear.coat + 2) % n } else { 0 };
                let wear = Wear { coat, ..Wear::default() };
                if self.cfg.three_d { Character::animal_3d(sp, self.cfg.size, wear) } else { Character::animal_2d(sp, self.cfg.size, wear) }
            }
            Companion::Person { female, photo, three_d } => friend_character(&self.cfg, *female, photo.as_ref(), *three_d),
        };
        self.install_friend(kind, ch);
    }

    /// Shows `ch` as the second pet (reusing the current one when it is the same kind).
    fn install_friend(&mut self, kind: Companion, ch: Character) {
        let (w, h) = ch.window_size();
        let mut f = match self.friend.take() {
            Some(f) if f.kind == kind => f,
            _ => {
                let mut pet = Pet::new(self.pet.x - 160.0, self.pet.y - 200.0);
                pet.companion = true;
                pet.sadness = 0;
                Friend { pet, ch: Character::animal_2d(Species::Cat, 0, Wear::default()), win: PetWindow::create(WinKind::Pet), props: Props::new(), kind: kind.clone(), last: None, pos: (0, 0), shown: false }
            }
        };
        match &kind {
            Companion::Animal(sp) => {
                f.pet.species = *sp;
                f.pet.human = false;
            }
            Companion::Person { female, .. } => {
                f.pet.human = true;
                f.pet.female = *female;
            }
        }
        f.win.resize(w as i32, h as i32);
        let (bw, bh) = ch.body_px();
        f.pet.set_body(bw, bh);
        f.pet.set_eyes(ch.eyes);
        let climb = ch.frame(Key::Climb0);
        let sc = ch.scale as f32;
        f.pet.set_climb_size(climb.w as f32 * sc, climb.h as f32 * sc);
        f.props.s = self.props.s;
        f.ch = ch;
        f.last = None;
        self.prop_views.retain(|slot, _| *slot < FRIEND_SLOT);
        self.friend = Some(f);
    }

    /// Lets the two pets meet, play tag or (animals only) fight now and then.
    fn socialize(&mut self, dt: f32) {
        let Some(f) = &mut self.friend else { return };
        let (a, b) = (&mut self.pet, &mut f.pet);
        // Each pet sees the other one's toy, so whoever is not playing can join in.
        let toy_of = |p: &Props| p.ball.as_ref().map(|t| (t.x, t.y, t.grounded() && !t.held)).or(p.toy.as_ref().map(|t| (t.x, t.y, false)));
        let dot = self.props.laser.as_ref().and_then(|l| l.dot).map(|(x, y)| (x, y, false));
        let (toy_a, toy_b) = (dot.or(toy_of(&self.props)), toy_of(&f.props));
        // A pet busy with a pet of the room keeps that one as its buddy (see `greet_tick` and
        // `meet_tick`).
        // The same goes for an animal of a yard (see `visit_tick`).
        if !matches!(a.social(), Some(Social::Wave | Social::Visit(_))) && self.net.sync.meet.is_none() {
            a.buddy = Some(pet::Buddy::of(b, toy_b));
        }
        b.buddy = Some(pet::Buddy::of(a, toy_a));
        // A pet that joined in bats the other one's toy about.
        let rng = &mut self.rng;
        let mut kick = |dir: Option<f32>, props: &mut Props| {
            if let (Some(d), Some(t)) = (dir, props.ball.as_mut().filter(|t| !t.held)) {
                t.vx = d * rng.range(250.0, 500.0);
                t.vy = -rng.range(150.0, 400.0);
                t.ground = None;
            }
        };
        kick(b.want_kick.take(), &mut self.props);
        kick(a.want_kick.take(), &mut f.props);
        let free = |p: &Pet| p.activity == Activity::None && p.ground().is_some() && p.calm();
        if !self.fighting {
            if matches!(a.activity, Activity::Ball | Activity::Toy) && toy_a.is_some() && free(b) {
                b.start_social(Social::Play, &mut f.props, &mut self.mis);
            } else if matches!(b.activity, Activity::Ball | Activity::Toy) && toy_b.is_some() && free(a) && !a.human && !b.human {
                a.start_social(Social::Play, &mut self.props, &mut self.mis);
            }
        }
        if self.fighting {
            if a.social() != Some(Social::Fight) && b.social() != Some(Social::Fight) {
                self.fighting = false;
                // One gives up and runs off; the other is pleased with itself.
                let (win, lose) = if self.rng.chance(0.5) { (a, b) } else { (b, a) };
                win.set_happy(1.5);
                lose.start_social(Social::Flee, &mut self.props, &mut self.mis);
            }
            return;
        }
        // Side by side: two animals growl and fight, a man kisses a woman.
        if a.mode == Mode::Drag || b.mode == Mode::Drag {
            self.close_cd = 0.0;
        }
        self.close_cd -= dt;
        let pull = a.drawn_to(&pet::Buddy::of(b, None)).filter(|_| a.at_ease() && b.at_ease());
        self.close_t = if pull.is_some() { self.close_t + dt } else { 0.0 };
        if let Some(s) = pull.filter(|_| self.close_t > CLOSE_TIME && self.close_cd <= 0.0) {
            self.close_cd = self.rng.range(60.0, 120.0);
            self.social_cd = self.social_cd.max(25.0);
            self.fighting = s == Social::Fight;
            a.start_social(s, &mut self.props, &mut self.mis);
            b.start_social(s, &mut f.props, &mut self.mis);
            return;
        }
        self.social_cd -= dt;
        if self.social_cd > 0.0 {
            return;
        }
        let free = |p: &Pet| p.activity == Activity::None && p.ground().is_some() && p.calm();
        let near = (a.y - b.y).abs() < 8.0 && (a.x - b.x).abs() < 700.0;
        if !(free(a) && free(b) && near) {
            self.social_cd = 3.0;
            return;
        }
        self.social_cd = self.rng.range(25.0, 60.0);
        let (props, mis) = (&mut self.props, &mut self.mis);
        if a.human && b.human {
            let couple = a.female != b.female;
            let girls = a.female && b.female;
            let r = self.rng.f32();
            if r < 0.3 {
                // Off somewhere together: shopping for friends, a stroll for a couple.
                let o = if couple {
                    Outing::Date
                } else if girls || self.rng.chance(0.4) {
                    Outing::Shopping
                } else {
                    Outing::Walk
                };
                a.start_social(Social::Lead(o), props, mis);
                b.start_social(Social::Tag(o), &mut f.props, mis);
            } else if r < 0.48 && girls {
                // Make-up together at the dressing table.
                a.start_beauty(props, mis);
                b.start_social(Social::Primp, &mut f.props, mis);
            } else if r < 0.48 && couple {
                a.start_social(Social::Hug, props, mis);
                b.start_social(Social::Hug, &mut f.props, mis);
            } else if r < 0.66 {
                a.start_social(Social::Argue, props, mis);
                b.start_social(Social::Argue, &mut f.props, mis);
            } else {
                a.start_social(Social::Greet, props, mis);
                b.start_social(Social::Greet, &mut f.props, mis);
                a.say_topic(Topic::Greet);
            }
            return;
        }
        if a.human != b.human && self.rng.chance(0.35) {
            // The person takes the animal out on its lead.
            if a.human {
                a.start_social(Social::Lead(Outing::Dog), props, mis);
                b.start_social(Social::Tag(Outing::Dog), &mut f.props, mis);
            } else {
                b.start_social(Social::Lead(Outing::Dog), &mut f.props, mis);
                a.start_social(Social::Tag(Outing::Dog), props, mis);
            }
            return;
        }
        let animals = !a.human && !b.human;
        let grumpy = a.needs.angry() || b.needs.angry();
        let r = self.rng.f32();
        let fight = animals && r < if grumpy { 0.5 } else { 0.22 };
        if fight {
            self.fighting = true;
            a.start_social(Social::Fight, props, mis);
            b.start_social(Social::Fight, &mut f.props, mis);
        } else if r < 0.36 && props.laser.as_ref().is_some_and(|l| l.holder == props::Holder::Nobody && l.resting) {
            // One takes the laser pointer (a person always does); the other chases the dot.
            let holder = if a.human {
                0
            } else if b.human || self.rng.chance(0.5) {
                1
            } else {
                0
            };
            let (hold, chase) = if holder == 0 { (&mut *a, &mut *b) } else { (&mut *b, &mut *a) };
            let start = (chase.x + 120.0, chase.y);
            if let Some(l) = &mut props.laser {
                // The pet picks up the pen the user left out.
                l.pen = hold.mouth();
                l.dot = Some(start);
                l.holder = props::Holder::Pet(holder);
            }
            self.laser_game = Some((15.0, start, 0.0));
            if holder == 0 {
                a.start_social(Social::Laser, props, mis);
                b.start_social(Social::Play, &mut f.props, mis);
            } else {
                b.start_social(Social::Laser, &mut f.props, mis);
                a.chase_laser(props, mis);
            }
        } else if r < 0.45 && animals && props.ball.as_ref().is_some_and(|t| !t.held) {
            // A toy is lying about: one starts playing with it, the other joins in next tick.
            a.play_with_ball(props, mis);
        } else if r < 0.7 {
            a.start_social(Social::Greet, props, mis);
            b.start_social(Social::Greet, &mut f.props, mis);
            if a.human {
                a.say_topic(Topic::Greet);
            }
        } else if self.rng.chance(0.5) {
            a.start_social(Social::Chase, props, mis);
            b.start_social(Social::Flee, &mut f.props, mis);
        } else {
            b.start_social(Social::Chase, &mut f.props, mis);
            a.start_social(Social::Flee, props, mis);
        }
    }

    /// Moves, animates and draws the second pet and its toys.
    fn tick_friend(&mut self, dt: f32, inp: &Input) {
        let Some(f) = &mut self.friend else { return };
        let mut fi = *inp;
        fi.hover = f.win.under_cursor() && self.grab_real.is_none();
        fi.back = false;
        f.pet.update(dt, &fi, &self.world, &mut f.props, &mut self.mis, &mut self.rng);
        f.props.update(dt, &self.world, inp.cursor);
        let who = match &f.kind {
            Companion::Animal(sp) => sound::Who::Animal(*sp),
            Companion::Person { female, .. } => sound::Who::Person { female: *female },
        };
        f.pet.cue_sounds(&f.props);
        // A visiting pet speaks with its owner's recordings when they came along.
        let rec = self.net.visitor.as_ref().and_then(|v| self.net.voices.get(&v.from));
        for s in std::mem::take(&mut f.pet.sounds) {
            self.sound.play_other(who, s, rec.and_then(|m| m.get(&s)).cloned());
        }
        f.pet.says.clear();
    }

    fn reload_character(&mut self) {
        self.ch = load_character(&self.cfg);
        self.pet.brain.stage = self.cfg.stage();
        if self.pet.human != self.cfg.human {
            self.stop_game();
            self.pet.end_activity(&mut self.props, &mut self.mis);
        }
        self.pet.human = self.cfg.human;
        self.pet.female = self.cfg.female;
        self.talker.persona = persona(&self.cfg);
        self.sound.who = who_of(&self.cfg);
        self.tray.set_icon(win::make_icon(&self.ch.icon_pixels()));
        self.tray.set_tip(&self.tray_tip());
        self.apply_character();
        self.settle_kind();
        self.sync_look_all();
    }

    /// Reads the mods again (after one was turned on or off, or its files changed) and shows
    /// what they change.
    fn reload_mods(&mut self) {
        let mods = mods::reload(&self.cfg.mods_off);
        if mods.errors.is_empty() {
            let on = mods.list.iter().filter(|m| m.on).count();
            self.tray.notify("MPets", &format!("Đã nạp {on} mod."));
        } else {
            self.tray.notify("MPets", &format!("Có {} lỗi khi nạp mod, xem trong menu Mod.", mods.errors.len()));
        }
        self.save();
        self.reload_character();
        self.sync_decor();
    }

    /// Puts the furniture of `cfg.decor` on the desktop, as windows: new pieces stand on the
    /// ground beside the pet, pieces whose mod is off or gone are taken away.
    fn sync_decor(&mut self) {
        let mods = mods::current();
        self.decor.retain(|d| mods.item(&d.key).is_some() && self.cfg.decor.iter().any(|c| c.0 == d.key));
        let mut moved = false;
        for i in 0..self.cfg.decor.len() {
            let (key, x, y) = self.cfg.decor[i].clone();
            if self.decor.iter().any(|d| d.key == key) {
                continue;
            }
            let Some(item) = mods.item(&key) else { continue };
            // Small pixel art is drawn at the pet's own pixel size.
            let (pw, ph, px) = &item.pic;
            let k = if (*pw).max(*ph) <= 64 { self.ch.scale } else { 1 };
            let (w, h) = (pw * k, ph * k);
            let mut win = PetWindow::create(WinKind::Pet);
            win.resize(w as i32, h as i32);
            let buf = win.buffer();
            for yy in 0..h {
                for xx in 0..w {
                    buf[yy * w + xx] = px[(yy / k) * pw + xx / k];
                }
            }
            let pos = if x == i32::MIN {
                moved = true;
                let area = self.world.monitor_at(self.pet.x as i32, self.pet.y as i32 - 1).map_or(self.world.virt, |m| m.work);
                let side = if self.pet.x < (area.left + area.right) as f32 / 2.0 { 1.0 } else { -1.0 };
                let cx = self.pet.x + side * (self.ch.body_px().0 + w as f32 * 0.6 + 20.0 * i as f32);
                ((cx - w as f32 / 2.0) as i32, area.bottom - h as i32)
            } else {
                (x, y)
            };
            self.cfg.decor[i] = (key.clone(), pos.0, pos.1);
            win.present(pos.0, pos.1);
            self.decor.push(Decor { key, win, pos, grab: None });
        }
        if moved {
            self.save();
        }
        self.restack();
    }

    /// Dragging a piece of furniture around.
    fn decor_event(&mut self, i: usize, kind: EvKind, c: (f32, f32)) {
        let d = &mut self.decor[i];
        match kind {
            EvKind::LDown => d.grab = Some((c.0 as i32 - d.pos.0, c.1 as i32 - d.pos.1)),
            EvKind::Move => {
                if let Some((gx, gy)) = d.grab {
                    d.pos = (c.0 as i32 - gx, c.1 as i32 - gy);
                    d.win.move_to(d.pos.0, d.pos.1);
                }
            }
            EvKind::LUp | EvKind::CaptureLost if d.grab.is_some() => {
                d.grab = None;
                let (key, pos) = (d.key.clone(), d.pos);
                if let Some(e) = self.cfg.decor.iter_mut().find(|e| e.0 == key) {
                    (e.1, e.2) = pos;
                }
                self.save();
            }
            _ => {}
        }
    }

    /// Opens one of the tabbed windows (profile, shop, sound, support), then each tab clicked in
    /// it, in turn.
    fn open_tab(&mut self, tab: tabs::Tab) {
        let mut next = Some((tab, None));
        while let Some((t, at)) = next {
            let switch = match t {
                tabs::Tab::Profile => self.edit_profile(at),
                tabs::Tab::Shop => self.open_shop(at),
                tabs::Tab::Sound => {
                    let (mut on, mut vol) = (self.cfg.sound, self.cfg.volume);
                    let sw = voice::run(&self.ch, &mut self.sound, &mut on, &mut vol, at);
                    (self.cfg.sound, self.cfg.volume) = (on, vol);
                    self.save();
                    sw
                }
                tabs::Tab::Ai => {
                    let (req, sw) = import::run(self.cfg.human, self.own_base(), true, at);
                    if let Some(req) = req {
                        self.begin_import(req, None);
                    }
                    sw
                }
                tabs::Tab::Donate => about::run(at),
            };
            next = switch.map(|(t, c)| (t, Some(c)));
        }
    }

    /// The clothes shop. Photo characters keep their own clothes.
    fn open_shop(&mut self, at: Option<(i32, i32)>) -> tabs::Switch {
        let person = is_builtin_person(&self.cfg);
        // Photo characters try on accessories drawn over their (front) photo.
        let photo = if person { None } else { self.cfg.character.as_ref().and_then(|p| photo_source(&self.cfg, p)) };
        if !person && self.cfg.character.is_some() && photo.is_none() {
            win::message(self.win.hwnd, "Không mở được ảnh của nhân vật.");
            return None;
        }
        let start = shop::State {
            coins: self.pet.needs.coins,
            owned: self.cfg.owned.clone(),
            look: self.cfg.look,
            wear: self.cfg.wear,
            human: person,
            species: self.cfg.species,
            three_d: self.cfg.three_d,
            photo,
            decor: mods::current().items.iter().map(|i| shop::Decor { key: i.key.clone(), name: i.name, price: i.price, pic: i.pic.clone() }).collect(),
            placed: self.cfg.decor.iter().map(|d| d.0.clone()).collect(),
        };
        let (end, switch) = shop::run(start.clone(), at);
        let changed = end.look != start.look || end.wear != start.wear;
        self.pet.needs.coins = end.coins;
        self.cfg.owned = end.owned;
        self.cfg.look = end.look;
        self.cfg.wear = end.wear;
        // Furniture put away leaves the desktop; new furniture stands next to the pet.
        self.cfg.decor.retain(|d| end.placed.contains(&d.0));
        for key in &end.placed {
            if !self.cfg.decor.iter().any(|d| d.0 == *key) {
                self.cfg.decor.push((key.clone(), i32::MIN, i32::MIN));
            }
        }
        self.sync_decor();
        self.save();
        if changed {
            self.reload_character();
            if self.cfg.human {
                self.sound.play(Sfx::Zip);
            }
            let line = self.talker.line(Topic::Dressed, &mut self.rng);
            self.pet_says(line);
        }
        switch
    }

    /// Profile dialog from the settings menu.
    fn edit_profile(&mut self, at: Option<(i32, i32)>) -> tabs::Switch {
        let photo = (self.cfg.character.is_some() && !is_builtin_person(&self.cfg))
            .then(|| self.ch.mini(Key::Stand, (170.0 * win::system_scale()) as usize));
        let (edit, switch) = setup::run(&profile_of(&self.cfg), photo, false, at);
        if let Some(p) = edit {
            let before = profile_of(&self.cfg);
            if before.kind != p.kind || before.species != p.species {
                self.cfg.mod_char = None;
            }
            apply_profile(&mut self.cfg, &p);
            self.save();
            if switch.is_none() || before != p {
                self.reload_character();
                let line = self.talker.line(Topic::Dressed, &mut self.rng);
                self.pet_says(line);
            }
        }
        switch
    }

    /// Shows a line in the pet's speech bubble and makes it talk.
    /// A line of the pet: shown in its bubble, or, while another member steers it, sent to
    /// their screen instead.
    fn pet_says(&mut self, text: String) {
        let now = self.now();
        if let Some(to) = self.net.steered.filter(|s| now - s.1 < STEER_SAY).map(|s| s.0) {
            if let Some(lan) = self.net.lan.as_ref().filter(|l| l.me != 0) {
                lan.say(to, &text);
                return;
            }
        }
        self.show_says(text);
    }

    /// Shows `text` in the pet's speech bubble.
    fn show_says(&mut self, text: String) {
        let secs = (3.0 + text.chars().count() as f32 * 0.07).clamp(4.0, 14.0);
        self.speech.say(&text);
        if self.pet.human && self.rng.chance(0.5) {
            self.sound.play(Sfx::Talk);
        }
        self.pet.talking(secs.min(5.0));
        self.said_t = 0.0;
        self.restack();
    }

    /// What the pet says about itself in a chat.
    fn status(&self) -> Status {
        let n = &self.pet.needs;
        let (hour, minute, day, month, weekday) = win::local_time();
        let doing = match self.pet.state() {
            State::Working => "đang làm việc",
            State::Eating => "đang ăn",
            State::Bathing => "đang tắm",
            State::Sleeping => "đang ngủ",
            State::Exercising => "đang tập thể dục",
            State::Gaming => "đang chơi game",
            State::Beauty => "đang làm đẹp",
            State::Playing => "đang chơi",
            State::Walking | State::Running => "đang đi dạo",
            _ => "",
        };
        Status {
            hungry: n.hungry(),
            dirty: n.dirt_level() >= 2,
            tired: self.pet.brain.tired(),
            sad: self.pet.brain.emo.sadness > 0.5 || n.mood < 30.0,
            happy: n.mood > 70.0,
            doing,
            hour,
            minute,
            day,
            month,
            weekday,
        }
    }

    /// The user sent a chat message.
    fn chat(&mut self, text: String) {
        self.speech.user_said(&text);
        self.pet.chatted();
        let st = self.status();
        let r = self.talker.reply(&text, &st, &mut self.rng);
        self.pet_says(r.text);
        if r.praised {
            self.pet.praised(&mut self.props, &mut self.mis, &mut self.rng);
        }
        if r.insulted {
            self.pet.insulted();
        }
        if let Some(q) = r.search {
            self.pet.thinking();
            win::search_web(&q);
        }
        if let Some(a) = r.act {
            self.chat_act(a);
        }
    }

    /// Does what the user asked for in the chat.
    fn chat_act(&mut self, a: Act) {
        let (props, mis) = (&mut self.props, &mut self.mis);
        match a {
            Act::Sleep if self.pet.activity != Activity::Sleep => {
                self.lit = false;
                self.pet.start_activity(Activity::Sleep, props, mis);
            }
            Act::Wake if self.pet.activity == Activity::Sleep || self.pet.mode == Mode::Sleep => self.set_light(true),
            Act::Bath => self.pet.bathe(props, mis),
            Act::Eat => {
                if !self.pet.feed(props, mis, win::cursor(), &self.world) {
                    let l = self.talker.line(Topic::Hungry, &mut self.rng);
                    self.pet_says(l);
                }
            }
            Act::Work if self.pet.human => self.pet.start_activity(Activity::Work, props, mis),
            Act::Exercise(ex) if self.pet.human => {
                let ex = ex.unwrap_or(Exercise::ALL[(self.rng.next_u64() % Exercise::ALL.len() as u64) as usize]);
                self.pet.noticed();
                self.pet.start_exercise(ex, props, mis);
            }
            Act::Gaming if self.pet.human => self.pet.start_activity(Activity::Gaming, props, mis),
            Act::Beauty => {
                self.pet.noticed();
                self.pet.start_beauty(props, mis);
            }
            Act::Ball => self.pet.throw_ball(win::cursor(), props, mis, &mut self.rng),
            Act::Sit => self.pet.command_pose(Mode::Sit, props, mis),
            Act::Lie => self.pet.command_pose(Mode::Lie, props, mis),
            Act::Dress => self.change_outfit(),
            Act::Dance => self.pet.start_dance(props, mis, &mut self.rng),
            _ => {}
        }
    }

    /// New clothes for the built-in person.
    fn change_outfit(&mut self) {
        if !is_builtin_person(&self.cfg) {
            return;
        }
        self.cfg.look = self.cfg.look.shuffled(&mut self.rng);
        self.save();
        self.reload_character();
        self.pet.sparkle();
    }

    /// The pet starts a conversation now and then: greetings, care reminders, questions, stories.
    fn chatter(&mut self, dt: f32) {
        self.said_t += dt;
        let sys_idle = win::input_idle_secs();
        if sys_idle < 60.0 {
            self.usage_t += dt;
            self.water_t += dt;
        } else if sys_idle > 300.0 {
            self.usage_t = 0.0;
        }
        if self.cfg.talk == 0 || self.speech.active() || !self.pet.visible() {
            return;
        }
        let asleep = matches!(self.pet.state(), State::Sleeping | State::WakingUp);
        if asleep || self.pet.ground().is_none() {
            return;
        }
        self.chat_t -= dt;
        if self.chat_t > 0.0 {
            return;
        }
        let base = [f32::MAX, 900.0, 420.0, 200.0][self.cfg.talk.min(3) as usize];
        self.chat_t = base * self.rng.range(0.7, 1.4);
        // The user is away: no point talking.
        if sys_idle > 120.0 && self.greeted {
            return;
        }
        let (hour, ..) = win::local_time();
        let n = &self.pet.needs;
        let topic = if !self.greeted {
            self.greeted = true;
            None
        } else if !(5..23).contains(&hour) {
            Some(Topic::LateNight)
        } else if self.usage_t > 50.0 * 60.0 {
            self.usage_t = 0.0;
            Some(Topic::RestEyes)
        } else if self.water_t > 80.0 * 60.0 {
            self.water_t = 0.0;
            Some(Topic::Water)
        } else if n.hungry() {
            Some(Topic::Hungry)
        } else if n.dirt_level() >= 2 {
            Some(Topic::Dirty)
        } else if self.pet.brain.tired() {
            Some(Topic::Sleepy)
        } else if self.pet.state() == State::Working {
            Some(Topic::WorkChat)
        } else {
            let r = self.rng.f32();
            Some(if r < 0.3 {
                Topic::CheckIn
            } else if r < 0.5 {
                Topic::Story
            } else if r < 0.65 {
                Topic::Joke
            } else if r < 0.85 {
                Topic::InvitePlay
            } else {
                Topic::Happy
            })
        };
        let line = match topic {
            None => self.talker.hello(hour, &mut self.rng),
            Some(t) => self.talker.line(t, &mut self.rng),
        };
        self.pet_says(line);
    }

    fn save(&mut self) {
        let n = &self.pet.needs;
        self.cfg.hunger = n.hunger;
        self.cfg.dirt = n.dirt;
        self.cfg.mood = n.mood;
        self.cfg.coins = n.coins;
        self.cfg.energy = self.pet.brain.energy;
        self.cfg.affection = self.pet.brain.affection;
        self.cfg.temper = Some(self.pet.brain.temper);
        self.cfg.save();
        self.tank.save();
        self.farms.iter().for_each(|f| f.save());
        self.graves.save();
    }

    fn run(&mut self) {
        let waiter = Waiter::new();
        let mut last = Instant::now();
        let mut next = last;
        loop {
            if !win::pump() {
                break;
            }
            for ev in win::take_events() {
                self.handle(ev);
            }
            if self.quit {
                break;
            }
            let now = Instant::now();
            if now >= next {
                let dt = (now - last).as_secs_f32().min(0.1);
                last = now;
                self.tick(dt);
                next = now + Duration::from_secs_f32(self.interval());
            }
            self.render();
            waiter.wait(next.saturating_duration_since(Instant::now()));
        }
        self.end_calm();
        self.mis.clear();
        self.grab_views.clear();
        self.night.clear();
        self.sound.stop();
        self.save();
        self.tray.remove();
    }

    fn interval(&self) -> f32 {
        if self.hidden {
            return 1.0;
        }
        let own = if self.cfg.no_pet() { 0.5 } else { self.pet.interval() };
        let mut iv = own.min(self.props.interval()).min(self.mis.interval());
        let idle = win::input_idle_secs();
        iv = iv.min(self.tank.interval(idle)).min(self.farms[0].interval(idle)).min(self.farms[1].interval(idle)).min(self.graves.interval()).min(self.disco.interval());
        // The second pet runs on the same loop: it must not be held to the main pet's pace.
        if let Some(f) = &self.friend {
            iv = iv.min(f.pet.interval()).min(f.props.interval());
        }
        if let Some(b) = &self.bubble {
            iv = iv.min(b.interval());
        }
        if let Some(g) = &self.game {
            iv = iv.min(g.interval());
        }
        if let Some(c) = &self.calm {
            iv = iv.min(c.interval());
        }
        if self.night.busy() {
            iv = iv.min(0.1);
        }
        iv = iv.min(self.speech.interval());
        if self.ear.is_some() {
            iv = iv.min(0.2);
        }
        if self.net.cinema.as_ref().is_some_and(|c| c.animating()) {
            iv = iv.min(1.0 / 20.0);
        }
        if self.net.puzzle.as_ref().is_some_and(|p| !p.hidden) || self.net.canvas.is_some() {
            iv = iv.min(1.0 / 40.0);
        }
        if self.pads_busy() || self.giant.is_some() || !self.splats.is_empty() || self.glitch.is_some() || self.mirrors_busy() {
            iv = iv.min(1.0 / 60.0);
        }
        if !self.cracks.is_empty() {
            iv = iv.min(0.25);
        }
        if self.reach.is_some() {
            // Smooth while the paw catches up, then just often enough to notice the pointer move.
            iv = iv.min(if self.reach_moving { 1.0 / 60.0 } else { 1.0 / 30.0 });
        }
        iv
    }

    fn handle(&mut self, ev: Ev) {
        let c = win::cursor();
        if self.place_event(&ev, c) || self.disco_event(&ev) {
            return;
        }
        let now = self.now();
        let on_pet = ev.hwnd == self.win.hwnd as usize;
        let on_bubble = self.bubble.as_ref().is_some_and(|b| b.hwnd() == ev.hwnd);
        let slot = self.prop_views.iter().find(|(_, o)| o.win.hwnd as usize == ev.hwnd).map(|(slot, _)| *slot);
        if slot.is_some_and(|s| s >= FRIEND_SLOT) {
            return;
        }
        // The second pet can be picked up, thrown, petted and spun like the main one.
        if let Some(f) = self.friend.as_mut().filter(|f| f.win.hwnd as usize == ev.hwnd) {
            match ev.kind {
                EvKind::LDown => f.pet.press(c),
                EvKind::Move => {
                    let area = self.world.monitor_at(c.0 as i32, c.1 as i32).map_or(self.world.virt, |m| m.work);
                    f.pet.drag_move(c, now, area);
                }
                EvKind::LUp | EvKind::CaptureLost => {
                    f.pet.release(c, now, &self.world, &mut f.props, &mut self.mis, &mut self.rng);
                }
                EvKind::Wheel(d) if f.ch.turns() => f.pet.spin_by(d as f32 / 120.0 * 0.4),
                _ => {}
            }
            return;
        }
        match slot {
            Some(s) if s >= POOP_SLOT => {
                self.poop_event(ev.kind, (s - POOP_SLOT) as usize, c);
                return;
            }
            Some(SLOT_LAMP) => {
                if ev.kind == EvKind::LUp && self.pet.lamp_clicked(&mut self.props) {
                    self.set_light(true);
                }
                return;
            }
            Some(1) => {
                self.ball_event(ev.kind, c, now);
                return;
            }
            Some(2) => {
                // Clicking the dangling yarn lets go of it: it drops and the pet plays with it.
                if ev.kind == EvKind::LUp {
                    self.props.drop_toy();
                    if self.props.ball.is_some() {
                        self.pet.ball_thrown(&mut self.props, &mut self.mis);
                    }
                }
                return;
            }
            Some(s @ (0 | props::SLOT_PEN | props::SLOT_BROOM | scene::SLOT_BACK | scene::SLOT_FRONT)) => {
                self.item_event(s, ev.kind, c);
                return;
            }
            Some(SLOT_GIFT) => {
                if ev.kind == EvKind::LUp {
                    self.props.gift = None;
                    self.pet.gift_taken(&mut self.rng);
                }
                return;
            }
            _ => {}
        }
        if let Some(g) = self.giant.as_mut().filter(|g| g.hwnd() == ev.hwnd) {
            g.event(ev.kind);
            return;
        }
        if let Some(i) = self.furniture.iter().position(|f| f.hwnd() == ev.hwnd) {
            self.furniture_event(i, ev.kind, c);
            return;
        }
        if let Some(i) = self.decor.iter().position(|d| d.win.hwnd as usize == ev.hwnd) {
            self.decor_event(i, ev.kind, c);
            return;
        }
        if self.mirror_event(&ev, c, now) {
            return;
        }
        if let Some(sp) = self.splats.iter_mut().find(|sp| sp.hwnd() == ev.hwnd) {
            sp.event(ev.kind);
            return;
        }
        if self.net.remote_pad.as_ref().is_some_and(|p| p.1.hwnd() == ev.hwnd) {
            self.remote_pad_event(ev.kind, c);
            return;
        }
        if self.net.pad.as_ref().is_some_and(|p| p.hwnd() == ev.hwnd) {
            self.pad_event(ev.kind, c);
            return;
        }
        if let Some(cl) = self.calm.as_mut().filter(|cl| cl.owns(ev.hwnd)) {
            if let calm::CalmUi::End = cl.event(ev.hwnd, ev.kind, c) {
                self.end_calm();
            }
            return;
        }
        if self.cinema_event(ev.hwnd, ev.kind, c) {
            return;
        }
        if self.speech.is_pet_bubble(ev.hwnd) {
            // Only people talk; animals just meow.
            if ev.kind == EvKind::LUp && (self.pet.human || self.net.lan.is_some()) {
                self.speech.open_input();
            }
            return;
        }
        if self.speech.input_hwnd() == Some(ev.hwnd) {
            match self.speech.input_event(ev.kind) {
                Some(InputAction::Send(text)) => {
                    if self.play_link(&text) {
                        self.movie_ask = false;
                    } else if self.movie_ask {
                        self.pet_says("Link chưa đúng rồi, dán link video YouTube hoặc TikTok nhé.".into());
                    } else if !self.lan_send(&text) {
                        self.chat(text);
                    }
                }
                Some(InputAction::Close) => {
                    self.movie_ask = false;
                    self.net.chat_to = None;
                    self.net.nick_for = None;
                }
                None => {}
            }
            return;
        }
        let grab = self.grab_views.iter().find(|(_, v)| v.top.win.hwnd as usize == ev.hwnd).map(|(id, _)| *id);
        if let Some(id) = grab {
            match ev.kind {
                EvKind::LDown => self.mis.drag_start(id, c),
                EvKind::Move => self.mis.drag_to(id, c),
                EvKind::LUp | EvKind::CaptureLost => self.mis.drag_end(id),
                _ => {}
            }
            return;
        }
        if let Some(g) = &mut self.game {
            if g.key_hwnd() == Some(ev.hwnd) {
                match ev.kind {
                    EvKind::KeyDown(vk) => g.key(vk, true, &mut self.rng),
                    EvKind::KeyUp(vk) => g.key(vk, false, &mut self.rng),
                    EvKind::LUp => g.click(c, &mut self.rng),
                    EvKind::Escape => self.stop_game(),
                    _ => {}
                }
                return;
            }
        }
        match ev.kind {
            EvKind::LDown if on_pet => {
                if let Some(b) = &mut self.bubble {
                    b.close();
                }
                self.pet.press(c);
            }
            EvKind::Wheel(d) if on_pet && self.ch.turns() => {
                self.pet.spin_by(d as f32 / 120.0 * 0.4);
            }
            EvKind::Move if on_pet => {
                let area = self.world.monitor_at(c.0 as i32, c.1 as i32).map_or(self.world.virt, |m| m.work);
                self.pet.drag_move(c, now, area);
            }
            EvKind::LUp | EvKind::CaptureLost if on_pet => {
                let carried = self.pet.mode == Mode::Drag;
                self.pet.release(c, now, &self.world, &mut self.props, &mut self.mis, &mut self.rng);
                if carried && !self.pet.flung() && self.drop_on_animal() {
                    return;
                }
                if self.pet.mode == Mode::Air {
                    self.world.refresh();
                }
            }
            EvKind::RUp if on_pet => self.open_bubble(),
            EvKind::LUp if on_bubble => {
                let typed = self.bubble.as_ref().map(|b| b.text.clone()).unwrap_or_default();
                let chosen = self.bubble.as_mut().and_then(|b| b.click(c));
                match chosen {
                    Some(net::LAN_QUICK) => self.quick_join(&typed),
                    Some(cmd::NAME_OK) => self.keep_name(&typed),
                    Some(cmd::NAME_DICE) => self.roll_name(),
                    Some(id) => self.act(id),
                    None => {}
                }
            }
            EvKind::Char(_) if on_bubble => {
                let typed = self.bubble.as_ref().map(|b| b.text.clone()).unwrap_or_default();
                match self.bubble.as_mut().and_then(|b| b.key(ev.kind)) {
                    Some(net::LAN_QUICK) => {
                        if let Some(b) = &mut self.bubble {
                            b.close();
                        }
                        self.quick_join(&typed);
                    }
                    Some(cmd::NAME_OK) => {
                        if let Some(b) = &mut self.bubble {
                            b.close();
                        }
                        self.keep_name(&typed);
                    }
                    _ => {}
                }
            }
            EvKind::RUp | EvKind::Deactivate | EvKind::Escape if on_bubble => {
                if let Some(b) = &mut self.bubble {
                    b.close();
                }
            }
            EvKind::TrayMenu => self.tray_menu(),
            EvKind::TrayClick => self.summon_to_cursor(),
            EvKind::TaskbarCreated => self.tray.add(),
            EvKind::Wake => {
                self.lan_tick(0.0);
                self.check_import();
                self.check_update();
                self.check_editor();
            }
            _ => {}
        }
    }

    fn start_game(&mut self, kind: GameKind) {
        self.end_calm();
        self.stop_game();
        self.world.refresh();
        let (px, py) = (self.pet.x as i32, self.pet.y as i32 - 1);
        let Some(m) = self.world.monitor_at(px, py) else { return };
        let area = m.work;
        let mut ground_y = self.pet.ground().map(|g| g.y as f32).unwrap_or(area.bottom as f32);
        if kind == GameKind::Badminton || self.pet.ground().is_none() {
            // Matches are played on the floor of this monitor; the pet takes the right half.
            let floor = self.world.surfaces.iter().find(|s| s.hwnd == 0 && s.y == area.bottom).copied();
            if let Some(f) = floor {
                let x = if kind == GameKind::Badminton {
                    area.left as f32 + (area.right - area.left) as f32 * 0.7
                } else {
                    self.pet.x.clamp(area.left as f32 + 200.0, area.right as f32 - 200.0)
                };
                self.pet.put_on(f, x);
                ground_y = f.y as f32;
            }
        }
        self.pet.start_activity(Activity::Game, &mut self.props, &mut self.mis);
        let k = self.win.dpi_scale();
        let can_duel = self.can_duel();
        self.game = Some(if kind == GameKind::Runner {
            // The pet as the game draws it, about two tiles tall.
            let size = (24.0 * k * 1.8) as usize;
            let frames = [Key::Stand, Key::Walk0, Key::Walk1, Key::Walk2, Key::Walk3, Key::Air].iter().map(|&key| self.ch.mini(key, size)).collect();
            Session::runner(area, k, games::runner::Look { frames })
        } else {
            Session::start(kind, area, &self.pet.info(), ground_y, k, can_duel)
        });
        let line = self.talker.line(Topic::GameStart, &mut self.rng);
        self.pet_says(line);
    }

    /// Joins the arcade match `seed` member `from` invited us to.
    fn join_duel(&mut self, from: u8, kind: GameKind, level: u32, seed: u64) {
        self.end_calm();
        self.stop_game();
        self.world.refresh();
        let (px, py) = (self.pet.x as i32, self.pet.y as i32 - 1);
        let Some(m) = self.world.monitor_at(px, py) else { return };
        let area = m.work;
        let mut ground_y = self.pet.ground().map(|g| g.y as f32).unwrap_or(area.bottom as f32);
        if kind == GameKind::Badminton {
            // The court is the floor of this monitor; the pet watches from the back of our half.
            if let Some(f) = self.world.surfaces.iter().find(|s| s.hwnd == 0 && s.y == area.bottom).copied() {
                self.pet.put_on(f, area.left as f32 + (area.right - area.left) as f32 * 0.1);
                ground_y = f.y as f32;
            }
        }
        self.pet.start_activity(Activity::Game, &mut self.props, &mut self.mis);
        let who = self.lan_name(from);
        let k = self.win.dpi_scale();
        self.game = Some(Session::join(kind, area, &self.pet.info(), ground_y, k, level, seed, from, &who));
        if let Some(l) = &self.net.lan {
            l.game(from, &format!("duel_ok|{seed}"));
        }
    }

    fn stop_game(&mut self) {
        let leaving = self.game.as_mut().and_then(|g| g.leaving());
        if let Some(o) = leaving {
            self.send_duel(vec![o]);
        }
        if self.game.take().is_some() && self.pet.activity == Activity::Game {
            self.pet.end_activity(&mut self.props, &mut self.mis);
        }
    }

    /// Opens quiet scene `kind` along the bottom of the pet's screen. Our pet leaves the desktop
    /// to sit in it. A new scene invites the room. `seed` names the room's scene we join.
    fn start_calm(&mut self, kind: calm::CalmKind, seed: Option<u64>) {
        self.end_calm();
        self.stop_game();
        self.world.refresh();
        let area = self.world.monitor_at(self.pet.x as i32, self.pet.y as i32 - 1).map_or(self.world.virt, |m| m.work);
        let k = self.win.dpi_scale();
        let me = self.net.lan.as_ref().map_or(0, |l| l.me);
        let px = (calm::PET_PX * k) as usize;
        let own = kind.keys().iter().map(|&key| self.ch.mini(key, px)).collect();
        let fresh = seed.is_none();
        let seed = seed.unwrap_or_else(games::new_seed);
        self.pet.start_activity(Activity::Game, &mut self.props, &mut self.mis);
        self.pet.game_cmd(games::PetCmd { hide: true, ..Default::default() }, &mut self.rng);
        self.calm = Some(calm::Calm::new(kind, area, k, seed, me, own, self.calm_left));
        if let Some(l) = self.net.lan.as_ref().filter(|l| fresh && l.me != 0 && l.members.len() > 1) {
            l.game(0, &format!("calm|{}|{seed}", kind.code()));
            self.pet_says(format!("Mình rủ cả phòng {} rồi!", kind.verb()));
        }
    }

    /// Closes the quiet scene and brings the pet back to the desktop.
    fn end_calm(&mut self) {
        let Some(mut c) = self.calm.take() else { return };
        self.calm_left = c.left;
        c.leave();
        if let Some(l) = &self.net.lan {
            for m in c.out.drain(..) {
                l.game(0, &m);
            }
        }
        if self.pet.activity == Activity::Game && self.game.is_none() {
            self.pet.end_activity(&mut self.props, &mut self.mis);
        }
    }

    fn tick_calm(&mut self, dt: f32) {
        if self.calm.is_none() {
            return;
        }
        if self.pet.activity != Activity::Game || self.game.is_some() {
            self.end_calm();
            return;
        }
        self.pet.game_cmd(games::PetCmd { hide: true, ..Default::default() }, &mut self.rng);
        let Some(c) = &mut self.calm else { return };
        c.update(dt);
        let (kind, missing) = (c.kind, c.missing());
        let sounds = std::mem::take(&mut c.sounds);
        let out = std::mem::take(&mut c.out);
        let px = (calm::PET_PX * self.win.dpi_scale()) as usize;
        let seats: Vec<(u8, Vec<calm::Sprite>)> = missing.into_iter().filter_map(|id| self.mirror_minis(id, kind.keys(), px).map(|f| (id, f))).collect();
        if let Some(c) = &mut self.calm {
            for (id, f) in seats {
                c.seat(id, f);
            }
        }
        for s in sounds {
            self.sound.play(s);
        }
        if let Some(l) = &self.net.lan {
            for m in out {
                l.game(0, &m);
            }
        }
    }

    /// User drags poop with the mouse; dropping it on the trash bin cleans it.
    fn poop_event(&mut self, kind: EvKind, i: usize, c: (f32, f32)) {
        match kind {
            EvKind::LDown => {
                if let Some(p) = self.props.poops.get(i) {
                    self.drag_poop = Some((i, p.x - c.0, p.y - c.1));
                    self.props.hold_poop(i, true);
                }
            }
            EvKind::Move => {
                if let Some((i, ox, oy)) = self.drag_poop {
                    if let Some(p) = self.props.poops.get_mut(i) {
                        p.x = c.0 + ox;
                        p.y = c.1 + oy;
                    }
                    let open = self.props.bin_hit(c.0, c.1);
                    if let Some(b) = &mut self.props.bin {
                        b.open = open;
                    }
                }
            }
            EvKind::LUp | EvKind::CaptureLost => {
                let Some((i, _, _)) = self.drag_poop.take() else { return };
                if self.props.bin_hit(c.0, c.1) && i < self.props.poops.len() {
                    self.props.poops.remove(i);
                    self.pet.poop_binned(&mut self.rng);
                    // Cleaned up: the hand smells for a few seconds.
                    self.props.stink = STINK_TIME;
                    self.sound.play(Sfx::Drop);
                } else {
                    self.props.hold_poop(i, false);
                }
                if let Some(b) = &mut self.props.bin {
                    b.open = false;
                }
            }
            _ => {}
        }
    }

    /// Where a carried thing is: bowl, laser pen or furniture.
    fn item_pos(&mut self, slot: u32) -> Option<(f32, f32)> {
        match slot {
            0 => self.props.bowl.as_ref().map(|b| (b.x, b.y)),
            props::SLOT_PEN => self.props.laser.as_ref().map(|l| l.pen),
            props::SLOT_BROOM => self.props.broom.as_ref().map(|b| b.pos),
            _ => self.props.scene.as_ref().map(|s| (s.x, s.y)),
        }
    }

    fn set_item_pos(&mut self, slot: u32, x: f32, y: f32) {
        match slot {
            0 => {
                if let Some(b) = &mut self.props.bowl {
                    (b.x, b.y, b.ground_y, b.vy) = (x, y, y, 0.0);
                    b.held = false;
                    b.dragged = true;
                }
            }
            props::SLOT_BROOM => {
                if let Some(b) = &mut self.props.broom {
                    b.pos = (x, y);
                    b.held = true;
                    b.resting = false;
                }
                // The bristles sweep away holes, paw prints and the pet's mischief.
                let swept = self.props.sweep(x, y, 46.0);
                let near: Vec<u32> = self
                    .mis
                    .grabs
                    .iter()
                    .filter(|g| {
                        let r = g.el.rect();
                        (x as i32) > r.left - 30 && (x as i32) < r.right + 30 && (y as i32) > r.top - 30 && (y as i32) < r.bottom + 40
                    })
                    .map(|g| g.id)
                    .collect();
                for id in &near {
                    self.mis.discard(*id);
                }
                if swept + near.len() > 0 {
                    self.sound.play(Sfx::Sweep);
                }
            }
            props::SLOT_PEN => {
                if let Some(l) = &mut self.props.laser {
                    l.pen = (x, y);
                    // The dot shines where the pointer is aimed: just below the pen tip.
                    l.dot = Some((x + 30.0, y + 26.0));
                }
            }
            _ => {
                if let Some(sc) = &mut self.props.scene {
                    sc.place_at(x, y, 0);
                }
            }
        }
    }

    /// Bowl, furniture and laser pen: press to pick up, drag, let go to drop it where it is
    /// (it stays there), or drop it on the bin to put it away.
    fn item_event(&mut self, slot: u32, kind: EvKind, c: (f32, f32)) {
        match kind {
            EvKind::LDown => {
                let Some((x, y)) = self.item_pos(slot) else { return };
                self.drag_item = Some((slot, x - c.0, y - c.1));
                if slot == props::SLOT_PEN {
                    if let Some(l) = &mut self.props.laser {
                        l.holder = props::Holder::User;
                        l.resting = false;
                    }
                    self.laser_game = None;
                    self.pet.chase_laser(&mut self.props, &mut self.mis);
                }
            }
            EvKind::Move => {
                let Some((slot, ox, oy)) = self.drag_item else { return };
                self.set_item_pos(slot, c.0 + ox, c.1 + oy);
                let open = self.props.bin_hit(c.0, c.1);
                if let Some(b) = &mut self.props.bin {
                    b.open = open;
                }
            }
            EvKind::LUp | EvKind::CaptureLost => {
                let Some((slot, _, _)) = self.drag_item.take() else { return };
                let binned = self.props.bin_hit(c.0, c.1);
                if let Some(b) = &mut self.props.bin {
                    b.open = false;
                }
                if let Some(b) = self.props.bowl.as_mut().filter(|_| slot == 0) {
                    b.dragged = false;
                }
                let (props, mis) = (&mut self.props, &mut self.mis);
                match (slot, binned) {
                    (0, true) => {
                        if self.pet.activity == Activity::Feed {
                            self.pet.end_activity(props, mis);
                        }
                        props.bowl = None;
                    }
                    (0, false) => props.settle_bowl(&self.world),
                    (props::SLOT_PEN, true) => props.laser = None,
                    (props::SLOT_BROOM, true) => props.put_broom_away(),
                    (props::SLOT_BROOM, false) => props.settle_broom(&self.world),
                    (props::SLOT_PEN, false) => props.settle_pen(&self.world),
                    (_, true) => self.pet.end_activity(props, mis),
                    (_, false) => {
                        props.settle_scene(&self.world);
                        self.pet.scene_moved();
                    }
                }
                if binned {
                    self.sound.play(Sfx::Drop);
                }
            }
            _ => {}
        }
    }

    /// Pets playing with the laser pointer: one holds it, the dot darts about near the other.
    fn laser_play(&mut self, dt: f32) {
        let Some((left, goal, turn)) = self.laser_game else { return };
        let Some(f) = &mut self.friend else {
            self.laser_game = None;
            return;
        };
        let holder = match self.props.laser.as_ref().map(|l| l.holder) {
            Some(props::Holder::Pet(i)) => i,
            _ => {
                self.laser_game = None;
                return;
            }
        };
        let (hold, chase) = if holder == 0 { (&self.pet, &f.pet) } else { (&f.pet, &self.pet) };
        let left = left - dt;
        if left <= 0.0 || hold.social() != Some(Social::Laser) {
            // Done: the pen is dropped where the holder sat, not taken away.
            self.laser_game = None;
            if let Some(l) = &mut self.props.laser {
                l.holder = props::Holder::Nobody;
                l.dot = None;
                l.resting = false;
                l.vy = 0.0;
            }
            return;
        }
        let mouth = hold.mouth();
        let (cx, cy) = (chase.x, chase.y);
        let mut turn = turn - dt;
        let mut goal = goal;
        if turn <= 0.0 {
            // A new spot a little away from the chaser, on its own floor level unless roaming.
            turn = self.rng.range(0.6, 1.3);
            let gy = if self.cfg.roam { cy + self.rng.range(-160.0, 160.0) } else { cy };
            goal = (cx + self.rng.range(-320.0, 320.0), gy);
        }
        if let Some(l) = &mut self.props.laser {
            l.pen = (mouth.0, mouth.1 + 4.0);
            let d = l.dot.unwrap_or(mouth);
            let k = (dt * 6.0).min(1.0);
            l.dot = Some((d.0 + (goal.0 - d.0) * k, d.1 + (goal.1 - d.1) * k));
        }
        self.laser_game = Some((left, goal, turn));
    }

    /// While "steal the pointer" is on, the real mouse pointer follows the pet's cursor copy
    /// (carried in the mouth, swatted or thrown) and the copy is not drawn. The user takes it
    /// back by moving the mouse away from where the app put it or by pressing a button.
    fn grab_pointer(&mut self, dt: f32) {
        let live = |p: &props::Props| p.cursor.as_ref().filter(|c| c.state != props::CursorState::Resting).map(|c| (c.x, c.y));
        let mine = live(&self.props).map(|p| (false, p));
        let target = mine.or_else(|| self.friend.as_ref().and_then(|f| live(&f.props)).map(|p| (true, p)));
        let Some((of_friend, p)) = target else {
            if self.grab_real.take().is_some() {
                // The copy came to rest where the real pointer already is.
                self.props.cursor = None;
                if let Some(f) = &mut self.friend {
                    f.props.cursor = None;
                }
            }
            self.grab_block = false;
            return;
        };
        if !(self.cfg.steal || self.now() < self.net.prank_until) || self.grab_block {
            return;
        }
        let busy = win::mouse_busy();
        let (t, last) = match self.grab_real {
            Some(g) => g,
            None if busy => return,
            None => (0.0, win::cursor()),
        };
        let now = win::cursor();
        let fought = t > 0.2 && (busy || (now.0 - last.0).abs() + (now.1 - last.1).abs() > 6.0);
        if fought || t > CURSOR_GRAB {
            self.grab_real = None;
            self.grab_block = true;
            let (pet, props) = match (&mut self.friend, of_friend) {
                (Some(f), true) => (&mut f.pet, &mut f.props),
                _ => (&mut self.pet, &mut self.props),
            };
            if fought {
                pet.cursor_snatched(props);
            }
            props.cursor = None;
            return;
        }
        win::set_cursor_pos(p.0, p.1);
        // Read back: the system may clip or round the position.
        self.grab_real = Some((t + dt, win::cursor()));
    }

    /// Pick up the ball with the mouse, carry it and let go to throw it.
    fn ball_event(&mut self, kind: EvKind, c: (f32, f32), now: f64) {
        let r = self.props.ball_r();
        let Some(b) = &mut self.props.ball else { return };
        match kind {
            EvKind::LDown => {
                b.held = true;
                b.ground = None;
                self.drag_ball = Some(vec![(now, c.0, c.1)]);
            }
            EvKind::Move => {
                if let Some(s) = &mut self.drag_ball {
                    b.x = c.0;
                    b.y = c.1 + r;
                    let open = self.props.bin_hit(c.0, c.1);
                    if let Some(bin) = &mut self.props.bin {
                        bin.open = open;
                    }
                    s.push((now, c.0, c.1));
                    if s.len() > 8 {
                        s.remove(0);
                    }
                }
            }
            EvKind::LUp | EvKind::CaptureLost => {
                let Some(s) = self.drag_ball.take() else { return };
                let (mut vx, mut vy) = (0.0, 0.0);
                if let Some(&(t0, x0, y0)) = s.iter().find(|p| now - p.0 < 0.12) {
                    let dt = (now - t0) as f32;
                    if dt > 0.005 {
                        vx = (c.0 - x0) / dt;
                        vy = (c.1 - y0) / dt;
                    }
                }
                b.held = false;
                b.vx = vx.clamp(-1800.0, 1800.0);
                b.vy = vy.clamp(-1800.0, 1200.0);
                if self.props.bin_hit(c.0, c.1) {
                    // Put away: playtime is over.
                    self.props.ball = None;
                    if self.pet.activity == Activity::Ball {
                        self.pet.end_activity(&mut self.props, &mut self.mis);
                    }
                    if let Some(b) = &mut self.props.bin {
                        b.open = false;
                    }
                    self.sound.play(Sfx::Drop);
                    return;
                }
                // Thrown it flies; put down gently it stays there.
                if vx.hypot(vy) < THROW_SPEED {
                    self.props.rest_ball();
                }
                self.pet.ball_thrown(&mut self.props, &mut self.mis);
            }
            _ => {}
        }
    }

    fn summon_to_cursor(&mut self) {
        if self.cfg.tank_pet {
            self.tank.move_to(win::cursor());
            return;
        }
        if self.cfg.dead {
            self.tray.notify("MPets", "Pet đã mất, đang nằm dưới mộ. Bấm chuột phải vào mộ để chăm sóc.");
            return;
        }
        let (cx, cy) = win::cursor();
        self.world.refresh();
        let top = self.world.monitor_at(cx as i32, cy as i32).map(|m| m.work.top).unwrap_or(0);
        self.pet.summon(cx, top as f32);
        if self.hidden {
            self.hidden = false;
            self.win.set_visible(true);
        }
    }

    /// Day and night by the computer's clock: at nightfall every light goes out for bed.
    fn follow_clock(&mut self) {
        let night = in_bedtime(&self.cfg, win::local_time().0);
        if night != self.sleepy {
            self.sleepy = night;
            self.lit = false;
        }
        self.tank.set_night(night);
        for f in &mut self.farms {
            f.bedtime = self.cfg.sleep_hour.map(|_| night);
        }
    }

    /// The pets should be in bed: it is night and the user has not put the light on.
    fn bedtime(&self) -> bool {
        self.sleepy && !self.lit
    }

    /// Turns the pets' light on, which gets them up, or off, which sends them back to bed.
    fn set_light(&mut self, on: bool) {
        self.lit = on;
        if on {
            self.pet.light_on(&mut self.props, &mut self.mis);
            if let Some(f) = &mut self.friend {
                f.pet.light_on(&mut f.props, &mut self.mis);
            }
        }
    }

    fn tick(&mut self, dt: f32) {
        self.update_tick();
        self.tick_ear(dt);
        self.lan_tick(dt);
        self.sync_tick(dt);
        self.steer_tick(dt);
        self.stunt_tick(dt);
        self.reach_tick(dt);
        self.hit_tick(dt);
        // A fullscreen app (game, video) is in front: hide everything and idle.
        self.fs_t -= dt;
        if self.fs_t <= 0.0 {
            self.fs_t = 1.0;
            // While our pet visits another computer it is hidden here the same way.
            let fs = world::fullscreen_app_active(self.win.hwnd as usize) || self.net.away.is_some();
            let h = win::local_hour();
            self.late = !(6..23).contains(&h);
            self.follow_clock();
            if let Some(path) = std::env::var_os("MPETS_LOG") {
                self.log(&path, fs);
            }
            if fs != self.hidden {
                self.hidden = fs;
                let alive = self.pet.visible() && !self.cfg.no_pet();
                self.win.set_visible(!fs && alive);
                self.tank.set_hidden(fs);
                self.farms.iter_mut().for_each(|f| f.set_hidden(fs));
                self.graves.set_hidden(fs);
                if let Some(f) = &mut self.friend {
                    f.win.set_visible(!fs);
                    f.shown = !fs;
                    f.last = None;
                }
                self.hide_mirrors();
                self.pet_shown = !fs && alive;
                if fs {
                    self.disco.clear();
                    self.prop_views.clear();
                    self.grab_views.clear();
                    self.bubble = None;
                    self.night.clear();
                    self.speech = Speech::new(win::system_scale());
                }
            }
        }
        if self.hidden {
            return;
        }

        self.world_t -= dt;
        if self.world_t <= 0.0 || self.pet.want_refresh {
            self.world_t = if self.pet.mode == Mode::Sleep { 2.0 } else { 0.4 };
            self.pet.want_refresh = false;
            self.world.refresh();
            self.pet.revalidate(&self.world);
            self.props.revalidate(&self.world);
            if let Some(f) = &mut self.friend {
                f.pet.revalidate(&self.world);
                f.props.revalidate(&self.world);
            }
        }

        self.top_t -= dt;
        if self.top_t <= 0.0 {
            self.top_t = 2.0;
            self.restack();
        }
        self.tick_places(dt);
        self.save_t -= dt;
        if self.save_t <= 0.0 {
            self.save_t = 60.0;
            self.save();
        }
        self.party_tick(dt);
        if self.cfg.no_pet() {
            self.tick_dead(dt);
            return;
        }

        // Switching to another window or page removes the UI effects made on the old one.
        self.fg_t -= dt;
        if self.fg_t <= 0.0 {
            self.fg_t = 0.5;
            if let Some(fg) = win::foreign_foreground() {
                if fg != self.last_fg {
                    if self.last_fg != 0 {
                        self.mis.clear();
                    }
                    self.last_fg = fg;
                }
            }
        }

        let dragging_player = self.net.cinema.as_ref().is_some_and(|c| c.dragging()) || self.pad_dragging();
        if self.props.poops.is_empty() && self.drag_poop.is_none() && self.drag_item.is_none() && self.drag_ball.is_none() && !dragging_player {
            self.props.bin = None;
        } else if self.props.bin.is_none() {
            let (px, py) = (self.pet.x as i32, self.pet.y as i32 - 1);
            if let Some(m) = self.world.monitor_at(px, py) {
                let x = m.work.right as f32 - 18.0 * self.props.s;
                self.props.bin = Some(props::Bin { x, y: m.work.bottom as f32, open: false });
            }
        }

        let cursor = win::cursor();
        let inp = Input {
            cursor,
            hover: self.win.under_cursor() && self.grab_real.is_none(),
            buttons: win::mouse_busy(),
            stinky: self.props.stink > 0.0,
            night: self.late,
            bedtime: self.bedtime(),
            back: {
                let idle = win::input_idle_secs();
                let back = self.last_sys_idle > 180.0 && idle < 2.0;
                self.last_sys_idle = idle;
                back
            },
        };
        // Free-roam: the work area to wander in, and a floor line at each pet's height for its toys.
        let area = self.world.roam_area(self.pet.x as i32, self.pet.y as i32);
        let area = [area.left as f32, area.top as f32, area.right as f32, area.bottom as f32];
        // Steered by hand the pet moves over the whole screen, up and down too.
        let was_roam = self.pet.roam;
        self.pet.roam = self.cfg.roam || self.pet.manual || self.visit.as_ref().is_some_and(|v| v.climbs);
        if was_roam && !self.pet.roam {
            self.pet.let_go();
        }
        self.pet.roam_area = area;
        self.furniture_to_pet();
        self.props.floor = self.cfg.roam.then_some((self.pet.y, area[0], area[2]));
        if let Some(f) = &mut self.friend {
            // Its own screen's area, so it can follow a ball onto another screen.
            let a = self.world.roam_area(f.pet.x as i32, f.pet.y as i32);
            let a = [a.left as f32, a.top as f32, a.right as f32, a.bottom as f32];
            f.pet.roam = self.cfg.roam;
            f.pet.roam_area = a;
            f.props.floor = self.cfg.roam.then_some((f.pet.y, a[0], a[2]));
        }
        if let Some(g) = &mut self.game {
            let cancelled = self.pet.activity != Activity::Game && !g.finished();
            if cancelled || g.over() {
                self.stop_game();
            } else {
                let cmd = g.update(dt, cursor, &self.pet.info(), &mut self.rng);
                let outs = g.take_out();
                self.pet.game_cmd(cmd, &mut self.rng);
                self.send_duel(outs);
            }
        }
        self.tick_calm(dt);
        self.pin_things();
        self.visit_tick(dt);
        self.pet.update(dt, &inp, &self.world, &mut self.props, &mut self.mis, &mut self.rng);
        self.props.update(dt, &self.world, cursor);
        let own = if self.mis.active() { self.own_rects() } else { Vec::new() };
        self.mis.update(dt, &self.world, &own);
        self.pet.cue_sounds(&self.props);
        let played = std::mem::take(&mut self.pet.sounds);
        for &s in &played {
            self.sound.play(s);
        }
        self.sound.set_loop(self.calm.as_ref().and_then(|c| c.kind.ambience()).or(self.pet.loop_sfx()));
        self.echo_sounds(&played, self.pet.loop_sfx());
        self.tick_friend(dt, &inp);
        self.socialize(dt);
        self.laser_play(dt);
        // The user aims the pointer: the main pet (an animal) runs after the dot.
        if self.props.laser.as_ref().is_some_and(|l| l.holder == props::Holder::User && l.dot.is_some()) && self.pet.activity == Activity::None {
            self.pet.chase_laser(&mut self.props, &mut self.mis);
        }
        self.grab_pointer(dt);
        // Lines the pet wants to say; skipped while another bubble is up (except important ones).
        for t in std::mem::take(&mut self.pet.says) {
            let important = matches!(t, Topic::Reunion | Topic::GameWin | Topic::GameLose | Topic::GoodNight);
            if self.cfg.talk == 0 && !important {
                continue;
            }
            if (self.speech.pet_talking() || self.said_t < 8.0) && !important {
                continue;
            }
            let line = self.talker.line(t, &mut self.rng);
            self.pet_says(line);
        }
        if self.intro && self.pet.ground().is_some() {
            self.intro = false;
            self.greeted = true;
            self.pet.greet();
            let line = self.talker.line(Topic::Intro, &mut self.rng);
            self.pet_says(line);
        }
        if self.pet.want_dress {
            self.pet.want_dress = false;
            if self.cfg.auto_outfit {
                self.change_outfit();
            }
        }
        self.chatter(dt);
        if self.speech.update(dt) {
            self.talker.end();
        }

        if self.pet.want_scan {
            self.pet.want_scan = false;
            self.scan();
        }
        self.tick_bubble(dt);
        self.update_night(dt);
        self.starve_tick(dt);
        self.life_tick(dt);
    }

    fn tick_bubble(&mut self, dt: f32) {
        if let Some(b) = &mut self.bubble {
            b.update(dt, win::cursor());
            if b.done() {
                self.bubble = None;
            }
        }
    }

    /// Dims the screen while the pet sleeps in bed with the lamp off: darker once the user stops
    /// using the computer, lighter again on any input, gone when the pet wakes up.
    fn update_night(&mut self, dt: f32) {
        let s = self.props.s;
        let spot = self.props.scene.as_ref().map(|sc| (sc.x + 8.0 * s, sc.y - 10.0 * s, 30.0 * s));
        let target = match spot {
            Some(_) if self.cfg.night && self.pet.night(&self.props) => {
                // All night long the user may still be at work or watching something: only a shade.
                if self.bedtime() {
                    0.25
                } else if win::input_idle_secs() > 15.0 {
                    1.0
                } else {
                    0.55
                }
            }
            _ => 0.0,
        };
        if target <= 0.0 && !self.night.active() {
            return;
        }
        let spot = spot.unwrap_or((self.pet.x, self.pet.y - self.pet.body_h() / 2.0, 30.0 * s));
        if self.night.update(dt, target, spot, self.world.virt) {
            self.restack();
        }
    }

    fn log(&self, path: &std::ffi::OsStr, fs: bool) {
        use std::io::Write;
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
            let n = &self.pet.needs;
            let b = &self.pet.brain;
            let _ = writeln!(
                f,
                "t={:.1} hidden={} state={:?} mode={:?} act={:?} pos=({:.0},{:.0}) hunger={:.0} dirt={:.0} mood={:.0} \
                 energy={:.0} affection={:.0} coins={} poops={} grabs={} night={}",
                self.now(),
                fs,
                self.pet.state(),
                self.pet.mode,
                self.pet.activity,
                self.pet.x,
                self.pet.y,
                n.hunger,
                n.dirt,
                n.mood,
                b.energy,
                b.affection,
                n.coins,
                self.props.poops.len(),
                self.mis.grabs.len(),
                self.night.active(),
            );
        }
    }

    /// Points round the pet where it could take something: in front first, then behind, from
    /// near to far, just under its feet (a title bar or the taskbar), at hand and head height.
    fn probe_points(&self, ground: f32, bh: f32) -> Vec<(i32, i32)> {
        let front = if self.pet.facing >= 0.0 { 1.0 } else { -1.0 };
        let mut v = Vec::new();
        for d in [24.0, 50.0, 80.0, 115.0, 155.0, 200.0, 250.0] {
            for side in [front, -front] {
                for y in [ground + 14.0, ground - bh * 0.35, ground - bh * 0.8, ground + 34.0] {
                    v.push(((self.pet.x + side * d) as i32, y as i32));
                }
            }
        }
        v
    }

    /// A person pet now and then says something about what it took.
    fn quip(&mut self, kind: mischief::Kind) {
        let lines = kind.quips();
        if self.pet.human && !lines.is_empty() && self.rng.chance(0.5) {
            let line = lines[(self.rng.next_u64() % lines.len() as u64) as usize];
            self.pet_says(line.to_string());
        }
    }

    /// Captures a strip of screen around the pet and picks something to play with: a part of a
    /// window Windows can name, else a text or icon found in the pixels.
    fn scan(&mut self) {
        let Some(g) = self.pet.ground() else { return };
        let v = self.world.virt;
        let bh = self.pet.body_h();
        let x = self.pet.x;
        let region = RECT {
            left: ((x - 360.0) as i32).max(v.left),
            right: ((x + 360.0) as i32).min(v.right),
            top: ((g.y as f32 - bh * 1.4 - 10.0) as i32).max(v.top),
            bottom: (g.y + 50).min(v.bottom),
        };
        let avoid = self.scan_avoid();
        // Now and then a window corner nearby gets chewed instead.
        if self.rng.chance(0.3) {
            let (px, py) = (self.pet.x, self.pet.y);
            let corner = self
                .world
                .surfaces
                .iter()
                .filter(|s| s.hwnd != 0 && (s.y as f32 - py).abs() < 220.0)
                .flat_map(|s| [(s.hwnd, s.left as f32, false), (s.hwnd, s.right as f32, true)])
                .filter(|(_, x, _)| (x - px).abs() < 280.0)
                .min_by(|a, b| (a.1 - px).abs().total_cmp(&(b.1 - px).abs()));
            if let Some((hwnd, _, right)) = corner {
                if let Some(el) = world::window_rect(hwnd).and_then(|r| mischief::window_corner(r, right)) {
                    if !avoid.iter().any(|a| a.left < el.x0 + el.w as i32 && el.x0 < a.right && a.top < el.y0 + el.h as i32 && el.y0 < a.bottom) {
                        let id = self.mis.add(el);
                        self.pet.start_bite(id, &mut self.props, &mut self.mis);
                        return;
                    }
                }
            }
        }
        // Things Windows can name round the pet (title bars and their buttons, menus, buttons,
        // tabs, taskbar buttons...) come first: whatever it stands next to or on.
        let reachable = |r: &RECT| {
            let cx = (r.left + r.right) as f32 / 2.0;
            cx > g.left as f32 + 10.0 && cx < g.right as f32 - 10.0 && (r.bottom as f32) > g.y as f32 - bh * 1.3 && (r.top as f32) < g.y as f32 + 40.0
        };
        let found: Vec<_> = mischief::objects::near(&self.probe_points(g.y as f32, bh), &avoid, 30, 4).into_iter().filter(|f| reachable(&f.rect)).collect();
        if !found.is_empty() && self.rng.chance(0.7) {
            let pick = (self.rng.next_u64() % found.len().min(2) as u64) as usize;
            if let Some(el) = mischief::objects::element_of(&found[pick]) {
                let kind = el.kind;
                let id = self.mis.add(el);
                self.pet.start_mischief(id, &mut self.props, &mut self.mis, &mut self.rng);
                self.quip(kind);
                return;
            }
        }
        let mut els = mischief::scan(region, &avoid);
        els.retain(|e| {
            let cx = e.x0 as f32 + e.w as f32 / 2.0;
            let bottom = (e.y0 + e.h as i32) as f32;
            cx > g.left as f32 + 10.0
                && cx < g.right as f32 - 10.0
                && bottom > g.y as f32 - bh * 1.3
                && bottom < g.y as f32 + 45.0
        });
        if els.is_empty() {
            return;
        }
        els.sort_by_key(|e| ((e.x0 as f32 + e.w as f32 / 2.0 - x).abs()) as i32);
        let pick = (self.rng.next_u64() % els.len().min(3) as u64) as usize;
        let el = els.swap_remove(pick);
        let id = self.mis.add(el);
        self.pet.start_mischief(id, &mut self.props, &mut self.mis, &mut self.rng);
    }

    fn render(&mut self) {
        if self.hidden {
            return;
        }
        let mut raised = false;

        // Props, scenes and gear: one overlay per slot, behind or in front of the pet.
        let s = self.props.s;
        let mut views = self.props.views();
        if let Some(v) = self.pet.gear(s).filter(|_| !self.cfg.no_pet()) {
            views.push((SLOT_GEAR, v));
        }
        let now = self.now();
        let top = self.pet.y + self.pet.sink_px(s) - self.pet.body_h() - 3.0;
        if !self.cfg.no_pet() {
            self.mood_emote(now);
        }
        if let Some((e, _)) = self.emote {
            let side = self.pet.facing * (self.ch.body_px().0 * 0.35);
            views.push((SLOT_EMOTE, scene::emote_view(e, self.pet.x + side, top, EMOTE_PS)));
        }
        if let Some((from, to)) = self.lead {
            views.push((SLOT_LEAD, lead_view(from, to, s)));
        }
        if let Some(f) = &self.friend {
            views.extend(f.props.views().into_iter().filter(|(slot, _)| *slot < POOP_SLOT).map(|(slot, v)| (FRIEND_SLOT + slot, v)));
            if let Some(v) = f.pet.gear(s) {
                views.push((FRIEND_SLOT + SLOT_GEAR, v));
            }
            if self.lead.is_none() && self.pet.dog_walk() && f.pet.dog_walk() {
                let (from, to) = if self.pet.human { (self.pet.lead_point(), f.pet.lead_point()) } else { (f.pet.lead_point(), self.pet.lead_point()) };
                views.push((SLOT_LEAD, lead_view(from, to, s)));
            }
        }
        if self.grab_real.is_some() {
            // The real pointer is in the pet's mouth: no copy of it.
            views.retain(|(slot, _)| *slot != props::SLOT_CURSOR && *slot != FRIEND_SLOT + props::SLOT_CURSOR);
        }
        self.prop_views.retain(|slot, _| views.iter().any(|(sl, _)| sl == slot));
        for (slot, v) in &views {
            let ps = if v.ps > 0.0 { v.ps } else { s }.max(1.0) as usize;
            let (w, h) = (v.w * ps, v.h * ps);
            let kind = if v.click { WinKind::Pet } else { WinKind::Overlay };
            // The dreamer pictured inside its own dream bubble.
            let dreamer = if *slot == SLOT_GEAR {
                self.pet.dream().map(|d| (&self.ch, d))
            } else if *slot == FRIEND_SLOT + SLOT_GEAR {
                self.friend.as_ref().and_then(|f| f.pet.dream().map(|d| (&f.ch, d)))
            } else {
                None
            };
            let o = self.prop_views.entry(*slot).or_insert_with(|| {
                raised = true;
                Overlay::with_kind(w, h, kind)
            });
            if !o.fits(w, h) || o.click != v.click {
                *o = Overlay::with_kind(w, h, kind);
                raised = true;
            }
            o.layer = v.layer;
            let (x, y) = ((v.x - w as f32 / 2.0).round() as i32, (v.y - h as f32).round() as i32);
            o.show(v.key, x, y, |buf, bw, bh| {
                buf.fill(0);
                for p in &v.parts {
                    mods::items::blit(buf, bw, bh, p.rows, p.x * ps as i32, p.y * ps as i32, ps as i32);
                }
                if let (Some((ch, kind)), Some(p)) = (dreamer, v.parts.first()) {
                    let (cx, bottom, size) = scene::DREAM_SELF;
                    let key = if kind == 5 { Key::Alert } else { Key::Happy };
                    let (mw, mh, px) = ch.mini(key, size as usize * ps);
                    let (x0, y0) = ((p.x + cx) * ps as i32 - mw as i32 / 2, (p.y + bottom) * ps as i32 - mh as i32);
                    for y in 0..mh {
                        for x in 0..mw {
                            let c = px[y * mw + x];
                            let (bx, by) = (x0 + x as i32, y0 + y as i32);
                            if c >> 24 == 0 || bx < 0 || by < 0 || bx as usize >= bw || by as usize >= bh {
                                continue;
                            }
                            let d = &mut buf[by as usize * bw + bx as usize];
                            let a = c >> 24;
                            let mix = |sh: u32| ((((c >> sh) & 0xFF) + ((*d >> sh) & 0xFF) * (255 - a) / 255).min(255)) << sh;
                            *d = mix(24) | mix(16) | mix(8) | mix(0);
                        }
                    }
                }
            });
        }

        // UI mischief: a patch over the original spot plus the movable copy (or claw marks).
        let ids: Vec<u32> = self.mis.grabs.iter().map(|g| g.id).collect();
        self.grab_views.retain(|id, _| ids.contains(id));
        for g in &self.mis.grabs {
            let e = &g.el;
            let look = if g.scratched > 0.0 {
                1
            } else if g.altered > 0.0 {
                // Bitten or jumbled copy: redrawn whenever its pixels change.
                10_000 + g.rev as i32
            } else {
                2 + g.shown_angle().round() as i32
            };
            let gv = self.grab_views.entry(g.id).or_insert_with(|| {
                raised = true;
                GrabView::new(g, look)
            });
            if gv.look != look {
                if look != 1 && gv.look != 1 {
                    gv.relook(g, look);
                } else {
                    *gv = GrabView::new(g, look);
                    raised = true;
                }
            }
            if let Some(p) = &mut gv.patch {
                p.show(1, e.patch_x, e.patch_y, |buf, _, _| buf.copy_from_slice(&e.patch));
            }
            let (tw, th) = (gv.top.win.w as usize, gv.top.win.h as usize);
            let (sx, sy) = if look == 1 { (e.x0, e.y0) } else { g.sprite_pos(tw, th) };
            let px = &gv.px;
            gv.top.show(1, sx, sy, |buf, _, _| buf.copy_from_slice(px));
            let drag = g.draggable();
            if drag != gv.top.click {
                gv.top.click = drag;
                gv.top.win.set_click_through(!drag);
            }
        }
        self.render_flies();
        if let Some(g) = &mut self.game {
            g.render(win::cursor(), &self.pet.info());
        }
        if raised {
            self.restack();
        }

        // The pet itself; when it sits in furniture it is drawn lower and cut off at the floor.
        let visible = self.pet.visible() && !self.cfg.no_pet() && !self.giant.as_ref().is_some_and(|g| g.away());
        if visible != self.pet_shown {
            self.pet_shown = visible;
            self.win.set_visible(visible);
            self.last_content = None;
        }
        if visible {
            let sink = self.pet.sink_px(s).round() as i32;
            let content = Content {
                key: self.local_key(self.pet.key()),
                view: self.ch.view_of(self.pet.yaw),
                dirt: self.pet.needs.look_dirt(),
                parts: self.pet.parts(),
                sink,
            };
            let pos = (self.pet.x.round() as i32 - self.win.w / 2, self.pet.y.round() as i32 - self.win.h + sink);
            if self.last_content.as_ref() != Some(&content) {
                let (w, h) = (self.win.w as usize, self.win.h as usize);
                let buf = self.win.buffer();
                self.ch.compose(buf, w, h, content.key, content.view, &content.parts, content.dirt);
                if sink > 0 {
                    let cut = (sink as usize).min(h);
                    buf[(h - cut) * w..].fill(0);
                }
                self.win.present(pos.0, pos.1);
                self.last_content = Some(content);
                self.last_pos = pos;
            } else if pos != self.last_pos {
                self.win.move_to(pos.0, pos.1);
                self.last_pos = pos;
            }
        }

        if let Some(f) = &mut self.friend {
            let visible = f.pet.visible();
            if visible != f.shown {
                f.shown = visible;
                f.win.set_visible(visible);
                f.last = None;
            }
            if visible {
                let content = Content {
                    key: f.pet.key(),
                    view: f.ch.view_of(f.pet.yaw),
                    dirt: 0,
                    parts: f.pet.parts(),
                    sink: 0,
                };
                let pos = (f.pet.x.round() as i32 - f.win.w / 2, f.pet.y.round() as i32 - f.win.h);
                if f.last.as_ref() != Some(&content) {
                    let (w, h) = (f.win.w as usize, f.win.h as usize);
                    let buf = f.win.buffer();
                    f.ch.compose(buf, w, h, content.key, content.view, &content.parts, 0);
                    f.win.present(pos.0, pos.1);
                    f.last = Some(content);
                    f.pos = pos;
                } else if pos != f.pos {
                    f.win.move_to(pos.0, pos.1);
                    f.pos = pos;
                }
            }
        }

        if self.speech.active() {
            let s = self.props.s;
            let lift = if self.emote.is_some() { 19.0 * EMOTE_PS + 2.0 } else { 0.0 };
            let head = (self.pet.x, self.pet.y + self.pet.sink_px(s) - self.pet.body_h() - 4.0 - lift);
            let area = self
                .world
                .monitor_at(self.pet.x as i32, self.pet.y as i32 - 1)
                .map(|m| m.work)
                .unwrap_or(self.world.virt);
            self.speech.layout(head, self.ch.body_px().0 / 2.0, area);
        }

        self.render_mirrors();

        if let Some(b) = &mut self.bubble {
            b.present();
        }
    }

    /// Z-order, bottom to top: night layer, props behind the pet, moved UI copies, the pet,
    /// props in front of it (desk, tub, blanket...), stinky-cursor flies, the bubble menu.
    fn restack(&mut self) {
        self.night.lower();
        self.disco.raise();
        // Furniture stands behind everything else.
        for f in &self.furniture {
            f.raise();
        }
        for d in &self.decor {
            d.win.keep_on_top();
        }
        self.graves.raise();
        self.farms.iter().for_each(|f| f.raise());
        self.tank.raise();
        for o in self.prop_views.values().filter(|o| o.layer == Layer::Back) {
            o.win.keep_on_top();
        }
        for v in self.grab_views.values() {
            if let Some(p) = &v.patch {
                p.win.keep_on_top();
            }
            v.top.win.keep_on_top();
        }
        if let Some(f) = &self.friend {
            f.win.keep_on_top();
        }
        self.win.keep_on_top();
        self.farms.iter().for_each(|f| f.raise_carried());
        if let Some(g) = &self.game {
            g.raise();
        }
        for o in self.prop_views.values().filter(|o| o.layer == Layer::Front) {
            o.win.keep_on_top();
        }
        if let Some(f) = &self.flies {
            f.win.keep_on_top();
        }
        self.speech.raise();
        if let Some(b) = &self.bubble {
            b.raise();
        }
    }

    /// Flies buzzing around a cursor that touched poop, plus green stink lines.
    fn render_flies(&mut self) {
        if self.props.stink <= 0.0 {
            self.flies = None;
            return;
        }
        let size = 110usize;
        let t = self.now() as f32;
        let o = self.flies.get_or_insert_with(|| Overlay::new(size, size));
        let (cx, cy) = win::cursor();
        let frame = (t * 30.0) as u64;
        let count = ((self.props.stink / 2.0).ceil() as usize).clamp(1, 4);
        o.show(frame, cx as i32 - size as i32 / 2, cy as i32 - size as i32 / 2, |buf, w, h| {
            buf.fill(0);
            let mid = size as f32 / 2.0;
            let mut dot = |x: f32, y: f32, color: u32, d: i32| {
                for yy in 0..d {
                    for xx in 0..d {
                        let (px, py) = (x as i32 + xx, y as i32 + yy);
                        if px >= 0 && py >= 0 && (px as usize) < w && (py as usize) < h {
                            buf[py as usize * w + px as usize] = color;
                        }
                    }
                }
            };
            for j in 0..2 {
                let x0 = mid - 8.0 + j as f32 * 14.0;
                for k in 0..6 {
                    let y = mid + 14.0 - k as f32 * 5.0 - (t * 18.0 + j as f32 * 4.0) % 5.0;
                    let x = x0 + (k as f32 * 1.3 + t * 5.0 + j as f32).sin() * 3.0;
                    // Premultiplied translucent green.
                    dot(x, y, 0xB055_9C60, 2);
                }
            }
            for i in 0..count {
                let fi = i as f32;
                let a = t * (3.0 + fi * 0.8) + fi * 2.1;
                let r = 24.0 + (t * 2.7 + fi * 1.7).sin() * 12.0;
                let x = mid + a.cos() * r + (t * 23.0 + fi).sin() * 2.0;
                let y = mid + (a * 1.3).sin() * r * 0.7;
                let flap = (frame + i as u64) % 2 == 0;
                dot(x, y, 0xFF1A_1A1A, 3);
                dot(x + 3.0, y + 1.0, 0xFF1A_1A1A, 2);
                let wy = if flap { y - 3.0 } else { y - 2.0 };
                dot(x - 1.0, wy, 0xC0A6_ACB4, 2);
                dot(x + 3.0, wy, 0xC0A6_ACB4, 2);
            }
        });
    }

    /// Shows an emote bubble above the pet for a few seconds.
    fn show_emote(&mut self, e: Emote) {
        let now = self.now();
        self.emote = Some((e, now + 3.0));
        self.emote_next = self.emote_next.max(now + 15.0);
    }

    /// Now and then the pet shows how it feels; also clears an emote whose time is up.
    fn mood_emote(&mut self, now: f64) {
        if self.emote.is_some_and(|(_, until)| now >= until) {
            self.emote = None;
        }
        if self.emote.is_some() || now < self.emote_next || !self.pet.visible() {
            return;
        }
        self.emote_next = now + self.rng.range(25.0, 55.0) as f64;
        let (p, n) = (&self.pet, &self.pet.needs);
        let aff = p.brain.affection;
        let e = match p.state() {
            State::Sleeping => Some(Emote::Sleepy),
            State::Crying => Some(Emote::Cry),
            State::Sad => Some(Emote::Sad),
            _ if p.unwell() => Some(Emote::Sick),
            _ if n.angry() => Some(Emote::Angry),
            _ if n.hunger > 70.0 => Some(Emote::Hungry),
            _ if p.brain.energy < 15.0 => Some(Emote::Sleepy),
            _ if n.mood < 30.0 || aff < 25.0 => Some(Emote::Sad),
            State::Playing | State::Gaming => Some(Emote::Laugh),
            _ if aff > 80.0 && self.rng.chance(0.5) => Some(if self.rng.chance(0.5) { Emote::Love } else { Emote::Heart }),
            _ if n.mood > 75.0 => Some(if self.rng.chance(0.3) { Emote::Cool } else { Emote::Happy }),
            _ => None,
        };
        if let Some(e) = e {
            self.emote = Some((e, now + 2.5));
        }
    }

    fn status_text(&self) -> String {
        let n = &self.pet.needs;
        let b = &self.pet.brain;
        let mut s = format!(
            "Đói {:.0}% · Bẩn {:.0}% · Vui {:.0}% · Năng lượng {:.0}% · Thân thiết {:.0}%",
            n.hunger, n.dirt, n.mood, b.energy, b.affection
        );
        if self.pet.human {
            s += &format!(" · {} xu", n.coins);
        }
        s += &format!(" · {}, {:.0} giờ tuổi", self.cfg.stage().name(), self.cfg.age / 3600.0);
        if n.angry() {
            s += " · đang giận";
        } else if n.beggar() {
            s += " · đói lả";
        }
        s
    }

    /// Whether we are in a room, the server having let us in.
    fn in_room(&self) -> bool {
        self.net.lan.as_ref().is_some_and(|l| l.me != 0)
    }

    /// Bubbles for one menu level: `None` = the group bubbles, `Some(group)` = that group's actions.
    fn bubble_items(&self, group: Option<u32>) -> Vec<BubbleItem> {
        let p = &self.pet;
        let item = |id: u32, icon: Icon, enabled: bool, color: u32| BubbleItem { id, icon, enabled, color };
        let mini = |k: Key| {
            let (w, h, px) = self.ch.mini(k, 30);
            Icon::Pixels(w, h, px)
        };
        let busy = |a: Activity, color: u32| if p.activity == a { 0xFFFF_B703 } else { color };
        let room = self.net.lan.is_some();
        let back = || item(cmd::BACK, Icon::Rows(bubble::ICON_BACK), true, 0xFF9A_A0A6);
        let follow = || item(cmd::FOLLOW, Icon::Rows(bubble::ICON_REACH), true, if self.cfg.follow { 0xFFFF_B703 } else { 0xFF2E_B8A6 });
        match group {
            None => vec![
                item(cmd::SWEEP_POOP, Icon::Rows(props::BROOM), true, 0xFFC8_9A5E),
                item(cmd::GROUP_CARE, Icon::Rows(bubble::ICON_CARE), true, 0xFFFF_4D6D),
                if self.game.is_some() {
                    // A running minigame is stopped from the same bubble.
                    item(cmd::TOY, Icon::Rows(bubble::ICON_PAD), true, 0xFFFF_B703)
                } else {
                    item(cmd::GROUP_PLAY, Icon::Rows(props::BALL), true, 0xFFFF_7EB6)
                },
                item(cmd::LIGHT, Icon::Rows(aquarium::ICON_LAMP), true, if self.lit { 0xFFFF_B703 } else { 0xFF9A_A0A6 }),
                item(cmd::TALK, Icon::Rows(bubble::ICON_TALK), true, 0xFF5A_A9E6),
                item(cmd::MOVIE, Icon::Rows(bubble::ICON_MOVIE), true, 0xFFE6_3946),
                item(cmd::GROUP_CALM, Icon::Rows(bubble::ICON_CALM), true, if self.calm.is_some() { 0xFFFF_B703 } else { 0xFF2E_B8A6 }),
                item(cmd::GROUP_POSE, mini(Key::Sit), true, 0xFF7C_E38B),
                item(cmd::GROUP_EMOTE, Icon::Rows(scene::emote_rows(Emote::Happy)), true, 0xFFFF_D25A),
                item(cmd::GROUP_FRIEND, Icon::Rows(bubble::ICON_FRIENDS), true, 0xFF8E_6BD9),
                item(cmd::SHOP, Icon::Rows(shop::ICON), true, 0xFFFF_D25A),
                item(cmd::SETTINGS, Icon::Rows(bubble::ICON_GEAR), true, 0xFF9A_A0A6),
            ]
            .into_iter()
            .filter(|i| i.id != cmd::SWEEP_POOP || !self.props.poops.is_empty())
            .filter(|i| i.id != cmd::LIGHT || self.sleepy)
            .filter(|i| i.id != cmd::TALK || p.human || self.net.lan.is_some())
            .filter(|i| i.id != cmd::GROUP_FRIEND || self.net.lan.as_ref().is_some_and(|l| l.me != 0 && l.members.len() > 1))
            .collect(),
            Some(cmd::GROUP_CARE) => {
                let can_pay = !p.human || p.needs.coins >= FOOD_PRICE;
                let mut v = vec![
                    item(cmd::FEED, Icon::Rows(props::BOWL_FULL), can_pay, busy(Activity::Feed, 0xFFF4_A259)),
                    item(cmd::BATH, Icon::Rows(bubble::ICON_BATH), true, busy(Activity::Bath, 0xFF5A_A9E6)),
                    item(cmd::BROOM, Icon::Rows(props::BROOM), true, 0xFFC8_9A5E),
                    item(cmd::SLEEP, Icon::Rows(bubble::ICON_BED), true, busy(Activity::Sleep, 0xFF9A_7BD0)),
                    item(cmd::PRAISE, Icon::Rows(bubble::ICON_STAR), true, 0xFFFF_B703),
                ];
                if p.human {
                    // Highlighted while at work; clicking again stops working.
                    v.push(item(cmd::WORK, Icon::Rows(props::LAPTOP), true, busy(Activity::Work, 0xFF4A_7BD0)));
                }
                v.push(back());
                v
            }
            Some(cmd::GROUP_PLAY) if p.human => vec![
                item(cmd::GROUP_EXERCISE, Icon::Rows(bubble::ICON_DUMBBELL), true, busy(Activity::Exercise, 0xFF7C_E38B)),
                item(cmd::GAMING, Icon::Rows(bubble::ICON_HANDHELD), true, busy(Activity::Gaming, 0xFFB7_7BE8)),
                item(cmd::GROUP_GAMES, Icon::Rows(bubble::ICON_PAD), true, 0xFFFF_7EB6),
                item(cmd::THROW_BALL, Icon::Rows(props::BALL), true, 0xFFF4_A259),
                follow(),
                item(cmd::BEAUTY, Icon::Rows(bubble::ICON_MIRROR), true, busy(Activity::Beauty, 0xFFFF_7EB6)),
                item(cmd::DANCE, Icon::Rows(party::ICON_NOTE), true, busy(Activity::Dance, 0xFFB4_5CFF)),
                item(cmd::GROUP_PUZZLE, Icon::Rows(bubble::ICON_PUZZLE), self.in_room(), if self.net.puzzle.is_some() { 0xFFFF_B703 } else { 0xFF5A_A9E6 }),
                item(net::LAN_DRAW, Icon::Rows(bubble::ICON_PENCIL), self.in_room(), if self.net.drawing() { 0xFFFF_B703 } else { 0xFFFF_8FAB }),
                item(cmd::GROUP_TRICKS, Icon::Rows(bubble::ICON_HAND), true, 0xFFF4_A259),
                back(),
            ],
            Some(cmd::GROUP_PLAY) => vec![
                item(cmd::TOY, Icon::Rows(&props::TOY[8..]), true, busy(Activity::Toy, 0xFFFF_7EB6)),
                item(cmd::THROW_BALL, Icon::Rows(props::BALL), true, 0xFFF4_A259),
                item(cmd::TOY_MOUSE, Icon::Rows(props::TOY_MOUSE), !p.human, 0xFF9A_A0A6),
                item(cmd::LASER, Icon::Rows(props::LASER_PEN), !p.human, 0xFFFF_4D6D),
                follow(),
                item(cmd::DANCE, Icon::Rows(party::ICON_NOTE), true, busy(Activity::Dance, 0xFFB4_5CFF)),
                item(cmd::GROUP_PUZZLE, Icon::Rows(bubble::ICON_PUZZLE), self.in_room(), if self.net.puzzle.is_some() { 0xFFFF_B703 } else { 0xFF5A_A9E6 }),
                item(net::LAN_DRAW, Icon::Rows(bubble::ICON_PENCIL), self.in_room(), if self.net.drawing() { 0xFFFF_B703 } else { 0xFFFF_8FAB }),
                item(cmd::GROUP_TRICKS, Icon::Rows(bubble::ICON_PAW), true, 0xFFF4_A259),
                back(),
            ],
            // Giant hand tricks only work in a room.
            Some(cmd::GROUP_TRICKS) => vec![
                item(cmd::COVER, Icon::Rows(if p.human { bubble::ICON_HAND } else { bubble::ICON_PAW }), room, 0xFFF4_A259),
                item(cmd::GROUP_GESTURES, Icon::Rows(bubble::ICON_PEACE), room, 0xFF7C_E38B),
                item(cmd::FOOT, Icon::Rows(bubble::ICON_FOOT), room, 0xFFFF_B703),
                item(cmd::FLOWERS, Icon::Rows(bubble::ICON_FLOWER), room, 0xFFFF_8FAB),
                item(cmd::THROW_POOP, Icon::Rows(props::POOP), true, 0xFFC8_9A5E),
                item(cmd::PUNCH, Icon::Rows(bubble::ICON_FIST), true, 0xFFE0_5A47),
                item(cmd::KICK, Icon::Rows(bubble::ICON_FOOT), true, 0xFF8A_6FD1),
                back(),
            ],
            Some(cmd::GROUP_GESTURES) => vec![
                item(cmd::HI, Icon::Rows(bubble::ICON_HI), true, 0xFF7C_E38B),
                item(cmd::FIST, Icon::Rows(bubble::ICON_FIST), true, 0xFFFF_4D6D),
                item(cmd::POINT, Icon::Rows(bubble::ICON_POINT), true, 0xFF5A_A9E6),
                item(cmd::SHUSH, Icon::Rows(bubble::ICON_SHUSH), true, 0xFF9A_7BD0),
                item(cmd::FLEX, Icon::Rows(bubble::ICON_FLEX), true, 0xFFF4_A259),
                item(cmd::YOU, Icon::Rows(bubble::ICON_YOU), true, 0xFF5A_A9E6),
                item(cmd::FINGER_HEART, Icon::Rows(bubble::ICON_SNAP), true, 0xFFFF_7EB6),
                item(cmd::OK_HAND, Icon::Rows(bubble::ICON_OK), true, 0xFF7C_E38B),
                item(cmd::THUMB_UP, Icon::Rows(bubble::ICON_LIKE), true, 0xFF4A_7BD0),
                item(cmd::THUMB_DOWN, Icon::Rows(bubble::ICON_DISLIKE), true, 0xFF9A_A0A6),
                item(cmd::BACK_HAND, Icon::Rows(bubble::ICON_BACKHAND), true, 0xFFFF_B703),
                item(cmd::BUMP, Icon::Rows(bubble::ICON_BUMP), true, 0xFFE0_5A47),
                item(cmd::HEART_HANDS, Icon::Rows(bubble::ICON_HEARTS), true, 0xFFFF_4D6D),
                item(cmd::PEACE, Icon::Rows(bubble::ICON_PEACE), true, 0xFFB7_7BE8),
            ]
            .into_iter()
            .chain(mods::current().gestures.iter().enumerate().map(|(i, g)| {
                let (w, h, px) = g.icon.clone();
                item(cmd::MODGEST0 + i as u32, Icon::Pixels(w, h, px), true, 0xFFFF_D25A)
            }))
            .chain([back()])
            .collect(),
            Some(cmd::GROUP_EXERCISE) => {
                let mut v: Vec<BubbleItem> = Exercise::ALL
                    .iter()
                    .enumerate()
                    .map(|(i, _)| item(cmd::EX0 + i as u32, Icon::Rows(bubble::ICON_EXERCISE[i]), true, 0xFF7C_E38B))
                    .collect();
                v.push(back());
                v
            }
            Some(cmd::GROUP_FRIEND) => {
                let mut v = self.friend_items();
                v.push(back());
                v
            }
            Some(cmd::GROUP_PUZZLE) => {
                let mut v = self.puzzle_items();
                v.push(back());
                v
            }
            Some(cmd::GROUP_EMOTE) => {
                let mut v: Vec<BubbleItem> = Emote::ALL
                    .iter()
                    .enumerate()
                    .map(|(i, e)| item(cmd::EMOTE0 + i as u32, Icon::Rows(scene::emote_rows(*e)), true, 0xFFFF_D25A))
                    .collect();
                v.push(back());
                v
            }
            Some(cmd::GROUP_CALM) => {
                const ICONS: [&[&str]; 6] = [bubble::ICON_PRAY, bubble::ICON_MEDITATE, bubble::ICON_MO, bubble::ICON_SUNRISE, bubble::ICON_SEA, bubble::ICON_NOEL];
                let on = self.calm.as_ref().map(|c| c.kind);
                let mut v: Vec<BubbleItem> = calm::CalmKind::ALL
                    .iter()
                    .zip(ICONS)
                    .enumerate()
                    .map(|(i, (k, icon))| item(cmd::CALM0 + i as u32, Icon::Rows(icon), true, if on == Some(*k) { 0xFFFF_B703 } else { 0xFF2E_B8A6 }))
                    .collect();
                v.push(back());
                v
            }
            Some(cmd::GROUP_GAMES) => vec![
                item(cmd::GAME_BADMINTON, Icon::Rows(games::ICON_RACKET), true, 0xFF7C_E38B),
                item(cmd::GAME_BLOCKS, Icon::Rows(games::ICON_BLOCKS), true, 0xFFB7_7BE8),
                item(cmd::GAME_SHOOTER, Icon::Rows(games::SHIP), true, 0xFF5A_A9E6),
                item(cmd::GAME_RUNNER, Icon::Rows(games::ICON_RUNNER), true, 0xFFFF_B703),
                back(),
            ],
            Some(_) => vec![
                item(cmd::SIT, mini(Key::Sit), true, 0xFF7C_E38B),
                item(cmd::LIE, mini(Key::Lie), true, 0xFF7C_E38B),
                item(cmd::SPRAWL, mini(Key::Sprawl), true, 0xFF7C_E38B),
                item(cmd::RUN, mini(Key::Run0), true, 0xFFFF_B703),
                item(cmd::PLEAD, mini(Key::Beg), true, 0xFFFF_7EB6),
                item(cmd::TURN_BACK, mini(Key::Back), true, 0xFF5A_A9E6),
                item(cmd::CORNER, mini(Key::Dangle0), true, 0xFF2E_B8A6),
                item(cmd::SLEEP, mini(Key::Sleep), true, 0xFF9A_7BD0),
                back(),
            ],
        }
    }

    fn open_bubble(&mut self) {
        if let Some(b) = &mut self.bubble {
            b.close();
            return;
        }
        self.pet.attend();
        self.show_bubble_level(None);
    }

    /// Replaces the open bubble menu (if any) with the given level, popping it out fresh.
    fn show_bubble_level(&mut self, group: Option<u32>) {
        self.bubble = None;
        let center = (self.pet.x, self.pet.y - self.pet.body_h() / 2.0);
        let area = self
            .world
            .monitor_at(center.0 as i32, center.1 as i32)
            .map(|m| m.work)
            .unwrap_or(self.world.virt);
        let k = self.win.dpi_scale();
        let items = self.bubble_items(group);
        let n = &self.pet.needs;
        let stat = |value: f32, color: u32, icon| bubble::Stat { value: value / 100.0, color, icon };
        let stats = vec![
            stat(100.0 - n.hunger, 0xFFF4_A259, bubble::STAT_FOOD),
            stat(100.0 - n.dirt, 0xFF5A_A9E6, bubble::STAT_CLEAN),
            stat(n.mood, 0xFFFF_7EB6, bubble::STAT_MOOD),
            stat(self.pet.brain.affection, 0xFFFF_4D6D, bubble::STAT_LOVE),
        ];
        let (bw, bh) = self.ch.body_px();
        let bar = match group {
            None => Some(self.lan_bar()),
            Some(cmd::GROUP_FRIEND) => self.friend_bar(),
            _ => None,
        };
        let mut menu = BubbleMenu::open(items, stats, bar, center, (bw, bh), area, k);
        menu.set_tips(|id| self.bubble_tip(id));
        self.bubble = Some(menu);
    }

    /// Tooltip of a bubble or bar button: what clicking it does.
    fn bubble_tip(&self, id: u32) -> String {
        const EXERCISES: [&str; 8] = ["Tập yoga", "Chạy bộ", "Nhảy dây", "Nâng tạ", "Squat", "Giãn cơ", "Nhảy aerobic", "Đạp xe"];
        let human = self.pet.human;
        if matches!(id, cmd::COVER | cmd::GROUP_GESTURES | cmd::FOOT | cmd::FLOWERS) && self.net.lan.is_none() {
            return "Tay to chỉ dùng được khi đã vào phòng".into();
        }
        let s = match id {
            cmd::GROUP_CARE => "Chăm sóc: cho ăn, tắm, dọn dẹp, đi ngủ",
            cmd::TOY if self.game.is_some() => "Dừng trò chơi đang chơi",
            cmd::TOY => "Chơi với đồ chơi",
            cmd::GROUP_PLAY => "Vui chơi",
            cmd::TALK => "Trò chuyện, gõ tin nhắn",
            cmd::LIGHT if self.lit => "Tắt đèn cho đi ngủ",
            cmd::LIGHT => "Bật đèn gọi dậy",
            cmd::MOVIE => "Xem phim, dán link YouTube vào ô bên dưới",
            cmd::GROUP_POSE => "Tư thế: ngồi, nằm, chạy, quay lưng, ngủ",
            cmd::GROUP_CALM => "Thư giãn: cầu nguyện, ngồi thiền, gõ mõ, ngắm bình minh, ngắm biển, đu quay noel",
            c @ cmd::CALM0..=cmd::CALM_LAST => {
                let Some(kind) = calm::CalmKind::from_code((c - cmd::CALM0) as u8) else { return String::new() };
                if self.calm.as_ref().is_some_and(|cl| cl.kind == kind) {
                    return format!("Kết thúc {}", kind.name().to_lowercase());
                }
                if self.net.lan.as_ref().is_some_and(|l| l.me != 0 && l.members.len() > 1) {
                    return format!("{}, rủ cả phòng cùng vào", kind.name());
                }
                return kind.name().to_string();
            }
            cmd::GROUP_EMOTE => "Biểu cảm",
            cmd::GROUP_FRIEND => "Tương tác với pet của bạn trong phòng",
            cmd::GROUP_PUZZLE if !self.in_room() => "Ghép hình chỉ chơi được khi đã vào phòng",
            cmd::GROUP_PUZZLE => "Ghép hình cùng cả phòng",
            net::LAN_DRAW if !self.in_room() => "Vẽ lên màn hình chỉ dùng được khi đã vào phòng",
            net::LAN_DRAW if self.net.drawing() => "Cất bút vẽ",
            net::LAN_DRAW => "Vẽ lên màn hình, cả phòng cùng thấy",
            cmd::SHOP => "Cửa hàng",
            cmd::SETTINGS => "Cài đặt",
            cmd::FEED if human => return format!("Cho ăn, tốn {} xu", needs::FOOD_PRICE),
            cmd::FEED => "Cho ăn",
            cmd::BATH => "Tắm rửa",
            cmd::BROOM => "Quét dọn",
            cmd::NAME_OK => return "Giữ tên này".into(),
            cmd::NAME_DICE => return "Gợi ý tên khác".into(),
            cmd::SWEEP_POOP => return format!("Dọn {} bãi phân trên màn hình", self.props.poops.len()),
            cmd::SLEEP => "Đi ngủ",
            cmd::PRAISE => "Khen pet",
            cmd::WORK => "Làm việc kiếm xu, bấm lần nữa để nghỉ",
            cmd::GROUP_EXERCISE => "Tập thể dục",
            cmd::GAMING => "Pet tự chơi game trên máy cầm tay",
            cmd::GROUP_GAMES => "Trò chơi: cầu lông, xếp gạch, bắn máy bay, chạy",
            cmd::THROW_BALL => "Ném bóng cho pet nhặt",
            cmd::DANCE if self.pet.activity == Activity::Dance => "Thôi nhảy",
            cmd::DANCE => "Nhảy múa, có nhạc thì nhảy theo nhạc",
            cmd::BEAUTY => "Làm đẹp",
            cmd::GROUP_TRICKS => "Trò nghịch và cử chỉ",
            cmd::TOY_MOUSE => "Thả chuột đồ chơi",
            cmd::LASER => "Chiếu đèn laser",
            cmd::FOLLOW if self.cfg.follow => "Thôi với theo chuột",
            cmd::FOLLOW => "Với theo chuột",
            cmd::COVER => "Che màn hình bằng tay to",
            cmd::GROUP_GESTURES => "Cử chỉ tay to",
            cmd::FOOT => "Giơ chân to",
            cmd::FLOWERS => "Tặng bó hoa",
            cmd::THROW_POOP => "Ném phân lên màn hình",
            cmd::PUNCH => "Đấm",
            cmd::KICK => "Đá",
            cmd::HI => "Chào",
            cmd::FIST => "Nắm đấm",
            cmd::POINT => "Chỉ tay",
            cmd::SHUSH => "Suỵt",
            cmd::FLEX => "Khoe cơ",
            cmd::YOU => "Chỉ vào bạn",
            cmd::FINGER_HEART => "Bắn tim",
            cmd::OK_HAND => "OK",
            cmd::THUMB_UP => "Like",
            cmd::THUMB_DOWN => "Dislike",
            cmd::BACK_HAND => "Vẫy mu bàn tay",
            cmd::BUMP => "Đấm tới",
            cmd::HEART_HANDS => "Tim hai tay",
            cmd::PEACE => "Chữ V",
            cmd::GAME_BADMINTON => "Cầu lông",
            cmd::GAME_BLOCKS => "Xếp gạch",
            cmd::GAME_SHOOTER => "Bắn máy bay",
            cmd::GAME_RUNNER => "Chạy vượt chướng ngại",
            cmd::SIT => "Ngồi",
            cmd::LIE => "Nằm",
            cmd::SPRAWL => "Nằm dài",
            cmd::RUN => "Chạy",
            cmd::PLEAD => "Năn nỉ",
            cmd::TURN_BACK => "Quay lưng",
            cmd::CORNER => "Ngồi góc",
            cmd::BACK => "Quay lại",
            c @ cmd::EX0..=cmd::EX_LAST => EXERCISES.get((c - cmd::EX0) as usize).copied().unwrap_or(""),
            c @ cmd::EMOTE0..=cmd::EMOTE_LAST => Emote::ALL.get((c - cmd::EMOTE0) as usize).map_or("", |e| e.name()),
            c @ cmd::MODGEST0..=cmd::MODGEST_LAST => mods::current().gestures.get((c - cmd::MODGEST0) as usize).map_or("", |g| g.name),
            _ => return self.net_tip(id),
        };
        s.to_string()
    }

    /// Runs a pet action chosen from the bubble menu or the tray menu.
    fn act(&mut self, id: u32) {
        if let cmd::PUNCH | cmd::KICK = id {
            self.hand_act(if id == cmd::PUNCH { control::HandAct::Punch } else { control::HandAct::Kick });
            return;
        }
        let (props, mis) = (&mut self.props, &mut self.mis);
        let toggle = |pet: &mut Pet, a: Activity, props: &mut Props, mis: &mut Mischief| {
            if pet.activity == a {
                pet.end_activity(props, mis);
            } else {
                pet.start_activity(a, props, mis);
            }
        };
        match id {
            cmd::FEED => {
                self.pet.feed(props, mis, win::cursor(), &self.world);
            }
            cmd::BATH => self.pet.bathe(props, mis),
            cmd::WORK => toggle(&mut self.pet, Activity::Work, props, mis),
            cmd::LIGHT => self.set_light(!self.lit),
            cmd::GAMING => toggle(&mut self.pet, Activity::Gaming, props, mis),
            cmd::SLEEP => {
                if self.pet.activity == Activity::Sleep {
                    self.set_light(true);
                } else {
                    self.lit = false;
                    self.pet.start_activity(Activity::Sleep, props, mis);
                }
            }
            c @ cmd::EX0..=cmd::EX_LAST => {
                let i = (c - cmd::EX0) as usize % Exercise::ALL.len();
                self.pet.noticed();
                self.pet.start_exercise(Exercise::ALL[i], props, mis);
            }
            cmd::EX_RANDOM => {
                let i = (self.rng.next_u64() % Exercise::ALL.len() as u64) as usize;
                self.pet.noticed();
                self.pet.start_exercise(Exercise::ALL[i], props, mis);
            }
            cmd::THROW_BALL => self.pet.throw_ball(win::cursor(), props, mis, &mut self.rng),
            cmd::DANCE if self.pet.activity == Activity::Dance => self.pet.end_activity(props, mis),
            cmd::DANCE => self.pet.start_dance(props, mis, &mut self.rng),
            cmd::COVER => self.pet.want_stunt(pet::Stunt::Cover, props, mis),
            cmd::FLOWERS => self.pet.want_stunt(pet::Stunt::Flowers, props, mis),
            cmd::THROW_POOP => self.pet.want_stunt(pet::Stunt::Throw, props, mis),
            cmd::HI => self.pet.want_stunt(pet::Stunt::Hi, props, mis),
            c @ cmd::MODGEST0..=cmd::MODGEST_LAST => {
                self.mod_gesture = Some(((c - cmd::MODGEST0) as usize, self.now()));
                self.pet.want_stunt(pet::Stunt::Hi, &mut self.props, &mut self.mis);
            }
            cmd::FIST => self.pet.want_stunt(pet::Stunt::Fist, props, mis),
            cmd::POINT => self.pet.want_stunt(pet::Stunt::Point, props, mis),
            cmd::SHUSH => self.pet.want_stunt(pet::Stunt::Shush, props, mis),
            cmd::FOOT => self.pet.want_stunt(pet::Stunt::Foot, props, mis),
            cmd::FLEX => self.pet.want_stunt(pet::Stunt::Flex, props, mis),
            cmd::YOU => self.pet.want_stunt(pet::Stunt::You, props, mis),
            cmd::FINGER_HEART => self.pet.want_stunt(pet::Stunt::FingerHeart, props, mis),
            cmd::OK_HAND => self.pet.want_stunt(pet::Stunt::Ok, props, mis),
            cmd::THUMB_UP => self.pet.want_stunt(pet::Stunt::ThumbUp, props, mis),
            cmd::THUMB_DOWN => self.pet.want_stunt(pet::Stunt::ThumbDown, props, mis),
            cmd::BACK_HAND => self.pet.want_stunt(pet::Stunt::Back, props, mis),
            cmd::BUMP => self.pet.want_stunt(pet::Stunt::Bump, props, mis),
            cmd::HEART_HANDS => self.pet.want_stunt(pet::Stunt::Heart, props, mis),
            cmd::PEACE => self.pet.want_stunt(pet::Stunt::Peace, props, mis),
            cmd::BEAUTY => {
                if self.pet.activity == Activity::Beauty {
                    self.pet.end_activity(props, mis);
                } else {
                    self.pet.start_beauty(props, mis);
                }
            }
            cmd::MOVIE => {
                self.movie_ask = true;
                self.net.chat_to = None;
                self.net.nick_for = None;
                self.speech.open_input();
                self.pet_says("Dán link video YouTube hoặc TikTok rồi bấm Enter, mình mở rạp phim cho!".into());
            }
            cmd::TALK if self.pet.human || self.net.lan.is_some() => {
                if !self.speech.pet_talking() && self.net.lan.is_none() {
                    let line = self.talker.line(Topic::Greet, &mut self.rng);
                    self.pet_says(line);
                }
                self.speech.open_input();
            }
            cmd::PRAISE => {
                self.pet.praised(props, mis, &mut self.rng);
                let line = self.talker.line(Topic::Shy, &mut self.rng);
                self.pet_says(line);
            }
            cmd::DRESS => self.change_outfit(),
            cmd::PROFILE => self.open_tab(tabs::Tab::Profile),
            cmd::GAME_BADMINTON => self.start_game(GameKind::Badminton),
            cmd::GAME_BLOCKS => self.start_game(GameKind::Blocks),
            cmd::GAME_SHOOTER => self.start_game(GameKind::Shooter),
            cmd::GAME_RUNNER => self.start_game(GameKind::Runner),
            cmd::TOY if self.game.is_some() => self.stop_game(),
            cmd::TOY_MOUSE => {
                // A toy mouse (or the animal's own toy) comes out to play with.
                self.pet.noticed();
                props.ball = None;
                self.pet.start_ball(props::BallKind::Mouse, props, mis);
            }
            cmd::SWEEP_POOP => {
                if !props.poops.is_empty() {
                    props.poops.clear();
                    self.sound.play(Sfx::Sweep);
                    self.pet.poop_binned(&mut self.rng);
                }
            }
            cmd::BROOM => {
                // The broom comes out next to the cursor: pick it up and sweep.
                if props.broom.is_some() {
                    props.put_broom_away();
                } else {
                    let c = win::cursor();
                    props.broom = Some(props::Broom { pos: (c.0 + 40.0, c.1), vy: 0.0, resting: false, held: false, tilt: props::Tilt::default(), auto: false });
                    props.settle_broom(&self.world);
                }
            }
            cmd::LASER => {
                // Out comes the laser pointer, next to the cursor: pick it up to aim the dot.
                if props.laser.is_some() {
                    props.laser = None;
                    self.laser_game = None;
                } else {
                    let c = win::cursor();
                    props.spawn_laser((c.0 + 40.0, c.1), &self.world);
                }
            }
            cmd::TOY => {
                if self.pet.activity == Activity::Toy {
                    self.pet.end_activity(props, mis);
                } else {
                    self.pet.start_activity(Activity::Toy, props, mis);
                    props.spawn_toy(win::cursor());
                }
            }
            cmd::BALL => {
                if self.pet.activity == Activity::Ball {
                    self.pet.end_activity(props, mis);
                }
            }
            cmd::GROUP_FRIEND => {
                if self.pick_friend() {
                    self.show_bubble_level(Some(id));
                }
            }
            c @ cmd::CALM0..=cmd::CALM_LAST => {
                if let Some(kind) = calm::CalmKind::from_code((c - cmd::CALM0) as u8) {
                    if self.calm.as_ref().is_some_and(|cl| cl.kind == kind) {
                        self.end_calm();
                    } else {
                        self.start_calm(kind, None);
                    }
                }
            }
            cmd::GROUP_CARE | cmd::GROUP_CALM | cmd::GROUP_EMOTE | cmd::GROUP_POSE | cmd::GROUP_GAMES | cmd::GROUP_PLAY | cmd::GROUP_EXERCISE | cmd::GROUP_TRICKS | cmd::GROUP_GESTURES | cmd::GROUP_PUZZLE => {
                self.show_bubble_level(Some(id))
            }
            cmd::BACK => self.show_bubble_level(None),
            cmd::SIT => self.pet.command_pose(Mode::Sit, props, mis),
            cmd::LIE => self.pet.command_pose(Mode::Lie, props, mis),
            cmd::SPRAWL => self.pet.command_hold(Key::Sprawl, props, mis),
            cmd::PLEAD => self.pet.command_hold(Key::Beg, props, mis),
            cmd::TURN_BACK => self.pet.command_hold(Key::Back, props, mis),
            cmd::RUN => self.pet.command_run(props, mis),
            cmd::CORNER => self.pet.command_corner(props, mis),
            cmd::SETTINGS => self.settings_menu(),
            cmd::SHOP => self.open_tab(tabs::Tab::Shop),
            c @ cmd::LAN0..=net::LAN_LAST => self.lan_command(c),
            c @ cmd::EMOTE0..=cmd::EMOTE_LAST => {
                if let Some(e) = Emote::from_index((c - cmd::EMOTE0) as usize) {
                    self.emote_chosen(e);
                }
            }
            _ => self.setting(id),
        }
        let ordered = matches!(id, cmd::WORK | cmd::GAMING | cmd::SLEEP | cmd::BEAUTY | cmd::EX_RANDOM | cmd::SIT | cmd::LIE | cmd::SPRAWL | cmd::PLEAD | cmd::TURN_BACK | cmd::CORNER)
            || (cmd::EX0..=cmd::EX_LAST).contains(&id);
        if ordered {
            self.pet.obey();
        }
    }

    fn settings_items(&self) -> Vec<Item<'static>> {
        let s = self.cfg.size;
        let custom = self.cfg.character.is_some();
        let busy = self.importing.is_some() || self.importing_sheet.is_some();
        let person = is_builtin_person(&self.cfg);
        let photo = custom && !person;
        let vol = self.cfg.volume;
        let sound = vec![
            Item::Cmd(cmd::SOUND_TOGGLE, "Bật âm thanh", self.cfg.sound),
            Item::Sep,
            Item::Cmd(cmd::VOL0, "Nhỏ", vol <= 25),
            Item::Cmd(cmd::VOL0 + 1, "Vừa", vol > 25 && vol <= 50),
            Item::Cmd(cmd::VOL0 + 2, "To", vol > 50 && vol <= 75),
            Item::Cmd(cmd::VOL0 + 3, "Rất to", vol > 75),
        ];
        let mut sound = sound;
        sound.extend(self.music_items());
        if self.is_parrot() {
            sound.extend([Item::Sep, Item::Cmd(cmd::MIC_TOGGLE, "Vẹt nhại tiếng", self.cfg.mic == Some(true))]);
        }
        let c = &self.cfg;
        let talk = ["Tắt", "Ít", "Vừa", "Nhiều"]
            .iter()
            .enumerate()
            .map(|(i, t)| Item::Cmd(cmd::TALK0 + i as u32, t, c.talk == i as u32))
            .collect();
        let auto = ["Ít", "Vừa", "Nhiều"]
            .iter()
            .enumerate()
            .map(|(i, t)| Item::Cmd(cmd::AUTO0 + i as u32, t, c.autonomy == i as u32))
            .collect();
        let sad = ["Tắt", "Chỉ buồn", "Buồn và có thể khóc"]
            .iter()
            .enumerate()
            .map(|(i, t)| Item::Cmd(cmd::SAD0 + i as u32, t, c.sadness == i as u32))
            .collect();
        let mut sleep = vec![Item::Cmd(cmd::SLEEP_OFF, "Chỉ ngủ khi mệt", c.sleep_hour.is_none())];
        for (i, (h, t)) in [(21, "Ngủ lúc 21 giờ"), (22, "Ngủ lúc 22 giờ"), (23, "Ngủ lúc 23 giờ"), (0, "Ngủ lúc 0 giờ")].iter().enumerate() {
            sleep.push(Item::Cmd(cmd::SLEEP0 + i as u32, t, c.sleep_hour == Some(*h)));
        }
        sleep.push(Item::Sep);
        for (i, (h, t)) in [(6, "Thức lúc 6 giờ"), (7, "Thức lúc 7 giờ"), (8, "Thức lúc 8 giờ"), (9, "Thức lúc 9 giờ")].iter().enumerate() {
            sleep.push(Item::Cmd(cmd::WAKE0 + i as u32, t, c.wake_hour == *h));
        }
        let sizes = vec![Item::Cmd(cmd::SIZE0, "Nhỏ", s == 0), Item::Cmd(cmd::SIZE0 + 1, "Vừa", s == 1), Item::Cmd(cmd::SIZE0 + 2, "Lớn", s == 2)];
        let mods = mods::current();
        let modded = (!custom || person) && self.cfg.mod_char.as_deref().is_some_and(|k| mods.char(k).is_some());
        let mut pets: Vec<Item<'static>> = Species::ALL.iter().enumerate().map(|(i, sp)| Item::Cmd(cmd::SPECIES0 + i as u32, sp.name(), !custom && !modded && !self.cfg.tank_pet && self.cfg.species == *sp)).collect();
        if !mods.chars.is_empty() {
            pets.push(Item::Sep);
            pets.extend(mods.chars.iter().enumerate().map(|(i, m)| Item::Cmd(cmd::MODCHAR0 + i as u32, m.name, modded && self.cfg.mod_char.as_deref() == Some(m.key.as_str()))));
        }
        let mut look = vec![
            Item::Cmd(cmd::PROFILE, "Hồ sơ pet", false),
            Item::Sep,
            Item::Sub("Thú cưng", pets),
            Item::Cmd(cmd::DEFAULT_PERSON, "Người", person && !modded && !self.cfg.tank_pet),
            Item::Cmd(cmd::TANK_PET, "Bể cá", self.cfg.tank_pet),
            Item::Cmd(cmd::IMPORT, if busy { "Đang dựng nhân vật" } else { "Tạo nhân vật từ ảnh" }, photo && !self.cfg.tank_pet),
        ];
        if photo && !self.cfg.tank_pet {
            look.extend([
                Item::Sep,
                Item::Cmd(cmd::STYLE_PIXEL, "Kiểu pixel", self.cfg.style == Style::Pixel),
                Item::Cmd(cmd::STYLE_DETAIL, "Kiểu chi tiết", self.cfg.style == Style::Detail),
                Item::Cmd(cmd::KIND_ANIMAL, "Ảnh là thú cưng", !self.cfg.human),
                Item::Cmd(cmd::KIND_HUMAN, "Ảnh là người", self.cfg.human),
            ]);
        }
        if self.cfg.skeleton {
            look.push(Item::Cmd(cmd::SKELETON, "Bộ xương", true));
        }
        if !self.cfg.tank_pet {
            look.extend([Item::Sep, Item::Sub("Kích cỡ", sizes), Item::Cmd(cmd::VIEW_3D, "Hiển thị 3D", self.cfg.three_d)]);
        }
        let outfit = vec![
            Item::Cmd(cmd::SHOP, "Cửa hàng", false),
            Item::Cmd(cmd::DRESS, "Thay đồ ngẫu nhiên", false),
            Item::Cmd(cmd::AUTO_OUTFIT, "Tự thay trang phục", c.auto_outfit),
        ];
        let friend = {
            let mut v = vec![Item::Cmd(cmd::FRIEND_NONE, "Không có", self.cfg.friend.is_none())];
            v.extend(Species::ALL.iter().enumerate().map(|(i, sp)| Item::Cmd(cmd::FRIEND0 + i as u32, sp.name(), self.cfg.friend == Some(Companion::Animal(*sp)))));
            let person = |f: bool, ph: bool| matches!(&self.cfg.friend, Some(Companion::Person { female, photo, .. }) if *female == f && photo.is_some() == ph);
            v.extend([
                Item::Sep,
                Item::Cmd(cmd::FRIEND_MAN, "Người nam", person(false, false)),
                Item::Cmd(cmd::FRIEND_WOMAN, "Người nữ", person(true, false)),
                Item::Cmd(cmd::FRIEND_PHOTO_MAN, "Người nam từ ảnh", person(false, true)),
                Item::Cmd(cmd::FRIEND_PHOTO_WOMAN, "Người nữ từ ảnh", person(true, true)),
            ]);
            v.push(Item::Sep);
            if !self.cfg.tank_pet {
                v.push(Item::Cmd(aquarium::TOGGLE, "Bể cá", self.tank.on));
            }
            v.push(Item::Cmd(farm::TOGGLE, self.farms[0].title(), self.farms[0].on));
            v.push(Item::Cmd(farm::HERD_TOGGLE, self.farms[1].title(), self.farms[1].on));
            v
        };
        let habits = vec![
            Item::Sub("Trò chuyện", talk),
            Item::Sub("Tự sinh hoạt", auto),
            Item::Sub("Buồn khi bị bỏ mặc", sad),
            Item::Sub("Giờ ngủ", sleep),
            Item::Cmd(cmd::MORTAL, "Có thể chết", c.mortal),
        ];
        let roam = vec![
            Item::Cmd(cmd::ROAM, "Đi khắp màn hình", self.cfg.roam),
            Item::Cmd(cmd::CHASE, "Đuổi theo chuột", self.cfg.chase),
            Item::Cmd(cmd::FOLLOW, "Tay với theo chuột", self.cfg.follow),
            Item::Cmd(cmd::STEAL, "Nghịch con trỏ chuột", self.cfg.steal),
            Item::Cmd(cmd::MISCHIEF_TOGGLE, "Nghịch cửa sổ app", self.cfg.mischief),
            Item::Cmd(cmd::NIGHT_TOGGLE, "Làm tối màn hình khi ngủ", self.cfg.night),
        ];
        let mut sound = sound;
        sound.extend([Item::Sep, Item::Cmd(cmd::VOICE, "Giọng của pet", false)]);
        let mut mod_items: Vec<Item<'static>> = mods.list.iter().enumerate().map(|(i, m)| Item::Cmd(cmd::MOD_TOGGLE0 + i as u32, m.name, m.on)).collect();
        if mod_items.is_empty() {
            mod_items.push(Item::Info("Chưa có mod nào".into()));
        }
        mod_items.extend(mods.errors.iter().map(|e| Item::Info(e.clone())));
        mod_items.extend([Item::Sep, Item::Cmd(cmd::MOD_EDIT, "Chỉnh ảnh mod", false), Item::Cmd(cmd::MOD_RELOAD, "Nạp lại mod", false), Item::Cmd(cmd::MOD_OPEN, "Mở thư mục mod", false)]);
        let app = vec![
            Item::Sub("Cập nhật", self.update_items()),
            Item::Cmd(cmd::AUTOSTART, if cfg!(windows) { "Khởi động cùng Windows" } else { "Khởi động cùng máy" }, self.cfg.autostart),
            Item::Cmd(cmd::ABOUT, "Giới thiệu", false),
        ];
        if self.cfg.tank_pet {
            return vec![
                Item::Cmd(cmd::SUMMON, "Gọi bể cá tới đây", false),
                Item::Sep,
                Item::Sub("Nhân vật", look),
                Item::Sub("Bạn đồng hành", friend),
                Item::Sub("Âm thanh", sound),
                Item::Sep,
                Item::Sub("Ứng dụng", app),
                Item::Cmd(cmd::EXIT, "Thoát", false),
            ];
        }
        let mut v = vec![
            Item::Cmd(cmd::SUMMON, "Gọi pet tới đây", false),
            Item::Sep,
            Item::Sub("Nhân vật", look),
            Item::Sub("Trang phục", outfit),
            Item::Sub("Bạn đồng hành", friend),
            Item::Sep,
            Item::Sub("Thói quen", habits),
            Item::Sub("Di chuyển và nghịch ngợm", roam),
            Item::Sub("Đồ của pet", vec![
                Item::Cmd(cmd::HOME_TOGGLE, home::Piece::Home.name(self.pet.species), self.cfg.home_on),
                Item::Cmd(cmd::GYM_TOGGLE, home::Piece::Gym.name(self.pet.species), self.cfg.gym_on),
            ]),
            Item::Sub("Âm thanh", sound),
            Item::Sep,
            Item::Sub("Mod", mod_items),
            Item::Sub("Ứng dụng", app),
            Item::Cmd(cmd::EXIT, "Thoát", false),
        ];
        if self.cfg.human {
            v.retain(|i| !matches!(i, Item::Sub("Đồ của pet", _)));
        }
        v
    }

    fn settings_menu(&mut self) {
        let mut items = if self.cfg.no_pet() { Vec::new() } else { vec![Item::Sub("Chơi qua mạng", self.lan_items()), Item::Sep] };
        let mut all = self.settings_items();
        if self.cfg.dead {
            // Only what still means something while the pet rests in its grave.
            all.retain(|i| matches!(i, Item::Sep | Item::Cmd(cmd::EXIT, ..) | Item::Sub("Bạn đồng hành" | "Âm thanh" | "Mod" | "Ứng dụng", _)));
            all.dedup_by(|a, b| matches!((a, b), (Item::Sep, Item::Sep)));
            if matches!(all.first(), Some(Item::Sep)) {
                all.remove(0);
            }
        }
        items.extend(all);
        let id = win::popup_menu(self.win.hwnd, &items);
        if (cmd::LAN0..=net::LAN_LAST).contains(&id) {
            self.lan_command(id);
        } else {
            self.setting(id);
        }
    }

    fn tray_menu(&mut self) {
        if let Some(b) = &mut self.bubble {
            b.close();
        }
        if self.cfg.dead {
            let items = vec![
                Item::Info(format!("{} đã mất", self.cfg.name)),
                Item::Cmd(cmd::GRAVE, "Chăm sóc mộ", false),
                Item::Cmd(cmd::TANK, "Bể cá", self.tank.on),
                Item::Cmd(cmd::FARM, self.farms[0].title(), self.farms[0].on),
                Item::Cmd(cmd::RANCH, self.farms[1].title(), self.farms[1].on),
                Item::Sub("Cập nhật", self.update_items()),
                Item::Cmd(cmd::SOUND_TOGGLE, "Bật âm thanh", self.cfg.sound),
                Item::Cmd(cmd::EXIT, "Thoát", false),
            ];
            let id = win::popup_menu(self.win.hwnd, &items);
            self.setting(id);
            return;
        }
        if self.cfg.tank_pet {
            let mut items = vec![Item::Info(format!("{} - bể cá", self.cfg.name)), Item::Cmd(cmd::TANK, "Chăm sóc bể cá", false)];
            if self.farms[0].on {
                items.push(Item::Cmd(cmd::FARM, "Chăm sóc chuồng gà vịt", false));
            }
            if self.farms[1].on {
                items.push(Item::Cmd(cmd::RANCH, "Chăm sóc chuồng gia súc", false));
            }
            items.extend(self.settings_items());
            let id = win::popup_menu(self.win.hwnd, &items);
            self.setting(id);
            return;
        }
        let human = self.pet.human;
        let a = self.pet.activity;
        let mut items = vec![
            Item::Info(format!("{} - {}", self.cfg.name, if self.pet.human { if self.cfg.female { "nữ" } else { "nam" } } else { "thú cưng" })),
            Item::Info(self.status_text()),
            Item::Info(format!("Tính cách: {} · Trạng thái: {}", self.pet.brain.personality.name(), state_name(self.pet.state()))),
            Item::Sep,
            Item::Cmd(cmd::FEED, "Cho ăn", a == Activity::Feed),
            Item::Cmd(cmd::BATH, "Tắm", a == Activity::Bath),
            Item::Cmd(cmd::SLEEP, "Đi ngủ", a == Activity::Sleep),
        ];
        if human {
            items.extend([
                Item::Cmd(cmd::TALK, "Trò chuyện", false),
                Item::Cmd(cmd::BEAUTY, if self.cfg.female { "Làm đẹp" } else { "Chỉnh trang" }, a == Activity::Beauty),
                Item::Cmd(cmd::WORK, "Đi làm", a == Activity::Work),
                Item::Cmd(cmd::EX_RANDOM, "Tập thể dục", a == Activity::Exercise),
                Item::Cmd(cmd::GAMING, "Chơi game", a == Activity::Gaming),
            ]);
        } else {
            items.push(Item::Cmd(cmd::TOY, "Chơi cuộn len", a == Activity::Toy));
        }
        items.extend([
            Item::Cmd(cmd::THROW_BALL, "Ném bóng", false),
            Item::Sub("Biểu cảm", emote_items()),
        ]);
        let gestures = mods::current().gestures.iter().enumerate().map(|(i, g)| Item::Cmd(cmd::MODGEST0 + i as u32, g.name, false)).collect::<Vec<_>>();
        if !gestures.is_empty() {
            items.push(Item::Sub("Cử chỉ mod", gestures));
        }
        items.extend([
            Item::Sub("Chơi qua mạng", self.lan_items()),
            Item::Sep,
            Item::Sub("Cài đặt", self.settings_items()),
            Item::Cmd(cmd::ABOUT, "Giới thiệu", false),
        ]);
        let id = win::popup_menu(self.win.hwnd, &items);
        if id != 0 {
            self.act(id);
        }
    }

    fn setting(&mut self, id: u32) {
        if self.place_command(id) {
            return;
        }
        match id {
            cmd::TANK if !self.tank.on => {
                self.place_command(aquarium::TOGGLE);
            }
            cmd::TANK_PET if !self.cfg.tank_pet => {
                self.cfg.tank_pet = true;
                self.reload_character();
                self.save();
            }
            cmd::TANK => self.tank_bubble(aquarium::LEVEL0),
            cmd::FARM | cmd::RANCH => {
                let i = (id == cmd::RANCH) as usize;
                if self.farms[i].on {
                    self.farm_bubble(self.farms[i].level0());
                } else {
                    self.place_command([farm::TOGGLE, farm::HERD_TOGGLE][i]);
                }
            }
            cmd::GRAVE => {
                self.graves.select_ours();
                self.grave_bubble();
            }
            cmd::HOME_TOGGLE => {
                self.cfg.home_on = !self.cfg.home_on;
                self.sync_furniture();
                self.save();
            }
            cmd::DANCE_TOGGLE | cmd::BEAMS | cmd::DISCO => self.music_setting(id),
            cmd::MIC_TOGGLE => {
                self.cfg.mic = Some(self.cfg.mic != Some(true));
                self.mic_warned = false;
                self.sync_ear();
                self.save();
            }
            cmd::GYM_TOGGLE => {
                self.cfg.gym_on = !self.cfg.gym_on;
                self.sync_furniture();
                self.save();
            }
            cmd::MORTAL => {
                self.cfg.mortal = !self.cfg.mortal;
                self.cfg.starve = 0.0;
                self.save();
            }
            cmd::SKELETON => {
                self.cfg.skeleton = false;
                self.save();
                self.reload_character();
            }
            cmd::SUMMON => self.summon_to_cursor(),
            cmd::CHASE => {
                self.cfg.chase = !self.cfg.chase;
                self.pet.chase_enabled = self.cfg.chase;
                self.save();
            }
            cmd::FOLLOW => {
                self.cfg.follow = !self.cfg.follow;
                self.pet.follow_cursor = self.cfg.follow;
                self.save();
            }
            cmd::STEAL => {
                self.cfg.steal = !self.cfg.steal;
                self.pet.steal_enabled = self.cfg.steal;
                self.save();
            }
            cmd::MISCHIEF_TOGGLE => {
                self.cfg.mischief = !self.cfg.mischief;
                self.pet.mischief_enabled = self.cfg.mischief;
                if !self.cfg.mischief {
                    self.mis.clear();
                }
                self.save();
            }
            cmd::NIGHT_TOGGLE => {
                self.cfg.night = !self.cfg.night;
                self.save();
            }
            cmd::PROFILE => self.open_tab(tabs::Tab::Profile),
            cmd::SHOP => self.open_tab(tabs::Tab::Shop),
            cmd::VOICE => self.open_tab(tabs::Tab::Sound),
            cmd::ROAM => {
                self.cfg.roam = !self.cfg.roam;
                self.save();
            }
            cmd::ABOUT => self.open_tab(tabs::Tab::Donate),
            cmd::DRESS => self.change_outfit(),
            cmd::VIEW_3D => {
                self.cfg.three_d = !self.cfg.three_d;
                self.reload_character();
                self.save();
            }
            cmd::AUTO_OUTFIT => {
                self.cfg.auto_outfit = !self.cfg.auto_outfit;
                self.pet.auto_outfit = self.cfg.auto_outfit;
                self.save();
            }
            cmd::AUTOSTART => {
                self.cfg.autostart = !self.cfg.autostart;
                if !second_copy() {
                    win::set_autostart(self.cfg.autostart);
                }
                self.save();
            }
            c @ cmd::TALK0..=cmd::TALK_LAST => {
                self.cfg.talk = c - cmd::TALK0;
                self.save();
            }
            c @ cmd::AUTO0..=cmd::AUTO_LAST => {
                self.cfg.autonomy = c - cmd::AUTO0;
                self.pet.autonomy = self.cfg.autonomy;
                self.save();
            }
            c @ cmd::SAD0..=cmd::SAD_LAST => {
                self.cfg.sadness = c - cmd::SAD0;
                self.pet.sadness = self.cfg.sadness;
                self.save();
            }
            cmd::SLEEP_OFF => {
                self.cfg.sleep_hour = None;
                self.save();
            }
            c @ cmd::SLEEP0..=cmd::SLEEP_LAST => {
                self.cfg.sleep_hour = Some([21, 22, 23, 0][(c - cmd::SLEEP0) as usize]);
                self.save();
            }
            c @ cmd::WAKE0..=cmd::WAKE_LAST => {
                self.cfg.wake_hour = [6, 7, 8, 9][(c - cmd::WAKE0) as usize];
                self.save();
            }
            cmd::SOUND_TOGGLE => {
                self.cfg.sound = !self.cfg.sound;
                self.sound.enabled = self.cfg.sound;
                self.sound.play(if self.pet.human { Sfx::Hum } else { Sfx::Meow });
                self.save();
            }
            c @ cmd::VOL0..=cmd::VOL_LAST => {
                self.cfg.volume = (c - cmd::VOL0 + 1) * 25;
                self.sound.set_volume(self.cfg.volume as f32 / 100.0);
                self.sound.play(if self.pet.human { Sfx::Hum } else { Sfx::Meow });
                self.save();
            }
            c @ cmd::SIZE0..=32 => {
                self.cfg.size = (c - cmd::SIZE0) as usize;
                self.save();
                self.reload_character();
            }
            c @ (cmd::STYLE_PIXEL | cmd::STYLE_DETAIL) => {
                self.cfg.style = if c == cmd::STYLE_PIXEL { Style::Pixel } else { Style::Detail };
                self.save();
                if self.cfg.character.is_some() && !is_builtin_person(&self.cfg) {
                    self.reload_character();
                }
            }
            c @ (cmd::KIND_ANIMAL | cmd::KIND_HUMAN) => {
                self.cfg.human = c == cmd::KIND_HUMAN;
                self.save();
                self.reload_character();
            }
            cmd::IMPORT if self.importing.is_none() && self.importing_sheet.is_none() => self.start_import(),
            cmd::FRIEND_NONE => self.set_friend(None),
            c @ cmd::FRIEND0..=cmd::FRIEND_LAST => {
                self.set_friend(Some(Companion::Animal(Species::ALL[(c - cmd::FRIEND0) as usize])));
            }
            c @ (cmd::FRIEND_MAN | cmd::FRIEND_WOMAN) => {
                self.set_friend(Some(Companion::Person { female: c == cmd::FRIEND_WOMAN, photo: None, three_d: false }));
            }
            c @ (cmd::FRIEND_PHOTO_MAN | cmd::FRIEND_PHOTO_WOMAN) if self.importing.is_none() => {
                self.start_import_for(Some(c == cmd::FRIEND_PHOTO_WOMAN));
            }
            c @ cmd::MODCHAR0..=cmd::MODCHAR_LAST => {
                let mods = mods::current();
                if let Some(m) = mods.chars.get((c - cmd::MODCHAR0) as usize) {
                    self.use_mod_char(m);
                }
            }
            c @ cmd::MOD_TOGGLE0..=cmd::MOD_TOGGLE_LAST => {
                let mods = mods::current();
                let Some(m) = mods.list.get((c - cmd::MOD_TOGGLE0) as usize) else { return };
                if m.on {
                    self.cfg.mods_off.push(m.id.clone());
                } else {
                    self.cfg.mods_off.retain(|id| *id != m.id);
                }
                self.reload_mods();
            }
            cmd::MOD_RELOAD => self.reload_mods(),
            cmd::MOD_EDIT => self.open_editor(),
            cmd::MOD_OPEN => mods::open_folder(),
            c @ cmd::SPECIES0..=cmd::SPECIES_LAST => {
                self.cfg.fresh_character();
                self.cfg.mod_char = None;
                self.cfg.character = None;
                self.cfg.human = false;
                self.cfg.species = Species::ALL[(c - cmd::SPECIES0) as usize];
                self.save();
                self.reload_character();
            }
            cmd::DEFAULT_PERSON => {
                self.cfg.fresh_character();
                self.cfg.mod_char = None;
                self.cfg.character = Some(PathBuf::from(BUILTIN_PERSON));
                self.cfg.human = true;
                self.save();
                self.reload_character();
            }
            cmd::UPDATE_CHECK => {
                self.update_manual = true;
                self.updater.check(self.win.hwnd as usize);
                self.tray.notify("MPets", "Đang kiểm tra phiên bản mới...");
            }
            cmd::UPDATE_AUTO => {
                self.cfg.update_check = !self.cfg.update_check;
                self.save();
            }
            cmd::UPDATE_INSTALL => {
                self.update_manual = true;
                self.updater.install(self.win.hwnd as usize);
                self.tray.notify("MPets", "Đang tải bản mới, app sẽ tự khởi động lại khi xong.");
            }
            cmd::EXIT => self.quit = true,
            _ => {}
        }
    }

    /// Changes the friend; a photo friend's old cut-out files are deleted.
    fn set_friend(&mut self, friend: Option<Companion>) {
        if let Some(Companion::Person { photo: Some(old), three_d, .. }) = &self.cfg.friend {
            let keep = matches!(&friend, Some(Companion::Person { photo: Some(p), .. }) if p == old);
            if !keep && old.starts_with(config::characters_dir()) {
                let files = if *three_d { builder::sheet_views(old) } else { vec![old.clone()] };
                for f in files {
                    let _ = std::fs::remove_file(f);
                }
            }
        }
        self.cfg.friend = friend;
        if self.cfg.friend.is_none() {
            self.friend = None;
            self.prop_views.retain(|slot, _| *slot < FRIEND_SLOT);
        } else {
            self.make_friend();
        }
        self.save();
    }

    fn start_import(&mut self) {
        self.open_tab(tabs::Tab::Ai);
    }

    /// The built-in figure the pet is drawn from, for its pose sheet.
    fn own_base(&self) -> mods::Base {
        if self.cfg.human || is_builtin_person(&self.cfg) { mods::Base::Person { female: self.cfg.female } } else { mods::Base::Animal(self.cfg.species) }
    }

    /// Opens the photo import window, for the pet itself or (`friend` = woman?) for its friend.
    fn start_import_for(&mut self, friend: Option<bool>) {
        let (Some(req), _) = import::run(friend.is_some() || self.cfg.human, self.own_base(), false, None) else { return };
        self.begin_import(req, friend);
    }

    /// Builds the character from the picture picked in the import window, off the main thread.
    fn begin_import(&mut self, mut req: import::Request, friend: Option<bool>) {
        // A pose sheet picked in the photo tab: one figure cut from it would be the whole sheet.
        if req.sheet.is_none() && friend.is_none() && builder::is_pose_sheet(&req.path) {
            req.sheet = Some(self.own_base());
        }
        if let Some(base) = req.sheet {
            let (tx, rx) = mpsc::channel();
            let hwnd = self.win.hwnd as usize;
            std::thread::spawn(move || {
                let r = builder::import_pose_sheet(&req.path, &base.template()).and_then(|sheet| mods::save_ai_sheet(base, &sheet)).map(|_| base);
                let _ = tx.send(r);
                win::post_wake(hwnd);
            });
            self.importing_sheet = Some(rx);
            self.tray.set_tip("MPets - đang dựng bảng dáng...");
            return;
        }
        self.import_friend = friend;
        let (tx, rx) = mpsc::channel();
        let hwnd = self.win.hwnd as usize;
        std::thread::spawn(move || {
            let dir = config::characters_dir();
            let three_d = req.three_d || builder::is_sheet(&req.path);
            let r = if three_d { builder::import_sheet(&req.path, &dir) } else { builder::import(&req.path, &dir) };
            let _ = tx.send((r, three_d, req.human));
            win::post_wake(hwnd);
        });
        self.importing = Some(rx);
        self.tray.set_tip("MPets - đang dựng nhân vật...");
    }

    fn update_items(&self) -> Vec<Item<'static>> {
        let mut v = Vec::new();
        match &self.updater.found {
            Some(r) => {
                v.push(Item::Info(format!("Có bản mới {}, đang dùng v{}", r.version, env!("CARGO_PKG_VERSION"))));
                let label = if self.updater.installing { "Đang tải bản mới" } else { "Cập nhật ngay" };
                v.push(Item::Cmd(cmd::UPDATE_INSTALL, label, false));
            }
            None => v.push(Item::Info(format!("Phiên bản hiện tại: v{}", env!("CARGO_PKG_VERSION")))),
        }
        let checking = self.updater.busy() && !self.updater.installing;
        v.push(Item::Cmd(cmd::UPDATE_CHECK, if checking { "Đang kiểm tra" } else { "Kiểm tra cập nhật" }, false));
        v.push(Item::Cmd(cmd::UPDATE_AUTO, "Tự động cập nhật", self.cfg.update_check));
        v
    }

    /// Keeps the tip of the pet's limb, reaching up from the bottom of the screen, on the mouse
    /// pointer.
    fn reach_tick(&mut self, dt: f32) {
        let on = self.pet.reaching() && !self.hidden && !self.cfg.no_pet() && self.pet.visible() && self.giant.is_none();
        if !on {
            self.reach = None;
            self.reach_moving = false;
            return;
        }
        let cursor = win::cursor();
        let work = self.world.monitor_at(cursor.0 as i32, cursor.1 as i32).map_or_else(win::work_area, |m| m.work);
        if self.reach.is_none() {
            let (limb, (fur, patch)) = if self.pet.human {
                let (skin, sleeve) = limb_colors(&self.ch, true, pet::Stunt::Hi);
                (giant::Limb::Hand, (skin, sleeve))
            } else {
                (giant::Limb::of(self.pet.species), fur_colors(&self.ch, self.pet.species))
            };
            self.reach = Some(giant::Reach::new(limb, fur, patch, win::system_scale()));
        }
        if let Some(r) = &mut self.reach {
            self.reach_moving = r.tick(dt, cursor, work.bottom as f32, work.left as f32, work.right as f32);
        }
    }

    /// Starts the big trick the pet asked for, and moves the ones on screen along. Asking for
    /// a hand trick while one is held out pulls it back.
    fn stunt_tick(&mut self, dt: f32) {
        if let Some(st) = self.pet.stunt.take() {
            let user = std::mem::take(&mut self.pet.stunt_user);
            if let Some(g) = &mut self.giant {
                // The pet keeps its pose until the arm is all the way back (below).
                if user && st != pet::Stunt::Throw {
                    g.leave();
                }
            } else if self.net.sync.stunt_end.is_some() {
                if user && st != pet::Stunt::Throw {
                    self.end_sent_stunt();
                }
            } else if st != pet::Stunt::Throw && !(user && self.net.lan.is_some()) {
                // Giant hands only come out in a room, when the user asks for them.
                if user {
                    self.pet_says("Vào phòng rồi mới dùng tay to được!".into());
                }
            } else if st == pet::Stunt::Throw && self.splats.len() >= MAX_SPLATS {
                if user {
                    self.pet_says("Hết phân để ném rồi!".into());
                }
            } else if !self.hidden {
                self.start_stunt(st, user);
            }
        }
        // Dragging the pet (or anything else taking it out of its pose) pulls the limb back.
        if self.pet.mode != Mode::Act {
            if let Some(g) = &mut self.giant {
                g.leave();
            }
        }
        if self.giant.as_mut().is_some_and(|g| !g.tick(dt)) {
            self.giant = None;
            self.pet.stunt_over();
        }
        if self.net.sync.stunt_end.is_some_and(|end| self.now() > end || self.pet.mode != Mode::Act) {
            self.end_sent_stunt();
        }
        let mut splash = false;
        self.splats.retain_mut(|sp| {
            let alive = sp.tick(dt);
            splash |= sp.landed();
            alive
        });
        if splash {
            self.sound.play(Sfx::Splash);
        }
    }

    /// The mod gesture asked for in the last few seconds, when trick `st` is the wave it rides
    /// on: its picture (the paw one for an animal, if any), whether that is a paw, and the line.
    fn mod_gesture_for(&mut self, st: pet::Stunt) -> Option<(image::RgbaImage, bool, Option<String>)> {
        let (i, at) = self.mod_gesture.take()?;
        if st != pet::Stunt::Hi || self.now() - at > 10.0 {
            return None;
        }
        let mods = mods::current();
        let g = mods.gestures.get(i)?;
        let paw = g.paw.as_ref().filter(|_| !self.pet.human);
        let img = image::open(paw.unwrap_or(&g.image)).ok()?.to_rgba8();
        Some((img, paw.is_some(), g.say.clone()))
    }

    fn start_stunt(&mut self, st: pet::Stunt, user: bool) {
        let area = self.world.monitor_at(self.pet.x as i32, self.pet.y as i32 - 1).map_or(self.world.virt, |m| m.work);
        let mid = (area.left + area.right) as f32 / 2.0;
        // The hand goes to the far half of the screen.
        let toward = if self.pet.x < mid { 1.0 } else { -1.0 };
        let shoulder = stunt_shoulder(&self.ch, self.pet.human, st, (self.pet.x, self.pet.y), toward);
        let hold = if user { pet::STUNT_HOLD_USER } else { pet::STUNT_HOLD };
        let fetches = st == pet::Stunt::Flowers && !self.pet.human;
        let busy = if fetches { hold + giant::FETCH + giant::RUN_HOME } else { hold };
        self.pet.act_stunt(st, toward, busy);
        // With pets of other computers shown here, the trick lands on their screens instead:
        // here the pet only strikes the pose.
        if self.synced() {
            self.send_stunt(st, hold, busy);
            if fetches {
                self.giant = Some(giant::Giant::fetch(&self.ch, area, (self.pet.x, self.pet.y), hold, true));
            }
            if let Some(l) = stunt_line(st) {
                self.pet_says(l.into());
            }
            return;
        }
        match st {
            pet::Stunt::Throw => {
                let ah = (area.bottom - area.top) as f32;
                let aw = (area.right - area.left) as f32;
                let to = (mid + toward * aw * self.rng.range(-0.15, 0.35), area.top as f32 + ah * self.rng.range(0.2, 0.6));
                self.splats.push(giant::Splat::new(area, shoulder, to));
                self.sound.play(Sfx::Drop);
            }
            _ => {
                let mut g = make_giant(&self.ch, self.pet.human, st, (self.pet.x, self.pet.y), toward, area, hold);
                let line = match self.mod_gesture_for(st) {
                    Some((img, paw, say)) => {
                        g.picture(img, paw.then(|| fur_color(&self.ch)));
                        say
                    }
                    None => stunt_line(st).map(String::from),
                };
                if let Some(l) = line {
                    self.pet_says(l);
                }
                self.giant = Some(g);
            }
        }
        // The pet stays in front of its own arm.
        self.win.keep_on_top();
    }

    /// A restart now would cut the user off from a room, a game, a quiet scene or their own work.
    fn in_the_middle(&self) -> bool {
        self.net.lan.is_some() || self.game.is_some() || self.calm.is_some() || self.editor.is_some() || self.importing.is_some() || self.importing_sheet.is_some()
    }

    fn update_tick(&mut self) {
        if self.update_waits && self.cfg.update_check && !self.in_the_middle() && !self.updater.busy() {
            self.update_waits = false;
            self.updater.install(self.win.hwnd as usize);
        }
        // By the clock: tick time is capped, so on an idle or sleeping computer it falls far behind.
        let now = config::now_secs();
        if now < self.update_at {
            return;
        }
        self.update_at = now + UPDATE_EVERY;
        if self.cfg.update_check && self.updater.found.is_none() && !second_copy() {
            self.update_manual = false;
            self.updater.check(self.win.hwnd as usize);
        }
    }

    /// Handles the updater's answer: tells the user about a new version, or restarts into it.
    fn check_update(&mut self) {
        let installing = self.updater.installing;
        let Some(msg) = self.updater.poll() else { return };
        let manual = std::mem::take(&mut self.update_manual);
        match msg {
            update::Msg::Found(r) => {
                let what = if r.notes.is_empty() { String::new() } else { format!("{}\n", r.notes) };
                if manual || !self.in_the_middle() {
                    self.update_waits = false;
                    self.update_manual = manual;
                    self.updater.install(self.win.hwnd as usize);
                    self.tray.notify("MPets", &format!("Đang tải phiên bản {}, app sẽ tự mở lại khi xong. {what}", r.version));
                    return;
                }
                let text = format!("Phiên bản {} sẽ tự cài khi bạn chơi xong hoặc rời phòng. {what}", r.version);
                self.tray.notify("MPets có bản mới", &text);
                self.update_waits = true;
            }
            update::Msg::Latest if manual => {
                self.update_answer(&format!("Bạn đang dùng bản mới nhất (v{}).", env!("CARGO_PKG_VERSION")));
            }
            update::Msg::Latest => {}
            update::Msg::Installed if !manual && self.in_the_middle() => {
                self.tray.notify("MPets", "Đã tải xong bản mới, lần mở app sau sẽ dùng bản này.");
            }
            update::Msg::Installed => {
                update::restart();
                self.quit = true;
            }
            update::Msg::Failed(e) if installing && !manual => {
                // Forgotten, so the next check tries again.
                let page = self.updater.found.take().map(|r| r.page).unwrap_or_default();
                if !std::mem::replace(&mut self.update_failed, true) {
                    self.tray.notify("MPets chưa tự cập nhật được", &format!("{e}\n{page}"));
                    if cfg!(target_os = "macos") {
                        self.pet_says(format!("Mình chưa tự cập nhật được. {e}"));
                    }
                }
            }
            update::Msg::Failed(e) if installing => {
                let page = self.updater.found.as_ref().map(|r| r.page.clone()).unwrap_or_default();
                win::message(self.win.hwnd, &format!("Cập nhật không thành công: {e}\n\nBạn có thể tải bản mới tại:\n{page}"));
            }
            update::Msg::Failed(e) if manual => self.update_answer(&e),
            update::Msg::Failed(_) => self.update_at = config::now_secs() + UPDATE_RETRY,
        }
    }

    fn update_answer(&self, text: &str) {
        // macOS often hides the notifications of an app that is not notarized.
        if cfg!(target_os = "macos") {
            win::message(self.win.hwnd, text);
        } else {
            self.tray.notify("MPets", text);
        }
    }

    /// A pose sheet made with AI is ready: the pet becomes that figure, drawn from it.
    fn check_sheet_import(&mut self) {
        let Some(rx) = &self.importing_sheet else { return };
        let Ok(result) = rx.try_recv() else { return };
        self.importing_sheet = None;
        self.tray.set_tip("MPets");
        match result {
            Ok(base) => {
                self.cfg.mod_char = None;
                self.cfg.fresh_character();
                self.cfg.three_d = false;
                match base {
                    mods::Base::Animal(sp) => {
                        self.cfg.character = None;
                        self.cfg.human = false;
                        self.cfg.species = sp;
                    }
                    mods::Base::Person { female } => {
                        self.cfg.character = Some(PathBuf::from(BUILTIN_PERSON));
                        self.cfg.human = true;
                        if self.cfg.look.female != female {
                            self.cfg.look = Look::for_gender(female);
                        }
                        self.cfg.female = female;
                    }
                }
                self.cfg.mods_off.retain(|id| id != mods::AI_MOD);
                self.reload_mods();
                self.summon_to_cursor();
            }
            Err(e) => win::message(self.win.hwnd, &e),
        }
    }

    /// Opens the mod art editor in the browser, starting its local server if needed.
    fn open_editor(&mut self) {
        if self.editor.is_none() {
            match editor::Server::start(self.win.hwnd as usize) {
                Ok(srv) => self.editor = Some(srv),
                Err(e) => return win::message(self.win.hwnd, &format!("Không mở được trình chỉnh ảnh: {e}")),
            }
        }
        if let Some(srv) = &self.editor {
            win::open_url(&srv.url);
        }
    }

    /// Applies art saved from the editor: turns its mod on, reloads, and puts to use what was
    /// just made (the pet becomes the new character, new furniture goes beside it).
    fn check_editor(&mut self) {
        let Some(srv) = &self.editor else { return };
        let msgs = srv.take();
        if msgs.is_empty() {
            return;
        }
        self.cfg.mods_off.retain(|id| id != mods::OWN_MOD);
        self.reload_mods();
        let mods = mods::current();
        for editor::Msg::Apply(used) in msgs {
            let Some(key) = used else { continue };
            if let Some(m) = mods.char(&key) {
                self.use_mod_char(m);
            } else if mods.item(&key).is_some() && !self.cfg.decor.iter().any(|d| d.0 == key) {
                self.cfg.decor.push((key, i32::MIN, i32::MIN));
                self.sync_decor();
                self.save();
            }
        }
    }

    /// Makes the pet the mod character `m`.
    fn use_mod_char(&mut self, m: &mods::ModChar) {
        self.cfg.fresh_character();
        match m.base {
            mods::Base::Animal(sp) => {
                self.cfg.character = None;
                self.cfg.human = false;
                self.cfg.species = sp;
            }
            mods::Base::Person { female } => {
                self.cfg.character = Some(PathBuf::from(BUILTIN_PERSON));
                self.cfg.human = true;
                self.cfg.female = female;
            }
        }
        self.cfg.mod_char = Some(m.key.clone());
        self.save();
        self.reload_character();
    }

    fn check_import(&mut self) {
        self.check_sheet_import();
        let Some(rx) = &self.importing else { return };
        let Ok((result, three_d, human)) = rx.try_recv() else { return };
        self.importing = None;
        self.tray.set_tip("MPets");
        if let Some(female) = self.import_friend.take() {
            match result {
                Ok(path) => self.set_friend(Some(Companion::Person { female, photo: Some(path), three_d })),
                Err(e) => win::message(self.win.hwnd, &e),
            }
            return;
        }
        match result {
            Ok(path) => {
                // Remove the previous cut-out(s) made by the app.
                if let Some(old) = self.cfg.character.take() {
                    if old.starts_with(config::characters_dir()) {
                        let files = if self.cfg.photo_3d { builder::sheet_views(&old) } else { vec![old.clone()] };
                        for f in files {
                            let _ = std::fs::remove_file(f);
                        }
                    }
                }
                self.cfg.human = human;
                self.cfg.photo_3d = three_d;
                self.cfg.character = Some(path);
                self.cfg.fresh_character();
                self.save();
                self.reload_character();
                self.summon_to_cursor();
            }
            Err(e) => win::message(self.win.hwnd, &e),
        }
    }
}

/// A second copy for testing LAN rooms on one computer (`MPETS_SECOND` set, with its own
/// `APPDATA`): runs beside the first one and leaves autostart and updates to it.
pub(crate) fn second_copy() -> bool {
    std::env::var_os("MPETS_SECOND").is_some()
}

/// Writes what went wrong to `crash.log` before the app closes on a panic (release builds abort
/// without a word otherwise), keeping the last few reports.
fn log_panics() {
    std::panic::set_hook(Box::new(|info| {
        let path = config::data_dir().join("crash.log");
        let old = std::fs::read_to_string(&path).unwrap_or_default();
        let keep: String = old.chars().rev().take(16_000).collect::<Vec<_>>().into_iter().rev().collect();
        let line = format!("{keep}[{}] v{} {info}\n", config::now_secs(), env!("CARGO_PKG_VERSION"));
        let _ = std::fs::write(&path, line);
    }));
}

fn main() {
    log_panics();
    crate::win::dpi_aware();
    // Right after an update the old version may still be closing.
    let updated = std::env::args().any(|a| a == update::UPDATED_FLAG);
    if !second_copy() && !win::single_instance(if updated { 15 } else { 0 }) {
        return;
    }
    update::cleanup();
    App::new().run();
}
