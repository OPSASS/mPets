mod dress;

use image::RgbaImage;

use crate::look::{Look, Wear};
use crate::voxel;

pub use dress::{dress_photo, dress_sheet, photo_picture};

/// Premultiplied ARGB pixel (the format UpdateLayeredWindow expects). 0 = transparent.
#[derive(Clone)]
pub struct Frame {
    pub w: usize,
    pub h: usize,
    pub px: Vec<u32>,
}

impl Frame {
    fn new(w: usize, h: usize) -> Self {
        Frame { w, h, px: vec![0; w * h] }
    }
    #[inline]
    fn get(&self, x: i32, y: i32) -> u32 {
        if x < 0 || y < 0 || x as usize >= self.w || y as usize >= self.h {
            0
        } else {
            self.px[y as usize * self.w + x as usize]
        }
    }
    #[inline]
    fn set(&mut self, x: i32, y: i32, c: u32) {
        if x >= 0 && y >= 0 && (x as usize) < self.w && (y as usize) < self.h {
            self.px[y as usize * self.w + x as usize] = c;
        }
    }
}

/// Frames by key; poses that look the same share one frame to save memory.
struct FrameSet {
    list: Vec<Frame>,
    map: [u8; KEY_COUNT],
}

impl FrameSet {
    fn new() -> Self {
        FrameSet { list: Vec::new(), map: [0; KEY_COUNT] }
    }
    fn set(&mut self, k: Key, f: Frame) {
        // Feet must touch the ground; only bobbing frames are lifted on purpose.
        let f = if matches!(k, Key::Walk0 | Key::Walk2 | Key::Pad1 | Key::Run1) { f } else { trim_bottom(f) };
        self.map[k as usize] = self.list.len() as u8;
        self.list.push(f);
    }
    fn alias(&mut self, k: Key, src: Key) {
        self.map[k as usize] = self.map[src as usize];
    }
    fn get(&self, k: Key) -> &Frame {
        &self.list[self.map[k as usize] as usize]
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum Key {
    Stand = 0,
    Blink,
    Tail,
    Walk0,
    Walk1,
    Walk2,
    Walk3,
    Loaf,
    LoafBlink,
    Sleep,
    Happy,
    Alert,
    Air,
    Drag,
    Sit,
    SitBlink,
    Lie,
    LieBlink,
    Eat0,
    Eat1,
    Paw,
    Crouch,
    Climb0,
    Climb1,
    Yawn,
    Stretch,
    RubEyes,
    Wave0,
    Wave1,
    Sad,
    Angry,
    /// Curled up asleep (animals); lying asleep (people).
    Curl,
    CurlBreath,
    BellyUp,
    Shake0,
    Shake1,
    Lick,
    /// Seated typing, hands forward.
    Type0,
    Type1,
    /// Hand to mouth (eating with a spoon, drinking, yawning politely).
    Spoon,
    /// Both hands on the head (shampoo, scrubbing).
    Scrub0,
    Scrub1,
    ArmsUp,
    ArmsOut,
    Squat,
    /// Holding a gamepad with both hands.
    Pad0,
    Pad1,
    /// Barbell at shoulder height.
    Lift,
    /// Yoga tree pose.
    Tree,
    Tired,
    /// Combing the hair with one hand.
    Comb,
    /// Hand on hip, other hand up.
    Pose,
    /// Hands to the face, blushing.
    Shy,
    /// Crying: rubbing the eyes / sobbing.
    Cry0,
    Cry1,
    /// Bored: chin on the hands.
    ChinRest,
    /// Arm held up with a phone.
    Selfie,
    Nod,
    /// Head tilted (curious, looking in the mirror).
    Tilt,
    /// Sitting and swaying from side to side.
    SitSway0,
    SitSway1,
    /// Crawling low along the ground.
    Crawl0,
    Crawl1,
    /// Rolling over: the curled-up pose turned a quarter more on each step (drawn at render time).
    Roll0,
    Roll1,
    Roll2,
    Roll3,
    /// Peeing: a hind leg up (animals), squatting.
    Pee,
    /// A punch straight ahead.
    Punch,
    /// A kick (people: a leg up front, animals: hind legs back).
    Kick,
    /// One arm (or paw) raised toward the screen, holding out a giant hand. The raised arm is
    /// taken off the frame when it can be found: the giant arm leaves from the shoulder instead.
    Reach,
    /// Standing on one leg, the other held out toward the screen as a giant foot (taken off the
    /// frame like the reaching arm).
    Leg,
    /// Running flat out: stretched long, then legs gathered under the body.
    Run0,
    Run1,
    /// Sprawled flat on the ground, legs stretched out front and back.
    Sprawl,
    /// Up on the hind legs with the front paws held together (people: hands clasped, pleading).
    Beg,
    /// Seen from behind, standing and sitting. 3D figures show these by turning away.
    Back,
    BackSit,
    /// Seated and swinging the legs (on a swing, on the edge of a ledge), one step each.
    Dangle0,
    Dangle1,
    /// Halfway down into a sit (between `Stand` and `Sit`).
    SitDown,
    /// Relaxed sits on the floor: one knee drawn up with an arm resting on it, leaning back on
    /// the hands with the legs stretched out, and the legs folded to one side.
    SitKnee,
    SitBack,
    SitSide,
    /// Kneeling upright on both knees, shins flat behind (animals: a bow, chest down to the
    /// front paws). 3D figures turn side-on for it.
    Kneel,
}
pub const KEY_COUNT: usize = 85;
/// Ways of sitting the pet takes turns with (see `Pet::sit_style`).
pub const SIT_STYLES: [Key; 5] = [Key::Sit, Key::SitKnee, Key::SitBack, Key::SitSide, Key::Kneel];
/// Keys in pose sheets drawn before the running, sprawling and begging poses were added.
const OLD_KEY_COUNT: usize = 72;
pub const ROLL: [Key; 4] = [Key::Roll0, Key::Roll1, Key::Roll2, Key::Roll3];

impl Key {
    /// Quarter turns of a rolling key.
    pub fn roll(self) -> Option<usize> {
        ROLL.iter().position(|&k| k == self)
    }
}
pub const WALK: [Key; 4] = [Key::Walk0, Key::Walk1, Key::Walk2, Key::Walk3];
pub const RUN: [Key; 2] = [Key::Run0, Key::Run1];
pub const DANGLE: [Key; 2] = [Key::Dangle0, Key::Dangle1];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Glyph {
    Heart,
    Zed,
    Bang,
    Coin,
    Anger,
    Bubble,
    Drop,
    Fish,
    Sparkle,
    Note,
    Sweat,
    Question,
    Dots,
    Stink,
    Steam,
    Cup,
    Chopsticks,
    Bottle,
    Comb,
    Lipstick,
    Spray,
    Flash,
    Puff,
    Tear,
    /// Stars circling a dizzy head.
    Star,
    /// Sick splashing out.
    Puke,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Style {
    /// Pixel art: downscaled, reduced palette, dark outline.
    Pixel,
    /// Keeps the source image detail with soft edges.
    Detail,
}

/// Target on-screen height (px) for the 3 sizes.
pub const SIZE_PX: [usize; 3] = [72, 104, 150];
const CAT_SCALE: [usize; 3] = [3, 4, 6];

/// All pose frames are precomputed once (pixel-art cat, or transforms of a cut-out image),
/// so rendering only copies pixels.
pub struct Character {
    /// Distinct frames; several keys may share one (see `map`).
    frames: Vec<Frame>,
    map: [u8; KEY_COUNT],
    /// Screen px per frame px.
    pub scale: usize,
    /// Head position (for heart, Zzz, !) as a fraction of the Stand frame, facing right.
    head: (f32, f32),
    max_w: usize,
    max_h: usize,
    /// Particle size (screen px per dot).
    pub ps: usize,
    /// Eyes of the standing pose, screen px from the top center: (head center x, half eye gap, y).
    pub eyes: (f32, f32, f32),
    /// 3D figures: distinct sets of pose frames (one per rendered angle or imported view).
    /// Empty for flat art.
    turn: Vec<(Vec<Frame>, [u8; KEY_COUNT])>,
    /// Which entry of `turn` shows each of the `voxel::VIEWS` yaw steps.
    turn_map: [u8; voxel::VIEWS],
    /// Imported views lie down head-right in every view, so lying poses are mirrored to put the
    /// head on the side the figure faces.
    lie_mirrors: bool,
    /// Pose turned round for the rolling keys: curled up, or squatting for upright figures.
    roll: Key,
    /// Where the giant arm and leg leave the body in the `Reach` and `Leg` poses, as screen px
    /// (forward, up) from the feet, facing right. None when the limb was not found.
    pub reach_from: Option<(f32, f32)>,
    pub leg_from: Option<(f32, f32)>,
    /// Color of the sleeve and trouser leg where those limbs leave the body.
    pub reach_cloth: Option<u32>,
    pub leg_cloth: Option<u32>,
    /// Frames of the `Reach` and `Leg` poses before their raised limb was taken off.
    raw: [u8; 2],
    /// Standing height in screen px when grown up, before `for_stage` made it smaller.
    grown_h: Option<f32>,
}

impl Character {
    pub fn frame(&self, k: Key) -> &Frame {
        &self.frames[self.map[k as usize] as usize]
    }

    /// Tip of the raised hand in a pose, as screen px (forward, up) from the feet, facing right:
    /// the farthest forward pixel in the top three quarters of the frame.
    pub fn hand_tip(&self, k: Key) -> (f32, f32) {
        let f = self.frame(k);
        let mut tip = (f.w / 2, f.h / 2);
        for y in 0..f.h * 3 / 4 {
            for x in (tip.0..f.w).rev() {
                if f.px[y * f.w + x] >> 24 != 0 {
                    if x > tip.0 {
                        tip = (x, y);
                    }
                    break;
                }
            }
        }
        let s = self.scale as f32;
        ((tip.0 as f32 - f.w as f32 / 2.0) * s, (f.h - tip.1) as f32 * s)
    }

    /// A standing person's shoulder on the front side, as screen px (forward, up) from the feet:
    /// the edge of the body just under the neck, its narrowest row below the top of the head.
    pub fn shoulder(&self) -> (f32, f32) {
        let f = self.frame(Key::Stand);
        let solid = |x: usize, y: usize| f.px[y * f.w + x] >> 24 >= 0x80;
        let width = |y: usize| (0..f.w).filter(|&x| solid(x, y)).count();
        let top = (0..f.h).find(|&y| width(y) > 0).unwrap_or(0);
        let h = f.h - top;
        let neck = (top + h / 9..top + h / 2).min_by_key(|&y| width(y)).unwrap_or(top);
        let y = (neck + (h / 20).max(1)).min(f.h - 1);
        let edge = (0..f.w).rev().find(|&x| solid(x, y)).unwrap_or(f.w / 2);
        let s = self.scale as f32;
        // A little inside the edge, so the arm's thin end hides under the pet.
        let x = edge as f32 - f.w as f32 / 2.0 - f.w as f32 * 0.06;
        (x * s, (f.h - y) as f32 * s)
    }

    /// Mouth of an animal in pose `key` facing `dir` (-1 left, 1 right), turned `yaw`: px from
    /// its feet, right and up.
    pub fn muzzle(&self, key: Key, dir: f32, yaw: f32) -> (f32, f32) {
        let (f, _) = self.view_frame(key, self.view_of(yaw));
        let s = self.scale as f32;
        if self.turns() {
            return (yaw.cos() * f.w as f32 * 0.3 * s, f.h as f32 * 0.45 * s);
        }
        // Side on: the foremost pixel of the upper half is the nose.
        let nose = (0..f.h * 6 / 10).filter_map(|y| (0..f.w).rev().find(|&x| f.px[y * f.w + x] >> 24 != 0).map(|x| (x, y))).max_by_key(|&(x, y)| (x, y));
        let (x, y) = nose.unwrap_or((f.w / 2, f.h / 2));
        (dir * (x as f32 - f.w as f32 / 2.0 - f.w as f32 * 0.05) * s, (f.h - y) as f32 * s - f.h as f32 * 0.04 * s)
    }

    /// Body size (screen px) in the standing pose.
    pub fn body_px(&self) -> (f32, f32) {
        let f = self.frame(Key::Stand);
        ((f.w * self.scale) as f32, (f.h * self.scale) as f32)
    }

    /// Standing height in screen px of the grown-up figure, whatever its age now.
    pub fn grown_height(&self) -> f32 {
        self.grown_h.unwrap_or_else(|| self.body_px().1)
    }

    pub fn window_size(&self) -> (usize, usize) {
        let w = (self.max_w * self.scale).max(18 * self.ps) + 4 * self.ps;
        let h = self.max_h * self.scale + 14 * self.ps;
        (w, h)
    }

    /// The same figure at a stage of life: smaller while young, its colours faded once old.
    /// Chunky figures drop to a smaller whole-number scale so their pixels stay crisp, figures
    /// already drawn at one screen px per frame px have their frames shrunk instead.
    pub fn for_stage(mut self, stage: crate::life::Stage) -> Self {
        self.grown_h = Some(self.grown_height());
        self.reshape(stage);
        let fade = stage.fade();
        if fade > 0.0 {
            let lists = std::iter::once(&mut self.frames).chain(self.turn.iter_mut().map(|(l, _)| l));
            for f in lists.flatten() {
                for p in &mut f.px {
                    *p = faded(*p, fade);
                }
            }
        }
        let want = stage.size();
        if want >= 1.0 {
            return self;
        }
        let k = if self.scale >= 2 {
            let to = ((self.scale as f32 * want).round() as usize).clamp(1, self.scale - 1);
            let k = to as f32 / self.scale as f32;
            self.scale = to;
            k
        } else {
            let lists = std::iter::once(&mut self.frames).chain(self.turn.iter_mut().map(|(l, _)| l));
            for f in lists.flatten() {
                *f = shrunk(f, want);
            }
            self.max_w = std::iter::once(&self.frames).chain(self.turn.iter().map(|(l, _)| l)).flatten().map(|f| f.w).max().unwrap_or(1);
            self.max_h = std::iter::once(&self.frames).chain(self.turn.iter().map(|(l, _)| l)).flatten().map(|f| f.h).max().unwrap_or(1);
            self.room_to_roll();
            want
        };
        let at = |p: (f32, f32)| (p.0 * k, p.1 * k);
        self.eyes = (self.eyes.0 * k, self.eyes.1 * k, self.eyes.2 * k);
        self.reach_from = self.reach_from.map(at);
        self.leg_from = self.leg_from.map(at);
        self.ps = (self.body_px().1 as usize / 18).clamp(2, 5);
        self
    }

    /// Pixels of colour `from` painted `to` on the head of every upright frame (its top third),
    /// so clothes of the same colour further down keep theirs.
    pub fn swap_head_color(mut self, from: u32, to: u32) -> Self {
        let lists = std::iter::once(&mut self.frames).chain(self.turn.iter_mut().map(|(l, _)| l));
        for f in lists.flatten() {
            let Some((x0, y0, x1, y1)) = opaque_box(f) else { continue };
            if y1 - y0 <= x1 - x0 {
                continue;
            }
            let end = y0 + (y1 - y0) / 3;
            for p in &mut f.px[y0 * f.w..end * f.w] {
                if *p == from {
                    *p = to;
                }
            }
        }
        self
    }

    /// Bends every frame into the body of `stage` (see `Stage::shape`): a bigger head and shorter
    /// legs while young, a lowered head and a shorter frame once old. Works from the silhouette
    /// alone, so it fits any figure: built-in, photo, mod or 3D.
    fn reshape(&mut self, stage: crate::life::Stage) {
        let shape = stage.shape();
        if shape == crate::life::Stage::Adult.shape() {
            return;
        }
        let upright = self.roll == Key::Squat;
        let tall = |f: &Frame| opaque_box(f).map_or(0, |b| b.3 - b.1);
        let stand_h = tall(self.frame(Key::Stand));
        let stand_before = self.frame(Key::Stand).h;
        // Which way the head points in each set of frames: flat art and side views by their
        // silhouette, front and back views of a 3D figure straight up.
        let side_of = |entry: usize, map: &[u8; voxel::VIEWS]| -> Option<f32> {
            let v = map.iter().position(|&e| e as usize == entry)?;
            let c = voxel::view_yaw(v).cos();
            (c.abs() > 0.4).then_some(c.signum())
        };
        if self.turn.is_empty() {
            for f in &mut self.frames {
                *f = reshaped(f, upright, None, stand_h, shape);
            }
        } else {
            let map = self.turn_map;
            for (i, (list, _)) in self.turn.iter_mut().enumerate() {
                let side = side_of(i, &map).unwrap_or(0.0);
                for f in list.iter_mut() {
                    *f = reshaped(f, upright, Some(side), stand_h, shape);
                }
            }
            self.frames = self.turn[0].0.clone();
        }
        let all = || std::iter::once(&self.frames).chain(self.turn.iter().map(|(l, _)| l)).flatten();
        self.max_w = all().map(|f| f.w).max().unwrap_or(1);
        self.max_h = all().map(|f| f.h).max().unwrap_or(1);
        self.room_to_roll();
        let s = self.scale as f32;
        let e = eye_spot(self.frame(Key::Stand));
        self.eyes = (e.0 * s, e.1 * s, e.2 * s);
        let k = self.frame(Key::Stand).h as f32 / stand_before.max(1) as f32;
        let lower = |p: (f32, f32)| (p.0, p.1 * k);
        self.reach_from = self.reach_from.map(lower);
        self.leg_from = self.leg_from.map(lower);
    }

    fn finish(set: FrameSet, scale: usize, head: (f32, f32)) -> Self {
        let FrameSet { list: mut frames, mut map } = set;
        let raw = [map[Key::Reach as usize], map[Key::Leg as usize]];
        let (reach, leg) = strip_limbs(&mut frames, &mut map);
        let s = scale as f32;
        let screen = |p: Option<((f32, f32), u32)>| p.map(|((x, y), _)| (x * s, y * s));
        let cloth = |p: Option<((f32, f32), u32)>| p.and_then(|(_, c)| (c != 0).then_some(c));
        let max_w = frames.iter().map(|f| f.w).max().unwrap_or(1);
        let max_h = frames.iter().map(|f| f.h).max().unwrap_or(1);
        let body_h = frames[map[Key::Stand as usize] as usize].h * scale;
        let ps = (body_h / 18).clamp(2, 5);
        let e = eye_spot(&frames[map[Key::Stand as usize] as usize]);
        let s = scale as f32;
        let st = &frames[map[Key::Stand as usize] as usize];
        let roll = if st.h as f32 > st.w as f32 * 1.3 { Key::Squat } else { Key::Curl };
        let mut c = Character { frames, map, scale, head, max_w, max_h, ps, eyes: (e.0 * s, e.1 * s, e.2 * s), turn: Vec::new(), turn_map: [0; voxel::VIEWS], lie_mirrors: false, roll, reach_from: screen(reach), leg_from: screen(leg), reach_cloth: cloth(reach), leg_cloth: cloth(leg), raw, grown_h: None };
        c.room_to_roll();
        c
    }

    /// The window must fit the rolling pose standing on its end.
    fn room_to_roll(&mut self) {
        let k = self.roll as usize;
        let mut need = self.frames[self.map[k] as usize].w;
        for (list, map) in &self.turn {
            need = need.max(list[map[k] as usize].w);
        }
        self.max_h = self.max_h.max(need);
    }

    /// A voxel figure: every distinct pose rendered once per view at startup.
    fn voxel(model: &voxel::Model, pose: fn(Key) -> voxel::Pose, scale: usize, head: (f32, f32)) -> Self {
        let keys: Vec<Key> = (0..KEY_COUNT as u8).map(|i| unsafe { std::mem::transmute::<u8, Key>(i) }).collect();
        let poses: Vec<voxel::Pose> = keys.iter().map(|&k| pose(k)).collect();
        let first: Vec<usize> = (0..KEY_COUNT).map(|i| poses.iter().position(|p| *p == poses[i]).unwrap_or(i)).collect();
        let mut turn = Vec::with_capacity(voxel::VIEWS);
        for v in 0..voxel::VIEWS {
            let yaw = voxel::view_yaw(v);
            let mut fs = FrameSet::new();
            for (i, &k) in keys.iter().enumerate() {
                if first[i] != i {
                    fs.alias(k, keys[first[i]]);
                    continue;
                }
                let shot = model.render(&poses[i], yaw);
                fs.set(k, Frame { w: shot.w, h: shot.h, px: shot.px });
            }
            turn.push((fs.list, fs.map));
        }
        // `finish` strips the first view; the others are stripped here.
        for (list, map) in turn.iter_mut().skip(1) {
            strip_limbs(list, map);
        }
        let (frames, map) = turn[0].clone();
        let mut c = Character::finish(FrameSet { list: frames, map }, scale, head);
        turn[0] = (c.frames.clone(), c.map);
        c.max_w = turn.iter().flat_map(|v| v.0.iter()).map(|f| f.w).max().unwrap_or(1);
        c.max_h = turn.iter().flat_map(|v| v.0.iter()).map(|f| f.h).max().unwrap_or(1);
        c.turn = turn;
        c.turn_map = std::array::from_fn(|i| i as u8);
        c.room_to_roll();
        c
    }

    /// A photo character that turns: built from imported views, either 4 (front, right, back,
    /// left) or 8 (front, front-right, right, back-right, back, back-left, left, front-left).
    pub fn from_views(views: &[RgbaImage], style: Style, size: usize) -> Self {
        let chars: Vec<Character> = views.iter().map(|v| Character::from_cutout(v, style, size)).collect();
        let limbs: Vec<_> = chars.iter().map(|c| (c.reach_from, c.leg_from, c.reach_cloth, c.leg_cloth)).collect();
        // Yaw (degrees) each view shows: 0 faces right, 90 faces the viewer, 180 left, 270 away.
        let yaws: &[f32] = if chars.len() >= 8 { &[90.0, 45.0, 0.0, 315.0, 270.0, 225.0, 180.0, 135.0] } else { &[90.0, 0.0, 270.0, 180.0] };
        let turn_map = std::array::from_fn(|v| {
            let a = v as f32 * 360.0 / voxel::VIEWS as f32;
            let d = |y: f32| ((a - y).rem_euclid(360.0)).min((y - a).rem_euclid(360.0));
            (0..chars.len()).min_by(|&i, &j| d(yaws[i]).total_cmp(&d(yaws[j]))).unwrap_or(0) as u8
        });
        let mut it = chars.into_iter();
        let mut base = it.next().expect("at least one view");
        let mut turn = vec![(std::mem::take(&mut base.frames), base.map)];
        for c in it {
            turn.push((c.frames, c.map));
        }
        // Metrics (size, eyes, head) come from the right-side view when there is one.
        let side = yaws.iter().position(|y| *y == 0.0).unwrap_or(0).min(turn.len() - 1);
        base.frames = turn[side].0.clone();
        base.map = turn[side].1;
        (base.reach_from, base.leg_from, base.reach_cloth, base.leg_cloth) = limbs[side];
        base.max_w = turn.iter().flat_map(|v| v.0.iter()).map(|f| f.w).max().unwrap_or(1);
        base.max_h = turn.iter().flat_map(|v| v.0.iter()).map(|f| f.h).max().unwrap_or(1);
        base.turn = turn;
        base.turn_map = turn_map;
        base.lie_mirrors = true;
        base.room_to_roll();
        base
    }

    /// Big picture of a 3D cat (`look` None) or person in a three-quarter view, scaled so every
    /// one of `keys` fits the box; renders only those poses (cheap enough for live previews).
    pub fn preview_3d(look: Option<&Look>, sp: voxel::Species, wear: Wear, keys: &[Key], box_w: usize, box_h: usize) -> Vec<(usize, usize, Vec<u32>)> {
        let (model, pose): (voxel::Model, fn(Key) -> voxel::Pose) = match look {
            Some(l) => (voxel::person_model(l), voxel::person_pose),
            None => (sp.model(wear), sp.pose()),
        };
        let yaw = voxel::view_yaw(2);
        let shots: Vec<Frame> = keys
            .iter()
            .map(|&k| {
                let s = model.render(&pose(k), yaw);
                Frame { w: s.w, h: s.h, px: s.px }
            })
            .collect();
        let refs: Vec<&Frame> = shots.iter().collect();
        enlarge(&refs, box_w, box_h)
    }

    /// Big crisp pictures of poses, all at the same whole-number scale that fits the box.
    pub fn pictures(&self, keys: &[Key], box_w: usize, box_h: usize) -> Vec<(usize, usize, Vec<u32>)> {
        let frames: Vec<&Frame> = keys.iter().map(|&k| self.shown(k)).collect();
        enlarge(&frames, box_w, box_h)
    }

    /// Flat 2D version of a voxel animal: a level side view that is mirrored to turn.
    /// The pixel-art cat when it wears nothing; dressed up it uses the flat voxel cat.
    pub fn animal_2d(sp: voxel::Species, size: usize, wear: Wear) -> Self {
        if sp == voxel::Species::Cat && !wear.dressed() {
            let mut c = Character::cat(size);
            c.recolor_cat(wear.coat);
            return c;
        }
        Character::animal_voxel(sp, size, wear)
    }

    /// A flat animal rendered from its voxel model, the plain pixel-art cat included.
    fn animal_voxel(sp: voxel::Species, size: usize, wear: Wear) -> Self {
        Character::flat_voxel(&sp.model(wear), sp.pose(), CAT_SCALE[size.min(2)] + sp.zoom(), sp.head())
    }

    /// Walking bones of an animal, or of a person (`sp` None).
    pub fn skeleton(sp: Option<voxel::Species>, size: usize, three_d: bool) -> Self {
        let (model, pose, scale, head): (voxel::Model, fn(Key) -> voxel::Pose, usize, (f32, f32)) = match sp {
            Some(sp) => (sp.model(Wear::default()).skeleton(false), sp.pose(), CAT_SCALE[size.min(2)] + sp.zoom(), sp.head()),
            None => {
                let bald = Look { hair: 0, hat: 0, glasses: false, accessory: 0, ..Look::for_gender(false) };
                (voxel::person_model(&bald).skeleton(true), voxel::person_pose, (SIZE_PX[size.min(2)] as f32 / 29.0).round().max(1.0) as usize, (0.5, 0.0))
            }
        };
        if three_d { Character::voxel(&model, pose, scale, head) } else { Character::flat_voxel(&model, pose, scale, head) }
    }

    fn flat_voxel(model: &voxel::Model, pose: fn(Key) -> voxel::Pose, scale: usize, head: (f32, f32)) -> Self {
        let mut fs = FrameSet::new();
        let mut done: Vec<(voxel::Pose, f32, Key)> = Vec::new();
        for i in 0..KEY_COUNT as u8 {
            let k: Key = unsafe { std::mem::transmute(i) };
            let p = pose(k);
            let yaw = if matches!(k, Key::Back | Key::BackSit) { -std::f32::consts::FRAC_PI_2 } else { 0.0 };
            if let Some(&(_, _, src)) = done.iter().find(|(q, y, _)| *q == p && *y == yaw) {
                fs.alias(k, src);
                continue;
            }
            let shot = model.render_at(&p, yaw, 0.0);
            fs.set(k, Frame { w: shot.w, h: shot.h, px: shot.px });
            done.push((p, yaw, k));
        }
        Character::finish(fs, scale, head)
    }

    /// The pixel-art cat in another fur colour (same coats as `voxel::coats`).
    fn recolor_cat(&mut self, coat: u8) {
        let (o, st, w) = (palette(b'O'), palette(b'o'), palette(b'W'));
        let to = |c: u8| palette(c);
        let swap = match coat {
            1 => Some((to(b'G'), to(b'g'), w)),
            2 => Some((to(b'g'), to(b'j'), to(b'g'))),
            3 => Some((to(b'H'), to(b'k'), to(b'H'))),
            5 => Some((w, to(b'w'), w)),
            6 => Some((to(b'd'), to(b'h'), to(b'w'))),
            _ => None,
        };
        for f in &mut self.frames {
            for (i, px) in f.px.iter_mut().enumerate() {
                if *px != o && *px != st && *px != w {
                    continue;
                }
                *px = match (coat, swap) {
                    (4, _) => {
                        // Calico patches in 3x3 dot cells.
                        let (x, y) = ((i % f.w) / 3, (i / f.w) / 3);
                        match hash2(x, y) % 4 {
                            0 => o,
                            1 => to(b'j'),
                            _ => w,
                        }
                    }
                    (_, Some((a, b, c))) => {
                        if *px == o {
                            a
                        } else if *px == st {
                            b
                        } else {
                            c
                        }
                    }
                    _ => *px,
                };
            }
        }
    }

    /// The frame of pose `k` as it was drawn, a raised limb still on.
    fn drawn(&self, k: Key) -> &Frame {
        let i = match k {
            Key::Reach => self.raw[0],
            Key::Leg => self.raw[1],
            _ => self.map[k as usize],
        };
        &self.frames[i as usize]
    }

    /// Every pose of a flat figure in one picture laid out as `SHEET_ROWS` (one movement per
    /// row, its label cells left empty), at one pixel per pixel of its art, each standing on the
    /// bottom of its cell, centered. None for 3D figures.
    pub fn sheet(&self) -> Option<RgbaImage> {
        if self.turns() {
            return None;
        }
        let keys = all_keys();
        let cw = keys.iter().map(|&k| self.drawn(k).w).max().unwrap_or(1) + 4;
        let ch = keys.iter().map(|&k| self.drawn(k).h).max().unwrap_or(1) + 4;
        let (cols, rows) = SheetLayout::Rows.size();
        let mut img = RgbaImage::new((cw * cols) as u32, (ch * rows) as u32);
        for &k in &keys {
            let f = self.drawn(k);
            let (col, row) = SheetLayout::Rows.cell(k).expect("every pose has a row");
            let (x0, y0) = (col * cw + (cw - f.w) / 2, row * ch + ch - f.h);
            for y in 0..f.h {
                for x in 0..f.w {
                    img.put_pixel((x0 + x) as u32, (y0 + y) as u32, image::Rgba(crate::mods::art::unpremultiply(f.px[y * f.w + x])));
                }
            }
        }
        Some(img)
    }

    /// The same figure with its poses taken from a picture laid out like `sheet`: an empty cell
    /// keeps the pose as it was. 3D figures are left as they are.
    pub fn with_sheet(self, img: &RgbaImage) -> Self {
        if self.turns() {
            return self;
        }
        let layout = SheetLayout::of(img.width(), img.height());
        let (cols, rows) = layout.size();
        let (cw, ch) = (img.width() as usize / cols, img.height() as usize / rows);
        if cw == 0 || ch == 0 {
            return self;
        }
        let mut fs = FrameSet::new();
        let mut seen: Vec<(Key, Frame)> = Vec::new();
        for k in all_keys() {
            let Some((col, row)) = layout.cell(k) else {
                fs.set(k, self.drawn(k).clone());
                continue;
            };
            let (cx, cy) = (col * cw, row * ch);
            let cell = Frame { w: cw, h: ch, px: (0..cw * ch).map(|j| crate::mods::art::premultiply(img.get_pixel((cx + j % cw) as u32, (cy + j / cw) as u32).0)).collect() };
            let f = trim_sides(cell).unwrap_or_else(|| self.drawn(k).clone());
            if let Some((src, _)) = seen.iter().find(|(_, g)| g.w == f.w && g.h == f.h && g.px == f.px) {
                fs.alias(k, *src);
                continue;
            }
            seen.push((k, f.clone()));
            fs.set(k, f);
        }
        Character::finish(fs, self.scale, self.head)
    }

    /// A flat animal drawn from a pose sheet laid out like its `sheet()`, wearing the hat,
    /// glasses and neckwear of `wear` over it.
    pub fn animal_with_sheet(sp: voxel::Species, size: usize, wear: Wear, sheet: &RgbaImage) -> Self {
        let plain = Wear { coat: wear.coat, ..Wear::default() };
        let base = Character::animal_2d(sp, size, plain);
        if !wear.dressed() {
            return base.with_sheet(sheet);
        }
        base.with_sheet(&dress_sheet(sheet, &Character::animal_voxel(sp, 1, plain), &Character::animal_voxel(sp, 1, wear)))
    }

    /// The pixel person drawn from a pose sheet laid out like `man.png` or `woman.png`, wearing
    /// the hat, glasses and accessory of `look` over it. Hair and clothes are the sheet's own.
    pub fn person_with_sheet(size: usize, look: &Look, sheet: &RgbaImage) -> Self {
        let plain = Look::for_gender(look.female);
        let worn = Look { hat: look.hat, glasses: look.glasses, accessory: look.accessory, ..plain };
        let base = Character::person(size, &plain);
        if worn == plain {
            return base.with_sheet(sheet);
        }
        base.with_sheet(&dress_sheet(sheet, &Character::person(1, &plain), &Character::person(1, &worn)))
    }

    /// The figure turns in 3D (otherwise it can only be mirrored).
    pub fn turns(&self) -> bool {
        !self.turn.is_empty()
    }

    /// The trousers' color of a standing person: the most common color inside the figure
    /// between the hips and the shoes.
    pub fn pants_color(&self) -> Option<u32> {
        self.band_color(66, 86, None)
    }

    /// The shirt's color of a standing person: the most common color across its chest that is
    /// not its skin (an arm may hang in front, seen from the side).
    pub fn shirt_color(&self) -> Option<u32> {
        let skin = self.band_color(16, 26, None);
        self.band_color(36, 56, skin)
    }

    /// The most common color inside the standing figure, between `lo` and `hi` percent of its
    /// height from the top, leaving out colors near `avoid`.
    fn band_color(&self, lo: usize, hi: usize, avoid: Option<u32>) -> Option<u32> {
        // A turning figure is read face on, its arms at its sides.
        let f = if self.turns() { self.view_frame(Key::Stand, (voxel::VIEWS / 4) as u8).0 } else { self.frame(Key::Stand) };
        let near = |c: u32| {
            avoid.is_some_and(|a| {
                let d = |s: u32| ((c >> s) & 255).abs_diff((a >> s) & 255);
                d(16) + d(8) + d(0) < 60
            })
        };
        let rows: Vec<usize> = (0..f.h).filter(|&y| (0..f.w).any(|x| f.px[y * f.w + x] >> 24 != 0)).collect();
        let (top, bottom) = (*rows.first()?, *rows.last()?);
        let h = bottom - top;
        let opaque = |x: usize, y: usize| f.px[y * f.w + x] >> 24 == 0xFF;
        let mut count: std::collections::HashMap<u32, usize> = std::collections::HashMap::new();
        // The middle of the figure: no arms or hair at its sides.
        let cols: Vec<usize> = (0..f.w).filter(|&x| (0..f.h).any(|y| f.px[y * f.w + x] >> 24 != 0)).collect();
        let (l, r) = (*cols.first()?, *cols.last()?);
        let (l, r) = ((l + (r - l) / 4).max(1), (r - (r - l) / 4).min(f.w.saturating_sub(2)));
        for y in top + h * lo / 100..=top + h * hi / 100 {
            for x in l..=r {
                if opaque(x, y) && opaque(x - 1, y) && opaque(x + 1, y) && !near(f.px[y * f.w + x]) {
                    *count.entry(f.px[y * f.w + x] | 0xFF00_0000).or_default() += 1;
                }
            }
        }
        count.into_iter().max_by_key(|&(c, n)| (n, c)).map(|(c, _)| c)
    }

    /// View index for a yaw (0 = facing right, PI = facing left, PI/2 = facing the viewer).
    /// Flat art has two views: 0 and 1 (mirrored).
    pub fn view_of(&self, yaw: f32) -> u8 {
        if self.turns() { voxel::view_of(yaw) as u8 } else { (yaw.cos() < 0.0) as u8 }
    }

    fn view_frame(&self, k: Key, view: u8) -> (&Frame, bool) {
        if self.turns() {
            let (list, map) = &self.turn[self.turn_map[view as usize % voxel::VIEWS] as usize];
            (&list[map[k as usize] as usize], false)
        } else {
            (self.frame(k), view == 1)
        }
    }

    /// The frame shown in pictures (menus, setup preview, tray): a three-quarter view for 3D figures.
    fn shown(&self, k: Key) -> &Frame {
        self.view_frame(k, if self.turns() { 2 } else { 0 }).0
    }

    /// Draws one full frame into the window buffer (feet at bottom center).
    /// `dirt`: 0 clean .. 3 ragged (stains, darker tint, torn edges, patches).
    #[allow(clippy::too_many_arguments)]
    pub fn compose(&self, out: &mut [u32], ow: usize, oh: usize, key: Key, view: u8, parts: &[(Glyph, i32, i32)], dirt: u8) {
        out.fill(0);
        let turn = key.roll().unwrap_or(0);
        let key = if turn > 0 || key == Key::Roll0 { self.roll } else { key };
        let (f, flip) = self.view_frame(key, view);
        let flip = flip || (self.turns() && voxel::view_yaw(view as usize).cos() < -0.01);
        // Rolls forward: clockwise when facing right.
        let turn = if flip { (4 - turn) % 4 } else { turn };
        let (rw, rh) = if turn % 2 == 1 { (f.h, f.w) } else { (f.w, f.h) };
        let lying = matches!(key, Key::Sleep | Key::Curl | Key::CurlBreath);
        let mirror = flip && (!self.turns() || (self.lie_mirrors && lying));
        let s = self.scale;
        let fx0 = (ow as i32 - (rw * s) as i32) / 2;
        let fy0 = oh as i32 - (rh * s) as i32;
        for y in 0..f.h {
            for x in 0..f.w {
                let mut c = f.px[y * f.w + x];
                if c == 0 {
                    continue;
                }
                if dirt > 0 {
                    c = dirty(f, x, y, c, dirt);
                    if c == 0 {
                        continue;
                    }
                }
                let dx = if mirror { f.w - 1 - x } else { x };
                let (dx, dy) = match turn {
                    1 => (f.h - 1 - y, dx),
                    2 => (f.w - 1 - dx, f.h - 1 - y),
                    3 => (y, f.w - 1 - dx),
                    _ => (dx, y),
                };
                let bx = fx0 + (dx * s) as i32;
                let by = fy0 + (dy * s) as i32;
                for yy in 0..s as i32 {
                    let py = by + yy;
                    if py < 0 || py >= oh as i32 {
                        continue;
                    }
                    let row = py as usize * ow;
                    for xx in 0..s as i32 {
                        let px = bx + xx;
                        if px >= 0 && (px as usize) < ow {
                            out[row + px as usize] = c;
                        }
                    }
                }
            }
        }
        if parts.is_empty() {
            return;
        }
        // Particles are anchored to the Stand frame's head so they don't jump when the pose changes.
        let st = self.frame(Key::Stand);
        let (sw, sh) = ((st.w * s) as f32, (st.h * s) as f32);
        let dir = if flip { -1.0 } else { 1.0 };
        let ax = ow as f32 / 2.0 + (self.head.0 - 0.5) * sw * dir;
        let ay = oh as f32 - (1.0 - self.head.1) * sh;
        let ps = self.ps as i32;
        // Held things follow the hand down when the pose is lower than standing (seated).
        let drop = (sh - (rh * s) as f32).max(0.0) as i32;
        for &(g, gx, gy) in parts {
            let dy = if matches!(g, Glyph::Comb | Glyph::Cup | Glyph::Lipstick) { drop } else { 0 };
            blit_rows(out, ow, oh, glyph(g), ax as i32 + gx * ps, ay as i32 + gy * ps + dy, ps);
        }
    }

    /// Fits a pose into a box x box px area (bubble icon).
    pub fn mini(&self, key: Key, boxpx: usize) -> (usize, usize, Vec<u32>) {
        let f = self.shown(key);
        let k = (boxpx as f32 / f.w.max(f.h) as f32).min(4.0);
        let (w, h) = (((f.w as f32 * k) as usize).max(1), ((f.h as f32 * k) as usize).max(1));
        let mut px = vec![0u32; w * h];
        for y in 0..h {
            for x in 0..w {
                px[y * w + x] = f.get((x as f32 / k) as i32, (y as f32 / k) as i32);
            }
        }
        (w, h, px)
    }

    /// 32x32 image for the tray icon.
    pub fn icon_pixels(&self) -> Vec<u32> {
        let f = self.shown(Key::Stand);
        let mut out = vec![0u32; 32 * 32];
        let k = 30.0 / f.w.max(f.h) as f32;
        let (w, h) = ((f.w as f32 * k) as i32, (f.h as f32 * k) as i32);
        let (x0, y0) = ((32 - w) / 2, (32 - h) / 2);
        for y in 0..h {
            for x in 0..w {
                let c = f.get((x as f32 / k) as i32, (y as f32 / k) as i32);
                out[((y0 + y) * 32 + x0 + x) as usize] = c;
            }
        }
        out
    }
}

/// Scales frames up by the largest whole number at which all of them fit the box.
fn enlarge(frames: &[&Frame], box_w: usize, box_h: usize) -> Vec<(usize, usize, Vec<u32>)> {
    let k = frames.iter().map(|f| (box_w / f.w).min(box_h / f.h)).min().unwrap_or(1).max(1);
    frames
        .iter()
        .map(|f| {
            let (w, h) = (f.w * k, f.h * k);
            let mut px = vec![0u32; w * h];
            for y in 0..h {
                for x in 0..w {
                    px[y * w + x] = f.px[(y / k) * f.w + x / k];
                }
            }
            (w, h, px)
        })
        .collect()
}

/// Stable per-pixel hash so stains stay in place between frames.
fn hash2(x: usize, y: usize) -> u32 {
    let mut h = (x as u32).wrapping_mul(0x9E37_79B1) ^ (y as u32).wrapping_mul(0x85EB_CA77);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^ (h >> 12)
}

fn dirty(f: &Frame, x: usize, y: usize, c: u32, level: u8) -> u32 {
    // Only opaque pixels get stains; soft edges of photo characters stay untouched.
    if c >> 24 != 0xFF {
        return c;
    }
    let h = hash2(x, y);
    let edge = [(1, 0), (-1, 0), (0, 1), (0, -1)]
        .iter()
        .any(|(dx, dy)| f.get(x as i32 + dx, y as i32 + dy) == 0);
    if level >= 3 {
        if edge && h % 5 == 0 {
            return 0;
        }
        if h % 31 < 2 {
            return 0xFF7A_6A55;
        }
    }
    if h % 19 == 0 || (level >= 2 && h % 11 == 0) {
        return if h % 2 == 0 { 0xFF6B_4A2B } else { 0xFF4A_3520 };
    }
    if level >= 3 {
        let k = |s: u32| (((c >> s) & 0xFF) * 3 / 4) << s;
        return 0xFF00_0000 | k(16) | k(8) | k(0);
    }
    c
}

/// Draws string-map pixel art, each dot = ps x ps px, top-left at (ox, oy).
pub fn blit_rows(out: &mut [u32], ow: usize, oh: usize, rows: &[&str], ox: i32, oy: i32, ps: i32) {
    for (ry, row) in rows.iter().enumerate() {
        for (rx, ch) in row.bytes().enumerate() {
            let c = palette(ch);
            if c == 0 {
                continue;
            }
            for yy in 0..ps {
                let py = oy + ry as i32 * ps + yy;
                if py < 0 || py >= oh as i32 {
                    continue;
                }
                for xx in 0..ps {
                    let px = ox + rx as i32 * ps + xx;
                    if px >= 0 && (px as usize) < ow {
                        out[py as usize * ow + px as usize] = c;
                    }
                }
            }
        }
    }
}

pub fn rows_size(rows: &[&str]) -> (usize, usize) {
    (rows.iter().map(|r| r.len()).max().unwrap_or(0), rows.len())
}

pub fn palette(ch: u8) -> u32 {
    match ch {
        b'K' | b'E' => 0xFF2B_2233,
        b'O' => 0xFFF4_A259,
        b'o' => 0xFFD9_803A,
        b'W' => 0xFFFF_F3E3,
        b'P' => 0xFFFF_8FAB,
        b'H' => 0xFFFF_FFFF,
        b'R' => 0xFFFF_4D6D,
        b'B' => 0xFF5A_A9E6,
        b'Y' => 0xFFFF_B703,
        b'b' => 0xFF8B_5A2B,
        b'U' => 0xFF4A_7BD0,
        b'S' => 0xFF20_3040,
        b'L' => 0xFF7C_E38B,
        b'G' => 0xFF9A_A0A6,
        b'M' => 0xFFFF_7EB6,
        b'm' => 0xFFD9_4F8C,
        b'F' => 0xFFF1_C27D,
        b'h' => 0xFF4A_2C1A,
        b'j' => 0xFF23_1C1C,
        b'e' => 0xFFB3_4A2A,
        // House gecko: skin, belly, speckles.
        b'z' => 0xFFD8_BC98,
        b'Z' => 0xFFF0_E0C8,
        b'T' => 0xFFAE_9070,
        b'd' => 0xFF5C_3A1E,
        b'w' => 0xFFC8_9A5E,
        b'g' => 0xFF4A_4F55,
        b'k' => 0xFFCD_D2D8,
        b'n' => 0xFFFF_E08A,
        b'v' => 0xFF8E_6BD9,
        b'r' => 0xFFB8_323F,
        b'l' => 0xFF3F_9E52,
        b'y' => 0xFFE8_C25A,
        b'p' => 0xFFE6_ECFF,
        b'q' => 0xFF8A_7F6A,
        b'u' => 0xFF9A_D8FF,
        b't' => 0xFF2E_B8A6,
        // Translucent colors are premultiplied: shower curtain, curtain fold, water, foam, soft shadow.
        b'c' => 0xB4A4_ACB4,
        b'x' => 0xD8A1_B5C8,
        b'a' => 0xA045_7797,
        b'i' => 0xE0E0_E0E0,
        b's' => 0x4000_0000,
        _ => 0,
    }
}

/// Glyph pixel rows, relative to the top-left corner.
/// Small things the pet holds in a hand by its head, and the pose whose hand holds each.
pub fn holds(key: Key, g: Glyph) -> bool {
    match g {
        Glyph::Comb => key == Key::Comb,
        Glyph::Cup | Glyph::Lipstick => key == Key::Spoon,
        _ => true,
    }
}

fn glyph(g: Glyph) -> &'static [&'static str] {
    match g {
        Glyph::Heart => &[".KK.KK.", "KRRKRRK", "KRRRRRK", ".KRRRK.", "..KRK..", "...K..."],
        Glyph::Zed => &["BBBB", "..B.", ".B..", "BBBB"],
        Glyph::Bang => &[".K.", "KYK", "KYK", "KYK", ".K.", "KYK", ".K."],
        Glyph::Coin => &[".KKK.", "KYYYK", "KYHYK", "KYYYK", ".KKK."],
        Glyph::Anger => &[".R.R.", "RR.RR", ".....", "RR.RR", ".R.R."],
        Glyph::Bubble => &[".BB.", "BH.B", "B..B", ".BB."],
        Glyph::Drop => &[".B.", "BBB", ".B."],
        Glyph::Fish => &["..KKK.K", ".KUUUKK", "KUHUUUK", ".KUUUKK", "..KKK.K"],
        Glyph::Sparkle => &["..Y..", "..Y..", "YYHYY", "..Y..", "..Y.."],
        Glyph::Note => &["...UU", "...U.U", "...U..", ".UUU..", "UUUU..", ".UU..."],
        Glyph::Sweat => &[".B.", ".B.", "BHB", "BBB", ".B."],
        Glyph::Question => &[".KKK.", "K...K", "...K.", "..K..", "..K..", ".....", "..K.."],
        Glyph::Dots => &["K.K.K"],
        Glyph::Stink => &[".l..l", "l..l.", ".l..l", "..l..", ".l..l", "l..l."],
        Glyph::Steam => &["..k", ".k.", "k..", ".k.", "..k"],
        Glyph::Cup => &["KKKK..", "KrrKK.", "KrrK.K", "KrrKK.", ".KK..."],
        Glyph::Chopsticks => &["y.....", ".y.y..", "..y.y.", "...y.y"],
        Glyph::Bottle => &[".K.", "KBK", "KHK", "KBK", "KKK"],
        Glyph::Comb => &["kkkkkk", "k.k.k."],
        Glyph::Lipstick => &[".R", "RR", "KK", "GG", "GG"],
        Glyph::Spray => &["k.k..", ".k.KK", "k.KMM", "..KMM"],
        Glyph::Flash => &["Y.Y.Y", ".HHH.", "YHHHY", ".HHH.", "Y.Y.Y"],
        Glyph::Puff => &[".pp.", "pHHp", "pHHp", ".pp."],
        Glyph::Tear => &["B", "B"],
        Glyph::Star => &["..Y..", ".YnY.", "YnnnY", ".YnY.", "..Y.."],
        Glyph::Puke => &[".ll.", "lnll", "llnl", ".ll."],
    }
}

// Default cat: 24x17 pixel art, facing right.

const CAT_W: usize = 24;
const CAT_BASE: [&str; 17] = [
    "........................",
    "........................",
    "................K.....K.",
    "...............KPK...KPK",
    "...............KOOKKKOOK",
    ".KK............KOOOOOOOK",
    "KOK............KOEOOOEOK",
    "KOK..KKKKKKKKKKKOEOOOEOK",
    "KOK.KOOoOOoOOoOKOWWPWWOK",
    "..KKOOoOOoOOoOOOKWWWWWK.",
    "...KOOOWWWWWWOOOOKKKKK..",
    "...KOOWWWWWWWWOOOK......",
    "...KOOOWWWWWWOOOOK......",
    "...KOOKKKKKKKKOOOK......",
    "...KOOK......KOOOK......",
    "...KWWK......KWWWK......",
    "...KKKK......KKKKK......",
];

/// Cat clinging to a wall on its right: head up, belly and paws against the wall, front paw reaching up.
const CAT_CLIMB_A: [&str; 23] = [
    "....K.....K.....",
    "...KPK...KPK.KK.",
    "...KOOKKKOOKKWWK",
    "...KOOOOOOOKKOWK",
    "...KOEOOOEOK.KOK",
    "...KOEOOOEOKKOOK",
    "...KOWWPWWOKOOK.",
    "....KWWWWWKOOK..",
    "....KOOOOOOOOK..",
    "...KOoOOOOOWWK..",
    "...KOOoOOOOWWK..",
    "...KOoOOOOOWWK..",
    "...KOOoOOOOWWK..",
    "...KOoOOOOOWWK..",
    "...KOOoOOOOOOKK.",
    "...KOoOOOOOOOOWK",
    "...KOOOOOOOKKOWK",
    "..KKOOOOOOK..KKK",
    ".KOKKKKKKKK.....",
    ".KOK............",
    ".KOK............",
    "..KOK...........",
    "...KK...........",
];

/// Second climbing step: front paw pulled in, hind paw stepping up.
const CAT_CLIMB_B: [&str; 23] = [
    "....K.....K.....",
    "...KPK...KPK....",
    "...KOOKKKOOK....",
    "...KOOOOOOOK.KK.",
    "...KOEOOOEOKKWWK",
    "...KOEOOOEOKKOWK",
    "...KOWWPWWOKKOOK",
    "....KWWWWWKOOK..",
    "....KOOOOOOOOK..",
    "...KOoOOOOOWWK..",
    "...KOOoOOOOWWK..",
    "...KOoOOOOOWWKK.",
    "...KOOoOOOOOOOWK",
    "...KOoOOOOOOKOWK",
    "...KOOoOOOOOKKKK",
    "...KOoOOOOOOK...",
    "...KOOOOOOOOK...",
    "..KKOOOOOOOK....",
    ".KOKKKKKKKK.....",
    "..KOK...........",
    "..KOK...........",
    "...KOK..........",
    "....KK..........",
];

#[derive(Clone, Copy)]
enum Legs {
    Stand,
    Spread,
    Together,
    Loaf,
}
#[derive(Clone, Copy)]
enum Eyes {
    Open,
    Closed,
    Happy,
    Wide,
    /// Half-lidded, droopy.
    Sad,
    /// Slanted brows.
    Angry,
}

/// Cat sitting upright (head stays where it is in the standing pose).
const CAT_SIT: [&str; 17] = [
    "........................",
    "........................",
    "................K.....K.",
    "...............KPK...KPK",
    "...............KOOKKKOOK",
    "...............KOOOOOOOK",
    "...............KOEOOOEOK",
    "...............KOEOOOEOK",
    "...........KKKKKOWWPWWOK",
    "..........KOOoOOKWWWWWK.",
    ".........KOOoOOOOKKKKK..",
    "........KOOoOOOOOWWK....",
    "........KOoOOOOOWWWK....",
    ".......KOOoOOOOOWWWK....",
    ".KK....KOOOOOOOKWWK.....",
    "KOOKKKKKOOOOOOOKWWK.....",
    ".KKKKKKKKKKKKKKKKKK.....",
];

/// Cat resting with its paws tucked under ("loaf"): body and head 2 rows lower than standing.
const CAT_LOAF: [&str; 17] = [
    "........................",
    "........................",
    "........................",
    "........................",
    "................K.....K.",
    "...............KPK...KPK",
    "...............KOOKKKOOK",
    "...............KOOOOOOOK",
    "...............KOEOOOEOK",
    "....KKKKKKKKKKKKOEOOOEOK",
    "...KOOoOOoOOoOOKOWWPWWOK",
    "..KOOoOOoOOoOOOOKWWWWWK.",
    "..KOOOOOOOOOOOOOOKKKKK..",
    ".KOOOOOOOOOOOOOOOOK.....",
    ".KOOOOOOOOOOOOOKKWWK....",
    "KoKOOOOOOOOOOOKWWWWK....",
    "KooKKKKKKKKKKKKKKKKK....",
];

/// Cat lying stretched out (eyes on rows 11-12).
const CAT_LIE: [&str; 17] = [
    "........................",
    "........................",
    "........................",
    "........................",
    "........................",
    "........................",
    "........................",
    "................K.....K.",
    "...............KPK...KPK",
    "...............KOOKKKOOK",
    "...............KOOOOOOOK",
    ".KK....KKKKKKKKKOEOOOEOK",
    "KOOK.KKOOoOOoOOKOEOOOEOK",
    "KOOKKOOoOOoOOoOKOWWPWWOK",
    ".KOOOOOOOOOOOOOOKWWWWWK.",
    "..KOOOWWWWWWOOOOKWWWWWWK",
    "..KKKKKKKKKKKKKKKKKKKKKK",
];

/// Cat sprawled flat on its belly, chin down, legs stretched out front and back.
const CAT_SPRAWL: [&str; 10] = [
    "....................K.....K...",
    "...................KPK...KPK..",
    "...................KOOKKKOOK..",
    "....KKKKKKKKKKKKKKKKOOOOOOOK..",
    "...KOOoOOoOOoOOoOOOKOKOOOKOK..",
    ".KKOOOOOOOOOOOOOOOOKKOKOKOKK..",
    "KOOOOOOOOOOOOOOOOOOKOWWPWWOK..",
    ".KKOOOOWWWWWWOOOOOOOKWWWWWK...",
    "KWWOOOOOOOOOOOOOOOOOOKKKKKOWWK",
    "KKKKKKKKKKKKKKKKKKKKKKKKKKKKKK",
];

/// Cat seen from behind, standing, tail up at its side.
const CAT_BACK: [&str; 17] = [
    "...............",
    "...............",
    "..K.......K....",
    ".KPK.....KPK...",
    ".KOOKKKKKOOK.K.",
    ".KOOOOOOOOOKKOK",
    ".KOoOOOOOoOKKOK",
    ".KOOoOoOoOOKKOK",
    "..KOOOOOOOK.KOK",
    ".KKOOOOOOOKKKOK",
    ".KOOoOOOoOOKKOK",
    ".KOOOoOoOOOKOK.",
    ".KOOOOOOOOOOK..",
    ".KOOOOOOOOOK...",
    ".KOOKKKKKOOK...",
    ".KWWK...KWWK...",
    ".KKKK...KKKK...",
];

/// Cat seen from behind, sitting.
const CAT_BACK_SIT: [&str; 17] = [
    "...............",
    "...............",
    "...K.......K...",
    "..KPK.....KPK..",
    "..KOOKKKKKOOK..",
    "..KOOOOOOOOOK..",
    "..KOoOOOOOoOK..",
    "..KOOoOoOoOOK..",
    "...KOOOOOOOK...",
    "..KKOOOOOOOKK..",
    ".KOOOoOOOoOOOK.",
    ".KOOOOoOoOOOOK.",
    "KOOOOOOOOOOOOOK",
    "KOOOOOOOOOOOOOK",
    "KOOOOOOOOOOOOOK",
    "KWWOOOOOOOOOWWK",
    "KKKKKKKKKKKKKKK",
];

#[derive(Clone, Copy)]
enum Body {
    Std(Legs),
    Sit,
    SitPaw,
    Lie,
}

fn cat_frame(legs: Legs, eyes: Eyes, curl: bool) -> Frame {
    grid_frame(&cat_grid(Body::Std(legs), eyes, curl, 0))
}

fn cat_frame_ex(body: Body, eyes: Eyes, curl: bool, head_dy: usize) -> Frame {
    grid_frame(&cat_grid(body, eyes, curl, head_dy))
}

fn put(g: &mut [Vec<u8>], row: usize, col: usize, s: &str) {
    for (i, b) in s.bytes().enumerate() {
        if row < g.len() && col + i < CAT_W {
            g[row][col + i] = b;
        }
    }
}

fn cat_grid(body: Body, eyes: Eyes, curl: bool, head_dy: usize) -> Vec<Vec<u8>> {
    let loaf = matches!(body, Body::Std(Legs::Loaf));
    let src: &[&str; 17] = match body {
        Body::Std(Legs::Loaf) => &CAT_LOAF,
        Body::Std(_) => &CAT_BASE,
        Body::Sit | Body::SitPaw => &CAT_SIT,
        Body::Lie => &CAT_LIE,
    };
    let eye_row = match body {
        Body::Lie => 11,
        _ if loaf => 8,
        _ => 6,
    };
    let mut g: Vec<Vec<u8>> = src
        .iter()
        .map(|r| {
            let mut v = r.as_bytes().to_vec();
            v.resize(CAT_W, b'.');
            v
        })
        .collect();
    let (e6, e7) = match eyes {
        Eyes::Open => ("KOEOOOEOK", "KOEOOOEOK"),
        Eyes::Closed => ("KOOOOOOOK", "KKKOOOKKK"),
        Eyes::Happy => ("KOKOOOKOK", "KKOKOKOKK"),
        Eyes::Wide => ("KEHOOOEHK", "KEEOOOEEK"),
        Eyes::Sad => ("KOOOOOOOK", "KOEOOOEOK"),
        Eyes::Angry => ("KEOOOOOEK", "KOEOOOEOK"),
    };
    put(&mut g, eye_row, 15, e6);
    put(&mut g, eye_row + 1, 15, e7);
    let legs = match body {
        Body::Std(l) => l,
        Body::SitPaw => {
            // Raise one front paw (licking, typing, slapping).
            put(&mut g, 11, 8, "KOOoOOOOOWWKKK");
            put(&mut g, 12, 8, "KOoOOOOOWWWWWK");
            put(&mut g, 13, 7, "KOOoOOOOOWWKK");
            return g;
        }
        _ => return g,
    };
    if loaf {
        // The head already sits 2 rows lower, so lowering it reaches the same spots as standing.
        lower_head(&mut g, 4, head_dy.saturating_sub(2));
        return g;
    }
    if curl {
        put(&mut g, 4, 0, "..KK");
        put(&mut g, 5, 0, ".KOK");
    }
    let rows: [&str; 4] = match legs {
        Legs::Stand => [
            "...KOOKKKKKKKKOOOK......",
            "...KOOK......KOOOK......",
            "...KWWK......KWWWK......",
            "...KKKK......KKKKK......",
        ],
        Legs::Spread => [
            "...KOOKKKKKKKKOOOK......",
            "..KOOK........KOOOK.....",
            "..KWWK........KWWWK.....",
            "..KKKK........KKKKK.....",
        ],
        Legs::Together => [
            "...KOOKKKKKKKKOOOK......",
            "....KOOK....KOOOK.......",
            "....KWWK....KWWWK.......",
            "....KKKK....KKKKK.......",
        ],
        Legs::Loaf => unreachable!(),
    };
    for (i, r) in rows.iter().enumerate() {
        put(&mut g, 13 + i, 0, r);
    }
    lower_head(&mut g, 2, head_dy);
    g
}

/// Creeping low: the body a row lower, head down, short legs reaching out (`b`: the other step).
fn cat_crawl(b: bool) -> Frame {
    let g = cat_grid(Body::Std(Legs::Stand), Eyes::Wide, false, 1);
    let mut low = vec![vec![b'.'; CAT_W]];
    low.extend(g[..14].iter().cloned());
    let paws: [&str; 2] = if b {
        ["....KWWK....KWWWK.......", "....KKKK....KKKKK......."]
    } else {
        ["..KWWK..........KWWWK...", "..KKKK..........KKKKK..."]
    };
    for r in paws {
        let mut v = r.as_bytes().to_vec();
        v.resize(CAT_W, b'.');
        low.push(v);
    }
    grid_frame(&low)
}

/// Galloping: `gathered` false is stretched out (front paws forward, hind paws back), true has
/// the legs bunched up under the belly.
fn cat_run(gathered: bool) -> Frame {
    let mut g = cat_grid(Body::Std(Legs::Stand), Eyes::Open, false, 0);
    let rows: [&str; 4] = if gathered {
        [
            "...KOOKKKKKKKKOOOK......",
            ".......KOOKKOOOK........",
            "......KWWKKWWWK.........",
            "......KKKKKKKKK.........",
        ]
    } else {
        [
            "..KOOOKKKKKKKKKOOOOK....",
            ".KOOK...........KOOOK...",
            "KWWK.............KWWWK..",
            "KKKK..............KKKKK.",
        ]
    };
    for (i, r) in rows.iter().enumerate() {
        put(&mut g, 13 + i, 0, r);
    }
    // The tail streams out behind instead of standing up.
    for row in g.iter_mut().take(10).skip(5) {
        row[..3].fill(b'.');
    }
    put(&mut g, 8, 0, "KKK");
    put(&mut g, 9, 0, "KOO");
    put(&mut g, 10, 0, "KKK");
    grid_frame(&g)
}

/// Sitting up on the hind legs, front paws lifted and held together under the chin.
fn cat_beg() -> Frame {
    let mut g = cat_grid(Body::Sit, Eyes::Happy, false, 0);
    for (r, row) in [
        "............KKK",
        "...........KOOoO",
        "...........KOOoOOKKKKKK.",
        "...........KOOoOOKWWWK..",
        "...........KOoOOOKWWK...",
        "...........KOOoOOOKK....",
        ".KK........KOOOOOOK.....",
        "KOOK......KOWWOOOOK.....",
        ".KKKKKKKKKKKKKKKKKK.....",
    ]
    .iter()
    .enumerate()
    {
        let row = if row.len() < CAT_W && r >= 2 { format!("{row:.<24}") } else { row.to_string() };
        put(&mut g, 8 + r, 0, &row);
    }
    grid_frame(&g)
}

/// Sitting and flicking the tail up and down (`up`), as a cat swings its legs on a seat.
fn cat_dangle(up: bool) -> Frame {
    let mut g = cat_grid(Body::Sit, Eyes::Happy, false, 0);
    if up {
        put(&mut g, 11, 0, ".KK.....");
        put(&mut g, 12, 0, "KOOK....");
        put(&mut g, 13, 0, ".KOOK...");
        put(&mut g, 14, 0, "..KOOK..");
        put(&mut g, 15, 0, "...KKKKK");
    }
    grid_frame(&g)
}

/// Lowers the head (eating, stalking): shifts the 9-row head area starting at `top` down by `dy` rows.
fn lower_head(g: &mut [Vec<u8>], top: usize, dy: usize) {
    if dy == 0 {
        return;
    }
    let head: Vec<Vec<u8>> = (top..=top + 8).map(|r| g[r][15..CAT_W].to_vec()).collect();
    for row in g.iter_mut().take(top + 9).skip(top) {
        for c in row.iter_mut().skip(15) {
            *c = b'.';
        }
    }
    for (i, row) in head.iter().enumerate() {
        for (j, &b) in row.iter().enumerate() {
            if b != b'.' && top + i + dy < g.len() {
                g[top + i + dy][15 + j] = b;
            }
        }
    }
}

/// Lying on its back, paws in the air, belly up.
fn cat_belly_up() -> Frame {
    let mut g = cat_grid(Body::Lie, Eyes::Happy, false, 0);
    put(&mut g, 7, 5, ".KK..KK.");
    put(&mut g, 8, 5, "KWWKKWWK");
    put(&mut g, 9, 5, "KOOKKOOK");
    put(&mut g, 10, 5, "KOOKKOOK");
    put(&mut g, 12, 8, "WWWWWWW");
    put(&mut g, 13, 6, "WWWWWWWWW");
    put(&mut g, 15, 6, "OOOOOO");
    grid_frame(&g)
}

fn rows_frame(rows: &[&str]) -> Frame {
    let (w, h) = rows_size(rows);
    let mut f = Frame::new(w, h);
    for (y, row) in rows.iter().enumerate() {
        for (x, b) in row.bytes().enumerate() {
            f.px[y * w + x] = palette(b);
        }
    }
    f
}

fn grid_frame(g: &[Vec<u8>]) -> Frame {
    let mut f = Frame::new(CAT_W, g.len());
    for (y, row) in g.iter().enumerate() {
        for (x, &b) in row.iter().enumerate() {
            f.px[y * CAT_W + x] = palette(b);
        }
    }
    f
}

impl Character {
    pub fn cat(size: usize) -> Self {
        use Eyes::*;
        use Legs::*;
        let mut fs = FrameSet::new();
        fs.set(Key::Stand, cat_frame(Stand, Open, false));
        fs.set(Key::Blink, cat_frame(Stand, Closed, false));
        fs.set(Key::Tail, cat_frame(Stand, Open, true));
        fs.alias(Key::Walk0, Key::Stand);
        fs.set(Key::Walk1, cat_frame(Spread, Open, true));
        fs.alias(Key::Walk2, Key::Stand);
        fs.set(Key::Walk3, cat_frame(Together, Open, true));
        fs.set(Key::Loaf, cat_frame(Loaf, Open, true));
        fs.set(Key::LoafBlink, cat_frame(Loaf, Closed, true));
        fs.alias(Key::Sleep, Key::LoafBlink);
        fs.set(Key::Happy, cat_frame(Stand, Happy, true));
        fs.set(Key::Alert, cat_frame(Stand, Wide, false));
        fs.set(Key::Air, cat_frame(Spread, Open, false));
        fs.set(Key::Drag, cat_frame(Spread, Wide, false));
        fs.set(Key::Sit, cat_frame_ex(Body::Sit, Open, false, 0));
        fs.set(Key::SitBlink, cat_frame_ex(Body::Sit, Closed, false, 0));
        fs.set(Key::Lie, cat_frame_ex(Body::Lie, Open, false, 0));
        fs.set(Key::LieBlink, cat_frame_ex(Body::Lie, Closed, false, 0));
        fs.set(Key::Eat0, cat_frame_ex(Body::Std(Loaf), Closed, true, 4));
        fs.set(Key::Eat1, cat_frame_ex(Body::Std(Loaf), Closed, true, 3));
        fs.set(Key::Paw, cat_frame_ex(Body::SitPaw, Happy, false, 0));
        fs.set(Key::Crouch, cat_frame_ex(Body::Std(Loaf), Wide, false, 1));
        fs.set(Key::Climb0, rows_frame(&CAT_CLIMB_A));
        fs.set(Key::Climb1, rows_frame(&CAT_CLIMB_B));

        let mut yawn = cat_grid(Body::Std(Stand), Closed, true, 0);
        put(&mut yawn, 9, 18, "KRK");
        put(&mut yawn, 10, 18, "KRK");
        fs.set(Key::Yawn, grid_frame(&yawn));
        fs.set(Key::Stretch, cat_frame_ex(Body::Std(Spread), Closed, true, 3));
        fs.set(Key::RubEyes, cat_frame_ex(Body::SitPaw, Closed, false, 0));
        fs.alias(Key::Wave0, Key::Paw);
        fs.set(Key::Wave1, cat_frame_ex(Body::Sit, Happy, false, 0));
        fs.set(Key::Sad, cat_frame_ex(Body::Std(Loaf), Sad, false, 1));
        fs.set(Key::Angry, cat_frame(Spread, Angry, true));
        fs.set(Key::Curl, cat_frame_ex(Body::Std(Loaf), Closed, true, 3));
        fs.set(Key::CurlBreath, cat_frame_ex(Body::Std(Loaf), Closed, true, 2));
        fs.set(Key::BellyUp, cat_belly_up());
        let spread = cat_frame(Spread, Closed, true);
        fs.set(Key::Shake0, skew(&spread, 2));
        fs.set(Key::Shake1, skew(&spread, -2));
        let mut lick = cat_grid(Body::Std(Stand), Happy, true, 0);
        put(&mut lick, 10, 19, "P");
        put(&mut lick, 11, 19, "P");
        fs.set(Key::Lick, grid_frame(&lick));
        fs.alias(Key::Type0, Key::Paw);
        fs.alias(Key::Type1, Key::Sit);
        fs.alias(Key::Spoon, Key::Eat1);
        fs.alias(Key::Scrub0, Key::Alert);
        fs.alias(Key::Scrub1, Key::SitBlink);
        fs.alias(Key::ArmsUp, Key::Happy);
        fs.alias(Key::ArmsOut, Key::Air);
        fs.alias(Key::Squat, Key::Crouch);
        fs.alias(Key::Pad0, Key::Paw);
        fs.alias(Key::Pad1, Key::Sit);
        fs.alias(Key::Lift, Key::Happy);
        fs.alias(Key::Tree, Key::Stand);
        fs.alias(Key::Tired, Key::Sad);
        fs.alias(Key::Comb, Key::Paw);
        fs.alias(Key::Pose, Key::Tail);
        fs.alias(Key::Shy, Key::SitBlink);
        fs.alias(Key::Cry0, Key::RubEyes);
        fs.alias(Key::Cry1, Key::Sad);
        fs.alias(Key::ChinRest, Key::Loaf);
        fs.alias(Key::Selfie, Key::Happy);
        fs.alias(Key::Nod, Key::Blink);
        fs.alias(Key::Tilt, Key::Shake0);
        let sit = fs.get(Key::Sit).clone();
        fs.set(Key::SitSway0, skew(&sit, 2));
        fs.set(Key::SitSway1, skew(&sit, -2));
        fs.set(Key::Crawl0, cat_crawl(false));
        fs.set(Key::Crawl1, cat_crawl(true));
        fs.alias(Key::Pee, Key::Crouch);
        fs.set(Key::Punch, cat_frame_ex(Body::SitPaw, Angry, false, 0));
        fs.set(Key::Kick, skew(&cat_frame(Spread, Angry, true), -2));
        fs.alias(Key::Reach, Key::Paw);
        fs.set(Key::Run0, cat_run(false));
        fs.set(Key::Run1, cat_run(true));
        fs.set(Key::Sprawl, rows_frame(&CAT_SPRAWL));
        fs.set(Key::Beg, cat_beg());
        fs.set(Key::Back, rows_frame(&CAT_BACK));
        fs.set(Key::BackSit, rows_frame(&CAT_BACK_SIT));
        fs.set(Key::Dangle0, cat_dangle(true));
        fs.set(Key::Dangle1, cat_dangle(false));
        fs.alias(Key::SitDown, Key::Crouch);
        fs.alias(Key::SitKnee, Key::Dangle1);
        fs.alias(Key::SitBack, Key::Lie);
        fs.alias(Key::SitSide, Key::Loaf);
        fs.alias(Key::Kneel, Key::Stretch);
        Character::finish(fs, CAT_SCALE[size.min(2)], (19.5 / 24.0, 2.0 / 17.0))
    }

    /// Builds a character from a cut-out image (straight alpha, any size).
    pub fn from_cutout(img: &RgbaImage, style: Style, size: usize) -> Self {
        let px = match style {
            Style::Pixel => 2,
            Style::Detail => 1,
        };
        let target = SIZE_PX[size.min(2)] / px;
        let base = match style {
            Style::Pixel => pixelate(img, target),
            Style::Detail => smooth(img, target),
        };
        // Chunky pixel art is too coarse to find eyes and arms in: look at a sharp copy.
        let seen = (style == Style::Pixel).then(|| smooth(img, SIZE_PX[size.min(2)]));
        Character::animate_with(base, px, None, None, false, seen.as_ref())
    }

    /// Built-in pixel-art person (front view) dressed as `look`, animated like a photo character.
    #[cfg(test)]
    pub fn cat_3d(size: usize) -> Self {
        Character::animal_3d(voxel::Species::Cat, size, Wear::default())
    }

    pub fn animal_3d(sp: voxel::Species, size: usize, wear: Wear) -> Self {
        Character::voxel(&sp.model(wear), sp.pose(), CAT_SCALE[size.min(2)] + sp.zoom(), sp.head())
    }

    pub fn person_3d(size: usize, look: &Look) -> Self {
        let scale = (SIZE_PX[size.min(2)] as f32 / 29.0).round().max(1.0) as usize;
        Character::voxel(&voxel::person_model(look), voxel::person_pose, scale, (0.5, 0.0))
    }

    pub fn person(size: usize, look: &Look) -> Self {
        let frame = |rows: &[Vec<u8>]| {
            let w = rows.iter().map(|r| r.len()).max().unwrap_or(1);
            let mut f = Frame::new(w, rows.len());
            for (y, row) in rows.iter().enumerate() {
                for (x, &b) in row.iter().enumerate() {
                    f.px[y * w + x] = palette(b);
                }
            }
            f
        };
        let rows = look.rows(false);
        let scale = (SIZE_PX[size.min(2)] as f32 / rows.len() as f32).round().max(1.0) as usize;
        let shut = frame(&look.rows_with(false, true));
        let mut ch = Character::animate_with(frame(&rows), scale, Some(frame(&look.rows(true))), Some(shut), true, None);
        ch.set_back(frame(&look.back_rows()));
        if look.hat == 6 {
            ch.add_party_cone();
        }
        ch
    }

    /// Uses a drawing of the figure from behind for the back poses, sitting squashed as `Sit` is.
    fn set_back(&mut self, back: Frame) {
        let (w, h) = (back.w, back.h);
        let sit = trim_bottom(if h as f32 > w as f32 * 1.3 { seated(&back) } else { resize_nn(&back, w + w / 25, h * 88 / 100) });
        for (k, f) in [(Key::Back, trim_bottom(back)), (Key::BackSit, sit)] {
            self.max_w = self.max_w.max(f.w);
            self.max_h = self.max_h.max(f.h);
            self.map[k as usize] = self.frames.len() as u8;
            self.frames.push(f);
        }
    }

    /// Stands the party hat's cone on its brim in every frame. The brim is part of the body
    /// rows, so it follows every pose, and the arms and legs are found as without a hat.
    fn add_party_cone(&mut self) {
        let stand = self.map[Key::Stand as usize] as usize;
        let before = self.frames[stand].h;
        for f in &mut self.frames {
            *f = party_cone(f);
        }
        let grew = self.frames[stand].h - before;
        self.eyes.1 += (grew * self.scale) as f32;
        self.max_h = self.max_h.max(self.frames.iter().map(|f| f.h).max().unwrap_or(1));
    }


    /// `blush`: the same standing frame with rosy cheeks, used for the shy face.
    /// `trusted`: the arm layout is known (built-in person), so arms are posed without checking.
    /// `closed`: the same standing frame with the eyes shut, used for blinking and sleeping.
    /// `seen`: a sharper copy of a photo to find the eyes and arms in (pixel-art style).
    fn animate_with(base: Frame, px: usize, blush: Option<Frame>, closed: Option<Frame>, trusted: bool, seen: Option<&Frame>) -> Self {
        let (kx, ky) = seen.map_or((1.0, 1.0), |hi| (base.w as f32 / hi.w as f32, base.h as f32 / hi.h as f32));
        let look = seen.unwrap_or(&base);
        // A photo shuts the eyes found in its face.
        let closed = closed.or_else(|| {
            let eyes: Vec<Boxi> = find_eyes(look)
                .iter()
                .map(|e| {
                    let (x0, y0) = ((e.0 as f32 * kx) as i32, (e.1 as f32 * ky) as i32);
                    (x0, y0, ((e.2 as f32 * kx).ceil() as i32).max(x0 + 1), ((e.3 as f32 * ky).ceil() as i32).max(y0 + 1))
                })
                .collect();
            (!eyes.is_empty()).then(|| shut_eyes(&base, &eyes))
        });
        let can_blink = closed.is_some();
        let shut = closed.unwrap_or_else(|| base.clone());
        let tall = base.h as f32 > base.w as f32 * 1.3;

        // Built-in figures have a known arm layout; photos have their arms traced from the picture.
        let rigged = rig(&base).filter(|_| tall && trusted);
        let limbs = if tall && !trusted { find_arms(look).map(|l| l.map(|l| l.resized(&base, kx, ky))) } else { [None, None] };
        // Arms held out (T or A pose, as asked of picture makers) are let down to hang relaxed in
        // every pose that does not move them; posed arms still come from the original picture.
        let spread = limbs.iter().flatten().any(|l| (l.hand.0 - l.pivot.0).abs() > (l.hand.1 - l.pivot.1).abs() * 0.4);
        let relax = if spread { (8.0, 4.0) } else { (0.0, 0.0) };
        let orig = base.clone();
        let (base, shut) = if spread { (pose_limbs(&base, &limbs, relax, relax), pose_limbs(&shut, &limbs, relax, relax)) } else { (base, shut) };
        let (w, h) = (base.w, base.h);
        let unit = (h / 40).max(1); // motion amplitude scales with character size
        let swing = ((w / 12).max(1)) as i32;

        let mut fs = FrameSet::new();
        fs.set(Key::Stand, base.clone());
        // Without eyes to shut (back view) the figure breathes instead.
        fs.set(Key::Blink, if can_blink { shut.clone() } else { resize_nn(&base, base.w, base.h - (base.h / 40).max(1)) });
        fs.alias(Key::Tail, Key::Stand);
        fs.set(Key::Walk0, bob(&legs(&base, swing), unit));
        fs.set(Key::Walk1, legs(&base, 0));
        fs.set(Key::Walk2, bob(&legs(&base, -swing), unit));
        fs.alias(Key::Walk3, Key::Walk1);
        fs.set(Key::Loaf, resize_nn(&base, w + w / 10, h * 85 / 100));
        fs.set(Key::LoafBlink, resize_nn(&shut, w + w / 9, h * 83 / 100));
        fs.set(Key::Sleep, if tall { rotate90(&shut) } else { resize_nn(&shut, w + w / 6, h * 70 / 100) });
        fs.set(Key::Happy, resize_nn(&base, w * 96 / 100, h * 106 / 100));
        fs.set(Key::Alert, resize_nn(&base, w * 92 / 100, h * 110 / 100));
        fs.set(Key::Air, resize_nn(&base, w * 94 / 100, h * 108 / 100));
        fs.set(Key::Drag, rotate(&base, 12.0));
        // Upright figures sit cross-legged; animals (wide images) are squashed down onto their haunches.
        let sit = if tall { seated(&base) } else { resize_nn(&base, w + w / 25, h * 88 / 100) };
        fs.set(Key::SitBlink, if tall { seated(&shut) } else { resize_nn(&shut, w + w / 25, h * 87 / 100) });
        fs.set(Key::SitDown, if tall { squat(&base) } else { resize_nn(&base, w + w / 50, h * 94 / 100) });
        if tall {
            fs.set(Key::SitKnee, knee_up(&base));
            fs.set(Key::SitBack, lean_back(&base));
            fs.set(Key::SitSide, side_sit(&base));
            fs.set(Key::Kneel, kneel(&base));
        } else {
            // Animals bow: chest down toward the front paws, rear up.
            fs.set(Key::Kneel, rotate(&resize_nn(&base, w, h * 88 / 100), 14.0));
            fs.set(Key::SitKnee, rotate(&resize_nn(&base, w, h * 90 / 100), -10.0));
            fs.set(Key::SitBack, rotate(&resize_nn(&base, w + w / 20, h * 85 / 100), -18.0));
            fs.set(Key::SitSide, resize_nn(&base, w + w / 6, h * 72 / 100));
        }
        fs.set(Key::Paw, rotate(&sit, -6.0));
        fs.set(Key::Sit, sit);
        let lie = if tall { rotate90(&base) } else { resize_nn(&base, w + w / 4, h * 62 / 100) };
        let lie_shut = if tall { rotate90(&shut) } else { resize_nn(&shut, w + w / 4, h * 62 / 100) };
        fs.set(Key::LieBlink, resize_nn(&lie_shut, lie_shut.w, lie_shut.h - unit.min(lie_shut.h - 1)));
        fs.set(Key::Lie, lie);
        let low = resize_nn(&base, w, h * 90 / 100);
        fs.set(Key::Eat0, rotate(&low, 16.0));
        fs.set(Key::Eat1, rotate(&low, 10.0));
        fs.set(Key::Crouch, resize_nn(&base, w + w / 8, h * 75 / 100));
        // People climb upright; animals (wide images) are turned head-up like the cat.
        if tall {
            fs.set(Key::Climb0, legs(&base, swing));
            fs.set(Key::Climb1, legs(&base, -swing));
        } else {
            fs.set(Key::Climb0, rotate_ccw(&legs(&base, swing)));
            fs.set(Key::Climb1, rotate_ccw(&legs(&base, -swing)));
        }
        fs.set(Key::Shake0, skew(&base, swing + 1));
        fs.set(Key::Shake1, skew(&base, -swing - 1));
        fs.alias(Key::Curl, Key::Sleep);
        let curl = fs.get(Key::Curl).clone();
        fs.set(Key::CurlBreath, resize_nn(&curl, curl.w, curl.h - unit.min(curl.h - 1)));
        fs.set(Key::Sad, resize_nn(&base, w * 98 / 100, h * 94 / 100));
        let sway = swing.max(2);
        let sat = fs.get(Key::Sit).clone();
        fs.set(Key::SitSway0, skew(&sat, sway));
        fs.set(Key::SitSway1, skew(&sat, -sway));
        let low = resize_nn(&base, w + w / 6, h * 72 / 100);
        fs.set(Key::Crawl0, legs(&low, swing));
        fs.set(Key::Crawl1, legs(&low, -swing));
        fs.alias(Key::Pee, Key::Crouch);
        fs.set(Key::Punch, skew(&base, -swing - 1));
        fs.set(Key::Kick, legs(&base, swing * 2));
        let lean = (swing / 2).max(1);
        fs.set(Key::Run0, skew(&legs(&base, swing * 2), lean));
        fs.set(Key::Run1, bob(&skew(&legs(&base, -swing), lean), unit * 2));
        fs.set(Key::Sprawl, if tall { rotate90(&base) } else { resize_nn(&base, w + w / 3, h * 55 / 100) });
        // Upright figures stretch up tall; animals rear up onto their hind legs.
        fs.set(Key::Beg, if tall { stretch_v(&base, 104) } else { rotate(&resize_nn(&base, w * 90 / 100, h * 104 / 100), -24.0) });
        // One photo shows no back: the back poses stay the front ones.
        fs.alias(Key::BackSit, Key::Sit);
        fs.set(Key::Dangle0, if tall { perched(&base, -1) } else { legs(&sat, swing) });
        fs.set(Key::Dangle1, if tall { perched(&base, 1) } else { legs(&sat, -swing) });

        let posable = rigged.is_some() || limbs.iter().any(Option::is_some);
        let pose = |f: &Frame, l: (f32, f32), rr: (f32, f32)| match &rigged {
            Some(r) => pose_arms(f, r, l, rr),
            None => pose_limbs(f, &limbs, l, rr),
        };
        match posable {
            false if tall => body_only_poses(&mut fs, &base, unit, swing),
            true => {
                let arms = |l: (f32, f32), rr: (f32, f32)| pose(&orig, l, rr);
                let down = relax;
                fs.set(Key::Yawn, stretch_v(&arms(down, (-5.0, -172.0)), 103));
                fs.set(Key::Stretch, stretch_v(&arms((172.0, 178.0), (172.0, 178.0)), 104));
                fs.set(Key::RubEyes, arms((-20.0, -170.0), (-20.0, -170.0)));
                fs.set(Key::Wave0, arms((150.0, 165.0), down));
                fs.set(Key::Wave1, arms((150.0, 200.0), down));
                fs.set(Key::Angry, arms((35.0, -60.0), (35.0, -60.0)));
                fs.set(Key::Type0, arms((-15.0, -85.0), (-15.0, -70.0)));
                fs.set(Key::Type1, arms((-15.0, -70.0), (-15.0, -88.0)));
                fs.set(Key::Spoon, arms((-15.0, -80.0), (-5.0, -172.0)));
                fs.set(Key::Scrub0, arms((165.0, 245.0), (160.0, 255.0)));
                fs.set(Key::Scrub1, arms((160.0, 255.0), (168.0, 240.0)));
                fs.set(Key::ArmsUp, arms((170.0, 178.0), (170.0, 178.0)));
                fs.set(Key::ArmsOut, arms((90.0, 90.0), (90.0, 90.0)));
                fs.set(Key::Squat, squat(&arms((-60.0, -80.0), (-60.0, -80.0))));
                fs.set(Key::Pad0, seated(&arms((-10.0, -120.0), (-10.0, -120.0))));
                fs.set(Key::Pad1, bob(&seated(&arms((-10.0, -128.0), (-10.0, -112.0))), unit));
                fs.set(Key::Lift, arms((70.0, 170.0), (70.0, 170.0)));
                fs.set(Key::Tree, legs(&arms((170.0, 185.0), (170.0, 175.0)), -swing));
                fs.set(Key::Tired, skew(&stretch_v(&arms((-30.0, -15.0), (-30.0, -15.0)), 93), 1));
                fs.alias(Key::BellyUp, Key::Lie);
                fs.alias(Key::Lick, Key::Happy);
                fs.set(Key::Comb, arms(down, (168.0, 245.0)));
                fs.set(Key::Pose, arms((35.0, -60.0), (150.0, 200.0)));
                let shy_base = blush.as_ref().unwrap_or(&orig);
                fs.set(Key::Shy, pose(shy_base, (-20.0, -150.0), (-20.0, -150.0)));
                fs.alias(Key::Cry0, Key::RubEyes);
                fs.set(Key::Cry1, stretch_v(&arms(down, (-20.0, -170.0)), 96));
                fs.set(Key::ChinRest, stretch_v(&arms((-30.0, -150.0), (-30.0, -150.0)), 94));
                fs.set(Key::Selfie, arms(down, (120.0, 150.0)));
                fs.set(Key::Nod, nod(&base, unit * 2));
                fs.set(Key::Tilt, skew(&base, swing));
                fs.set(Key::Punch, arms((-30.0, -150.0), (90.0, 90.0)));
                fs.set(Key::Kick, legs(&arms((60.0, 60.0), (60.0, 60.0)), swing * 2));
                fs.set(Key::Reach, arms(down, (130.0, 130.0)));
                fs.set(Key::Run0, skew(&legs(&arms((-25.0, -95.0), (-10.0, -60.0)), swing * 2), lean));
                fs.set(Key::Run1, bob(&skew(&legs(&arms((-10.0, -60.0), (-25.0, -95.0)), -swing), lean), unit * 2));
                fs.set(Key::Sprawl, rotate90(&arms((90.0, 90.0), (90.0, 90.0))));
                fs.set(Key::Beg, pose(shy_base, (-15.0, -125.0), (-15.0, -125.0)));
                fs.set(Key::SitKnee, knee_up(&arms(down, (-30.0, -100.0))));
                fs.set(Key::SitBack, lean_back(&arms((22.0, 18.0), (22.0, 18.0))));
                fs.set(Key::Kneel, kneel(&arms((-20.0, -60.0), (-20.0, -60.0))));
            }
            false => {
                fs.set(Key::Yawn, resize_nn(&base, w * 92 / 100, h * 108 / 100));
                fs.set(Key::Stretch, resize_nn(&base, w * 115 / 100, h * 85 / 100));
                fs.alias(Key::RubEyes, Key::Paw);
                fs.alias(Key::Wave0, Key::Happy);
                fs.alias(Key::Wave1, Key::Stand);
                fs.set(Key::Angry, rotate(&resize_nn(&base, w * 105 / 100, h * 96 / 100), -5.0));
                // Upside down and squashed: an animal rolled onto its back.
                fs.set(Key::BellyUp, flip_v(&resize_nn(&base, w + w / 10, h * 60 / 100)));
                fs.alias(Key::Lick, Key::Happy);
                fs.alias(Key::Type0, Key::Paw);
                fs.alias(Key::Type1, Key::Sit);
                fs.alias(Key::Spoon, Key::Eat1);
                fs.alias(Key::Scrub0, Key::Alert);
                fs.alias(Key::Scrub1, Key::SitBlink);
                fs.alias(Key::ArmsUp, Key::Happy);
                fs.alias(Key::ArmsOut, Key::Air);
                fs.alias(Key::Squat, Key::Crouch);
                fs.alias(Key::Pad0, Key::Paw);
                fs.alias(Key::Pad1, Key::Sit);
                fs.alias(Key::Lift, Key::Happy);
                fs.alias(Key::Tree, Key::Stand);
                fs.alias(Key::Tired, Key::Sad);
                fs.alias(Key::Comb, Key::Paw);
                fs.alias(Key::Pose, Key::Happy);
                fs.alias(Key::Shy, Key::LoafBlink);
                fs.alias(Key::Cry0, Key::Sad);
                fs.alias(Key::Cry1, Key::Sad);
                fs.alias(Key::ChinRest, Key::Loaf);
                fs.alias(Key::Selfie, Key::Happy);
                fs.set(Key::Nod, nod(&base, unit * 2));
                fs.alias(Key::Tilt, Key::Shake0);
                fs.alias(Key::Reach, Key::Paw);
            }
        }
        Character::finish(fs, px, (0.5, 0.0))
    }
}

#[inline]
fn pack(r: f32, g: f32, b: f32, a: f32) -> u32 {
    // r,g,b premultiplied, range 0..1
    let q = |v: f32| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u32;
    (q(a) << 24) | (q(r) << 16) | (q(g) << 8) | q(b)
}

/// Bounding box (left, top, right, bottom; exclusive) of the solid pixels of a frame.
fn opaque_box(f: &Frame) -> Option<(usize, usize, usize, usize)> {
    let solid = |x: usize, y: usize| f.px[y * f.w + x] >> 24 >= 0x40;
    let top = (0..f.h).find(|&y| (0..f.w).any(|x| solid(x, y)))?;
    let bottom = (0..f.h).rev().find(|&y| (0..f.w).any(|x| solid(x, y)))? + 1;
    let left = (0..f.w).find(|&x| (0..f.h).any(|y| solid(x, y)))?;
    let right = (0..f.w).rev().find(|&x| (0..f.h).any(|y| solid(x, y)))? + 1;
    Some((left, top, right, bottom))
}

/// Where the head of a figure sits in a frame and how big it is: (x, y, radius) in frame px.
/// Standing upright figures carry it on top. Lying figures and animals carry it at the end that
/// reaches higher, or towards `side` (-1 left, 1 right, 0 straight up) when it is known.
fn head_of(f: &Frame, b: (usize, usize, usize, usize), upright: bool, side: Option<f32>) -> (f32, f32, f32) {
    let (x0, y0, x1, y1) = b;
    let (bw, bh) = ((x1 - x0) as f32, (y1 - y0) as f32);
    let solid = |x: usize, y: usize| f.px[y * f.w + x] >> 24 >= 0x40;
    let top_in = |a: usize, z: usize| (y0..y1).find(|&y| (a..z).any(|x| solid(x, y)));
    let mean_x = |a: usize, z: usize, ya: usize, yz: usize| {
        let (mut sum, mut n) = (0.0, 0.0);
        for y in ya..yz.min(y1) {
            for x in a..z {
                if solid(x, y) {
                    sum += x as f32 + 0.5;
                    n += 1.0;
                }
            }
        }
        if n > 0.0 { sum / n } else { (a + z) as f32 / 2.0 }
    };
    if (upright && bh > bw * 1.1) || side == Some(0.0) {
        let r = if upright { 0.14 * bh } else { 0.22 * bw.min(bh * 1.2) };
        let x = mean_x(x0, x1, y0, y0 + (2.0 * r) as usize + 1);
        return (x, y0 as f32 + r, r);
    }
    let edge = ((bw * 0.4) as usize).max(1);
    let (l, r) = ((x0, x0 + edge), (x1 - edge, x1));
    let right = match side {
        Some(s) => s > 0.0,
        None => top_in(r.0, r.1).unwrap_or(y1) <= top_in(l.0, l.1).unwrap_or(y1),
    };
    let (a, z) = if right { r } else { l };
    let radius = 0.2 * bw.min(bh * 1.2);
    let top = top_in(a, z).unwrap_or(y0);
    let x = mean_x(a, z, top, top + (2.0 * radius) as usize + 1);
    (x, top as f32 + radius, radius)
}

/// One frame bent into the body of a stage of life (see `Stage::shape`). The feet stay on the
/// bottom row and the figure stays centred, so it still stands where it did.
fn reshaped(f: &Frame, upright: bool, side: Option<f32>, stand_h: usize, shape: (f32, f32, f32, f32)) -> Frame {
    let (grow, legs, droop, height) = shape;
    let Some(b) = opaque_box(f) else { return Frame { w: f.w, h: f.h, px: f.px.clone() } };
    let (_, y0, _, y1) = b;
    let bh = (y1 - y0) as f32;
    let (hx, hy, r) = head_of(f, b, upright, side);
    // Only standing frames have legs to shorten; a lying or curled figure keeps its length.
    let standing = bh >= 0.6 * stand_h as f32;
    let band = if upright { 0.42 } else { 0.35 } * bh;
    let legs = if standing { legs } else { 1.0 };
    let leg_top = y1 as f32 - band;
    let cut = band * (1.0 - legs);
    // Old people stoop: the part above the knees settles down towards them. Animals already
    // carry their head lower, which is enough on a small figure.
    let squash = if standing && upright { height } else { 1.0 };
    let body = leg_top - y0 as f32;
    let cut = cut + body * (1.0 - squash);
    let r2 = r * 2.2;
    let drop = droop * bh;
    let pad = ((grow - 1.0) * r).ceil().max(0.0) as usize + 1;
    let (w, h) = (f.w + 2 * pad, ((f.h as f32 - cut).round() as usize).max(1) + pad);
    let mut out = Frame::new(w, h);
    let unbulge = |d: f32| {
        if d < grow * r {
            d / grow
        } else if d < r2 {
            r + (d - grow * r) * (r2 - r) / (r2 - grow * r)
        } else {
            d
        }
    };
    let knee = leg_top - body * (1.0 - squash);
    let leg_end = y1 as f32 - cut;
    let weight = |d: f32| if d < r { 1.0 } else if d < r2 { (r2 - d) / (r2 - r) } else { 0.0 };
    for oy in 0..h {
        for ox in 0..w {
            let px = ox as f32 + 0.5 - pad as f32;
            let mut py = oy as f32 + 0.5 - pad as f32;
            // Undo the shorter body and legs: the body squeezes down from its top, the legs
            // from the knees, and whatever lies below the feet moves up by the rows cut.
            if py >= leg_end {
                py += cut;
            } else if py >= knee {
                py = leg_top + (py - knee) / legs;
            } else if py >= y0 as f32 {
                py = y0 as f32 + (py - y0 as f32) / squash;
            }
            // Undo the lowered head, then the bigger head.
            let (dx, dy) = (px - hx, py - hy - drop);
            let py = py - drop * weight((dx * dx + dy * dy).sqrt());
            let (dx, dy) = (px - hx, py - hy);
            let d = (dx * dx + dy * dy).sqrt();
            let (sx, sy) = if grow > 1.0 && d > 0.0 {
                let k = unbulge(d) / d;
                (hx + dx * k, hy + dy * k)
            } else {
                (px, py)
            };
            if sx >= 0.0 && sy >= 0.0 && (sx as usize) < f.w && (sy as usize) < f.h {
                out.px[oy * w + ox] = f.px[sy as usize * f.w + sx as usize];
            }
        }
    }
    trimmed(out)
}

/// Drops empty rows from the top and the same number of empty columns from each side, so the
/// feet and the centre of the figure do not move.
fn trimmed(f: Frame) -> Frame {
    let Some((x0, y0, x1, _)) = opaque_box(&f) else { return f };
    let side = x0.min(f.w - x1);
    let top = y0;
    let (w, h) = (f.w - 2 * side, f.h - top);
    let mut out = Frame::new(w, h);
    for y in 0..h {
        out.px[y * w..(y + 1) * w].copy_from_slice(&f.px[(y + top) * f.w + side..(y + top) * f.w + side + w]);
    }
    out
}

/// A premultiplied ARGB pixel moved part of the way (`k`, 0..1) towards grey.
fn faded(c: u32, k: f32) -> u32 {
    let (a, r, g, b) = (c >> 24, (c >> 16) & 255, (c >> 8) & 255, c & 255);
    if a == 0 {
        return c;
    }
    let grey = (r * 30 + g * 59 + b * 11) as f32 / 100.0;
    let mix = |v: u32| ((v as f32 + (grey - v as f32) * k).round() as u32).min(a);
    (a << 24) | (mix(r) << 16) | (mix(g) << 8) | mix(b)
}

/// A frame shrunk by `k` (0..1) with a box filter over premultiplied pixels.
fn shrunk(f: &Frame, k: f32) -> Frame {
    let (w, h) = (((f.w as f32 * k).round() as usize).max(1), ((f.h as f32 * k).round() as usize).max(1));
    let mut out = Frame::new(w, h);
    for y in 0..h {
        let (y0, y1) = (y * f.h / h, ((y + 1) * f.h / h).max(y * f.h / h + 1));
        for x in 0..w {
            let (x0, x1) = (x * f.w / w, ((x + 1) * f.w / w).max(x * f.w / w + 1));
            let mut sum = [0u32; 4];
            for sy in y0..y1 {
                for sx in x0..x1 {
                    let c = f.px[sy * f.w + sx];
                    for (i, s) in sum.iter_mut().enumerate() {
                        *s += (c >> (24 - 8 * i)) & 255;
                    }
                }
            }
            let n = ((y1 - y0) * (x1 - x0)) as u32;
            out.px[y * w + x] = sum.iter().enumerate().fold(0, |acc, (i, s)| acc | ((s / n) << (24 - 8 * i)));
        }
    }
    out
}

/// Box-filter downscale (premultiplied) to height ~ target, width at most 1.5x.
fn area_downscale(img: &RgbaImage, target: usize) -> (usize, usize, Vec<[f32; 4]>) {
    let (w0, h0) = (img.width() as usize, img.height() as usize);
    let t = target as f32;
    let s = (t / h0 as f32).min(t * 1.5 / w0 as f32).min(1.0);
    let w = ((w0 as f32 * s).round() as usize).max(1);
    let h = ((h0 as f32 * s).round() as usize).max(1);
    let mut acc = vec![[0f32; 5]; w * h];
    for (x, y, p) in img.enumerate_pixels() {
        let dx = ((x as f32 * s) as usize).min(w - 1);
        let dy = ((y as f32 * s) as usize).min(h - 1);
        let a = p[3] as f32 / 255.0;
        let c = &mut acc[dy * w + dx];
        c[0] += p[0] as f32 / 255.0 * a;
        c[1] += p[1] as f32 / 255.0 * a;
        c[2] += p[2] as f32 / 255.0 * a;
        c[3] += a;
        c[4] += 1.0;
    }
    let out = acc
        .iter()
        .map(|c| {
            let n = c[4].max(1.0);
            [c[0] / n, c[1] / n, c[2] / n, c[3] / n]
        })
        .collect();
    (w, h, out)
}

fn smooth(img: &RgbaImage, target: usize) -> Frame {
    trim_bottom(smooth_raw(img, target))
}

fn smooth_raw(img: &RgbaImage, target: usize) -> Frame {
    let (w, h, px) = area_downscale(img, target);
    let mut f = Frame::new(w + 2, h);
    for y in 0..h {
        for x in 0..w {
            let [r, g, b, a] = px[y * w + x];
            if a > 0.02 {
                f.set(x as i32 + 1, y as i32, pack(r, g, b, a));
            }
        }
    }
    f
}

fn pixelate(img: &RgbaImage, target: usize) -> Frame {
    let (w, h, px) = area_downscale(img, target);
    // Straight (un-premultiplied) color for sufficiently opaque pixels.
    let mut colors: Vec<[f32; 3]> = Vec::new();
    let mut solid = vec![None; w * h];
    for (i, [r, g, b, a]) in px.iter().copied().enumerate() {
        if a >= 0.5 {
            solid[i] = Some(colors.len());
            colors.push([r / a, g / a, b / a]);
        }
    }
    let palette = kmeans(&colors, 20, 8);
    // 1px outline around the character, plus 1px padding on each side.
    let (fw, fh) = (w + 2, h + 2);
    let mut f = Frame::new(fw, fh);
    for y in 0..h {
        for x in 0..w {
            if let Some(ci) = solid[y * w + x] {
                let c = nearest(&palette, colors[ci]);
                f.set(x as i32 + 1, y as i32 + 1, pack(c[0], c[1], c[2], 1.0));
            }
        }
    }
    let snapshot = f.clone();
    for y in 0..fh as i32 {
        for x in 0..fw as i32 {
            if snapshot.get(x, y) != 0 {
                continue;
            }
            let n = [(1, 0), (-1, 0), (0, 1), (0, -1)]
                .iter()
                .map(|(dx, dy)| snapshot.get(x + dx, y + dy))
                .find(|&c| c != 0);
            if let Some(c) = n {
                let d = |sh: u32| (((c >> sh) & 0xFF) as f32 / 255.0) * 0.3;
                f.set(x, y, pack(d(16), d(8), d(0), 1.0));
            }
        }
    }
    // Drop the bottom padding row if empty so the feet touch the ground.
    trim_bottom(f)
}

/// The rows of a pose sheet (see `Character::sheet`): a label, then the poses of one movement
/// from left to right. Every key is in exactly one row.
pub const SHEET_ROWS: &[(&str, &[Key])] = &[
    ("Đứng", &[Key::Stand, Key::Blink, Key::Tail, Key::Nod, Key::Tilt]),
    ("Đi", &[Key::Walk0, Key::Walk1, Key::Walk2, Key::Walk3]),
    ("Chạy", &[Key::Run0, Key::Run1]),
    ("Bò", &[Key::Crawl0, Key::Crawl1]),
    ("Leo", &[Key::Climb0, Key::Climb1]),
    ("Bay, bị nhấc", &[Key::Air, Key::Drag]),
    ("Ngồi", &[Key::SitDown, Key::Sit, Key::SitBlink, Key::SitSway0, Key::SitSway1]),
    ("Ngồi thư giãn", &[Key::SitKnee, Key::SitBack, Key::SitSide]),
    ("Quỳ gối", &[Key::Kneel]),
    ("Đung đưa", &[Key::Dangle0, Key::Dangle1]),
    ("Nằm", &[Key::Lie, Key::LieBlink, Key::Sprawl, Key::BellyUp]),
    ("Cuộn tròn, ngủ", &[Key::Loaf, Key::LoafBlink, Key::Sleep, Key::Curl, Key::CurlBreath]),
    ("Lăn", &[Key::Roll0, Key::Roll1, Key::Roll2, Key::Roll3]),
    ("Quay lưng", &[Key::Back, Key::BackSit]),
    ("Vui", &[Key::Happy, Key::Alert, Key::ArmsUp, Key::ArmsOut, Key::Pose, Key::Selfie]),
    ("Buồn, giận", &[Key::Sad, Key::Tired, Key::ChinRest, Key::Angry]),
    ("Khóc, ngại", &[Key::Cry0, Key::Cry1, Key::Shy, Key::RubEyes]),
    ("Vẫy tay", &[Key::Wave0, Key::Wave1, Key::Paw, Key::Reach]),
    ("Năn nỉ", &[Key::Beg]),
    ("Ăn", &[Key::Eat0, Key::Eat1, Key::Spoon, Key::Lick]),
    ("Ngáp, vươn vai", &[Key::Yawn, Key::Stretch]),
    ("Chải, tắm, lắc", &[Key::Comb, Key::Scrub0, Key::Scrub1, Key::Shake0, Key::Shake1]),
    ("Gõ phím, chơi game", &[Key::Type0, Key::Type1, Key::Pad0, Key::Pad1]),
    ("Tập thể dục", &[Key::Lift, Key::Tree, Key::Squat, Key::Crouch]),
    ("Đấm, đá", &[Key::Punch, Key::Kick, Key::Leg]),
    ("Đi vệ sinh", &[Key::Pee]),
];
/// Cells at the start of each sheet row kept for its label.
pub const LABEL_CELLS: usize = 2;
/// Cells across a sheet: the label, then room for the longest row.
pub const SHEET_COLS: usize = LABEL_CELLS + 6;
/// Columns of the old pose sheets, which held the first `OLD_KEY_COUNT` keys in `Key` order.
const OLD_SHEET_COLS: usize = 12;

/// How a pose sheet picture is laid out.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SheetLayout {
    /// One movement per row, as `SHEET_ROWS`.
    Rows,
    /// The old grid of 12 columns holding the first keys in `Key` order.
    Grid,
}

impl SheetLayout {
    /// Cells across and down.
    pub fn size(self) -> (usize, usize) {
        match self {
            SheetLayout::Rows => (SHEET_COLS, SHEET_ROWS.len()),
            SheetLayout::Grid => (OLD_SHEET_COLS, OLD_KEY_COUNT.div_ceil(OLD_SHEET_COLS)),
        }
    }

