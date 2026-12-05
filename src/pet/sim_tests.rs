use super::*;
use crate::props::PRINT_LIFE;
use crate::talk::Topic;

/// Headless run on the real desktop layout: the pet stands on the taskbar of the first monitor.
struct Sim {
    pet: Pet,
    props: Props,
    mis: Mischief,
    world: World,
    rng: Rng,
    inp: Input,
    states: Vec<State>,
    night: bool,
    /// Stop the run as soon as this activity is over.
    watch: Option<Activity>,
}

impl Sim {
    fn new(human: bool) -> Self {
        let world = World::new(0);
        let floor = world.surfaces.iter().find(|s| s.hwnd == 0).copied().expect("a monitor");
        let mut pet = Pet::new(0.0, 0.0);
        pet.human = human;
        if human {
            pet.set_body(56.0, 112.0);
        } else {
            pet.set_body(96.0, 68.0);
        }
        pet.needs.coins = 50;
        let mid = (floor.left + floor.right) as f32 / 2.0;
        pet.put_on(floor, mid);
        let mut props = Props::new();
        props.s = 5.0;
        let inp = Input { cursor: (mid + 600.0, floor.y as f32 - 600.0), hover: false, buttons: false, stinky: false, night: false, bedtime: false, back: false };
        // MPETS_SEED replays one run; otherwise every run differs (the seed is printed on failure).
        let seed = std::env::var("MPETS_SEED").ok().and_then(|s| s.parse().ok()).unwrap_or_else(|| Rng::new().next_u64() % 100_000);
        eprintln!("seed {seed}");
        Sim { pet, props, mis: Mischief::new(), world, rng: Rng::seeded(seed), inp, states: Vec::new(), night: false, watch: None }
    }

    fn run(&mut self, secs: f32, mut each: impl FnMut(&mut Pet, &mut Props, &mut Input, f32)) {
        let dt = 0.05;
        let mut t = 0.0;
        while t < secs {
            each(&mut self.pet, &mut self.props, &mut self.inp, t);
            self.pet.update(dt, &self.inp, &self.world, &mut self.props, &mut self.mis, &mut self.rng);
            self.props.update(dt, &self.world, self.inp.cursor);
            self.mis.update(dt, &self.world);
            self.pet.sounds.clear();
            self.night |= self.pet.night(&self.props);
            let st = self.pet.state();
            if self.states.last() != Some(&st) {
                if std::env::var_os("MPETS_TRACE").is_some() {
                    eprintln!("{t:.1} {st:?} mode={:?} act={:?} ph={}", self.pet.mode, self.pet.activity, self.pet.phase);
                }
                self.states.push(st);
            }
            t += dt;
            if self.watch.is_some_and(|a| a != self.pet.activity) {
                return;
            }
        }
    }

    fn start(&mut self, a: Activity) {
        self.pet.start_activity(a, &mut self.props, &mut self.mis);
        self.watch = Some(a);
    }

    fn finished(&self) {
        assert_eq!(self.pet.activity, Activity::None, "states: {:?}", self.states);
        assert!(self.props.scene.is_none());
        assert_eq!(self.pet.sink_to, 0.0);
    }
}

#[test]
fn human_works_at_the_desk_and_earns_coins() {
    let mut s = Sim::new(true);
    let coins = s.pet.needs.coins;
    s.start(Activity::Work);
    s.run(90.0, |_, _, _, _| {});
    assert!(s.states.contains(&State::Working));
    assert!(s.pet.needs.coins > coins);
    s.finished();
}

#[test]
fn human_eats_at_the_table() {
    let mut s = Sim::new(true);
    s.pet.needs.hunger = 80.0;
    let (c, w) = (s.inp.cursor, &s.world as *const World);
    // SAFETY: `world` is not mutated while borrowed here.
    assert!(s.pet.feed(&mut s.props, &mut s.mis, c, unsafe { &*w }));
    s.watch = Some(Activity::Feed);
    s.run(60.0, |_, _, _, _| {});
    assert!(s.states.contains(&State::Eating));
    assert!(s.pet.needs.hunger < 80.0);
    s.finished();
}

