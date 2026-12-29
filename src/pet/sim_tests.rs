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
            self.mis.update(dt, &self.world, &[]);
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

/// Chases a cursor that sits on the second screen, from the main one; true once over there.
fn chase_across(roam: bool) -> (f32, f32) {
    let mut s = Sim::new(false);
    s.world = crate::world::tests::two_screens();
    let floor = s.world.floor_at(100.0).unwrap();
    s.pet.put_on(floor, 1600.0);
    s.pet.roam = roam;
    s.pet.mischief_cd = 1e6;
    s.pet.set_mode(Mode::Chase, 30.0);
    let mut t = 0.0;
    while t < 9.0 && s.pet.x < 2300.0 {
        let a = s.world.roam_area(s.pet.x as i32, s.pet.y as i32);
        s.pet.roam_area = [a.left as f32, a.top as f32, a.right as f32, a.bottom as f32];
        s.inp.cursor = (2600.0, 1060.0);
        s.pet.update(0.05, &s.inp, &s.world, &mut s.props, &mut s.mis, &mut s.rng);
        if std::env::var_os("MPETS_TRACE").is_some() && (t * 20.0) as i32 % 10 == 0 {
            eprintln!("{t:.1} x={:.0} y={:.0} mode={:?} act={:?}", s.pet.x, s.pet.y, s.pet.mode, s.pet.activity);
        }
        t += 0.05;
    }
    (s.pet.x, s.pet.y)
}

/// A cat tree on the main screen of `two_screens`, its ledges as world surfaces.
fn with_tower(s: &mut Sim) -> Vec<(f32, f32)> {
    s.world = crate::world::tests::two_screens();
    let ledges = vec![
        Surface { hwnd: 777, left: 1000, right: 1051, y: 1040 - 60 },
        Surface { hwnd: 777, left: 1057, right: 1108, y: 1040 - 108 },
        Surface { hwnd: 777, left: 1021, right: 1087, y: 1040 - 162 },
    ];
    s.world.set_extra(ledges.clone());
    // The tower's window, which the pet rides on like any other.
    let r = |left, top, right, bottom| crate::win::RECT { left, top, right, bottom };
    crate::world::fake::set(crate::world::fake::Desk { screen: r(0, 0, 3840, 1080), work: r(0, 0, 3840, 1040), wins: vec![(777, r(1000, 870, 1110, 1040))] });
    ledges.iter().map(|l| ((l.left + l.right) as f32 / 2.0, l.y as f32)).collect()
}

#[test]
fn a_cat_climbs_its_tower_to_the_top_and_comes_down() {
    for roam in [false, true] {
        let mut s = Sim::new(false);
        let spots = with_tower(&mut s);
        let floor = s.world.floor_at(100.0).unwrap();
        s.pet.put_on(floor, 1500.0);
        s.pet.roam = roam;
        s.pet.gym = spots.clone();
        s.pet.start_play(PlayKind::Gym, &mut s.props, &mut s.mis);
        let top = spots.last().unwrap().1;
        let (mut highest, mut t) = (f32::MAX, 0.0);
        while t < 80.0 && s.pet.activity == Activity::Play {
            let a = s.world.roam_area(s.pet.x as i32, s.pet.y as i32);
            s.pet.roam_area = [a.left as f32, a.top as f32, a.right as f32, a.bottom as f32];
            s.pet.update(0.05, &s.inp, &s.world, &mut s.props, &mut s.mis, &mut s.rng);
            if std::env::var_os("MPETS_TRACE").is_some() && (t * 20.0) as i32 % 5 == 0 {
                eprintln!("{t:.2} x={:.0} y={:.0} mode={:?} act={:?} ground={:?}", s.pet.x, s.pet.y, s.pet.mode, s.pet.activity, s.pet.ground().map(|g| (g.y, g.hwnd)));
            }
            if s.pet.ground().is_some() {
                highest = highest.min(s.pet.y);
            }
            t += 0.05;
        }
        assert!((highest - top).abs() < 4.0, "roam={roam}: got up to {highest}, top is {top}");
        assert_ne!(s.pet.activity, Activity::Play, "roam={roam}: done in {t}s");
    }
}

#[test]
fn an_animal_sleeps_in_its_own_home() {
    let mut s = Sim::new(false);
    s.world = crate::world::tests::two_screens();
    let floor = s.world.floor_at(100.0).unwrap();
    s.pet.put_on(floor, 1500.0);
    s.pet.home = Some((600.0, floor.y as f32));
    s.start(Activity::Sleep);
    let mut slept_at = None;
    s.run(60.0, |pet, _, _, _| {
        if pet.mode == Mode::Sleep && slept_at.is_none() {
            slept_at = Some(pet.x);
        }
    });
    let x = slept_at.expect("fell asleep");
    assert!((x - 600.0).abs() < 6.0, "slept at {x}");
    assert!(s.props.scene.is_none(), "no basket of its own put down");
}

#[test]
fn a_chase_carries_on_onto_the_next_screen() {
    let (x, _) = chase_across(true);
    assert!(x > 1960.0, "free roam: stuck at {x}");
    let (x, y) = chase_across(false);
    assert!(x > 1960.0 && y == 1080.0, "along the edges: stuck at {x}, {y}");
}