    /// Cell (column, row) of pose `k`, None when this layout has no cell for it.
    pub fn cell(self, k: Key) -> Option<(usize, usize)> {
        match self {
            SheetLayout::Rows => SHEET_ROWS.iter().enumerate().find_map(|(r, (_, ks))| ks.iter().position(|&x| x == k).map(|c| (LABEL_CELLS + c, r))),
            SheetLayout::Grid => ((k as usize) < OLD_KEY_COUNT).then(|| (k as usize % OLD_SHEET_COLS, k as usize / OLD_SHEET_COLS)),
        }
    }

    /// The layout of a sheet `w` x `h` px: one that splits it into whole cells, and of those
    /// the one whose cells come out closest to square (the two layouts differ about fourfold).
    pub fn of(w: u32, h: u32) -> Self {
        let fit = |l: SheetLayout| {
            let (c, r) = l.size();
            let whole = w as usize % c == 0 && h as usize % r == 0;
            let aspect = ((h as f32 / r as f32) / (w as f32 / c as f32).max(1.0)).max(1e-3).ln().abs();
            (!whole, aspect)
        };
        let (a, b) = (fit(SheetLayout::Rows), fit(SheetLayout::Grid));
        if b.0 < a.0 || (b.0 == a.0 && b.1 < a.1) { SheetLayout::Grid } else { SheetLayout::Rows }
    }
}

/// Writes each row's label (see `SHEET_ROWS`) into the label cells of a sheet laid out by
/// `Character::sheet`, for people drawing over it. Sheets read back skip these cells.
pub fn label_sheet(img: &mut RgbaImage) {
    let (cols, rows) = SheetLayout::Rows.size();
    let (cw, ch) = (img.width() as i32 / cols as i32, img.height() as i32 / rows as i32);
    let lw = cw * LABEL_CELLS as i32 - 3;
    if lw < 8 || ch < 6 {
        return;
    }
    let mut dib = crate::win::Dib::new(lw, ch);
    let font = crate::win::pixel_font(9, false);
    for (r, (label, _)) in SHEET_ROWS.iter().enumerate() {
        dib.buffer().fill(0);
        let (_, th) = crate::win::measure_text(dib.dc(), font, label, lw);
        let top = ((ch - th) / 2).max(0);
        crate::win::draw_text(dib.dc(), font, label, crate::win::RECT { left: 0, top, right: lw, bottom: ch }, 0x2B2233);
        let buf = dib.buffer();
        for y in 0..ch {
            for x in 0..lw {
                // Unsmoothed text: a pixel is either untouched (0) or the ink.
                if buf[(y * lw + x) as usize] & 0xFF_FFFF != 0 {
                    img.put_pixel((x + 2) as u32, (r as i32 * ch + y) as u32, image::Rgba([0x2B, 0x22, 0x33, 255]));
                }
            }
        }
    }
    crate::win::delete_font(font);
}

pub fn all_keys() -> Vec<Key> {
    (0..KEY_COUNT as u8).map(|i| unsafe { std::mem::transmute::<u8, Key>(i) }).collect()
}

/// A cell of a sheet cut down to its pose: the empty rows above it and as many empty columns
/// on each side as on the narrower one, so it stays centered. None when the cell is empty.
fn trim_sides(f: Frame) -> Option<Frame> {
    let filled = |x: usize| (0..f.h).any(|y| f.px[y * f.w + x] != 0);
    let left = (0..f.w).position(filled)?;
    let right = f.w - 1 - (0..f.w).rposition(filled)?;
    let top = (0..f.h).position(|y| f.px[y * f.w..(y + 1) * f.w].iter().any(|&c| c != 0))?;
    let m = left.min(right);
    let w = f.w - 2 * m;
    let px = (top..f.h).flat_map(|y| f.px[y * f.w + m..y * f.w + m + w].iter().copied()).collect();
    Some(Frame { w, h: f.h - top, px })
}

fn trim_bottom(mut f: Frame) -> Frame {
    while f.h > 1 && f.px[(f.h - 1) * f.w..].iter().all(|&c| c == 0) {
        f.h -= 1;
        f.px.truncate(f.h * f.w);
    }
    f
}

fn dist2(a: [f32; 3], b: [f32; 3]) -> f32 {
    let (dr, dg, db) = (a[0] - b[0], a[1] - b[1], a[2] - b[2]);
    2.0 * dr * dr + 4.0 * dg * dg + 3.0 * db * db
}

fn nearest(p: &[[f32; 3]], c: [f32; 3]) -> [f32; 3] {
    *p.iter()
        .min_by(|a, b| dist2(**a, c).total_cmp(&dist2(**b, c)))
        .unwrap_or(&c)
}

pub fn kmeans(colors: &[[f32; 3]], k: usize, iters: usize) -> Vec<[f32; 3]> {
    if colors.is_empty() {
        return vec![[0.0; 3]];
    }
    let k = k.min(colors.len());
    // Init: evenly spaced samples by luminance.
    let mut sorted: Vec<[f32; 3]> = colors.to_vec();
    sorted.sort_by(|a, b| (a[0] + a[1] + a[2]).total_cmp(&(b[0] + b[1] + b[2])));
    let mut cent: Vec<[f32; 3]> = (0..k).map(|i| sorted[(i * 2 + 1) * sorted.len() / (2 * k)]).collect();
    for _ in 0..iters {
        let mut sum = vec![[0f32; 4]; k];
        for &c in colors {
            let (bi, _) = cent
                .iter()
                .enumerate()
                .map(|(i, m)| (i, dist2(*m, c)))
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .unwrap();
            let s = &mut sum[bi];
            s[0] += c[0];
            s[1] += c[1];
            s[2] += c[2];
            s[3] += 1.0;
        }
        for (m, s) in cent.iter_mut().zip(&sum) {
            if s[3] > 0.0 {
                *m = [s[0] / s[3], s[1] / s[3], s[2] / s[3]];
            }
        }
    }
    cent
}

// Animation transforms use nearest-neighbour to keep pixels crisp.

fn resize_nn(f: &Frame, w: usize, h: usize) -> Frame {
    let (w, h) = (w.max(1), h.max(1));
    let mut o = Frame::new(w, h);
    for y in 0..h {
        let sy = y * f.h / h;
        for x in 0..w {
            o.px[y * w + x] = f.px[sy * f.w + x * f.w / w];
        }
    }
    o
}

/// Swings the legs: left half of the lower part shifts +a, right half -a.
fn legs(f: &Frame, a: i32) -> Frame {
    let pad = a.unsigned_abs() as usize;
    let mut o = Frame::new(f.w + pad * 2, f.h);
    // Legs swing from the hips: where the gap between them starts, else a fixed guess.
    let (split, mid) = find_crotch(f).map_or((f.h * 62 / 100, f.w as i32 / 2), |(y, x)| (y.max(1) as usize, x + 1));
    for y in 0..f.h as i32 {
        for x in 0..f.w as i32 {
            let c = f.get(x, y);
            if c == 0 {
                continue;
            }
            let shift = if (y as usize) < split {
                0
            } else {
                let t = (y as usize - split + 1) as f32 / (f.h - split) as f32;
                let d = (a as f32 * t).round() as i32;
                if x < mid { d } else { -d }
            };
            o.set(x + pad as i32 + shift, y, c);
        }
    }
    o
}

/// Lifts the whole body by n px (adds empty rows at the bottom).
fn bob(f: &Frame, n: usize) -> Frame {
    let mut o = Frame::new(f.w, f.h + n);
    o.px[..f.px.len()].copy_from_slice(&f.px);
    o
}

/// Adds the party hat's cone above its brim: the first run of brim colors at least 4 px
/// long near the top. Grows the frame upward if there is no room. Frames without a level brim
/// (lying down) are left as they are.
fn party_cone(f: &Frame) -> Frame {
    let (m, y) = (palette(b'M'), palette(b'Y'));
    let brim = (0..f.h * 35 / 100).find_map(|row| {
        let mut run = 0;
        for x in 0..f.w {
            if matches!(f.px[row * f.w + x], c if c == m || c == y) {
                run += 1;
                if run >= 4 {
                    let mut end = x;
                    while end + 1 < f.w && matches!(f.px[row * f.w + end + 1], c if c == m || c == y) {
                        end += 1;
                    }
                    return Some((row, (x + 1 - run + end) / 2));
                }
            } else {
                run = 0;
            }
        }
        None
    });
    let Some((row, cx)) = brim else { return f.clone() };
    let cone = crate::look::PARTY_CONE;
    let grow = cone.len().saturating_sub(row);
    let mut o = Frame::new(f.w, f.h + grow);
    o.px[grow * f.w..].copy_from_slice(&f.px);
    let top = row + grow - cone.len();
    for (r, line) in cone.iter().enumerate() {
        let half = line.len() / 2;
        for (i, b) in line.bytes().enumerate() {
            let x = cx as i32 + i as i32 - half as i32;
            let c = palette(b);
            if c != 0 && x >= 0 && (x as usize) < f.w {
                o.px[(top + r) * f.w + x as usize] = c;
            }
        }
    }
    o
}

/// Rotates 90° clockwise (sleeping), head to the right.
fn rotate90(f: &Frame) -> Frame {
    let mut o = Frame::new(f.h, f.w);
    for y in 0..f.h {
        for x in 0..f.w {
            o.px[x * o.w + (f.h - 1 - y)] = f.px[y * f.w + x];
        }
    }
    trim_bottom(o)
}

/// Rotates 90 degrees counter-clockwise: a right-facing body ends up head-up.
fn rotate_ccw(f: &Frame) -> Frame {
    let mut o = Frame::new(f.h, f.w);
    for y in 0..f.h {
        for x in 0..f.w {
            o.px[(f.w - 1 - x) * o.w + y] = f.px[y * f.w + x];
        }
    }
    o
}

fn rotate(f: &Frame, deg: f32) -> Frame {
    let (s, c) = deg.to_radians().sin_cos();
    let (w, h) = (f.w as f32, f.h as f32);
    let ow = (w * c.abs() + h * s.abs()).ceil() as usize + 1;
    let oh = (w * s.abs() + h * c.abs()).ceil() as usize + 1;
    let (cx, cy) = (w / 2.0, h / 2.0);
    let (ocx, ocy) = (ow as f32 / 2.0, oh as f32 / 2.0);
    let mut o = Frame::new(ow, oh);
    for y in 0..oh {
        for x in 0..ow {
            let (dx, dy) = (x as f32 + 0.5 - ocx, y as f32 + 0.5 - ocy);
            let sx = c * dx + s * dy + cx;
            let sy = -s * dx + c * dy + cy;
            o.px[y * ow + x] = f.get(sx.floor() as i32, sy.floor() as i32);
        }
    }
    trim_bottom(o)
}

fn flip_h(f: &Frame) -> Frame {
    let mut o = Frame::new(f.w, f.h);
    for y in 0..f.h {
        for x in 0..f.w {
            o.px[y * f.w + (f.w - 1 - x)] = f.px[y * f.w + x];
        }
    }
    o
}

fn flip_v(f: &Frame) -> Frame {
    let mut o = Frame::new(f.w, f.h);
    for y in 0..f.h {
        o.px[(f.h - 1 - y) * f.w..(f.h - y) * f.w].copy_from_slice(&f.px[y * f.w..(y + 1) * f.w]);
    }
    trim_bottom(o)
}

/// People whose arms cannot be moved (photo with hands in front): whole-body moves only.
fn body_only_poses(fs: &mut FrameSet, base: &Frame, unit: usize, swing: i32) {
    let (w, h) = (base.w, base.h);
    fs.set(Key::Yawn, stretch_v(base, 104));
    fs.set(Key::Stretch, stretch_v(base, 107));
    fs.set(Key::Nod, nod(base, unit * 2));
    fs.alias(Key::RubEyes, Key::Nod);
    fs.alias(Key::Spoon, Key::Nod);
    fs.alias(Key::Shy, Key::Nod);
    fs.set(Key::Wave0, skew(base, swing));
    fs.set(Key::Wave1, skew(base, -swing));
    fs.alias(Key::Scrub0, Key::Wave0);
    fs.alias(Key::Scrub1, Key::Wave1);
    fs.alias(Key::Tilt, Key::Wave0);
    fs.alias(Key::Comb, Key::Wave0);
    fs.alias(Key::Pose, Key::Wave1);
    fs.alias(Key::Selfie, Key::Wave0);
    fs.alias(Key::Reach, Key::Wave0);
    fs.set(Key::Angry, resize_nn(base, w * 104 / 100, h * 97 / 100));
    fs.set(Key::Type0, nod(base, unit));
    fs.alias(Key::Type1, Key::Stand);
    fs.set(Key::ArmsUp, stretch_v(base, 108));
    fs.set(Key::ArmsOut, resize_nn(base, w * 108 / 100, h * 98 / 100));
    fs.set(Key::Squat, squat(base));
    fs.alias(Key::Pad0, Key::Stand);
    fs.set(Key::Pad1, bob(base, unit));
    fs.set(Key::Lift, stretch_v(base, 105));
    fs.set(Key::Tree, legs(base, -swing));
    fs.set(Key::Tired, skew(&stretch_v(base, 93), 1));
    fs.alias(Key::BellyUp, Key::Lie);
    fs.alias(Key::Lick, Key::Happy);
    fs.alias(Key::Cry0, Key::Sad);
    fs.set(Key::Cry1, nod(&stretch_v(base, 96), unit * 2));
    fs.set(Key::ChinRest, stretch_v(base, 94));
}

/// Brightness 0..255 of a premultiplied pixel.
fn lum(c: u32) -> f32 {
    let a = (c >> 24) as f32;
    if a < 1.0 {
        return 0.0;
    }
    let k = 255.0 / a;
    (0.299 * ((c >> 16) & 255) as f32 + 0.587 * ((c >> 8) & 255) as f32 + 0.114 * (c & 255) as f32) * k
}

/// Opaque runs (start, end inclusive) of a row, ignoring specks narrower than `min`.
fn row_runs(f: &Frame, y: i32, min: i32) -> Vec<(i32, i32)> {
    let mut out = Vec::new();
    let mut start = None;
    for x in 0..=f.w as i32 {
        let on = x < f.w as i32 && f.get(x, y) >> 24 >= 0x80;
        match (on, start) {
            (true, None) => start = Some(x),
            (false, Some(s)) => {
                if x - s >= min {
                    out.push((s, x - 1));
                }
                start = None;
            }
            _ => {}
        }
    }
    out
}

/// Head rows of a standing figure: (top, neck).
fn head_rows(f: &Frame) -> (usize, usize) {
    let top = (0..f.h).find(|&y| row_span(f, y).is_some()).unwrap_or(0);
    let (from, to) = (top + f.h / 20, (top + f.h * 45 / 100).min(f.h.saturating_sub(1)));
    let width = |y: usize| row_span(f, y).map(|(l, r)| r - l + 1).unwrap_or(i32::MAX);
    let neck = (from..=to.max(from)).min_by_key(|&y| width(y)).unwrap_or(f.h / 4);
    (top, neck)
}

type Boxi = (i32, i32, i32, i32);

/// The eyes in a photo figure's face: small dark spots with skin around them, as a level
/// pair (front and three-quarter views) or a single one (side view). Boxes are (x0, y0, x1, y1)
/// with exclusive ends. Empty when no face shows (back view) or the face is too small.
fn find_eyes(f: &Frame) -> Vec<Boxi> {
    let (top, neck) = head_rows(f);
    let hh = neck as i32 - top as i32;
    if hh < 7 {
        return Vec::new();
    }
    let (y0, y1) = (top as i32 + hh * 25 / 100, top as i32 + hh * 62 / 100);
    let mut skin: Vec<f32> = Vec::new();
    for y in y0..y1 {
        if let Some((l, r)) = row_span(f, y as usize) {
            let q = (r - l) / 4;
            for x in l + q..=r - q {
                let c = f.get(x, y);
                if c >> 24 >= 0xC0 {
                    skin.push(lum(c));
                }
            }
        }
    }
    if skin.len() < 8 {
        return Vec::new();
    }
    skin.sort_by(|a, b| a.total_cmp(b));
    let light = skin[skin.len() * 7 / 10];
    if light < 70.0 {
        return Vec::new();
    }
    let dark = |x: i32, y: i32| {
        let c = f.get(x, y);
        c >> 24 >= 0xC0 && lum(c) < light * 0.6
    };
    let (w, h) = (f.w as i32, f.h as i32);
    let mut seen = vec![false; f.w * f.h];
    let mut blobs: Vec<(Boxi, i32, f32)> = Vec::new();
    for y in y0..y1 {
        let Some((l, r)) = row_span(f, y as usize) else { continue };
        for x in l + 1..r {
            if seen[(y * w + x) as usize] || !dark(x, y) {
                continue;
            }
            let mut stack = vec![(x, y)];
            seen[(y * w + x) as usize] = true;
            let (mut bx0, mut by0, mut bx1, mut by1, mut n, mut sum) = (x, y, x, y, 0, 0.0);
            while let Some((cx, cy)) = stack.pop() {
                n += 1;
                sum += lum(f.get(cx, cy));
                (bx0, by0, bx1, by1) = (bx0.min(cx), by0.min(cy), bx1.max(cx), by1.max(cy));
                for (nx, ny) in [(cx + 1, cy), (cx - 1, cy), (cx, cy + 1), (cx, cy - 1)] {
                    if nx >= 0 && ny >= y0 && nx < w && ny < y1.min(h) && !seen[(ny * w + nx) as usize] && dark(nx, ny) {
                        seen[(ny * w + nx) as usize] = true;
                        stack.push((nx, ny));
                    }
                }
            }
            blobs.push(((bx0, by0, bx1 + 1, by1 + 1), n, sum / n as f32));
        }
    }
    let span_w = |y: i32| row_span(f, y as usize).map(|(l, r)| r - l + 1).unwrap_or(1);
    // Small, inside the face (not its outline or the hair), with light skin on both sides.
    let skin_at = |x: i32, y: i32| {
        let c = f.get(x, y);
        c >> 24 >= 0xC0 && lum(c) >= light * 0.75
    };
    let eye_like = |b: &(Boxi, i32, f32)| {
        let ((x0, by0, x1, by1), _, _) = *b;
        let cy = (by0 + by1) / 2;
        let sw = span_w(cy);
        let Some((l, r)) = row_span(f, cy as usize) else { return false };
        let reach = (sw / 6).max(2);
        x1 - x0 <= (sw * 3 / 10).max(2)
            && by1 - by0 <= (hh / 4).max(2)
            && x0 > l
            && x1 <= r
            && (1..=reach).any(|d| skin_at(x0 - d, cy))
            && (1..=reach).any(|d| skin_at(x1 - 1 + d, cy))
    };
    let cands: Vec<(Boxi, i32, f32)> = blobs.into_iter().filter(eye_like).collect();
    let score = |b: &(Boxi, i32, f32)| b.1 as f32 * (1.0 + (light - b.2) / light);
    let mut pairs: Vec<(usize, usize, f32)> = Vec::new();
    for i in 0..cands.len() {
        for j in i + 1..cands.len() {
            let (a, b) = (cands[i].0, cands[j].0);
            let (cya, cyb) = ((a.1 + a.3) as f32 / 2.0, (b.1 + b.3) as f32 / 2.0);
            let (cxa, cxb) = ((a.0 + a.2) as f32 / 2.0, (b.0 + b.2) as f32 / 2.0);
            let sw = span_w(((cya + cyb) / 2.0) as i32) as f32;
            let sep = (cxa - cxb).abs();
            let size = (cands[i].1.min(cands[j].1) as f32) / (cands[i].1.max(cands[j].1) as f32);
            if (cya - cyb).abs() <= (hh as f32 * 0.08).max(1.5) && sep >= sw * 0.14 && sep <= sw * 0.7 && size >= 0.3 {
                pairs.push((i, j, score(&cands[i]) + score(&cands[j])));
            }
        }
    }
    pairs.sort_by(|a, b| b.2.total_cmp(&a.2));
    if let Some(&(i, j, best)) = pairs.first() {
        // Eyebrows make a similar pair just above the eyes: take the lower of two close pairs.
        let cy = |k: usize| (cands[k].0 .1 + cands[k].0 .3) / 2;
        let below = pairs.iter().find(|p| p.2 >= best * 0.45 && cy(p.0) > cy(i) && cy(p.0) - cy(i) <= (hh / 4).max(2));
        let (i, j) = below.map_or((i, j), |p| (p.0, p.1));
        let mut v = vec![cands[i].0, cands[j].0];
        v.sort_by_key(|b| b.0);
        return v;
    }
    cands.iter().max_by(|a, b| score(a).total_cmp(&score(b))).filter(|b| b.1 >= 2).map(|b| vec![b.0]).unwrap_or_default()
}

/// The same frame with the eyes closed: each eye (with its whites) is covered by eyelid skin
/// and drawn as a dark lash line.
fn shut_eyes(f: &Frame, eyes: &[Boxi]) -> Frame {
    let mut o = f.clone();
    for &(x0, y0, x1, y1) in eyes {
        let (ew, eh) = (x1 - x0, y1 - y0);
        let (gx, gy) = ((ew / 2).max(1), (eh / 3).max(1));
        let (bx0, by0, bx1, by1) = (x0 - gx, y0 - gy, x1 + gx, y1 + gy);
        let mut lid: Vec<u32> = (bx0..bx1).flat_map(|x| [f.get(x, by0 - 1), f.get(x, by1)]).filter(|c| c >> 24 >= 0xC0).collect();
        lid.sort_by(|a, b| lum(*b).total_cmp(&lum(*a)));
        let Some(&skin) = lid.get(lid.len() / 3) else { continue };
        let lash = (x0..x1).flat_map(|x| (y0..y1).map(move |y| (x, y))).map(|(x, y)| f.get(x, y)).min_by(|a, b| lum(*a).total_cmp(&lum(*b))).unwrap_or(0xFF20_1810);
        for y in by0..by1 {
            for x in bx0..bx1 {
                if f.get(x, y) >> 24 >= 0x80 {
                    o.set(x, y, skin);
                }
            }
        }
        let ly = y0 + eh * 2 / 3;
        for x in x0 - gx / 2..x1 + gx / 2 {
            let end = x == x0 - gx / 2 || x == x1 + gx / 2 - 1;
            o.set(x, if end && ew >= 3 { ly - 1 } else { ly }, lash);
        }
    }
    o
}

/// Where the legs part: (first row of the gap between them, its column). None for a dress,
/// a side view or legs drawn together.
/// Pixels of `f` that `base` leaves empty, with both frames standing on the same spot (feet at
/// bottom center).
fn added(f: &Frame, base: &Frame) -> Vec<bool> {
    let dx = base.w as i32 / 2 - f.w as i32 / 2;
    let dy = base.h as i32 - f.h as i32;
    (0..f.w * f.h)
        .map(|i| {
            let (x, y) = ((i % f.w) as i32, (i / f.w) as i32);
            f.px[i] >> 24 >= 0x80 && base.get(x + dx, y + dy) >> 24 < 0x80
        })
        .collect()
}

/// The pixels set in `mask` joined to `seed` (8-connected).
fn blob(mask: &[bool], w: usize, seed: usize) -> Vec<usize> {
    let h = mask.len() / w;
    let mut seen = vec![false; mask.len()];
    let mut out = Vec::new();
    let mut stack = vec![seed];
    seen[seed] = true;
    while let Some(i) = stack.pop() {
        out.push(i);
        let (x, y) = ((i % w) as i32, (i / w) as i32);
        for (ox, oy) in [(-1, -1), (0, -1), (1, -1), (-1, 0), (1, 0), (-1, 1), (0, 1), (1, 1)] {
            let (nx, ny) = (x + ox, y + oy);
            if nx >= 0 && ny >= 0 && (nx as usize) < w && (ny as usize) < h {
                let j = ny as usize * w + nx as usize;
                if mask[j] && !seen[j] {
                    seen[j] = true;
                    stack.push(j);
                }
            }
        }
    }
    out
}

/// The limb `pose` holds out that `base` does not: the blob of added pixels holding the most
/// forward one in rows `rows`. Returns the blob and its root (the pixel farthest from the tip,
/// where it leaves the body), or None when there is no clear limb.
fn limb(pose: &Frame, base: &Frame, rows: std::ops::Range<usize>) -> Option<(Vec<usize>, usize)> {
    let mask = added(pose, base);
    let w = pose.w;
    let tip = rows.flat_map(|y| (w / 2..w).map(move |x| y * w + x)).filter(|&i| mask[i]).max_by_key(|&i| (i % w, usize::MAX - i))?;
    let part = blob(&mask, w, tip);
    let solid = pose.px.iter().filter(|&&c| c >> 24 >= 0x80).count();
    let d2 = |i: usize| {
        let (dx, dy) = ((i % w) as f32 - (tip % w) as f32, (i / w) as f32 - (tip / w) as f32);
        dx * dx + dy * dy
    };
    let root = *part.iter().max_by(|&&a, &&b| d2(a).total_cmp(&d2(b)))?;
    let long = d2(root).sqrt() >= pose.h as f32 * 0.12;
    // A limb held out never reaches the ground: that would be the leg the figure stands on.
    let aloft = part.iter().all(|&i| i / w + 1 < pose.h);
    (part.len() >= 6 && part.len() * 10 <= solid * 3 && long && aloft).then_some((part, root))
}

/// The front leg of a standing figure, below the gap between its legs (or, when the legs touch,
/// the front half below the hips), and its hip.
fn front_leg(f: &Frame) -> Option<(Vec<usize>, usize)> {
    let (cy, gx) = find_crotch(f).unwrap_or((f.h as i32 * 62 / 100, f.w as i32 / 2 - 1));
    let w = f.w;
    let below = |i: usize| (i / w) as i32 >= cy && (i % w) as i32 > gx;
    let mask: Vec<bool> = (0..f.px.len()).map(|i| below(i) && f.px[i] >> 24 >= 0x80).collect();
    let bottom = (0..f.h).rev().find(|&y| (0..w).any(|x| mask[y * w + x]))?;
    let seed = (0..w).map(|x| bottom * w + x).find(|&i| mask[i])?;
    let part = blob(&mask, w, seed);
    let top = part.iter().map(|&i| i / w).min()?;
    let xs: Vec<usize> = part.iter().filter(|&&i| i / w == top).map(|&i| i % w).collect();
    let hip = top * w + xs.iter().sum::<usize>() / xs.len().max(1);
    Some((part, hip))
}

/// Takes the raised arm off the `Reach` frame and the front leg off the `Leg` frame, so the
/// giant arm or leg drawn under the pet can leave from the shoulder or hip in a straight line.
/// Returns those points as frame px (forward from the center, up from the feet), with the color
/// the limb wears there.
type LimbRoot = Option<((f32, f32), u32)>;

fn strip_limbs(frames: &mut Vec<Frame>, map: &mut [u8; KEY_COUNT]) -> (LimbRoot, LimbRoot) {
    let at = |f: &Frame, i: usize| ((i % f.w) as f32 + 0.5 - f.w as f32 / 2.0, (f.h - i / f.w) as f32 - 0.5);
    let cut = |frames: &mut Vec<Frame>, map: &mut [u8; KEY_COUNT], k: Key, found: Option<(Vec<usize>, usize)>| {
        let (part, root) = found?;
        let mut f = frames[map[k as usize] as usize].clone();
        let p = at(&f, root);
        let cloth = limb_color(&f, &part, root);
        for i in part {
            f.px[i] = 0;
        }
        map[k as usize] = frames.len() as u8;
        frames.push(f);
        Some((p, cloth))
    };
    let get = |frames: &[Frame], map: &[u8; KEY_COUNT], k: Key| frames[map[k as usize] as usize].clone();
    let reach = (map[Key::Reach as usize] != map[Key::Stand as usize])
        .then(|| {
            let pose = get(frames, map, Key::Reach);
            let rows = 0..pose.h * 3 / 4;
            // Animals reach from sitting: the smaller of the two differences is the paw.
            [Key::Stand, Key::Sit]
                .iter()
                .filter_map(|&b| limb(&pose, &get(frames, map, b), rows.clone()))
                .min_by_key(|(part, _)| part.len())
                // An upright figure's arm never leaves it at the legs.
                .filter(|&(_, root)| pose.h * 10 < pose.w * 13 || root / pose.w < pose.h * 6 / 10)
        })
        .flatten();
    let reach = cut(frames, map, Key::Reach, reach);
    let leg = if map[Key::Leg as usize] != map[Key::Stand as usize] {
        let pose = get(frames, map, Key::Leg);
        limb(&pose, &get(frames, map, Key::Stand), pose.h / 2..pose.h)
    } else {
        front_leg(&get(frames, map, Key::Stand))
    };
    let leg = cut(frames, map, Key::Leg, leg);
    if leg.is_none() && map[Key::Leg as usize] == map[Key::Stand as usize] {
        map[Key::Leg as usize] = map[Key::Tree as usize];
    }
    (reach, leg)
}

/// The most common color of a limb near its root (the third of it closest to the body), leaving
/// out the dark outline.
fn limb_color(f: &Frame, part: &[usize], root: usize) -> u32 {
    let w = f.w;
    let d2 = |i: usize| {
        let (dx, dy) = ((i % w) as i32 - (root % w) as i32, (i / w) as i32 - (root / w) as i32);
        dx * dx + dy * dy
    };
    let mut near: Vec<usize> = part.to_vec();
    near.sort_by_key(|&i| d2(i));
    near.truncate((near.len() / 3).max(1));
    // Only pixels inside the limb count: its edge is the outline, whatever the cloth's shade.
    let inside: std::collections::HashSet<usize> = part.iter().copied().collect();
    let interior = |i: usize| {
        let (x, y) = (i % w, i / w);
        x > 0 && y > 0 && [i - 1, i + 1, i - w, i + w].iter().all(|j| inside.contains(j))
    };
    let mut count: std::collections::HashMap<u32, usize> = std::collections::HashMap::new();
    for &i in near.iter().filter(|&&i| interior(i)) {
        *count.entry(f.px[i] | 0xFF00_0000).or_default() += 1;
    }
    // 0: the limb is too thin to tell.
    count.into_iter().max_by_key(|&(c, n)| (n, c)).map_or(0, |(c, _)| c)
}

fn find_crotch(f: &Frame) -> Option<(i32, i32)> {
    let bottom = (0..f.h).rev().find(|&y| row_span(f, y).is_some())? as i32;
    let h = f.h as i32;
    let start = bottom - (h / 20).max(1);
    let gap_near = |y: i32, near: f32| -> Option<i32> {
        let runs = row_runs(f, y, 1);
        let (l, r) = (runs.first()?.0, runs.last()?.1);
        let span = (r - l + 1) as f32;
        runs.windows(2)
            .map(|p| (p[0].1 + p[1].0 + 1) / 2)
            .filter(|&g| ((g - l) as f32 / span - 0.5).abs() < 0.22 && (g as f32 - near).abs() <= span * 0.25)
            .min_by(|a, b| (*a as f32 - near).abs().total_cmp(&(*b as f32 - near).abs()))
    };
    let mut g = gap_near(start, f.w as f32 / 2.0)?;
    let mut y = start;
    while y > h * 40 / 100 {
        match gap_near(y - 1, g as f32) {
            Some(n) if (n - g).abs() <= 2 => {
                g = n;
                y -= 1;
            }
            _ => break,
        }
    }
    // Short legs count too (chubby or chibi figures).
    (bottom - y >= (h * 7 / 100).max(3)).then_some((y, g))
}

/// Where the eyes of a standing figure are: the eyes found in the face, else a bit less than
/// halfway from the top of the head to the neck (the narrowest row under the head). Returns
/// (head center x from the frame center, half the eye gap, y from the top), in frame px.
fn eye_spot(f: &Frame) -> (f32, f32, f32) {
    let eyes = find_eyes(f);
    if let (Some(a), Some(b)) = (eyes.first(), eyes.last()) {
        let cx = (a.0 + b.2) as f32 / 2.0 - f.w as f32 / 2.0;
        let gap = (((b.0 + b.2) - (a.0 + a.2)) as f32 / 4.0).max(1.0);
        return (cx, gap, (a.1 + a.3) as f32 / 2.0);
    }
    let (top, neck) = head_rows(f);
    let ey = top + (neck - top) * 45 / 100;
    let (l, r) = row_span(f, ey).unwrap_or((0, f.w as i32 - 1));
    let cx = (l + r) as f32 / 2.0 + 0.5 - f.w as f32 / 2.0;
    (cx, (r - l + 1) as f32 * 0.22, ey as f32)
}

/// Lowers the head: the top third of the body moves down by n px.
fn nod(f: &Frame, n: usize) -> Frame {
    let cut = f.h / 3;
    let mut o = f.clone();
    for y in 0..(cut + n).min(f.h) {
        for x in 0..f.w {
            let c = if y >= n { f.px[(y - n) * f.w + x] } else { 0 };
            // Below the original head line, keep the body where the lowered head is transparent.
            if y < cut || c != 0 {
                o.px[y * f.w + x] = c;
            }
        }
    }
    o
}

/// Stretches vertically to pct percent of the height.
fn stretch_v(f: &Frame, pct: usize) -> Frame {
    resize_nn(f, f.w, f.h * pct / 100)
}

/// Leans the body sideways: the top row moves k px, the feet stay.
fn skew(f: &Frame, k: i32) -> Frame {
    let pad = k.unsigned_abs() as usize;
    let mut o = Frame::new(f.w + pad * 2, f.h);
    for y in 0..f.h {
        let off = (k as f32 * (1.0 - y as f32 / f.h as f32)).round() as i32;
        for x in 0..f.w {
            let c = f.px[y * f.w + x];
            if c != 0 {
                o.set(x as i32 + pad as i32 + off, y as i32, c);
            }
        }
    }
    o
}

/// Where the legs of an upright figure start (frame row) and the x between them.
fn hips(f: &Frame) -> (usize, i32) {
    find_crotch(f).map_or((f.h * 62 / 100, f.w as i32 / 2), |(y, x)| (y.max(1) as usize, x))
}

/// The most common opaque color among `rows` of `f`, other than `skip`.
fn main_color(f: &Frame, rows: std::ops::Range<usize>, skip: u32) -> Option<u32> {
    let mut count: Vec<(u32, usize)> = Vec::new();
    for y in rows.filter(|&y| y < f.h) {
        for &c in &f.px[y * f.w..(y + 1) * f.w] {
            if c >> 24 < 0x80 || c == skip {
                continue;
            }
            match count.iter_mut().find(|e| e.0 == c) {
                Some(e) => e.1 += 1,
                None => count.push((c, 1)),
            }
        }
    }
    count.into_iter().max_by_key(|e| e.1).map(|e| e.0)
}

/// Front view of an upright figure sitting cross-legged on the floor: the legs below the hips
/// become a wide, low lap in the trousers' color with a shoe at each end; the body above
/// stays as it is.
fn seated(f: &Frame) -> Frame {
    let (split, _) = hips(f);
    let Some((l, r)) = (0..split).rev().find_map(|y| row_span(f, y)) else { return f.clone() };
    let legs = f.h - split;
    let outline = f.get(l, split as i32 - 1);
    let pants = main_color(f, split..split + legs * 2 / 3, outline).unwrap_or(outline);
    let shoe = main_color(f, f.h.saturating_sub(2)..f.h, outline).unwrap_or(outline);
    let hip_w = (r - l + 1) as usize;
    let lap_h = (legs * 40 / 100).max(4);
    let lap_w = (hip_w * 17 / 10).max(hip_w + 4);
    let w = f.w.max(lap_w + 2);
    let dx = (w - f.w) / 2;
    let mut o = Frame::new(w, split + lap_h);
    for y in 0..split {
        o.px[y * w + dx..y * w + dx + f.w].copy_from_slice(&f.px[y * f.w..(y + 1) * f.w]);
    }
    let cx = (l + r) as f32 / 2.0 + dx as f32;
    let shoe_w = (hip_w / 5).max(2) as i32;
    for y in 0..lap_h {
        // Widens from the hips to the knees over the first third, rounded at the bottom.
        let grow = (y as f32 / (lap_h as f32 / 3.0)).min(1.0);
        let mut half = hip_w as f32 / 2.0 + (lap_w - hip_w) as f32 / 2.0 * grow;
        if y + 1 == lap_h {
            half -= 1.0;
        }
        let (x0, x1) = ((cx - half).round() as i32, (cx + half).round() as i32);
        for x in x0..=x1 {
            let edge = x == x0 || x == x1 || y + 1 == lap_h;
            let near_end = (x - x0 < shoe_w + 1 || x1 - x < shoe_w + 1) && y + 3 >= lap_h;
            let c = if edge { outline } else if near_end { shoe } else { pants };
            o.set(x, (split + y) as i32, c);
        }
    }
    // The crossed shins: a fold line across the middle of the lap.
    let fold = split + lap_h * 55 / 100;
    for x in (cx - lap_w as f32 / 4.0).round() as i32..=(cx + lap_w as f32 / 4.0).round() as i32 {
        o.set(x, fold as i32, outline);
    }
    o
}

/// Colors of an upright figure's lower body: outline, trousers and shoes, with the hips row,
/// the hips span (frame x) and the leg length.
struct LegPaint {
    outline: u32,
    pants: u32,
    shoe: u32,
    split: usize,
    hips: (i32, i32),
    legs: usize,
}

fn leg_paint(f: &Frame) -> Option<LegPaint> {
    let (split, _) = hips(f);
    let (l, _) = (0..split).rev().find_map(|y| row_span(f, y))?;
    let legs = f.h - split;
    let outline = f.get(l, split as i32 - 1);
    let pants = main_color(f, split..split + legs * 2 / 3, outline).unwrap_or(outline);
    let shoe = main_color(f, f.h.saturating_sub(2)..f.h, outline).unwrap_or(outline);
    let hips = row_span(f, split).unwrap_or((l, l + 1));
    Some(LegPaint { outline, pants, shoe, split, hips, legs })
}

/// A box in the trousers' color with an outline (`rows` and `cols` inclusive), its last `shoe`
/// rows in the shoes' color: a leg seen end-on or upright.
fn leg_box(o: &mut Frame, p: &LegPaint, cols: (i32, i32), rows: (i32, i32), shoe: i32) {
    for y in rows.0..=rows.1 {
        for x in cols.0..=cols.1 {
            // Rounded top corners.
            if y == rows.0 && (x == cols.0 || x == cols.1) {
                continue;
            }
            let edge = x == cols.0 || x == cols.1 || y == rows.0 || y == rows.1;
            let c = if edge { p.outline } else if y > rows.1 - 1 - shoe { p.shoe } else { p.pants };
            o.set(x, y, c);
        }
    }
}

/// Front view sitting on the floor with the right-hand knee drawn up toward the chest: the lap
/// of `seated` with an upright shin and knee standing in front of that side of the body.
fn knee_up(f: &Frame) -> Frame {
    let mut o = seated(f);
    let Some(p) = leg_paint(f) else { return o };
    let dx = (o.w as i32 - f.w as i32) / 2;
    let (l, r) = (p.hips.0 + dx, p.hips.1 + dx);
    let leg_w = ((r - l + 1) / 2).max(3);
    let bottom = o.h as i32 - 1;
    let top = p.split as i32 - (p.legs as i32 * 35 / 100);
    leg_box(&mut o, &p, (r - leg_w + 1, r + 1), (top, bottom), 2);
    o
}

/// Front view leaning back on the hands, legs stretched out toward the viewer: the legs drawn
/// short (seen end-on) ending in the shoes, the arms set out to the sides as the caller posed.
fn lean_back(f: &Frame) -> Frame {
    let Some(p) = leg_paint(f) else { return f.clone() };
    let body = resize_nn(&Frame { w: f.w, h: p.split, px: f.px[..p.split * f.w].to_vec() }, f.w, p.split * 94 / 100);
    let low = (p.legs * 28 / 100).max(4);
    let mut o = Frame::new(f.w, body.h + low);
    o.px[..body.h * f.w].copy_from_slice(&body.px);
    let (l, r) = p.hips;
    let mid = (l + r) / 2;
    let top = body.h as i32;
    let bottom = o.h as i32 - 1;
    // The soles face the viewer at the ends of the legs: a shoe-colored row near the bottom.
    leg_box(&mut o, &p, (l, mid), (top - 1, bottom), 1);
    leg_box(&mut o, &p, (mid, r), (top - 1, bottom), 1);
    o
}

/// Front view with both legs folded to the right-hand side: a lap reaching out on that side
/// only, shoes at its end, the body leaning a little the other way.
fn side_sit(f: &Frame) -> Frame {
    let Some(p) = leg_paint(f) else { return f.clone() };
    let lap_h = (p.legs * 40 / 100).max(5);
    let (l, r) = p.hips;
    let reach = ((r - l + 1) * 35 / 100).max(2);
    let w = (f.w as i32 + 2 * reach + 2) as usize;
    let dx = (w as i32 - f.w as i32) / 2;
    let body = skew(&Frame { w: f.w, h: p.split, px: f.px[..p.split * f.w].to_vec() }, -1);
    let mut o = Frame::new(w, p.split + lap_h);
    let bx = dx - (body.w as i32 - f.w as i32) / 2;
    for y in 0..body.h {
        for x in 0..body.w {
            let c = body.px[y * body.w + x];
            if c != 0 {
                o.set(x as i32 + bx, y as i32, c);
            }
        }
    }
    let top = p.split as i32;
    let bottom = o.h as i32 - 1;
    // Thighs across under the body, then the shins tucked back along the floor.
    leg_box(&mut o, &p, (l + dx, r + dx + reach), (top, bottom), 0);
    let shoe_w = ((r - l + 1) / 4).max(2);
    for y in bottom - 2..bottom {
        for x in r + dx + reach - shoe_w..r + dx + reach {
            o.set(x, y, p.shoe);
        }
    }
    o
}

/// Kneeling upright, seen a little from the side: the thighs straight down to the knees on the
/// floor, the shins and shoes reaching back behind them, the body above turned slightly.
fn kneel(f: &Frame) -> Frame {
    let Some(p) = leg_paint(f) else { return f.clone() };
    let thigh = (p.legs * 55 / 100).max(3);
    let (l, r) = p.hips;
    let shin = ((r - l + 1) * 9 / 10).max(4);
    let body = skew(&Frame { w: f.w, h: p.split + thigh, px: f.px[..(p.split + thigh) * f.w].to_vec() }, 1);
    let pad = shin as usize + 1;
    let mut o = Frame::new(body.w + pad, body.h + 1);
    for y in 0..body.h {
        for x in 0..body.w {
            let c = body.px[y * body.w + x];
            if c != 0 {
                o.set((x + pad) as i32, y as i32, c);
            }
        }
    }
    // The near shin seen from the side: a low bar along the floor behind the knees, ending in
    // the shoe's sole.
    let bottom = o.h as i32 - 1;
    let knee_x = l + pad as i32 + 1;
    for y in bottom - 2..=bottom {
        for x in knee_x - shin..=knee_x {
            let edge = y == bottom - 2 || y == bottom || x == knee_x - shin;
            let c = if edge { p.outline } else if x < knee_x - shin + 3 { p.shoe } else { p.pants };
            o.set(x, y, c);
        }
    }
    // Knees resting on the floor: the legs' bottom edge closed off.
    for x in l + pad as i32..=r + pad as i32 + 1 {
        if o.get(x, bottom - 1) != 0 {
            o.set(x, bottom, p.outline);
        }
    }
    o
}

/// Front view of an upright figure sitting on an edge with the legs hanging: the thighs come
/// toward the viewer as a short band in the trousers' color, the shins hang down from it.
/// `step` swings one shin forward (drawn shorter): -1 the left one, 1 the right one.
fn perched(f: &Frame, step: i32) -> Frame {
    let (split, mid) = hips(f);
    let Some((l, r)) = (0..split).rev().find_map(|y| row_span(f, y)) else { return f.clone() };
    let legs = f.h - split;
    let outline = f.get(l, split as i32 - 1);
    let pants = main_color(f, split..split + legs * 2 / 3, outline).unwrap_or(outline);
    let knee = split + legs * 45 / 100;
    let shin = f.h - knee;
    let band = (legs * 22 / 100).max(3);
    // Measured on the legs: the row above the hips may have the hands beside it.
    let (ll, lr) = row_span(f, split).unwrap_or((l, r));
    let half = ((lr - ll) / 2 + 1).max(2);
    let w = f.w.max(2 * half as usize + 3);
    let dx = ((w - f.w) / 2) as i32;
    let mut o = Frame::new(w, split + band + shin);
    for y in 0..split {
        for x in 0..f.w {
            o.px[y * w + x + dx as usize] = f.px[y * f.w + x];
        }
    }
    let cx = (ll + lr) / 2 + dx;
    for y in 0..band {
        for x in cx - half..=cx + half {
            let edge = x == cx - half || x == cx + half || y + 1 == band;
            o.set(x, (split + y) as i32, if edge { outline } else { pants });
        }
    }
    for x in 0..f.w {
        let side = if (x as i32) < mid { -1 } else { 1 };
        let len = if step == side { shin * 3 / 4 } else { shin }.max(1);
        for y in 0..len {
            let c = f.px[(knee + y * shin / len) * f.w + x];
            if c != 0 {
                o.set(x as i32 + dx, (split + band + y) as i32, c);
            }
        }
    }
    o
}

/// Knees bent: the legs are squashed and spread, the upper body is unchanged.
fn squat(f: &Frame) -> Frame {
    let hip = f.h * 60 / 100;
    let low = ((f.h - hip) * 55 / 100).max(1);
    let w2 = f.w * 120 / 100 + 1;
    let dx = (w2 - f.w) / 2;
    let mut o = Frame::new(w2, hip + low);
    for y in 0..hip {
        o.px[y * w2 + dx..y * w2 + dx + f.w].copy_from_slice(&f.px[y * f.w..(y + 1) * f.w]);
    }
    for y in 0..low {
        let sy = (hip + y * (f.h - hip) / low) as i32;
        for x in 0..w2 {
            let sx = (x as f32 - w2 as f32 / 2.0) / 1.2 + f.w as f32 / 2.0;
            let c = f.get(sx.floor() as i32, sy);
            if c != 0 {
                o.px[(hip + y) * w2 + x] = c;
            }
        }
    }
    o
}

fn trim_top(mut f: Frame) -> Frame {
    let n = (0..f.h).take_while(|&y| f.px[y * f.w..(y + 1) * f.w].iter().all(|&c| c == 0)).count();
    if n > 0 && n < f.h {
        f.px.drain(..n * f.w);
        f.h -= n;
    }
    f
}

/// Removes the same number of empty columns on both sides, so the center stays put.
fn trim_sym(f: Frame) -> Frame {
    let empty = |x: usize| (0..f.h).all(|y| f.px[y * f.w + x] == 0);
    let l = (0..f.w).take_while(|&x| empty(x)).count();
    let r = (0..f.w).rev().take_while(|&x| empty(x)).count();
    let k = l.min(r);
    if k == 0 || k * 2 >= f.w {
        return f;
    }
    let w = f.w - 2 * k;
    let mut o = Frame::new(w, f.h);
    for y in 0..f.h {
        o.px[y * w..(y + 1) * w].copy_from_slice(&f.px[y * f.w + k..y * f.w + k + w]);
    }
    o
}

/// Where the arms of a front-facing person are, found from the silhouette.
#[derive(Clone, Copy)]
struct Rig {
    /// Silhouette span at arm height.
    x_l: i32,
    x_r: i32,
    /// Arm thickness (px).
    aw: i32,
    shoulder: i32,
    /// First row below the hands.
    end: i32,
    /// Drawing length factor of posed arms (small sprites get slightly longer arms to read clearly).
    k: f32,
}

fn row_span(f: &Frame, y: usize) -> Option<(i32, i32)> {
    let row = &f.px[y * f.w..(y + 1) * f.w];
    let l = row.iter().position(|&c| c >> 24 >= 0x80)?;
    let r = row.iter().rposition(|&c| c >> 24 >= 0x80)?;
    Some((l as i32, r as i32))
}

/// Shoulders = first row (below the head) nearly as wide as the body at arm height;
/// arms = the outer fifth of the silhouette on each side, down to where that column ends.
fn rig(f: &Frame) -> Option<Rig> {
    if f.h < 12 {
        return None;
    }
    let yr = f.h * 45 / 100;
    let (x_l, x_r) = row_span(f, yr)?;
    let wr = (x_r - x_l + 1) as f32;
    let shoulder = (f.h / 10..yr).find(|&y| row_span(f, y).is_some_and(|(l, r)| (r - l + 1) as f32 >= wr * 0.85))? as i32;
    let aw = ((wr * 0.21).round() as i32).max(1);
    let col = x_l + aw / 2;
    let limit = (f.h * 68 / 100) as i32;
    let end = (shoulder + 2..limit).find(|&y| f.get(col, y) >> 24 < 0x80).unwrap_or(f.h as i32 * 62 / 100);
    // Shoulder to wrist is about a third of the height; sleeves in photos often reach further down.
    let end = end.min(shoulder + (f.h as i32 * 36 / 100).max(3));
    let k = if end - shoulder >= 12 { 1.0 } else { 1.3 };
    (end - shoulder >= 3).then_some(Rig { x_l, x_r, aw, shoulder, end, k })
}

/// An arm found in a photo: its own pixels (shoulder cap included), the shoulder joint and
/// the hand, in frame px. Arms are posed by turning the upper arm about the shoulder and the
/// forearm about the elbow, along the arm's own slant.
#[derive(Clone)]
struct Limb {
    mask: Vec<bool>,
    w: usize,
    pivot: (f32, f32),
    hand: (f32, f32),
    /// Radius of the shoulder ball around the pivot, left in place so a turned arm stays joined.
    joint: f32,
}

impl Limb {
    fn has(&self, x: i32, y: i32) -> bool {
        x >= 0 && y >= 0 && (x as usize) < self.w && self.mask.get(y as usize * self.w + x as usize).copied().unwrap_or(false)
    }

