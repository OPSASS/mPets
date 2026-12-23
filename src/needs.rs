use crate::rng::Rng;

/// Price of one meal (human characters only).
pub const FOOD_PRICE: u32 = 3;

/// Pet stats (hunger, dirt, mood, coins), range 0..100.
/// Set MPETS_FAST=<factor> to speed them up for testing.
pub struct Needs {
    pub hunger: f32,
    pub dirt: f32,
    pub mood: f32,
    pub coins: u32,
    /// Countdown to the next toilet trip (after eating).
    pub poop_t: Option<f32>,
    pub speed: f32,
}

impl Needs {
    pub fn new() -> Self {
        let speed = std::env::var("MPETS_FAST").ok().and_then(|v| v.parse().ok()).unwrap_or(1.0);
        Needs { hunger: 20.0, dirt: 0.0, mood: 70.0, coins: 10, poop_t: None, speed }
    }

    /// Accumulates time the app was closed (so the pet isn't starving right after reopening).
    pub fn offline(&mut self, secs: f32) {
        let secs = secs.max(0.0);
        self.hunger = (self.hunger + secs * HUNGER_RATE).min(self.hunger.max(85.0));
        self.dirt = (self.dirt + secs * DIRT_RATE).min(self.dirt.max(70.0));
        // Missed the user while the app was closed (never below 30 from this alone).
        self.mood = (self.mood - secs * 0.01).max(self.mood.min(30.0));
    }

    /// `idle`: seconds since the user last played with or touched the pet.
    pub fn update(&mut self, dt: f32, poops: usize, petting: bool, playing: bool, idle: f32) -> bool {
        let dt = dt * self.speed;
        self.hunger = (self.hunger + dt * HUNGER_RATE).min(100.0);
        self.dirt = (self.dirt + dt * (DIRT_RATE + poops as f32 * 0.01)).min(100.0);
        // Mood drifts toward the level the current situation warrants; left alone for half an
        // hour it sinks to about 25 even when fed and clean.
        let neglect = ((idle - 120.0) / 1800.0).clamp(0.0, 1.0);
        let target = 75.0 - neglect * 50.0 - (self.hunger - 55.0).max(0.0) * 1.2 - self.dirt * 0.3 - poops as f32 * 10.0;
        let rate = if self.mood > target { 0.03 + 0.05 * neglect } else { 0.015 };
        let step = rate * dt;
        self.mood += (target - self.mood).clamp(-step, step);
        if petting {
            self.mood += 0.8 * dt;
        }
        if playing {
            self.mood += 0.25 * dt;
        }
        self.mood = self.mood.clamp(0.0, 100.0);
        if let Some(t) = &mut self.poop_t {
            *t -= dt;
            if *t <= 0.0 {
                self.poop_t = None;
                return true; // needs the toilet
            }
        }
        false
    }

    /// Hunger on top of the usual, `k` times its rate: hard play burns food.
    pub fn burn(&mut self, dt: f32, k: f32) {
        self.hunger = (self.hunger + dt * self.speed * HUNGER_RATE * k).min(100.0);
    }

    pub fn bump(&mut self, d: f32) {
        self.mood = (self.mood + d).clamp(0.0, 100.0);
    }

    pub fn feed(&mut self, rng: &mut Rng) {
        self.hunger = (self.hunger - 65.0).max(0.0);
        self.bump(15.0);
        self.poop_t = Some(rng.range(480.0, 900.0));
    }

    pub fn bathe(&mut self) {
        self.dirt = 0.0;
        self.bump(8.0);
    }

    pub fn hungry(&self) -> bool {
        self.hunger > 60.0
    }
    pub fn begging(&self) -> bool {
        self.hunger > 75.0
    }
    /// Starving: weak and slow, begging with its bowl in a corner.
    pub fn beggar(&self) -> bool {
        self.hunger > 92.0
    }

    /// How grubby the pet is drawn: always clean (hunger never makes it look dirty).
    pub fn look_dirt(&self) -> u8 {
        0
    }
    pub fn angry(&self) -> bool {
        self.mood < 25.0
    }

    /// Dirt level for drawing: 0 clean .. 3 ragged.
    pub fn dirt_level(&self) -> u8 {
        if self.dirt >= 70.0 {
            2
        } else if self.dirt >= 40.0 {
            1
        } else {
            0
        }
    }
}

/// Full -> starving in ~90 minutes.
const HUNGER_RATE: f32 = 100.0 / (90.0 * 60.0);
/// Clean -> filthy in ~90 minutes.
const DIRT_RATE: f32 = 100.0 / (90.0 * 60.0);

#[cfg(test)]
mod tests {
    use super::*;

    /// Minutes of updates with the user away for `idle0` seconds at the start.
    fn run(n: &mut Needs, minutes: u32, idle0: f32, petting: bool) {
        for i in 0..minutes * 60 {
            n.hunger = 20.0;
            n.dirt = 0.0;
            n.update(1.0, 0, petting, false, if idle0 > 0.0 { idle0 + i as f32 } else { 0.0 });
        }
    }

    #[test]
    fn mood_sinks_when_left_alone_and_comes_back_with_attention() {
        let mut n = Needs::new();
        n.mood = 100.0;
        run(&mut n, 10, 1.0, false);
        let after_10 = n.mood;
        run(&mut n, 30, 600.0, false);
        assert!(after_10 < 92.0, "drops within 10 minutes: {after_10}");
        assert!(n.mood < 35.0, "low after 40 minutes alone: {}", n.mood);
        let low = n.mood;
        run(&mut n, 1, 0.0, true);
        assert!(n.mood > low + 30.0, "petting cheers it up: {low} -> {}", n.mood);
        let mut cared = Needs::new();
        cared.mood = 100.0;
        run(&mut cared, 40, 0.0, false);
        assert!((70.0..80.0).contains(&cared.mood), "looked after it stays happy: {}", cared.mood);
    }

    #[test]
    fn a_long_absence_leaves_it_a_bit_down() {
        let mut n = Needs::new();
        n.mood = 90.0;
        n.offline(3.0 * 3600.0);
        assert!((30.0..40.0).contains(&n.mood), "{}", n.mood);
    }
}