#[test]
fn human_bathes_in_the_tub() {
    let mut s = Sim::new(true);
    s.pet.needs.dirt = 60.0;
    s.start(Activity::Bath);
    let mut closed = false;
    s.run(60.0, |_, props, _, _| {
        closed |= props.scene.as_ref().is_some_and(|sc| sc.curtain >= 1.0);
    });
    assert!(closed, "curtain never closed: {:?}", s.states);
    assert_eq!(s.pet.needs.dirt, 0.0);
    s.finished();
}

#[test]
fn human_sleeps_in_bed_dims_and_wakes_when_asked() {
    let mut s = Sim::new(true);
    s.start(Activity::Sleep);
    s.run(60.0, |pet, props, _, t| {
        if (30.0..30.06).contains(&t) {
            pet.lamp_clicked(props);
        }
    });
    assert!(s.night, "lamp never went off: {:?}", s.states);
    assert!(s.states.contains(&State::Sleeping) && s.states.contains(&State::WakingUp), "{:?}", s.states);
    s.finished();
}

#[test]
fn human_does_every_exercise() {
    for ex in Exercise::ALL {
        let mut s = Sim::new(true);
        let energy = s.pet.brain.energy;
        s.pet.start_exercise(ex, &mut s.props, &mut s.mis);
        s.watch = Some(Activity::Exercise);
        s.run(ex.duration() + 25.0, |_, _, _, _| {});
        assert!(s.states.contains(&State::Exercising), "{ex:?}");
        assert!(s.pet.brain.energy < energy, "{ex:?}");
        s.finished();
    }
}

#[test]
fn human_plays_video_games() {
    let mut s = Sim::new(true);
    s.start(Activity::Gaming);
    s.run(75.0, |_, _, _, _| {});
    assert!(s.states.contains(&State::Gaming));
    s.finished();
}

#[test]
fn animal_eats_from_a_bowl_dropped_at_the_cursor() {
    let mut s = Sim::new(false);
    s.pet.needs.hunger = 80.0;
    let g = s.pet.ground().unwrap();
    s.inp.cursor = (s.pet.x + 250.0, g.y as f32 - 300.0);
    let (c, w) = (s.inp.cursor, &s.world as *const World);
    // SAFETY: `world` is not mutated while borrowed here.
    s.pet.feed(&mut s.props, &mut s.mis, c, unsafe { &*w });
    s.watch = Some(Activity::Feed);
    assert!(s.props.bowl.as_ref().is_some_and(|b| (b.x - c.0).abs() < 1.0));
    s.run(30.0, |_, _, _, _| {});
    assert!(s.states.contains(&State::Eating));
    assert!(s.pet.needs.hunger < 80.0);
    s.finished();
}

#[test]
fn animal_bath_needs_the_user() {
    let mut s = Sim::new(false);
    s.pet.needs.dirt = 90.0;
    s.start(Activity::Bath);
    s.run(3.0, |_, _, _, _| {});
    let sc = s.props.scene.as_ref().expect("basin");
    let (bx, by) = (sc.x, sc.y);
    assert_eq!(s.pet.phase, animal_phase_wait());
    // The user carries the pet into the basin and scrubs it.
    s.pet.x = bx;
    s.pet.y = by;
    let mut inside = s.pet.drop_in_basin(&mut s.props);
    assert!(inside);
    let mut flip = 1.0;
    s.run(60.0, |pet, props, inp, _| {
        if pet.phase == animal_phase_wait() && !inside {
            return;
        }
        if pet.phase == animal_phase_wait() {
            // Escaped: put it back.
            inside = false;
            pet.x = bx;
            pet.y = by;
            pet.mode = Mode::Idle;
            pet.drop_in_basin(props);
            inside = true;
        }
        flip = -flip;
        inp.cursor = (pet.x + flip * 15.0, pet.y - pet.body_h * 0.5);
        inp.hover = true;
    });
    assert!(s.states.contains(&State::Cleaning));
    assert!(s.pet.needs.dirt < 1.0, "{:?}", s.states);
    s.finished();
}