    /// Where along the arm a pixel lies: 0 at the shoulder, 1 at the hand.
    fn along(&self, x: f32, y: f32) -> f32 {
        let (dx, dy) = (self.hand.0 - self.pivot.0, self.hand.1 - self.pivot.1);
        ((x - self.pivot.0) * dx + (y - self.pivot.1) * dy) / (dx * dx + dy * dy).max(1.0)
    }

    /// Half the arm's real thickness, measured across its axis (a slanting arm is wider row by
    /// row than it is thick).
    fn half_thick(&self) -> f32 {
        let (dx, dy) = (self.hand.0 - self.pivot.0, self.hand.1 - self.pivot.1);
        let len = (dx * dx + dy * dy).sqrt().max(1.0);
        let mut d: Vec<f32> = Vec::new();
        for (i, _) in self.mask.iter().enumerate().filter(|(_, m)| **m) {
            let (fx, fy) = ((i % self.w) as f32 + 0.5, (i / self.w) as f32 + 0.5);
            if (0.15..0.95).contains(&self.along(fx, fy)) {
                d.push(((fx - self.pivot.0) * dy - (fy - self.pivot.1) * dx).abs() / len);
            }
        }
        d.sort_by(f32::total_cmp);
        d.get(d.len() * 85 / 100).copied().unwrap_or(1.0).max(1.0)
    }

