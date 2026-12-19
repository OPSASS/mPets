use super::*;

const LICK: Seq = &[(Key::Lick, 0.35), (Key::Happy, 0.3), (Key::Lick, 0.35), (Key::Stand, 0.2)];
const IN_BASIN: Seq = &[(Key::Alert, 1.2), (Key::Sad, 1.0), (Key::Scrub1, 0.6)];
const SPLASHY: Seq = &[(Key::Paw, 0.15), (Key::Alert, 0.15), (Key::Paw, 0.15), (Key::Alert, 0.3)];
const RELUCTANT: Seq = &[(Key::Sad, 1.5), (Key::SitBlink, 0.6), (Key::Sad, 1.0)];
const CIRCLE: Seq = &[(Key::Walk0, 0.15), (Key::Walk1, 0.15), (Key::Walk2, 0.15), (Key::Walk3, 0.15)];
const SETTLE: Seq = &[(Key::Loaf, 0.6), (Key::LoafBlink, 0.4), (Key::Curl, 0.4)];
const ASK: Seq = &[(Key::Beg, 0.8), (Key::Wave0, 0.3), (Key::Beg, 0.8), (Key::Sit, 0.9)];
const ASK_HUMAN: Seq = &[(Key::Beg, 0.8), (Key::Wave0, 0.3), (Key::Beg, 0.8), (Key::Stand, 0.9)];
const PAT: Seq = &[(Key::Paw, 0.25), (Key::Stand, 0.2), (Key::Happy, 0.4)];
const SCRATCH_UI: Seq = &[
    (Key::Paw, 0.15),
    (Key::Crouch, 0.15),
    (Key::Paw, 0.15),
    (Key::Crouch, 0.15),
    (Key::Paw, 0.15),
    (Key::Crouch, 0.15),
    (Key::Happy, 0.3),
];

/// Extra phases.
const PH_CLEAN: u8 = 11;
const PH_SHAKE: u8 = 12;
const PH_SETTLE: u8 = 10;
const PH_WAKE: u8 = 11;

impl Pet {
    /// Animal meal: the bowl falls from the cursor; the user may carry the pet to it,
    /// otherwise the pet goes there by itself after a moment.
    pub(super) fn do_feed(&mut self, dt: f32, g: Ground, world: &World, props: &mut Props, rng: &mut Rng) {
        let half = props.bowl_half();
        if self.phase == PH_EXIT {
            if self.seq_done() {
                self.finish_activity(props);
                self.hearts(2, rng);
                self.set_mode(Mode::Happy, 1.2);
            }
            return;
        }
        let lost = props.bowl.as_ref().is_none_or(|b| b.held || b.fade.is_some());
        if lost || self.act_t > 30.0 {
            // No bowl, or it cannot be reached: put one down right in front of the pet.
            self.act_t = 0.0;
            let bx = self.spot_ahead(g, half, 4.0);
            props.bowl = Some(Bowl::new(bx, g.y as f32));
            self.set_mode(Mode::Sit, 0.0);
            return;
        }
        let b = props.bowl.as_mut().unwrap();
        let dx = b.x - self.x;
        if b.falling() {
            if dx.abs() > 1.0 {
                self.facing = dx.signum();
            }
            self.ensure(Mode::Sit);
            return;
        }
        if self.mode == Mode::Eat {
            b.food -= dt / 5.0;
            self.emit -= dt;
            if self.emit <= 0.0 {
                self.emit = 0.7;
                self.sfx(Sfx::Munch);
                if rng.chance(0.3) {
                    self.spawn(Glyph::Drop, 3.0, 6.0, 0.0, 6.0, 0.5);
                }
            }
            if b.food <= 0.0 {
                b.food = 0.0;
                b.fade = Some(2.0);
                self.needs.feed(rng);
                self.pee_t = self.pee_t.min(rng.range(300.0, 600.0));
                self.brain.feel(Feel::Fed);
                self.play(LICK, false, 0.0);
                self.phase = PH_EXIT;
            }
            return;
        }
        let (bx, by) = (b.x, b.ground_y);
        let reach = self.half_w + half - 6.0;
        let same = (by - g.y as f32).abs() <= 3.0 && bx >= g.left as f32 && bx <= g.right as f32;
        if same && dx.abs() <= reach + 3.0 {
            if dx.abs() > 0.5 {
                self.facing = dx.signum();
            }
            self.set_mode(Mode::Eat, 0.0);
            return;
        }
        // Looks at the bowl for a moment first (time for the user to carry it over).
        if self.act_t < 2.5 && !same {
            self.facing = dx.signum();
            self.ensure(Mode::Sit);
            if self.emit <= 0.0 {
                self.emit = 2.0;
                self.spawn(Glyph::Fish, -3.0, -7.0, 0.0, -4.0, 1.6);
            }
            return;
        }
        let target = bx - dx.signum() * reach;
        self.travel(target, by, None, dt, world, rng);
    }

