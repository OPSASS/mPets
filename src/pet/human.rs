use super::*;

const SIT_DOWN: Seq = &[(Key::Sit, 0.35), (Key::Stand, 0.15)];
/// Steps up to a desk, table or dressing table and stays on its feet there.
const STEP_IN: Seq = &[(Key::Stand, 0.3)];
const STAND_UP: Seq = &[(Key::Stretch, 0.8), (Key::Stand, 0.3)];
const TYPE: Seq = &[(Key::Type0, 0.13), (Key::Type1, 0.13)];
const MOUSE: Seq = &[(Key::Type0, 0.7), (Key::Stand, 0.4), (Key::Type0, 0.3), (Key::Blink, 0.12)];
const LOOK: Seq = &[(Key::Stand, 1.6), (Key::Blink, 0.12), (Key::Stand, 0.9)];
const THINK: Seq = &[(Key::Spoon, 1.8), (Key::Stand, 0.4)];
const DRINK: Seq = &[(Key::Spoon, 1.4), (Key::Stand, 0.3)];
const DOZE: Seq = &[(Key::Nod, 0.9), (Key::Blink, 0.4)];
const DESK_STRETCH: Seq = &[(Key::ArmsUp, 0.7), (Key::Stretch, 1.0), (Key::Stand, 0.3)];
const DESK_YAWN: Seq = &[(Key::Yawn, 1.2), (Key::Stand, 0.3)];
const REST: Seq = &[(Key::Blink, 2.0)];
const OOPS: Seq = &[(Key::ArmsUp, 0.3), (Key::Alert, 0.8), (Key::Sad, 0.9)];
const LOOK_USER: Seq = &[(Key::Wave0, 0.3), (Key::Wave1, 0.3), (Key::Stand, 0.4)];
const STARTLED: Seq = &[(Key::Alert, 0.6), (Key::Stand, 0.2)];

const BITE: Seq = &[(Key::Type0, 0.35), (Key::Spoon, 0.5), (Key::Stand, 0.3), (Key::Blink, 0.25)];
const DISLIKE: Seq = &[(Key::Sad, 0.9), (Key::Angry, 0.5), (Key::Stand, 0.2)];
const FULL: Seq = &[(Key::Happy, 0.6), (Key::Spoon, 0.6), (Key::Stand, 0.3)];

const HOP_IN: Seq = &[(Key::Air, 0.3), (Key::Blink, 0.3)];
const HOP_OUT: Seq = &[(Key::Air, 0.35), (Key::Happy, 0.5)];
const SCRUB: Seq = &[(Key::Scrub0, 0.2), (Key::Scrub1, 0.2)];
const WASH_FACE: Seq = &[(Key::Spoon, 0.3), (Key::RubEyes, 0.3)];
const SPLASH: Seq = &[(Key::ArmsUp, 0.25), (Key::ArmsOut, 0.25)];
/// Showering on its feet in the tub.
const SOAK: Seq = &[(Key::Stand, 1.8), (Key::Blink, 0.2)];

const CLIMB_IN: Seq = &[(Key::Sit, 0.5)];
const LIE_DOWN: Seq = &[(Key::Lie, 0.4), (Key::LieBlink, 0.2), (Key::Lie, 0.9)];
const WAKE_BED: Seq = &[
    (Key::LieBlink, 0.6),
    (Key::Lie, 0.4),
    (Key::SitBack, 0.6),
    (Key::Sit, 0.3),
    (Key::RubEyes, 0.8),
    (Key::Yawn, 1.0),
    (Key::Stretch, 0.9),
    (Key::Sit, 0.4),
];
const HOP_DOWN: Seq = &[(Key::Air, 0.35), (Key::Stand, 0.3)];