    /// The same arm on a smaller copy of the picture.
    fn resized(&self, to: &Frame, kx: f32, ky: f32) -> Limb {
        if (kx, ky) == (1.0, 1.0) {
            return self.clone();
        }
        let mut mask = vec![false; to.w * to.h];
        for y in 0..to.h {
            for x in 0..to.w {
                let (sx, sy) = (((x as f32 + 0.5) / kx) as i32, ((y as f32 + 0.5) / ky) as i32);
                mask[y * to.w + x] = self.has(sx, sy) && to.get(x as i32, y as i32) >> 24 >= 0x80;
            }
        }
        // Pixel art outlines the figure and makes soft fingertips solid: take the outline, and
        // whatever hangs on below the hand, with the arm.
        let (hx, hy) = (self.hand.0 * kx, self.hand.1 * ky);
        for pass in 0..3 {
            let core = mask.clone();
            let at = |x: i32, y: i32| x >= 0 && y >= 0 && (x as usize) < to.w && (y as usize) < to.h && core[y as usize * to.w + x as usize];
            for y in 0..to.h as i32 {
                for x in 0..to.w as i32 {
                    let below_hand = y as f32 >= hy - 1.0 && y as f32 <= hy + 3.0 && (x as f32 - hx).abs() <= 3.0;
                    if (pass == 0 || below_hand) && to.get(x, y) >> 24 != 0 && [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (-1, 1), (1, -1), (-1, -1)].iter().any(|(dx, dy)| at(x + dx, y + dy)) {
                        mask[y as usize * to.w + x as usize] = true;
                    }
                }
            }
        }
        Limb { mask, w: to.w, pivot: (self.pivot.0 * kx, self.pivot.1 * ky), hand: (self.hand.0 * kx, self.hand.1 * ky), joint: self.joint * kx.min(ky) }
    }

