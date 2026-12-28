use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::time::{Duration, Instant};

use crate::rng::Rng;
use crate::voxel::Species;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
#[repr(u8)]
pub enum Sfx {
    Step,
    Yawn,
    Snore,
    Munch,
    Splash,
    Drop,
    Play,
    Meow,
    /// A person humming / whistling.
    Hum,
    Happy,
    Sad,
    Startle,
    Purr,
    Hiss,
    Coin,
    Bark,
    Growl,
    /// Gecko-like clicking chirp.
    Chirp,
    Laugh,
    Sneeze,
    Cough,
    Kiss,
    Whine,
    Rustle,
    /// A cat's complaining meow.
    MeowSad,
    /// Fighting yowl (cats); other animals use their own angry sound.
    Yowl,
    /// Paws scrabbling at the ground.
    Dig,
    /// Claws on the screen.
    Scratch,
    /// A broom sweeping.
    Sweep,
    /// Typing on a keyboard (people).
    Type,
    /// A phone camera taking a photo (people).
    Shutter,
    /// Something swung fast through the air (jump rope).
    Swish,
    /// A squeaky toy.
    Squeak,
    /// A springy cartoon bounce.
    Boing,
    Fart,
    /// A burp after a big meal (people).
    Burp,
    /// Clapping hands (people cheering).
    Clap,
    /// Gulping a drink (people).
    Drink,
    /// A zipper while changing clothes (people).
    Zip,
    /// Out of breath while exercising (people).
    Pant,
    /// "Ouch!" after a hard fall (people).
    Ouch,
    /// Water running in the shower (people).
    Shower,
    /// Musing to oneself in a made-up babble (people).
    Talk,
    /// A little "la-la" tune (people).
    Sing,
    /// Sobbing (people; animals use their sad sound).
    Sob,
    /// Quarrelling (people; animals growl or hiss).
    Rant,
    /// Woozy cartoon wobble after being shaken.
    Dizzy,
    /// Throwing up after being shaken too long (animals bring up a hairball).
    Vomit,
    /// A pet's hairball heaves (the animal form of `Vomit`).
    Hack,
    /// A wooden fish (temple block) struck once.
    Knock,
    /// A singing bowl struck once.
    Bowl,
    /// A shake of sleigh bells.
    Jingle,
    /// Loops: surf on a beach, birds waking at dawn, sleigh bells.
    Sea,
    Birds,
    Bells,
    /// Poultry in the yard: a hen, a duck, a rooster, a chick, a goose.
    Cluck,
    Quack,
    Crow,
    Peep,
    Honk,
    /// Livestock: a cow, a pig, a goat, a sheep, a horse.
    Moo,
    Oink,
    Bleat,
    Baa,
    Neigh,
}

const COUNT: usize = Sfx::Neigh as usize + 1;

impl Sfx {
    pub fn from_u8(v: u8) -> Option<Sfx> {
        // SAFETY: Sfx is repr(u8) with contiguous values 0..COUNT.
        ((v as usize) < COUNT).then(|| unsafe { std::mem::transmute::<u8, Sfx>(v) })
    }
}
const RATE: u32 = 22050;
/// Seconds a voice takes to fall silent when the same pet makes another sound.
const CUT: f32 = 0.05;
/// How long after the last samples were mixed the speakers may still be playing them.
const TAIL: Duration = Duration::from_millis(800);

/// Milliseconds from `clock` to the last time this app made a sound, 0 = never.
static LAST_HEARD: AtomicU64 = AtomicU64::new(0);

fn clock() -> u64 {
    static START: OnceLock<Instant> = OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_millis() as u64 + 1
}

/// Whether the app's own sounds can be heard from the speakers now.
pub fn audible() -> bool {
    let at = LAST_HEARD.load(Ordering::Relaxed);
    at > 0 && clock().saturating_sub(at) < TAIL.as_millis() as u64
}

/// Sounds that come out of the mouth: a pet makes one of them at a time.
fn from_mouth(s: Sfx) -> bool {
    use Sfx::*;
    matches!(
        s,
        Yawn | Snore | Munch | Meow | Hum | Happy | Sad | Startle | Purr | Hiss | Bark | Growl | Chirp | Laugh | Sneeze | Cough | Kiss | Whine | MeowSad | Yowl | Burp
            | Drink | Pant | Ouch | Talk | Sing | Sob | Rant | Vomit | Hack
    )
}

macro_rules! wav {
    ($n:literal) => {
        include_bytes!(concat!("../assets/sounds/", $n, ".wav"))
    };
}