const READY: Seq = &[(Key::Stand, 0.3), (Key::ArmsOut, 0.4), (Key::Stand, 0.3)];
const YOGA: Seq = &[(Key::ArmsUp, 3.5), (Key::Tree, 3.5), (Key::ArmsOut, 3.0), (Key::Stretch, 3.0), (Key::Squat, 2.0), (Key::Stand, 1.0)];
const RUN: Seq = &[(Key::Run0, 0.12), (Key::Run1, 0.12)];
const ROPE: Seq = &[(Key::Air, 0.2), (Key::Stand, 0.14)];
const WEIGHTS: Seq = &[(Key::Lift, 0.9), (Key::ArmsUp, 0.9)];
const SQUATS: Seq = &[(Key::Stand, 0.6), (Key::Squat, 0.8)];
const STRETCHES: Seq = &[(Key::ArmsUp, 1.6), (Key::ArmsOut, 1.6), (Key::Tree, 1.6), (Key::Stretch, 1.6), (Key::Squat, 1.2)];
const AEROBIC: Seq = &[
    (Key::ArmsOut, 0.25),
    (Key::ArmsUp, 0.25),
    (Key::Wave0, 0.25),
    (Key::ArmsUp, 0.25),
    (Key::ArmsOut, 0.25),
    (Key::Squat, 0.25),
];
const BIKE: Seq = &[(Key::Pad0, 0.18), (Key::Pad1, 0.18)];
const WORN_OUT: Seq = &[(Key::Tired, 1.2), (Key::Sprawl, 2.2), (Key::SitBack, 1.4), (Key::SitBlink, 1.2), (Key::Sit, 0.8)];

const LOOK_MIRROR: Seq = &[(Key::Tilt, 0.8), (Key::Stand, 0.5), (Key::Tilt, 0.8), (Key::Happy, 0.4)];
const COMB: Seq = &[(Key::Comb, 0.35), (Key::Tilt, 0.35)];
/// Where the comb sits in the raised hand, beside the head (glyph pixels from the head).
pub(super) const COMB_AT: (f32, f32) = (2.0, 3.0);
const TIE_HAIR: Seq = &[(Key::Scrub0, 0.3), (Key::Scrub1, 0.3)];
const LIPSTICK: Seq = &[(Key::Spoon, 1.4), (Key::Happy, 0.4)];
const POWDER: Seq = &[(Key::RubEyes, 0.4), (Key::Stand, 0.2)];
const PERFUME: Seq = &[(Key::Pose, 1.2), (Key::Tilt, 0.4)];
const SELFIE: Seq = &[(Key::Selfie, 0.9), (Key::Selfie, 0.6), (Key::Pose, 0.8)];
const STRIKE_POSE: Seq = &[(Key::Pose, 1.0), (Key::Tilt, 0.6), (Key::Happy, 0.5)];
const DONE_BEAUTY: Seq = &[(Key::Happy, 0.5), (Key::Pose, 0.8), (Key::Stand, 0.3)];

const PRESS: Seq = &[(Key::Pad0, 0.1), (Key::Pad1, 0.1)];
const FOCUS: Seq = &[(Key::Pad0, 1.5), (Key::Pad1, 0.1), (Key::Pad0, 0.8)];
const GAME_WIN: Seq = &[(Key::ArmsUp, 0.35), (Key::Happy, 0.35), (Key::ArmsUp, 0.35), (Key::Pad0, 0.4)];
const GAME_LOSE: Seq = &[(Key::Sad, 1.2), (Key::Angry, 0.5), (Key::Pad0, 0.3)];
/// A round won or lost mid-game: reacts without getting up off the beanbag.
const ROUND_WIN: Seq = &[(Key::Pad1, 0.2), (Key::Pad0, 0.15), (Key::Pad1, 0.2), (Key::Pad0, 0.3)];
const ROUND_LOSE: Seq = &[(Key::Pad0, 0.6), (Key::SitBlink, 0.5), (Key::Pad0, 0.4)];

/// Desk sub-actions.
const W_TYPE: u8 = 1;
const W_MOUSE: u8 = 2;
const W_DOZE: u8 = 3;
const W_DRINK: u8 = 4;
const W_OTHER: u8 = 5;
/// Any scene: reacting to a click.
const W_REACT: u8 = 99;

/// Extra phases.
const PH_CURTAIN_CLOSE: u8 = 10;
const PH_CURTAIN_OPEN: u8 = 11;
const PH_BLANKET: u8 = 10;
const PH_WAKE: u8 = 11;
const PH_COOLDOWN: u8 = 10;