    /// Animal bath: a basin appears, the user drags the pet in and scrubs it by moving the cursor over it.
    pub(super) fn do_basin(&mut self, dt: f32, inp: &Input, world: &World, props: &mut Props, rng: &mut Rng) {
        match self.phase {
            PH_GO => {
                if props.scene.as_ref().map(|s| s.kind) != Some(SceneKind::Basin) {
                    if !self.place_scene(SceneKind::Basin, world, props) {
                        self.activity = Activity::None;
                        return;
                    }
                    self.spawn(Glyph::Sweat, 4.0, 0.0, 0.0, 4.0, 1.2);
                    self.sfx(Sfx::Sad);
                }
                self.phase = PH_WAIT;
                self.act_t = 0.0;
                self.play(RELUCTANT, true, 999.0);
            }
            PH_WAIT => {
                // Not going in on its own; gives up after a while.
                if self.act_t > 40.0 {
                    self.finish_activity(props);
                    self.set_mode(Mode::Happy, 1.0);
                    return;
                }
                if let Some(sc) = &props.scene {
                    let dx = sc.x - self.x;
                    if dx.abs() > 1.0 {
                        self.facing = dx.signum();
                    }
                }
                if self.mode != Mode::Act {
                    self.play(RELUCTANT, true, 999.0);
                }
            }
            PH_MAIN => {
                self.scrubbing = true;
                let (cx, cy) = inp.cursor;
                let over = (cx - self.x).abs() < self.half_w * 1.1 && cy > self.y - self.body_h * 1.2 && cy < self.y + 10.0;
                let moved = ((cx - self.last_scrub.0).powi(2) + (cy - self.last_scrub.1).powi(2)).sqrt();
                self.last_scrub = (cx, cy);
                if over && moved > 1.5 {
                    self.touched();
                    self.bath_progress += moved.min(40.0) / (self.body_h * 16.0);
                    self.emit -= dt;
                    if self.emit <= 0.0 {
                        self.emit = 0.12;
                        let s = props.s.max(1.0);
                        let (px, py) = ((cx - self.x) / s, (cy - (self.y - self.body_h)) / s);
                        self.spawn(Glyph::Bubble, px, py, rng.range(-4.0, 4.0), -6.0, 0.9);
                    }
                    if rng.chance(dt * 1.5) {
                        self.sfx(Sfx::Splash);
                    }
                }
                if let Some(sc) = &mut props.scene {
                    sc.foam = self.bath_progress.min(1.0);
                }
                if self.bath_progress >= 1.0 {
                    self.scrubbing = false;
                    self.needs.bathe();
                    self.brain.feel(Feel::Cleaned);
                    self.sparkles(rng);
                    self.sink = 0.0;
                    self.sink_to = 0.0;
                    let half = 17.0 * props.s + self.half_w;
                    let tx = props.scene.as_ref().map(|s| s.x).unwrap_or(self.x) + self.facing * half;
                    let ty = self.y;
                    let act = self.activity;
                    self.jump_to(tx, ty);
                    self.activity = act;
                    self.phase = PH_CLEAN;
                    return;
                }
                // Reactions: shaking, splashing, sometimes trying to escape.
                if self.phase_t <= 0.0 {
                    self.phase_t = rng.range(2.5, 4.0);
                    let r = rng.f32();
                    if r < 0.18 && self.bath_progress < 0.75 && self.brain.personality != Personality::Lazy {
                        self.scrubbing = false;
                        self.sink = 0.0;
                        self.sink_to = 0.0;
                        self.spawn(Glyph::Bang, -1.0, -10.0, 0.0, 0.0, 0.6);
                        self.sfx(Sfx::Startle);
                        self.phase = PH_WAIT;
                        self.act_t = 0.0;
                        let dir = rng.sign();
                        self.fall_keep(dir * 260.0, -420.0);
                        return;
                    } else if r < 0.45 {
                        self.sfx(Sfx::Splash);
                        for i in 0..4 {
                            self.spawn(Glyph::Drop, -10.0 + i as f32 * 6.0, 4.0, rng.range(-10.0, 10.0), -12.0, 0.7);
                        }
                        self.play(SHAKE, false, 0.0);
                    } else if r < 0.65 {
                        self.sfx(Sfx::Splash);
                        self.play(SPLASHY, false, 0.0);
                    } else {
                        self.voice();
                        self.play(IN_BASIN, true, 999.0);
                    }
                } else if self.seq_done() {
                    self.play(IN_BASIN, true, 999.0);
                }
            }
            PH_CLEAN => {
                // Landed outside the basin: shake the water off.
                if !matches!(self.mode, Mode::Air) {
                    props.scene = None;
                    self.sfx(Sfx::Splash);
                    for i in 0..6 {
                        let side = if i % 2 == 0 { -1.0 } else { 1.0 };
                        self.spawn(Glyph::Drop, side * 8.0, 4.0, side * rng.range(10.0, 22.0), -10.0, 0.8);
                    }
                    self.play(SHAKE, false, 0.0);
                    self.phase = PH_SHAKE;
                }
            }
            _ => {
                if self.seq_done() {
                    self.sparkles(rng);
                    self.hearts(2, rng);
                    self.sfx(Sfx::Happy);
                    self.finish_activity(props);
                    self.set_mode(Mode::Happy, 1.5);
                }
            }
        }
    }

