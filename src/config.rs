use std::path::PathBuf;

use crate::character::Style;
use crate::life::{self, Temper};
use crate::look::{Look, Wear};
use crate::voxel::Species;

/// Who keeps the pet company.
#[derive(Clone, PartialEq, Debug)]
pub enum Companion {
    Animal(Species),
    /// A person: built in, or cut out of a photo (a 4 or 8 view turnaround when `three_d`).
    Person { female: bool, photo: Option<PathBuf>, three_d: bool },
}

impl Companion {
    pub fn to_text(&self) -> String {
        match self {
            Companion::Animal(s) => s.id().to_string(),
            Companion::Person { female, photo: None, .. } => if *female { "woman" } else { "man" }.to_string(),
            Companion::Person { female, photo: Some(p), three_d } => format!("photo|{}|{}|{}", *female as u8, *three_d as u8, p.display()),
        }
    }

    pub fn parse(v: &str) -> Option<Self> {
        match v {
            "" => None,
            "man" => Some(Companion::Person { female: false, photo: None, three_d: false }),
            "woman" => Some(Companion::Person { female: true, photo: None, three_d: false }),
            _ if v.starts_with("photo|") => {
                let mut it = v.splitn(4, '|').skip(1);
                let female = it.next()? == "1";
                let three_d = it.next()? == "1";
                let path = it.next().filter(|p| !p.is_empty())?;
                Some(Companion::Person { female, photo: Some(PathBuf::from(path)), three_d })
            }
            _ => Some(Companion::Animal(Species::from_id(v))),
        }
    }
}

/// Stored at %APPDATA%\MPets\config.txt as simple key=value lines.
pub struct Config {
    /// 0 = small, 1 = medium, 2 = large
    pub size: usize,
    pub style: Style,
    pub chase: bool,
    /// A cat pet keeps to the mouse pointer and naps beside it.
    pub follow: bool,
    /// Angry pet may grab the cursor and drag it away.
    pub steal: bool,
    /// Pet may play with text/icons of the app behind it (overlays only).
    pub mischief: bool,
    /// Cut-out character image (PNG). None = default cat.
    pub character: Option<PathBuf>,
    /// Custom character is a human (works, uses the WC) rather than an animal.
    pub human: bool,
    pub hunger: f32,
    pub dirt: f32,
    pub mood: f32,
    pub coins: u32,
    /// Unix seconds of the last save, to age the stats while the app was closed.
    pub saved_at: u64,
    /// Index into `Personality::ALL`; None until the first run picks one at random.
    pub personality: Option<usize>,
    pub energy: f32,
    pub affection: f32,
    pub sound: bool,
    /// 0..100
    pub volume: u32,
    /// Dim the screen while the pet sleeps in bed.
    pub night: bool,
    /// The pet listens to the music the computer plays and dances to it.
    pub dance: bool,
    /// The disco ball comes down for lively music.
    pub disco: bool,
    /// The disco ball throws colored beams and spots over the screen.
    pub beams: bool,