impl Pet {
    /// Sets up the scene if needed, walks there and sits down. Returns true while still on the way.
    fn approach_scene(&mut self, kind: SceneKind, enter: Seq, dt: f32, world: &World, props: &mut Props, rng: &mut Rng) -> bool {
        if self.phase != PH_GO {
            return false;
        }
        if props.scene.as_ref().map(|s| s.kind) != Some(kind) && !self.place_scene(kind, world, props) {
            self.activity = Activity::None;
            return true;
        }
        if self.reach_scene(dt, world, props, rng) {
            self.facing = 1.0;
            self.sink_to = props.scene.as_ref().map(|s| s.sink() - s.lift(self.short)).unwrap_or(0.0);
            self.play(enter, false, 0.0);
            self.phase = PH_ENTER;
            match kind {
                SceneKind::Desk if rng.chance(0.5) => self.say(Topic::WorkStart),
                SceneKind::Vanity => self.say(Topic::Beauty),
                SceneKind::Console => self.say(Topic::GameStart),
                _ => {}
            }
        }
        true
    }

    /// Enter animation finished: start the main loop.
    fn entered(&mut self) -> bool {
        if self.phase == PH_ENTER && self.seq_done() {
            self.phase = PH_MAIN;
            self.phase_t = 0.0;
            self.sub = 0;
            return true;
        }
        false
    }

    /// Head-relative spot for small glyphs at the mouth.
    fn at_mouth(&mut self, g: Glyph, life: f32) {
        self.hold(g, 6.0, 4.0, life);
    }

    /// A click while the pet is busy at a scene.
    pub(super) fn scene_click(&mut self, props: &mut Props, rng: &mut Rng) {
        match self.activity {
            Activity::Sleep => {
                if self.can_rouse() {
                    self.wake_req = true;
                    if self.bedtime {
                        self.groggy = GROGGY;
                    }
                }
            }
            Activity::Bath if !self.human => {
                if self.phase == PH_MAIN {
                    self.sfx(Sfx::Splash);
                    self.spawn(Glyph::Drop, rng.range(-6.0, 6.0), 4.0, rng.range(-8.0, 8.0), -10.0, 0.6);
                }
            }
            _ => {
                if self.phase != PH_MAIN || self.sub == W_REACT {
                    return;
                }
                self.interact_t = 1.5;
                if self.sub == W_DOZE {
                    self.particles.retain(|p| p.glyph != Glyph::Zed);
                    self.spawn(Glyph::Bang, -1.0, -10.0, 0.0, 0.0, 0.6);
                    self.brain.feel(Feel::Startled);
                    self.sfx(Sfx::Startle);
                    self.play(STARTLED, false, 0.0);
                } else {
                    self.voice();
                    self.hearts(1, rng);
                    self.play(LOOK_USER, false, 0.0);
                }
                if let Some(sc) = &mut props.scene {
                    sc.cup = !sc.spilled;
                }
                self.sub = W_REACT;
                self.phase_t = 1.0;
            }
        }
    }

    /// Working at the desk: typing, mouse, thinking, stretching, drinking, sometimes dozing off.
    pub(super) fn do_work(&mut self, dt: f32, world: &World, props: &mut Props, rng: &mut Rng) {
        if self.approach_scene(SceneKind::Desk, STEP_IN, dt, world, props, rng) || self.entered() {
            return;
        }
        match self.phase {
            PH_MAIN => {
                if matches!(self.sub, W_TYPE | W_MOUSE) {
                    self.coin_t -= dt;
                    if self.coin_t <= 0.0 {
                        self.coin_t = COIN_EVERY;
                        self.needs.coins += 1;
                        self.spawn(Glyph::Coin, -2.0, -6.0, 0.0, -10.0, 1.6);
                        self.sfx(Sfx::Coin);
                    }
                }
                if self.sub == W_DOZE {
                    self.emit -= dt;
                    if self.emit <= 0.0 {
                        self.emit = 1.4;
                        self.spawn(Glyph::Zed, 1.0, -3.0, 4.0, -5.0, 2.0);
                    }
                }
                // Told to work: works on until hungry.
                let done = if self.ordered { self.needs.hungry() } else { self.act_t >= WORK_TIME };
                if done || self.stop_work {
                    if !self.stop_work {
                        self.say(Topic::WorkDone);
                    }
                    self.stop_work = false;
                    self.sink_to = 0.0;
                    self.play(STAND_UP, false, 0.0);
                    self.phase = PH_EXIT;
                    return;
                }
                if self.phase_t <= 0.0 {
                    if rng.chance(0.05) {
                        self.say(Topic::WorkChat);
                    }
                    self.next_work_step(props, rng);
                }
            }
            _ => {
                if self.seq_done() {
                    self.finish_activity(props);
                    // Tired after work: lie down.
                    self.set_mode(Mode::Lie, 6.0);
                }
            }
        }
    }

