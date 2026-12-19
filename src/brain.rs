use crate::life::{Stage, Temper};
use crate::needs::Needs;
use crate::rng::Rng;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Personality {
    /// Sleeps a lot, moves little.
    Lazy,
    /// Runs, jumps and exercises often.
    Active,
    /// Plays with the cursor and the app UI a lot.
    Playful,
    /// Startles easily, keeps to the screen corners.
    Shy,
    /// Keeps coming to the cursor.
    Clingy,
    /// Sometimes ignores the user.
    Aloof,
}

impl Personality {
    pub const ALL: [Personality; 6] = [
        Personality::Lazy,
        Personality::Active,
        Personality::Playful,
        Personality::Shy,
        Personality::Clingy,
        Personality::Aloof,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Personality::Lazy => "Lười biếng",
            Personality::Active => "Năng động",
            Personality::Playful => "Tinh nghịch",
            Personality::Shy => "Nhút nhát",
            Personality::Clingy => "Bám người",
            Personality::Aloof => "Kiêu kỳ",
        }
    }

    pub fn from_index(i: usize) -> Self {
        Personality::ALL[i % Personality::ALL.len()]
    }
}

/// Everything the pet can decide to do on its own when it has nothing to do.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Behavior {
    Idle,
    Wander,
    Sit,
    Lie,
    Groom,
    Loaf,
    Nap,
    Jump,
    Climb,
    Stretch,
    Mischief,
    Yarn,
    ChaseBall,
    ToyMouse,
    CarryCursor,
    LieOnCursor,
    WatchCursor,
    ChaseCursor,
    /// Walks up to the cursor asking to play.
    Approach,
    /// Waves / wags at the user.
    Greet,
    /// Suddenly stares straight at the user.
    Stare,
    Gift,
    Exercise,
    Work,
    Gaming,
    BedSleep,
    /// Make-up and hair at the dressing table (or a quick tidy-up).
    Beauty,
    /// Lets one rip, then looks around as if nothing happened.
    Fart,
    /// Keeps its distance from a user it does not like.
    Avoid,
}

const COUNT: usize = Behavior::Avoid as usize + 1;

impl Behavior {
    fn active(self) -> bool {
        matches!(
            self,
            Behavior::Wander
                | Behavior::Jump
                | Behavior::Climb
                | Behavior::Yarn
                | Behavior::ChaseBall
                | Behavior::ToyMouse
                | Behavior::CarryCursor
                | Behavior::ChaseCursor
                | Behavior::Exercise
                | Behavior::Mischief
        )
    }
    fn play(self) -> bool {
        matches!(
            self,
            Behavior::Yarn
                | Behavior::ChaseBall
                | Behavior::ToyMouse
                | Behavior::CarryCursor
                | Behavior::LieOnCursor
                | Behavior::ChaseCursor
                | Behavior::Mischief
                | Behavior::Gaming
        )
    }
    fn restful(self) -> bool {
        matches!(self, Behavior::Nap | Behavior::Lie | Behavior::Loaf | Behavior::BedSleep | Behavior::Sit)
    }

    /// Seconds before the same behavior may be picked again.
    fn cooldown(self) -> f32 {
        match self {
            Behavior::Gift => 420.0,
            Behavior::BedSleep => 600.0,
            Behavior::Exercise | Behavior::Work | Behavior::Gaming | Behavior::Beauty => 240.0,
            Behavior::CarryCursor | Behavior::LieOnCursor => 120.0,
            Behavior::Stare | Behavior::Greet | Behavior::Approach => 75.0,
            Behavior::Yarn | Behavior::ChaseBall | Behavior::ToyMouse => 60.0,
            _ => 0.0,
        }
    }
}

/// Emotions, 0..1. Happiness follows the mood stat; the others react to events and drift back.
#[derive(Clone, Copy, Debug, Default)]
pub struct Emotions {
    pub happiness: f32,
    pub sadness: f32,
    pub anger: f32,
    pub sleepiness: f32,
    pub curiosity: f32,
    pub excitement: f32,
    pub boredom: f32,
    pub loneliness: f32,
    pub shyness: f32,
}

/// How hard the pet is working this tick (drives energy).
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Effort {
    Sleep,
    Rest,
    Light,
    Heavy,
}