fn animal_phase_wait() -> u8 {
    PH_WAIT
}

#[test]
fn animal_sleeps_in_its_basket_and_wakes_gently() {
    let mut s = Sim::new(false);
    s.start(Activity::Sleep);
    s.run(50.0, |pet, props, _, t| {
        if (35.0..35.06).contains(&t) {
            pet.scene_click(props, &mut Rng::new());
        }
    });
    assert!(s.states.contains(&State::Sleeping) && s.states.contains(&State::WakingUp), "{:?}", s.states);
    s.finished();
}

#[test]
fn left_alone_the_pet_lives_its_own_life() {
    for human in [false, true] {
        let mut s = Sim::new(human);
        s.run(600.0, |_, _, _, _| {});
        let mut kinds: Vec<State> = s.states.clone();
        kinds.sort_by_key(|k| *k as u8);
        kinds.dedup();
        assert!(kinds.len() >= 4, "human={human}: {kinds:?}");
    }
}

#[test]
fn cursor_games_stop_after_ten_seconds() {
    let mut s = Sim::new(false);
    s.pet.set_mode(Mode::Chase, 60.0);
    let mut chased = 0.0;
    s.run(30.0, |pet, _, inp, t| {
        // A cursor that keeps running away along the floor.
        let g = pet.ground().unwrap();
        inp.cursor = (pet.x + 300.0 * (t * 0.5).sin().signum(), g.y as f32 - 10.0);
        if matches!(pet.mode, Mode::Chase | Mode::Hunt | Mode::Grab) && pet.activity == Activity::None {
            chased += 0.05;
        }
    });
    assert!(chased <= CURSOR_PLAY + 0.2, "{chased}");
}

#[test]
fn she_does_her_make_up_at_the_dressing_table() {
    let mut s = Sim::new(true);
    s.pet.female = true;
    s.pet.auto_outfit = true;
    s.pet.start_beauty(&mut s.props, &mut s.mis);
    s.watch = Some(Activity::Beauty);
    let mut vanity = false;
    s.run(70.0, |_, props, _, _| {
        vanity |= props.scene.as_ref().is_some_and(|sc| sc.kind == SceneKind::Vanity);
    });
    assert!(vanity && s.states.contains(&State::Beauty), "{:?}", s.states);
    s.finished();
}

#[test]
fn left_alone_she_gets_lonely_cries_a_little_and_is_happy_when_the_user_returns() {
    let mut s = Sim::new(true);
    s.pet.female = true;
    s.pet.user_idle = 2200.0;
    s.pet.cry_cd = 0.0;
    let mut said = Vec::new();
    s.run(150.0, |pet, _, _, _| {
        said.extend(std::mem::take(&mut pet.says));
        // Keep the user away during the test.
        pet.user_idle = pet.user_idle.max(2200.0);
    });
    assert!(s.states.iter().any(|st| matches!(st, State::Crying | State::Sad)), "{:?}", s.states);
    // Crying stops by itself and does not start again right away.
    assert!(s.pet.cry_cd > 0.0 || !s.states.contains(&State::Crying));
    let cries = s.states.iter().filter(|st| **st == State::Crying).count();
    assert!(cries <= 1, "{:?}", s.states);
    s.inp.back = true;
    s.run(0.1, |_, _, _, _| {});
    s.inp.back = false;
    s.run(1.0, |pet, _, _, _| said.extend(std::mem::take(&mut pet.says)));
    assert!(said.contains(&Topic::Reunion), "{said:?}");
}

