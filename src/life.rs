use crate::brain::{Feel, Personality};

/// Hours of care (app running with the pet out) at which each stage starts.
const HOUR: f32 = 3600.0;
pub const CHILD_AT: f32 = 4.0 * HOUR;
pub const ADULT_AT: f32 = 20.0 * HOUR;
pub const ELDER_AT: f32 = 150.0 * HOUR;
/// Age at which an old pet passes away (time runs slower for a well loved one, see `age_rate`).
pub const END_AT: f32 = 200.0 * HOUR;

/// Where the pet is in its life.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Stage {
    Baby,
    Child,
    Adult,
    Elder,
}

impl Stage {
    pub fn of_age(age: f32) -> Self {
        if age < CHILD_AT {
            Stage::Baby
        } else if age < ADULT_AT {
            Stage::Child
        } else if age < ELDER_AT {
            Stage::Adult
        } else {
            Stage::Elder
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Stage::Baby => "Em bé",
            Stage::Child => "Thiếu niên",
            Stage::Adult => "Trưởng thành",
            Stage::Elder => "Già",
        }
    }

    /// Drawn size compared to a grown pet.
    pub fn size(self) -> f32 {
        match self {
            Stage::Baby => 0.6,
            Stage::Child => 0.8,
            Stage::Adult | Stage::Elder => 1.0,
        }
    }

    /// How the body is bent at this stage: (head magnified by, legs kept to, head lowered by a
    /// fraction of the height, whole body kept to in height).
    pub fn shape(self) -> (f32, f32, f32, f32) {
        match self {
            Stage::Baby => (1.35, 0.6, 0.0, 1.0),
            Stage::Child => (1.15, 0.82, 0.0, 1.0),
            Stage::Adult => (1.0, 1.0, 0.0, 1.0),
            Stage::Elder => (1.0, 1.0, 0.06, 0.93),
        }
    }

    /// How much colour an old pet's fur, skin and clothes lose (0 = none).
    pub fn fade(self) -> f32 {
        if self == Stage::Elder { 0.4 } else { 0.0 }
    }

    /// How easily the user's handling reshapes the personality: young pets are moulded fast.
    fn plasticity(self) -> f32 {
        match self {
            Stage::Baby => 2.0,
            Stage::Child => 1.5,
            Stage::Adult => 1.0,
            Stage::Elder => 0.5,
        }
    }
}

/// How fast the pet ages right now, per second of care. Young pets grow well only when fed and
/// not miserable. An old pet lives longer when loved and well fed, shorter when starving.
pub fn age_rate(stage: Stage, hunger: f32, mood: f32, affection: f32) -> f32 {
    match stage {
        Stage::Baby | Stage::Child => {
            if hunger < 75.0 && mood > 30.0 { 1.0 } else { 0.3 }
        }
        Stage::Adult => 1.0,
        Stage::Elder => {
            if hunger > 75.0 {
                1.5
            } else if mood > 60.0 && affection > 60.0 {
                0.7
            } else {
                1.0
            }
        }
    }
}

/// Seconds for an old habit to fade to about a third (of care time).
const FORGET: f32 = 48.0 * HOUR;
/// Points a personality needs before it can take over.
const TAKE_OVER: f32 = 30.0;

/// What the user's handling has taught the pet, one score per `Personality::ALL` entry. The
/// highest score becomes the pet's personality once it clearly leads.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Temper {
    pub score: [f32; 6],
}

impl Temper {
    /// A pet born with personality `p` leans that way until handled otherwise.
    pub fn seeded(p: Personality) -> Self {
        let mut score = [0.0; 6];
        score[index(p)] = TAKE_OVER;
        Temper { score }
    }

    pub fn parse(v: &str) -> Option<Self> {
        let vals: Vec<f32> = v.split(',').filter_map(|x| x.trim().parse::<f32>().ok()).filter(|x| x.is_finite()).collect();
        let score: [f32; 6] = vals.try_into().ok()?;
        Some(Temper { score: score.map(|s| s.clamp(0.0, 1000.0)) })
    }

    pub fn to_text(self) -> String {
        self.score.iter().map(|s| format!("{s:.1}")).collect::<Vec<_>>().join(",")
    }

    fn add(&mut self, p: Personality, pts: f32, stage: Stage) {
        let s = &mut self.score[index(p)];
        *s = (*s + pts * stage.plasticity()).min(1000.0);
    }

    /// Something the user did to the pet.
    pub fn feel(&mut self, f: Feel, stage: Stage) {
        use Personality::*;
        let parts: &[(Personality, f32)] = match f {
            Feel::Petted => &[(Clingy, 0.5)],
            Feel::Praised => &[(Clingy, 3.0)],
            Feel::Cleaned => &[(Clingy, 0.5)],
            Feel::Played => &[(Playful, 3.0), (Active, 1.0)],
            Feel::Won => &[(Active, 2.0), (Playful, 1.0)],
            Feel::Lost => &[(Active, 1.0)],
            Feel::Novelty => &[(Playful, 0.3)],
            Feel::Fed => &[(Lazy, 1.5)],
            Feel::Teased => &[(Shy, 2.0), (Aloof, 1.0)],
            Feel::Startled => &[(Shy, 1.0)],
            Feel::Insulted => &[(Aloof, 3.0), (Shy, 1.0)],
        };
        for &(p, pts) in parts {
            self.add(p, pts, stage);
        }
    }