/// A clip plus the playback speed it is used at (pitching one recording up or down
/// turns it into another voice without adding files).
macro_rules! c {
    ($n:literal) => {
        (wav!($n) as &[u8], 1.0f32)
    };
    ($n:literal, $r:literal) => {
        (wav!($n) as &[u8], $r as f32)
    };
}

type Clip = (&'static [u8], f32);

/// Recorded sounds (CC0, BigSoundBank.com; see assets/sounds/CREDITS.txt), mono 16-bit 22 kHz WAV
/// built into the program. Each voice comes from a single recording so a pet keeps one voice;
/// a woman's version reuses the same recording a little higher. `female` picks it.
fn clips(s: Sfx, female: bool) -> &'static [Clip] {
    match s {
        Sfx::Step => &[c!("step_1"), c!("step_2"), c!("step_3"), c!("step_4"), c!("step_5"), c!("step_6")],
        Sfx::Yawn if female => &[c!("woman_yawn_1"), c!("woman_yawn_2")],
        Sfx::Yawn => &[c!("yawn_1"), c!("yawn_2")],
        Sfx::Snore if female => &[c!("woman_snore_1"), c!("woman_snore_2"), c!("woman_snore_3")],
        Sfx::Snore => &[c!("man_snore_1"), c!("man_snore_2"), c!("man_snore_3")],
        Sfx::Munch => &[c!("munch_1"), c!("munch_2")],
        Sfx::Splash => &[c!("splash"), c!("splash2"), c!("splash3"), c!("splash4")],
        Sfx::Drop => &[c!("drop_1"), c!("drop_2"), c!("drop_3"), c!("drop_4")],
        Sfx::Play => &[c!("play_1"), c!("play_2"), c!("play_3"), c!("play_4")],
        Sfx::Meow => &[c!("cat_meow_1"), c!("cat_meow_2"), c!("cat_meow_3"), c!("cat_meow_4"), c!("cat_meow_5"), c!("cat_meow_6")],
        Sfx::Hum if female => &[c!("woman_hum_1"), c!("woman_hum_2"), c!("woman_hum_3")],
        Sfx::Hum => &[c!("man_hum_1"), c!("man_hum_2"), c!("man_hum_3"), c!("man_hum_4")],
        Sfx::Happy => &[c!("happy")],
        Sfx::Sad if female => &[c!("woman_sigh_1"), c!("woman_sigh_2")],
        Sfx::Sad => &[c!("sigh_1"), c!("sigh_2")],
        Sfx::Startle if female => &[c!("startle")],
        Sfx::Startle => &[c!("man_startle_1")],
        Sfx::Purr => &[c!("cat_purr_1"), c!("cat_purr_2"), c!("cat_purr_3")],
        Sfx::Hiss => &[c!("cat_hiss")],
        Sfx::Coin => &[c!("coin"), c!("coin2"), c!("coin3"), c!("coin4")],
        Sfx::Bark => &[c!("dog_bark_1"), c!("dog_bark_2"), c!("dog_bark_3"), c!("dog_bark_4"), c!("dog_bark_5"), c!("dog_bark_6")],
        Sfx::Growl => &[c!("dog_growl_1"), c!("dog_growl_2"), c!("dog_growl_3"), c!("dog_growl_4")],
        Sfx::Chirp => &[c!("chirp_1"), c!("chirp_2")],
        Sfx::Laugh if female => &[c!("woman_laugh"), c!("woman_giggle_1"), c!("woman_giggle_2")],
        Sfx::Laugh => &[c!("man_laugh"), c!("man_giggle_1"), c!("man_giggle_2")],
        Sfx::Sneeze if female => &[c!("woman_sneeze")],
        Sfx::Sneeze => &[c!("man_sneeze")],
        Sfx::Cough if female => &[c!("woman_cough_1"), c!("woman_cough_2"), c!("woman_cough_3")],
        Sfx::Cough => &[c!("man_cough_1"), c!("man_cough_2")],
        Sfx::Kiss => &[c!("kiss1"), c!("kiss2"), c!("kiss3"), c!("kiss4")],
        Sfx::Whine => &[c!("dog_whine_1"), c!("dog_whine_2")],
        Sfx::Rustle => &[c!("rustle_1"), c!("rustle_2"), c!("rustle_3"), c!("rustle_4")],
        Sfx::Yowl => &[c!("cat_yowl_1"), c!("cat_yowl_2"), c!("cat_yowl_3"), c!("cat_fight_1")],
        Sfx::Dig => &[c!("dig_1"), c!("dig_2")],
        Sfx::Scratch => &[c!("dig_1", 1.6), c!("dig_2", 1.6)],
        Sfx::Sweep => &[c!("sweep_1"), c!("sweep_2")],
        Sfx::Type => &[c!("type_loop")],
        Sfx::Shutter => &[c!("shutter")],
        Sfx::Swish => &[c!("swish"), c!("swish", 1.15)],
        Sfx::Squeak => &[c!("squeak_1"), c!("squeak_2")],
        Sfx::Boing => &[c!("boing")],
        Sfx::Fart => &[c!("fart_1"), c!("fart_2"), c!("fart_3")],
        Sfx::Burp if female => &[c!("woman_burp_1"), c!("woman_burp_2")],
        Sfx::Burp => &[c!("burp_1"), c!("burp_2")],
        Sfx::Clap => &[c!("clap")],
        Sfx::Drink => &[c!("drink")],
        Sfx::Zip => &[c!("zip")],
        Sfx::Pant if female => &[c!("woman_pant_loop")],
        Sfx::Pant => &[c!("man_pant_loop")],
        Sfx::Ouch if female => &[c!("woman_ouch_1")],
        Sfx::Ouch => &[c!("ouch")],
        Sfx::Shower => &[c!("shower_loop")],
        Sfx::Talk if female => &[c!("woman_talk_1"), c!("woman_talk_2"), c!("woman_talk_3")],
        Sfx::Talk => &[c!("man_talk_1"), c!("man_talk_2"), c!("man_talk_3")],
        Sfx::Sing if female => &[c!("woman_sing_1"), c!("woman_sing_2"), c!("woman_sing_3")],
        Sfx::Sing => &[c!("man_sing_1"), c!("man_sing_2"), c!("man_sing_3")],
        Sfx::Sob if female => &[c!("woman_sob_1"), c!("woman_sob_2")],
        Sfx::Sob => &[c!("man_sob_1"), c!("man_sob_2")],
        Sfx::Rant if female => &[c!("woman_rant_1"), c!("woman_rant_2"), c!("woman_rant_3")],
        Sfx::Rant => &[c!("man_rant_1"), c!("man_rant_2"), c!("man_rant_3")],
        Sfx::Dizzy => &[c!("dizzy_1"), c!("dizzy_2")],
        Sfx::Vomit if female => &[c!("woman_retch_1"), c!("woman_retch_2")],
        Sfx::Vomit => &[c!("man_retch_1"), c!("man_retch_2")],
        Sfx::Hack => &[c!("hack_1"), c!("hack_2")],
        Sfx::Knock => &[c!("mo_1"), c!("mo_2"), c!("mo_3")],
        Sfx::Bowl => &[c!("bowl_1")],
        Sfx::Jingle => &[c!("jingle_1")],
        Sfx::Sea => &[c!("sea_loop")],
        Sfx::Birds => &[c!("birds_loop")],
        Sfx::Bells => &[c!("jingle_loop")],
        Sfx::Cluck => &[c!("hen_cluck_1"), c!("hen_cluck_2"), c!("hen_cluck_3")],
        Sfx::Quack => &[c!("duck_quack_1"), c!("duck_quack_2"), c!("duck_quack_3")],
        Sfx::Crow => &[c!("rooster_crow")],
        Sfx::Peep => &[c!("chirp_1", 1.08), c!("chirp_2", 1.08)],
        Sfx::Honk => &[c!("goose_honk")],
        Sfx::Moo => &[c!("cow_moo_1"), c!("cow_moo_2"), c!("cow_moo_3")],
        Sfx::Oink => &[c!("pig_oink_1"), c!("pig_oink_2"), c!("pig_oink_3")],
        Sfx::Bleat => &[c!("goat_bleat_1"), c!("goat_bleat_2")],
        Sfx::Baa => &[c!("sheep_baa_1"), c!("sheep_baa_2"), c!("sheep_baa_3")],
        Sfx::Neigh => &[c!("horse_neigh")],
        Sfx::MeowSad => &[c!("cat_meow_1", 0.92), c!("cat_meow_2", 0.92), c!("cat_meow_3", 0.92), c!("cat_meow_4", 0.92), c!("cat_meow_5", 0.92), c!("cat_meow_6", 0.92)],
    }
}