#[test]
fn no_sadness_when_turned_off() {
    let mut s = Sim::new(true);
    s.pet.sadness = 0;
    s.pet.user_idle = 5000.0;
    s.run(120.0, |pet, _, _, _| pet.user_idle = pet.user_idle.max(5000.0));
    assert!(!s.states.iter().any(|st| matches!(st, State::Crying | State::Sad)), "{:?}", s.states);
}

#[test]
fn goes_to_bed_at_bedtime() {
    let mut s = Sim::new(true);
    s.inp.bedtime = true;
    s.run(60.0, |_, _, _, _| {});
    assert!(s.states.contains(&State::Sleeping), "{:?}", s.states);
    assert_eq!(s.pet.activity, Activity::Sleep);
}

#[test]
fn compliments_make_her_shy_and_closer() {
    let mut s = Sim::new(true);
    s.run(3.0, |_, _, _, _| {});
    let before = s.pet.brain.affection;
    s.pet.praised(&mut s.props, &mut s.mis, &mut Rng::new());
    assert!(s.pet.brain.affection > before);
    assert!(s.pet.brain.emo.shyness > 0.3);
}

#[test]
fn two_pets_square_up_fight_and_stop() {
    let mut s = Sim::new(false);
    let floor = s.world.surfaces.iter().find(|f| f.hwnd == 0).copied().unwrap();
    let mut b = Pet::new(0.0, 0.0);
    b.companion = true;
    b.species = Species::Dog;
    b.set_body(96.0, 68.0);
    b.put_on(floor, s.pet.x + 260.0);
    let mut bp = Props::new();
    bp.s = 5.0;
    s.pet.start_social(Social::Fight, &mut s.props, &mut s.mis);
    b.start_social(Social::Fight, &mut bp, &mut s.mis);
    let (mut puffs, mut closest) = (0, f32::MAX);
    let mut t = 0.0;
    while t < 16.0 && (s.pet.social().is_some() || b.social().is_some()) {
        s.pet.buddy = Some(Buddy { x: b.x, y: b.y, half_w: b.half_w(), toy: None });
        b.buddy = Some(Buddy { x: s.pet.x, y: s.pet.y, half_w: s.pet.half_w(), toy: None });
        s.pet.update(0.05, &s.inp, &s.world, &mut s.props, &mut s.mis, &mut s.rng);
        b.update(0.05, &s.inp, &s.world, &mut bp, &mut s.mis, &mut s.rng);
        puffs += s.pet.particles.iter().filter(|p| p.glyph == Glyph::Puff).count();
        closest = closest.min((s.pet.x - b.x).abs());
        if std::env::var_os("MPETS_TRACE").is_some() && (t * 20.0) as i32 % 10 == 0 {
            eprintln!("{t:.1} a: {:?} ph={} {:?} x={:.0} anim={:.2} key={:?} | b: {:?} ph={} x={:.0}", s.pet.mode, s.pet.phase, s.pet.social(), s.pet.x, s.pet.anim, s.pet.key(), b.mode, b.phase, b.x);
        }
        t += 0.05;
    }
    assert!(s.pet.social().is_none() && b.social().is_none(), "the fight ends by itself");
    assert!(puffs > 0, "fur flies");
    assert!(closest < 140.0, "they walk up to each other: {closest}");
    // The companion never gets hungry or needs the toilet.
    assert!(!b.needs.hungry() && b.needs.poop_t.is_none());
}

#[test]
fn animals_roll_about_with_their_own_toys() {
    let mut s = Sim::new(false);
    s.pet.species = Species::Rabbit;
    s.start(Activity::Ball);
    let mut tussled = false;
    let mut kinds = Vec::new();
    s.run(40.0, |pet, props, _, _| {
        tussled |= pet.tussle > 0.0;
        if let Some(b) = &props.ball {
            if !kinds.contains(&b.kind) {
                kinds.push(b.kind);
            }
        }
    });
    assert!(kinds.iter().all(|k| *k == BallKind::Carrot), "{kinds:?}");
    assert!(tussled, "rolls on its back with the toy at least once");
}