    /// Time passing: old habits fade, being left alone breeds aloofness, long sleeps and hard
    /// exercise (mostly what the user asks for) breed laziness and liveliness.
    pub fn update(&mut self, dt: f32, stage: Stage, user_idle: f32, asleep: bool, heavy: bool) {
        let keep = (-dt / FORGET).exp();
        for s in &mut self.score {
            *s *= keep;
        }
        let per_min = dt / 60.0;
        if user_idle > 1800.0 {
            self.add(Personality::Aloof, 0.05 * per_min, stage);
        }
        if asleep {
            self.add(Personality::Lazy, 0.03 * per_min, stage);
        }
        if heavy {
            self.add(Personality::Active, 0.2 * per_min, stage);
        }
    }

    /// The personality the pet should have now, when it differs from `current`.
    pub fn shift(&self, current: Personality) -> Option<Personality> {
        let (best, &top) = self.score.iter().enumerate().max_by(|a, b| a.1.total_cmp(b.1))?;
        let now = self.score[index(current)];
        let best = Personality::from_index(best);
        (best != current && top >= TAKE_OVER && top > now * 1.3 + 5.0).then_some(best)
    }
}

fn index(p: Personality) -> usize {
    Personality::ALL.iter().position(|q| *q == p).unwrap_or(0)
}

/// Why the pet turned out this way, for the note shown when its personality changes.
pub fn shift_line(p: Personality, name: &str) -> String {
    match p {
        Personality::Lazy => format!("Được ăn no ngủ kỹ nên {name} thành ra lười biếng."),
        Personality::Active => format!("Được vận động nhiều nên {name} giờ rất năng động."),
        Personality::Playful => format!("Được chơi cùng nhiều nên {name} giờ tinh nghịch hẳn."),
        Personality::Shy => format!("Bị trêu chọc nhiều nên {name} giờ nhút nhát hơn."),
        Personality::Clingy => format!("Được cưng nựng nhiều nên {name} giờ rất bám người."),
        Personality::Aloof => format!("Bị bỏ mặc nhiều nên {name} giờ kiêu kỳ, lạnh nhạt hơn."),
    }
}

/// Note shown when the pet reaches `stage`.
pub fn grow_line(stage: Stage, name: &str) -> String {
    match stage {
        Stage::Baby => format!("{name} vừa chào đời!"),
        Stage::Child => format!("{name} đã lớn hơn một chút, không còn là em bé nữa."),
        Stage::Adult => format!("{name} đã trưởng thành!"),
        Stage::Elder => format!("{name} đã già rồi, hãy chăm sóc thật chu đáo nhé."),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stages_follow_age() {
        assert_eq!(Stage::of_age(0.0), Stage::Baby);
        assert_eq!(Stage::of_age(CHILD_AT), Stage::Child);
        assert_eq!(Stage::of_age(ADULT_AT + 1.0), Stage::Adult);
        assert_eq!(Stage::of_age(END_AT), Stage::Elder);
    }

    #[test]
    fn handling_reshapes_personality() {
        let mut t = Temper::seeded(Personality::Lazy);
        assert_eq!(t.shift(Personality::Lazy), None);
        for _ in 0..10 {
            t.feel(Feel::Played, Stage::Adult);
        }
        assert_eq!(t.shift(Personality::Lazy), None, "a little play is not enough");
        for _ in 0..10 {
            t.feel(Feel::Played, Stage::Adult);
        }
        assert_eq!(t.shift(Personality::Lazy), Some(Personality::Playful));
    }

    #[test]
    fn babies_learn_faster_and_habits_fade() {
        let mut young = Temper::seeded(Personality::Clingy);
        let mut old = young;
        for _ in 0..8 {
            young.feel(Feel::Insulted, Stage::Baby);
            old.feel(Feel::Insulted, Stage::Elder);
        }
        assert_eq!(young.shift(Personality::Clingy), Some(Personality::Aloof));
        assert_eq!(old.shift(Personality::Clingy), None);
        let before = young.score[5];
        young.update(FORGET, Stage::Adult, 0.0, false, false);
        assert!(young.score[5] < before * 0.4);
    }

    #[test]
    fn temper_round_trips() {
        let t = Temper { score: [1.0, 2.5, 0.0, 30.0, 4.0, 6.0] };
        assert_eq!(Temper::parse(&t.to_text()), Some(t));
        assert_eq!(Temper::parse("1,2"), None);
    }
}