/// Who is making the sound.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Who {
    Person { female: bool },
    Animal(Species),
}

impl Who {
    /// One byte for the network: species index, or 100 / 101 for a man / woman.
    pub fn code(self) -> u8 {
        match self {
            Who::Person { female } => 100 + female as u8,
            Who::Animal(sp) => Species::ALL.iter().position(|s| *s == sp).unwrap_or(0) as u8,
        }
    }

    pub fn from_code(c: u8) -> Option<Who> {
        match c {
            100 | 101 => Some(Who::Person { female: c == 101 }),
            _ => Species::ALL.get(c as usize).map(|s| Who::Animal(*s)),
        }
    }
}

/// Seamless loop for a continuous sound (petting, eating, sleeping).
fn loop_clip(s: Sfx, who: Who) -> Option<&'static [u8]> {
    Some(match (s, who) {
        (Sfx::Purr, Who::Person { female: false }) => wav!("man_hum_loop"),
        (Sfx::Purr, Who::Person { female: true }) => wav!("woman_laugh_loop"),
        (Sfx::Purr, Who::Animal(Species::Cat)) => wav!("cat_purr_loop"),
        (Sfx::Purr, Who::Animal(Species::Dog)) => wav!("dog_whine_loop"),
        (Sfx::Purr, Who::Animal(Species::Rabbit)) => wav!("munch_loop"),
        (Sfx::Purr, Who::Animal(Species::Lizard | Species::Parrot | Species::Duck)) => wav!("chirp_loop"),
        (Sfx::Purr, Who::Animal(Species::Snake)) => wav!("rustle_loop"),
        (Sfx::Purr | Sfx::Munch, Who::Animal(Species::Roach)) => wav!("rustle_loop"),
        (Sfx::Munch, _) => wav!("munch_loop"),
        (Sfx::Snore, Who::Person { female: true }) => wav!("woman_snore_loop"),
        (Sfx::Snore, Who::Person { female: false }) => wav!("man_snore_loop"),
        (Sfx::Snore, Who::Animal(Species::Cat)) => wav!("cat_purr_loop"),
        (Sfx::Yowl, Who::Animal(Species::Cat)) => wav!("cat_fight_loop"),
        (Sfx::Type, Who::Person { .. }) => wav!("type_loop"),
        (Sfx::Pant, Who::Person { female: true }) => wav!("woman_pant_loop"),
        (Sfx::Pant, Who::Person { female: false }) => wav!("man_pant_loop"),
        (Sfx::Shower, Who::Person { .. }) => wav!("shower_loop"),
        (Sfx::Sea, _) => wav!("sea_loop"),
        (Sfx::Birds, _) => wav!("birds_loop"),
        (Sfx::Bells, _) => wav!("jingle_loop"),
        _ => return None,
    })
}