    fn next_work_step(&mut self, props: &mut Props, rng: &mut Rng) {
        let (cup, spilled) = props.scene.as_ref().map(|s| (!s.spilled, s.spilled)).unwrap_or((false, true));
        if let Some(sc) = &mut props.scene {
            sc.cup = cup;
        }
        let r = rng.f32();
        let (sub, seq, t): (u8, Seq, f32) = if self.brain.tired() && r < 0.35 {
            (W_DOZE, DOZE, rng.range(3.0, 6.0))
        } else if r < 0.45 {
            (W_TYPE, TYPE, rng.range(3.0, 7.0))
        } else if r < 0.6 {
            (W_MOUSE, MOUSE, rng.range(3.0, 5.0))
        } else if r < 0.7 {
            (W_OTHER, LOOK, 2.6)
        } else if r < 0.78 {
            self.spawn(if rng.chance(0.5) { Glyph::Question } else { Glyph::Dots }, -2.0, -8.0, 0.0, -2.0, 1.8);
            (W_OTHER, THINK, 2.2)
        } else if r < 0.84 {
            if !spilled && rng.chance(0.25) {
                // Knocks the cup over while stretching.
                if let Some(sc) = &mut props.scene {
                    sc.spilled = true;
                    sc.cup = false;
                }
                self.spawn(Glyph::Bang, -1.0, -10.0, 0.0, 0.0, 0.8);
                self.sfx(Sfx::Drop);
                (W_OTHER, OOPS, 2.0)
            } else {
                (W_OTHER, DESK_STRETCH, 2.0)
            }
        } else if r < 0.89 {
            self.sfx(Sfx::Yawn);
            (W_OTHER, DESK_YAWN, 1.5)
        } else if r < 0.96 && !spilled {
            if let Some(sc) = &mut props.scene {
                sc.cup = false;
            }
            self.at_mouth(Glyph::Cup, 1.4);
            self.sfx(Sfx::Drink);
            self.spawn(Glyph::Steam, 3.0, 0.0, 0.0, -6.0, 1.2);
            (W_DRINK, DRINK, 1.7)
        } else {
            (W_OTHER, REST, 2.0)
        };
        self.sub = sub;
        self.phase_t = t;
        self.play(seq, matches!(sub, W_TYPE | W_MOUSE | W_DOZE), t);
    }

    /// Eating at the table (human): bites with chopsticks, drinks, reacts to the taste.
    pub(super) fn do_dine(&mut self, dt: f32, world: &World, props: &mut Props, rng: &mut Rng) {
        if self.phase == PH_GO && props.scene.is_none() {
            self.liked = rng.chance(0.75);
            if self.place_scene(SceneKind::Dining, world, props) {
                if let Some(sc) = &mut props.scene {
                    sc.dish = (rng.next_u64() % 4) as u8;
                }
            }
        }
        if self.approach_scene(SceneKind::Dining, STEP_IN, dt, world, props, rng) || self.entered() {
            return;
        }
        match self.phase {
            PH_MAIN => {
                if self.phase_t > 0.0 {
                    return;
                }
                let food = props.scene.as_ref().map(|s| s.food).unwrap_or(0.0);
                if food <= 0.0 {
                    self.needs.feed(rng);
                    self.pee_t = self.pee_t.min(rng.range(300.0, 600.0));
                    self.brain.feel(Feel::Fed);
                    self.sparkles(rng);
                    if self.liked {
                        self.hearts(2, rng);
                    }
                    self.sfx(if rng.chance(0.5) { Sfx::Burp } else { Sfx::Happy });
                    self.say(Topic::Full);
                    self.sink_to = 0.0;
                    self.play(FULL, false, 0.0);
                    self.phase = PH_EXIT;
                    return;
                }
                let first = self.sub == 0;
                self.sub = 1;
                if first && !self.liked {
                    self.spawn(Glyph::Anger, 2.0, -6.0, 0.0, -3.0, 1.2);
                    self.spawn(Glyph::Sweat, 4.0, 0.0, 0.0, 4.0, 1.0);
                    self.needs.bump(-4.0);
                    self.sfx(Sfx::Sad);
                    self.say(Topic::Dislike);
                    self.play(DISLIKE, false, 0.0);
                    self.phase_t = 1.6;
                    return;
                }
                if first {
                    self.say(Topic::Yummy);
                    self.hearts(1, rng);
                    self.spawn(Glyph::Sparkle, 3.0, -4.0, 0.0, -4.0, 0.8);
                }
                if rng.chance(0.15) {
                    self.at_mouth(Glyph::Cup, 1.4);
                    self.sfx(Sfx::Drink);
                    self.play(DRINK, false, 0.0);
                    self.phase_t = 1.7;
                } else {
                    if let Some(sc) = &mut props.scene {
                        sc.food -= if self.liked { 0.09 } else { 0.06 };
                    }
                    self.at_mouth(Glyph::Chopsticks, 0.6);
                    self.sfx(Sfx::Munch);
                    self.play(BITE, false, 0.0);
                    self.phase_t = 1.4;
                }
            }
            _ => {
                if self.seq_done() {
                    self.finish_activity(props);
                    self.set_mode(Mode::Happy, 1.2);
                }
            }
        }
    }

