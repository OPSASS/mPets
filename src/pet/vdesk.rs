use std::collections::HashMap;
use std::fmt::Write as _;

use image::RgbaImage;
use windows_sys::Win32::Foundation::RECT;

use super::*;
use crate::character::{Character, Style, KEY_COUNT};
use crate::look::Look;
use crate::scene::Layer;
use crate::world::fake;

const SW: i32 = 1600;
const SH: i32 = 900;
const TASKBAR: i32 = 40;
const CELL: (i32, i32) = (380, 280);
const PER_SHEET: usize = 16;

fn rect(l: i32, t: i32, r: i32, b: i32) -> RECT {
    RECT { left: l, top: t, right: r, bottom: b }
}

/// Test windows, front to back.
fn windows() -> Vec<(usize, RECT)> {
    vec![(103, rect(520, 170, 840, 400)), (102, rect(900, 260, 1460, 700)), (101, rect(120, 430, 760, SH - TASKBAR))]
}

struct Rig {
    name: &'static str,
    ch: Character,
    human: bool,
    female: bool,
}

/// A wide brown four-legged animal on a transparent background (an imported pet photo).
fn synthetic_animal() -> RgbaImage {
    RgbaImage::from_fn(320, 200, |x, y| {
        let (fx, fy) = (x as f32, y as f32);
        let body = ((fx - 150.0) / 95.0).powi(2) + ((fy - 100.0) / 45.0).powi(2) < 1.0;
        let head = ((fx - 255.0) / 42.0).powi(2) + ((fy - 70.0) / 40.0).powi(2) < 1.0;
        let ear = (fx - 270.0).abs() < 10.0 && fy > 22.0 && fy < 45.0;
        let legs = [85.0, 120.0, 175.0, 210.0].iter().any(|&lx| (fx - lx).abs() < 11.0 && fy > 120.0 && fy < 195.0);
        let tail = fy > 70.0 && fy < 85.0 && fx > 30.0 && fx < 70.0;
        let eye = ((fx - 270.0).powi(2) + (fy - 62.0).powi(2)) < 30.0;
        if eye {
            image::Rgba([20, 20, 20, 255])
        } else if body || head || ear || legs || tail {
            image::Rgba([150, 100, 60, 255])
        } else {
            image::Rgba([0, 0, 0, 0])
        }
    })
}

fn rigs() -> Vec<Rig> {
    let mut v = vec![
        Rig { name: "cat", ch: Character::cat(2), human: false, female: false },
        Rig { name: "man", ch: Character::person(2, &Look::for_gender(false)), human: true, female: false },
        Rig { name: "woman", ch: Character::person(2, &Look::for_gender(true)), human: true, female: true },
        Rig { name: "cat3d", ch: Character::cat_3d(2), human: false, female: false },
        Rig { name: "man3d", ch: Character::person_3d(2, &Look::for_gender(false)), human: true, female: false },
        Rig { name: "woman3d", ch: Character::person_3d(2, &Look::for_gender(true)), human: true, female: true },
        Rig { name: "dog2d", ch: Character::animal_2d(crate::voxel::Species::Dog, 2, crate::look::Wear::default()), human: false, female: false },
        Rig { name: "lizard3d", ch: Character::animal_3d(crate::voxel::Species::Lizard, 2, crate::look::Wear::default()), human: false, female: false },
        Rig { name: "animal_photo", ch: Character::from_cutout(&synthetic_animal(), Style::Detail, 1), human: false, female: false },
    ];
    // The user's own imported photo, if any.
    let dir = crate::config::characters_dir();
    let newest = std::fs::read_dir(&dir)
        .ok()
        .and_then(|d| d.filter_map(|e| e.ok()).max_by_key(|e| e.metadata().and_then(|m| m.modified()).ok()))
        .map(|e| e.path());
    if let Some(img) = newest.and_then(|p| image::open(p).ok()).map(|i| i.to_rgba8()) {
        v.push(Rig { name: "photo_detail", ch: Character::from_cutout(&img, Style::Detail, 2), human: true, female: false });
        v.push(Rig { name: "photo_pixel", ch: Character::from_cutout(&img, Style::Pixel, 1), human: true, female: false });
    }
    v
}

#[derive(Default)]
struct Track {
    modes: Vec<(f32, Mode)>,
    keys: Vec<f32>,
    last_key: Option<Key>,
    flips: Vec<f32>,
    last_facing: f32,
    go_since: Option<f32>,
    sink_since: Option<f32>,
    orphan_since: Option<f32>,
    hidden_since: Option<f32>,
    bowl_since: Option<f32>,
    refresh_t: f32,
    /// Seconds the pet stood idle; and whether it blinked meanwhile.
    idle_t: f32,
    blinked: bool,
    last_t: f32,
}

/// Frames that show the eyes shut.
const SHUT: [Key; 7] = [Key::Blink, Key::LoafBlink, Key::Sleep, Key::SitBlink, Key::LieBlink, Key::Curl, Key::CurlBreath];