/// The speaker's own version of a sound; None = it makes no such sound.
fn voice(who: Who, s: Sfx) -> Option<Sfx> {
    use Sfx::*;
    // Things heard around the pet, the same whoever it is.
    if matches!(s, Knock | Bowl | Jingle | Sea | Birds | Bells | Cluck | Quack | Crow | Peep | Honk | Moo | Oink | Bleat | Baa | Neigh) {
        return Some(s);
    }
    let sp = match who {
        Who::Person { .. } => {
            return Some(match s {
                Happy => Laugh,
                Purr => Kiss,
                Meow => Hum,
                Hiss => Sad,
                Bark | Growl | Chirp | Whine | Rustle | Yowl | Dig | Scratch => return None,
                s => s,
            });
        }
        Who::Animal(sp) => sp,
    };
    if matches!(s, Laugh | Hum | Kiss | Sneeze | Cough | Yawn | Snore | Type | Shutter | Burp | Clap | Drink | Zip | Pant | Ouch | Shower | Talk | Sing) {
        return None;
    }
    let s = match s {
        Sob => Sad,
        Rant => Growl,
        Vomit => Hack,
        s => s,
    };
    Some(match (sp, s) {
        (Species::Cat, Sad) => MeowSad,
        (Species::Cat, Startle | Growl) => Hiss,
        (Species::Cat, s) => s,
        (Species::Dog, Meow | Startle) => Bark,
        (Species::Dog, Hiss | Yowl) => Growl,
        (Species::Dog, Sad | Purr) => Whine,
        (Species::Lizard, Meow | Startle | Purr) => Chirp,
        (Species::Lizard | Species::Roach, Hiss | Growl | Yowl) => Hiss,
        (Species::Rabbit, Growl | Yowl) => return None,
        (Species::Roach, Hack) => return None,
        // A snake glides without footsteps.
        (Species::Snake, Step) => return None,
        (Species::Snake, Startle | Hiss | Growl | Yowl) => Hiss,
        (Species::Snake, Meow | Purr) => Rustle,
        (Species::Roach, Meow | Startle | Purr) => Rustle,
        (Species::Parrot, Meow | Startle | Purr | Hiss | Growl | Yowl) => Chirp,
        (Species::Duck, Meow | Startle | Purr | Sad | Hiss | Growl | Yowl) => Quack,
        (_, Meow | Purr | Hiss | Sad | Startle) => return None,
        (_, s) => s,
    })
}