    /// Bath: steps into the tub, closes the curtain, scrubs, shampoos, splashes, then steps out clean.
    pub(super) fn do_tub(&mut self, dt: f32, world: &World, props: &mut Props, rng: &mut Rng) {
        if self.approach_scene(SceneKind::Tub, HOP_IN, dt, world, props, rng) {
            return;
        }
        if self.phase == PH_ENTER {
            if self.seq_done() {
                self.phase = PH_CURTAIN_CLOSE;
                self.left = rng.range(12.0, 16.0);
                self.play(SOAK, true, 99.0);
                self.sfx(Sfx::Splash);
            }
            return;
        }
        // Steam and bubbles while in the water.
        self.emit -= dt;
        if self.emit <= 0.0 && self.phase != PH_EXIT {
            self.emit = 0.35;
            let g = if rng.chance(0.6) { Glyph::Bubble } else { Glyph::Steam };
            self.spawn(g, rng.range(-14.0, 10.0), rng.range(-4.0, 6.0), rng.range(-2.0, 2.0), -6.0, 1.0);
        }
        match self.phase {
            PH_CURTAIN_CLOSE => {
                let Some(sc) = &mut props.scene else { return };
                sc.curtain = (sc.curtain + dt / 1.2).min(1.0);
                if sc.curtain >= 1.0 {
                    self.phase = PH_MAIN;
                    self.phase_t = 0.0;
                }
            }
            PH_MAIN => {
                self.left -= dt;
                if self.left <= 0.0 {
                    self.phase = PH_CURTAIN_OPEN;
                    self.play(SOAK, true, 99.0);
                    return;
                }
                if self.phase_t > 0.0 {
                    if self.sub == 4 && rng.chance(dt * 6.0) {
                        self.spawn(Glyph::Drop, rng.range(-12.0, 10.0), 2.0, rng.range(-10.0, 10.0), -14.0, 0.7);
                    }
                    return;
                }
                let r = rng.f32();
                let (sub, seq, t): (u8, Seq, f32) = if r < 0.3 {
                    (1, SCRUB, rng.range(2.0, 3.5))
                } else if r < 0.5 {
                    for _ in 0..3 {
                        let x = rng.range(-6.0, 4.0);
                        self.spawn(Glyph::Bubble, x, -6.0, 0.0, -4.0, 1.4);
                    }
                    (2, SCRUB, rng.range(2.0, 3.0))
                } else if r < 0.68 {
                    (3, WASH_FACE, rng.range(1.5, 2.5))
                } else if r < 0.84 {
                    self.sfx(Sfx::Splash);
                    (4, SPLASH, rng.range(1.2, 2.0))
                } else {
                    self.spawn(Glyph::Note, 3.0, -8.0, 2.0, -6.0, 1.6);
                    self.sfx(Sfx::Sing);
                    (5, SOAK, 2.0)
                };
                self.sub = sub;
                self.phase_t = t;
                self.play(seq, true, t);
            }
            PH_CURTAIN_OPEN => {
                let Some(sc) = &mut props.scene else { return };
                sc.curtain = (sc.curtain - dt / 1.2).max(0.0);
                if sc.curtain <= 0.0 {
                    self.sink_to = 0.0;
                    self.play(HOP_OUT, false, 0.0);
                    self.phase = PH_EXIT;
                }
            }
            _ => {
                if self.seq_done() {
                    self.needs.bathe();
                    self.brain.feel(Feel::Cleaned);
                    self.say(Topic::BathDone);
                    self.sparkles(rng);
                    for i in 0..3 {
                        self.spawn(Glyph::Drop, -8.0 + i as f32 * 6.0, 6.0, rng.range(-8.0, 8.0), 10.0, 0.8);
                    }
                    self.sfx(Sfx::Happy);
                    self.finish_activity(props);
                    self.set_mode(Mode::Happy, 1.5);
                }
            }
        }
    }

