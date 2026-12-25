use super::*;
use crate::music::{Beat, Groove};

/// Placeholder sequence while dancing: the pose is picked beat by beat (see `dance_key`).
const DANCE_HOLD: Seq = &[(Key::Stand, 1.0)];
/// Takes a bow when the music is over.
const BOW: Seq = &[(Key::Happy, 0.5), (Key::Kneel, 0.9), (Key::Stand, 0.3)];
/// Seconds without music (the gap between two songs) before the pet stops.
const SONG_GAP: f32 = 5.0;
/// Seconds an ordered dance goes on with no music, to a tune the pet hums itself.
const OWN_TUNE: f32 = 20.0;
/// Energy under which the pet sits down and only sways, and under which it stops.
const WORN: f32 = 18.0;
const SPENT: f32 = 8.0;

/// Moves of two poses, one pose a beat, a move a bar of four beats.
type Moves = &'static [[Key; 2]];
const PERSON_DANCE: Moves = &[
    [Key::ArmsUp, Key::Squat],
    [Key::ArmsOut, Key::Stand],
    [Key::Pose, Key::Tilt],
    [Key::Wave0, Key::Wave1],
    [Key::Punch, Key::Stand],
    [Key::Happy, Key::Squat],
    [Key::Kick, Key::Stand],
];
const PERSON_HOUSE: Moves = &[[Key::ArmsUp, Key::Stand], [Key::Punch, Key::Squat], [Key::Walk0, Key::Walk2], [Key::ArmsOut, Key::Squat], [Key::Walk1, Key::Walk3]];
const PERSON_SWAY: Moves = &[[Key::Shake0, Key::Shake1], [Key::Nod, Key::Stand], [Key::Tilt, Key::Stand], [Key::Wave0, Key::Wave1]];
const PERSON_CALM: Moves = &[[Key::SitSway0, Key::SitSway1], [Key::SitSway0, Key::SitBlink], [Key::SitSway1, Key::SitSway0]];
const ANIMAL_DANCE: Moves = &[
    [Key::Beg, Key::Stand],
    [Key::Happy, Key::Shake0],
    [Key::Shake0, Key::Shake1],
    [Key::Paw, Key::Stand],
    [Key::Beg, Key::Happy],
    [Key::Tail, Key::Happy],
];
const ANIMAL_HOUSE: Moves = &[[Key::Beg, Key::Happy], [Key::Shake0, Key::Shake1], [Key::Walk0, Key::Walk2], [Key::Paw, Key::Beg]];
const ANIMAL_SWAY: Moves = &[[Key::Shake0, Key::Shake1], [Key::Tail, Key::Stand], [Key::Happy, Key::Stand]];
const ANIMAL_CALM: Moves = &[[Key::SitSway0, Key::SitSway1], [Key::Loaf, Key::LoafBlink], [Key::SitSway1, Key::SitBlink]];

impl Pet {
    /// What the music makes the pet do, with a tired pet only swaying along.
    pub(super) fn groove(&self) -> Groove {
        let g = self.music.map_or(self.own_groove, |b| b.groove);
        match g {
            Groove::Dance | Groove::House if self.brain.energy < WORN => Groove::Calm,
            Groove::Dance if self.brain.energy < 35.0 => Groove::Sway,
            g => g,
        }
    }

    /// Effort of dancing to `groove`.
    pub(super) fn dance_effort(&self) -> Effort {
        match self.groove() {
            Groove::Dance | Groove::House => Effort::Heavy,
            Groove::Sway => Effort::Light,
            Groove::Calm => Effort::Rest,
        }
    }

    /// Music is on: a pet with nothing better to do gets up and dances, or sways and hums along.
    pub(super) fn hear_music(&mut self, dt: f32, props: &mut Props, mis: &mut Mischief, rng: &mut Rng) {
        self.dance_cd -= dt;
        let Some(b) = self.music else { return };
        let free = matches!(self.mode, Mode::Idle | Mode::Walk | Mode::Sit | Mode::Loaf | Mode::Lie | Mode::Groom);
        if !free
            || self.activity != Activity::None
            || self.dance_cd > 0.0
            || self.ordered
            || self.manual
            || self.ground.is_none()
            || self.bedtime
            || self.unwell()
            || self.needs.begging()
            || self.brain.energy < WORN + 5.0
        {
            return;
        }
        self.begin_dance(b.groove, props, mis, rng);
    }