/// 16-bit samples of a mono WAV's data chunk.
fn samples(wav: &[u8]) -> Arc<[i16]> {
    let mut pos = 12;
    while pos + 8 <= wav.len() {
        let size = u32::from_le_bytes([wav[pos + 4], wav[pos + 5], wav[pos + 6], wav[pos + 7]]) as usize;
        if &wav[pos..pos + 4] == b"data" {
            let end = (pos + 8 + size).min(wav.len());
            return wav[pos + 8..end].chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]])).collect();
        }
        pos += 8 + size + (size & 1);
    }
    Arc::from(Vec::new())
}

struct Voice {
    data: Arc<[i16]>,
    /// Read position in samples; fractional when played faster or slower.
    pos: f64,
    /// Samples advanced per output sample (pitch / speed).
    rate: f64,
    gain: f32,
    looping: bool,
    /// The sound a one-shot plays, so the same sound does not pile up on itself.
    sfx: Option<Sfx>,
    level: f32,
    /// Level change per sample (fade in > 0, fade out < 0).
    fade: f32,
    /// Whose mouth it comes from (0 the main pet); None for things and for the surroundings.
    mouth: Option<u8>,
    /// 1 = heard, 0 = a loop held back while the same mouth makes another sound.
    duck: f32,
}

impl Voice {
    fn once(data: Arc<[i16]>, sfx: Option<Sfx>, mouth: Option<u8>) -> Voice {
        Voice { data, pos: 0.0, rate: 1.0, gain: 1.0, looping: false, sfx, level: 1.0, fade: 0.0, mouth, duck: 1.0 }
    }
}

#[derive(Default)]
struct Mix {
    voices: Vec<Voice>,
    master: f32,
    quit: bool,
}

#[derive(Default)]
struct Shared {
    mix: Mutex<Mix>,
    wake: Condvar,
}

impl Mix {
    /// Adds a one-shot; whatever else the same mouth was saying stops.
    fn say(&mut self, v: Voice) {
        self.shut(v.mouth);
        self.voices.push(v);
    }

    /// Fades out the one-shots coming from `mouth`.
    fn shut(&mut self, mouth: Option<u8>) {
        for v in self.voices.iter_mut().filter(|v| mouth.is_some() && v.mouth == mouth && !v.looping) {
            v.fade = -1.0 / (CUT * RATE as f32);
        }
    }

    /// Whether `s` is already heard, and not on its way out.
    fn has(&self, s: Sfx) -> bool {
        self.voices.iter().any(|v| v.sfx == Some(s) && v.fade >= 0.0)
    }

    fn render(&mut self, out: &mut [i16]) {
        let mut acc = vec![0f32; out.len()];
        let talking: Vec<u8> = self.voices.iter().filter(|v| !v.looping && v.fade >= 0.0).filter_map(|v| v.mouth).collect();
        for v in &mut self.voices {
            let n = v.data.len();
            let held = v.looping && v.mouth.is_some_and(|m| talking.contains(&m));
            let duck = if held { -1.0 } else { 1.0 } / (CUT * RATE as f32);
            for a in acc.iter_mut() {
                if v.pos >= n as f64 {
                    if !v.looping || n == 0 {
                        v.level = 0.0;
                        break;
                    }
                    v.pos -= n as f64;
                }
                v.level = (v.level + v.fade).min(1.0);
                if v.level <= 0.0 {
                    break;
                }
                let i = v.pos as usize;
                let f = (v.pos - i as f64) as f32;
                let s0 = v.data[i] as f32;
                let s1 = match v.data.get(i + 1) {
                    Some(&x) => x as f32,
                    None if v.looping => v.data[0] as f32,
                    None => 0.0,
                };
                *a += (s0 + (s1 - s0) * f) * v.gain * v.level * v.duck;
                v.duck = (v.duck + duck).clamp(0.0, 1.0);
                v.pos += v.rate;
            }
        }
        self.voices.retain(|v| v.level > 0.0);
        for (o, a) in out.iter_mut().zip(acc) {
            *o = (a * self.master).clamp(-32767.0, 32767.0) as i16;
        }
    }
}

/// Audio thread: keeps a few short buffers queued on the output device while anything plays,
/// and sleeps on a condition variable otherwise.
fn run(sh: Arc<Shared>) {
    let Some(mut out) = crate::win::AudioOut::open(RATE) else { return };
    loop {
        let busy = out.playing();
        {
            let mut m = sh.mix.lock().unwrap();
            if m.quit {
                break;
            }
            if m.voices.is_empty() && !busy {
                m = sh.wake.wait_while(m, |m| m.voices.is_empty() && !m.quit).unwrap();
                if m.quit {
                    break;
                }
            }
            out.fill(|buf| {
                if m.voices.is_empty() {
                    return false;
                }
                m.render(buf);
                LAST_HEARD.store(clock(), Ordering::Relaxed);
                true
            });
        }
        out.wait(40);
    }
}