/// Emotion events fed by the pet's code.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Feel {
    Petted,
    Teased,
    Played,
    Fed,
    Cleaned,
    Startled,
    Novelty,
    Lost,
    Won,
    /// Complimented or told it is loved.
    Praised,
    Insulted,
}

/// Personality, emotions, energy and affection; picks what to do next.
pub struct Brain {
    pub personality: Personality,
    pub emo: Emotions,
    /// 0 = exhausted, 100 = full of energy.
    pub energy: f32,
    /// Closeness to the user, 0..100.
    pub affection: f32,
    /// Life stage: shapes what the pet likes doing and how quickly it tires.
    pub stage: Stage,
    /// What the user's handling has taught the pet so far (see `life::Temper`).
    pub temper: Temper,
    recent: [Option<Behavior>; 5],
    cooldowns: [f32; COUNT],
}

impl Brain {
    pub fn new(personality: Personality, energy: f32, affection: f32) -> Self {
        Brain {
            personality,
            emo: Emotions { curiosity: 0.4, ..Default::default() },
            energy,
            affection,
            stage: Stage::Adult,
            temper: Temper::seeded(personality),
            recent: [None; 5],
            cooldowns: [0.0; COUNT],
        }
    }

    pub fn tired(&self) -> bool {
        self.energy < 25.0
    }

    /// `user_idle`: seconds since the user last touched the pet; `night`: local late-night hours.
    pub fn update(&mut self, dt: f32, needs: &Needs, effort: Effort, user_idle: f32, night: bool) {
        let rate = match effort {
            Effort::Sleep => 0.35,
            Effort::Rest => -0.004,
            Effort::Light => -0.015,
            Effort::Heavy => -0.09,
        };
        // Babies and old pets run out of energy sooner.
        let drain = if matches!(self.stage, Stage::Baby | Stage::Elder) && rate < 0.0 { 1.4 } else { 1.0 };
        self.energy = (self.energy + rate * drain * dt).clamp(0.0, 100.0);
        self.temper.update(dt, self.stage, user_idle, effort == Effort::Sleep, effort == Effort::Heavy);
        // Fondness fades without attention: slowly after 5 minutes, up to ~45 points an hour
        // after half an hour alone.
        if user_idle > 300.0 {
            let k = ((user_idle - 300.0) / 1500.0).clamp(0.0, 1.0);
            self.affection = (self.affection - (0.003 + 0.0095 * k) * dt).max(0.0);
        }
        let e = &mut self.emo;
        e.happiness = needs.mood / 100.0;
        let neglect = ((user_idle - 300.0) / 1200.0).clamp(0.0, 1.0);
        let sad_target = (neglect * 0.6 + (1.0 - needs.mood / 100.0) * 0.4).clamp(0.0, 1.0);
        e.sadness += (sad_target - e.sadness).clamp(-0.01 * dt, 0.01 * dt);
        e.anger = (e.anger - 0.02 * dt).max(if needs.angry() { 0.5 } else { 0.0 });
        e.sleepiness = (1.0 - self.energy / 100.0 + if night { 0.2 } else { 0.0 }).clamp(0.0, 1.0);
        e.curiosity += (0.4 - e.curiosity) * (0.02 * dt).min(1.0);
        e.excitement = (e.excitement - 0.05 * dt).max(0.0);
        let lonely = ((user_idle - 300.0) / 1500.0).clamp(0.0, 1.0);
        e.loneliness += (lonely - e.loneliness).clamp(-0.05 * dt, 0.005 * dt);
        e.shyness = (e.shyness - 0.05 * dt).max(0.0);
        if user_idle > 60.0 && effort != Effort::Sleep {
            e.boredom = (e.boredom + 0.004 * dt).min(1.0);
        }
        for c in &mut self.cooldowns {
            *c -= dt;
        }
    }