    /// The user dropped the pet: if it is over the basin, it lands in the water.
    pub(super) fn drop_in_basin(&mut self, props: &mut Props) -> bool {
        let Some(sc) = &props.scene else { return false };
        if sc.kind != SceneKind::Basin || !matches!(self.phase, PH_WAIT | PH_GO) {
            return false;
        }
        let half = 17.0 * props.s;
        if (self.x - sc.x).abs() > half || (self.y - sc.y).abs() > self.body_h * 1.3 {
            return false;
        }
        let surface = sc.surface(half);
        let (x, sink) = (sc.x, sc.sink());
        if !self.land_on(surface) {
            return false;
        }
        self.x = x;
        self.vx = 0.0;
        self.vy = 0.0;
        self.sink_to = sink;
        self.phase = PH_MAIN;
        self.phase_t = 2.5;
        self.last_scrub = (self.x, self.y);
        self.sfx(Sfx::Splash);
        self.spawn(Glyph::Drop, -6.0, 6.0, -10.0, -12.0, 0.6);
        self.spawn(Glyph::Drop, 6.0, 6.0, 10.0, -12.0, 0.6);
        self.play(IN_BASIN, true, 999.0);
        true
    }

    /// Sleeping in its own basket: walks in, turns around, curls up; dreams; wakes slowly when touched.
    pub(super) fn do_pet_bed(&mut self, dt: f32, world: &World, props: &mut Props, rng: &mut Rng) {
        match self.phase {
            // Its own home on the desktop: walks over and curls up there.
            PH_GO if self.home.is_some() && !self.companion => {
                let (hx, hy) = self.home.unwrap_or((self.x, self.y));
                if self.travel(hx, hy, Some(0), dt, world, rng) {
                    self.sink_to = 0.0;
                    self.play(CIRCLE, false, 0.0);
                    self.phase = PH_ENTER;
                } else if self.act_t > 40.0 {
                    // Could not get there: sleeps where it is.
                    self.home = None;
                }
            }
            PH_GO => {
                if props.scene.as_ref().map(|s| s.kind) != Some(SceneKind::PetBed) && !self.place_scene(SceneKind::PetBed, world, props) {
                    self.activity = Activity::None;
                    return;
                }
                if self.reach_scene(dt, world, props, rng) {
                    self.sink_to = props.scene.as_ref().map(|s| s.sink()).unwrap_or(0.0);
                    self.play(CIRCLE, false, 0.0);
                    self.phase = PH_ENTER;
                }
            }
            PH_ENTER => {
                // Turns around a couple of times before lying down.
                let turn = (self.anim * 3.3) as i32 % 2 == 0;
                self.facing = if turn { 1.0 } else { -1.0 };
                if self.seq_done() {
                    self.play(SETTLE, false, 0.0);
                    self.phase = PH_SETTLE;
                }
            }
            PH_SETTLE => {
                if self.seq_done() {
                    self.phase = PH_MAIN;
                    self.left = rng.range(60.0, 150.0);
                    self.dream_cd = rng.range(6.0, 12.0);
                    self.set_mode(Mode::Sleep, self.left);
                }
            }
            PH_MAIN => {
                self.left -= dt;
                self.emit -= dt;
                if self.emit <= 0.0 {
                    self.emit = 1.6;
                    self.spawn(Glyph::Zed, 1.0, -3.0, 4.0, -5.0, 2.4);
                }
                if self.bedtime || self.ordered {
                    self.left = self.left.max(20.0);
                }
                let rested = self.brain.energy > self.rested_at() && self.act_t > 50.0 && !self.bedtime;
                if self.wake_req || self.left <= 0.0 || rested {
                    self.wake_req = false;
                    self.waking = true;
                    self.particles.retain(|p| p.glyph != Glyph::Zed);
                    self.sfx(Sfx::Yawn);
                    self.play(WAKE_ANIMAL, false, 0.0);
                    self.phase = PH_WAKE;
                }
            }
            _ => {
                if self.seq_done() {
                    self.finish_activity(props);
                    self.set_mode(Mode::Walk, 1.5);
                }
            }
        }
    }

