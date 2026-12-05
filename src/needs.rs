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
    speed: f32,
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
    }

    pub fn update(&mut self, dt: f32, poops: usize, petting: bool, playing: bool) -> bool {
        let dt = dt * self.speed;
        self.hunger = (self.hunger + dt * HUNGER_RATE).min(100.0);
        self.dirt = (self.dirt + dt * (DIRT_RATE + poops as f32 * 0.01)).min(100.0);
        // Mood drifts toward the level the current situation warrants.
        let target = 75.0 - (self.hunger - 55.0).max(0.0) * 1.2 - self.dirt * 0.3 - poops as f32 * 10.0;
        let rate = if self.mood > target { 0.03 } else { 0.015 };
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
    /// Starving: becomes a ragged "beggar" with torn clothes, sitting in a corner asking for food.
    pub fn beggar(&self) -> bool {
        self.hunger > 92.0
    }

    /// How grubby the pet is drawn: always clean, ragged only while starving.
    pub fn look_dirt(&self) -> u8 {
        if self.beggar() { 3 } else { 0 }
    }
    pub fn angry(&self) -> bool {
        self.mood < 25.0
    }

    /// Dirt level for drawing: 0 clean .. 3 ragged.
    pub fn dirt_level(&self) -> u8 {
        if self.beggar() {
            3
        } else if self.dirt >= 70.0 {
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
/// Clean -> filthy in ~4 hours.
const DIRT_RATE: f32 = 100.0 / (4.0 * 3600.0);