#[test]
fn the_dog_brings_the_ball_back_to_the_cursor() {
    let mut s = Sim::new(false);
    s.pet.species = Species::Dog;
    let floor = s.pet.ground().unwrap();
    s.inp.cursor = (s.pet.x - 300.0, floor.y as f32 - 40.0);
    s.start(Activity::Ball);
    let (mut carried, mut dropped_near) = (false, false);
    s.run(30.0, |pet, props, inp, _| {
        carried |= pet.fetch == 1;
        if pet.fetch == 2 {
            if let Some(b) = &props.ball {
                dropped_near |= (b.x - inp.cursor.0).abs() < 160.0;
            }
        }
    });
    assert!(carried, "picks the ball up in its mouth");
    assert!(dropped_near, "drops it by the cursor");
}

#[test]
fn the_cat_sits_and_bats_the_yarn() {
    let mut s = Sim::new(false);
    s.start(Activity::Ball);
    s.pet.ball_kind = BallKind::Yarn;
    let mut batted = false;
    s.run(25.0, |pet, _, _, _| {
        batted |= pet.mode == Mode::Act && std::ptr::eq(pet.seq, BAT);
    });
    assert!(batted, "sits down and paws at the yarn");
}

#[test]
fn free_roam_walks_diagonally_and_stays_on_screen() {
    let mut s = Sim::new(false);
    let v = s.world.virt;
    s.pet.roam = true;
    s.pet.roam_area = [v.left as f32, v.top as f32, v.right as f32, s.pet.y];
    let (mut diagonal, mut ys) = (0, Vec::new());
    let mut last = (s.pet.x, s.pet.y);
    // Walks to a few far-apart spots (the brain also starts such walks by itself).
    let [l, t, r, b] = s.pet.roam_area;
    for (fx, fy) in [(0.2, 0.3), (0.8, 0.6), (0.4, 0.95), (0.9, 0.2)] {
        s.pet.end_activity(&mut s.props, &mut s.mis);
        s.pet.start_path(l + (r - l) * fx, t + (b - t) * fy);
        let mut n = 0;
        while s.pet.path.is_some() && n < 400 {
            s.run(0.05, |_, _, _, _| {});
            n += 1;
            let p = &s.pet;
            let (dx, dy) = (p.x - last.0, p.y - last.1);
            if dx.abs() > 0.3 && dy.abs() > 0.3 {
                diagonal += 1;
            }
            last = (p.x, p.y);
            ys.push(p.y);
        }
    }
    s.run(60.0, |pet, _, _, _| {
        let (dx, dy) = (pet.x - last.0, pet.y - last.1);
        if dx.abs() > 0.3 && dy.abs() > 0.3 {
            diagonal += 1;
        }
        last = (pet.x, pet.y);
        ys.push(pet.y);
        let [l, t, r, b] = pet.roam_area;
        assert!(pet.x >= l - 1.0 && pet.x <= r + 1.0 && pet.y >= t && pet.y <= b + 1.0, "inside the work area: ({:.0},{:.0}) {:?}", pet.x, pet.y, pet.mode);
    });
    let spread = ys.iter().cloned().fold(f32::MIN, f32::max) - ys.iter().cloned().fold(f32::MAX, f32::min);
    assert!(diagonal > 20, "moves on diagonals and curves: {diagonal}");
    assert!(spread > 100.0, "goes up and down the screen: {spread}");
    // Let go in mid-air: it stays there instead of falling.
    let (x, y) = (s.pet.x, (v.top + 200) as f32);
    s.pet.end_activity(&mut s.props, &mut s.mis);
    s.pet.press((x, s.pet.y - 20.0));
    s.pet.drag_move((x, y - 20.0), 1.0, windows_sys::Win32::Foundation::RECT { left: v.left, top: v.top, right: v.right, bottom: v.bottom });
    s.pet.drag_move((x, y - 20.0), 1.2, windows_sys::Win32::Foundation::RECT { left: v.left, top: v.top, right: v.right, bottom: v.bottom });
    let (w, r) = (&s.world as *const World, &mut s.rng as *mut Rng);
    // SAFETY: separate fields of `s`.
    unsafe { s.pet.release((x, y - 20.0), 2.0, &*w, &mut s.props, &mut s.mis, &mut *r) };
    let held = s.pet.y;
    s.pet.path = None;
    s.run(0.15, |_, _, _, _| {});
    assert!(s.pet.mode != Mode::Air && (s.pet.y - held).abs() < 2.0, "no gravity while roaming: {held} -> {} {:?}", s.pet.y, s.pet.mode);
}