#[test]
fn cursor_games_stop_after_ten_seconds() {
    let mut s = Sim::new(false);
    s.pet.set_mode(Mode::Chase, 60.0);
    let mut chased = 0.0;
    // The pet may be in the air (pouncing, jumping), so the cursor runs along the floor itself.
    let floor = s.world.surfaces.iter().find(|f| f.hwnd == 0).map(|f| f.y as f32).unwrap();
    s.run(30.0, |pet, _, inp, t| {
        // A cursor that keeps running away along the floor.
        inp.cursor = (pet.x + 300.0 * (t * 0.5).sin().signum(), floor - 10.0);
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
    s.run(0.1, |pet, _, _, _| said.extend(std::mem::take(&mut pet.says)));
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
fn touched_at_night_it_gets_up_drowsy_and_goes_back_to_bed() {
    for human in [true, false] {
        let mut s = Sim::new(human);
        s.pet.needs.hunger = 0.0;
        s.inp.bedtime = true;
        s.run(60.0, |_, _, _, _| {});
        assert!(s.pet.can_rouse(), "asleep: {:?}", s.states);
        s.pet.scene_click(&mut s.props, &mut s.rng);
        s.states.clear();
        let mut up = false;
        s.run(15.0, |pet, _, _, _| up |= pet.groggy > 0.0 && pet.activity == Activity::None);
        assert!(up, "got up half asleep: {:?}", s.states);
        s.run(75.0, |_, _, _, _| {});
        assert!(s.pet.can_rouse(), "back in bed: {:?}", s.states);
        // Lifted out of bed and put down again.
        let (x, y) = (s.pet.x, s.pet.y - 20.0);
        s.pet.press((x, y));
        let area = s.world.virt;
        s.pet.drag_move((x + 60.0, y - 60.0), 0.0, area);
        assert!(s.pet.groggy > 0.0);
        s.pet.release((x + 60.0, y - 60.0), 1.0, &s.world, &mut s.props, &mut s.mis, &mut s.rng);
        s.run(100.0, |_, _, _, _| {});
        assert!(s.pet.can_rouse() || s.pet.mode == Mode::Sleep, "asleep again, in bed or where it was put: {:?}", s.states);
        // The light on: up for good.
        s.pet.light_on(&mut s.props, &mut s.mis);
        s.inp.bedtime = false;
        s.states.clear();
        s.run(12.0, |_, _, _, _| {});
        assert_eq!(s.pet.activity, Activity::None, "{:?}", s.states);
    }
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
        s.pet.buddy = Some(Buddy::of(&b, None));
        b.buddy = Some(Buddy::of(&s.pet, None));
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
fn a_person_stands_and_only_sits_once_tired() {
    let mut s = Sim::new(true);
    s.pet.set_mode(Mode::Idle, 0.5);
    let (mut sat, mut busy) = (false, false);
    s.run(40.0, |pet, _, inp, _| {
        inp.back = true;
        // Sitting to rest after an activity (exercise, work) is fine, only idle sits count.
        busy |= pet.activity != Activity::None;
        sat |= !busy && pet.mode == Mode::Sit;
    });
    assert!(!sat, "does not sit while fresh");
    if s.pet.activity != Activity::None {
        s.pet.end_activity(&mut s.props, &mut s.mis);
    }
    s.pet.set_mode(Mode::Idle, 0.5);
    // Kept tired throughout: lying down or sleeping would otherwise rest its legs as well.
    s.run(240.0, |pet, _, inp, _| {
        inp.back = true;
        pet.stand_t = pet.stand_t.max(pet.stand_need);
        sat |= pet.mode == Mode::Sit;
    });
    assert!(sat, "sits down after standing a long time");
}

#[test]
fn the_cat_sits_and_bats_the_yarn() {
    let mut s = Sim::new(false);
    s.start(Activity::Ball);
    s.pet.ball_kind = BallKind::Yarn;
    let mut batted = false;
    s.run(25.0, |pet, _, _, _| {
        batted |= pet.mode == Mode::Act && pet.seq == BAT;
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
    s.pet.drag_move((x, y - 20.0), 1.0, crate::win::RECT { left: v.left, top: v.top, right: v.right, bottom: v.bottom });
    s.pet.drag_move((x, y - 20.0), 1.2, crate::win::RECT { left: v.left, top: v.top, right: v.right, bottom: v.bottom });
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
        b.buddy = Some(Buddy::of(&s.pet, toy));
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
    let area = crate::win::RECT { left: v.left, top: v.top, right: v.right, bottom: v.bottom };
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
fn things_stay_where_the_user_puts_them() {
    let mut s = Sim::new(false);
    let floor_y = s.pet.y;
    let x = s.pet.x + 200.0;
    s.props.spawn_laser((x, floor_y - 300.0), &s.world);
    s.props.spawn_toy((x - 100.0, floor_y - 300.0));
    let toy_y = s.props.toy.as_ref().unwrap().y;
    s.props.drop_toy();
    s.props.bowl = Some(crate::props::Bowl::new(x + 100.0, floor_y));
    s.props.bowl.as_mut().unwrap().y = floor_y - 250.0;
    s.props.settle_bowl(&s.world);
    s.props.poops.push(crate::props::Poop::new(x, floor_y));
    s.props.hold_poop(0, true);
    s.props.poops[0].y = floor_y - 200.0;
    s.props.hold_poop(0, false);
    for i in 0..80 {
        // A roaming pet carries its floor line about: nothing may fall along with it.
        s.props.floor = (i > 40).then_some((floor_y - i as f32, 0.0, 5000.0));
        s.props.update(0.05, &s.world, s.inp.cursor);
        s.props.revalidate(&s.world);
    }
    assert!((s.props.laser.as_ref().unwrap().pen.1 - (floor_y - 300.0)).abs() < 1.0, "pen");
    assert!((s.props.ball.as_ref().unwrap().y - toy_y).abs() < 1.0, "yarn");
    assert!((s.props.bowl.as_ref().unwrap().y - (floor_y - 250.0)).abs() < 1.0, "bowl");
    assert!((s.props.poops[0].y - (floor_y - 200.0)).abs() < 1.0, "poop");
}

#[test]
fn a_pet_eats_from_a_bowl_left_high_up_in_the_air() {
    let mut s = Sim::new(false);
    s.pet.needs.hunger = 60.0;
    let (x, y) = (s.pet.x + 250.0, s.pet.y - 500.0);
    s.start(Activity::Feed);
    s.props.bowl = Some(crate::props::Bowl::new(x, y));
    s.props.bowl.as_mut().unwrap().y = y;
    s.props.settle_bowl(&s.world);
    let mut ate = false;
    for _ in 0..50 {
        let pins = s.props.pins(&s.world, s.pet.half_w);
        s.world.set_pins(pins);
        s.run(0.5, |p, _, _, _| ate |= p.mode == Mode::Eat && (p.y - y).abs() < 3.0);
    }
    assert!(ate, "jumps up to it and eats");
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
    s.props.spawn_laser((x, floor_y - 300.0), &s.world);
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
fn the_pet_carries_the_pointer_off_and_chases_it_when_taken_back() {
    use crate::props::CursorState;
    let mut s = Sim::new(false);
    s.pet.steal_enabled = true;
    s.pet.mischief_cd = 1e6;
    let floor_y = s.pet.y;
    s.inp.cursor = (s.pet.x + 120.0, floor_y - 20.0);
    s.pet.cursor_cd = 0.0;
    s.pet.start_play(PlayKind::CarryCursor, &mut s.props, &mut s.mis);
    let held = |p: &Props| p.cursor.as_ref().is_some_and(|c| c.state == CursorState::Held);
    let mut got = false;
    s.run(6.0, |_, props, _, _| got |= held(props));
    assert!(got, "picks the pointer up");
    // Still carrying it well after the old 3 s.
    let (mut lo, mut hi) = (f32::MAX, f32::MIN);
    s.run(15.0, |p, _, _, _| {
        lo = lo.min(p.x);
        hi = hi.max(p.x);
    });
    assert!(held(&s.props), "carries it for longer");
    assert!(hi - lo > 300.0, "walks about with it: {lo}..{hi}");
    // The user takes it back to a spot on the floor: the pet runs over and grabs it again.
    s.pet.cursor_snatched(&mut s.props);
    assert!(s.props.cursor.is_none(), "lets go");
    // Toward the side with room: on a small screen the pet may stand near an edge.
    let floor = s.world.surfaces.iter().find(|f| f.hwnd == 0).copied().expect("a monitor");
    let dx = if s.pet.x - floor.left as f32 > floor.right as f32 - s.pet.x { -260.0 } else { 260.0 };
    s.inp.cursor = (s.pet.x + dx, floor_y - 20.0);
    let mut regrab = false;
    s.run(CHASE_BACK, |_, props, _, _| regrab |= held(props));
    assert!(regrab, "catches the pointer again");
    // Taken back out of reach: gives up after the chase time.
    s.pet.cursor_snatched(&mut s.props);
    s.inp.cursor = (s.pet.x, floor_y - 700.0);
    s.run(CHASE_BACK + 1.0, |_, _, _, _| {});
    assert_eq!(s.pet.activity, Activity::None, "gives up");
    assert!(s.props.cursor.is_none());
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
    // Paws muddied again by walking through the hole before it was swept would print new marks.
    s.pet.muddy = 0;
    s.run(0.5, |_, _, _, _| {});
    assert!(s.props.broom.is_none(), "the broom goes away once clean");
}

/// Two pets on the floor side by side, updated together with each other as buddies.
struct Duo {
    s: Sim,
    b: Pet,
    bp: Props,
    /// What the first pet said, in order.
    said: Vec<Topic>,
}

impl Duo {
    fn new(a_human: bool, a_female: bool, b_human: bool, b_female: bool, roam: bool) -> Self {
        let mut s = Sim::new(a_human);
        s.pet.female = a_female;
        s.pet.mischief_cd = 1e6;
        let floor = s.world.surfaces.iter().find(|f| f.hwnd == 0).copied().unwrap();
        let mut b = Pet::new(0.0, 0.0);
        b.companion = true;
        b.human = b_human;
        b.female = b_female;
        b.species = Species::Dog;
        if b_human {
            b.set_body(56.0, 112.0);
        } else {
            b.set_body(96.0, 68.0);
        }
        b.put_on(floor, s.pet.x + 220.0);
        if roam {
            let v = s.world.virt;
            for p in [&mut s.pet, &mut b] {
                p.roam = true;
                p.roam_area = [v.left as f32, v.top as f32, v.right as f32, floor.y as f32];
            }
        }
        let mut bp = Props::new();
        bp.s = 5.0;
        Duo { s, b, bp, said: Vec::new() }
    }

    fn start(&mut self, a: Social, b: Social) {
        self.s.pet.start_social(a, &mut self.s.props, &mut self.s.mis);
        self.b.start_social(b, &mut self.bp, &mut self.s.mis);
    }

    /// Runs until both are done (or `secs`), calling `each` every step.
    fn run(&mut self, secs: f32, mut each: impl FnMut(&Pet, &Pet)) {
        let mut t = 0.0;
        while t < secs && (self.s.pet.social().is_some() || self.b.social().is_some()) {
            self.s.pet.buddy = Some(Buddy::of(&self.b, None));
            self.b.buddy = Some(Buddy::of(&self.s.pet, None));
            self.s.pet.update(0.05, &self.s.inp, &self.s.world, &mut self.s.props, &mut self.s.mis, &mut self.s.rng);
            self.b.update(0.05, &self.s.inp, &self.s.world, &mut self.bp, &mut self.s.mis, &mut self.s.rng);
            each(&self.s.pet, &self.b);
            self.said.append(&mut self.s.pet.says);
            self.b.says.clear();
            if std::env::var_os("MPETS_TRACE").is_some() && (t * 20.0) as i32 % 10 == 0 {
                let (a, b) = (&self.s.pet, &self.b);
                eprintln!("{t:.1} a {:?} {:?} ph={} x={:.0} y={:.0} | b {:?} {:?} ph={} x={:.0} y={:.0}", a.social(), a.mode, a.phase, a.x, a.y, b.social(), b.mode, b.phase, b.x, b.y);
            }
            t += 0.05;
        }
    }
}

#[test]
fn two_friends_go_shopping_together_and_come_back_with_bags() {
    for roam in [false, true] {
        let mut d = Duo::new(true, true, true, true, roam);
        let x0 = d.s.pet.x;
        d.start(Social::Lead(Outing::Shopping), Social::Tag(Outing::Shopping));
        let mut apart: f32 = 0.0;
        d.run(45.0, |a, b| {
            if a.social().is_some() && b.social().is_some() && a.act_t > 4.0 {
                apart = apart.max(((a.x - b.x).powi(2) + (a.y - b.y).powi(2)).sqrt());
            }
        });
        assert!(d.s.pet.social().is_none() && d.b.social().is_none(), "the outing ends (roam {roam})");
        assert!((d.s.pet.x - x0).abs() > 200.0, "they went somewhere (roam {roam})");
        assert!((d.s.pet.x - d.b.x).abs() < 200.0, "and arrived together (roam {roam})");
        assert!(apart < 200.0, "they stay together: {apart} (roam {roam})");
        assert!(d.s.pet.bags_t > 0.0 && d.b.bags_t > 0.0, "both come back with bags (roam {roam})");
        assert!(d.s.pet.gear(5.0).is_some(), "the bags are drawn");
    }
}

#[test]
fn a_person_walks_the_dog_on_its_lead() {
    let mut d = Duo::new(true, false, false, false, false);
    let ax0 = d.s.pet.x;
    d.start(Social::Lead(Outing::Dog), Social::Tag(Outing::Dog));
    let (mut walks, mut apart, mut went) = (0, 0.0f32, 0.0f32);
    d.run(45.0, |a, b| {
        went = went.max((a.x - ax0).abs());
        if a.dog_walk() && b.dog_walk() {
            walks += 1;
            if a.act_t > 4.0 {
                apart = apart.max((a.x - b.x).abs());
            }
        }
    });
    assert!(walks > 40, "both are on the walk with the lead between them");
    // The dog may start well ahead, so it is checked to end up by the person after a long walk.
    assert!(went > 250.0, "the person walks the dog a good way: {went}");
    assert!((d.b.x - d.s.pet.x).abs() < 260.0, "the dog went along");
    assert!(apart < 260.0, "the dog stays on its lead: {apart}");
}

#[test]
fn a_couple_quarrels_and_makes_up_but_friends_storm_off() {
    let mut d = Duo::new(true, true, true, false, false);
    d.start(Social::Argue, Social::Argue);
    let mut angry = 0;
    d.run(25.0, |a, _| angry += a.particles.iter().filter(|p| p.glyph == Glyph::Anger).count());
    assert!(angry > 0, "they quarrel");
    assert!(d.said.contains(&Topic::MakeUp), "the couple make up: {:?}", d.said);

    let mut d = Duo::new(true, true, true, true, false);
    d.start(Social::Argue, Social::Argue);
    d.run(25.0, |_, _| {});
    assert!(!d.said.contains(&Topic::MakeUp), "friends just storm off");
    assert!(d.said.contains(&Topic::Argue));
}

#[test]
fn a_couple_hugs_with_hearts() {
    let mut d = Duo::new(true, false, true, true, false);
    d.start(Social::Hug, Social::Hug);
    let (mut hearts, mut closest) = (0, f32::MAX);
    d.run(20.0, |a, b| {
        hearts += a.particles.iter().filter(|p| p.glyph == Glyph::Heart).count();
        closest = closest.min((a.x - b.x).abs());
    });
    assert!(hearts > 0 && closest < 80.0, "close together with hearts: {closest}");
}

#[test]
fn people_dream_of_their_own_life() {
    let mut s = Sim::new(true);
    s.pet.mischief_cd = 1e6;
    s.pet.set_mode(Mode::Sleep, 120.0);
    let mut kinds = Vec::new();
    s.run(90.0, |p, _, _, _| {
        if p.dream_t > 0.0 && !kinds.contains(&p.dream_kind) {
            kinds.push(p.dream_kind);
        }
    });
    assert!(!kinds.is_empty() && kinds.iter().all(|k| (4..8).contains(k)), "people's dreams: {kinds:?}");
}

#[test]
fn the_friend_setting_round_trips() {
    use crate::config::Companion;
    for c in [
        Companion::Animal(Species::Rabbit),
        Companion::Person { female: false, photo: None, three_d: false },
        Companion::Person { female: true, photo: None, three_d: false },
        Companion::Person { female: true, photo: Some(r"C:\Users\a b\x.png".into()), three_d: true },
    ] {
        assert_eq!(Companion::parse(&c.to_text()), Some(c.clone()));
    }
    assert_eq!(Companion::parse(""), None);
}

#[test]
fn a_grubby_person_bathes_alone_and_never_looks_ragged() {
    let mut s = Sim::new(true);
    s.pet.needs.dirt = 80.0;
    assert_eq!(s.pet.needs.look_dirt(), 0);
    s.run(60.0, |_, _, _, _| {});
    assert!(s.states.contains(&State::Bathing), "{:?}", s.states);
    assert!(s.pet.needs.dirt < 1.0, "{:?}", s.states);
    s.pet.needs.hunger = 95.0;
    assert_eq!(s.pet.needs.look_dirt(), 0, "hunger does not make it dirty");
}

#[test]
fn shaken_hard_it_gets_dizzy_and_shaken_long_it_is_sick() {
    for (swings, dizzy, sick) in [(2, false, false), (12, true, false), (40, true, true)] {
        let mut s = Sim::new(true);
        let v = s.world.virt;
        let area = crate::win::RECT { left: v.left, top: v.top, right: v.right, bottom: v.bottom };
        let (x, y) = (s.pet.x, s.pet.y - 20.0);
        let hunger = s.pet.needs.hunger;
        s.pet.press((x, y));
        let mut now = 1.0;
        for i in 0..swings {
            let side = if i % 2 == 0 { 120.0 } else { -120.0 };
            s.pet.drag_move((x + side, y - 100.0), now, area);
            now += 0.12;
        }
        s.pet.drag_move((x, y - 100.0), now, area);
        s.pet.drag_move((x, y - 100.0), now + 0.3, area);
        let (w, r) = (&s.world as *const World, &mut s.rng as *mut Rng);
        // SAFETY: separate fields of `s`.
        unsafe { s.pet.release((x, y - 100.0), now + 0.3, &*w, &mut s.props, &mut s.mis, &mut *r) };
        let (mut stars, mut puke) = (false, false);
        s.run(4.0, |pet, _, _, _| {
            stars |= pet.particles.iter().any(|p| p.glyph == Glyph::Star);
            puke |= pet.particles.iter().any(|p| p.glyph == Glyph::Puke);
        });
        assert_eq!(stars, dizzy, "{swings} swings: dizzy");
        assert_eq!(puke, sick, "{swings} swings: sick");
        assert_eq!(s.pet.needs.hunger > hunger + 20.0, sick, "{swings} swings: stomach emptied");
    }
}

#[test]
fn a_loved_pet_cheers_up_by_the_cursor_and_a_disliked_one_keeps_away() {
    for (affection, loved) in [(95.0, true), (5.0, false)] {
        let mut s = Sim::new(false);
        s.pet.brain.affection = affection;
        s.pet.needs.mood = 50.0;
        let (mut hearts, mut away, mut near_t) = (0, 0.0f32, 0.0f32);
        s.run(120.0, |pet, _, inp, _| {
            // The pointer keeps hovering just beside the pet.
            inp.cursor = (pet.x + 30.0, pet.y - 30.0);
            hearts += pet.particles.iter().filter(|p| p.glyph == Glyph::Heart).count();
            if pet.mode == Mode::Walk {
                away += 1.0;
            }
            near_t += 0.05;
        });
        let _ = near_t;
        if loved {
            assert!(hearts > 0, "a loved pet shows hearts by the cursor");
            assert!(s.pet.needs.mood > 50.0, "and cheers up: {}", s.pet.needs.mood);
        } else {
            assert!(s.pet.needs.mood < 50.0, "a disliked pet gets gloomy: {}", s.pet.needs.mood);
            assert!(away > 0.0, "and walks away from the cursor");
        }
    }
}

#[test]
fn a_steered_pet_stays_put_until_told() {
    for human in [false, true] {
        let mut s = Sim::new(human);
        s.pet.manual = true;
        s.run(3.0, |_, _, _, _| {});
        let x0 = s.pet.x;
        let mut moved = 0.0f32;
        s.run(90.0, |pet, _, _, _| moved = moved.max((pet.x - x0).abs()));
        assert!(moved < 40.0, "human {human}: wandered {moved} px");
    }
}

#[test]
fn a_steered_pet_walks_jumps_and_sits_on_command() {
    let mut s = Sim::new(false);
    s.pet.manual = true;
    s.run(3.0, |_, _, _, _| {});
    let x0 = s.pet.x;
    s.run(2.0, |pet, _, _, _| pet.steer_walk(1.0));
    assert!(s.pet.x > x0 + 20.0, "walked right: {} -> {}", x0, s.pet.x);
    s.run(1.0, |_, _, _, _| {});
    let x1 = s.pet.x;
    s.run(2.0, |pet, _, _, _| pet.steer_walk(-1.0));
    assert!(s.pet.x < x1 - 20.0, "walked left");
    s.run(1.0, |_, _, _, _| {});
    s.pet.steer_jump();
    assert_eq!(s.pet.mode, Mode::Air, "jumped");
    s.run(3.0, |_, _, _, _| {});
    // It may already sit after landing: each press flips between sitting and lying.
    s.pet.steer_down();
    let m = s.pet.mode;
    assert!(matches!(m, Mode::Sit | Mode::Lie), "{m:?}");
    s.pet.steer_down();
    assert_eq!(s.pet.mode, if m == Mode::Sit { Mode::Lie } else { Mode::Sit });
}

#[test]
fn a_steered_pet_moves_up_and_down_the_screen() {
    let mut s = Sim::new(false);
    s.pet.manual = true;
    s.pet.roam = true;
    let v = s.world.virt;
    s.pet.roam_area = [v.left as f32, v.top as f32, v.right as f32, s.pet.y];
    s.run(2.0, |_, _, _, _| {});
    let y0 = s.pet.y;
    s.run(2.0, |pet, _, _, _| pet.steer_step(0.0, -1.0, 24.0));
    assert!(s.pet.y < y0 - 40.0, "walked up: {} -> {}", y0, s.pet.y);
    let y1 = s.pet.y;
    s.run(1.0, |pet, _, _, _| pet.steer_step(0.0, 1.0, 24.0));
    assert!(s.pet.y > y1 + 15.0, "walked down: {} -> {}", y1, s.pet.y);
    let x1 = s.pet.x;
    s.run(1.0, |pet, _, _, _| pet.steer_step(-1.0, 0.0, 24.0));
    assert!(s.pet.x < x1 - 15.0, "walked left");
    let y2 = s.pet.y;
    s.run(2.0, |_, _, _, _| {});
    assert!((s.pet.y - y2).abs() < 30.0, "stays up there without gravity");
}

#[test]
fn a_hungry_pet_begs_from_a_corner_with_its_bowl() {
    let mut s = Sim::new(false);
    s.run(2.0, |_, _, _, _| {});
    let g = s.pet.ground.expect("on the floor");
    s.pet.x = (g.left + g.right) as f32 / 2.0 - 40.0;
    s.pet.needs.hunger = 95.0;
    s.pet.beg_cd = 0.0;
    s.run(90.0, |pet, _, _, _| pet.needs.hunger = 95.0);
    assert_eq!(s.pet.mode, Mode::Beg, "{:?}", s.pet.mode);
    let near_left = (s.pet.x - g.left as f32).abs() < s.pet.half_w + 4.0;
    let near_right = (g.right as f32 - s.pet.x).abs() < s.pet.half_w + 4.0;
    assert!(near_left || near_right, "in a corner: {} in {}..{}", s.pet.x, g.left, g.right);
    let b = s.props.bowl.as_ref().expect("bowl");
    assert!(!b.held, "bowl put down");
    assert!((b.x - s.pet.x) * s.pet.facing > 0.0, "bowl in front of it");
    assert_eq!(s.pet.needs.look_dirt(), 0);
}

#[test]
fn a_begging_pet_fetches_its_bowl_and_sits_back_in_its_corner() {
    let mut s = Sim::new(false);
    s.run(2.0, |_, _, _, _| {});
    let g = s.pet.ground.expect("on the floor");
    s.pet.needs.hunger = 95.0;
    s.pet.beg_cd = 0.0;
    s.run(90.0, |pet, _, _, _| pet.needs.hunger = 95.0);
    let corner = s.pet.x;
    // The user drags the bowl to the middle of the floor.
    let mid = (g.left + g.right) as f32 / 2.0;
    let b = s.props.bowl.as_mut().expect("bowl");
    (b.held, b.dragged, b.x, b.y, b.ground_y) = (false, true, mid, g.y as f32 - 200.0, g.y as f32 - 200.0);
    s.run(1.0, |pet, _, _, _| pet.needs.hunger = 95.0);
    assert!((s.pet.x - corner).abs() < 2.0, "waits while the bowl is held");
    let b = s.props.bowl.as_mut().unwrap();
    (b.dragged, b.ground_y) = (false, g.y as f32);
    let mut reached = false;
    s.run(150.0, |pet, props, _, _| {
        pet.needs.hunger = 95.0;
        reached |= props.bowl.as_ref().is_some_and(|b| b.held) && (pet.x - mid).abs() < pet.half_w * 1.6;
    });
    assert!(reached, "walked over and picked the bowl up");
    assert_eq!(s.pet.mode, Mode::Beg);
    assert!((s.pet.x - corner).abs() < 4.0, "back in its corner: {} vs {corner}", s.pet.x);
    let b = s.props.bowl.as_ref().unwrap();
    assert!(!b.held && (b.x - s.pet.x) * s.pet.facing > 0.0, "bowl put down in front");
    assert!(matches!(s.pet.key(), Key::Sit | Key::SitBlink | Key::SitSway0 | Key::SitSway1 | Key::Beg), "{:?}", s.pet.key());
}

#[test]
fn a_steered_pet_crawls_rolls_and_somersaults() {
    let mut s = Sim::new(false);
    s.pet.manual = true;
    s.run(3.0, |_, _, _, _| {});
    s.pet.steer_step(0.0, 1.0, 24.0);
    assert!(matches!(s.pet.key(), Key::Crawl0 | Key::Crawl1), "gets low: {:?}", s.pet.key());
    let x0 = s.pet.x;
    let mut crawled = true;
    s.run(1.5, |pet, _, _, _| {
        pet.steer_walk(1.0);
        crawled &= matches!(pet.key(), Key::Crawl0 | Key::Crawl1);
    });
    assert!(crawled && s.pet.x > x0 + 10.0, "crawled right: {x0} -> {}", s.pet.x);
    s.pet.steer_step(0.0, -1.0, 24.0);
    s.run(1.0, |_, _, _, _| {});
    assert!(!matches!(s.pet.key(), Key::Crawl0 | Key::Crawl1), "stood up");
    let x1 = s.pet.x;
    s.pet.steer_roll();
    let mut rolls = std::collections::HashSet::new();
    s.run(1.0, |pet, _, _, _| {
        if let Some(q) = pet.key().roll() {
            rolls.insert(q);
        }
    });
    assert_eq!(rolls.len(), 4, "rolled right over");
    assert!((s.pet.x - x1).abs() > 20.0, "rolled along");
    s.run(2.0, |_, _, _, _| {});
    s.pet.steer_jump();
    s.run(0.1, |_, _, _, _| {});
    s.pet.steer_jump();
    let mut flipped = false;
    s.run(0.3, |pet, _, _, _| flipped |= pet.key().roll().is_some());
    assert!(flipped, "a somersault in the air");
    s.run(3.0, |_, _, _, _| {});
    assert!(s.pet.ground.is_some(), "landed");
}

#[test]
fn an_animal_pees_a_puddle_and_walks_off() {
    let mut s = Sim::new(false);
    s.run(2.0, |_, _, _, _| {});
    s.pet.pee_t = 0.0;
    s.pet.stunt_cd = 1e9;
    let mut peed = false;
    s.run(60.0, |pet, _, _, _| peed |= pet.mode == Mode::Pee);
    assert!(peed, "states: {:?}", s.states);
    assert!(s.props.marks.iter().any(|m| m.kind == MarkKind::Puddle), "left a puddle");
}

#[test]
fn big_tricks_are_asked_of_the_app() {
    let mut s = Sim::new(false);
    s.run(2.0, |_, _, _, _| {});
    let (props, mis) = (&mut s.props, &mut s.mis);
    s.pet.want_stunt(Stunt::Flowers, props, mis);
    assert_eq!(s.pet.stunt.take(), Some(Stunt::Flowers));
    s.pet.prank(4, &mut s.props, &mut s.mis);
    assert_eq!(s.pet.stunt.take(), Some(Stunt::Throw));
    s.pet.act_stunt(Stunt::Cover, -1.0, STUNT_HOLD);
    assert_eq!((s.pet.key(), s.pet.facing), (Key::Reach, -1.0));
}

#[test]
fn shortcut_keys_crawl_and_flip() {
    let mut s = Sim::new(false);
    s.pet.manual = true;
    s.run(3.0, |_, _, _, _| {});
    s.pet.steer_crawl();
    assert!(matches!(s.pet.key(), Key::Crawl0 | Key::Crawl1));
    s.pet.steer_crawl();
    assert!(!matches!(s.pet.key(), Key::Crawl0 | Key::Crawl1));
    s.pet.steer_flip();
    assert_eq!(s.pet.mode, Mode::Air);
    assert!(s.pet.key().roll().is_some(), "somersaults straight away");
    s.run(3.0, |_, _, _, _| {});
    assert!(s.pet.ground.is_some(), "landed");
}

#[test]
fn a_punched_pet_flies_off_rolls_and_likes_its_user_less() {
    let mut s = Sim::new(false);
    s.pet.manual = true;
    s.run(3.0, |_, _, _, _| {});
    assert!(s.pet.strike(false));
    assert_eq!(s.pet.key(), Key::Punch);
    s.run(1.0, |_, _, _, _| {});
    assert!(s.pet.strike(true));
    assert_eq!(s.pet.key(), Key::Kick);

    let mut hit = Sim::new(false);
    hit.run(3.0, |_, _, _, _| {});
    let (x0, love) = (hit.pet.x, hit.pet.brain.affection);
    hit.pet.knocked(1.0, &mut hit.props, &mut hit.mis);
    assert_eq!(hit.pet.mode, Mode::Air);
    let mut rolled = false;
    hit.run(3.0, |p, _, _, _| rolled |= p.mode == Mode::Roll);
    assert!(rolled, "rolls on landing");
    assert!(hit.pet.x > x0 + 40.0, "sent flying: {x0} -> {}", hit.pet.x);
    assert!(hit.pet.brain.affection < love);
}

#[test]
fn chase_prank_runs_up_to_the_cursor_when_roaming() {
    let mut s = Sim::new(false);
    let v = s.world.virt;
    s.pet.roam = true;
    s.pet.roam_area = [v.left as f32, v.top as f32, v.right as f32, s.pet.y];
    let start = (s.pet.x, s.pet.y);
    // The cursor sits up and to the right of the pet.
    s.inp.cursor = (start.0 + 300.0, start.1 - 400.0);
    s.pet.prank(2, &mut s.props, &mut s.mis);
    assert_eq!(s.pet.mode, Mode::Chase);
    let mut caught = false;
    s.run(3.0, |p, _, inp, _| caught |= p.mode == Mode::Happy && (p.y - p.body_h * 0.5 - inp.cursor.1).abs() < 30.0);
    assert!(caught, "reaches the cursor above it, not only its column: pet at ({:.0}, {:.0})", s.pet.x, s.pet.y);
}

/// How often the 2D picture turns between facing left and right.
fn side_flips(sides: &[bool]) -> usize {
    sides.windows(2).filter(|w| w[0] != w[1]).count()
}

#[test]
fn steered_straight_up_and_down_it_does_not_turn_back_and_forth() {
    let mut s = Sim::new(false);
    let v = s.world.virt;
    s.pet.roam = true;
    s.pet.roam_area = [v.left as f32, v.top as f32, v.right as f32, s.pet.y];
    let mut sides = Vec::new();
    for dy in [-1.0, 1.0] {
        s.run(1.5, |pet, _, _, t| {
            if (t * 20.0) as i32 % 4 == 0 {
                pet.steer_step(0.0, dy, 24.0);
            }
            sides.push(pet.yaw.cos() < 0.0);
        });
    }
    assert_eq!(side_flips(&sides), 0);
}

#[test]
fn an_angry_pet_under_the_cursor_does_not_run_on_the_spot() {
    for roam in [false, true] {
        let mut s = Sim::new(false);
        let v = s.world.virt;
        if roam {
            s.pet.roam = true;
            s.pet.roam_area = [v.left as f32, v.top as f32, v.right as f32, s.pet.y];
        }
        s.pet.set_mode(Mode::Hunt, 7.0);
        let x0 = s.pet.x;
        let mut sides = Vec::new();
        // Straight above, out of jumping reach, with the hand shaking a little.
        s.run(2.0, |pet, _, inp, t| {
            let wobble = if (t * 20.0) as i32 % 2 == 0 { 1.5 } else { -1.5 };
            inp.cursor = (pet.x + wobble, if roam { pet.y - 300.0 } else { pet.y - 600.0 });
            sides.push(pet.yaw.cos() < 0.0);
        });
        assert!(side_flips(&sides) <= 1, "roam {roam}: {}", side_flips(&sides));
        if !roam {
            assert!((s.pet.x - x0).abs() < 5.0 && s.pet.key() == Key::Angry, "glares from where it is");
        }
    }
}

#[test]
fn a_cursor_thrown_away_falls_into_the_far_corner() {
    let (x, y, tx, ty) = (500.0, 700.0, 1900.0, 1040.0);
    let (vx, mut vy) = throw_to(x, y, tx, ty, -800.0);
    let (mut px, mut py, dt) = (x, y, 0.001);
    while !(vy > 0.0 && py >= ty) {
        px += vx * dt;
        vy += GRAVITY * dt;
        py += vy * dt;
    }
    assert!((px - tx).abs() < 10.0, "{px}");
}

#[test]
fn asked_to_sit_again_the_pet_takes_turns_with_its_ways_of_sitting() {
    let mut sim = Sim::new(true);
    sim.pet.command_pose(Mode::Sit, &mut sim.props, &mut sim.mis);
    sim.run(1.0, |p, _, _, _| p.needs.hunger = 0.0);
    let mut seen = Vec::new();
    for _ in 0..SIT_STYLES.len() {
        assert_eq!(sim.pet.mode, Mode::Sit);
        let k = sim.pet.key();
        seen.push(if matches!(k, Key::SitBlink | Key::SitSway0 | Key::SitSway1) { Key::Sit } else { k });
        sim.pet.command_pose(Mode::Sit, &mut sim.props, &mut sim.mis);
        sim.run(0.5, |p, _, _, _| p.needs.hunger = 0.0);
    }
    assert_eq!(seen, SIT_STYLES.to_vec());
}

#[test]
fn sitting_at_the_end_of_a_window_the_pet_swings_its_legs_over_the_edge() {
    let mut sim = Sim::new(true);
    let g = sim.pet.ground.expect("on the floor");
    sim.pet.ground = Some(Ground { hwnd: 1, ..g });
    sim.pet.x = g.left as f32 + sim.pet.half_w;
    sim.pet.stand_t = sim.pet.stand_need;
    sim.pet.set_mode(Mode::Sit, 30.0);
    sim.pet.anim = 1.0;
    assert!(matches!(sim.pet.key(), Key::Dangle0 | Key::Dangle1), "{:?}", sim.pet.key());
    sim.pet.x = (g.left + g.right) as f32 / 2.0;
    assert!(matches!(sim.pet.key(), Key::Sit | Key::SitBlink | Key::SitSway0 | Key::SitSway1), "{:?}", sim.pet.key());
}

#[test]
fn sent_to_the_corner_the_pet_sits_there_facing_the_room_swinging_its_legs() {
    let mut sim = Sim::new(true);
    let g = sim.pet.ground.expect("on the floor");
    sim.pet.command_corner(&mut sim.props, &mut sim.mis);
    sim.run(30.0, |p, _, _, _| p.needs.hunger = 0.0);
    assert_eq!(sim.pet.mode, Mode::Corner);
    let (l, r) = (g.left as f32, g.right as f32);
    let inward = if sim.pet.x < (l + r) / 2.0 { 1.0 } else { -1.0 };
    assert_eq!(sim.pet.facing, inward);
    assert!(matches!(sim.pet.key(), Key::Dangle0 | Key::Dangle1 | Key::SitBlink), "{:?}", sim.pet.key());
}

#[test]
fn sent_to_the_corner_from_a_window_the_pet_jumps_down_and_finds_a_screen_corner() {
    let mut sim = Sim::new(true);
    let g = sim.pet.ground.expect("on the floor");
    let mid = (g.left + g.right) / 2;
    sim.pet.ground = Some(Ground { hwnd: 1, left: mid - 150, right: mid + 150, y: g.y - 300, ..g });
    sim.pet.y = (g.y - 300) as f32;
    sim.pet.x = mid as f32 + 60.0;
    sim.pet.command_corner(&mut sim.props, &mut sim.mis);
    sim.run(40.0, |p, _, _, _| p.needs.hunger = 0.0);
    assert_eq!(sim.pet.mode, Mode::Corner);
    let now = sim.pet.ground.expect("landed");
    assert_eq!(now.hwnd, 0, "down on the screen floor");
    let near = (sim.pet.x - g.left as f32).min(g.right as f32 - sim.pet.x);
    assert!(near < sim.pet.half_w + 4.0, "sits at a screen corner, {near} px from the end");
}

#[test]
fn turning_its_back_the_pet_stands_and_sits_when_asked_again() {
    let mut sim = Sim::new(true);
    sim.pet.command_hold(Key::Back, &mut sim.props, &mut sim.mis);
    assert_eq!(sim.pet.key(), Key::Back);
    sim.pet.command_hold(Key::Back, &mut sim.props, &mut sim.mis);
    assert_eq!(sim.pet.key(), Key::BackSit);
    sim.pet.command_hold(Key::Back, &mut sim.props, &mut sim.mis);
    assert_eq!(sim.pet.key(), Key::Back);
}

#[test]
fn a_cross_pet_sulks_in_a_corner_with_its_back_turned_and_a_sad_one_faces_the_room() {
    for sad in [false, true] {
        let mut sim = Sim::new(true);
        let g = sim.pet.ground.expect("on the floor");
        sim.pet.corner_sad = sad;
        sim.pet.set_mode(Mode::Corner, 60.0);
        sim.run(40.0, |p, _, _, _| p.needs.hunger = 0.0);
        let (l, r) = (g.left as f32, g.right as f32);
        let near = (sim.pet.x - l).min(r - sim.pet.x);
        assert!(near < sim.pet.half_w + 4.0, "sad {sad}: sits in a corner, {near} px from the end");
        assert_eq!(sim.pet.mode, Mode::Corner);
        let inward = if sim.pet.x < (l + r) / 2.0 { 1.0 } else { -1.0 };
        assert_eq!(sim.pet.facing, if sad { inward } else { -inward }, "sad {sad}");
    }
}

#[test]
fn the_pet_sits_under_the_theater_while_it_is_open() {
    let mut s = Sim::new(false);
    let floor = s.world.surfaces.iter().find(|f| f.hwnd == 0).copied().unwrap();
    let mx = floor.left as f32 + 300.0;
    s.pet.movie = Some(mx);
    s.pet.start_play(PlayKind::Movie, &mut s.props, &mut s.mis);
    s.run(40.0, |_, _, _, _| {});
    assert_eq!(s.pet.activity, Activity::Play);
    assert!((s.pet.x - mx.max(floor.left as f32 + s.pet.half_w)).abs() < 6.0, "x={}", s.pet.x);
    assert_eq!(s.pet.mode, Mode::Sit);
    s.pet.movie = None;
    s.run(1.0, |_, _, _, _| {});
    assert_eq!(s.pet.activity, Activity::None, "stops when the theater closes");
}

/// Two people next to each other: he kisses her, and both stop by themselves.
#[test]
fn a_man_kisses_the_woman_beside_him() {
    let mut s = Sim::new(true);
    let floor = s.world.surfaces.iter().find(|f| f.hwnd == 0).copied().unwrap();
    let mut b = Pet::new(0.0, 0.0);
    b.companion = true;
    b.human = true;
    b.set_body(60.0, 110.0);
    b.put_on(floor, s.pet.x + 50.0);
    assert_eq!(s.pet.drawn_to(&Buddy::of(&b, None)), None, "two men");
    b.female = true;
    assert_eq!(s.pet.drawn_to(&Buddy::of(&b, None)), Some(Social::Kiss));
    b.human = false;
    assert_eq!(s.pet.drawn_to(&Buddy::of(&b, None)), None, "a person and an animal");
    b.human = true;
    b.put_on(floor, s.pet.x + 400.0);
    assert_eq!(s.pet.drawn_to(&Buddy::of(&b, None)), None, "too far");
    b.put_on(floor, s.pet.x + 70.0);
    let mut bp = Props::new();
    bp.s = 5.0;
    s.pet.start_social(Social::Kiss, &mut s.props, &mut s.mis);
    b.start_social(Social::Kiss, &mut bp, &mut s.mis);
    let (mut shy, mut hearts, mut t) = (false, false, 0.0);
    while t < 16.0 && (s.pet.social().is_some() || b.social().is_some()) {
        s.pet.buddy = Some(Buddy::of(&b, None));
        b.buddy = Some(Buddy::of(&s.pet, None));
        s.pet.update(0.05, &s.inp, &s.world, &mut s.props, &mut s.mis, &mut s.rng);
        b.update(0.05, &s.inp, &s.world, &mut bp, &mut s.mis, &mut s.rng);
        shy |= b.key() == Key::Shy;
        hearts |= s.pet.particles.iter().any(|p| p.glyph == Glyph::Heart);
        t += 0.05;
    }
    assert!(t < 12.0, "the kiss ends by itself");
    assert!(shy && hearts);
}

#[test]
fn told_to_work_it_works_on_until_hungry() {
    let mut s = Sim::new(true);
    s.pet.needs.hunger = 0.0;
    s.start(Activity::Work);
    s.pet.obey();
    s.run(WORK_TIME * 3.0, |_, _, _, _| {});
    assert_eq!(s.pet.activity, Activity::Work, "still at the desk long after its usual stint");
    s.pet.needs.hunger = 70.0;
    s.run(30.0, |_, _, _, _| {});
    s.finished();
}

#[test]
fn sent_to_bed_it_sleeps_until_rested_and_a_click_does_not_wake_it() {
    let mut s = Sim::new(false);
    s.pet.brain.energy = 20.0;
    s.start(Activity::Sleep);
    s.pet.obey();
    let (mut woke, mut woke_early) = (false, false);
    s.run(600.0, |pet, props, _, t| {
        if (100.0..100.06).contains(&t) {
            pet.lamp_clicked(props);
        }
        if pet.waking && !woke {
            woke = true;
            woke_early = pet.brain.energy < 99.5;
        }
    });
    assert!(woke && !woke_early, "slept on until the bar was full");
    s.finished();
}

#[test]
fn told_to_sit_it_sits_until_carried_off() {
    let mut s = Sim::new(false);
    s.pet.needs.hunger = 0.0;
    s.pet.command_pose(Mode::Sit, &mut s.props, &mut s.mis);
    s.pet.obey();
    s.run(180.0, |pet, _, _, _| assert_eq!(pet.mode, Mode::Sit));
    let (x, y) = (s.pet.x, s.pet.y - 20.0);
    s.pet.press((x, y));
    let area = s.world.virt;
    s.pet.drag_move((x + 200.0, y - 200.0), 0.0, area);
    assert!(!s.pet.ordered, "picking it up ends the order");
}

#[test]
fn time_spent_playing_together_makes_it_fonder() {
    let mut s = Sim::new(false);
    s.pet.brain.affection = 40.0;
    s.start(Activity::Game);
    s.run(60.0, |_, _, _, _| {});
    assert!(s.pet.brain.affection > 44.0, "{}", s.pet.brain.affection);
}

/// Music with its beat moving on in real time from `t`.
fn tune(groove: Groove, t: f32) -> Beat {
    Beat { groove, period: 0.5, phase: (t / 0.5).fract(), energy: 0.8 }
}

#[test]
fn pets_dance_to_music_get_happier_and_hungrier_and_stop_when_it_ends() {
    for human in [false, true] {
        let mut s = Sim::new(human);
        s.pet.brain.energy = 90.0;
        s.pet.needs.mood = 50.0;
        s.pet.needs.hunger = 10.0;
        let mut poses: Vec<Key> = Vec::new();
        s.run(40.0, |p, _, _, t| {
            p.music = Some(tune(Groove::House, t));
            if p.activity == Activity::Dance && !poses.contains(&p.key()) {
                poses.push(p.key());
            }
        });
        assert_eq!(s.pet.activity, Activity::Dance, "states: {:?}", s.states);
        assert!(poses.len() >= 3, "dances with several moves: {poses:?}");
        assert!(s.pet.needs.mood > 55.0, "dancing cheers it up: {}", s.pet.needs.mood);
        // 40 s of the usual hunger is under 1 point; house music burns about three times that.
        assert!(s.pet.needs.hunger > 10.0 + 1.5, "hungry sooner: {}", s.pet.needs.hunger);
        s.run(10.0, |p, _, _, _| p.music = None);
        assert_ne!(s.pet.activity, Activity::Dance, "stops a while after the music ends");
        assert_eq!(s.pet.sink_to, 0.0);
    }
}

#[test]
fn a_tired_pet_only_sways_and_a_sad_song_is_hummed_sitting() {
    let mut s = Sim::new(false);
    s.pet.brain.energy = 90.0;
    s.run(15.0, |p, _, _, t| p.music = Some(tune(Groove::Calm, t)));
    assert_eq!(s.pet.activity, Activity::Dance, "states: {:?}", s.states);
    assert!(matches!(s.pet.key(), Key::SitSway0 | Key::SitSway1 | Key::SitBlink | Key::Loaf | Key::LoafBlink), "{:?}", s.pet.key());
    assert!(s.pet.effort() == Effort::Rest);
    s.pet.brain.energy = 12.0;
    s.run(2.0, |p, _, _, t| p.music = Some(tune(Groove::Dance, t)));
    assert_eq!(s.pet.groove(), Groove::Calm, "too tired to dance");
    s.pet.brain.energy = 5.0;
    s.run(2.0, |p, _, _, t| p.music = Some(tune(Groove::Dance, t)));
    assert_ne!(s.pet.activity, Activity::Dance, "worn out");
}

#[test]
fn an_ordered_dance_without_music_ends_by_itself() {
    let mut s = Sim::new(true);
    s.pet.brain.energy = 90.0;
    s.pet.start_dance(&mut s.props, &mut s.mis, &mut s.rng);
    s.watch = Some(Activity::Dance);
    s.run(40.0, |_, _, _, _| {});
    assert!(s.states.contains(&State::Dancing));
    s.finished();
}

#[test]
fn every_pet_reaches_for_the_pointer_when_asked_to() {
    let mut sim = Sim::new(false);
    sim.pet.follow_cursor = true;
    for sp in Species::ALL {
        sim.pet.species = sp;
        assert!(sim.pet.reaching(), "{sp:?}");
    }
    sim.pet.human = true;
    assert!(sim.pet.reaching());
    sim.pet.follow_cursor = false;
    assert!(!sim.pet.reaching());
}

/// An animal of a yard at (`x`, `y`) as the visiting pet sees it.
fn yard_animal(x: f32, y: f32) -> Buddy {
    Buddy { x, y, half_w: 40.0, toy: None, facing: 1.0, human: false, female: false, social: None }
}

#[test]
fn a_pet_goes_to_see_the_animals_and_comes_back_to_itself() {
    for human in [false, true] {
        for roam in [false, true] {
            for what in [Visiting::Pat, Visiting::Chase, Visiting::Tend] {
                let mut s = Sim::new(human);
                s.pet.roam = roam;
                let (x, y) = (s.pet.x + 420.0, s.pet.y - if roam { 200.0 } else { 0.0 });
                s.pet.buddy = Some(yard_animal(x, y));
                s.pet.start_social(Social::Visit(what), &mut s.props, &mut s.mis);
                let (mut there, mut t) = (None, 0.0);
                while t < 60.0 && s.pet.social().is_some() {
                    s.pet.buddy = Some(yard_animal(x, y));
                    s.pet.update(0.05, &s.inp, &s.world, &mut s.props, &mut s.mis, &mut s.rng);
                    if there.is_none() && s.pet.visit_there() {
                        there = Some((s.pet.x, s.pet.y));
                    }
                    t += 0.05;
                }
                let case = format!("{what:?} human {human} roam {roam}");
                assert!(s.pet.social().is_none(), "{case}: the visit ends");
                let at = there.unwrap_or_else(|| panic!("{case}: gets there"));
                assert!((at.0 - x).abs() < 170.0 && (at.1 - y).abs() < 62.0, "{case}: right by the animal {at:?}");
                if what == Visiting::Pat {
                    assert!((at.0 - x).abs() > 30.0, "{case}: beside it, not on top of it");
                }
            }
        }
    }
}

#[test]
fn a_pet_rides_leads_and_carries_an_animal_for_a_while() {
    for human in [false, true] {
        for roam in [false, true] {
            for what in [Visiting::Ride, Visiting::Walk, Visiting::Catch] {
                for put in [false, true] {
                    let mut s = Sim::new(human);
                    s.pet.roam = roam;
                    let (x, y) = (s.pet.x + 300.0, s.pet.y);
                    s.pet.buddy = Some(yard_animal(x, y));
                    if put {
                        s.pet.begin_there(what, what == Visiting::Ride, &mut s.props, &mut s.mis);
                    } else {
                        s.pet.start_social(Social::Visit(what), &mut s.props, &mut s.mis);
                    }
                    let (mut busy, mut t, mut path) = (0.0, 0.0, 0.0);
                    while t < 90.0 && s.pet.social().is_some() {
                        s.pet.buddy = Some(yard_animal(x, y));
                        let from = s.pet.x;
                        if s.pet.astride() {
                            s.pet.sit_on(x, y - 60.0, 1.0);
                            assert!(matches!(s.pet.key(), Key::Dangle0 | Key::Dangle1));
                        }
                        s.pet.update(0.05, &s.inp, &s.world, &mut s.props, &mut s.mis, &mut s.rng);
                        let with_it = if what == Visiting::Catch { s.pet.carrying_animal() } else { s.pet.visit_there() };
                        if with_it {
                            busy += 0.05;
                            path += (s.pet.x - from).abs();
                        }
                        t += 0.05;
                    }
                    let case = format!("{what:?} human {human} roam {roam} put {put}");
                    assert!(s.pet.social().is_none(), "{case}: comes to an end");
                    assert!(busy > 12.0, "{case}: {busy}");
                    assert!(what == Visiting::Ride || path > 100.0, "{case}: walks about with it, {path}");
                }
            }
        }
    }
}

#[test]
fn stroked_a_lot_the_pet_falls_down_laughing() {
    for human in [false, true] {
        let mut s = Sim::new(human);
        // Stroked back and forth over the back for `secs`; returns the seconds spent laughing.
        let rub = |s: &mut Sim, secs: f32| {
            let mut fit = 0.0;
            s.run(secs, |pet, _, inp, t| {
                let side = if (t * 20.0) as i32 % 2 == 0 { 8.0 } else { -8.0 };
                inp.cursor = (pet.x + side, pet.y - pet.body_h * 0.6);
                inp.hover = true;
                fit += if pet.fit.is_some() { 0.05 } else { 0.0 };
            });
            fit
        };
        assert_eq!(rub(&mut s, 1.5), 0.0, "a short stroke is only a stroke");
        assert!(rub(&mut s, 9.0) > 2.0, "human {human}: falls down laughing");
        s.pet.tickle = TICKLE_TIME;
        s.pet.set_mode(Mode::Idle, 1.0);
        s.pet.fit = None;
        rub(&mut s, 0.2);
        assert!(s.pet.fit.is_some() && matches!(s.pet.key(), Key::Sprawl | Key::LieBlink | Key::BellyUp), "on the floor: {:?}", s.pet.key());
        assert_eq!(s.pet.loop_sfx(), (!human).then_some(Sfx::Purr));
        s.inp.hover = false;
        s.run(3.0, |_, _, _, _| {});
        assert!(s.pet.fit.is_none() && s.pet.mode != Mode::Act, "gets up once left alone");
    }
}