    /// Its play tower: over to the foot of it, up ledge by ledge with a pause on each, a rest
    /// on top, then a jump back down.
    fn do_gym(&mut self, dt: f32, world: &World, rng: &mut Rng) {
        let stop = |p: &mut Pet| {
            p.activity = Activity::None;
            p.set_mode(Mode::Happy, 1.0);
        };
        if self.gym.is_empty() || self.act_t > 90.0 {
            stop(self);
            return;
        }
        if self.mode == Mode::Air || self.path.is_some() {
            return;
        }
        let Some(g) = self.ground else { return };
        match self.phase {
            PH_GO => {
                let foot = self.gym[0].0;
                let Some(floor) = world.floor_at(foot) else {
                    stop(self);
                    return;
                };
                let side = if self.x < foot { -1.0 } else { 1.0 };
                if self.travel(foot + side * self.half_w * 2.0, floor.y as f32, Some(0), dt, world, rng) || self.act_t > 30.0 {
                    self.gym_i = 0;
                    self.phase = PH_MAIN;
                    self.phase_t = 0.4;
                }
            }
            PH_MAIN => {
                if self.phase_t > 0.0 {
                    self.ensure(Mode::Sit);
                    return;
                }
                let Some(&(tx, ty)) = self.gym.get(self.gym_i) else {
                    self.phase = PH_SETTLE;
                    self.left = rng.range(8.0, 16.0);
                    self.hearts(1, rng);
                    self.set_mode(Mode::Loaf, self.left);
                    return;
                };
                if (g.y as f32 - ty).abs() <= 3.0 && (self.x - tx).abs() < self.half_w * 3.0 {
                    self.gym_i += 1;
                    self.phase_t = rng.range(0.6, 1.4);
                    self.brain.feel(Feel::Played);
                } else if self.gym_i > 0 && g.hwnd == 0 && !self.roam {
                    // Fell off: try again from the bottom another time.
                    stop(self);
                } else {
                    self.jump_to(tx, ty);
                }
            }
            _ => {
                self.left -= dt;
                if self.left > 0.0 {
                    self.ensure(Mode::Loaf);
                    return;
                }
                let floor = world.floor_at(self.x).map_or(self.y, |f| f.y as f32);
                let tx = self.x + self.facing * self.half_w * 4.0;
                self.activity = Activity::None;
                self.jump_to(tx, floor);
            }
        }
    }