#[test]
fn the_friend_joins_in_and_bats_the_toy() {
    let mut s = Sim::new(false);
    let floor = s.world.surfaces.iter().find(|f| f.hwnd == 0).copied().unwrap();
    let mut b = Pet::new(0.0, 0.0);
    b.companion = true;
    b.set_body(96.0, 68.0);
    b.put_on(floor, s.pet.x + 350.0);
    let mut bp = Props::new();
    bp.s = 5.0;
    s.start(Activity::Ball);
    b.start_social(Social::Play, &mut bp, &mut s.mis);
    let mut kicks = 0;
    let mut t = 0.0;
    while t < 30.0 {
        let toy = s.props.ball.as_ref().map(|t| (t.x, t.y, t.grounded() && !t.held));
        b.buddy = Some(Buddy { x: s.pet.x, y: s.pet.y, half_w: s.pet.half_w(), toy });
        s.pet.update(0.05, &s.inp, &s.world, &mut s.props, &mut s.mis, &mut s.rng);
        b.update(0.05, &s.inp, &s.world, &mut bp, &mut s.mis, &mut s.rng);
        s.props.update(0.05, &s.world, s.inp.cursor);
        if std::env::var_os("MPETS_TRACE").is_some() && (t * 20.0) as i32 % 20 == 0 {
            eprintln!("{t:.1} b {:?} {:?} x={:.0} y={:.0} | ball {:?}", b.mode, b.social(), b.x, b.y, toy);
        }
        if let (Some(d), Some(ball)) = (b.want_kick.take(), s.props.ball.as_mut()) {
            ball.vx = d * 300.0;
            ball.vy = -200.0;
            ball.ground = None;
            kicks += 1;
        }
        t += 0.05;
    }
    assert!(kicks >= 1, "the friend gets to the toy and bats it: {kicks}");
}

#[test]
fn a_roaming_pet_moved_by_the_user_carries_on_from_where_it_was_put() {
    let mut s = Sim::new(false);
    let v = s.world.virt;
    s.pet.roam = true;
    s.pet.roam_area = [v.left as f32, v.top as f32, v.right as f32, s.pet.y];
    s.pet.start_path(v.left as f32 + 200.0, v.top as f32 + 250.0);
    s.run(1.0, |_, _, _, _| {});
    assert!(s.pet.path.is_some());
    // Picked up and dropped far away from its route.
    let area = windows_sys::Win32::Foundation::RECT { left: v.left, top: v.top, right: v.right, bottom: v.bottom };
    let drop = (v.right as f32 - 300.0, v.top as f32 + 500.0);
    s.pet.press((s.pet.x, s.pet.y - 20.0));
    s.pet.drag_move((drop.0, drop.1 - 20.0), 1.0, area);
    s.pet.drag_move((drop.0, drop.1 - 20.0), 1.3, area);
    let (w, r) = (&s.world as *const World, &mut s.rng as *mut Rng);
    // SAFETY: separate fields of `s`.
    unsafe { s.pet.release((drop.0, drop.1 - 20.0), 2.0, &*w, &mut s.props, &mut s.mis, &mut *r) };
    let landed = (s.pet.x, s.pet.y);
    let mut biggest = 0.0f32;
    let mut last = landed;
    s.run(3.0, |pet, _, _, _| {
        biggest = biggest.max((pet.x - last.0).abs() + (pet.y - last.1).abs());
        last = (pet.x, pet.y);
    });
    assert!(biggest < 30.0, "no jump back onto the old route: {biggest}");
}