    /// Going to bed: climbs in, pulls the blanket up, the lamp goes off, sleeps until rested or woken.
    pub(super) fn do_bed(&mut self, dt: f32, world: &World, props: &mut Props, rng: &mut Rng) {
        if self.approach_scene(SceneKind::Bed, CLIMB_IN, dt, world, props, rng) {
            return;
        }
        let Some(sc) = &mut props.scene else { return };
        match self.phase {
            PH_ENTER => {
                if self.seq_done() {
                    self.play(LIE_DOWN, false, 0.0);
                    self.phase = PH_BLANKET;
                }
            }
            PH_BLANKET => {
                sc.blanket = (sc.blanket + dt / 1.5).min(1.0);
                if sc.blanket >= 1.0 && self.seq_done() {
                    self.phase = PH_MAIN;
                    self.phase_t = 2.0;
                    self.sub = 1;
                    self.left = rng.range(90.0, 200.0);
                    self.say(Topic::GoodNight);
                    self.set_mode(Mode::Sleep, self.left);
                }
            }
            PH_MAIN => {
                self.left -= dt;
                // The bedside lamp switches itself off once the pet has dozed off.
                if self.sub == 1 && self.phase_t <= 0.0 {
                    self.sub = 0;
                    sc.lamp = false;
                }
                self.emit -= dt;
                if self.emit <= 0.0 {
                    self.emit = 1.6;
                    self.spawn(Glyph::Zed, 1.0, -3.0, 4.0, -5.0, 2.4);
                }
                if rng.chance(dt / 10.0) {
                    self.sfx(Sfx::Snore);
                }
                // During the user's sleeping hours the pet sleeps on until they end.
                // Sent to bed by the user (or the user's own sleeping hours): sleeps until rested.
                if self.bedtime || self.ordered {
                    self.left = self.left.max(20.0);
                }
                let rested = self.brain.energy > self.rested_at() && self.act_t > 60.0 && !self.bedtime;
                if self.wake_req || self.left <= 0.0 || rested {
                    self.wake_req = false;
                    self.waking = true;
                    // Only woken for a moment at night it gets up in the dark.
                    let groggy = self.groggy > 0.0;
                    sc.lamp = !groggy;
                    self.say(if groggy { Topic::Sleepy } else { Topic::GoodMorning });
                    self.particles.retain(|p| p.glyph != Glyph::Zed);
                    self.sfx(Sfx::Yawn);
                    self.play(WAKE_BED, false, 0.0);
                    self.phase = PH_WAKE;
                }
            }
            PH_WAKE => {
                // Sitting up under the blanket: lower in the bed, legs covered.
                let lying = matches!(self.seq_key(), Key::Lie | Key::LieBlink);
                self.sink_to = if lying { -6.0 } else { -3.0 };
                if self.seq_done() {
                    self.sink_to = 0.0;
                    self.play(HOP_DOWN, false, 0.0);
                    self.phase = PH_EXIT;
                }
            }
            PH_EXIT => {
                sc.blanket = (sc.blanket - dt / 0.6).max(0.35);
                if self.seq_done() {
                    self.finish_activity(props);
                    self.set_mode(Mode::Idle, 1.0);
                }
            }
            _ => {
                if self.seq_done() {
                    self.finish_activity(props);
                    self.set_mode(Mode::Idle, 1.0);
                }
            }
        }
    }