    fn flipped(&self) -> Limb {
        let h = self.mask.len() / self.w.max(1);
        let mut mask = vec![false; self.mask.len()];
        for y in 0..h {
            for x in 0..self.w {
                mask[y * self.w + self.w - 1 - x] = self.mask[y * self.w + x];
            }
        }
        let fx = |x: f32| self.w as f32 - x;
        Limb { mask, w: self.w, pivot: (fx(self.pivot.0), self.pivot.1), hand: (fx(self.hand.0), self.hand.1), joint: self.joint }
    }
}

/// The viewer's-left arm of a standing photo figure, when it hangs apart from the body for a
/// good stretch (front, back and three-quarter views). None when the arm is not seen on its
/// own (side views, arms folded or in front of the body).
fn find_arm(f: &Frame) -> Option<Limb> {
    let (_, neck) = head_rows(f);
    let h = f.h as i32;
    // Arms can reach the crotch on short-legged (chibi) figures.
    let low = find_crotch(f).map_or(h * 75 / 100, |(cy, _)| cy.max(h * 75 / 100));
    let body = |y: i32| row_span(f, y as usize).map(|(l, r)| r - l + 1).unwrap_or(0);
    // The arm run: the outermost piece of a row, narrow and apart from the rest.
    let arm_run = |y: i32| -> Option<(i32, i32)> {
        let runs = row_runs(f, y, 1);
        (runs.len() >= 2 && ((runs[0].1 - runs[0].0 + 1) as f32) <= body(y) as f32 * 0.3).then(|| runs[0])
    };
    let need = (h * 4 / 100).max(3);
    let armpit = (neck as i32 + 1..low - need).find(|&y| (y..y + need).all(|yy| arm_run(yy).is_some()))?;
    let mut rows = vec![(armpit, arm_run(armpit)?)];
    for y in armpit + 1..low {
        let Some(r) = arm_run(y) else { break };
        let p = rows.last()?.1;
        if r.0 > p.1 + 1 || r.1 < p.0 - 1 {
            break;
        }
        rows.push((y, r));
    }
    let (first, last) = (rows.first()?.0, rows.last()?.0);
    if last - first < (h * 10 / 100).max(4) {
        return None;
    }
    // A hanging arm reaches down near the hips; a piece ending at the chest is a lapel or tie.
    let hip = find_crotch(f).map_or(h * 70 / 100, |(cy, _)| cy);
    if last < neck as i32 + (hip - neck as i32) * 3 / 5 {
        return None;
    }
    let mut widths: Vec<i32> = rows.iter().map(|(_, r)| r.1 - r.0 + 1).collect();
    widths.sort();
    let aw = widths[widths.len() / 2].max(1);
    // The inner edge of the free part of the arm, carried up along its slant: above the armpit
    // the sleeve lies against the body, so the arm is whatever is outside that line, up to the
    // shoulder (the first row wide enough to hold the arm).
    let n = rows.len() as f32;
    let (my, mx) = (rows.iter().map(|r| r.0 as f32).sum::<f32>() / n, rows.iter().map(|r| r.1 .1 as f32).sum::<f32>() / n);
    let var = rows.iter().map(|r| (r.0 as f32 - my).powi(2)).sum::<f32>().max(1.0);
    let slope = (rows.iter().map(|r| (r.0 as f32 - my) * (r.1 .1 as f32 - mx)).sum::<f32>() / var).clamp(-0.6, 0.6);
    // Never further in than a little past the armpit: the shoulder, not the chest.
    let limit = rows[0].1 .1 as f32 + aw as f32 * 0.6;
    // Everything outside the torso's edge (where it shows below the armpit) is arm too: a
    // slanting arm (A or T pose) only comes free of the body near the elbow.
    let torso = row_runs(f, armpit, 1).get(1).map_or(0, |r| r.0 - 1);
    let inner = |y: i32| ((mx + slope * (y as f32 - my)).min(limit).round() as i32).max(torso);
    let top = (neck as i32 + 1..armpit)
        .find(|&y| row_span(f, y as usize).is_some_and(|(l, _)| inner(y) - l + 1 >= (aw * 3 / 4).max(2)))
        .unwrap_or(armpit);
    let mut mask = vec![false; f.w * f.h];
    for y in top..armpit {
        if let Some((l, _)) = row_span(f, y as usize) {
            for x in l..=inner(y).min(f.w as i32 - 1) {
                if f.get(x, y) >> 24 >= 0x80 {
                    mask[y as usize * f.w + x as usize] = true;
                }
            }
        }
    }
    for (y, (l, r)) in &rows {
        for x in *l..=*r {
            mask[*y as usize * f.w + x as usize] = true;
        }
    }
    let cap: Vec<i32> = (top..top + aw.max(2)).filter_map(|y| row_span(f, y as usize).map(|(l, _)| (l + inner(y)) / 2)).collect();
    let px = if cap.is_empty() { (rows[0].1 .0 + rows[0].1 .1) as f32 / 2.0 } else { cap.iter().sum::<i32>() as f32 / cap.len() as f32 };
    let tail = &rows[rows.len().saturating_sub(3)..];
    let hx = tail.iter().map(|(_, r)| (r.0 + r.1) as f32 / 2.0).sum::<f32>() / tail.len() as f32;
    let mut l = Limb { mask, w: f.w, pivot: (px + 0.5, top as f32 + aw as f32 * 0.5), hand: (hx + 0.5, last as f32 + 0.5), joint: 0.0 };
    l.joint = (l.half_thick() * 1.8 + 1.0).min(aw as f32 * 0.9 + 1.0);
    Some(l)
}

/// Both arms of a photo figure (viewer's left, right); either may be missing.
fn find_arms(f: &Frame) -> [Option<Limb>; 2] {
    let left = find_arm(f);
    let right = find_arm(&flip_h(f)).map(|l| l.flipped());
    [left, right]
}

/// Turns one arm: `a` for the upper arm, `b` for the forearm, in degrees (0 hanging down,
/// 90 out to its side, 180 straight up, negative across the body). `side` is -1 for the
/// viewer's-left arm, 1 for the right one.
fn swing_limb(o: &mut Frame, src: &Frame, l: &Limb, off: (i32, i32), side: f32, (a, b): (f32, f32)) {
    let (dx, dy) = (l.hand.0 - l.pivot.0, l.hand.1 - l.pivot.1);
    let len = (dx * dx + dy * dy).sqrt().max(1.0);
    let rest = (-dx * side.signum() * -1.0).atan2(dy).to_degrees();
    let (ta, tb) = ((a - rest).to_radians() * -side, (b - rest).to_radians() * -side);
    let rot = |x: f32, y: f32, t: f32| (x * t.cos() - y * t.sin(), x * t.sin() + y * t.cos());
    let (px, py) = (l.pivot.0 + off.0 as f32, l.pivot.1 + off.1 as f32);
    let e0 = (px + dx * 0.5, py + dy * 0.5);
    let r = rot(e0.0 - px, e0.1 - py, ta);
    let e = (px + r.0, py + r.1);
    let h = src.h as i32;
    // Lift the arm off the body, with its soft (half see-through) edge; the shoulder ball stays.
    for y in 0..h {
        for x in 0..src.w as i32 {
            if (x as f32 + 0.5 - l.pivot.0).hypot(y as f32 + 0.5 - l.pivot.1) < l.joint {
                continue;
            }
            let near = l.has(x, y) || (src.get(x, y) >> 24 < 0x80 && [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (-1, 1)].iter().any(|(dx, dy)| l.has(x + dx, y + dy)));
            if near {
                o.set(x + off.0, y + off.1, 0);
            }
        }
    }
    let reach = len + 4.0;
    for qy in (py - reach * 1.2) as i32..(py + reach * 1.2) as i32 {
        for qx in (px - reach * 1.2) as i32..(px + reach * 1.2) as i32 {
            let (fx, fy) = (qx as f32 + 0.5, qy as f32 + 0.5);
            let fore = rot(fx - e.0, fy - e.1, -tb);
            let (sx, sy) = (e0.0 + fore.0 - off.0 as f32, e0.1 + fore.1 - off.1 as f32);
            let mut c = 0;
            if l.along(sx, sy) >= 0.5 && l.has(sx.floor() as i32, sy.floor() as i32) {
                c = src.get(sx.floor() as i32, sy.floor() as i32);
            }
            if c == 0 {
                let up = rot(fx - px, fy - py, -ta);
                let (sx, sy) = (px + up.0 - off.0 as f32, py + up.1 - off.1 as f32);
                if l.along(sx, sy) < 0.5 && l.has(sx.floor() as i32, sy.floor() as i32) {
                    c = src.get(sx.floor() as i32, sy.floor() as i32);
                }
            }
            if c != 0 {
                o.set(qx, qy, c);
            }
        }
    }
    // Fill any gap left at the shoulder or elbow: paint the arm's bones as thick strokes, only
    // where nothing was drawn, with the colour found at the same spot along the resting arm.
    let fr = rot(l.hand.0 + off.0 as f32 - e0.0, l.hand.1 + off.1 as f32 - e0.1, tb);
    let hand = (e.0 + fr.0, e.1 + fr.1);
    let rad = l.half_thick();
    let sample = |t: f32| -> u32 {
        let t = t.min(0.92);
        let (sx, sy) = (l.pivot.0 + dx * t, l.pivot.1 + dy * t);
        for r in 0..=rad.ceil() as i32 + 1 {
            for (ox, oy) in [(0, 0), (r, 0), (-r, 0), (0, r), (0, -r)] {
                let (x, y) = (sx as i32 + ox, sy as i32 + oy);
                if l.has(x, y) && src.get(x, y) >> 24 >= 0xF0 {
                    return src.get(x, y);
                }
            }
        }
        0
    };
    for (a0, a1, t0) in [((px, py), e, 0.0), (e, hand, 0.5)] {
        let (sx, sy) = (a1.0 - a0.0, a1.1 - a0.1);
        let seg = (sx * sx + sy * sy).max(1.0);
        let (x0, x1) = (a0.0.min(a1.0) - rad - 1.0, a0.0.max(a1.0) + rad + 1.0);
        let (y0, y1) = (a0.1.min(a1.1) - rad - 1.0, a0.1.max(a1.1) + rad + 1.0);
        for qy in y0 as i32..=y1 as i32 {
            for qx in x0 as i32..=x1 as i32 {
                if o.get(qx, qy) != 0 {
                    continue;
                }
                let (fx, fy) = (qx as f32 + 0.5 - a0.0, qy as f32 + 0.5 - a0.1);
                let t = ((fx * sx + fy * sy) / seg).clamp(0.0, 1.0);
                if (fx - sx * t).hypot(fy - sy * t) <= rad {
                    let c = sample(t0 + t * 0.5);
                    if c != 0 {
                        o.set(qx, qy, c);
                    }
                }
            }
        }
    }
    let bones = [((px, py), e), (e, hand)];
    let near = |x: i32, y: i32| {
        bones.iter().any(|&(a0, a1)| {
            let (sx, sy) = (a1.0 - a0.0, a1.1 - a0.1);
            let (fx, fy) = (x as f32 + 0.5 - a0.0, y as f32 + 0.5 - a0.1);
            let t = ((fx * sx + fy * sy) / (sx * sx + sy * sy).max(1.0)).clamp(0.0, 1.0);
            (fx - sx * t).hypot(fy - sy * t) <= rad + 3.0
        })
    };
    let xs = [px, e.0, hand.0];
    let ys = [py, e.1, hand.1];
    let pad = rad + 4.0;
    let bx = (xs.iter().copied().fold(f32::MAX, f32::min) - pad) as i32..(xs.iter().copied().fold(f32::MIN, f32::max) + pad) as i32;
    let by = (ys.iter().copied().fold(f32::MAX, f32::min) - pad) as i32..(ys.iter().copied().fold(f32::MIN, f32::max) + pad) as i32;
    smooth_outline(o, bx, by, near);
}

/// Evens out a stair-stepped outline inside a box: fills notches from their neighbours'
/// colours and trims lone spikes, for pixels where `near` holds.
fn smooth_outline(o: &mut Frame, bx: std::ops::Range<i32>, by: std::ops::Range<i32>, near: impl Fn(i32, i32) -> bool) {
    const N8: [(i32, i32); 8] = [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (-1, 1), (1, -1), (-1, -1)];
    for _ in 0..3 {
        let src = o.clone();
        let solid = |x: i32, y: i32| src.get(x, y) >> 24 >= 0x80;
        for y in by.clone() {
            for x in bx.clone() {
                if !near(x, y) {
                    continue;
                }
                let around: Vec<u32> = N8.iter().map(|(dx, dy)| src.get(x + dx, y + dy)).filter(|&c| c >> 24 >= 0x80).collect();
                let here = src.get(x, y);
                let pinched = (solid(x - 1, y) && solid(x + 1, y)) || (solid(x, y - 1) && solid(x, y + 1));
                if !solid(x, y) && (around.len() >= 5 || (pinched && around.len() >= 3)) {
                    let avg = |sh: u32| (around.iter().map(|c| (c >> sh) & 0xFF).sum::<u32>() / around.len() as u32) << sh;
                    o.set(x, y, avg(24) | avg(16) | avg(8) | avg(0));
                } else if here != 0 && around.len() <= 3 {
                    o.set(x, y, 0);
                }
            }
        }
    }
}

/// Poses the arms found in a photo; `(0, 0)` leaves an arm as it is.
fn pose_limbs(f: &Frame, arms: &[Option<Limb>; 2], left: (f32, f32), right: (f32, f32)) -> Frame {
    let len = arms.iter().flatten().map(|l| ((l.hand.0 - l.pivot.0).powi(2) + (l.hand.1 - l.pivot.1).powi(2)).sqrt()).fold(0.0f32, f32::max);
    let pad = (len * 1.3) as usize + 2;
    let mut o = Frame::new(f.w + pad * 2, f.h + pad);
    for y in 0..f.h {
        o.px[(y + pad) * o.w + pad..(y + pad) * o.w + pad + f.w].copy_from_slice(&f.px[y * f.w..(y + 1) * f.w]);
    }
    let off = (pad as i32, pad as i32);
    for (arm, pose, side) in [(&arms[0], left, -1.0), (&arms[1], right, 1.0)] {
        if let Some(l) = arm.as_ref().filter(|_| pose != (0.0, 0.0)) {
            swing_limb(&mut o, f, l, off, side, pose);
        }
    }
    drop_specks(&mut o, 6);
    fill_pinholes(&mut o, 12);
    trim_sym(trim_top(o))
}

/// Fills see-through holes of at most `max` pixels that are closed in by the figure (gaps
/// left where a turned arm meets the body), with the colour around them.
fn fill_pinholes(f: &mut Frame, max: usize) {
    let solid = |f: &Frame, i: usize| f.px[i] >> 24 >= 0x80;
    let mut seen = vec![false; f.w * f.h];
    for start in 0..f.px.len() {
        if seen[start] || solid(f, start) {
            continue;
        }
        let mut part = vec![start];
        let mut stack = vec![start];
        let mut open = false;
        seen[start] = true;
        while let Some(i) = stack.pop() {
            let (x, y) = ((i % f.w) as i32, (i / f.w) as i32);
            for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                let (nx, ny) = (x + dx, y + dy);
                if nx < 0 || ny < 0 || nx as usize >= f.w || ny as usize >= f.h {
                    open = true;
                    continue;
                }
                let j = ny as usize * f.w + nx as usize;
                if !seen[j] && !solid(f, j) {
                    seen[j] = true;
                    stack.push(j);
                    part.push(j);
                }
            }
        }
        if open || part.len() > max {
            continue;
        }
        for _ in 0..part.len() {
            for &i in &part {
                if solid(f, i) {
                    continue;
                }
                let (x, y) = ((i % f.w) as i32, (i / f.w) as i32);
                let around: Vec<u32> = [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().map(|(dx, dy)| f.get(x + dx, y + dy)).filter(|&c| c >> 24 >= 0x80).collect();
                if !around.is_empty() {
                    let avg = |sh: u32| (around.iter().map(|c| (c >> sh) & 0xFF).sum::<u32>() / around.len() as u32) << sh;
                    f.px[i] = avg(24) | avg(16) | avg(8) | avg(0);
                }
            }
        }
    }
}

/// Removes loose bits of at most `max` pixels (crumbs left where an arm was lifted away).
fn drop_specks(f: &mut Frame, max: usize) {
    let mut seen = vec![false; f.w * f.h];
    for start in 0..f.px.len() {
        if seen[start] || f.px[start] == 0 {
            continue;
        }
        let mut part = vec![start];
        let mut stack = vec![start];
        seen[start] = true;
        while let Some(i) = stack.pop() {
            let (x, y) = ((i % f.w) as i32, (i / f.w) as i32);
            for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (-1, 1), (1, -1), (-1, -1)] {
                let (nx, ny) = (x + dx, y + dy);
                if nx >= 0 && ny >= 0 && (nx as usize) < f.w && (ny as usize) < f.h {
                    let j = ny as usize * f.w + nx as usize;
                    if !seen[j] && f.px[j] != 0 {
                        seen[j] = true;
                        stack.push(j);
                        if part.len() <= max {
                            part.push(j);
                        }
                    }
                }
            }
        }
        if part.len() <= max {
            for i in part {
                f.px[i] = 0;
            }
        }
    }
}
/// Rotates the viewer's-left arm as two segments (upper arm, forearm). Angles in degrees:
/// 0 = hanging down, 90 = straight out to the side, 180 = straight up, negative = across the body.
fn arm(f: &mut Frame, r: &Rig, (a, b): (f32, f32)) {
    let (x0, x1, y0, y1) = (r.x_l, r.x_l + r.aw, r.shoulder, r.end);
    let ymid = (y0 + y1) / 2;
    let mut src = Frame::new(f.w, f.h);
    for y in y0..y1 {
        for x in x0..x1 {
            src.set(x, y, f.get(x, y));
            f.set(x, y, 0);
        }
    }
    let (px, py) = ((x0 + x1) as f32 / 2.0, y0 as f32);
    let (ex0, ey0) = (px, ymid as f32);
    let (sa, ca) = a.to_radians().sin_cos();
    let (sb, cb) = b.to_radians().sin_cos();
    let k_len = r.k;
    let half = (ey0 - py) * k_len;
    let (ex, ey) = (px - half * sa, py + half * ca);
    let reach = (y1 - y0 + r.aw + 2) as f32 * k_len;
    let (qx0, qx1) = ((px - reach).floor() as i32, (px + reach).ceil() as i32);
    let (qy0, qy1) = ((py - reach).floor() as i32, (py + reach).ceil() as i32);
    let inside = |x: f32, y: f32, lo: i32, hi: i32| x >= x0 as f32 && x < x1 as f32 && y >= lo as f32 && y < hi as f32;
    for qy in qy0..qy1 {
        for qx in qx0..qx1 {
            let (fx, fy) = (qx as f32 + 0.5, qy as f32 + 0.5);
            let (dx, dy) = (fx - ex, fy - ey);
            let (sx, sy) = (ex0 + (dx * cb + dy * sb) / k_len, ey0 + (-dx * sb + dy * cb) / k_len);
            let mut c = 0;
            if inside(sx, sy, ymid, y1) {
                c = src.get(sx.floor() as i32, sy.floor() as i32);
            }
            if c == 0 {
                let (dx, dy) = (fx - px, fy - py);
                let (sx, sy) = (px + (dx * ca + dy * sa) / k_len, py + (-dx * sa + dy * ca) / k_len);
                if inside(sx, sy, y0, ymid) {
                    c = src.get(sx.floor() as i32, sy.floor() as i32);
                }
            }
            if c != 0 {
                f.set(qx, qy, c);
            }
        }
    }
}