    pub fn feel(&mut self, f: Feel) {
        self.temper.feel(f, self.stage);
        let e = &mut self.emo;
        match f {
            Feel::Petted => {
                e.boredom = (e.boredom - 0.05).max(0.0);
                e.sadness = (e.sadness - 0.03).max(0.0);
                self.affection = (self.affection + 0.4).min(100.0);
            }
            Feel::Teased => {
                e.anger = (e.anger + 0.15).min(1.0);
                self.affection = (self.affection - 0.5).max(0.0);
            }
            Feel::Played => {
                e.boredom = (e.boredom - 0.5).max(0.0);
                e.excitement = (e.excitement + 0.4).min(1.0);
                self.affection = (self.affection + 1.0).min(100.0);
            }
            Feel::Fed => {
                e.excitement = (e.excitement + 0.3).min(1.0);
                self.affection = (self.affection + 2.0).min(100.0);
            }
            Feel::Cleaned => self.affection = (self.affection + 2.0).min(100.0),
            Feel::Startled => e.excitement = (e.excitement + 0.2).min(1.0),
            Feel::Novelty => e.curiosity = (e.curiosity + 0.3).min(1.0),
            Feel::Lost => {
                e.sadness = (e.sadness + 0.2).min(1.0);
                e.anger = (e.anger + 0.1).min(1.0);
            }
            Feel::Won => e.excitement = (e.excitement + 0.6).min(1.0),
            Feel::Praised => {
                e.shyness = (e.shyness + 0.6).min(1.0);
                e.sadness = (e.sadness - 0.2).max(0.0);
                e.loneliness = 0.0;
                self.affection = (self.affection + 2.0).min(100.0);
            }
            Feel::Insulted => {
                e.sadness = (e.sadness + 0.25).min(1.0);
                e.anger = (e.anger + 0.2).min(1.0);
                self.affection = (self.affection - 2.0).max(0.0);
            }
        }
    }

    /// Weight of a behavior for this pet right now (0 = never).
    fn weight(&self, b: Behavior, base: f32) -> f32 {
        use Behavior::*;
        use Personality::*;
        let p = self.personality;
        let pick = |m: &[(Personality, f32)]| m.iter().find(|(q, _)| *q == p).map(|x| x.1).unwrap_or(1.0);
        let mut w = base
            * match b {
                Nap | BedSleep => pick(&[(Lazy, 3.0), (Active, 0.4)]),
                Lie | Loaf => pick(&[(Lazy, 2.0), (Active, 0.5), (Shy, 1.3)]),
                Sit => pick(&[(Lazy, 1.3), (Aloof, 1.5), (Shy, 1.3)]),
                Wander => pick(&[(Lazy, 0.6), (Active, 1.5)]),
                Jump | Climb => pick(&[(Lazy, 0.4), (Active, 2.0), (Shy, 0.6)]),
                Exercise => pick(&[(Lazy, 0.3), (Active, 3.0)]),
                Mischief | CarryCursor => pick(&[(Playful, 3.0), (Shy, 0.4), (Aloof, 0.7)]),
                LieOnCursor | ChaseCursor | ToyMouse => pick(&[(Playful, 2.0), (Shy, 0.3)]),
                Yarn | ChaseBall => pick(&[(Playful, 2.0), (Active, 1.8), (Lazy, 0.6)]),
                Gaming => pick(&[(Playful, 1.5), (Lazy, 1.3)]),
                Approach => pick(&[(Clingy, 4.0), (Shy, 0.2), (Aloof, 0.2)]),
                Greet | Gift => pick(&[(Clingy, 2.0), (Shy, 0.5), (Aloof, 0.3)]),
                WatchCursor => pick(&[(Clingy, 2.0), (Playful, 1.4)]),
                Groom => pick(&[(Aloof, 2.0)]),
                Beauty => pick(&[(Aloof, 1.5), (Lazy, 0.7)]),
                Stare => pick(&[(Shy, 0.5), (Aloof, 1.5)]),
                _ => 1.0,
            };
        w *= match self.stage {
            Stage::Baby => match b {
                Nap | BedSleep => 2.0,
                Work | Exercise | Beauty => 0.2,
                _ if b.play() => 1.5,
                _ => 1.0,
            },
            Stage::Child if b.play() || matches!(b, Jump | Climb) => 1.5,
            Stage::Elder => match b {
                Nap | BedSleep | Sit | Lie | Loaf => 1.8,
                Mischief | Jump | Climb | ChaseCursor | CarryCursor => 0.3,
                _ if b.active() => 0.5,
                _ => 1.0,
            },
            _ => 1.0,
        };
        let e = &self.emo;
        if b.restful() {
            w *= 1.0 + 3.0 * e.sleepiness + e.sadness;
        }
        if b.active() {
            w *= (1.0 - 0.7 * e.sleepiness) * (1.0 + e.excitement);
        }
        if b.play() {
            w *= 1.0 + 2.0 * e.boredom;
        }
        if matches!(b, Jump | Climb | WatchCursor | Mischief | Stare) {
            w *= 1.0 + 1.5 * e.curiosity;
        }
        if matches!(b, Approach | Greet | Gift) {
            w *= (1.0 + e.sadness) * (1.0 - e.anger) * (0.5 + self.affection / 100.0);
        }
        if matches!(b, Mischief | ChaseCursor | CarryCursor) {
            w *= 1.0 + 2.0 * e.anger;
        }
        if self.tired() {
            if b.active() {
                w *= 0.2;
            }
            if matches!(b, Nap | BedSleep) {
                w *= 3.0;
            }
        }
        if self.cooldowns[b as usize] > 0.0 {
            return 0.0;
        }
        let repeats = self.recent.iter().filter(|r| **r == Some(b)).count();
        w * 0.35f32.powi(repeats as i32)
    }