    /// The pet was set up in the creation dialog (shown once).
    pub created: bool,
    pub name: String,
    pub female: bool,
    /// What the pet calls the user ("bạn", "chủ nhân"...).
    pub address: String,
    /// What the pet calls itself ("em", "mình"...).
    pub self_word: String,
    /// Clothes and hair of the built-in person.
    pub look: Look,
    /// The pet changes clothes by itself now and then.
    pub auto_outfit: bool,
    /// Built-in pets drawn as turning 3D voxel figures instead of flat pixel art.
    pub three_d: bool,
    /// Which built-in animal (when not a person or a photo).
    pub species: Species,
    /// The photo character is a turnaround of 4 or 8 views (files `..._v0.png` onwards).
    pub photo_3d: bool,
    /// A second pet (an animal or a person) that keeps the pet company.
    pub friend: Option<Companion>,
    /// Shop items bought (ids from `shop::ITEMS`).
    pub owned: Vec<String>,
    /// What the built-in animal wears.
    pub wear: Wear,
    /// Day number (days since 1970) of the last daily coin bonus.
    pub bonus_day: u64,
    /// Free-roam: the pet walks anywhere on the screen along curved paths, without gravity.
    pub roam: bool,
    /// Nicknames our user gave other computers' pets: (the pet's own name, nickname).
    pub nicknames: Vec<(String, String)>,
    /// The Internet room server (`rooms=`, e.g. https://mpets-rooms.example.workers.dev); empty uses the built-in one.
    pub rooms: String,
    /// How often the pet starts a conversation: 0 never, 1 rarely, 2 normal, 3 often.
    pub talk: u32,
    /// How busy the pet keeps itself: 0 calm, 1 normal, 2 lively.
    pub autonomy: u32,
    /// Feelings when left alone: 0 none, 1 sad only, 2 sad and crying.
    pub sadness: u32,
    /// Hour the pet goes to bed by itself (None = whenever it is tired).
    pub sleep_hour: Option<u32>,
    pub wake_hour: u32,
    /// Folder names of the mods turned off (see `mods`).
    pub mods_off: Vec<String>,
    /// A character from a mod (`folder/id`), in place of the built-in pet it is based on.
    pub mod_char: Option<String>,
    /// Furniture from mods standing on the desktop: (`folder/id`, left, top in screen px).
    pub decor: Vec<(String, i32, i32)>,
    /// Start with Windows.
    pub autostart: bool,
    /// Look for a new version on GitHub once a day.
    pub update_check: bool,
    /// The pet can starve to death.
    pub mortal: bool,
    /// Seconds spent starving so far.
    pub starve: f32,
    /// The pet is dead, in its grave (see `grave`).
    pub dead: bool,
    /// The pet came back out of its grave as bones.
    pub skeleton: bool,
    /// The fish tank is the pet: nobody walks about on the desktop.
    pub tank_pet: bool,
    /// Seconds of care the pet has lived through (see `life::Stage`).
    pub age: f32,
    /// What the user's handling has taught the pet; None until first saved.
    pub temper: Option<Temper>,
    /// The pet died of old age rather than starving.
    pub old_age: bool,
    /// Set on load when the pet came from a version without ageing: it starts over as a baby.
    pub reborn: bool,
    /// An animal's home and play tower stand on the desktop.
    pub home_on: bool,
    pub gym_on: bool,
    /// Where they stand (bottom centre, screen px); None until first placed.
    pub home_at: Option<(i32, i32)>,
    pub gym_at: Option<(i32, i32)>,
    /// The parrot may listen through the microphone; None until the user was asked.
    pub mic: Option<bool>,
}

/// `%APPDATA%\MPets` on Windows, `~/Library/Application Support/MPets` on macOS.
pub fn data_dir() -> PathBuf {
    #[cfg(windows)]
    let base = std::env::var_os("APPDATA").map(PathBuf::from);
    #[cfg(not(windows))]
    let base = std::env::var_os("HOME").map(|h| PathBuf::from(h).join("Library").join("Application Support"));
    base.unwrap_or_else(|| PathBuf::from(".")).join("MPets")
}

pub fn characters_dir() -> PathBuf {
    data_dir().join("characters")
}

pub fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

impl Default for Config {
    fn default() -> Self {
        Config {
            size: 1,
            style: Style::Pixel,
            chase: true,
            follow: false,
            steal: true,
            mischief: true,
            character: None,
            human: false,
            hunger: 20.0,
            dirt: 0.0,
            mood: 70.0,
            coins: 10,
            saved_at: 0,
            personality: None,
            energy: 80.0,
            affection: 50.0,
            sound: false,
            volume: 50,
            night: true,
            dance: true,
            disco: true,
            beams: true,
            created: false,
            name: String::new(),
            female: false,
            address: "bạn".into(),
            self_word: "mình".into(),
            look: Look::default(),
            auto_outfit: false,
            three_d: false,
            species: Species::Cat,
            photo_3d: false,
            friend: None,
            owned: Vec::new(),
            wear: Wear::default(),
            bonus_day: 0,
            roam: true,
            nicknames: Vec::new(),
            rooms: String::new(),
            talk: 2,
            autonomy: 1,
            sadness: 2,
            sleep_hour: Some(22),
            wake_hour: 7,
            mods_off: Vec::new(),
            mod_char: None,
            decor: Vec::new(),
            autostart: true,
            update_check: true,
            mortal: true,
            starve: 0.0,
            dead: false,
            skeleton: false,
            tank_pet: false,
            age: 0.0,
            temper: None,
            old_age: false,
            reborn: false,
            home_on: true,
            gym_on: true,
            home_at: None,
            gym_at: None,
            mic: None,
        }
    }
}

/// "x,y" as a screen point.
fn point(v: &str) -> Option<(i32, i32)> {
    let (x, y) = v.split_once(',')?;
    Some((x.trim().parse().ok()?, y.trim().parse().ok()?))
}

/// Keeps a text value on one line.
fn clean(s: &str) -> String {
    s.replace(['\r', '\n'], " ").trim().to_string()
}

impl Config {
    /// Nobody walks on the desktop: the pet is dead, or it is a fish tank.
    pub fn no_pet(&self) -> bool {
        self.dead || self.tank_pet
    }

    /// Stage the pet is drawn and behaves at: bones and fish tanks do not age.
    pub fn stage(&self) -> life::Stage {
        if self.skeleton || self.tank_pet { life::Stage::Adult } else { life::Stage::of_age(self.age) }
    }