    /// Autonomous play and social behaviors.
    pub(super) fn do_play(&mut self, dt: f32, inp: &Input, world: &World, props: &mut Props, rng: &mut Rng) {
        if self.play_kind == PlayKind::Laser {
            self.do_laser(dt, world, props, rng);
            return;
        }
        if self.play_kind == PlayKind::Movie {
            self.do_movie(dt, world, rng);
            return;
        }
        if self.play_kind == PlayKind::Gym {
            self.do_gym(dt, world, rng);
            return;
        }
        let Some(g) = self.ground else { return };
        let (cx, cy) = inp.cursor;
        let dx = cx - self.x;
        let near_floor = cy > g.y as f32 - self.body_h * 1.6 && cy < g.y as f32 + 30.0;
        let on_ledge = cx > g.left as f32 && cx < g.right as f32;
        let stop = |p: &mut Pet| {
            p.activity = Activity::None;
            p.set_mode(Mode::Sit, 1.5);
        };
        let limit = if self.play_kind == PlayKind::CarryCursor { CARRY_TIME + CHASE_BACK + 20.0 } else { 45.0 };
        if self.act_t > limit {
            props.cursor = None;
            stop(self);
            return;
        }
        match self.play_kind {
            PlayKind::CarryCursor => match self.phase {
                PH_GO => {
                    if !(near_floor && on_ledge) || self.cursor_cd > 0.0 {
                        stop(self);
                        return;
                    }
                    if dx.abs() < self.half_w * 0.6 {
                        props.cursor = Some(FakeCursor::held(cx, cy));
                        self.sfx(Sfx::Play);
                        self.facing = rng.sign();
                        self.phase = PH_MAIN;
                        self.carry_left = CARRY_TIME;
                        self.phase_t = CARRY_TIME;
                    } else {
                        let sp = self.run_speed() * 0.8;
                        if !self.go_toward(cx, sp, dt, world, rng, 0.0, Mode::Chase) {
                            stop(self);
                        }
                    }
                }
                PH_CHASE => {
                    // Runs after the pointer the user took back; catches it again if it can.
                    if self.phase_t <= 0.0 {
                        self.activity = Activity::None;
                        self.cursor_cd = 20.0;
                        self.sfx(Sfx::Sad);
                        self.spawn(Glyph::Tear, 2.0, -6.0, 0.0, 3.0, 1.2);
                        self.set_mode(Mode::Sit, 2.5);
                        return;
                    }
                    let dy = cy - (self.y - self.body_h * 0.3);
                    if dx.abs() < self.half_w * 0.6 && dy.abs() < self.body_h * 0.8 {
                        props.cursor = Some(FakeCursor::held(cx, cy));
                        self.sfx(Sfx::Play);
                        self.path = None;
                        self.phase = PH_MAIN;
                        self.phase_t = self.carry_left.max(3.0);
                        return;
                    }
                    if dx.abs() > 1.0 {
                        self.facing = dx.signum();
                    }
                    if self.roam {
                        let stale = self.path.is_none_or(|p| (p.b.0 - cx).abs() + (p.b.1 - cy).abs() > 40.0);
                        if stale {
                            self.path = None;
                            self.pace = 2.2;
                            self.roam_to(cx, cy + self.body_h * 0.3);
                        }
                    } else if near_floor {
                        self.go_toward(cx, self.run_speed(), dt, world, rng, 0.0, Mode::Chase);
                    } else {
                        self.ensure(Mode::Watch);
                    }
                }
                _ => {
                    let sp = self.run_speed() * 0.7;
                    self.ensure(Mode::Carry);
                    if self.roam {
                        // Off to anywhere on the screen with it.
                        if self.path.is_none() {
                            let [l, t, r, b] = self.roam_area;
                            self.pace = 1.6;
                            self.roam_to(rng.range(l, r), rng.range(t + self.body_h, b));
                        }
                    } else {
                        // Turns round by itself at the end of the ledge.
                        self.walk_step(sp, dt, world, rng, 0.0);
                    }
                    if self.phase_t <= 0.0 {
                        if let Some(c) = &mut props.cursor {
                            c.throw(self.facing * rng.range(150.0, 300.0), -rng.range(100.0, 250.0));
                        }
                        self.sfx(Sfx::Drop);
                        self.activity = Activity::None;
                        self.set_mode(Mode::Happy, 1.2);
                    }
                }
            },
            PlayKind::LieOnCursor => match self.phase {
                PH_GO => {
                    if !(near_floor && on_ledge) {
                        stop(self);
                        return;
                    }
                    if dx.abs() < 4.0 {
                        self.phase = PH_MAIN;
                        self.set_mode(Mode::Lie, rng.range(6.0, 12.0));
                    } else {
                        let sp = self.walk_speed() * 1.3;
                        if !self.go_toward(cx, sp, dt, world, rng, 0.0, Mode::Walk) {
                            stop(self);
                        }
                    }
                }
                _ => {
                    if self.mode != Mode::Lie || self.timer <= 0.0 {
                        self.activity = Activity::None;
                        self.set_mode(if rng.chance(0.4) { Mode::Sleep } else { Mode::Sit }, rng.range(3.0, 10.0));
                    }
                }
            },
            PlayKind::WatchCursor => {
                if self.phase == PH_GO {
                    self.phase = PH_MAIN;
                    self.phase_t = rng.range(5.0, 12.0);
                }
                // Small cursor wiggles right in front do not make it turn back and forth, nor does
                // being stroked (the hand on its tail is not something to look at).
                if dx.abs() > 25.0 && !inp.hover {
                    self.facing = dx.signum();
                }
                self.ensure(Mode::Sit);
                let can_chase = self.chase_enabled && self.cursor_cd <= 0.0 && near_floor && dx.abs() < 400.0;
                if can_chase && rng.chance(dt * 0.08) {
                    self.activity = Activity::None;
                    self.chase_cd = 4.0;
                    self.alert();
                } else if self.phase_t <= 0.0 {
                    stop(self);
                }
            }
            PlayKind::Approach => match self.phase {
                PH_GO => {
                    if dx.abs() < 70.0 || !on_ledge {
                        self.facing = if dx.abs() > 1.0 { dx.signum() } else { self.facing };
                        self.voice();
                        self.say(Topic::InvitePlay);
                        self.spawn(Glyph::Question, -2.0, -8.0, 0.0, -2.0, 1.8);
                        self.interact_t = 3.0;
                        self.play(if self.human { ASK_HUMAN } else { ASK }, false, 0.0);
                        self.phase = PH_MAIN;
                        self.phase_t = 5.0;
                    } else {
                        let sp = self.walk_speed() * 1.2;
                        if !self.go_toward(cx - dx.signum() * 60.0, sp, dt, world, rng, 0.0, Mode::Walk) {
                            stop(self);
                        }
                    }
                }
                _ => {
                    if inp.hover {
                        self.hearts(2, rng);
                        self.activity = Activity::None;
                        self.set_mode(Mode::Happy, 1.5);
                    } else if self.phase_t <= 0.0 {
                        self.spawn(Glyph::Dots, -2.0, -8.0, 0.0, -2.0, 1.2);
                        self.activity = Activity::None;
                        self.set_mode(Mode::Sit, 2.0);
                    } else if self.seq_done() {
                        self.ensure(Mode::Sit);
                    }
                }
            },
            PlayKind::Laser | PlayKind::Movie | PlayKind::Gym => {}
            PlayKind::Gift => match self.phase {
                PH_GO => {
                    if props.gift.is_none() {
                        props.gift = Some(Gift { x: self.x, y: self.y, kind: (rng.next_u64() % 3) as usize, held: true, life: 90.0, vy: 0.0 });
                    }
                    let arrived = dx.abs() < 60.0 || !on_ledge || self.act_t > 10.0;
                    if arrived {
                        if let Some(gift) = &mut props.gift {
                            gift.held = false;
                            let x = self.x + self.facing * (self.half_w + 10.0);
                            gift.x = x.clamp(g.left as f32 + 8.0, g.right as f32 - 8.0);
                            gift.y = g.y as f32;
                            gift.life = 40.0;
                        }
                        self.say(Topic::Gift);
                        self.voice();
                        self.hearts(1, rng);
                        self.interact_t = 2.0;
                        self.activity = Activity::None;
                        self.play(GREET, false, 0.0);
                    } else {
                        let sp = self.walk_speed() * 1.2;
                        if !self.go_toward(cx - dx.signum() * 50.0, sp, dt, world, rng, 0.0, Mode::Carry) {
                            self.act_t = 11.0;
                        }
                    }
                }
                _ => stop(self),
            },
        }
    }