#[test]
fn turning_runs_at_full_frame_rate_and_rests_after() {
    let mut s = Sim::new(false);
    s.pet.set_mode(Mode::Sit, 30.0);
    s.pet.facing = -1.0;
    s.pet.yaw = 0.0;
    s.pet.update(0.05, &s.inp, &s.world, &mut s.props, &mut s.mis, &mut s.rng);
    assert!(s.pet.interval() <= 1.0 / 30.0 + 1e-6, "smooth while turning");
    for _ in 0..40 {
        s.pet.update(0.05, &s.inp, &s.world, &mut s.props, &mut s.mis, &mut s.rng);
    }
    if s.pet.mode == Mode::Sit {
        assert!(s.pet.interval() > 1.0 / 30.0, "back to the slow pace once turned");
    }
}

#[test]
fn the_cat_chases_the_laser_dot() {
    let mut s = Sim::new(false);
    let start = s.pet.x;
    let dot = (start + 400.0, s.pet.y);
    s.props.laser = Some(crate::props::Laser { pen: (dot.0, dot.1 - 200.0), vy: 0.0, resting: true, dot: Some(dot), holder: crate::props::Holder::User, tilt: Default::default() });
    s.pet.chase_laser(&mut s.props, &mut s.mis);
    let mut swats = 0;
    s.run(6.0, |pet, _, _, _| {
        if pet.mode == Mode::Swat {
            swats += 1;
        }
    });
    assert!((s.pet.x - dot.0).abs() < 120.0, "runs to the dot: {} -> {}", start, s.pet.x);
    assert!(swats > 0, "pounces on it");
    // The dot goes out: it gives up after a moment.
    s.props.laser = None;
    s.run(3.0, |_, _, _, _| {});
    assert_eq!(s.pet.activity, Activity::None);
}

#[test]
fn dropped_things_fall_to_the_floor() {
    let mut s = Sim::new(false);
    let floor_y = s.pet.y;
    let x = s.pet.x + 200.0;
    // Laser pen let go in mid-air.
    s.props.spawn_laser((x, floor_y - 300.0));
    // Yarn let go from the string.
    s.props.spawn_toy((x - 100.0, floor_y - 300.0));
    s.props.drop_toy();
    // Bowl carried up and let go.
    s.props.bowl = Some(crate::props::Bowl::new(x + 100.0, floor_y));
    if let Some(b) = &mut s.props.bowl {
        b.y = floor_y - 250.0;
    }
    s.props.settle_bowl(&s.world);
    for _ in 0..80 {
        s.props.update(0.05, &s.world, s.inp.cursor);
    }
    let pen = s.props.laser.as_ref().unwrap();
    assert!(pen.resting && (pen.pen.1 - floor_y).abs() < 2.0, "pen on the floor: {:?}", pen.pen);
    let ball = s.props.ball.as_ref().expect("the yarn became a ball");
    assert!(ball.kind == BallKind::Yarn && ball.grounded(), "yarn ball on the floor");
    let bowl = s.props.bowl.as_ref().unwrap();
    assert!((bowl.y - floor_y).abs() < 2.0, "bowl on the floor: {}", bowl.y);
}