/// Plays the built-in WAV sounds through a small mixer: several at once, plus one
/// continuous loop (purring while petted, munching, snoring) that never gaps.
pub struct Sound {
    pub enabled: bool,
    /// 0..1
    volume: f32,
    shared: Arc<Shared>,
    thread: Option<std::thread::JoinHandle<()>>,
    cache: Vec<Vec<Option<Arc<[i16]>>>>,
    last: [Option<Instant>; COUNT],
    /// Clip index played last per sound and voice, so the same one never plays twice in a row.
    last_clip: [usize; COUNT * 2],
    rng: Rng,
    pub who: Who,
    looped: Option<(Sfx, Who)>,
    /// The main pet's own recorded or uploaded voices, used instead of the built-in sounds.
    custom: std::collections::HashMap<Sfx, Arc<[i16]>>,
    /// Playing for the second pet: its voice stays built-in.
    as_other: bool,
}

impl Sound {
    pub fn new(enabled: bool, volume: f32) -> Self {
        Sound {
            enabled,
            volume: volume.clamp(0.0, 1.0),
            shared: Arc::new(Shared::default()),
            thread: None,
            cache: (0..COUNT * 2).map(|_| Vec::new()).collect(),
            last: [None; COUNT],
            last_clip: [usize::MAX; COUNT * 2],
            rng: Rng::new(),
            who: Who::Animal(Species::Cat),
            looped: None,
            custom: Default::default(),
            as_other: false,
        }
    }

    fn with_mix(&mut self, f: impl FnOnce(&mut Mix)) {
        if self.thread.is_none() {
            let sh = self.shared.clone();
            self.thread = std::thread::Builder::new().name("audio".into()).spawn(move || run(sh)).ok();
        }
        let mut m = self.shared.mix.lock().unwrap();
        m.master = self.volume;
        f(&mut m);
        drop(m);
        self.shared.wake.notify_one();
    }

    pub fn set_volume(&mut self, v: f32) {
        self.volume = v.clamp(0.0, 1.0);
        if self.thread.is_some() {
            self.shared.mix.lock().unwrap().master = self.volume;
        }
    }

    pub fn stop(&mut self) {
        self.looped = None;
        if self.thread.is_some() {
            self.shared.mix.lock().unwrap().voices.clear();
        }
    }

    /// Uses a recorded voice for an action (None goes back to the built-in sound).
    pub fn set_custom(&mut self, s: Sfx, data: Option<Arc<[i16]>>) {
        match data {
            Some(d) => self.custom.insert(s, d),
            None => self.custom.remove(&s),
        };
        // A running loop picks the new voice up on its next change.
        self.looped = None;
    }

    /// Plays samples once, even with sounds switched off (a preview the user asked for).
    pub fn preview(&mut self, data: Arc<[i16]>) {
        let own = self.volume;
        self.volume = self.volume.max(0.6);
        self.with_mix(|m| m.voices.push(Voice::once(data, None, None)));
        self.volume = own;
    }

    /// Plays a heard phrase back at `rate` times the speed (higher and quicker). Returns how
    /// long it lasts, 0 when sounds are off.
    pub fn mimic(&mut self, data: Arc<[i16]>, rate: f32) -> f32 {
        if !self.enabled || self.volume <= 0.0 || data.is_empty() {
            return 0.0;
        }
        let secs = data.len() as f32 / RATE as f32 / rate;
        self.with_mix(|m| m.say(Voice { rate: rate as f64, ..Voice::once(data, None, Some(0)) }));
        secs
    }

    /// Something is playing right now.
    pub fn busy(&self) -> bool {
        self.thread.is_some() && !self.shared.mix.lock().unwrap().voices.is_empty()
    }

    /// Plays the built-in sound of an action once, even with sounds switched off.
    pub fn preview_sfx(&mut self, s: Sfx) {
        let (on, vol) = (self.enabled, self.volume);
        self.enabled = true;
        self.volume = vol.max(0.6);
        self.last = [None; COUNT];
        self.play(s);
        self.enabled = on;
        self.volume = vol;
    }