struct V<'a> {
    rig: &'a Rig,
    world: World,
    pet: Pet,
    props: Props,
    mis: Mischief,
    rng: Rng,
    inp: Input,
    t: f32,
    tr: Track,
    issues: HashMap<String, (f32, u32, String)>,
    cells: Vec<(Vec<u32>, String)>,
    scenario: String,
    out: String,
}

fn blend(dst: &mut [u32], src: &[u32], sw: usize, sh: usize, ox: i32, oy: i32, rows: usize) {
    for y in 0..sh.min(rows) {
        let py = oy + y as i32;
        if py < 0 || py >= SH {
            continue;
        }
        for x in 0..sw {
            let px = ox + x as i32;
            let c = src[y * sw + x];
            let a = c >> 24;
            if a == 0 || px < 0 || px >= SW {
                continue;
            }
            let d = &mut dst[(py * SW + px) as usize];
            let m = |s: u32| ((((c >> s) & 0xFF) + ((*d >> s) & 0xFF) * (255 - a) / 255).min(255)) << s;
            *d = 0xFF00_0000 | m(16) | m(8) | m(0);
        }
    }
}

fn fill(dst: &mut [u32], r: RECT, c: u32) {
    for y in r.top.max(0)..r.bottom.min(SH) {
        for x in r.left.max(0)..r.right.min(SW) {
            dst[(y * SW + x) as usize] = c;
        }
    }
}

impl<'a> V<'a> {
    fn new(rig: &'a Rig, scenario: &str, out: &str) -> Self {
        fake::set(fake::Desk { screen: rect(0, 0, SW, SH), work: rect(0, 0, SW, SH - TASKBAR), wins: windows() });
        let world = World::new(0);
        let mut pet = Pet::new(1150.0, 0.0);
        pet.human = rig.human;
        pet.female = rig.female;
        let (bw, bh) = rig.ch.body_px();
        pet.set_body(bw, bh);
        pet.set_eyes(rig.ch.eyes);
        let climb = rig.ch.frame(Key::Climb0);
        let sc = rig.ch.scale as f32;
        pet.set_climb_size(climb.w as f32 * sc, climb.h as f32 * sc);
        pet.needs.coins = 60;
        let mut props = Props::new();
        props.s = (bh / 22.0).round().clamp(2.0, 9.0);
        pet.summon(1150.0, 0.0);
        let inp = Input { cursor: (300.0, 120.0), hover: false, buttons: false, stinky: false, night: false, bedtime: false, back: false };
        let mut v = V {
            rig,
            world,
            pet,
            props,
            mis: Mischief::new(),
            // MPETS_SEED replays one run.
            rng: std::env::var("MPETS_SEED").ok().and_then(|s| s.parse().ok()).map_or_else(Rng::new, Rng::seeded),
            inp,
            t: 0.0,
            tr: Track { last_facing: 1.0, ..Default::default() },
            issues: HashMap::new(),
            cells: Vec::new(),
            scenario: scenario.into(),
            out: out.into(),
        };
        // Let it land.
        v.run(3.0, 0.0, |_| {});
        v
    }

    fn issue(&mut self, kind: &str, msg: String) {
        let e = self.issues.entry(kind.to_string()).or_insert((self.t, 0, msg));
        e.1 += 1;
    }

    fn surface_ok(&self, x: f32, y: f32) -> bool {
        self.world.surfaces.iter().any(|s| (s.y as f32 - y).abs() <= 2.0 && x >= s.left as f32 - 3.0 && x <= s.right as f32 + 3.0)
    }

    fn check(&mut self) {
        let mut bad: Vec<(&str, String)> = Vec::new();
        self.check_into(&mut bad);
        for (k, m) in bad {
            self.issue(k, m);
        }
    }