    /// A new character was chosen: no bones and no fish tank in its place.
    pub fn fresh_character(&mut self) {
        self.skeleton = false;
        self.old_age = false;
        self.tank_pet = false;
    }

    pub fn load() -> Self {
        let mut cfg = Config::default();
        let mut aged = false;
        let Ok(text) = std::fs::read_to_string(data_dir().join("config.txt")) else {
            return cfg;
        };
        for line in text.lines() {
            let Some((k, v)) = line.split_once('=') else { continue };
            let v = v.trim();
            let f = |d: f32| v.parse::<f32>().map(|x| x.clamp(0.0, 100.0)).unwrap_or(d);
            match k.trim() {
                "size" => cfg.size = v.parse::<usize>().unwrap_or(1).min(2),
                "style" => cfg.style = if v == "detail" { Style::Detail } else { Style::Pixel },
                "chase" => cfg.chase = v != "0",
                "follow" => cfg.follow = v != "0",
                "steal" => cfg.steal = v != "0",
                "mischief" => cfg.mischief = v != "0",
                "character" if !v.is_empty() => cfg.character = Some(PathBuf::from(v)),
                "human" => cfg.human = v == "1",
                "hunger" => cfg.hunger = f(20.0),
                "dirt" => cfg.dirt = f(0.0),
                "mood" => cfg.mood = f(70.0),
                "coins" => cfg.coins = v.parse().unwrap_or(10),
                "saved_at" => cfg.saved_at = v.parse().unwrap_or(0),
                "personality" => cfg.personality = v.parse().ok(),
                "energy" => cfg.energy = f(80.0),
                "affection" => cfg.affection = f(50.0),
                "sound" => cfg.sound = v == "1",
                "volume" => cfg.volume = v.parse::<u32>().unwrap_or(50).min(100),
                "night" => cfg.night = v != "0",
                "dance" => cfg.dance = v != "0",
                "disco" => cfg.disco = v != "0",
                "beams" => cfg.beams = v != "0",
                "created" => cfg.created = v == "1",
                "name" => cfg.name = clean(v),
                "female" => cfg.female = v == "1",
                "address" if !v.is_empty() => cfg.address = clean(v),
                "self_word" if !v.is_empty() => cfg.self_word = clean(v),
                "look" => cfg.look = Look::parse(v),
                "auto_outfit" => cfg.auto_outfit = v == "1",
                "three_d" => cfg.three_d = v == "1",
                "species" => cfg.species = Species::from_id(v),
                "photo_3d" => cfg.photo_3d = v == "1",
                "friend" => cfg.friend = Companion::parse(v),
                "owned" => cfg.owned = v.split(',').filter(|x| !x.is_empty()).map(String::from).collect(),
                "wear" => cfg.wear = Wear::parse(v),
                "bonus_day" => cfg.bonus_day = v.parse().unwrap_or(0),
                "roam" => cfg.roam = v == "1",
                "rooms" => cfg.rooms = clean(v),
                "nicks" => {
                    cfg.nicknames = v.split('|').filter_map(|p| p.split_once('=')).map(|(a, b)| (a.to_string(), b.to_string())).collect()
                }
                "talk" => cfg.talk = v.parse::<u32>().unwrap_or(2).min(3),
                "autonomy" => cfg.autonomy = v.parse::<u32>().unwrap_or(1).min(2),
                "sadness" => cfg.sadness = v.parse::<u32>().unwrap_or(2).min(2),
                // Older versions wrote it empty by default, which was no choice of the user's.
                "sleep_hour" if v.is_empty() => {}
                "sleep_hour" => cfg.sleep_hour = v.parse::<u32>().ok().filter(|h| *h < 24),
                "wake_hour" => cfg.wake_hour = v.parse::<u32>().unwrap_or(7).min(23),
                "mods_off" => cfg.mods_off = v.split(',').filter(|x| !x.is_empty()).map(String::from).collect(),
                "mod_char" => cfg.mod_char = Some(v.to_string()).filter(|x| !x.is_empty()),
                "decor" => {
                    cfg.decor = v
                        .split('|')
                        .filter_map(|d| {
                            let (key, at) = d.split_once('@')?;
                            let (x, y) = at.split_once(',')?;
                            Some((key.to_string(), x.parse().ok()?, y.parse().ok()?))
                        })
                        .collect()
                }
                "autostart" => cfg.autostart = v != "0",
                "update_check" => cfg.update_check = v != "0",
                "mortal" => cfg.mortal = v != "0",
                "starve" => cfg.starve = v.parse::<f32>().ok().filter(|s| s.is_finite()).unwrap_or(0.0).max(0.0),
                "dead" => cfg.dead = v == "1",
                "skeleton" => cfg.skeleton = v == "1",
                "tank_pet" => cfg.tank_pet = v == "1",
                "age" => {
                    aged = true;
                    cfg.age = v.parse::<f32>().ok().filter(|s| s.is_finite()).unwrap_or(0.0).max(0.0);
                }
                "temper" => cfg.temper = Temper::parse(v),
                "old_age" => cfg.old_age = v == "1",
                "home_on" => cfg.home_on = v != "0",
                "gym_on" => cfg.gym_on = v != "0",
                "home_at" => cfg.home_at = point(v),
                "gym_at" => cfg.gym_at = point(v),
                "mic" => cfg.mic = (!v.is_empty()).then_some(v == "1"),
                _ => {}
            }
        }
        // Pets from before ageing existed start their life over, personality included.
        if !aged && cfg.created {
            cfg.age = 0.0;
            cfg.temper = None;
            cfg.reborn = true;
        }
        cfg
    }