    pub fn play(&mut self, s: Sfx) {
        if !self.enabled || self.volume <= 0.0 {
            return;
        }
        if let Some(data) = self.custom.get(&s).filter(|_| !self.as_other).cloned() {
            if self.last[s as usize].is_some_and(|t| t.elapsed() < Duration::from_secs_f32(0.15)) {
                return;
            }
            self.last[s as usize] = Some(Instant::now());
            self.with_mix(|m| {
                if !m.has(s) {
                    m.say(Voice::once(data, Some(s), from_mouth(s).then_some(0)));
                }
            });
            return;
        }
        let asked = s;
        let Some(s) = voice(self.who, s) else { return };
        let mouth = (from_mouth(asked) || from_mouth(s)).then_some(if self.as_other { 1 + self.who.code() } else { 0 });
        // Struck instruments sound on every hit, however fast the user plays them.
        let struck = matches!(s, Sfx::Knock | Sfx::Bowl);
        let gap = if s == Sfx::Step { 0.35 } else if struck { 0.02 } else { 0.15 };
        if self.last[s as usize].is_some_and(|t| t.elapsed() < Duration::from_secs_f32(gap)) {
            return;
        }
        self.last[s as usize] = Some(Instant::now());
        let female = matches!(self.who, Who::Person { female: true });
        let list = clips(s, female);
        let key = s as usize * 2 + female as usize;
        let mut i = (self.rng.next_u64() % list.len() as u64) as usize;
        if i == self.last_clip[key] && list.len() > 1 {
            i = (i + 1 + (self.rng.next_u64() % (list.len() as u64 - 1)) as usize) % list.len();
        }
        self.last_clip[key] = i;
        let slot = &mut self.cache[key];
        if slot.len() < list.len() {
            slot.resize(list.len(), None);
        }
        let (bytes, base) = list[i];
        let data = slot[i].get_or_insert_with(|| samples(bytes)).clone();
        // Voices only drift a hair in pitch (more would sound like another animal);
        // objects such as steps and balls vary more.
        let object = matches!(s, Sfx::Step | Sfx::Drop | Sfx::Play | Sfx::Splash | Sfx::Coin | Sfx::Munch);
        let wobble = if object { 0.05 } else { 0.015 };
        let rate = (base * (1.0 + (self.rng.f32() * 2.0 - 1.0) * wobble)) as f64;
        let gain = if s == Sfx::Step { 0.35 } else { 1.0 } * (0.9 + self.rng.f32() * 0.1);
        self.with_mix(|m| {
            if struck {
                // The last hit dies away quickly under the new one: a knock is cut short (crisp
                // when played fast), a bell keeps ringing a moment.
                let secs = if s == Sfx::Knock { 0.02 } else { 0.4 };
                for v in m.voices.iter_mut().filter(|v| v.sfx == Some(s) && v.fade >= 0.0) {
                    v.fade = -1.0 / (secs * RATE as f32);
                }
            } else if !object && m.has(s) {
                // A voice does not start again over itself: no meows or barks stacked on each other.
                return;
            }
            // Never more than a handful at once: drop the oldest one-shot.
            if m.voices.iter().filter(|v| !v.looping).count() >= 5 {
                if let Some(j) = m.voices.iter().position(|v| !v.looping) {
                    m.voices.remove(j);
                }
            }
            m.say(Voice { rate, gain, ..Voice::once(data, Some(s), mouth) });
        });
    }

    /// Plays a sound in someone else's voice (the second pet).
    /// A sound of another user's pet: its owner's recording when we have one, else the
    /// built-in voice of `who`.
    pub fn play_other(&mut self, who: Who, s: Sfx, recorded: Option<Arc<[i16]>>) {
        let Some(data) = recorded else { return self.play_as(who, s) };
        if !self.enabled || self.volume <= 0.0 || self.last[s as usize].is_some_and(|t| t.elapsed() < Duration::from_secs_f32(0.15)) {
            return;
        }
        self.last[s as usize] = Some(Instant::now());
        self.with_mix(|m| {
            if !m.has(s) {
                m.say(Voice::once(data, Some(s), from_mouth(s).then_some(1 + who.code())));
            }
        });
    }

    pub fn play_as(&mut self, who: Who, s: Sfx) {
        let own = self.who;
        self.who = who;
        self.as_other = true;
        self.play(s);
        self.as_other = false;
        self.who = own;
    }

    /// The continuous sound to keep running (None stops it); cross-fades on change.
    pub fn set_loop(&mut self, s: Option<Sfx>) {
        let want = if self.enabled && self.volume > 0.0 { s.map(|s| (s, self.who)) } else { None };
        if want == self.looped {
            return;
        }
        self.looped = want;
        if self.thread.is_none() && want.is_none() {
            return;
        }
        let data = want.and_then(|(s, who)| self.custom.get(&s).cloned().or_else(|| loop_clip(s, who).map(samples)));
        let step = 1.0 / (0.25 * RATE as f32);
        let mouth = want.filter(|(s, _)| from_mouth(*s)).map(|_| 0);
        self.with_mix(|m| {
            for v in m.voices.iter_mut().filter(|v| v.looping) {
                v.fade = -1.0 / (CUT * RATE as f32);
            }
            if let Some(data) = data {
                m.shut(mouth);
                m.voices.push(Voice { gain: 0.55, looping: true, level: 0.0, fade: step, ..Voice::once(data, None, mouth) });
            }
        });
    }
}