    /// One exercise session with its own equipment and moves; tired, drinks water and rests afterwards.
    pub(super) fn do_exercise(&mut self, dt: f32, world: &World, props: &mut Props, rng: &mut Rng) {
        let kind = SceneKind::Gym(self.ex);
        if self.approach_scene(kind, READY, dt, world, props, rng) {
            return;
        }
        if self.entered() {
            self.left = self.ex.duration();
            let seq = match self.ex {
                Exercise::Yoga => YOGA,
                Exercise::Run => RUN,
                Exercise::Rope => ROPE,
                Exercise::Weights => WEIGHTS,
                Exercise::Squat => SQUATS,
                Exercise::Stretch => STRETCHES,
                Exercise::Aerobic => AEROBIC,
                Exercise::Bike => BIKE,
            };
            self.play(seq, true, 999.0);
            return;
        }
        match self.phase {
            PH_MAIN => {
                self.keep_at_it();
                self.left -= dt;
                self.brain.energy = (self.brain.energy - self.ex.effort() * dt * 0.3).max(0.0);
                let key = self.seq_key();
                // Hops: jumping rope and aerobics lift the whole body.
                let hop = match self.ex {
                    Exercise::Rope if key == Key::Air => -3.0,
                    Exercise::Aerobic if key == Key::ArmsUp => -1.5,
                    Exercise::Run if key == Key::Run1 => -1.0,
                    Exercise::Bike => 3.0,
                    _ => 0.0,
                };
                self.sink = hop;
                self.sink_to = hop;
                self.emit -= dt;
                if self.emit <= 0.0 {
                    self.emit = if self.ex == Exercise::Aerobic { 0.8 } else { 2.2 };
                    if self.ex == Exercise::Aerobic {
                        self.spawn(Glyph::Note, rng.range(-10.0, 8.0), -8.0, rng.range(-3.0, 3.0), -8.0, 1.4);
                    }
                    if self.left < self.ex.duration() * 0.6 {
                        self.spawn(Glyph::Sweat, 4.0, 1.0, 1.0, 6.0, 0.9);
                    }
                }
                if self.ex == Exercise::Rope && key == Key::Stand && rng.chance(dt * 2.0) {
                    self.sfx(Sfx::Step);
                }
                if self.left <= 0.0 {
                    self.sink_to = 0.0;
                    self.spawn(Glyph::Sweat, 4.0, 1.0, 1.0, 6.0, 1.2);
                    self.spawn(Glyph::Bottle, 2.0, 5.0, 0.0, 0.0, 3.0);
                    self.sfx(Sfx::Sad);
                    self.say(Topic::ExerciseDone);
                    self.play(WORN_OUT, false, 0.0);
                    self.phase = PH_COOLDOWN;
                }
            }
            _ => {
                if self.seq_done() {
                    self.needs.bump(6.0);
                    self.brain.feel(Feel::Played);
                    self.finish_activity(props);
                    self.set_mode(Mode::Sit, 2.5);
                }
            }
        }
    }

    /// Playing a video game alone: presses buttons, focuses, cheers on a win, sulks on a loss.
    pub(super) fn do_gaming(&mut self, dt: f32, world: &World, props: &mut Props, rng: &mut Rng) {
        if self.approach_scene(SceneKind::Console, SIT_DOWN, dt, world, props, rng) {
            return;
        }
        if self.entered() {
            self.left = rng.range(35.0, 55.0);
            self.score = 0;
            return;
        }
        match self.phase {
            PH_MAIN => {
                self.keep_at_it();
                self.left -= dt;
                if self.phase_t > 0.0 {
                    return;
                }
                if let Some(sc) = &mut props.scene {
                    sc.result = None;
                }
                if self.left <= 0.0 {
                    let won = self.score >= 0;
                    if let Some(sc) = &mut props.scene {
                        sc.result = Some(won);
                    }
                    self.play(if won { GAME_WIN } else { GAME_LOSE }, false, 0.0);
                    self.phase = PH_EXIT;
                    return;
                }
                let r = rng.f32();
                let (seq, looped, t): (Seq, bool, f32) = if r < 0.5 {
                    (PRESS, true, rng.range(2.0, 4.0))
                } else if r < 0.7 {
                    (FOCUS, false, 2.4)
                } else if r < 0.85 {
                    if let Some(sc) = &mut props.scene {
                        sc.result = Some(true);
                    }
                    self.score += 1;
                    self.sparkles(rng);
                    self.brain.feel(Feel::Won);
                    self.sfx(Sfx::Clap);
                    if rng.chance(0.4) {
                        self.say(Topic::GameWin);
                    }
                    (ROUND_WIN, false, 1.5)
                } else {
                    if let Some(sc) = &mut props.scene {
                        sc.result = Some(false);
                    }
                    self.score -= 1;
                    self.spawn(Glyph::Anger, 2.0, -6.0, 0.0, -3.0, 1.2);
                    self.brain.feel(Feel::Lost);
                    self.sfx(if rng.chance(0.5) { Sfx::Rant } else { Sfx::Sad });
                    if rng.chance(0.4) {
                        self.say(Topic::GameLose);
                    }
                    (ROUND_LOSE, false, 2.0)
                };
                self.phase_t = t;
                self.play(seq, looped, t);
            }
            _ => {
                if self.seq_done() {
                    let won = self.score >= 0;
                    self.finish_activity(props);
                    if won {
                        self.hearts(2, rng);
                        self.set_mode(Mode::Happy, 1.5);
                    } else {
                        self.set_mode(Mode::Sulk, 3.0);
                    }
                }
            }
        }
    }