    pub(super) fn do_mischief(&mut self, dt: f32, world: &World, mis: &mut Mischief, rng: &mut Rng) {
        let Some(id) = self.target else {
            self.activity = Activity::None;
            return;
        };
        let Some((state, ex, ebot, ehalf)) = mis.info(id) else {
            self.target = None;
            self.activity = Activity::None;
            return;
        };
        let done = |p: &mut Pet| {
            p.target = None;
            p.activity = Activity::None;
        };
        match state {
            GrabState::Home => {
                if self.act_t > 15.0 {
                    // Out of reach: give up and restore the original.
                    mis.discard(id);
                    done(self);
                    self.set_mode(Mode::Sit, 2.0);
                    return;
                }
                if self.phase == PH_MAIN {
                    // Scratching, chewing or jumbling animation running.
                    if self.seq_done() {
                        match self.mis_kind {
                            MisKind::Bite => {
                                mis.bite(id, self.x);
                                self.sfx(Sfx::Munch);
                                for i in 0..3 {
                                    self.spawn(Glyph::Puff, self.facing * (5.0 + i as f32), -4.0, self.facing * 3.0, 1.0, 0.7);
                                }
                            }
                            MisKind::Scramble => {
                                mis.scramble(id);
                                self.sfx(Sfx::Play);
                            }
                            _ => {
                                mis.scratch(id);
                                self.sfx(Sfx::Scratch);
                            }
                        }
                        done(self);
                        self.set_mode(Mode::Happy, 1.0);
                    }
                    return;
                }
                let side = if ex >= self.x { -1.0 } else { 1.0 };
                let stand_x = if self.mis_kind == MisKind::Cover { ex } else { ex + side * (self.half_w * 0.7 + ehalf * 0.5) };
                if (stand_x - self.x).abs() > 4.0 {
                    let sp = self.walk_speed() * 1.5;
                    self.go_toward(stand_x, sp, dt, world, rng, 0.0, Mode::Walk);
                    return;
                }
                if (ex - self.x).abs() > 1.0 {
                    self.facing = (ex - self.x).signum();
                }
                match self.mis_kind {
                    MisKind::Toss => {
                        if ebot < self.y - self.body_h * 0.35 {
                            // At body/head height: swat it flying
                            let vx = self.facing * rng.range(350.0, 650.0);
                            let vy = -rng.range(250.0, 550.0);
                            mis.release(id, vx, vy);
                            done(self);
                            self.sfx(Sfx::Play);
                            self.set_mode(Mode::Kick, 0.35);
                            self.hearts(1, rng);
                        } else {
                            // At foot level or just below the edge: pick it up and carry it off
                            mis.pick(id);
                            self.facing = rng.sign();
                            self.set_mode(Mode::Carry, rng.range(2.0, 4.0));
                        }
                    }
                    MisKind::Push => {
                        mis.pick(id);
                        self.set_mode(Mode::Carry, rng.range(1.5, 3.0));
                    }
                    MisKind::Tilt => {
                        mis.tilt(id, rng.sign() * rng.range(10.0, 25.0));
                        self.sfx(Sfx::Play);
                        done(self);
                        self.play(PAT, false, 0.0);
                    }
                    MisKind::Scratch => {
                        self.phase = PH_MAIN;
                        self.sfx(Sfx::Scratch);
                        self.play(SCRATCH_UI, false, 0.0);
                    }
                    MisKind::Bite => {
                        self.phase = PH_MAIN;
                        self.play(CHEW, false, 0.0);
                    }
                    MisKind::Scramble => {
                        self.phase = PH_MAIN;
                        self.play(SCRATCH_UI, false, 0.0);
                    }
                    MisKind::Spin => {
                        mis.spin(id, rng.sign() * rng.range(720.0, 1200.0));
                        self.sfx(Sfx::Play);
                        done(self);
                        self.play(PAT, false, 0.0);
                    }
                    MisKind::Bat => {
                        mis.release(id, rng.range(-120.0, 120.0), -rng.range(500.0, 750.0));
                        self.sfx(Sfx::Play);
                        done(self);
                        self.set_mode(Mode::Kick, 0.35);
                        self.hearts(1, rng);
                    }
                    MisKind::Wiggle => {
                        mis.wiggle(id, rng.range(1.2, 2.0));
                        self.sfx(Sfx::Play);
                        done(self);
                        self.play(PAT, false, 0.0);
                    }
                    MisKind::Cover => {
                        mis.discard(id);
                        done(self);
                        let m = if rng.chance(0.5) { Mode::Lie } else { Mode::Sleep };
                        self.set_mode(m, rng.range(8.0, 18.0));
                    }
                }
            }
            GrabState::Held => {
                self.ensure(Mode::Carry);
                let sp = self.walk_speed() * 1.2;
                self.walk_step(sp, dt, world, rng, 0.0);
                if self.mis_kind == MisKind::Push {
                    // Shoves it along its own line, in front of the pet.
                    mis.hold_at(id, self.x + self.facing * (self.half_w * 0.8 + ehalf), ebot);
                    if self.timer <= 0.0 {
                        mis.rest(id);
                        done(self);
                        self.set_mode(Mode::Happy, 0.8);
                    }
                } else if self.timer <= 0.0 {
                    mis.release(id, self.facing * 450.0, -380.0);
                    done(self);
                    self.sfx(Sfx::Drop);
                    self.set_mode(Mode::Kick, 0.3);
                }
            }
            _ => done(self),
        }
    }
}