impl Drop for Sound {
    fn drop(&mut self) {
        if let Some(t) = self.thread.take() {
            self.shared.mix.lock().unwrap().quit = true;
            self.shared.wake.notify_one();
            let _ = t.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn people_have_a_mans_and_a_womans_voice() {
        use Sfx::*;
        for s in [Yawn, Sad, Hum, Startle, Burp, Ouch, Laugh, Sneeze, Cough, Snore, Pant, Talk, Sing, Sob, Rant] {
            let man: Vec<*const u8> = clips(s, false).iter().map(|c| c.0.as_ptr()).collect();
            assert!(clips(s, true).iter().all(|c| !man.contains(&c.0.as_ptr())), "{s:?} reuses the man's recording");
        }
    }

    #[test]
    fn every_sound_is_a_short_mono_wav() {
        for i in 0..COUNT {
            let s: Sfx = unsafe { std::mem::transmute(i as u8) };
            for female in [false, true] {
                for &(w, rate) in clips(s, female) {
                    assert!((0.5..=2.0).contains(&rate), "{s:?} rate {rate}");
                    assert_eq!(&w[..4], b"RIFF");
                    assert_eq!(&w[8..12], b"WAVE");
                    assert_eq!(u16::from_le_bytes([w[22], w[23]]), 1, "{s:?} mono");
                    assert!(w.len() < 400_000, "{s:?} {} bytes", w.len());
                    assert!(!samples(w).is_empty(), "{s:?} has samples");
                }
            }
        }
    }

    #[test]
    fn loops_wrap_without_gaps() {
        let mut m = Mix { master: 1.0, ..Default::default() };
        let data: Arc<[i16]> = Arc::from(vec![1000i16; 100]);
        m.voices.push(Voice { looping: true, ..Voice::once(data, None, None) });
        let mut out = vec![0i16; 1024];
        m.render(&mut out);
        assert!(out.iter().all(|&s| s == 1000));
        assert_eq!(m.voices.len(), 1);
    }

    #[test]
    fn a_pet_makes_one_sound_with_its_mouth_at_a_time() {
        let flat = |v: i16| -> Arc<[i16]> { Arc::from(vec![v; RATE as usize]) };
        let mut m = Mix { master: 1.0, ..Default::default() };
        let mut out = vec![0i16; RATE as usize / 5];
        m.say(Voice::once(flat(1000), Some(Sfx::Hum), Some(0)));
        m.say(Voice::once(flat(100), Some(Sfx::Step), None));
        m.say(Voice::once(flat(10), Some(Sfx::Meow), Some(3)));
        m.say(Voice::once(flat(2000), Some(Sfx::Laugh), Some(0)));
        assert!(!m.has(Sfx::Hum) && m.has(Sfx::Laugh));
        m.render(&mut out);
        assert_eq!(*out.last().unwrap(), 2110, "the whistle is gone, steps and other pets are not");

        // A loop waits for the one-shot over it and comes back afterwards.
        let mut m = Mix { master: 1.0, ..Default::default() };
        m.voices.push(Voice { looping: true, ..Voice::once(flat(500), None, Some(0)) });
        m.say(Voice::once(Arc::from(vec![2000i16; RATE as usize / 5]), Some(Sfx::Laugh), Some(0)));
        m.render(&mut out);
        assert_eq!(*out.last().unwrap(), 2000);
        m.render(&mut out);
        m.render(&mut out);
        assert_eq!(*out.last().unwrap(), 500);
    }

    #[test]
    fn animals_keep_their_own_voices() {
        assert_eq!(voice(Who::Animal(Species::Dog), Sfx::Meow), Some(Sfx::Bark));
        assert_eq!(voice(Who::Animal(Species::Rabbit), Sfx::Meow), None);
        assert_eq!(voice(Who::Animal(Species::Cat), Sfx::Laugh), None);
        assert_eq!(voice(Who::Person { female: true }, Sfx::Happy), Some(Sfx::Laugh));
        for sp in Species::ALL {
            assert!(loop_clip(Sfx::Purr, Who::Animal(sp)).is_some(), "{sp:?} petting loop");
        }
    }
}