    /// The user asks for a dance: to the music playing, or to a tune of its own.
    pub fn start_dance(&mut self, props: &mut Props, mis: &mut Mischief, rng: &mut Rng) {
        self.touched();
        self.begin_dance(Groove::Dance, props, mis, rng);
        self.ordered = true;
        self.left = OWN_TUNE;
    }

    fn begin_dance(&mut self, g: Groove, props: &mut Props, mis: &mut Mischief, rng: &mut Rng) {
        self.begin_activity(Activity::Dance, props, mis);
        self.phase = PH_MAIN;
        self.own_groove = g;
        self.quiet_t = 0.0;
        self.beat_n = 0;
        self.beat_phase = 0.0;
        self.dance_move = 0;
        self.dance_t = 0.0;
        self.dance_said = false;
        self.play(DANCE_HOLD, true, 999.0);
        self.say(match self.groove() {
            Groove::Calm if self.brain.emo.sadness > 0.35 => Topic::SadSong,
            Groove::Calm => Topic::MusicCalm,
            Groove::Sway => Topic::MusicSway,
            Groove::Dance => Topic::MusicDance,
            Groove::House => Topic::MusicHouse,
        });
        if matches!(g, Groove::Dance | Groove::House) {
            self.sfx(Sfx::Happy);
            self.hearts(1, rng);
        }
        self.spawn(Glyph::Note, 4.0, -8.0, 2.0, -8.0, 1.4);
    }

    /// Dancing: a pose on every beat, bouncing in time, notes and sparkles; it makes the pet
    /// happier and hungrier, and tires it out.
    pub(super) fn do_dance(&mut self, dt: f32, props: &mut Props, rng: &mut Rng) {
        if matches!(self.mode, Mode::Drag | Mode::Air | Mode::Climb) {
            return;
        }
        let beat = self.music;
        // The gap between songs, or an ordered dance running out without music.
        if beat.is_none() {
            self.quiet_t += dt;
            self.left -= dt;
        } else {
            self.quiet_t = 0.0;
        }
        if self.bedtime && !self.ordered {
            self.stop_dance(props, rng, false);
            return;
        }
        let over = if self.ordered && beat.is_none() { self.left <= 0.0 } else { self.quiet_t > SONG_GAP };
        if over || self.needs.begging() || self.brain.energy < SPENT || self.pending_poop {
            let tired = self.brain.energy < SPENT;
            self.stop_dance(props, rng, tired);
            return;
        }
        if self.mode != Mode::Act {
            self.play(DANCE_HOLD, true, 999.0);
        }
        let period = beat.map_or(0.5, |b| b.period.clamp(0.3, 1.4));
        // Beats come from the music; without it the pet keeps its own time.
        let phase = match beat {
            Some(Beat { phase, .. }) => phase,
            None => (self.beat_phase + dt / period).fract(),
        };
        let on_beat = phase < self.beat_phase - 0.3;
        self.beat_phase = phase;
        let g = self.groove();
        let human = self.human;
        let moves = match (g, human) {
            (Groove::Calm, true) => PERSON_CALM,
            (Groove::Calm, false) => ANIMAL_CALM,
            (Groove::Sway, true) => PERSON_SWAY,
            (Groove::Sway, false) => ANIMAL_SWAY,
            (Groove::Dance, true) => PERSON_DANCE,
            (Groove::Dance, false) => ANIMAL_DANCE,
            (Groove::House, true) => PERSON_HOUSE,
            (Groove::House, false) => ANIMAL_HOUSE,
        };
        if on_beat {
            self.beat_n += 1;
            if self.beat_n % 4 == 0 {
                self.dance_move = (rng.f32() * moves.len() as f32) as usize;
                // Turns around now and then (a 3D figure spins with it).
                if matches!(g, Groove::Dance | Groove::House) && rng.chance(0.3) {
                    self.facing = -self.facing;
                }
            }
            self.beat_fx(g, rng);
        }
        let mv = moves[self.dance_move % moves.len()];
        let mut key = mv[(self.beat_n % 2) as usize];
        // A hop on the last beat of some bars.
        let hop = g == Groove::Dance && self.beat_n % 8 == 7;
        if hop {
            key = Key::Air;
        }
        self.dance_key = Some(key);
        // Down on the beat, up between: harder for louder, faster music.
        let energy = beat.map_or(0.7, |b| 0.6 + 0.4 * b.energy);
        let lift = match g {
            Groove::Calm => 0.0,
            Groove::Sway => 1.0,
            Groove::Dance => 2.5,
            Groove::House => 3.0,
        } * energy
            * if hop { 2.5 } else { 1.0 };
        let up = -lift * (std::f32::consts::PI * phase).sin();
        self.sink = up;
        self.sink_to = up;
        // Shuffles sideways while stepping, turning back at the edges.
        if matches!(key, Key::Walk0 | Key::Walk1 | Key::Walk2 | Key::Walk3) {
            if let Some(gr) = self.ground {
                let step = self.walk_speed() * 0.6 * dt * self.facing;
                let (l, r) = (gr.left as f32 + self.half_w, gr.right as f32 - self.half_w);
                if l < r {
                    self.x = (self.x + step).clamp(l, r);
                    if self.x <= l || self.x >= r {
                        self.facing = -self.facing;
                    }
                }
            }
        }
        self.dance_stats(dt, g, rng);
    }