#[test]
fn the_pen_stands_up_in_the_hand_and_lies_down_or_leans_when_dropped() {
    use crate::props::Holder;
    let mut s = Sim::new(false);
    let floor_y = s.pet.y;
    let x = s.pet.x + 300.0;
    let settle = |s: &mut Sim| {
        for _ in 0..60 {
            s.props.update(0.05, &s.world, s.inp.cursor);
        }
    };
    s.props.spawn_laser((x, floor_y - 300.0));
    settle(&mut s);
    let a = s.props.laser.as_ref().unwrap().tilt.angle;
    assert!((a.abs() - 90.0).abs() < 1.0, "lies flat on the open floor: {a}");
    // Picked up: upright.
    if let Some(l) = &mut s.props.laser {
        l.holder = Holder::User;
        l.resting = false;
    }
    settle(&mut s);
    let a = s.props.laser.as_ref().unwrap().tilt.angle;
    assert!(a.abs() < 1.0, "upright in the hand: {a}");
    // Dropped right next to the bowl: leans on it.
    s.props.bowl = Some(crate::props::Bowl::new(x + 15.0, floor_y));
    if let Some(b) = &mut s.props.bowl {
        b.y = floor_y;
    }
    if let Some(l) = &mut s.props.laser {
        l.holder = Holder::Nobody;
        l.pen.1 = floor_y - 100.0;
    }
    settle(&mut s);
    let a = s.props.laser.as_ref().unwrap().tilt.angle;
    assert!((a - 45.0).abs() < 1.0, "leans toward the bowl: {a}");
}

#[test]
fn toys_stay_out_and_pets_never_get_them_out_themselves() {
    let mut s = Sim::new(false);
    // Left alone for a long while with nothing out: no toy ever appears.
    let mut appeared = false;
    s.run(240.0, |_, props, _, _| appeared |= props.ball.is_some() || props.toy.is_some());
    assert!(!appeared, "a toy appeared by itself");
    // The user takes the ball out: after playing it is still there.
    s.pet.end_activity(&mut s.props, &mut s.mis);
    s.start(Activity::Ball);
    s.watch = None;
    s.run(60.0, |_, _, _, _| {});
    assert!(s.props.ball.is_some(), "the ball is left lying about, not taken away");
}

#[test]
fn digging_leaves_a_hole_and_fading_paw_prints_the_broom_sweeps() {
    let mut s = Sim::new(false);
    // Only this one hole: no more mischief during the test.
    s.pet.mischief_cd = 1e6;
    s.pet.play(DIG, false, 0.0);
    s.pet.after_act = AfterAct::Hole;
    let mut trail: Vec<(f32, f32)> = Vec::new();
    let mut muddied = false;
    s.run(14.0, |p, props, _, _| {
        muddied |= p.muddy > 0;
        if muddied && p.muddy == 0 && trail.is_empty() {
            trail = props.marks.iter().filter(|m| matches!(m.kind, MarkKind::Print(_))).map(|m| (m.x, m.y)).collect();
        }
    });
    let first_trail = trail.len();
    let holes = s.props.marks.iter().filter(|m| m.kind == MarkKind::Hole).count();
    assert_eq!(holes, 1, "one hole");
    assert!((15..=20).contains(&first_trail), "a trail of 15-20 paw prints: {first_trail}");
    // The broom waits in the corner while there is dirt.
    assert!(s.props.broom.as_ref().is_some_and(|b| b.auto), "the broom comes out");
    // Prints fade away about 30 s after they were made; the hole is still there.
    s.run(PRINT_LIFE + 6.0, |_, _, _, _| {});
    assert!(s.props.marks.iter().all(|m| !trail.contains(&(m.x, m.y))), "the first trail is gone");
    // The broom sweeps the hole away.
    let h = s.props.marks[0].x;
    let y = s.props.marks[0].y;
    s.props.marks.retain(|m| m.kind == MarkKind::Hole);
    assert_eq!(s.props.sweep(h, y, 40.0), 1);
    assert!(s.props.marks.is_empty());
    s.run(0.5, |_, _, _, _| {});
    assert!(s.props.broom.is_none(), "the broom goes away once clean");
}