/// Poses both arms; `(0, 0)` leaves an arm hanging untouched.
fn pose_arms(f: &Frame, r: &Rig, left: (f32, f32), right: (f32, f32)) -> Frame {
    let pad = ((r.end - r.shoulder) as f32 * 1.4) as usize + 2;
    let mut o = Frame::new(f.w + pad * 2, f.h + pad);
    for y in 0..f.h {
        o.px[(y + pad) * o.w + pad..(y + pad) * o.w + pad + f.w].copy_from_slice(&f.px[y * f.w..(y + 1) * f.w]);
    }
    let p = pad as i32;
    let sr = Rig { x_l: r.x_l + p, x_r: r.x_r + p, shoulder: r.shoulder + p, end: r.end + p, ..*r };
    if left != (0.0, 0.0) {
        arm(&mut o, &sr, left);
    }
    if right != (0.0, 0.0) {
        let mut m = flip_h(&o);
        let mr = Rig { x_l: o.w as i32 - 1 - sr.x_r, x_r: o.w as i32 - 1 - sr.x_l, ..sr };
        arm(&mut m, &mr, right);
        o = flip_h(&m);
    }
    trim_sym(trim_top(o))
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_figure_with_an_empty_row_has_no_arm_found_and_does_not_crash() {
        let (w, h) = (20, 40);
        let mut px = vec![0u32; w * h];
        for y in 0..h {
            let half = if y < 9 { 4 } else { 5 };
            for x in 10 - half..10 + half {
                if y != 15 {
                    px[y * w + x] = 0xFF20_2020;
                }
            }
        }
        assert!(super::find_arm(&super::Frame { w, h, px }).is_none());
    }

    use super::*;

    #[test]
    fn cat_rows_are_24_wide() {
        for r in CAT_BASE {
            assert_eq!(r.len(), CAT_W, "{r}");
        }
    }

    #[test]
    fn a_baby_still_knows_its_grown_up_height() {
        use crate::life::Stage;
        for size in 0..3 {
            let adult = Character::animal_2d(voxel::Species::Dog, size, Wear::default()).for_stage(Stage::Adult);
            let baby = Character::animal_2d(voxel::Species::Dog, size, Wear::default()).for_stage(Stage::Baby);
            assert!(baby.body_px().1 < adult.body_px().1);
            assert_eq!(baby.grown_height(), adult.grown_height());
        }
    }

    #[test]
    fn young_pets_are_smaller_and_old_ones_faded_whatever_they_are() {
        use crate::life::Stage;
        fn cutout() -> RgbaImage {
            RgbaImage::from_fn(60, 160, |x, y| if (10..50).contains(&x) && y > 5 { image::Rgba([200, 60, 80, 255]) } else { image::Rgba([0; 4]) })
        }
        let kinds: [fn() -> Character; 6] = [
            || Character::animal_2d(voxel::Species::Cat, 1, Wear::default()),
            || Character::animal_2d(voxel::Species::Dog, 0, Wear::default()),
            || Character::person(1, &Look::default()),
            || Character::cat_3d(0),
            || Character::from_cutout(&cutout(), Style::Detail, 1),
            || Character::from_cutout(&cutout(), Style::Pixel, 0),
        ];
        for (i, make) in kinds.iter().enumerate() {
            let adult = make().body_px();
            let child = make().for_stage(Stage::Child).body_px();
            let baby = make().for_stage(Stage::Baby);
            assert!(baby.body_px().1 < adult.1 * 0.8, "{i}: baby {:?} adult {adult:?}", baby.body_px());
            assert!(child.1 <= adult.1 && baby.body_px().1 <= child.1, "{i}");
            let (w, h) = baby.window_size();
            let mut buf = vec![0; w * h];
            baby.compose(&mut buf, w, h, Key::Stand, 1, &[], 0);
            assert!(buf.iter().any(|&c| c != 0), "{i}: baby is drawn");
            let old = make().for_stage(Stage::Elder);
            let tall = |c: &Character| opaque_box(c.frame(Key::Stand)).map_or(0, |b| (b.3 - b.1) * c.scale) as f32;
            let (old_h, grown) = (tall(&old), tall(&make()));
            assert!(old_h <= grown && old_h > grown * 0.85, "{i}: old pets stoop a little: {old_h} of {grown}");
            let spread = |c: &Character| c.frame(Key::Stand).px.iter().map(|&p| ((p >> 16) & 255).abs_diff(p & 255)).max().unwrap_or(0);
            assert!(spread(&old) < spread(&make()), "{i}: colours fade");
        }
    }

    #[test]
    fn custom_character_builds_all_frames() {
        let mut img = RgbaImage::new(60, 160);
        for (x, y, p) in img.enumerate_pixels_mut() {
            if (10..50).contains(&x) && y > 5 {
                *p = image::Rgba([200, (y % 255) as u8, 80, 255]);
            }
        }
        for style in [Style::Pixel, Style::Detail] {
            for size in 0..3 {
                let ch = Character::from_cutout(&img, style, size);
                assert!(ch.frames.iter().all(|f| f.w > 1 && f.h > 1));
                assert!((0..KEY_COUNT).all(|k| (ch.map[k] as usize) < ch.frames.len()));
                let (w, h) = ch.window_size();
                let mut buf = vec![0; w * h];
                for k in WALK {
                    ch.compose(&mut buf, w, h, k, 1, &[(Glyph::Heart, -3, -8)], (k as u8) % 4);
                }
                assert!(buf.iter().any(|&c| c != 0));
            }
        }
    }

    #[test]
    fn every_pose_has_one_cell_in_the_sheet_rows() {
        for k in all_keys() {
            let n = SHEET_ROWS.iter().map(|(_, ks)| ks.iter().filter(|&&x| x == k).count()).sum::<usize>();
            assert_eq!(n, 1, "{k:?}");
        }
        assert!(SHEET_ROWS.iter().all(|(_, ks)| ks.len() <= SHEET_COLS - LABEL_CELLS));
    }

    /// The same poses laid out in the old 12-column grid of the first 72 keys.
    fn old_grid(ch: &Character) -> RgbaImage {
        let keys: Vec<Key> = all_keys().into_iter().take(OLD_KEY_COUNT).collect();
        let cw = keys.iter().map(|&k| ch.drawn(k).w).max().unwrap() + 4;
        let chh = keys.iter().map(|&k| ch.drawn(k).h).max().unwrap() + 4;
        let mut img = RgbaImage::new((cw * 12) as u32, (chh * 6) as u32);
        for (i, &k) in keys.iter().enumerate() {
            let f = ch.drawn(k);
            let (x0, y0) = ((i % 12) * cw + (cw - f.w) / 2, (i / 12) * chh + chh - f.h);
            for y in 0..f.h {
                for x in 0..f.w {
                    img.put_pixel((x0 + x) as u32, (y0 + y) as u32, image::Rgba(crate::mods::art::unpremultiply(f.px[y * f.w + x])));
                }
            }
        }
        img
    }

    #[test]
    fn sheets_old_and_new_are_told_apart_and_read_back() {
        for base in crate::mods::Base::ALL {
            let new = base.template();
            let labeled = base.labeled_template();
            assert_eq!(SheetLayout::of(new.width(), new.height()), SheetLayout::Rows, "{base:?}");
            let make = || match base {
                crate::mods::Base::Person { female } => Character::person(1, &Look::for_gender(female)),
                crate::mods::Base::Animal(sp) => Character::animal_2d(sp, 1, Wear::default()),
            };
            let ch = make();
            let old = old_grid(&ch);
            assert_eq!(SheetLayout::of(old.width(), old.height()), SheetLayout::Grid, "{base:?}");
            let from_new = make().with_sheet(&new);
            let from_labeled = make().with_sheet(&labeled);
            let from_old = make().with_sheet(&old);
            for k in all_keys() {
                assert_eq!(from_labeled.drawn(k).px, from_new.drawn(k).px, "{base:?} {k:?}: labels are not read as poses");
                let want = if (k as usize) < OLD_KEY_COUNT { from_new.drawn(k) } else { ch.drawn(k) };
                assert_eq!(from_old.drawn(k).px, want.px, "{base:?} {k:?}");
            }
        }
    }
}