    pub fn save(&mut self) {
        self.saved_at = now_secs();
        let dir = data_dir();
        let _ = std::fs::create_dir_all(&dir);
        let mut lines = vec![
            format!("size={}", self.size),
            format!("style={}", if self.style == Style::Detail { "detail" } else { "pixel" }),
            format!("chase={}", self.chase as u8),
            format!("follow={}", self.follow as u8),
            format!("steal={}", self.steal as u8),
            format!("mischief={}", self.mischief as u8),
            format!("character={}", self.character.as_ref().map(|p| p.display().to_string()).unwrap_or_default()),
            format!("human={}", self.human as u8),
            format!("hunger={:.2}", self.hunger),
            format!("dirt={:.2}", self.dirt),
            format!("mood={:.2}", self.mood),
            format!("coins={}", self.coins),
            format!("saved_at={}", self.saved_at),
            format!("personality={}", self.personality.map(|p| p.to_string()).unwrap_or_default()),
            format!("energy={:.2}", self.energy),
            format!("affection={:.2}", self.affection),
            format!("sound={}", self.sound as u8),
            format!("volume={}", self.volume),
            format!("night={}", self.night as u8),
            format!("dance={}", self.dance as u8),
            format!("disco={}", self.disco as u8),
            format!("beams={}", self.beams as u8),
            format!("created={}", self.created as u8),
            format!("name={}", clean(&self.name)),
            format!("female={}", self.female as u8),
            format!("address={}", clean(&self.address)),
            format!("self_word={}", clean(&self.self_word)),
            format!("look={}", self.look.to_text()),
            format!("auto_outfit={}", self.auto_outfit as u8),
            format!("three_d={}", self.three_d as u8),
            format!("species={}", self.species.id()),
            format!("photo_3d={}", self.photo_3d as u8),
            format!("friend={}", self.friend.as_ref().map(Companion::to_text).unwrap_or_default()),
            format!("owned={}", self.owned.join(",")),
            format!("wear={}", self.wear.to_text()),
            format!("bonus_day={}", self.bonus_day),
            format!("roam={}", self.roam as u8),
            format!("rooms={}", clean(&self.rooms)),
            format!("nicks={}", self.nicknames.iter().map(|(a, b)| format!("{a}={b}")).collect::<Vec<_>>().join("|")),
            format!("talk={}", self.talk),
            format!("autonomy={}", self.autonomy),
            format!("sadness={}", self.sadness),
            format!("sleep_hour={}", self.sleep_hour.map_or("off".into(), |h| h.to_string())),
            format!("wake_hour={}", self.wake_hour),
            format!("mods_off={}", self.mods_off.join(",")),
            format!("mod_char={}", self.mod_char.clone().unwrap_or_default()),
            format!("decor={}", self.decor.iter().map(|(k, x, y)| format!("{k}@{x},{y}")).collect::<Vec<_>>().join("|")),
            format!("autostart={}", self.autostart as u8),
            format!("update_check={}", self.update_check as u8),
            format!("mortal={}", self.mortal as u8),
            format!("starve={:.0}", self.starve),
            format!("dead={}", self.dead as u8),
            format!("skeleton={}", self.skeleton as u8),
            format!("tank_pet={}", self.tank_pet as u8),
            format!("age={:.0}", self.age),
            format!("temper={}", self.temper.map(|t| t.to_text()).unwrap_or_default()),
            format!("old_age={}", self.old_age as u8),
            format!("home_on={}", self.home_on as u8),
            format!("gym_on={}", self.gym_on as u8),
            format!("home_at={}", self.home_at.map(|p| format!("{},{}", p.0, p.1)).unwrap_or_default()),
            format!("gym_at={}", self.gym_at.map(|p| format!("{},{}", p.0, p.1)).unwrap_or_default()),
            format!("mic={}", self.mic.map(|m| (m as u8).to_string()).unwrap_or_default()),
        ];
        lines.push(String::new());
        let _ = std::fs::write(dir.join("config.txt"), lines.join("\n"));
    }
}