    fn check_into(&mut self, bad: &mut Vec<(&'static str, String)>) {
        let roaming = self.pet.roam;
        if roaming {
            let [l, t, r, b] = self.pet.roam_area;
            let p = &self.pet;
            if p.y - p.body_h < t - 2.0 || p.y > b + 2.0 || p.x < l - 2.0 || p.x > r + 2.0 {
                bad.push(("roam_offscreen", format!("pos=({:.0},{:.0}) mode={:?} act={:?}", p.x, p.y, p.mode, p.activity)));
            }
        }
        let p = &self.pet;
        let t = self.t;
        if !p.x.is_finite() || !p.y.is_finite() {
            bad.push(("nan", format!("position {:?}", (p.x, p.y))));
            return;
        }
        if p.x < -60.0 || p.x > SW as f32 + 60.0 || p.y > SH as f32 + 300.0 {
            bad.push(("offscreen", format!("pos=({:.0},{:.0}) mode={:?}", p.x, p.y, p.mode)));
        }
        let airborne = matches!(p.mode, Mode::Air | Mode::Drag | Mode::Climb | Mode::Hidden);
        match p.ground {
            Some(g) if !airborne => {
                if (p.y - g.y as f32).abs() > 1.5 {
                    bad.push(("feet_off_ground", format!("y={:.1} ground={} mode={:?} act={:?}", p.y, g.y, p.mode, p.activity)));
                }
                if !g.perch && !self.surface_ok(p.x, g.y as f32) {
                    bad.push(("standing_on_nothing", format!("x={:.0} ground=({}..{} @{}) mode={:?} act={:?}", p.x, g.left, g.right, g.y, p.mode, p.activity)));
                }
            }
            None if !airborne => bad.push(("no_ground", format!("mode={:?} act={:?}", p.mode, p.activity))),
            _ => {}
        }
        // Asleep means eyes shut; awake and idle means the odd blink.
        let key = p.key();
        let asleep = p.mode == Mode::Sleep || (p.activity == Activity::Sleep && p.phase == PH_MAIN && matches!(p.mode, Mode::Sleep | Mode::Act));
        if asleep && !SHUT.contains(&key) && !p.waking {
            bad.push(("eyes_open_asleep", format!("key={key:?} mode={:?} act={:?} ph={}", p.mode, p.activity, p.phase)));
        }
        let step = t - self.tr.last_t;
        self.tr.last_t = t;
        if p.mode == Mode::Idle {
            self.tr.idle_t += step;
            self.tr.blinked |= key == Key::Blink;
            if self.tr.idle_t > 25.0 && !self.tr.blinked {
                bad.push(("never_blinks", format!("idle {:.0}s without a blink", self.tr.idle_t)));
                self.tr.idle_t = 0.0;
            }
        }
        // State thrashing and frame flicker.
        let (mode, facing) = (p.mode, p.facing);
        if self.tr.modes.last().map(|m| m.1) != Some(mode) {
            self.tr.modes.push((t, mode));
        }
        self.tr.modes.retain(|m| t - m.0 < 2.0);
        if self.tr.modes.len() > 12 {
            let seq: Vec<String> = self.tr.modes.iter().map(|m| format!("{:?}", m.1)).collect();
            bad.push(("mode_thrash", format!("act={:?} {}", self.pet.activity, seq.join(">"))));
        }
        if self.tr.last_key != Some(key) {
            self.tr.last_key = Some(key);
            if !matches!(mode, Mode::Walk | Mode::Chase | Mode::Hunt | Mode::Grab | Mode::Carry | Mode::Climb | Mode::Act | Mode::Swat | Mode::Beg) {
                self.tr.keys.push(t);
            }
        }
        self.tr.keys.retain(|k| t - k < 1.0);
        if self.tr.keys.len() > 10 {
            bad.push(("key_flicker", format!("mode={mode:?} act={:?}", self.pet.activity)));
        }
        if facing != self.tr.last_facing {
            self.tr.last_facing = facing;
            if !matches!(self.pet.activity, Activity::Sleep) {
                self.tr.flips.push(t);
            }
        }
        self.tr.flips.retain(|f| t - f < 2.0);
        if self.tr.flips.len() > 6 {
            bad.push(("facing_jitter", format!("mode={mode:?} act={:?} play={:?} x={:.0} cursor={:?}", self.pet.activity, self.pet.play_kind, self.pet.x, self.inp.cursor)));
            self.tr.flips.clear();
        }
        let p = &self.pet;
        // Never reaching an activity spot.
        let going = p.activity != Activity::None && p.phase == PH_GO && p.uses_scene();
        match (going, self.tr.go_since) {
            (true, None) => self.tr.go_since = Some(t),
            (true, Some(s)) if t - s > 25.0 => {
                let target = self.props.scene.as_ref().map(|s| (s.x, s.y));
                bad.push(("cannot_reach_target", format!("act={:?} pet=({:.0},{:.0}) target={target:?}", self.pet.activity, self.pet.x, self.pet.y)));
                self.tr.go_since = Some(t);
            }
            (false, _) => self.tr.go_since = None,
            _ => {}
        }
        // Sitting-in-furniture offset left over.
        let p = &self.pet;
        let stray_sink = p.activity == Activity::None && p.sink != 0.0;
        match (stray_sink, self.tr.sink_since) {
            (true, None) => self.tr.sink_since = Some(t),
            (true, Some(s)) if t - s > 1.5 => bad.push(("sink_left_over", format!("sink={} mode={:?}", self.pet.sink, self.pet.mode))),
            (false, _) => self.tr.sink_since = None,
            _ => {}
        }
        let orphan = self.props.scene.is_some() && !self.pet.uses_scene();
        match (orphan, self.tr.orphan_since) {
            (true, None) => self.tr.orphan_since = Some(t),
            (true, Some(s)) if t - s > 1.0 => {
                let k = self.props.scene.as_ref().map(|s| s.kind);
                bad.push(("orphan_scene", format!("{k:?} act={:?}", self.pet.activity)));
            }
            (false, _) => self.tr.orphan_since = None,
            _ => {}
        }
        if let Some(sc) = &self.props.scene {
            let (x, y) = (sc.x, sc.y);
            if !self.surface_ok(x, y) {
                let k = sc.kind;
                bad.push(("scene_floating", format!("{k:?} at ({x:.0},{y:.0})")));
            }
        }
        let hidden = self.pet.mode == Mode::Hidden;
        match (hidden, self.tr.hidden_since) {
            (true, None) => self.tr.hidden_since = Some(t),
            (true, Some(s)) if t - s > 10.0 => bad.push(("hidden_too_long", String::new())),
            (false, _) => self.tr.hidden_since = None,
            _ => {}
        }
        let falling = self.props.bowl.as_ref().is_some_and(|b| b.falling());
        match (falling, self.tr.bowl_since) {
            (true, None) => self.tr.bowl_since = Some(t),
            (true, Some(s)) if t - s > 4.0 => bad.push(("bowl_never_lands", String::new())),
            (false, _) => self.tr.bowl_since = None,
            _ => {}
        }
        for q in &self.props.poops {
            if !roaming && !q.held && q.age > 1.5 && !self.surface_ok(q.x, q.y) {
                bad.push(("poop_floating", format!("({:.0},{:.0})", q.x, q.y)));
            }
        }
        if let Some(g) = &self.props.gift {
            if !roaming && !g.held && !self.surface_ok(g.x, g.y) {
                bad.push(("gift_floating", format!("({:.0},{:.0})", g.x, g.y)));
            }
        }
        if let Some(b) = &self.props.bowl {
            if !roaming && !b.held && !b.falling() && !self.surface_ok(b.x, b.ground_y) {
                bad.push(("bowl_floating", format!("({:.0},{:.0})", b.x, b.ground_y)));
            }
        }
    }

    fn step(&mut self, dt: f32) {
        self.pet.update(dt, &self.inp, &self.world, &mut self.props, &mut self.mis, &mut self.rng);
        self.props.update(dt, &self.world, self.inp.cursor);
        self.mis.update(dt, &self.world, &[]);
        self.pet.says.clear();
        self.pet.sounds.clear();
        self.tr.refresh_t -= dt;
        if self.tr.refresh_t <= 0.0 || self.pet.want_refresh {
            self.tr.refresh_t = 0.4;
            self.pet.want_refresh = false;
            self.world.refresh();
            self.pet.revalidate(&self.world);
            self.props.revalidate(&self.world);
        }
        self.t += dt;
        self.check();
    }

    /// Runs `secs`, capturing a picture every `every` seconds (0 = none). `f` acts as the user.
    fn run(&mut self, secs: f32, every: f32, mut f: impl FnMut(&mut V)) {
        let end = self.t + secs;
        let mut next = self.t;
        while self.t < end {
            f(self);
            let dt = self.pet.interval().min(self.props.interval()).min(self.mis.interval()).min(0.1);
            self.step(dt);
            if every > 0.0 && self.t >= next {
                next += every;
                self.capture();
            }
        }
    }

    fn start(&mut self, a: Activity) {
        self.pet.start_activity(a, &mut self.props, &mut self.mis);
    }

    fn render(&self) -> Vec<u32> {
        let mut c = vec![0xFF5B_7083u32; (SW * SH) as usize];
        if let Some((_, _, wins)) = fake_layout() {
            for (_, r) in wins.iter().rev() {
                fill(&mut c, rect(r.left - 1, r.top - 1, r.right + 1, r.bottom + 1), 0xFF30_3440);
                fill(&mut c, *r, 0xFFF4_F5F7);
                fill(&mut c, rect(r.left, r.top, r.right, r.top + 28), 0xFFD0_D4DA);
            }
        }
        fill(&mut c, rect(0, SH - TASKBAR, SW, SH), 0xFF1F_2328);
        let s = self.props.s;
        let mut views = self.props.views();
        if let Some(v) = self.pet.gear(s) {
            views.push((32, v));
        }
        let draw_views = |c: &mut Vec<u32>, layer: Layer| {
            for (_, v) in views.iter().filter(|(_, v)| v.layer == layer) {
                let ps = if v.ps > 0.0 { v.ps } else { s }.max(1.0) as usize;
                let (w, h) = (v.w * ps, v.h * ps);
                let mut buf = vec![0u32; w * h];
                for p in &v.parts {
                    crate::mods::items::blit(&mut buf, w, h, p.rows, p.x * ps as i32, p.y * ps as i32, ps as i32);
                }
                blend(c, &buf, w, h, (v.x - w as f32 / 2.0).round() as i32, (v.y - h as f32).round() as i32, h);
            }
        };
        draw_views(&mut c, Layer::Back);
        let p = &self.pet;
        if p.visible() {
            let (w, h) = self.rig.ch.window_size();
            let mut buf = vec![0u32; w * h];
            let parts: Vec<(Glyph, i32, i32)> = p.particles.iter().map(|q| (q.glyph, q.x.round() as i32, q.y.round() as i32)).collect();
            self.rig.ch.compose(&mut buf, w, h, p.key(), self.rig.ch.view_of(p.yaw), &parts, p.needs.look_dirt());
            let sink = p.sink_px(s).round() as i32;
            let rows = if sink > 0 { h - (sink as usize).min(h) } else { h };
            blend(&mut c, &buf, w, h, p.x.round() as i32 - w as i32 / 2, p.y.round() as i32 - h as i32 + sink, rows);
        }
        draw_views(&mut c, Layer::Front);
        // Feet anchor and the cursor.
        fill(&mut c, rect(p.x as i32 - 2, p.y as i32 - 2, p.x as i32 + 2, p.y as i32 + 2), 0xFFFF_0000);
        let (cx, cy) = (self.inp.cursor.0 as i32, self.inp.cursor.1 as i32);
        for i in 0..10 {
            fill(&mut c, rect(cx, cy + i, cx + i / 2 + 1, cy + i + 1), 0xFFFF_FF00);
        }
        c
    }

    fn capture(&mut self) {
        let full = self.render();
        let p = &self.pet;
        let (mut cx, mut cy) = (p.x, p.y - p.body_h * 0.6);
        if let Some(sc) = &self.props.scene {
            cx = (cx + sc.x) / 2.0;
            cy = cy.min(sc.y - 90.0);
        }
        let (x0, y0) = (((cx as i32) - CELL.0 / 2).clamp(0, SW - CELL.0), ((cy as i32) - CELL.1 / 2).clamp(0, SH - CELL.1));
        let mut cell = vec![0u32; (CELL.0 * CELL.1) as usize];
        for y in 0..CELL.1 {
            let src = ((y0 + y) * SW + x0) as usize;
            cell[(y * CELL.0) as usize..((y + 1) * CELL.0) as usize].copy_from_slice(&full[src..src + CELL.0 as usize]);
        }
        let label = format!(
            "t={:.1} {:?} mode={:?} key={:?} act={:?} ph={} sink={:.1} pos=({:.0},{:.0}) face={}",
            self.t,
            p.state(),
            p.mode,
            p.key(),
            p.activity,
            p.phase,
            p.sink,
            p.x,
            p.y,
            p.facing
        );
        self.cells.push((cell, label));
    }

    /// Writes the contact sheets and the log; returns the issue report.
    fn finish(self) -> String {
        let base = format!("{}/{}_{}", self.out, self.rig.name, self.scenario);
        let mut log = String::new();
        for (sheet, chunk) in self.cells.chunks(PER_SHEET).enumerate() {
            let cols = 4u32;
            let rows = (chunk.len() as u32).div_ceil(cols);
            let mut img = RgbaImage::new(CELL.0 as u32 * cols, CELL.1 as u32 * rows);
            for (i, (px, label)) in chunk.iter().enumerate() {
                let (ox, oy) = ((i as u32 % cols) * CELL.0 as u32, (i as u32 / cols) * CELL.1 as u32);
                for (j, c) in px.iter().enumerate() {
                    let (x, y) = (j as u32 % CELL.0 as u32, j as u32 / CELL.0 as u32);
                    let edge = x == 0 || y == 0;
                    let c = if edge { 0xFF00_0000 } else { *c };
                    img.put_pixel(ox + x, oy + y, image::Rgba([(c >> 16) as u8, (c >> 8) as u8, c as u8, 255]));
                }
                let _ = writeln!(log, "sheet {sheet} cell {i}: {label}");
            }
            img.save(format!("{base}_{sheet:02}.png")).unwrap();
        }
        let mut report = String::new();
        let mut keys: Vec<_> = self.issues.iter().collect();
        keys.sort_by(|a, b| a.1 .0.total_cmp(&b.1 .0));
        for (k, (t, n, msg)) in keys {
            let _ = writeln!(report, "[{}/{}] {k} x{n} first at t={t:.1}: {msg}", self.rig.name, self.scenario);
        }
        let _ = std::fs::write(format!("{base}.log"), format!("{report}\n{log}"));
        report
    }

    // User actions.

    fn click(&mut self) {
        let c = (self.pet.x, self.pet.y - self.pet.body_h * 0.6);
        self.pet.press(c);
        let now = self.t as f64;
        let (w, r) = (&self.world as *const World, &mut self.rng as *mut Rng);
        // SAFETY: world and rng are separate fields, not touched by the pet in between.
        unsafe { self.pet.release(c, now, &*w, &mut self.props, &mut self.mis, &mut *r) };
    }

    /// Carries the pet to (x, y) and puts it down gently.
    fn carry_to(&mut self, x: f32, y: f32) {
        let start = (self.pet.x, self.pet.y - self.pet.body_h * 0.5);
        self.pet.press(start);
        let off = self.pet.body_h * 0.5;
        for i in 1..=30 {
            let k = i as f32 / 30.0;
            let c = (start.0 + (x - start.0) * k, start.1 + (y - off - start.1) * k);
            self.t += 0.03;
            let a = self.world.monitors[0].work;
            self.pet.drag_move(c, self.t as f64, a);
        }
        for _ in 0..5 {
            self.t += 0.03;
            let a = self.world.monitors[0].work;
            self.pet.drag_move((x, y - off), self.t as f64, a);
        }
        let now = self.t as f64;
        let (w, r) = (&self.world as *const World, &mut self.rng as *mut Rng);
        // SAFETY: see `click`.
        unsafe { self.pet.release((x, y - off), now, &*w, &mut self.props, &mut self.mis, &mut *r) };
    }
}

fn fake_layout() -> Option<(RECT, RECT, Vec<(usize, RECT)>)> {
    Some((rect(0, 0, SW, SH), rect(0, 0, SW, SH - TASKBAR), windows_now()))
}

thread_local!(static WINS_NOW: std::cell::RefCell<Vec<(usize, RECT)>> = std::cell::RefCell::new(windows()));

fn windows_now() -> Vec<(usize, RECT)> {
    WINS_NOW.with(|w| w.borrow().clone())
}

fn move_win(hwnd: usize, r: Option<RECT>) {
    fake::move_window(hwnd, r);
    WINS_NOW.with(|w| {
        let mut w = w.borrow_mut();
        match r {
            Some(r) => {
                if let Some(x) = w.iter_mut().find(|x| x.0 == hwnd) {
                    x.1 = r;
                }
            }
            None => w.retain(|x| x.0 != hwnd),
        }
    });
}

/// Checks every frame of a character: empty rows under the feet (floating) and frames
/// bigger than the window (cut off).
fn frame_report(rig: &Rig) -> String {
    let mut out = String::new();
    let (ww, wh) = rig.ch.window_size();
    for k in 0..KEY_COUNT {
        let key: Key = unsafe { std::mem::transmute(k as u8) };
        let f = rig.ch.frame(key);
        let s = rig.ch.scale;
        let empty = (0..f.h).rev().take_while(|&y| f.px[y * f.w..(y + 1) * f.w].iter().all(|&c| c == 0)).count();
        if empty > 0 && !matches!(key, Key::Walk0 | Key::Walk2 | Key::Pad1) {
            let _ = writeln!(out, "[{}] frame {key:?}: {} empty rows under the feet ({} px float)", rig.name, empty, empty * s);
        }
        if f.w * s > ww || f.h * s > wh {
            let _ = writeln!(out, "[{}] frame {key:?}: {}x{} larger than window {}x{}", rig.name, f.w * s, f.h * s, ww, wh);
        }
        if f.px.iter().all(|&c| c == 0) {
            let _ = writeln!(out, "[{}] frame {key:?}: empty", rig.name);
        }
    }
    out
}

type Scenario = (&'static str, bool, fn(&mut V));

fn scenarios() -> Vec<Scenario> {
    vec![
        ("life", true, |v| {
            let mut n = 0u32;
            v.run(240.0, 2.0, |v| {
                n += 1;
                // The cursor wanders now and then, sometimes resting near the pet.
                if n % 400 == 0 {
                    let x = v.rng.range(100.0, 1500.0);
                    v.inp.cursor = (x, v.rng.range(150.0, 840.0));
                }
                if n % 1500 == 0 {
                    v.inp.cursor = (v.pet.x + 60.0, v.pet.y - 20.0);
                }
            })
        }),
        ("touch", true, |v| {
            v.run(1.0, 0.25, |_| {});
            v.click();
            v.run(2.0, 0.25, |_| {});
            // Stroke head, belly, tail.
            for zone in [(0.35, 0.8), (0.0, 0.25), (-0.8, 0.6)] {
                let mut i = 0;
                v.run(2.5, 0.5, |v| {
                    i += 1;
                    let dir = if (i / 4) % 2 == 0 { 1.0 } else { -1.0 };
                    let x = v.pet.x + v.pet.facing * v.pet.half_w * zone.0 + dir * 12.0;
                    v.inp.cursor = (x, v.pet.y - v.pet.body_h * zone.1);
                    v.inp.hover = true;
                });
                v.inp.hover = false;
                v.inp.cursor = (100.0, 100.0);
                v.run(3.0, 0.5, |_| {});
            }
            for _ in 0..5 {
                v.click();
                v.run(0.15, 0.0, |_| {});
            }
            v.run(3.0, 0.3, |_| {});
            // Put it on the small window, then throw it.
            v.carry_to(680.0, 170.0);
            v.run(4.0, 0.4, |_| {});
            v.pet.press((v.pet.x, v.pet.y - 20.0));
            for i in 0..6 {
                v.t += 0.016;
                let c = (v.pet.x + 40.0 * i as f32, v.pet.y - 20.0 - 25.0 * i as f32);
                let a = v.world.monitors[0].work;
                v.pet.drag_move(c, v.t as f64, a);
            }
            let now = v.t as f64;
            let c = (v.pet.x + 40.0, v.pet.y - 40.0);
            let (w, r) = (&v.world as *const World, &mut v.rng as *mut Rng);
            unsafe { v.pet.release(c, now, &*w, &mut v.props, &mut v.mis, &mut *r) };
            v.run(5.0, 0.25, |_| {});
        }),
        ("bed_from_ledge", true, |v| {
            // Up on the small window, then off to bed (the bed may not fit up there).
            v.carry_to(680.0, 170.0);
            v.run(1.0, 0.0, |_| {});
            v.start(Activity::Sleep);
            v.run(40.0, 0.8, |_| {});
            let asleep = v.pet.activity == Activity::Sleep && v.pet.phase >= PH_MAIN;
            if !asleep {
                let msg = format!("phase={} pos=({:.0},{:.0}) scene={:?}", v.pet.phase, v.pet.x, v.pet.y, v.props.scene.as_ref().map(|s| (s.x, s.y)));
                v.issue("never_fell_asleep", msg);
            }
        }),
        ("roam", true, |v| {
            // Free-roam: curved walks anywhere, the figure facing where it goes.
            v.pet.roam = true;
            v.pet.roam_area = [0.0, 0.0, SW as f32, (SH - 40) as f32];
            for (x, y) in [(300.0, 200.0), (1300.0, 700.0), (800.0, 150.0), (200.0, 820.0), (20.0, 60.0), (1590.0, 40.0), (900.0, 70.0)] {
                v.pet.end_activity(&mut v.props, &mut v.mis);
                v.pet.start_path(x, y);
                v.run(6.0, 0.4, |v| v.props.floor = Some((v.pet.y, 0.0, SW as f32)));
            }
            v.run(20.0, 0.8, |v| v.props.floor = Some((v.pet.y, 0.0, SW as f32)));
            // Dropped right against the screen edges at the top corners: no climbing off-screen.
            for (x, y) in [(25.0, 70.0), (1585.0, 60.0), (5.0, 400.0)] {
                v.carry_to(x, y);
                v.run(8.0, 0.8, |v| v.props.floor = Some((v.pet.y, 0.0, SW as f32)));
                if v.pet.mode == Mode::Climb {
                    let msg = format!("pos=({:.0},{:.0})", v.pet.x, v.pet.y);
                    v.issue("roam_climbs", msg);
                }
            }
            // A long free life near the top of the screen.
            v.pet.start_path(800.0, 90.0);
            v.run(120.0, 1.5, |v| v.props.floor = Some((v.pet.y, 0.0, SW as f32)));
            // Activities with things to walk to: bowl, basin or tub, bed, toys.
            for (i, a) in [Activity::Feed, Activity::Bath, Activity::Sleep, Activity::Ball].into_iter().enumerate() {
                let spots = [(700.0, 300.0), (1450.0, 500.0), (150.0, 400.0), (900.0, 780.0)];
                v.pet.end_activity(&mut v.props, &mut v.mis);
                v.pet.start_path(spots[i].0, spots[i].1);
                v.run(5.0, 0.8, |v| v.props.floor = Some((v.pet.y, 0.0, SW as f32)));
                v.start(a);
                v.run(30.0, 0.5, |v| v.props.floor = Some((v.pet.y, 0.0, SW as f32)));
            }
        }),
        ("drag_off_screen", true, |v| {
            // Drag past every edge of the screen: the pet must stay inside the work area.
            let a = v.world.monitors[0].work;
            for target in [(-400.0, 300.0), (2200.0, 300.0), (800.0, -500.0), (800.0, 1400.0), (-300.0, -300.0)] {
                v.pet.press((v.pet.x, v.pet.y - 20.0));
                let from = (v.pet.x, v.pet.y - 20.0);
                for i in 1..=20 {
                    let k = i as f32 / 20.0;
                    v.t += 0.016;
                    let c = (from.0 + (target.0 - from.0) * k, from.1 + (target.1 - from.1) * k);
                    v.pet.drag_move(c, v.t as f64, a);
                }
                let (p, b) = (&v.pet, v.pet.body_h);
                let inside = p.x - p.half_w >= a.left as f32 - 0.5
                    && p.x + p.half_w <= a.right as f32 + 0.5
                    && p.y - b >= a.top as f32 - 0.5
                    && p.y <= a.bottom as f32 + 0.5;
                if !inside {
                    let msg = format!("target={target:?} pos=({:.0},{:.0})", p.x, p.y);
                    v.issue("dragged_off_screen", msg);
                }
                let now = v.t as f64;
                let c = (v.pet.x, v.pet.y - 20.0);
                let (w, r) = (&v.world as *const World, &mut v.rng as *mut Rng);
                // SAFETY: see `click`.
                unsafe { v.pet.release(c, now, &*w, &mut v.props, &mut v.mis, &mut *r) };
                v.run(3.0, 0.0, |_| {});
            }
        }),
        ("window", true, |v| {
            // Stand on window 102, then move it, then close it.
            v.carry_to(1100.0, 260.0);
            v.run(2.0, 0.5, |_| {});
            for i in 0..20 {
                move_win(102, Some(rect(900 - i * 10, 260 + i * 4, 1460 - i * 10, 700 + i * 4)));
                v.world.refresh();
                v.run(0.1, 0.0, |_| {});
            }
            v.run(1.0, 0.5, |_| {});
            move_win(102, None);
            v.world.refresh();
            v.run(4.0, 0.25, |_| {});
            move_win(102, Some(rect(900, 260, 1460, 700)));
        }),
    ]
}

fn human_scenarios() -> Vec<Scenario> {
    vec![
        ("work", true, |v| {
            v.start(Activity::Work);
            let mut clicked = false;
            v.run(85.0, 1.0, |v| {
                if !clicked && v.pet.phase == PH_MAIN && v.pet.act_t > 20.0 {
                    clicked = true;
                    v.click();
                }
            });
        }),
        ("dine", true, |v| {
            v.pet.needs.hunger = 80.0;
            let (c, w) = (v.inp.cursor, &v.world as *const World);
            unsafe { v.pet.feed(&mut v.props, &mut v.mis, c, &*w) };
            v.run(50.0, 0.7, |_| {});
        }),
        ("tub", true, |v| {
            v.start(Activity::Bath);
            v.run(50.0, 0.7, |_| {});
        }),
        ("bed", true, |v| {
            v.start(Activity::Sleep);
            let mut woke = false;
            v.run(70.0, 1.0, |v| {
                if !woke && v.t > 45.0 {
                    woke = true;
                    v.pet.lamp_clicked(&mut v.props);
                }
            });
        }),
        ("exercise", true, |v| {
            for ex in Exercise::ALL {
                v.pet.start_exercise(ex, &mut v.props, &mut v.mis);
                v.run(ex.duration() + 14.0, 1.2, |_| {});
            }
        }),
        ("gaming", true, |v| {
            v.start(Activity::Gaming);
            v.run(65.0, 1.0, |_| {});
        }),
        ("beauty", true, |v| {
            v.pet.start_beauty(&mut v.props, &mut v.mis);
            v.run(45.0, 0.8, |_| {});
        }),
        ("wc", false, |v| {
            v.pet.pending_poop = true;
            v.pet.set_mode(Mode::Idle, 0.0);
            v.run(20.0, 0.8, |_| {});
        }),
        ("lonely", true, |v| {
            v.pet.user_idle = 2200.0;
            v.pet.cry_cd = 0.0;
            v.run(60.0, 1.0, |v| v.pet.user_idle = v.pet.user_idle.max(2200.0));
            v.inp.back = true;
            v.run(0.1, 0.0, |_| {});
            v.inp.back = false;
            v.run(8.0, 0.4, |_| {});
        }),
    ]
}

fn animal_scenarios() -> Vec<Scenario> {
    vec![
        ("feed", true, |v| {
            v.pet.needs.hunger = 80.0;
            // Let it land first (it may still be dropping in).
            for _ in 0..50 {
                if v.pet.ground.is_some() {
                    break;
                }
                v.run(0.1, 0.0, |_| {});
            }
            let g = v.pet.ground.unwrap();
            v.inp.cursor = (v.pet.x - 250.0, g.y as f32 - 200.0);
            let (c, w) = (v.inp.cursor, &v.world as *const World);
            unsafe { v.pet.feed(&mut v.props, &mut v.mis, c, &*w) };
            v.run(30.0, 0.5, |_| {});
        }),
        ("bath", true, |v| {
            v.pet.needs.dirt = 90.0;
            v.start(Activity::Bath);
            v.run(4.0, 0.8, |_| {});
            if let Some((x, y)) = v.props.scene.as_ref().map(|s| (s.x, s.y)) {
                v.carry_to(x, y);
            }
            let mut i = 0;
            v.run(40.0, 0.6, |v| {
                i += 1;
                if v.pet.phase == PH_WAIT {
                    if let Some((x, y)) = v.props.scene.as_ref().map(|s| (s.x, s.y)) {
                        if !matches!(v.pet.mode, Mode::Air) {
                            v.carry_to(x, y);
                        }
                    }
                }
                let dir = if (i / 3) % 2 == 0 { 1.0 } else { -1.0 };
                v.inp.cursor = (v.pet.x + dir * 15.0, v.pet.y - v.pet.body_h * 0.5);
                v.inp.hover = true;
            });
            v.inp.hover = false;
        }),
        ("bed", true, |v| {
            v.start(Activity::Sleep);
            let mut woke = false;
            v.run(55.0, 1.0, |v| {
                if !woke && v.t > 40.0 {
                    woke = true;
                    v.click();
                }
            });
        }),
        ("poop", true, |v| {
            v.pet.pending_poop = true;
            v.pet.set_mode(Mode::Idle, 0.0);
            v.run(12.0, 0.4, |_| {});
        }),
        ("play", true, |v| {
            for k in [BallKind::Yarn, BallKind::Ball, BallKind::Mouse] {
                v.pet.start_ball(k, &mut v.props, &mut v.mis);
                v.run(28.0, 1.0, |_| {});
            }
            for k in [PlayKind::LieOnCursor, PlayKind::CarryCursor, PlayKind::Approach, PlayKind::Gift] {
                let g = v.pet.ground.unwrap();
                v.inp.cursor = (v.pet.x + 200.0, g.y as f32 - 15.0);
                v.pet.cursor_cd = 0.0;
                v.pet.start_play(k, &mut v.props, &mut v.mis);
                v.run(14.0, 0.7, |_| {});
            }
        }),
    ]
}

/// Runs every character through every scenario on a fake desktop and writes pictures and
/// a list of problems: `MPETS_VDESK=dir cargo test vdesk -- --ignored --nocapture`
#[test]
#[ignore]
fn vdesk() {
    let out = std::env::var("MPETS_VDESK").expect("MPETS_VDESK");
    let only = std::env::var("MPETS_VDESK_ONLY").ok();
    let mut report = String::new();
    for rig in rigs() {
        report += &frame_report(&rig);
        let mut list = scenarios();
        list.extend(if rig.human { human_scenarios() } else { animal_scenarios() });
        for (name, _, f) in list {
            if only.as_deref().is_some_and(|o| !format!("{}_{}", rig.name, name).contains(o)) {
                continue;
            }
            WINS_NOW.with(|w| *w.borrow_mut() = windows());
            let mut v = V::new(&rig, name, &out);
            f(&mut v);
            report += &v.finish();
        }
    }
    std::fs::write(format!("{out}/report.txt"), &report).unwrap();
    println!("{report}");
}