#[cfg(test)]
mod eyes {
    use super::*;

    #[test]
    fn the_flat_person_shuts_its_eyes_to_blink_and_sleep() {
        for female in [false, true] {
            let look = Look::for_gender(female);
            let ch = Character::person(1, &look);
            assert_ne!(ch.frame(Key::Blink).px, ch.frame(Key::Stand).px, "blinks");
            let open = ch.frame(Key::Stand).clone();
            let sleeping_open = rotate90(&open);
            let sleep = ch.frame(Key::Sleep);
            assert!(sleep.w != sleeping_open.w || sleep.px != sleeping_open.px, "sleeps with shut eyes");
        }
    }
}

#[cfg(test)]
mod preview {
    use super::*;

    /// Every kind of pet at every stage of life, on screen size, one row per kind:
    /// `MPETS_PREVIEW=dir cargo test life_stages_sheet -- --ignored`
    #[test]
    #[ignore]
    fn life_stages_sheet() {
        use crate::life::Stage;
        let dir = std::env::var("MPETS_PREVIEW").expect("MPETS_PREVIEW");
        let photo = RgbaImage::from_fn(60, 160, |x, y| {
            let head = (x as i32 - 30).pow(2) + (y as i32 - 28).pow(2) < 400;
            let body = (14..46).contains(&x) && (48..110).contains(&y);
            let leg = ((16..28).contains(&x) || (32..44).contains(&x)) && (110..158).contains(&y);
            if head { image::Rgba([240, 200, 160, 255]) } else if body { image::Rgba([60, 120, 220, 255]) } else if leg { image::Rgba([50, 50, 60, 255]) } else { image::Rgba([0; 4]) }
        });
        let grey = Look { hair_color: 2, ..Look::default() };
        let only: Option<Vec<voxel::Species>> = std::env::var("MPETS_SPECIES").ok().map(|v| v.split(',').map(voxel::Species::from_id).collect());
        let kinds: Vec<Box<dyn Fn() -> Character>> = if let Some(list) = only {
            list.into_iter().flat_map(|sp| -> [Box<dyn Fn() -> Character>; 2] { [Box::new(move || Character::animal_2d(sp, 1, Wear::default())), Box::new(move || Character::animal_3d(sp, 1, Wear::default()))] }).collect()
        } else { vec![
            Box::new(|| Character::animal_2d(voxel::Species::Cat, 1, Wear::default())),
            Box::new(|| Character::animal_2d(voxel::Species::Dog, 1, Wear::default())),
            Box::new(move || Character::person(1, &grey)),
            Box::new(|| Character::person_3d(1, &Look::for_gender(true))),
            Box::new(|| Character::cat_3d(1)),
            Box::new(move || Character::from_cutout(&photo, Style::Detail, 1)),
        ] };
        let keys = [Key::Stand, Key::Walk0, Key::Sit, Key::Sleep];
        let stages = [Stage::Baby, Stage::Child, Stage::Adult, Stage::Elder];
        let (cw, chh) = (if std::env::var("MPETS_SPECIES").is_ok() { 360usize } else { 190 }, 190usize);
        let mut sheet = RgbaImage::from_pixel((cw * keys.len() * stages.len()) as u32, (chh * kinds.len()) as u32, image::Rgba([225, 228, 235, 255]));
        for (row, make) in kinds.iter().enumerate() {
            for (si, &st) in stages.iter().enumerate() {
                let mut ch = make();
                if st == Stage::Elder && row == 2 && std::env::var("MPETS_SPECIES").is_err() {
                    ch = ch.swap_head_color(palette(b'y'), palette(b'k'));
                }
                let ch = ch.for_stage(st);
                let (w, h) = ch.window_size();
                for (ki, &k) in keys.iter().enumerate() {
                    let mut buf = vec![0; w * h];
                    ch.compose(&mut buf, w, h, k, 3, &[], 0);
                    let (ox, oy) = ((si * keys.len() + ki) * cw + cw.saturating_sub(w) / 2, row * chh + chh.saturating_sub(h));
                    let (sx, sy) = (w.saturating_sub(cw) / 2, h.saturating_sub(chh));
                    for y in 0..h.min(chh) {
                        for x in 0..w.min(cw) {
                            let p = buf[(y + sy) * w + x + sx];
                            if p >> 24 >= 0x80 {
                                sheet.put_pixel((ox + x) as u32, (oy + y) as u32, image::Rgba([(p >> 16) as u8, (p >> 8) as u8, p as u8, 255]));
                            }
                        }
                    }
                }
            }
        }
        sheet.save(format!("{dir}/life_stages.png")).unwrap();
    }