    /// Dressing table: looks in the mirror, combs and ties her hair, make-up, perfume, a selfie,
    /// sometimes new clothes; happy and pretty at the end.
    pub(super) fn do_beauty(&mut self, dt: f32, world: &World, props: &mut Props, rng: &mut Rng) {
        if self.approach_scene(SceneKind::Vanity, STEP_IN, dt, world, props, rng) {
            return;
        }
        if self.entered() {
            self.left = rng.range(22.0, 34.0);
            return;
        }
        match self.phase {
            PH_MAIN => {
                self.keep_at_it();
                self.left -= dt;
                if self.phase_t > 0.0 {
                    return;
                }
                if self.left <= 0.0 {
                    self.sink_to = 0.0;
                    self.sparkles(rng);
                    self.hearts(2, rng);
                    self.sfx(Sfx::Happy);
                    if self.auto_outfit && rng.chance(0.5) {
                        self.want_dress = true;
                        self.sfx(Sfx::Zip);
                        self.say(Topic::Dressed);
                    }
                    self.play(DONE_BEAUTY, false, 0.0);
                    self.phase = PH_EXIT;
                    return;
                }
                let r = rng.f32();
                let (seq, looped, t): (Seq, bool, f32) = if r < 0.15 {
                    self.spawn(Glyph::Sparkle, -6.0, -2.0, 0.0, -4.0, 0.9);
                    (LOOK_MIRROR, false, 2.5)
                } else if r < 0.35 {
                    self.hold(Glyph::Comb, COMB_AT.0, COMB_AT.1, 2.8);
                    (COMB, true, rng.range(2.0, 3.0))
                } else if r < 0.45 {
                    (TIE_HAIR, true, 1.8)
                } else if r < 0.58 {
                    self.at_mouth(Glyph::Lipstick, 1.6);
                    (LIPSTICK, false, 1.8)
                } else if r < 0.68 {
                    self.spawn(Glyph::Puff, 3.0, 3.0, 0.0, 0.0, 1.6);
                    (POWDER, true, 1.8)
                } else if r < 0.78 {
                    self.spawn(Glyph::Spray, 5.0, 4.0, 0.0, 0.0, 1.2);
                    self.spawn(Glyph::Sparkle, 2.0, 2.0, 2.0, -4.0, 1.0);
                    self.sfx(Sfx::Splash);
                    (PERFUME, false, 1.6)
                } else if r < 0.88 {
                    self.spawn(Glyph::Flash, 7.0, -6.0, 0.0, 0.0, 0.5);
                    self.sfx(Sfx::Play);
                    if rng.chance(0.5) {
                        self.say(Topic::Selfie);
                    }
                    (SELFIE, false, 2.3)
                } else {
                    (STRIKE_POSE, false, 2.1)
                };
                self.phase_t = t;
                self.play(seq, looped, t);
            }
            _ => {
                if self.seq_done() {
                    self.finish_activity(props);
                    self.set_mode(Mode::Happy, 1.5);
                }
            }
        }
    }
}