    /// Picks one of `options` (behavior, base weight) and remembers it.
    pub fn choose(&mut self, options: &[(Behavior, f32)], rng: &mut Rng) -> Behavior {
        let weights: Vec<f32> = options.iter().map(|&(b, base)| self.weight(b, base).max(0.0)).collect();
        let total: f32 = weights.iter().sum();
        let mut pick = Behavior::Idle;
        if total > 0.0 {
            let mut r = rng.f32() * total;
            for (&(b, _), &w) in options.iter().zip(&weights) {
                if r < w {
                    pick = b;
                    break;
                }
                r -= w;
            }
        }
        self.recent.rotate_right(1);
        self.recent[0] = Some(pick);
        self.cooldowns[pick as usize] = pick.cooldown();
        pick
    }

    /// Chance (0..1) that the pet reacts to the user right now; aloof pets sometimes ignore them.
    /// How fond of the user the pet is: about 0.3 (cold) to 2 (devoted), 1 at medium affection.
    pub fn fondness(&self) -> f32 {
        0.3 + self.affection / 60.0
    }

    /// Changes affection by `d`, kept within 0..100.
    pub fn like(&mut self, d: f32) {
        self.affection = (self.affection + d).clamp(0.0, 100.0);
    }

    pub fn responsive(&self) -> f32 {
        let base = if self.personality == Personality::Aloof { 0.55 } else { 0.95 };
        base * (1.0 - self.emo.anger * 0.5) * (0.5 + self.affection / 100.0).min(1.0)
    }

    /// Extra fright from startling events (shy pets jump more).
    pub fn jumpy(&self) -> bool {
        self.personality == Personality::Shy
    }
}

#[cfg(test)]
mod tests {

    #[test]
    fn affection_fades_without_attention() {
        let needs = Needs::new();
        let mut b = Brain::new(Personality::from_index(0), 80.0, 100.0);
        for i in 0..600 {
            b.update(1.0, &needs, Effort::Rest, 60.0 + i as f32 * 0.0, false);
        }
        assert_eq!(b.affection, 100.0, "a few minutes is fine");
        for i in 0..3600 {
            b.update(1.0, &needs, Effort::Rest, 300.0 + i as f32, false);
        }
        assert!((40.0..75.0).contains(&b.affection), "an hour alone: {}", b.affection);
    }

    use super::*;

    #[test]
    fn choices_vary_and_respect_cooldowns() {
        let mut b = Brain::new(Personality::Playful, 80.0, 50.0);
        let mut rng = Rng::new();
        let opts = [(Behavior::Idle, 1.0), (Behavior::Wander, 1.0), (Behavior::Gift, 50.0)];
        let first = b.choose(&opts, &mut rng);
        let mut gifts = (first == Behavior::Gift) as usize;
        for _ in 0..50 {
            if b.choose(&opts, &mut rng) == Behavior::Gift {
                gifts += 1;
            }
        }
        assert!(gifts <= 1, "gift has a long cooldown");
    }

    #[test]
    fn tired_pets_prefer_sleep() {
        let mut b = Brain::new(Personality::Active, 5.0, 50.0);
        b.emo.sleepiness = 0.95;
        let mut rng = Rng::new();
        let opts = [(Behavior::Nap, 1.0), (Behavior::Jump, 1.0)];
        let naps = (0..200)
            .filter(|_| {
                b.recent = [None; 5];
                b.choose(&opts, &mut rng) == Behavior::Nap
            })
            .count();
        assert!(naps > 150, "{naps}");
    }
}