    /// Poses of a photo character, one row per view, with what was found in the standing frame:
    /// `MPETS_VIEWS=dir/character_x_v0.png MPETS_PREVIEW=dir cargo test photo_rig_sheet -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn photo_rig_sheet() {
        let dir = std::env::var("MPETS_PREVIEW").expect("MPETS_PREVIEW");
        let first = std::path::PathBuf::from(std::env::var("MPETS_VIEWS").expect("MPETS_VIEWS"));
        let views: Vec<RgbaImage> = crate::builder::sheet_views(&first).iter().map(|p| image::open(p).unwrap().to_rgba8()).collect();
        let keys = [Key::Stand, Key::Blink, Key::Sleep, Key::Walk0, Key::Walk2, Key::Wave0, Key::ArmsUp, Key::Type0, Key::Squat];
        for style in [Style::Detail, Style::Pixel] {
            let (cw, chh) = (120usize, 170usize);
            let mut sheet = RgbaImage::from_pixel((cw * keys.len()) as u32, (chh * views.len()) as u32, image::Rgba([225, 228, 235, 255]));
            for (row, v) in views.iter().enumerate() {
                let ch = Character::from_cutout(v, style, 1);
                let base = ch.shown(Key::Stand);
                println!("{style:?} view {row}: {}x{} eyes {:?} crotch {:?} rig {:?}", base.w, base.h, find_eyes(base), find_crotch(base), find_arms(base).iter().map(|l| l.as_ref().map(|l| (l.pivot, l.hand))).collect::<Vec<_>>());
                let pics = ch.pictures(&keys, cw - 6, chh - 6);
                for (i, (w, h, px)) in pics.iter().enumerate() {
                    let (ox, oy) = (i * cw + (cw - w) / 2, row * chh + (chh - h) / 2);
                    for y in 0..*h {
                        for x in 0..*w {
                            let p = px[y * w + x];
                            if p >> 24 >= 0x80 {
                                sheet.put_pixel((ox + x) as u32, (oy + y) as u32, image::Rgba([(p >> 16) as u8, (p >> 8) as u8, p as u8, 255]));
                            }
                        }
                    }
                }
            }
            sheet.save(format!("{dir}/photo_rig_{style:?}.png")).unwrap();
            // Standing frames 6x with the rig drawn on: arm boxes red, crotch green, eyes blue.
            let views_ch: Vec<Character> = views.iter().map(|v| Character::from_cutout(v, style, 1)).collect();
            let z = 6;
            let wsum: usize = views_ch.iter().map(|c| c.shown(Key::Stand).w * z + 10).sum();
            let hmax = views_ch.iter().map(|c| c.shown(Key::Stand).h * z).max().unwrap();
            let mut dbg = RgbaImage::from_pixel(wsum as u32, hmax as u32, image::Rgba([225, 228, 235, 255]));
            let mut ox = 0;
            for c in &views_ch {
                let f = c.shown(Key::Stand);
                for y in 0..f.h {
                    for x in 0..f.w {
                        let p = f.px[y * f.w + x];
                        if p >> 24 >= 0x80 {
                            for dy in 0..z {
                                for dx in 0..z {
                                    dbg.put_pixel((ox + x * z + dx) as u32, (y * z + dy) as u32, image::Rgba([(p >> 16) as u8, (p >> 8) as u8, p as u8, 255]));
                                }
                            }
                        }
                    }
                }
                let mut rect = |x0: i32, y0: i32, x1: i32, y1: i32, col: [u8; 4]| {
                    for x in x0 * z as i32..x1 * z as i32 {
                        for y in [y0 * z as i32, y1 * z as i32 - 1] {
                            if x >= 0 && y >= 0 && (y as u32) < dbg.height() {
                                dbg.put_pixel(ox as u32 + x as u32, y as u32, image::Rgba(col));
                            }
                        }
                    }
                    for y in y0 * z as i32..y1 * z as i32 {
                        for x in [x0 * z as i32, x1 * z as i32 - 1] {
                            if x >= 0 && y >= 0 && (y as u32) < dbg.height() {
                                dbg.put_pixel(ox as u32 + x as u32, y as u32, image::Rgba(col));
                            }
                        }
                    }
                };
                for l in find_arms(f).iter().flatten() {
                    for y in 0..f.h as i32 {
                        for x in 0..f.w as i32 {
                            if l.has(x, y) && (x + y) % 2 == 0 {
                                rect(x, y, x + 1, y + 1, [255, 0, 0, 255]);
                            }
                        }
                    }
                    let (px, py, hx, hy) = (l.pivot.0 as i32, l.pivot.1 as i32, l.hand.0 as i32, l.hand.1 as i32);
                    rect(px - 1, py - 1, px + 1, py + 1, [255, 255, 0, 255]);
                    rect(hx - 1, hy - 1, hx + 1, hy + 1, [0, 255, 255, 255]);
                }
                if let Some((y, x)) = find_crotch(f) {
                    rect(x, y, x + 1, f.h as i32, [0, 200, 0, 255]);
                }
                for e in find_eyes(f) {
                    rect(e.0, e.1, e.2, e.3, [0, 80, 255, 255]);
                }
                ox += f.w * z + 10;
            }
            dbg.save(format!("{dir}/photo_rig_dbg_{style:?}.png")).unwrap();
        }
    }

    /// Every fur colour of every animal, 2D and 3D: `MPETS_PREVIEW=dir cargo test coats_sheet -- --ignored`
    /// New clothes and accessories on the flat and 3D person and on 3D animals.
    #[test]
    #[ignore]
    fn wardrobe_sheet() {
        let dir = std::env::var("MPETS_PREVIEW").expect("MPETS_PREVIEW");
        let (cw, chh) = (110usize, 150usize);
        let looks: Vec<Look> = [(9, 0, 0), (10, 8, 6), (11, 10, 7), (12, 9, 0), (0, 8, 7), (3, 10, 6)]
            .iter()
            .map(|&(outfit, hat, accessory)| Look { female: outfit == 12, hair: 1, hair_color: 0, outfit, hat, glasses: false, accessory })
            .collect();
        let wears = [(4, 5, 2), (5, 6, 3), (4, 7, 2), (0, 5, 3)];
        let mut cells: Vec<(usize, usize, Vec<u32>)> = Vec::new();
        for l in &looks {
            cells.extend(Character::person(1, l).pictures(&[Key::Stand], cw - 6, chh - 6));
        }
        for l in &looks {
            cells.extend(Character::preview_3d(Some(l), voxel::Species::Cat, Wear::default(), &[Key::Stand], cw - 6, chh - 6));
        }
        for sp in [voxel::Species::Cat, voxel::Species::Dog, voxel::Species::Rabbit] {
            for &(neck, head, face) in &wears {
                cells.extend(Character::preview_3d(None, sp, Wear { neck, head, face, coat: 0 }, &[Key::Stand], cw - 6, chh - 6));
            }
        }
        let cols = 6;
        let rows = cells.len().div_ceil(cols);
        let mut sheet = RgbaImage::from_pixel((cw * cols) as u32, (chh * rows) as u32, image::Rgba([225, 228, 235, 255]));
        for (i, (w, h, px)) in cells.iter().enumerate() {
            let (ox, oy) = ((i % cols) * cw + (cw - w) / 2, (i / cols) * chh + (chh - h) / 2);
            for y in 0..*h {
                for x in 0..*w {
                    let c = px[y * w + x];
                    let a = (c >> 24) as f32 / 255.0;
                    let bg = sheet.get_pixel((ox + x) as u32, (oy + y) as u32).0;
                    let mix = |s: u32, b: u8| (((c >> s) & 0xFF) as f32 + b as f32 * (1.0 - a)) as u8;
                    sheet.put_pixel((ox + x) as u32, (oy + y) as u32, image::Rgba([mix(16, bg[0]), mix(8, bg[1]), mix(0, bg[2]), 255]));
                }
            }
        }
        sheet.save(format!("{dir}/wardrobe.png")).unwrap();
    }

    /// `MPETS_PREVIEW=dir MPETS_SPECIES=parrot cargo test pose_sheet -- --ignored`: every coat
    /// of a species standing, then its main poses flat and in 3D.
    #[test]
    #[ignore]
    fn pose_sheet() {
        use crate::voxel::{coats, Species};
        let dir = std::env::var("MPETS_PREVIEW").expect("MPETS_PREVIEW");
        let sp = Species::from_id(&std::env::var("MPETS_SPECIES").unwrap_or_default());
        let keys = [Key::Stand, Key::Walk0, Key::Walk1, Key::Air, Key::Happy, Key::Sit, Key::Sleep, Key::Eat0, Key::Climb0, Key::Paw, Key::Sad, Key::Angry, Key::Tilt, Key::BellyUp];
        let (cw, chh) = (110usize, 100usize);
        let mut cells: Vec<(usize, usize, Vec<u32>)> = Vec::new();
        for c in 0..coats(sp).len() as u8 {
            let wear = Wear { coat: c, ..Wear::default() };
            cells.extend(Character::animal_2d(sp, 1, wear).pictures(&[Key::Stand], cw - 10, chh - 10));
        }
        while cells.len() % keys.len() != 0 {
            cells.push((1, 1, vec![0]));
        }
        cells.extend(Character::animal_2d(sp, 1, Wear::default()).pictures(&keys, cw - 10, chh - 10));
        cells.extend(Character::preview_3d(None, sp, Wear::default(), &keys, cw - 10, chh - 10));
        let per = keys.len();
        let mut sheet = RgbaImage::from_pixel((cw * per) as u32, (chh * cells.len().div_ceil(per)) as u32, image::Rgba([225, 228, 235, 255]));
        for (i, (w, h, px)) in cells.iter().enumerate() {
            let (ox, oy) = ((i % per) * cw + (cw - w) / 2, (i / per) * chh + (chh - h) / 2);
            for y in 0..*h {
                for x in 0..*w {
                    let p = px[y * w + x];
                    if p >> 24 == 0xFF {
                        sheet.put_pixel((ox + x) as u32, (oy + y) as u32, image::Rgba([(p >> 16) as u8, (p >> 8) as u8, p as u8, 255]));
                    }
                }
            }
        }
        sheet.save(format!("{dir}/poses-{}.png", sp.id())).unwrap();
    }

    #[test]
    #[ignore]
    fn coats_sheet() {
        use crate::voxel::{coats, Species};
        let dir = std::env::var("MPETS_PREVIEW").expect("MPETS_PREVIEW");
        let (cw, chh) = (110usize, 90usize);
        let rows: Vec<(Species, u8, bool)> = [Species::Cat, Species::Dog, Species::Rabbit, Species::Snake, Species::Parrot, Species::Duck]
            .into_iter()
            .flat_map(|sp| (0..coats(sp).len() as u8).flat_map(move |c| [(sp, c, false), (sp, c, true)]))
            .collect();
        let per = 8;
        let mut sheet = RgbaImage::from_pixel((cw * per) as u32, (chh * rows.len().div_ceil(per)) as u32, image::Rgba([225, 228, 235, 255]));
        for (i, (sp, coat, three_d)) in rows.iter().enumerate() {
            let wear = Wear { coat: *coat, ..Wear::default() };
            let pics = if *three_d { Character::preview_3d(None, *sp, wear, &[Key::Stand], cw - 10, chh - 10) } else { Character::animal_2d(*sp, 1, wear).pictures(&[Key::Stand], cw - 10, chh - 10) };
            let (w, h, px) = &pics[0];
            let (ox, oy) = ((i % per) * cw + (cw - w) / 2, (i / per) * chh + (chh - h) / 2);
            for y in 0..*h {
                for x in 0..*w {
                    let p = px[y * w + x];
                    if p >> 24 == 0xFF {
                        sheet.put_pixel((ox + x) as u32, (oy + y) as u32, image::Rgba([(p >> 16) as u8, (p >> 8) as u8, p as u8, 255]));
                    }
                }
            }
        }
        sheet.save(format!("{dir}/coats.png")).unwrap();
    }

    /// 3D figures: every pose (rows) from 8 angles (columns), 2x zoom.
    /// `MPETS_PREVIEW=dir cargo test voxel_sheet -- --ignored`
    #[test]
    #[ignore]
    fn voxel_sheet() {
        let dir = std::env::var("MPETS_PREVIEW").expect("MPETS_PREVIEW");
        let mut fancy = Look::for_gender(true);
        fancy.hat = 1;
        fancy.glasses = true;
        fancy.accessory = 2;
        fancy.outfit = 5;
        fancy.hair = 2;
        for (name, ch) in [
            ("cat3d", Character::cat_3d(1)),
            ("man3d", Character::person_3d(1, &Look::for_gender(false))),
            ("woman3d", Character::person_3d(1, &Look::for_gender(true))),
            ("fancy3d", Character::person_3d(1, &fancy)),
            ("dog3d", Character::animal_3d(crate::voxel::Species::Dog, 1, Wear::default())),
            ("rabbit3d", Character::animal_3d(crate::voxel::Species::Rabbit, 1, Wear::default())),
            ("lizard3d", Character::animal_3d(crate::voxel::Species::Lizard, 1, Wear::default())),
            ("roach3d", Character::animal_3d(crate::voxel::Species::Roach, 1, Wear::default())),
            ("snake3d", Character::animal_3d(crate::voxel::Species::Snake, 1, Wear::default())),
            ("duck3d", Character::animal_3d(crate::voxel::Species::Duck, 1, Wear::default())),
            ("bonecat3d", Character::skeleton(Some(crate::voxel::Species::Cat), 1, true)),
            ("boneman3d", Character::skeleton(None, 1, true)),
        ] {
            let (w, h) = ch.window_size();
            let (w, h) = (w / 2 + 8, h / 2 + 4);
            let cols = 8;
            let mut sheet = RgbaImage::from_pixel((w * cols) as u32, (h * KEY_COUNT) as u32, image::Rgba([225, 228, 235, 255]));
            let mut buf = vec![0u32; w * h];
            for k in 0..KEY_COUNT {
                let key: Key = unsafe { std::mem::transmute(k as u8) };
                for c in 0..cols {
                    let view = (c * crate::voxel::VIEWS / cols) as u8;
                    buf.fill(0);
                    let (f, _) = ch.view_frame(key, view);
                    let s = (ch.scale / 2).max(1);
                    let x0 = (w as i32 - (f.w * s) as i32) / 2;
                    let y0 = h as i32 - (f.h * s) as i32 - 2;
                    for y in 0..f.h * s {
                        for x in 0..f.w * s {
                            let px = f.px[(y / s) * f.w + x / s];
                            let (bx, by) = (x0 + x as i32, y0 + y as i32);
                            if px != 0 && bx >= 0 && by >= 0 && (bx as usize) < w && (by as usize) < h {
                                buf[by as usize * w + bx as usize] = px;
                            }
                        }
                    }
                    for y in 0..h {
                        for x in 0..w {
                            let p = buf[y * w + x];
                            if p >> 24 == 0xFF {
                                sheet.put_pixel((c * w + x) as u32, (k * h + y) as u32, image::Rgba([(p >> 16) as u8, (p >> 8) as u8, p as u8, 255]));
                            }
                        }
                    }
                }
            }
            sheet.save(format!("{dir}/{name}.png")).unwrap();
        }
    }

    /// Exports a preview of every pose: `MPETS_PREVIEW=dir cargo test preview -- --ignored`
    #[test]
    #[ignore]
    fn dump_previews() {
        let dir = std::env::var("MPETS_PREVIEW").expect("MPETS_PREVIEW");
        let mut chars = vec![
            ("cat", Character::cat(1)),
            ("person", Character::person(1, &Look::for_gender(false))),
            ("woman", Character::person(1, &Look::for_gender(true))),
            ("dog2d", Character::animal_2d(crate::voxel::Species::Dog, 1, Wear::default())),
            ("rabbit2d", Character::animal_2d(crate::voxel::Species::Rabbit, 1, Wear::default())),
            ("lizard2d", Character::animal_2d(crate::voxel::Species::Lizard, 1, Wear::default())),
            ("roach2d", Character::animal_2d(crate::voxel::Species::Roach, 1, Wear::default())),
            ("snake2d", Character::animal_2d(crate::voxel::Species::Snake, 1, Wear::default())),
            ("duck2d", Character::animal_2d(crate::voxel::Species::Duck, 1, Wear::default())),
            ("bonecat2d", Character::skeleton(Some(crate::voxel::Species::Cat), 1, false)),
            ("bonesnake2d", Character::skeleton(Some(crate::voxel::Species::Snake), 1, false)),
            ("boneman2d", Character::skeleton(None, 1, false)),
        ];
        let src = match std::env::var("MPETS_IMAGE") {
            Ok(p) => Some(image::open(p).unwrap().to_rgba8()),
            Err(_) => Some(synthetic_person()),
        };
        if let Some(src) = src {
            src.save(format!("{dir}/source.png")).unwrap();
            let cut = crate::builder::cut_out(&src).unwrap();
            cut.save(format!("{dir}/cutout.png")).unwrap();
            chars.push(("pixel", Character::from_cutout(&cut, Style::Pixel, 1)));
            chars.push(("detail", Character::from_cutout(&cut, Style::Detail, 1)));
        }
        for (name, ch) in chars {
            let (w, h) = ch.window_size();
            let mut sheet = RgbaImage::from_pixel((w * KEY_COUNT) as u32, h as u32, image::Rgba([235, 235, 240, 255]));
            let mut buf = vec![0u32; w * h];
            for k in 0..KEY_COUNT {
                let key: Key = unsafe { std::mem::transmute(k as u8) };
                let parts = [(Glyph::Heart, -3, -8)];
                ch.compose(&mut buf, w, h, key, 0, if k == Key::Happy as usize { &parts } else { &[] }, std::env::var("MPETS_DIRT").ok().and_then(|v| v.parse().ok()).unwrap_or(0));
                for y in 0..h {
                    for x in 0..w {
                        let c = buf[y * w + x];
                        let a = (c >> 24) as f32 / 255.0;
                        if a == 0.0 {
                            continue;
                        }
                        let bg = sheet.get_pixel((k * w + x) as u32, y as u32).0;
                        let mix = |sh: u32, b: u8| (((c >> sh) & 0xFF) as f32 + b as f32 * (1.0 - a)) as u8;
                        sheet.put_pixel((k * w + x) as u32, y as u32, image::Rgba([mix(16, bg[0]), mix(8, bg[1]), mix(0, bg[2]), 255]));
                    }
                }
            }
            sheet.save(format!("{dir}/{name}.png")).unwrap();
        }
    }

    /// Sitting, crawling and rolling poses of every kind of figure, one row each, facing right
    /// then left. `MPETS_PREVIEW=dir cargo test moves_sheet -- --ignored`
    #[test]
    #[ignore]
    fn moves_sheet() {
        let dir = std::env::var("MPETS_PREVIEW").expect("MPETS_PREVIEW");
        let keys = [Key::Stand, Key::Reach, Key::Walk0];
        let cut = crate::builder::cut_out(&synthetic_person()).unwrap();
        let chars = [
            Character::cat(1),
            Character::person(1, &Look { hat: 6, ..Look::for_gender(false) }),
            Character::animal_2d(crate::voxel::Species::Dog, 1, Wear::default()),
            Character::from_cutout(&cut, Style::Detail, 1),
            Character::cat_3d(1),
            Character::person_3d(1, &Look::for_gender(true)),
            Character::animal_3d(crate::voxel::Species::Dog, 1, Wear::default()),
        ];
        let (cw, chh) = (150usize, 150usize);
        let cols = keys.len() * 2;
        let mut sheet = RgbaImage::from_pixel((cw * cols) as u32, (chh * chars.len()) as u32, image::Rgba([235, 235, 240, 255]));
        for (r, ch) in chars.iter().enumerate() {
            let (w, h) = ch.window_size();
            let mut buf = vec![0u32; w * h];
            for (i, &key) in keys.iter().enumerate() {
                for side in 0..2 {
                    let view = if ch.turns() { (side * crate::voxel::VIEWS / 2) as u8 } else { side as u8 };
                    ch.compose(&mut buf, w, h, key, view, &[], 0);
                    let k = ((cw - 4) as f32 / w as f32).min((chh - 4) as f32 / h as f32).min(1.0);
                    let col = side * keys.len() + i;
                    for y in 0..chh - 2 {
                        for x in 0..cw - 2 {
                            let (sx, sy) = ((x as f32 / k) as usize, (y as f32 / k) as usize);
                            if sx >= w || sy >= h {
                                continue;
                            }
                            let c = buf[sy * w + sx];
                            if c >> 24 > 0x80 {
                                sheet.put_pixel((col * cw + x) as u32, (r * chh + y) as u32, image::Rgba([(c >> 16) as u8, (c >> 8) as u8, c as u8, 255]));
                            }
                        }
                    }
                }
            }
        }
        sheet.save(format!("{dir}/moves.png")).unwrap();
    }

    /// Synthetic "full-body person" on a plain, slightly noisy background.
    fn synthetic_person() -> RgbaImage {
        let mut im = RgbaImage::new(400, 800);
        let rects: [((u32, u32, u32, u32), [u8; 3]); 9] = [
            ((165, 40, 235, 70), [60, 40, 30]),
            ((165, 70, 235, 150), [240, 200, 170]),
            ((140, 150, 260, 420), [220, 60, 80]),
            ((100, 160, 135, 400), [240, 200, 170]),
            ((265, 160, 300, 400), [240, 200, 170]),
            ((150, 420, 195, 720), [40, 60, 120]),
            ((205, 420, 250, 720), [40, 60, 120]),
            ((140, 720, 197, 750), [30, 30, 30]),
            ((203, 720, 260, 750), [30, 30, 30]),
        ];
        for (x, y, p) in im.enumerate_pixels_mut() {
            let n = ((x * 7 + y * 13) % 9) as u8;
            let mut c = [205 + n, 220 + n, 232 + n / 2];
            for ((x0, y0, x1, y1), col) in rects {
                if x >= x0 && x < x1 && y >= y0 && y < y1 {
                    c = col;
                }
            }
            if (180..190).contains(&x) && (95..105).contains(&y) || (210..220).contains(&x) && (95..105).contains(&y) {
                c = [30, 30, 30];
            }
            *p = image::Rgba([c[0], c[1], c[2], 255]);
        }
        im
    }
}

#[cfg(test)]
mod photo_rig {
    use super::*;

    const SKIN: u32 = 0xFFF0_B090;
    const SUIT: u32 = 0xFF20_2840;
    const EYE: u32 = 0xFF18_1010;

    /// A standing figure: big head with two eyes, torso `body` wide, arms `arm` wide hanging
    /// `gap` px from the body below the armpit, legs `legs` long with a gap between them.
    fn figure(body: i32, arm: i32, gap: i32, legs: i32) -> Frame {
        let w = (body + 2 * (arm + gap) + 6) as usize;
        let torso_end = 62;
        let h = (torso_end + legs) as usize;
        let mut f = Frame::new(w, h);
        let cx = w as i32 / 2;
        let fill = |f: &mut Frame, x0: i32, y0: i32, x1: i32, y1: i32, c: u32| {
            for y in y0..y1 {
                for x in x0..x1 {
                    f.set(x, y, c);
                }
            }
        };
        for y in 2..32i32 {
            for x in 0..w as i32 {
                if (x - cx).pow(2) + (y - 17).pow(2) <= 15 * 15 {
                    f.set(x, y, SKIN);
                }
            }
        }
        fill(&mut f, cx - 6, 14, cx - 3, 17, EYE);
        fill(&mut f, cx + 3, 14, cx + 6, 17, EYE);
        fill(&mut f, cx - 3, 31, cx + 3, 34, SKIN);
        let (l, r) = (cx - body / 2, cx + body / 2);
        fill(&mut f, l, 34, r, torso_end, SUIT);
        // Shoulders join the arms to the body; lower down the arms hang free.
        fill(&mut f, l - gap - arm, 36, l, 44, SUIT);
        fill(&mut f, r, 36, r + gap + arm, 44, SUIT);
        fill(&mut f, l - gap - arm, 44, l - gap, 58, SUIT);
        fill(&mut f, r + gap, 44, r + gap + arm, 58, SUIT);
        fill(&mut f, l - gap - arm, 58, l - gap, 62, SKIN);
        fill(&mut f, r + gap, 58, r + gap + arm, 62, SKIN);
        let leg = (body / 2 - 2).max(3);
        fill(&mut f, cx - 1 - leg, torso_end, cx - 1, h as i32, SUIT);
        fill(&mut f, cx + 1, torso_end, cx + 1 + leg, h as i32, SUIT);
        f
    }

    #[test]
    fn eyes_arms_and_legs_are_found_on_fat_thin_and_chibi_bodies() {
        for (name, body, arm, gap, legs) in [("normal", 26, 6, 2, 34), ("fat", 48, 9, 2, 26), ("thin", 12, 4, 2, 40), ("chibi", 30, 6, 2, 12)] {
            let f = figure(body, arm, gap, legs);
            let eyes = find_eyes(&f);
            assert_eq!(eyes.len(), 2, "{name}: eyes {eyes:?}");
            let arms = find_arms(&f);
            assert!(arms.iter().all(Option::is_some), "{name}: arms");
            for l in arms.iter().flatten() {
                assert!(l.hand.1 > 55.0 && l.pivot.1 < 46.0, "{name}: arm from {:?} to {:?}", l.pivot, l.hand);
            }
            let (cy, cx) = find_crotch(&f).unwrap_or_else(|| panic!("{name}: no crotch"));
            assert!((cy - 62).abs() <= 2 && (cx - f.w as i32 / 2).abs() <= 1, "{name}: crotch {cy},{cx}");
            // Posed arms stay on the body: nothing floats apart from the figure.
            let ink = |f: &Frame| f.px.iter().filter(|&&c| c != 0).count();
            for pose in [(170.0, 178.0), (90.0, 90.0), (90.0, 160.0), (-40.0, -90.0), (30.0, 120.0)] {
                let up = pose_limbs(&f, &arms, pose, pose);
                let mut solid = up.clone();
                drop_specks(&mut solid, ink(&up) / 6);
                assert_eq!(ink(&solid), ink(&up), "{name}: an arm came off the body at {pose:?}");
            }
            let shut = shut_eyes(&f, &eyes);
            assert!(eyes.iter().all(|e| (e.0..e.2).all(|x| shut.get(x, e.1) != EYE)), "{name}: eyes shut");
        }
    }
}