    /// Notes, sparkles, a tear for a sad song, humming: once a beat at most.
    fn beat_fx(&mut self, g: Groove, rng: &mut Rng) {
        let notes = match g {
            Groove::Calm => 0.35,
            Groove::Sway => 0.5,
            _ => 0.7,
        };
        if rng.chance(notes) {
            self.spawn(Glyph::Note, rng.range(-10.0, 8.0), -8.0, rng.range(-3.0, 3.0), -8.0, 1.4);
        }
        if g == Groove::House && rng.chance(0.3) {
            self.sparkles(rng);
        }
        match g {
            Groove::Calm => {
                // Hums along; a sad pet may shed a tear over a sad song.
                if rng.chance(0.06) {
                    if self.human {
                        self.sfx(if rng.chance(0.5) { Sfx::Hum } else { Sfx::Sing });
                    } else if self.species == Species::Cat {
                        // Other animals would whine or chirp: they only sway along.
                        self.sfx(Sfx::Purr);
                    }
                }
                if self.brain.emo.sadness > 0.3 && rng.chance(0.05) {
                    self.tear(rng);
                }
            }
            _ if self.human && rng.chance(0.02) => self.sfx(Sfx::Sing),
            _ => {}
        }
        if self.needs.mood > 80.0 && rng.chance(0.05) {
            self.hearts(1, rng);
        }
    }

    /// Dancing makes the pet happy and bored no more, but hungry sooner.
    fn dance_stats(&mut self, dt: f32, g: Groove, rng: &mut Rng) {
        let (mood, hunger) = match g {
            Groove::Calm => (0.08, 0.0),
            Groove::Sway => (0.15, 0.5),
            Groove::Dance => (0.3, 1.5),
            Groove::House => (0.35, 2.0),
        };
        let speed = self.needs.speed;
        self.needs.bump(mood * dt * speed);
        self.needs.burn(dt, hunger);
        let e = &mut self.brain.emo;
        e.boredom = (e.boredom - 0.02 * dt).max(0.0);
        e.sadness = (e.sadness - 0.004 * dt).max(0.0);
        if g != Groove::Calm {
            e.excitement = (e.excitement + 0.08 * dt).min(1.0);
        }
        self.dance_t += dt;
        if self.dance_t > 60.0 && !self.dance_said {
            self.dance_said = true;
            self.brain.feel(Feel::Played);
            if self.brain.energy < WORN {
                self.say(Topic::DanceTired);
            }
        }
        // Now and then it says something about the music.
        if self.dance_t > 20.0 && rng.chance(dt / 75.0) {
            self.say(match g {
                Groove::Calm if self.brain.emo.sadness > 0.35 => Topic::SadSong,
                Groove::Calm => Topic::MusicCalm,
                Groove::Sway => Topic::MusicSway,
                Groove::Dance => Topic::MusicDance,
                Groove::House => Topic::MusicHouse,
            });
        }
    }

    /// The music is over (or the pet is worn out): a bow, and a rest before the next dance.
    fn stop_dance(&mut self, props: &mut Props, rng: &mut Rng, tired: bool) {
        self.finish_activity(props);
        self.dance_key = None;
        self.sink = 0.0;
        self.sink_to = 0.0;
        if tired {
            self.dance_cd = 180.0;
            self.say(Topic::DanceTired);
            self.set_mode(Mode::Sit, rng.range(6.0, 10.0));
            return;
        }
        self.dance_cd = 15.0;
        if self.dance_t > 10.0 {
            self.say(Topic::MusicOver);
            self.play(BOW, false, 0.0);
        } else {
            self.set_mode(Mode::Idle, 1.0);
        }
    }
}
