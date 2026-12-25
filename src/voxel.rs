use std::collections::HashMap;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

use crate::character::{palette, Key};
use crate::look::{Look, Wear, HAIR_COLORS};

/// Yaw steps rendered per pose (22.5 degrees apart).
pub const VIEWS: usize = 16;
/// Camera tilt: it looks slightly down at the pet.
const ELEV: f32 = 0.36;
const OUTLINE: u32 = 0xFF2B_2233;
const MAX_PARTS: usize = 12;

/// Face voxel codes, colored per expression at render time.
const EYE_TOP: u8 = b'1';
const EYE_LOW: u8 = b'2';
const CHEEK: u8 = b'3';
const MOUTH: u8 = b'4';

type M3 = [[f32; 3]; 3];

fn mul(a: &M3, b: &M3) -> M3 {
    let mut o = [[0.0; 3]; 3];
    for (i, row) in o.iter_mut().enumerate() {
        for (j, v) in row.iter_mut().enumerate() {
            *v = (0..3).map(|k| a[i][k] * b[k][j]).sum();
        }
    }
    o
}

fn apply(m: &M3, v: [f32; 3]) -> [f32; 3] {
    [
        m[0][0] * v[0] + m[0][1] * v[1] + m[0][2] * v[2],
        m[1][0] * v[0] + m[1][1] * v[1] + m[1][2] * v[2],
        m[2][0] * v[0] + m[2][1] * v[1] + m[2][2] * v[2],
    ]
}

/// Rotation from (roll about the forward x axis, turn about up y, pitch about lateral z),
/// applied in that order. Model axes: x forward, y up, z toward the pet's left side.
fn rot([rx, ry, rz]: [f32; 3]) -> M3 {
    let (sx, cx) = rx.sin_cos();
    let (sy, cy) = ry.sin_cos();
    let (sz, cz) = rz.sin_cos();
    let x = [[1.0, 0.0, 0.0], [0.0, cx, -sx], [0.0, sx, cx]];
    let y = [[cy, 0.0, sy], [0.0, 1.0, 0.0], [-sy, 0.0, cy]];
    let z = [[cz, -sz, 0.0], [sz, cz, 0.0], [0.0, 0.0, 1.0]];
    mul(&y, &mul(&z, &x))
}

struct Part {
    /// Voxel centers in part space, palette code, outward normal (zero inside).
    vox: Vec<([f32; 3], u8, [f32; 3])>,
    parent: Option<usize>,
    /// Joint position in the parent's space (world space for the root).
    joint: [f32; 3],
}

/// A posable voxel figure made of rigid parts joined in a tree.
pub struct Model {
    parts: Vec<Part>,
    /// Color code used where a face feature is hidden (closed eye, no blush).
    skin: u8,
    /// Color of open eyes (light eyes on dark fur so they still show).
    eye: u8,
}

struct Builder {
    parts: Vec<(HashMap<[i32; 3], u8>, Option<usize>, [f32; 3])>,
}

impl Builder {
    fn new() -> Self {
        Builder { parts: Vec::new() }
    }

    fn part(&mut self, parent: Option<usize>, joint: [f32; 3]) -> usize {
        self.parts.push((HashMap::new(), parent, joint));
        self.parts.len() - 1
    }

    fn fill(&mut self, p: usize, x: (i32, i32), y: (i32, i32), z: (i32, i32), c: u8) {
        for xx in x.0..=x.1 {
            for yy in y.0..=y.1 {
                for zz in z.0..=z.1 {
                    self.parts[p].0.insert([xx, yy, zz], c);
                }
            }
        }
    }

    fn set(&mut self, p: usize, x: i32, y: i32, z: i32, c: u8) {
        self.parts[p].0.insert([x, y, z], c);
    }

    /// Recolors existing voxels in the box.
    fn paint(&mut self, p: usize, x: (i32, i32), y: (i32, i32), z: (i32, i32), c: u8) {
        for (k, v) in self.parts[p].0.iter_mut() {
            if (x.0..=x.1).contains(&k[0]) && (y.0..=y.1).contains(&k[1]) && (z.0..=z.1).contains(&k[2]) {
                *v = c;
            }
        }
    }

    fn remove(&mut self, p: usize, x: i32, y: i32, z: i32) {
        self.parts[p].0.remove(&[x, y, z]);
    }

    /// Keeps the outer two layers of every part (inner voxels are never seen) and works out
    /// the surface normals used for shading.
    fn build(self, skin: u8) -> Model {
        self.build_eyes(skin, b'K')
    }

    fn build_eyes(self, skin: u8, eye: u8) -> Model {
        const DIRS: [[i32; 3]; 6] = [[1, 0, 0], [-1, 0, 0], [0, 1, 0], [0, -1, 0], [0, 0, 1], [0, 0, -1]];
        let parts = self
            .parts
            .into_iter()
            .map(|(map, parent, joint)| {
                let open = |k: &[i32; 3]| DIRS.iter().any(|d| !map.contains_key(&[k[0] + d[0], k[1] + d[1], k[2] + d[2]]));
                let mut keys: Vec<&[i32; 3]> = map.keys().collect();
                keys.sort();
                let vox = keys
                    .into_iter()
                    .filter(|k| open(k) || DIRS.iter().any(|d| open(&[k[0] + d[0], k[1] + d[1], k[2] + d[2]])))
                    .map(|k| {
                        let mut n = [0.0f32; 3];
                        for d in DIRS {
                            if !map.contains_key(&[k[0] + d[0], k[1] + d[1], k[2] + d[2]]) {
                                n[0] += d[0] as f32;
                                n[1] += d[1] as f32;
                                n[2] += d[2] as f32;
                            }
                        }
                        let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
                        if len > 0.0 {
                            n = [n[0] / len, n[1] / len, n[2] / len];
                        }
                        ([k[0] as f32, k[1] as f32, k[2] as f32], map[k], n)
                    })
                    .collect();
                Part { vox, parent, joint }
            })
            .collect();
        Model { parts, skin, eye }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Eyes {
    Open,
    Closed,
    Happy,
    Wide,
    Sad,
    Angry,
}

/// Joint rotations of every part plus a whole-body shift and the facial expression.
#[derive(Clone, Copy, PartialEq)]
pub struct Pose {
    rot: [[f32; 3]; MAX_PARTS],
    shift: [f32; 3],
    eyes: Eyes,
    blush: bool,
    mouth: bool,
}

impl Pose {
    fn new() -> Self {
        Pose { rot: [[0.0; 3]; MAX_PARTS], shift: [0.0; 3], eyes: Eyes::Open, blush: false, mouth: false }
    }
    fn eyes(mut self, e: Eyes) -> Self {
        self.eyes = e;
        self
    }
    fn blush(mut self) -> Self {
        self.blush = true;
        self
    }
    fn mouth(mut self) -> Self {
        self.mouth = true;
        self
    }
}

/// One rendered view, premultiplied ARGB, with the model origin at the horizontal center.
pub struct Shot {
    pub w: usize,
    pub h: usize,
    pub px: Vec<u32>,
}

fn shade(c: u32, k: f32) -> u32 {
    let ch = |s: u32| ((((c >> s) & 0xFF) as f32 * k).min(255.0)) as u32;
    0xFF00_0000 | ch(16) << 16 | ch(8) << 8 | ch(0)
}

/// Turns a person's head with its bob of hair into a skull: rounded off, a narrower jaw and
/// hollow eye sockets.
fn round_skull(part: &mut Part) {
    let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
    for (v, _, _) in &part.vox {
        for k in 0..3 {
            lo[k] = lo[k].min(v[k]);
            hi[k] = hi[k].max(v[k]);
        }
    }
    let tall = (hi[1] - lo[1]).max(1.0);
    part.vox.retain_mut(|(v, _, n)| {
        let f = |k: usize| (v[k] - (lo[k] + hi[k]) / 2.0) / ((hi[k] - lo[k]) / 2.0).max(1.0);
        let jaw = if v[1] < lo[1] + tall * 0.3 { 0.72 } else { 1.0 };
        let keep = (f(0).abs().powi(3) + (f(2) / jaw).abs().powi(3) + f(1).max(0.0).powi(3)) < 1.45;
        if keep && *n == [0.0; 3] {
            *n = [0.0, 0.7, 0.7];
        }
        keep
    });
    let eyes: Vec<[f32; 3]> = part.vox.iter().filter(|v| matches!(v.1, EYE_TOP | EYE_LOW)).map(|v| v.0).collect();
    for (v, c, _) in &mut part.vox {
        if eyes.iter().any(|e| (0..3).map(|k| (e[k] - v[k]).powi(2)).sum::<f32>() < 1.1) {
            *c = b'K';
        }
    }
}

impl Model {
    /// The figure as bones: a skull, a spine with ribs, and thin limbs with knobs at the joints.
    /// `upright` figures have their spine standing up (people), the others along the back.
    pub fn skeleton(mut self, upright: bool) -> Model {
        const BONE: u8 = b'W';
        for (i, part) in self.parts.iter_mut().enumerate() {
            if i == 1 {
                for v in &mut part.vox {
                    v.1 = match v.1 {
                        EYE_TOP | EYE_LOW | b'K' => v.1,
                        MOUTH => b'K',
                        _ => BONE,
                    };
                }
                if upright {
                    round_skull(part);
                }
                continue;
            }
            let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
            for (v, _, _) in &part.vox {
                for k in 0..3 {
                    lo[k] = lo[k].min(v[k]);
                    hi[k] = hi[k].max(v[k]);
                }
            }
            let long = (0..3).max_by(|&a, &b| (hi[a] - lo[a]).total_cmp(&(hi[b] - lo[b]))).unwrap_or(0);
            let (p, q) = ((long + 1) % 3, (long + 2) % 3);
            let wide = (hi[p] - lo[p]).min(hi[q] - lo[q]) >= 4.0;
            // The voxel nearest the middle of each slice of a limb.
            let off = |v: &[f32; 3]| (v[p] - (lo[p] + hi[p]) / 2.0).powi(2) + (v[q] - (lo[q] + hi[q]) / 2.0).powi(2) + v[p] * 0.001 + v[q] * 0.0001;
            let mut core: HashMap<i32, f32> = HashMap::new();
            for (v, _, _) in &part.vox {
                let best = core.entry(v[long] as i32).or_insert(f32::MAX);
                *best = best.min(off(v));
            }
            part.vox.retain_mut(|(v, c, n)| {
                *c = BONE;
                let skin = *n != [0.0; 3];
                let keep = if i == 0 && wide && upright {
                    (v[2].abs() < 0.6 && skin) || (skin && (v[1] - lo[1]) as i32 % 3 == 2) || v[1] <= lo[1] + 1.0 && skin
                } else if i == 0 && wide {
                    let spine = v[1] >= hi[1] && v[2].abs() < 0.6;
                    spine || (skin && (v[0] - lo[0]) as i32 % 3 == 1 && v[1] > lo[1])
                } else {
                    let knob = v[long] <= lo[long] || v[long] >= hi[long];
                    knob || off(v) <= core[&(v[long] as i32)]
                };
                if keep && !skin {
                    *n = [0.0, 0.7, 0.7];
                }
                keep
            });
        }
        self.skin = BONE;
        self.eye = b'K';
        self
    }

    fn color(&self, code: u8, pose: &Pose) -> u32 {
        let c = match code {
            EYE_TOP => match pose.eyes {
                Eyes::Open | Eyes::Wide | Eyes::Happy | Eyes::Angry => self.eye,
                Eyes::Closed | Eyes::Sad => self.skin,
            },
            EYE_LOW => match pose.eyes {
                Eyes::Happy => self.skin,
                Eyes::Closed | Eyes::Sad => b'K',
                _ => self.eye,
            },
            CHEEK if pose.blush || pose.eyes == Eyes::Angry => {
                if pose.eyes == Eyes::Angry {
                    b'R'
                } else {
                    b'P'
                }
            }
            CHEEK => self.skin,
            MOUTH if pose.mouth => b'r',
            MOUTH => b'P',
            c => c,
        };
        palette(c)
    }

    /// Draws the posed model seen from `yaw` (0 = facing right, PI/2 = facing the viewer):
    /// one pixel per voxel, three shading tones, a dark outline and dark edges where a nearer
    /// part covers a farther one.
    pub fn render(&self, pose: &Pose, yaw: f32) -> Shot {
        self.render_at(pose, yaw, ELEV)
    }

    /// Like `render` with the camera tilted down by `elev` (0 = flat side view, for 2D style).
    pub fn render_at(&self, pose: &Pose, yaw: f32, elev: f32) -> Shot {
        let n = self.parts.len();
        let mut world: Vec<(M3, [f32; 3])> = Vec::with_capacity(n);
        for (i, p) in self.parts.iter().enumerate() {
            let r = rot(pose.rot[i]);
            let t = match p.parent {
                None => [p.joint[0] + pose.shift[0], p.joint[1] + pose.shift[1], p.joint[2] + pose.shift[2]],
                Some(q) => {
                    let (pm, pt) = &world[q];
                    let j = apply(pm, p.joint);
                    [pt[0] + j[0], pt[1] + j[1], pt[2] + j[2]]
                }
            };
            let m = match p.parent {
                None => r,
                Some(q) => mul(&world[q].0, &r),
            };
            world.push((m, t));
        }
        let (sy, cy) = yaw.sin_cos();
        let (se, ce) = elev.sin_cos();
        let cam = |v: [f32; 3]| {
            let xc = v[0] * cy - v[2] * sy;
            let zc = v[0] * sy + v[2] * cy;
            (xc, v[1] * ce - zc * se, zc * ce + v[1] * se)
        };
        let light = {
            let l = [-0.45f32, 0.75, 0.55];
            let k = (l[0] * l[0] + l[1] * l[1] + l[2] * l[2]).sqrt();
            [l[0] / k, l[1] / k, l[2] / k]
        };
        let mut pts: Vec<(f32, f32, f32, u32)> = Vec::new();
        for (i, p) in self.parts.iter().enumerate() {
            let (m, t) = &world[i];
            for &(v, code, nrm) in &p.vox {
                let w = apply(m, v);
                let (sx, up, depth) = cam([w[0] + t[0], w[1] + t[1], w[2] + t[2]]);
                let base = self.color(code, pose);
                let k = if nrm == [0.0; 3] {
                    0.8
                } else {
                    let (nx, ny, nz) = cam(apply(m, nrm));
                    let d = nx * light[0] + ny * light[1] + nz * light[2];
                    if d > 0.5 {
                        1.06
                    } else if d > 0.1 {
                        0.94
                    } else {
                        0.8
                    }
                };
                pts.push((sx, -up, depth, shade(base, k)));
            }
        }
        let (mut x0, mut x1, mut y0, mut y1) = (f32::MAX, f32::MIN, f32::MAX, f32::MIN);
        for p in &pts {
            x0 = x0.min(p.0);
            x1 = x1.max(p.0);
            y0 = y0.min(p.1);
            y1 = y1.max(p.1);
        }
        // Symmetric around the model origin so turning never shifts the pet sideways.
        let half = (-x0).max(x1).round() as i32 + 2;
        let top = y0.round() as i32 - 1;
        let w = (half * 2 + 1) as usize;
        let h = (y1.round() as i32 - top + 2) as usize;
        let mut px = vec![0u32; w * h];
        let mut zb = vec![f32::MIN; w * h];
        for &(sx, sy, d, c) in &pts {
            let x = sx.round() as i32 + half;
            let y = sy.round() as i32 - top;
            if x < 0 || y < 0 || x as usize >= w || y as usize >= h {
                continue;
            }
            let i = y as usize * w + x as usize;
            if d > zb[i] {
                zb[i] = d;
                px[i] = c;
            }
        }
        // Pinholes left by rotated voxel grids.
        for y in 1..h - 1 {
            for x in 1..w - 1 {
                let i = y * w + x;
                if px[i] != 0 {
                    continue;
                }
                let pair = if px[i - 1] != 0 && px[i + 1] != 0 {
                    Some(if zb[i - 1] > zb[i + 1] { i - 1 } else { i + 1 })
                } else if px[i - w] != 0 && px[i + w] != 0 {
                    Some(if zb[i - w] > zb[i + w] { i - w } else { i + w })
                } else {
                    None
                };
                if let Some(j) = pair {
                    px[i] = px[j];
                    zb[i] = zb[j];
                }
            }
        }
        // Edges between a near part and the farther surface behind it.
        let mut out = px.clone();
        for y in 0..h {
            for x in 0..w {
                let i = y * w + x;
                if px[i] == 0 {
                    continue;
                }
                // A level surface seen from above steps ~2.7 in depth per pixel, so only larger
                // jumps are real edges.
                let near = |j: usize| px[j] != 0 && zb[j] > zb[i] + 4.0;
                if (x > 0 && near(i - 1)) || (x + 1 < w && near(i + 1)) || (y > 0 && near(i - w)) || (y + 1 < h && near(i + w)) {
                    out[i] = OUTLINE;
                }
            }
        }
        // Silhouette outline.
        for y in 0..h {
            for x in 0..w {
                let i = y * w + x;
                if px[i] != 0 {
                    continue;
                }
                let solid = (x > 0 && px[i - 1] != 0) || (x + 1 < w && px[i + 1] != 0) || (y > 0 && px[i - w] != 0) || (y + 1 < h && px[i + w] != 0);
                if solid {
                    out[i] = OUTLINE;
                }
            }
        }
        Shot { w, h, px: out }
    }
}

/// Yaw of view `i`.
pub fn view_yaw(i: usize) -> f32 {
    i as f32 * TAU / VIEWS as f32
}

/// Nearest view for a yaw.
pub fn view_of(yaw: f32) -> usize {
    ((yaw / TAU * VIEWS as f32).round() as i64).rem_euclid(VIEWS as i64) as usize
}

// Cat

const C_BODY: usize = 0;
const C_HEAD: usize = 1;
/// Legs: front left, front right, back left, back right ("left" = +z).
const C_LEGS: [usize; 4] = [2, 3, 4, 5];
const C_TAIL: usize = 6;
const C_TIP: usize = 7;

fn cat_model(w: Wear) -> Model {
    let mut b = Builder::new();
    let body = b.part(None, [0.0, 7.0, 0.0]);
    b.fill(body, (-6, 6), (-3, 2), (-3, 3), b'O');
    for x in -6i32..=6 {
        if x.rem_euclid(3) == 0 {
            b.paint(body, (x, x), (0, 2), (-3, 3), b'o');
        }
    }
    b.paint(body, (-5, 6), (-3, -3), (-2, 2), b'W');
    b.paint(body, (6, 6), (-3, 0), (-2, 2), b'W');
    let head = b.part(Some(body), [6.0, 2.0, 0.0]);
    b.fill(head, (-2, 4), (-1, 5), (-4, 4), b'O');
    for z in [-4, 4] {
        b.remove(head, 4, 5, z);
        b.remove(head, -2, 5, z);
    }
    b.fill(head, (3, 5), (-1, 1), (-2, 2), b'W');
    b.remove(head, 5, 1, -2);
    b.remove(head, 5, 1, 2);
    b.set(head, 5, 1, 0, b'P');
    b.set(head, 5, -1, 0, MOUTH);
    for s in [-1, 1] {
        // Eyes wrap around the face corners so they show from the side as well.
        for (x, z) in [(4, 3 * s), (3, 4 * s)] {
            b.set(head, x, 3, z, EYE_TOP);
            b.set(head, x, 2, z, EYE_LOW);
        }
        b.set(head, 4, 1, 3 * s, CHEEK);
        b.fill(head, (0, 1), (6, 6), (2 * s, 4 * s).min_max(), b'O');
        b.fill(head, (0, 1), (7, 7), (3 * s, 4 * s).min_max(), b'O');
        b.set(head, 1, 6, 3 * s, b'P');
    }
    for (i, (x, z)) in [(4.0, 2.0), (4.0, -1.0), (-4.0, 2.0), (-4.0, -1.0)].into_iter().enumerate() {
        let leg = b.part(Some(body), [x, -2.0, z]);
        debug_assert_eq!(leg, C_LEGS[i]);
        b.fill(leg, (-1, 0), (-5, 0), (-1, 0), b'O');
        b.paint(leg, (-1, 0), (-5, -5), (-1, 0), b'W');
    }
    let tail = b.part(Some(body), [-6.0, 2.0, 0.0]);
    b.fill(tail, (-1, 0), (0, 4), (0, 0), b'O');
    let tip = b.part(Some(tail), [-0.5, 4.5, 0.0]);
    b.fill(tip, (-1, 0), (0, 3), (0, 0), b'O');
    b.paint(tip, (-1, 0), (2, 3), (0, 0), b'o');
    let (skin, eye) = paint_coat(&mut b, Species::Cat, w.coat, b'O');
    dress(&mut b, w);
    b.build_eyes(skin, eye)
}

trait MinMax {
    fn min_max(self) -> (i32, i32);
}
impl MinMax for (i32, i32) {
    fn min_max(self) -> (i32, i32) {
        (self.0.min(self.1), self.0.max(self.1))
    }
}

/// Cat pose for a key. Leg pitch > 0 swings a leg forward; body pitch > 0 lifts the nose.
pub fn cat_pose(key: Key) -> Pose {
    let mut p = Pose::new();
    p.rot[C_TAIL] = [0.0, 0.0, 0.55];
    p.rot[C_TIP] = [0.0, 0.0, -0.6];
    let legs = |p: &mut Pose, a: [f32; 4]| {
        for (i, v) in a.into_iter().enumerate() {
            p.rot[C_LEGS[i]][2] = v;
        }
    };
    let sit = |p: &mut Pose| {
        let b = 0.75;
        p.rot[C_BODY][2] = b;
        p.rot[C_HEAD][2] = -b;
        legs(p, [-b, -b, FRAC_PI_2 - b + 0.15, FRAC_PI_2 - b + 0.15]);
        p.rot[C_TAIL] = [0.0, 0.0, 1.9 - b];
        p.rot[C_TIP] = [0.0, 0.0, 0.5];
    };
    let loaf = |p: &mut Pose| {
        p.shift[1] = -4.0;
        legs(p, [1.35, 1.35, -1.5, -1.5]);
        p.rot[C_TAIL] = [0.0, 0.0, 1.55];
        p.rot[C_TIP] = [0.0, 0.0, 0.45];
    };
    let lie = |p: &mut Pose| {
        p.rot[C_BODY][0] = -1.35;
        p.rot[C_HEAD][0] = 1.0;
        legs(p, [0.5, 0.3, -0.4, -0.6]);
        p.rot[C_TAIL] = [0.0, 0.0, 1.6];
        p.rot[C_TIP] = [0.0, 0.0, 0.3];
    };
    match key {
        Key::Stand | Key::Leg | Key::Back => {}
        Key::Blink => p = p.eyes(Eyes::Closed),
        Key::Tail => {
            p.rot[C_TAIL] = [0.0, 0.0, 0.2];
            p.rot[C_TIP] = [0.0, 0.0, -1.1];
        }
        Key::Walk0 | Key::Walk2 => {
            let s = if key == Key::Walk0 { 1.0 } else { -1.0 };
            legs(&mut p, [0.5 * s, -0.5 * s, -0.5 * s, 0.5 * s]);
            p.rot[C_TAIL] = [0.0, 0.0, 0.75];
        }
        Key::Walk1 | Key::Walk3 => {
            legs(&mut p, [0.1, -0.1, -0.1, 0.1]);
            p.rot[C_TAIL] = [0.0, 0.0, 0.7];
        }
        Key::Loaf => loaf(&mut p),
        Key::LoafBlink | Key::Sleep => {
            loaf(&mut p);
            p = p.eyes(Eyes::Closed);
        }
        Key::Happy | Key::Lick => {
            p.rot[C_HEAD][2] = 0.2;
            p.rot[C_TAIL] = [0.0, 0.0, 0.1];
            p.rot[C_TIP] = [0.0, 0.0, -0.3];
            p = p.eyes(Eyes::Happy);
        }
        Key::Alert => {
            p.rot[C_HEAD][2] = 0.15;
            p.rot[C_TAIL] = [0.0, 0.0, 0.15];
            p.rot[C_TIP] = [0.0, 0.0, 0.0];
            p = p.eyes(Eyes::Wide);
        }
        Key::Air => {
            legs(&mut p, [0.9, 0.7, -0.9, -0.7]);
            p.rot[C_TAIL] = [0.0, 0.0, 1.3];
            p = p.eyes(Eyes::Wide);
        }
        Key::Drag => {
            p.rot[C_BODY][2] = 0.5;
            p.rot[C_HEAD][2] = -0.3;
            legs(&mut p, [-0.5, -0.3, -0.5, -0.7]);
            p.rot[C_TAIL] = [0.0, 0.0, 2.4];
            p.rot[C_TIP] = [0.0, 0.0, 0.2];
            p = p.eyes(Eyes::Wide);
        }
        Key::Sit | Key::BackSit => sit(&mut p),
        Key::SitKnee => {
            // Sitting back like a person: leaning past upright, hind legs out in front, front
            // paws resting on the belly.
            let b = 1.45;
            p.rot[C_BODY][2] = b;
            p.rot[C_HEAD][2] = -b + 0.15;
            legs(&mut p, [0.9 - b, 0.7 - b, FRAC_PI_2 + 0.2 - b + 1.2, FRAC_PI_2 - 0.1 - b + 1.2]);
            p.rot[C_TAIL] = [0.0, 0.0, 1.9 - b];
            p = p.eyes(Eyes::Happy);
        }
        Key::SitBack => {
            // Lounging on one side, propped up on the front legs, hind legs stretched out.
            p.shift[1] = -3.0;
            p.rot[C_BODY][0] = -0.7;
            p.rot[C_HEAD][0] = 0.6;
            legs(&mut p, [-0.2, 0.3, -1.2, -0.9]);
            p.rot[C_TAIL] = [0.0, 0.0, 1.5];
        }
        Key::Kneel => {
            // A bow: chest and front legs folded down to the ground, rear end up, tail high.
            p.rot[C_BODY][2] = -0.3;
            p.rot[C_HEAD][2] = 0.35;
            p.shift[1] = -1.5;
            legs(&mut p, [1.25, 1.25, 0.15, 0.15]);
            p.rot[C_TAIL] = [0.0, 0.0, 0.2];
            p.rot[C_TIP] = [0.0, 0.0, -0.4];
            p = p.eyes(Eyes::Happy);
        }
        Key::SitSide => {
            // Sat with the hind legs swept to one side, front legs straight.
            sit(&mut p);
            p.rot[C_BODY][0] = -0.25;
            p.rot[C_HEAD][0] = 0.2;
            p.rot[C_LEGS[2]] = [0.6, 0.0, FRAC_PI_2 - 0.6];
            p.rot[C_LEGS[3]] = [0.6, 0.0, FRAC_PI_2 - 0.6];
        }
        Key::SitDown => {
            // Haunches on the way down, front legs still straight.
            let b = 0.35;
            p.rot[C_BODY][2] = b;
            p.rot[C_HEAD][2] = -b;
            p.shift[1] = -1.5;
            legs(&mut p, [-b, -b, 1.0 - b, 1.0 - b]);
            p.rot[C_TAIL] = [0.0, 0.0, 1.2];
        }
        Key::Dangle0 | Key::Dangle1 => {
            // Sitting, a front paw and the tail swinging to and fro.
            let s = if key == Key::Dangle0 { 1.0 } else { -1.0 };
            sit(&mut p);
            p.rot[C_LEGS[0]][2] += 0.35 + 0.35 * s;
            p.rot[C_HEAD][0] = 0.15 * s;
            p.rot[C_TAIL] = [0.0, 0.6 * s, 1.15];
            p = p.eyes(Eyes::Happy);
        }
        Key::SitBlink => {
            sit(&mut p);
            p = p.eyes(Eyes::Closed);
        }
        Key::Paw | Key::Reach | Key::Wave0 | Key::Wave1 | Key::RubEyes | Key::Type0 | Key::Pad0 | Key::Comb => {
            sit(&mut p);
            let up = if key == Key::Wave1 { 1.9 } else { 1.3 };
            p.rot[C_LEGS[0]][2] += up;
            if key == Key::RubEyes {
                p = p.eyes(Eyes::Closed);
            } else if matches!(key, Key::Wave0 | Key::Wave1 | Key::Reach) {
                p = p.eyes(Eyes::Happy);
            }
        }
        Key::Type1 | Key::Pad1 => sit(&mut p),
        Key::Lie => lie(&mut p),
        Key::LieBlink => {
            lie(&mut p);
            p = p.eyes(Eyes::Closed);
        }
        Key::Eat0 | Key::Eat1 | Key::Spoon => {
            p.rot[C_HEAD][2] = if key == Key::Eat0 { -0.95 } else { -0.7 };
            legs(&mut p, [-0.2, -0.2, 0.0, 0.0]);
            p = p.eyes(Eyes::Closed);
        }
        Key::Crouch | Key::Squat => {
            p.shift[1] = -2.5;
            p.rot[C_BODY][2] = -0.08;
            legs(&mut p, [0.95, 0.95, -0.95, -0.95]);
            p.rot[C_TAIL] = [0.0, 0.0, 1.45];
            p.rot[C_TIP] = [0.0, 0.0, 0.0];
            p = p.eyes(Eyes::Wide);
        }
        Key::Climb0 | Key::Climb1 => {
            let s = if key == Key::Climb0 { 1.0 } else { -1.0 };
            p.rot[C_BODY][2] = FRAC_PI_2;
            p.rot[C_HEAD][2] = -0.45;
            legs(&mut p, [0.45 * s, -0.45 * s, -0.45 * s, 0.45 * s]);
            p.rot[C_TAIL] = [0.0, 0.0, FRAC_PI_2 + 0.1];
            p.rot[C_TIP] = [0.0, 0.0, -0.2];
        }
        Key::Yawn => {
            sit(&mut p);
            p.rot[C_HEAD][2] += 0.45;
            p = p.eyes(Eyes::Closed).mouth();
        }
        Key::Stretch | Key::Tired => {
            p.rot[C_BODY][2] = -0.28;
            p.rot[C_HEAD][2] = 0.25;
            p.shift[1] = -1.0;
            legs(&mut p, [1.2, 1.2, -0.1, -0.1]);
            p.rot[C_TAIL] = [0.0, 0.0, 0.3];
            p = p.eyes(Eyes::Closed);
        }
        Key::Sad | Key::Cry0 | Key::Cry1 => {
            p.shift[1] = -1.0;
            p.rot[C_HEAD][2] = -0.4;
            legs(&mut p, [0.15, 0.15, -0.15, -0.15]);
            p.rot[C_TAIL] = [0.0, 0.0, 1.9];
            p.rot[C_TIP] = [0.0, 0.0, 0.3];
            p = p.eyes(Eyes::Sad);
        }
        Key::Angry => {
            // Halloween-cat stance: tall on straight legs drawn together, tail bolt upright,
            // head turned to hiss at whoever is in front.
            p.shift[1] = 1.5;
            p.rot[C_HEAD] = [0.0, 0.55, -0.3];
            legs(&mut p, [-0.3, -0.3, 0.3, 0.3]);
            p.rot[C_TAIL] = [0.0, 0.0, -0.15];
            p.rot[C_TIP] = [0.0, 0.0, 0.0];
            p = p.eyes(Eyes::Angry).mouth();
        }
        Key::Curl | Key::CurlBreath | Key::Roll0 | Key::Roll1 | Key::Roll2 | Key::Roll3 => {
            loaf(&mut p);
            p.rot[C_HEAD][2] = if key == Key::CurlBreath { -0.45 } else { -0.55 };
            p.rot[C_HEAD][1] = 0.35;
            p.rot[C_TAIL] = [0.0, -0.9, 1.6];
            p = p.eyes(Eyes::Closed);
        }
        Key::BellyUp => {
            p.rot[C_BODY][0] = -2.7;
            p.rot[C_HEAD][0] = 1.6;
            legs(&mut p, [0.6, 0.3, -0.3, -0.6]);
            p.rot[C_TAIL] = [0.0, 0.0, 1.7];
            p = p.eyes(Eyes::Happy);
        }
        Key::Shake0 | Key::Shake1 => {
            let s = if key == Key::Shake0 { 1.0 } else { -1.0 };
            p.rot[C_BODY][0] = 0.25 * s;
            p.rot[C_HEAD][0] = -0.45 * s;
            p.rot[C_TAIL] = [0.0, 0.5 * s, 0.6];
            p = p.eyes(Eyes::Closed);
        }
        Key::Scrub0 | Key::Scrub1 => {
            sit(&mut p);
            p.rot[C_HEAD][1] = if key == Key::Scrub0 { 0.5 } else { -0.5 };
            p = p.eyes(Eyes::Closed);
        }
        Key::ArmsUp | Key::Lift | Key::Pose | Key::Selfie => {
            sit(&mut p);
            p.rot[C_LEGS[0]][2] += 2.0;
            p.rot[C_LEGS[1]][2] += 2.0;
            p = p.eyes(Eyes::Happy);
        }
        Key::ArmsOut | Key::Tree => {
            legs(&mut p, [0.6, 0.6, -0.6, -0.6]);
            p = p.eyes(Eyes::Happy);
        }
        Key::Shy => {
            loaf(&mut p);
            p.rot[C_HEAD][2] = -0.3;
            p.rot[C_HEAD][1] = 0.4;
            p = p.eyes(Eyes::Closed).blush();
        }
        Key::ChinRest => {
            loaf(&mut p);
            p.rot[C_HEAD][2] = -0.25;
            p = p.eyes(Eyes::Sad);
        }
        Key::Nod => {
            p.rot[C_HEAD][2] = -0.35;
        }
        Key::Tilt => {
            p.rot[C_HEAD][0] = 0.4;
        }
        Key::Punch => {
            // Up on the hind legs a little, a front paw jabbing forward.
            p.rot[C_BODY][2] = 0.35;
            p.rot[C_HEAD][2] = -0.3;
            legs(&mut p, [1.5, 0.3, -0.35, -0.35]);
            p.rot[C_TAIL] = [0.0, 0.0, 1.0];
            p = p.eyes(Eyes::Angry);
        }
        Key::Kick => {
            // Front down, both hind legs kicking out behind.
            p.rot[C_BODY][2] = -0.3;
            p.rot[C_HEAD][2] = 0.3;
            legs(&mut p, [0.2, 0.2, -1.4, -1.2]);
            p.rot[C_TAIL] = [0.0, 0.0, 1.4];
            p = p.eyes(Eyes::Angry);
        }
        Key::Pee => {
            // A hind leg lifted out to the side, tail up.
            p.shift[1] = -1.0;
            legs(&mut p, [0.1, 0.1, -0.35, 0.0]);
            p.rot[C_LEGS[3]] = [0.7, 0.0, -1.35];
            p.rot[C_TAIL] = [0.0, 0.0, 1.2];
            p = p.eyes(Eyes::Closed);
        }
        Key::SitSway0 | Key::SitSway1 => {
            let s = if key == Key::SitSway0 { 1.0 } else { -1.0 };
            sit(&mut p);
            p.rot[C_BODY][0] = 0.18 * s;
            p.rot[C_HEAD][0] = 0.4 * s;
            p.rot[C_TAIL] = [0.0, 0.7 * s, 1.15];
        }
        Key::Crawl0 | Key::Crawl1 => {
            let s = if key == Key::Crawl0 { 1.0 } else { -1.0 };
            p.shift[1] = -2.5;
            legs(&mut p, [0.95 + 0.4 * s, 0.95 - 0.4 * s, -0.95 - 0.4 * s, -0.95 + 0.4 * s]);
            p.rot[C_HEAD][2] = 0.1;
            p.rot[C_TAIL] = [0.0, 0.35 * s, 0.25];
            p.rot[C_TIP] = [0.0, 0.0, 0.0];
            p = p.eyes(Eyes::Wide);
        }
        Key::Run0 => {
            // Stretched out mid-stride: front legs reaching forward, hind legs pushing back.
            p.shift[1] = 1.0;
            p.rot[C_HEAD][2] = 0.1;
            legs(&mut p, [1.15, 0.85, -1.15, -0.85]);
            p.rot[C_TAIL] = [0.0, 0.0, 0.05];
            p.rot[C_TIP] = [0.0, 0.0, 0.0];
        }
        Key::Run1 => {
            // Gathered: front legs swept back under the chest, hind legs swung forward.
            p.rot[C_BODY][2] = 0.12;
            p.rot[C_HEAD][2] = -0.15;
            legs(&mut p, [-0.75, -0.5, 0.8, 0.55]);
            p.rot[C_TAIL] = [0.0, 0.0, 0.3];
            p.rot[C_TIP] = [0.0, 0.0, -0.2];
        }
        Key::Sprawl => {
            // Flat on the belly, front legs out forward, hind legs out behind, chin down.
            p.shift[1] = -4.5;
            legs(&mut p, [1.5, 1.5, -1.5, -1.5]);
            p.rot[C_HEAD][2] = -0.2;
            p.rot[C_TAIL] = [0.0, 0.0, 1.5];
            p.rot[C_TIP] = [0.0, 0.0, 0.0];
            p = p.eyes(Eyes::Happy);
        }
        Key::Beg => {
            // Up on the hind legs, front paws held up in front of the chest.
            let b = 1.25;
            p.rot[C_BODY][2] = b;
            p.rot[C_HEAD][2] = -b + 0.1;
            legs(&mut p, [1.0 - b, 1.0 - b, 0.25 - b, 0.25 - b]);
            p.rot[C_TAIL] = [0.0, 0.0, 1.9 - b];
            p.rot[C_TIP] = [0.0, 0.0, 0.5];
            p = p.eyes(Eyes::Happy);
        }
    }
    p
}

/// Built-in animals; all share the cat's part layout, so they share its poses.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Species {
    Cat,
    Dog,
    Rabbit,
    Lizard,
    Roach,
    Snake,
    Parrot,
    Duck,
}

impl Species {
    /// New species go at the end: sounds sent over the network name a species by its place here.
    pub const ALL: [Species; 8] = [Species::Cat, Species::Dog, Species::Rabbit, Species::Lizard, Species::Roach, Species::Snake, Species::Parrot, Species::Duck];

    pub fn name(self) -> &'static str {
        match self {
            Species::Cat => "Mèo",
            Species::Dog => "Chó",
            Species::Rabbit => "Thỏ",
            Species::Lizard => "Thằn lằn",
            Species::Roach => "Gián",
            Species::Snake => "Rắn",
            Species::Parrot => "Vẹt",
            Species::Duck => "Vịt",
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            Species::Cat => "cat",
            Species::Dog => "dog",
            Species::Rabbit => "rabbit",
            Species::Lizard => "lizard",
            Species::Roach => "roach",
            Species::Snake => "snake",
            Species::Parrot => "parrot",
            Species::Duck => "duck",
        }
    }

    pub fn from_id(s: &str) -> Species {
        Species::ALL.into_iter().find(|x| x.id() == s).unwrap_or(Species::Cat)
    }

    pub fn model(self, w: Wear) -> Model {
        match self {
            Species::Cat => cat_model(w),
            Species::Dog => dog_model(w),
            Species::Rabbit => rabbit_model(w),
            Species::Lizard => lizard_model(w),
            Species::Roach => roach_model(w),
            Species::Snake => snake_model(w),
            Species::Parrot => parrot_model(w),
            Species::Duck => duck_model(w),
        }
    }

    pub fn pose(self) -> fn(Key) -> Pose {
        match self {
            Species::Cat | Species::Dog => cat_pose,
            Species::Rabbit => rabbit_pose,
            Species::Lizard => lizard_pose,
            Species::Roach => roach_pose,
            Species::Snake => snake_pose,
            Species::Parrot => parrot_pose,
            Species::Duck => duck_pose,
        }
    }

    /// Particle anchor (head) as a fraction of the standing side view.
    pub fn head(self) -> (f32, f32) {
        match self {
            Species::Lizard | Species::Roach => (0.85, 0.3),
            Species::Rabbit => (0.75, 0.1),
            Species::Snake => (0.75, 0.15),
            Species::Parrot => (0.7, 0.08),
            Species::Duck => (0.75, 0.1),
            _ => (0.8, 0.12),
        }
    }

    /// Extra screen pixels per voxel over the cat (small flat animals are drawn bigger).
    pub fn zoom(self) -> usize {
        match self {
            Species::Lizard | Species::Roach | Species::Snake => 1,
            _ => 0,
        }
    }
}

/// Fur colours of a species, by index (`Wear::coat`).
pub fn coats(sp: Species) -> &'static [&'static str] {
    match sp {
        Species::Cat => &["Cam vằn", "Mướp xám", "Đen", "Trắng", "Tam thể", "Xiêm", "Socola"],
        Species::Dog => &["Vàng", "Trắng", "Đen", "Đốm", "Nâu"],
        Species::Rabbit => &["Xám", "Trắng", "Nâu", "Đen"],
        Species::Snake => &["Lục", "San hô", "Bạch tạng", "Hổ mang", "Xanh dương", "Đen"],
        Species::Parrot => &["Xanh lá", "Đỏ", "Xanh dương", "Xám", "Vàng"],
        Species::Duck => &["Trắng", "Vàng", "Cổ xanh", "Nâu", "Đen"],
        Species::Lizard | Species::Roach => &["Tự nhiên"],
    }
}

/// Coarse cell hash, for patches (calico, dalmatian) that stay put from frame to frame.
fn patch(k: &[i32; 3], part: usize, cell: i32) -> u32 {
    let (x, y, z) = (k[0].div_euclid(cell), k[1].div_euclid(cell), k[2].div_euclid(cell));
    let mut h = (x as u32).wrapping_mul(0x9E37_79B1) ^ (y as u32).wrapping_mul(0x85EB_CA77) ^ (z as u32).wrapping_mul(0xC2B2_AE3D) ^ (part as u32) << 7;
    h ^= h >> 15;
    h.wrapping_mul(0x2C1B_3C6D) >> 8
}

/// Recolours the fur for coat `coat` and returns (skin code for shut eyes, open-eye colour).
fn paint_coat(b: &mut Builder, sp: Species, coat: u8, skin: u8) -> (u8, u8) {
    // (fur, stripes or ears, belly) of the base model, replaced per coat.
    let (fur, mark, belly) = match sp {
        Species::Cat => (b'O', b'o', b'W'),
        Species::Dog => (b'w', b'b', b'W'),
        Species::Snake => (b'l', b'L', b'n'),
        Species::Parrot => (b'l', b'U', b'y'),
        Species::Duck => (b'H', b'k', b'W'),
        _ => (b'k', b'k', b'W'),
    };
    let swap: Option<(u8, u8, u8, u8)> = match (sp, coat) {
        (Species::Cat, 1) => Some((b'G', b'g', b'W', b'K')),
        (Species::Cat, 2) => Some((b'g', b'j', b'g', b'Y')),
        (Species::Cat, 3) => Some((b'H', b'k', b'H', b'K')),
        (Species::Cat, 6) => Some((b'd', b'h', b'w', b'Y')),
        (Species::Dog, 1) => Some((b'H', b'k', b'H', b'K')),
        (Species::Dog, 2) => Some((b'g', b'j', b'w', b'n')),
        (Species::Dog, 4) => Some((b'd', b'h', b'w', b'n')),
        (Species::Rabbit, 1) => Some((b'H', b'H', b'H', b'R')),
        (Species::Rabbit, 2) => Some((b'w', b'w', b'W', b'K')),
        (Species::Rabbit, 3) => Some((b'g', b'g', b'W', b'n')),
        (Species::Snake, 1) => Some((b'R', b'j', b'n', b'K')),
        (Species::Snake, 2) => Some((b'n', b'O', b'H', b'R')),
        (Species::Snake, 3) => Some((b'b', b'h', b'w', b'K')),
        (Species::Snake, 4) => Some((b'U', b'u', b'W', b'K')),
        (Species::Snake, 5) => Some((b'g', b'j', b'k', b'Y')),
        (Species::Parrot, 1) => Some((b'R', b'U', b'Y', b'K')),
        (Species::Parrot, 2) => Some((b'U', b'B', b'Y', b'K')),
        (Species::Parrot, 3) => Some((b'G', b'r', b'k', b'K')),
        (Species::Parrot, 4) => Some((b'Y', b'l', b'O', b'K')),
        (Species::Duck, 1) => Some((b'n', b'y', b'W', b'K')),
        (Species::Duck, 3) => Some((b'w', b'b', b'W', b'K')),
        (Species::Duck, 4) => Some((b'g', b'j', b'k', b'Y')),
        _ => None,
    };
    if let Some((f, m, bl, eye)) = swap {
        for (part, (map, _, _)) in b.parts.iter_mut().enumerate() {
            let _ = part;
            for c in map.values_mut() {
                *c = if *c == fur {
                    f
                } else if *c == mark {
                    m
                } else if *c == belly {
                    bl
                } else {
                    *c
                };
            }
        }
        return (f, eye);
    }
    match (sp, coat) {
        // Calico: white with big orange and black patches.
        (Species::Cat, 4) => {
            for (part, (map, _, _)) in b.parts.iter_mut().enumerate() {
                for (k, c) in map.iter_mut() {
                    if *c == fur || *c == mark || *c == belly {
                        *c = match patch(k, part, 3) % 4 {
                            0 => b'O',
                            1 => b'j',
                            _ => b'W',
                        };
                    }
                }
            }
            (b'W', b'K')
        }
        // Siamese: cream body, dark legs, tail, ears and face.
        (Species::Cat, 5) => {
            for (part, (map, _, _)) in b.parts.iter_mut().enumerate() {
                for (k, c) in map.iter_mut() {
                    if *c == fur || *c == mark || *c == belly {
                        let point = part >= 2 || (part == 1 && (k[1] >= 6 || k[0] >= 4));
                        *c = if point { b'd' } else { b'W' };
                    }
                }
            }
            (b'W', b'u')
        }
        // Mallard drake: green head over a white collar, brown chest, grey body.
        (Species::Duck, 2) => {
            for (part, (map, _, _)) in b.parts.iter_mut().enumerate() {
                for (k, c) in map.iter_mut() {
                    if *c == fur || *c == mark || *c == belly {
                        *c = match part {
                            C_HEAD if k[1] >= 2 => b'l',
                            C_HEAD if k[1] == 1 => b'H',
                            C_HEAD => b'd',
                            C_BODY if k[0] >= 2 => b'd',
                            C_BODY => b'G',
                            _ if *c == mark => b'U',
                            _ => b'q',
                        };
                    }
                }
            }
            (b'l', b'K')
        }
        // Dalmatian: white with small black spots.
        (Species::Dog, 3) => {
            for (part, (map, _, _)) in b.parts.iter_mut().enumerate() {
                for (k, c) in map.iter_mut() {
                    if *c == fur || *c == mark || *c == belly {
                        *c = if patch(k, part, 2) % 5 == 0 { b'j' } else { b'H' };
                    }
                }
            }
            (b'H', b'K')
        }
        _ => (skin, b'K'),
    }
}

/// Puts the bought clothes on an animal: collar / bow tie / bandana at the front of the body,
/// a hat on top of the head (between the ears), sunglasses over the eyes. Works for every
/// species from the shape of its body (part 0) and head (part 1).
fn dress(b: &mut Builder, w: Wear) {
    let bounds = |b: &Builder, p: usize, f: &dyn Fn(&[i32; 3]) -> bool| {
        let (mut lo, mut hi) = ([i32::MAX; 3], [i32::MIN; 3]);
        for k in b.parts[p].0.keys().filter(|k| f(k)) {
            for i in 0..3 {
                lo[i] = lo[i].min(k[i]);
                hi[i] = hi[i].max(k[i]);
            }
        }
        (lo, hi)
    };
    let (body, head) = (0, C_HEAD);
    let (blo, bhi) = bounds(b, body, &|_| true);
    if w.neck > 0 {
        let x0 = if w.neck == 4 { bhi[0] - 2 } else { bhi[0] - 1 };
        if w.neck != 2 {
            // A ring around the front of the body: plain, striped (scarf) or beaded (pearls).
            for x in x0..=bhi[0] {
                for y in blo[1] - 1..=bhi[1] + 1 {
                    for z in blo[2] - 1..=bhi[2] + 1 {
                        let edge = y == blo[1] - 1 || y == bhi[1] + 1 || z == blo[2] - 1 || z == bhi[2] + 1;
                        let color = match w.neck {
                            1 => Some(b'R'),
                            4 => Some(if (y + z + x).rem_euclid(2) == 0 { b'R' } else { b'H' }),
                            5 => ((y + z).rem_euclid(2) == 0 && x == bhi[0]).then_some(b'H'),
                            _ => Some(b'B'),
                        };
                        if let (true, Some(c)) = (edge, color) {
                            b.set(body, x, y, z, c);
                        }
                    }
                }
            }
        }
        let front = bhi[0] + 1;
        let y = (blo[1] + bhi[1]) / 2;
        match w.neck {
            1 => b.set(body, front, blo[1], 0, b'Y'),
            4 => {
                // The scarf end hangs down the chest.
                b.fill(body, (front, front), (blo[1] - 2, y), (1, 2), b'R');
                b.paint(body, (front, front), (blo[1] - 1, blo[1] - 1), (1, 2), b'H');
            }
            5 => {
                b.set(body, front, blo[1] - 1, 0, b'H');
                b.set(body, front + 1, blo[1] - 1, 0, b'P');
            }
            2 => {
                for z in -2..=2 {
                    b.set(body, front, y, z, if z == 0 { b'm' } else { b'M' });
                }
                b.set(body, front, y + 1, -2, b'M');
                b.set(body, front, y + 1, 2, b'M');
                b.set(body, front, y - 1, -2, b'M');
                b.set(body, front, y - 1, 2, b'M');
            }
            _ => {
                b.fill(body, (front, front), (blo[1] - 1, blo[1]), (-1, 1), b'B');
                b.set(body, front, blo[1] - 2, 0, b'B');
                b.set(body, front, blo[1], 0, b'H');
            }
        }
    }
    let (hlo, hhi) = bounds(b, head, &|_| true);
    // Top of the skull along the middle (ears stick up at the sides).
    let top = b.parts[head].0.keys().filter(|k| k[2] == 0).map(|k| k[1]).max().unwrap_or(hhi[1]);
    let cx = b.parts[head].0.keys().filter(|k| k[2] == 0 && k[1] == top).map(|k| k[0]).sum::<i32>()
        / b.parts[head].0.keys().filter(|k| k[2] == 0 && k[1] == top).count().max(1) as i32;
    let half = ((hhi[2] - hlo[2]) / 2 - 1).max(1);
    match w.head {
        1 => {
            for (y, z) in [(0, -2), (0, 2), (1, -2), (1, 2), (0, -1), (0, 1)] {
                b.set(head, cx, top + 1 + y, z, b'M');
            }
            b.set(head, cx, top + 1, 0, b'm');
        }
        2 => {
            for (y, r) in [(1, 1), (2, 1), (3, 0), (4, 0)] {
                b.fill(head, (cx - r, cx + r), (top + y, top + y), (-r, r), if y % 2 == 0 { b'Y' } else { b'M' });
            }
            b.set(head, cx, top + 5, 0, b'H');
        }
        3 => {
            let r = half.min(2);
            for x in cx - r..=cx + r {
                for z in -r..=r {
                    if x == cx - r || x == cx + r || z == -r || z == r {
                        b.set(head, x, top + 1, z, b'Y');
                    }
                }
            }
            for (x, z) in [(cx + r, 0), (cx - r, 0), (cx, r), (cx, -r)] {
                b.set(head, x, top + 2, z, b'Y');
            }
            b.set(head, cx + r, top + 1, 0, b'R');
        }
        4 => {
            let r = half.min(3);
            b.fill(head, (cx - r, cx + r), (top + 1, top + 1), (-r, r), b'U');
            b.fill(head, (cx - r + 1, cx + r - 1), (top + 2, top + 2), (-r + 1, r - 1), b'U');
            b.set(head, cx, top + 3, 0, b'H');
        }
        5 => {
            // Witch hat: brim, then a cone that bends back.
            let r = half.min(3);
            b.fill(head, (cx - r - 1, cx + r + 1), (top + 1, top + 1), (-r - 1, r + 1), b'v');
            for (y, rr, back) in [(2, 2, 0), (3, 1, 0), (4, 1, 1), (5, 0, 2)] {
                let rr = rr.min(r);
                b.fill(head, (cx - rr - back, cx + rr - back), (top + y, top + y), (-rr, rr), if y == 2 { b'Y' } else { b'v' });
            }
        }
        6 => {
            // Flower crown: blossoms all round the top of the head.
            let r = half.min(2) + 1;
            let colors = [b'P', b'Y', b'M', b'H'];
            let mut i = 0;
            for x in cx - r..=cx + r {
                for z in -r..=r {
                    if x == cx - r || x == cx + r || z == -r || z == r {
                        let c = if (x + z).rem_euclid(2) == 0 { colors[i % 4] } else { b'L' };
                        i += 1;
                        b.set(head, x, top + 1, z, c);
                    }
                }
            }
        }
        7 => {
            // Cowboy hat: wide brim, crown with a dark band.
            let r = half.min(3);
            b.fill(head, (cx - r - 2, cx + r + 2), (top + 1, top + 1), (-r - 2, r + 2), b'b');
            b.fill(head, (cx - r + 1, cx + r - 1), (top + 2, top + 3), (-r + 1, r - 1), b'b');
            b.paint(head, (cx - r + 1, cx + r - 1), (top + 2, top + 2), (-r + 1, r - 1), b'h');
        }
        _ => {}
    }
    if w.face == 2 || w.face == 3 {
        // Round glasses (thin dark rims) or heart glasses (pink lenses), over the eyes.
        let eyes: Vec<[i32; 3]> = b.parts[head].0.iter().filter(|(_, c)| **c == EYE_TOP || **c == EYE_LOW).map(|(k, _)| *k).collect();
        if let Some(front) = eyes.iter().map(|e| e[0]).max() {
            let y = eyes.iter().map(|e| e[1]).max().unwrap_or(0);
            let mut zs: Vec<i32> = eyes.iter().map(|e| e[2]).collect();
            zs.sort();
            zs.dedup();
            for &z in &zs {
                let s = z.signum();
                if w.face == 3 {
                    for (dy, dz) in [(0, 0), (-1, 0), (0, s), (1, s), (1, 0)] {
                        b.set(head, front + 1, y + dy, z + dz, b'R');
                    }
                    b.set(head, front + 1, y + 1, z, b'M');
                } else {
                    for (dy, dz) in [(1, 0), (-2, 0), (0, s), (-1, s)] {
                        b.set(head, front, y + dy, z + dz, b'K');
                    }
                }
            }
            if zs.len() > 1 {
                b.set(head, front + (w.face == 3) as i32, y, 0, b'K');
            }
        }
    }
    if w.face == 1 {
        let eyes: Vec<[i32; 3]> = b.parts[head].0.iter().filter(|(_, c)| **c == EYE_TOP || **c == EYE_LOW).map(|(k, _)| *k).collect();
        for e in &eyes {
            b.set(head, e[0], e[1], e[2], b'S');
            b.set(head, e[0], e[1], e[2] - e[2].signum(), b'S');
        }
        if let Some(front) = eyes.iter().map(|e| e[0]).max() {
            let y = eyes.iter().map(|e| e[1]).max().unwrap_or(0);
            for z in -1..=1 {
                if !b.parts[head].0.contains_key(&[front + 1, y, z]) {
                    b.set(head, front, y, z, b'K');
                }
            }
        }
    }
}

/// Body and four legs on the cat layout (head part created empty); `leg` is the leg height.
fn quadruped(b: &mut Builder, body_y: f32, body: (i32, i32, i32, i32, i32, i32), fur: u8, leg: i32, paw: u8) -> usize {
    let p = b.part(None, [0.0, body_y, 0.0]);
    b.fill(p, (body.0, body.1), (body.2, body.3), (body.4, body.5), fur);
    let (fx, bx) = (body.1 as f32 - 2.0, body.0 as f32 + 2.0);
    let head = b.part(Some(p), [body.1 as f32, body.3 as f32, 0.0]);
    debug_assert_eq!(head, C_HEAD);
    for (i, (x, z)) in [(fx, 2.0), (fx, -1.0), (bx, 2.0), (bx, -1.0)].into_iter().enumerate() {
        let l = b.part(Some(p), [x, body.2 as f32 + 1.0, z]);
        debug_assert_eq!(l, C_LEGS[i]);
        b.fill(l, (-1, 0), (-leg, 0), (-1, 0), fur);
        b.paint(l, (-1, 0), (-leg, -leg), (-1, 0), paw);
    }
    p
}

fn dog_model(w: Wear) -> Model {
    let mut b = Builder::new();
    let body = quadruped(&mut b, 8.0, (-6, 6, -3, 2, -3, 3), b'w', 6, b'W');
    b.paint(body, (-5, 6), (-3, -3), (-2, 2), b'W');
    b.paint(body, (-4, 1), (2, 2), (-2, 2), b'b');
    let h = C_HEAD;
    b.fill(h, (-2, 4), (-1, 4), (-3, 3), b'w');
    b.fill(h, (5, 7), (-1, 1), (-2, 2), b'w');
    b.paint(h, (5, 7), (-1, -1), (-2, 2), b'W');
    b.fill(h, (8, 8), (0, 1), (-1, 1), b'K');
    b.set(h, 7, -1, 0, MOUTH);
    for s in [-1, 1] {
        for (x, z) in [(4, 2 * s), (3, 3 * s)] {
            b.set(h, x, 3, z, EYE_TOP);
            b.set(h, x, 2, z, EYE_LOW);
        }
        b.set(h, 5, 1, 2 * s, CHEEK);
        // Floppy ears hanging down the sides of the head.
        b.fill(h, (0, 2), (0, 5), (4 * s, 4 * s), b'b');
    }
    let tail = b.part(Some(body), [-6.0, 2.0, 0.0]);
    b.fill(tail, (-1, 0), (0, 3), (0, 0), b'w');
    let tip = b.part(Some(tail), [-0.5, 3.5, 0.0]);
    b.fill(tip, (-1, 0), (0, 2), (0, 0), b'W');
    let (skin, eye) = paint_coat(&mut b, Species::Dog, w.coat, b'w');
    dress(&mut b, w);
    b.build_eyes(skin, eye)
}

fn rabbit_model(w: Wear) -> Model {
    let mut b = Builder::new();
    let body = quadruped(&mut b, 6.0, (-5, 4, -3, 3, -3, 3), b'k', 3, b'W');
    b.paint(body, (-4, 4), (-3, -3), (-2, 2), b'W');
    b.paint(body, (4, 4), (-3, 1), (-2, 2), b'W');
    let h = C_HEAD;
    b.fill(h, (-2, 3), (-1, 4), (-3, 3), b'k');
    b.fill(h, (3, 4), (-1, 1), (-2, 2), b'W');
    b.set(h, 5, 1, 0, b'P');
    b.set(h, 4, -1, 0, MOUTH);
    for s in [-1, 1] {
        for (x, z) in [(3, 2 * s), (2, 3 * s)] {
            b.set(h, x, 3, z, EYE_TOP);
            b.set(h, x, 2, z, EYE_LOW);
        }
        b.set(h, 4, 1, 3 * s, CHEEK);
        // Long upright ears with pink insides.
        b.fill(h, (-1, 0), (5, 11), (2 * s, 3 * s).min_max(), b'k');
        b.paint(h, (0, 0), (6, 10), (2 * s, 2 * s), b'P');
    }
    let tail = b.part(Some(body), [-5.0, 1.0, 0.0]);
    b.fill(tail, (-2, 0), (-1, 1), (-1, 1), b'H');
    let tip = b.part(Some(tail), [0.0, 0.0, 0.0]);
    b.set(tip, -2, 0, 0, b'H');
    let (skin, eye) = paint_coat(&mut b, Species::Rabbit, w.coat, b'k');
    dress(&mut b, w);
    b.build_eyes(skin, eye)
}

/// House gecko: pale beige skin with faint speckles, big black eyes, splayed toes, thin tail.
fn lizard_model(w: Wear) -> Model {
    let mut b = Builder::new();
    let p = b.part(None, [0.0, 3.0, 0.0]);
    b.fill(p, (-6, 5), (-1, 0), (-2, 2), b'z');
    b.fill(p, (-5, 4), (1, 1), (-1, 1), b'z');
    b.paint(p, (-6, 5), (-1, -1), (-2, 2), b'Z');
    for (x, z) in [(-4, -1), (-2, 1), (0, 0), (2, -1), (3, 1), (-5, 1)] {
        b.paint(p, (x, x), (1, 1), (z, z), b'T');
    }
    let h = b.part(Some(p), [5.0, 0.0, 0.0]);
    b.fill(h, (1, 4), (-1, 1), (-2, 2), b'z');
    b.fill(h, (2, 4), (-1, 0), (-3, 3), b'z');
    b.fill(h, (5, 5), (-1, 0), (-1, 1), b'z');
    b.paint(h, (1, 5), (-1, -1), (-3, 3), b'Z');
    // Dark lip line along the jaw.
    for z in -2..=2 {
        b.set(h, 5, -1, z.clamp(-1, 1), b'd');
    }
    b.set(h, 4, -1, -3, b'd');
    b.set(h, 4, -1, 3, b'd');
    for s in [-1, 1] {
        // Big bulging eyes on the sides of the head.
        for (x, z) in [(3, 3 * s), (4, 3 * s), (3, 4 * s)] {
            b.set(h, x, 1, z, EYE_TOP);
            b.set(h, x, 0, z, EYE_LOW);
        }
        b.set(h, 2, 1, 3 * s, b'z');
        b.set(h, 3, 1, 2 * s, b'z');
        b.set(h, 4, 0, 2 * s, CHEEK);
    }
    // Thin legs out to the side and down, ending in splayed toes.
    for (i, (x, zs)) in [(3.0, 1), (3.0, -1), (-4.0, 1), (-4.0, -1)].into_iter().enumerate() {
        let l = b.part(Some(p), [x, -0.5, 2.0 * zs as f32]);
        debug_assert_eq!(l, C_LEGS[i]);
        b.fill(l, (0, 0), (0, 0), (zs, 2 * zs).min_max(), b'z');
        b.fill(l, (0, 0), (-2, -1), (3 * zs, 3 * zs), b'z');
        for (tx, tz) in [(-1, 3), (1, 3), (0, 4), (-1, 4), (1, 4)] {
            b.set(l, tx, -3, tz * zs, b'Z');
        }
        b.set(l, 0, -3, 3 * zs, b'z');
    }
    let tail = b.part(Some(p), [-6.0, 0.0, 0.0]);
    b.fill(tail, (-3, -1), (-1, 0), (-1, 1), b'z');
    b.fill(tail, (-7, -4), (-1, 0), (0, 0), b'z');
    b.paint(tail, (-7, -1), (-1, -1), (-1, 1), b'Z');
    b.paint(tail, (-6, -6), (0, 0), (0, 0), b'T');
    let tip = b.part(Some(tail), [-7.0, -0.5, 0.0]);
    b.fill(tip, (-7, -1), (0, 0), (0, 0), b'z');
    b.paint(tip, (-3, -3), (0, 0), (0, 0), b'T');
    dress(&mut b, w);
    b.build(b'z')
}

fn roach_model(w: Wear) -> Model {
    let mut b = Builder::new();
    let p = b.part(None, [0.0, 3.0, 0.0]);
    b.fill(p, (-6, 4), (-1, 1), (-3, 3), b'b');
    for (x, z) in [(-6, 3), (-6, -3), (4, 3), (4, -3), (4, 2), (4, -2), (-6, 2), (-6, -2)] {
        b.remove(p, x, 1, z);
        b.remove(p, x, -1, z);
    }
    // Wing seam down the back, dark pronotum near the head.
    b.paint(p, (-6, 2), (1, 1), (0, 0), b'd');
    b.paint(p, (2, 4), (0, 1), (-3, 3), b'd');
    b.paint(p, (-6, 4), (-1, -1), (-3, 3), b'e');
    let h = b.part(Some(p), [4.0, -0.5, 0.0]);
    b.fill(h, (1, 2), (-1, 0), (-2, 2), b'd');
    for s in [-1, 1] {
        b.set(h, 2, 0, 2 * s, EYE_TOP);
        b.set(h, 2, -1, 2 * s, EYE_LOW);
    }
    for (i, (x, zs)) in [(2.0, 1), (2.0, -1), (-4.0, 1), (-4.0, -1)].into_iter().enumerate() {
        let l = b.part(Some(p), [x, -0.5, 3.0 * zs as f32]);
        debug_assert_eq!(l, C_LEGS[i]);
        b.fill(l, (0, 0), (0, 0), (zs, 2 * zs).min_max(), b'd');
        b.fill(l, (0, 0), (-3, -1), (3 * zs, 3 * zs), b'd');
    }
    // Antennae sit where the tail parts are on the other animals, so tail poses wave them.
    for zs in [1, -1] {
        let a = b.part(Some(h), [2.0, 0.0, zs as f32]);
        for i in 0..7 {
            b.set(a, i, i / 2, (i / 3) * zs, b'd');
        }
    }
    for zs in [1, -1] {
        let l = b.part(Some(p), [-1.0, -0.5, 3.0 * zs as f32]);
        b.fill(l, (0, 0), (0, 0), (zs, 2 * zs).min_max(), b'd');
        b.fill(l, (0, 0), (-3, -1), (3 * zs, 3 * zs), b'd');
    }
    dress(&mut b, w);
    b.build(b'b')
}

/// The snake's body behind its neck, front to back (the leg and tail parts of the other animals).
const S_CHAIN: [usize; 6] = [2, 3, 4, 5, C_TAIL, C_TIP];
const S_TONGUE: usize = 8;

/// Snake: the neck is the root part, so it can rear up while the body stays on the ground; the
/// rest of the body trails behind it as a chain of short segments.
fn snake_model(w: Wear) -> Model {
    let mut b = Builder::new();
    let neck = b.part(None, [4.0, 1.0, 0.0]);
    b.fill(neck, (0, 6), (-1, 1), (-1, 1), b'l');
    let h = b.part(Some(neck), [7.0, 0.0, 0.0]);
    b.fill(h, (0, 4), (-1, 2), (-2, 2), b'l');
    b.fill(h, (1, 3), (-1, 1), (-3, 3), b'l');
    b.fill(h, (5, 5), (-1, 1), (-1, 1), b'l');
    b.paint(h, (0, 5), (-1, -1), (-3, 3), b'n');
    b.paint(h, (0, 1), (2, 2), (-1, 1), b'L');
    b.set(h, 5, -1, 0, MOUTH);
    for s in [-1, 1] {
        for (x, z) in [(4, 2 * s), (3, 3 * s)] {
            b.set(h, x, 2, z, EYE_TOP);
            b.set(h, x, 1, z, EYE_LOW);
        }
        b.set(h, 4, 0, 2 * s, CHEEK);
    }
    let mut parent = neck;
    for (i, &part) in S_CHAIN.iter().enumerate() {
        let at = if i == 0 { [0.0, 0.0, 0.0] } else { [-4.0, 0.0, 0.0] };
        let p = b.part(Some(parent), at);
        debug_assert_eq!(p, part);
        match part {
            C_TAIL => {
                b.fill(p, (-4, 0), (-1, 0), (-1, 1), b'l');
                b.fill(p, (-2, 0), (1, 1), (0, 0), b'l');
            }
            C_TIP => {
                b.fill(p, (-3, 0), (-1, 0), (0, 0), b'l');
                b.fill(p, (-6, -4), (-1, -1), (0, 0), b'L');
            }
            _ => b.fill(p, (-4, 0), (-1, 1), (-1, 1), b'l'),
        }
        parent = p;
    }
    for p in [neck].into_iter().chain(S_CHAIN) {
        b.paint(p, (-6, 6), (-1, -1), (-1, 1), b'n');
        // Bands across the back.
        b.paint(p, (-3, -2), (0, 1), (-1, 1), b'L');
    }
    b.paint(neck, (2, 3), (0, 1), (-1, 1), b'L');
    b.paint(C_TIP, (-6, -4), (-1, -1), (0, 0), b'L');
    let t = b.part(Some(h), [5.0, 0.0, 0.0]);
    debug_assert_eq!(t, S_TONGUE);
    b.set(t, 1, -1, 0, b'r');
    b.set(t, 2, -1, 0, b'r');
    b.set(t, 3, -1, -1, b'r');
    b.set(t, 3, -1, 1, b'r');
    let (skin, eye) = paint_coat(&mut b, Species::Snake, w.coat, b'l');
    dress(&mut b, w);
    b.build_eyes(skin, eye)
}

/// Parrot: an upright bird on two feet. The cat's front legs are its wings, the back legs
/// its feet and the tail two long feathers.
fn parrot_model(w: Wear) -> Model {
    let mut b = Builder::new();
    let body = b.part(None, [0.0, 7.0, 0.0]);
    b.fill(body, (-3, 2), (-3, 3), (-2, 2), b'l');
    for (x, y) in [(2, 3), (2, -3), (-3, -3), (-3, 3)] {
        for z in [-2, 2] {
            b.remove(body, x, y, z);
        }
    }
    b.paint(body, (2, 2), (-3, 1), (-1, 1), b'y');
    let head = b.part(Some(body), [0.5, 3.0, 0.0]);
    debug_assert_eq!(head, C_HEAD);
    b.fill(head, (-2, 2), (0, 4), (-2, 2), b'l');
    for (x, y) in [(2, 4), (-2, 4), (-2, 0)] {
        for z in [-2, 2] {
            b.remove(head, x, y, z);
        }
    }
    b.fill(head, (-1, 0), (5, 5), (0, 0), b'l');
    b.set(head, -1, 6, 0, b'l');
    // Hooked beak.
    b.fill(head, (3, 3), (1, 3), (-1, 1), b'g');
    b.fill(head, (4, 4), (0, 2), (0, 0), b'g');
    b.set(head, 3, 0, 0, MOUTH);
    for s in [-1, 1] {
        b.paint(head, (0, 2), (1, 3), (2 * s, 2 * s), b'H');
        b.set(head, 1, 3, 2 * s, EYE_TOP);
        b.set(head, 1, 2, 2 * s, EYE_LOW);
        b.set(head, 2, 1, 2 * s, CHEEK);
    }
    for (i, z) in [3.0f32, -3.0].into_iter().enumerate() {
        let wing = b.part(Some(body), [1.0, 2.0, z]);
        debug_assert_eq!(wing, C_LEGS[i]);
        b.fill(wing, (-4, 0), (-4, 0), (0, 0), b'l');
        b.remove(wing, 0, -4, 0);
        b.paint(wing, (-4, -2), (-4, -2), (0, 0), b'U');
    }
    for (i, z) in [1.0f32, -1.0].into_iter().enumerate() {
        let foot = b.part(Some(body), [0.0, -3.0, z]);
        debug_assert_eq!(foot, C_LEGS[2 + i]);
        b.fill(foot, (0, 0), (-2, 0), (0, 0), b'q');
        b.fill(foot, (-1, 1), (-3, -3), (0, 0), b'q');
    }
    let tail = b.part(Some(body), [-3.0, -2.0, 0.0]);
    b.fill(tail, (-4, 0), (0, 0), (-1, 1), b'l');
    b.paint(tail, (-4, -3), (0, 0), (-1, 1), b'U');
    let tip = b.part(Some(tail), [-4.5, 0.0, 0.0]);
    b.fill(tip, (-3, 0), (0, 0), (0, 0), b'U');
    let (skin, eye) = paint_coat(&mut b, Species::Parrot, w.coat, b'l');
    dress(&mut b, w);
    b.build_eyes(skin, eye)
}

/// Parrot poses. Faces (eyes, blush, mouth) are the cat's for the same key.
pub fn parrot_pose(key: Key) -> Pose {
    let mut p = Pose { rot: [[0.0; 3]; MAX_PARTS], shift: [0.0; 3], ..cat_pose(key) };
    let [wl, wr, fl, fr] = C_LEGS;
    p.rot[C_TAIL] = [0.0, 0.0, 0.45];
    p.rot[C_TIP] = [0.0, 0.0, 0.15];
    let spread = |p: &mut Pose, a: f32| {
        p.rot[wl][0] = -a;
        p.rot[wr][0] = a;
    };
    let feet = |p: &mut Pose, l: f32, r: f32| {
        p.rot[fl][2] = l;
        p.rot[fr][2] = r;
    };
    // Fluffed down on its feet, which go under the belly.
    let settle = |p: &mut Pose| {
        p.shift[1] = -2.5;
        feet(p, 1.5, 1.5);
        p.rot[C_TAIL][2] = 0.35;
    };
    match key {
        Key::Walk0 | Key::Walk2 | Key::Run0 | Key::Crawl0 => {
            feet(&mut p, 0.45, -0.35);
            p.rot[C_BODY][0] = 0.12;
        }
        Key::Walk1 | Key::Walk3 | Key::Run1 | Key::Crawl1 => {
            feet(&mut p, -0.35, 0.45);
            p.rot[C_BODY][0] = -0.12;
        }
        Key::Air => {
            spread(&mut p, 1.9);
            feet(&mut p, -0.4, -0.4);
            p.rot[C_TAIL][2] = 0.3;
        }
        Key::Drag | Key::Dangle0 | Key::Dangle1 => {
            spread(&mut p, if key == Key::Dangle1 { 0.9 } else { 1.5 });
            feet(&mut p, 0.3, -0.2);
        }
        Key::Happy | Key::ArmsUp | Key::Wave1 | Key::Lift => {
            spread(&mut p, 1.3);
            p.rot[C_HEAD][2] = 0.25;
        }
        Key::ArmsOut | Key::Pose | Key::Tree => spread(&mut p, 1.0),
        Key::Climb0 | Key::Climb1 => {
            p.rot[C_BODY][2] = 0.9;
            p.rot[C_HEAD][2] = -0.6;
            spread(&mut p, if key == Key::Climb0 { 1.2 } else { 0.4 });
            feet(&mut p, -0.6, -0.9);
        }
        Key::Alert => {
            spread(&mut p, 0.35);
            p.rot[C_HEAD][2] = 0.2;
        }
        Key::Angry => {
            spread(&mut p, 0.8);
            p.rot[C_BODY][2] = -0.3;
            p.rot[C_HEAD][2] = 0.1;
        }
        Key::Nod => p.rot[C_HEAD][2] = -0.4,
        Key::Tilt | Key::Shy => {
            p.rot[C_HEAD][0] = 0.45;
            p.rot[C_HEAD][1] = if key == Key::Shy { 0.4 } else { 0.0 };
        }
        Key::Eat0 | Key::Eat1 | Key::Spoon | Key::Lick => {
            p.rot[C_BODY][2] = -0.35;
            p.rot[C_HEAD][2] = if key == Key::Eat0 { -0.8 } else { -0.5 };
        }
        Key::Yawn | Key::Stretch => {
            p.rot[C_HEAD][2] = 0.35;
            spread(&mut p, if key == Key::Stretch { 1.6 } else { 0.0 });
        }
        Key::Sad | Key::Cry0 | Key::Cry1 | Key::Tired => {
            p.rot[C_HEAD][2] = -0.4;
            spread(&mut p, -0.15);
            p.rot[C_TAIL][2] = 1.1;
        }
        Key::Shake0 | Key::Shake1 | Key::Scrub0 | Key::Scrub1 | Key::SitSway0 | Key::SitSway1 => {
            let s = if matches!(key, Key::Shake0 | Key::Scrub0 | Key::SitSway0) { 1.0 } else { -1.0 };
            p.rot[C_BODY][0] = 0.25 * s;
            p.rot[C_HEAD][0] = -0.3 * s;
            spread(&mut p, 0.5);
        }
        Key::Wave0 | Key::Paw | Key::Reach | Key::Punch | Key::Kick | Key::Leg | Key::Beg | Key::Type0 | Key::Pad0 => {
            // Holds one foot up, as parrots hold their food.
            feet(&mut p, 1.3, 0.0);
            p.rot[fl][0] = -0.3;
        }
        Key::Type1 | Key::Pad1 => {
            feet(&mut p, 0.0, 1.3);
            p.rot[fr][0] = 0.3;
        }
        Key::Sit | Key::SitBlink | Key::Loaf | Key::LoafBlink | Key::Crouch | Key::Squat | Key::ChinRest | Key::SitBack | Key::Lie | Key::LieBlink | Key::Sprawl | Key::Pee => settle(&mut p),
        Key::Sleep | Key::Curl | Key::CurlBreath => {
            // Head turned round and tucked into the back feathers.
            settle(&mut p);
            p.rot[C_HEAD][1] = 2.6;
            p.rot[C_HEAD][2] = if key == Key::CurlBreath { -0.3 } else { -0.4 };
        }
        Key::BellyUp | Key::Roll0 | Key::Roll1 | Key::Roll2 | Key::Roll3 => {
            settle(&mut p);
            p.rot[C_BODY][0] = match key {
                Key::Roll1 => FRAC_PI_2,
                Key::Roll3 => -FRAC_PI_2,
                Key::Roll0 => 0.0,
                _ => PI,
            };
        }
        _ => {}
    }
    p
}

/// Duck: a boat-shaped body on short webbed feet, a round head on a neck and a flat bill.
/// The cat's front legs are its wings, the back legs its feet.
fn duck_model(w: Wear) -> Model {
    let mut b = Builder::new();
    let body = b.part(None, [0.0, 6.0, 0.0]);
    b.fill(body, (-5, 4), (-2, 2), (-3, 3), b'H');
    for x in -5..=4 {
        for (y, z) in [(-2, -3), (-2, 3), (2, -3), (2, 3)] {
            b.remove(body, x, y, z);
        }
    }
    for y in -2..=2 {
        for z in [-3, 3] {
            b.remove(body, 4, y, z);
            b.remove(body, -5, y, z);
        }
    }
    for z in -3..=3 {
        b.remove(body, -5, -2, z);
        b.remove(body, 4, -2, z);
    }
    b.paint(body, (-4, 3), (-2, -2), (-2, 2), b'W');
    let head = b.part(Some(body), [3.0, 2.0, 0.0]);
    debug_assert_eq!(head, C_HEAD);
    b.fill(head, (-1, 1), (0, 2), (-1, 1), b'H');
    b.fill(head, (-2, 2), (3, 7), (-2, 2), b'H');
    for (x, y) in [(2, 7), (-2, 7), (-2, 3)] {
        for z in [-2, 2] {
            b.remove(head, x, y, z);
        }
    }
    // Flat bill, wider than it is tall.
    b.fill(head, (3, 5), (4, 4), (-1, 1), b'O');
    b.fill(head, (3, 3), (5, 5), (-1, 1), b'O');
    b.set(head, 3, 3, 0, MOUTH);
    for s in [-1, 1] {
        b.set(head, 1, 6, 2 * s, EYE_TOP);
        b.set(head, 1, 5, 2 * s, EYE_LOW);
        b.set(head, 1, 4, 2 * s, CHEEK);
    }
    for (i, z) in [4.0f32, -4.0].into_iter().enumerate() {
        let wing = b.part(Some(body), [2.0, 2.0, z]);
        debug_assert_eq!(wing, C_LEGS[i]);
        b.fill(wing, (-6, 0), (-3, 0), (0, 0), b'H');
        for (x, y) in [(0, -3), (-6, -3), (0, 0)] {
            b.remove(wing, x, y, 0);
        }
        b.paint(wing, (-6, -3), (-3, -2), (0, 0), b'k');
    }
    for (i, z) in [2.0f32, -2.0].into_iter().enumerate() {
        let foot = b.part(Some(body), [0.0, -2.0, z]);
        debug_assert_eq!(foot, C_LEGS[2 + i]);
        b.fill(foot, (0, 0), (-2, 0), (0, 0), b'O');
        b.fill(foot, (0, 2), (-3, -3), (-1, 1), b'O');
        b.remove(foot, 0, -3, -1);
        b.remove(foot, 0, -3, 1);
    }
    let tail = b.part(Some(body), [-5.0, 1.0, 0.0]);
    b.fill(tail, (-2, 0), (0, 1), (-1, 1), b'H');
    let tip = b.part(Some(tail), [-2.5, 1.0, 0.0]);
    b.fill(tip, (-1, 0), (0, 0), (0, 0), b'k');
    let (skin, eye) = paint_coat(&mut b, Species::Duck, w.coat, b'H');
    dress(&mut b, w);
    b.build_eyes(skin, eye)
}

/// Duck poses: the parrot's, waddling wider, with a longer neck to dip, tuck and stretch.
pub fn duck_pose(key: Key) -> Pose {
    let mut p = parrot_pose(key);
    p.rot[C_TAIL] = [0.0, 0.0, -0.35];
    p.rot[C_TIP] = [0.0, 0.0, -0.6];
    match key {
        Key::Walk0 | Key::Walk2 | Key::Run0 | Key::Crawl0 => {
            p.rot[C_BODY][0] = 0.2;
            p.rot[C_HEAD][0] = -0.2;
            p.rot[C_TAIL][1] = 0.3;
        }
        Key::Walk1 | Key::Walk3 | Key::Run1 | Key::Crawl1 => {
            p.rot[C_BODY][0] = -0.2;
            p.rot[C_HEAD][0] = 0.2;
            p.rot[C_TAIL][1] = -0.3;
        }
        Key::Eat0 | Key::Eat1 | Key::Spoon | Key::Lick => {
            p.rot[C_BODY][2] = -0.25;
            p.rot[C_HEAD][2] = if key == Key::Eat0 { -1.2 } else { -0.9 };
        }
        Key::Sleep | Key::Curl | Key::CurlBreath => {
            p.shift[1] = -2.0;
            p.rot[C_HEAD][1] = 2.8;
            p.rot[C_HEAD][2] = if key == Key::CurlBreath { 0.5 } else { 0.6 };
        }
        Key::Tail => p.rot[C_TAIL][1] = 0.6,
        Key::Sad | Key::Cry0 | Key::Cry1 | Key::Tired => {
            p.rot[C_HEAD][2] = -0.6;
            p.rot[C_TAIL][2] = 0.5;
        }
        _ => {}
    }
    if p.shift[1] < -2.0 {
        p.shift[1] = -2.0;
    }
    p
}

/// Rabbit: cat poses with a fixed puff tail.
pub fn rabbit_pose(key: Key) -> Pose {
    let mut p = cat_pose(key);
    p.rot[C_TAIL] = [0.0; 3];
    p.rot[C_TIP] = [0.0; 3];
    p
}

/// Lizard: cat poses with a tail that lies flat and sways sideways.
pub fn lizard_pose(key: Key) -> Pose {
    let mut p = cat_pose(key);
    let sway = match key {
        Key::Walk0 => 0.3,
        Key::Walk2 => -0.3,
        Key::Tail => 0.5,
        Key::Climb0 => 0.25,
        Key::Climb1 => -0.25,
        _ => 0.1,
    };
    let lift = p.rot[C_BODY][2];
    p.rot[C_TAIL] = [0.0, sway, -lift * 0.8];
    p.rot[C_TIP] = [0.0, sway * 1.4, 0.0];
    p
}

const R_MID: [usize; 2] = [8, 9];

/// Cockroach: cat poses; the antennae wave and the middle legs step against the front ones.
pub fn roach_pose(key: Key) -> Pose {
    let mut p = cat_pose(key);
    let w = match key {
        Key::Walk0 | Key::Climb0 | Key::Tail => 0.3,
        Key::Walk2 | Key::Climb1 => -0.3,
        _ => 0.0,
    };
    p.rot[C_TAIL] = [0.0, 0.35 + w, 0.15];
    p.rot[C_TIP] = [0.0, -0.35 + w, 0.15];
    p.rot[R_MID[0]][2] = -p.rot[C_LEGS[0]][2];
    p.rot[R_MID[1]][2] = -p.rot[C_LEGS[1]][2];
    p
}

/// Joint angles (see `rot`) that turn a part oriented as `from` into one oriented as `to`.
fn joint_between(from: &M3, to: &M3) -> [f32; 3] {
    let mut t = [[0.0; 3]; 3];
    for (i, row) in t.iter_mut().enumerate() {
        for (j, v) in row.iter_mut().enumerate() {
            *v = from[j][i];
        }
    }
    let m = mul(&t, to);
    [(-m[1][2]).atan2(m[1][1]), (-m[2][0]).atan2(m[0][0]), m[1][0].clamp(-1.0, 1.0).asin()]
}

/// Snake: slithers in S curves, coils up to sit or sleep and rears its neck to look around.
/// Faces (eyes, blush, mouth) are the cat's for the same key.
pub fn snake_pose(key: Key) -> Pose {
    let mut p = Pose { rot: [[0.0; 3]; MAX_PARTS], shift: [0.0; 3], ..cat_pose(key) };
    // Headings (about up) and slopes of the body segments are given in world terms; each joint
    // turns by the difference from the one before it.
    let body = |p: &mut Pose, neck: f32, head: f32, yaw: &dyn Fn(f32) -> f32, slope: &dyn Fn(f32) -> f32| {
        p.rot[C_BODY][2] = neck;
        p.rot[C_HEAD][2] = head - neck;
        let mut last = rot([0.0, 0.0, neck]);
        for (i, &c) in S_CHAIN.iter().enumerate() {
            let next = rot([0.0, yaw(i as f32), slope(i as f32)]);
            p.rot[c] = joint_between(&last, &next);
            last = next;
        }
    };
    // Slithering: a wave runs down the body, sideways and a little up and down so it also
    // reads from the side.
    let crawl = |p: &mut Pose, neck: f32, phase: f32, amp: f32| {
        body(p, neck, 0.0, &|i| amp * (phase - i * 1.45).sin(), &|i| 0.35 * amp * (phase - i * 1.9).cos());
    };
    // A pile of rings winding down to the ground, the neck rising out of it.
    let coil = |p: &mut Pose, neck: f32, head: f32| {
        p.shift = [-4.0, 5.0, -3.0];
        body(p, neck, head, &|i| 0.3 + i * 1.15, &|_| 0.28);
    };
    let mut tongue = false;
    match key {
        Key::Walk0 | Key::Crawl0 => crawl(&mut p, 0.35, 0.0, 0.85),
        Key::Walk1 => crawl(&mut p, 0.4, FRAC_PI_2, 0.85),
        Key::Walk2 | Key::Crawl1 => crawl(&mut p, 0.35, PI, 0.85),
        Key::Walk3 => {
            crawl(&mut p, 0.4, PI + FRAC_PI_2, 0.85);
            tongue = true;
        }
        Key::Run0 => crawl(&mut p, 0.15, 0.0, 1.0),
        Key::Run1 => crawl(&mut p, 0.15, PI, 1.0),
        Key::Climb0 | Key::Climb1 => {
            let phase = if key == Key::Climb0 { 0.0 } else { PI };
            p.rot[C_BODY][2] = FRAC_PI_2;
            p.rot[C_HEAD][2] = -0.3;
            let mut last = 0.0;
            for (i, &c) in S_CHAIN.iter().enumerate() {
                let a = 0.5 * (phase - i as f32 * 1.45).sin();
                p.rot[c] = [0.0, a - last, 0.0];
                last = a;
            }
        }
        Key::Air => body(&mut p, 0.5, 0.2, &|i| 0.5 * (i * 1.4).sin(), &|i| -0.5 * (i * 0.9).cos()),
        Key::Drag => body(&mut p, 0.9, 0.1, &|_| 0.0, &|i| 0.5 + 0.18 * i),
        Key::Stand | Key::Blink | Key::Back | Key::Leg | Key::Nod | Key::Tilt | Key::Happy => {
            crawl(&mut p, 0.95, 0.4, 0.75);
            match key {
                Key::Nod => p.rot[C_HEAD][2] -= 0.4,
                Key::Tilt => p.rot[C_HEAD][0] = 0.4,
                Key::Happy => p.rot[C_HEAD][2] += 0.25,
                _ => {}
            }
        }
        Key::Tail | Key::Lick => {
            crawl(&mut p, 0.95, 0.9, 0.75);
            tongue = true;
        }
        Key::Alert => {
            crawl(&mut p, 1.25, 0.4, 0.75);
            tongue = true;
        }
        Key::Angry => {
            coil(&mut p, 1.35, -0.1);
            tongue = true;
        }
        Key::Punch | Key::Kick => {
            // Striking: the neck thrown forward off the coil.
            coil(&mut p, 0.35, 0.05);
            p.shift[0] += 2.0;
            p = p.mouth();
            tongue = true;
        }
        Key::Eat0 | Key::Eat1 | Key::Spoon => {
            crawl(&mut p, 0.45, 0.4, 0.75);
            p.rot[C_HEAD][2] = if key == Key::Eat0 { -1.05 } else { -0.75 };
        }
        Key::Lie | Key::LieBlink | Key::Stretch | Key::Tired | Key::Sprawl | Key::Crouch | Key::Squat | Key::SitBack => {
            crawl(&mut p, 0.05, 0.8, if matches!(key, Key::Stretch | Key::Sprawl) { 0.35 } else { 0.8 });
        }
        Key::BellyUp | Key::Roll0 | Key::Roll1 | Key::Roll2 | Key::Roll3 => {
            let turn = match key {
                Key::Roll0 => 0.0,
                Key::Roll1 => FRAC_PI_2,
                Key::Roll3 => -FRAC_PI_2,
                _ => PI,
            };
            crawl(&mut p, 0.05, 0.8, 0.8);
            p.rot[C_BODY][0] = turn;
        }
        Key::Loaf | Key::LoafBlink | Key::Sleep | Key::Curl | Key::CurlBreath | Key::ChinRest | Key::Shy | Key::Sad | Key::Cry0 | Key::Cry1 | Key::Pee => {
            // Coiled flat with the head resting on the ring.
            coil(&mut p, if matches!(key, Key::Sad | Key::Cry0 | Key::Cry1) { 0.2 } else { -0.35 }, if key == Key::CurlBreath { -0.1 } else { -0.3 });
            p.rot[C_HEAD][1] = 0.5;
        }
        Key::Shake0 | Key::Shake1 | Key::Scrub0 | Key::Scrub1 | Key::SitSway0 | Key::SitSway1 | Key::Dangle0 | Key::Dangle1 => {
            let s = if matches!(key, Key::Shake0 | Key::Scrub0 | Key::SitSway0 | Key::Dangle0) { 1.0 } else { -1.0 };
            coil(&mut p, 1.2 + 0.1 * s, 0.1);
            p.rot[C_HEAD][0] = 0.4 * s;
            p.rot[C_HEAD][1] = 0.3 * s;
        }
        _ => {
            // Everything else sits: coiled, neck up.
            coil(&mut p, if matches!(key, Key::Wave1 | Key::ArmsUp | Key::Lift | Key::Reach | Key::Beg) { 1.45 } else { 1.15 }, 0.0);
            tongue = matches!(key, Key::Wave0 | Key::Paw | Key::Beg | Key::Type1 | Key::Pad1);
        }
    }
    // Pulled back, the tongue is turned round inside the head.
    if !tongue {
        p.rot[S_TONGUE][1] = PI;
    }
    p
}

// Person

const H_TORSO: usize = 0;
const H_HEAD: usize = 1;
/// Upper arm and forearm, left (+z) then right.
const H_ARM: [usize; 2] = [2, 6];
const H_FORE: [usize; 2] = [3, 7];
const H_THIGH: [usize; 2] = [4, 8];
const H_SHIN: [usize; 2] = [5, 9];

pub fn person_model(look: &Look) -> Model {
    let (top, bottom) = crate::look::outfit_colors(look.outfit);
    let shoe = match look.outfit {
        1 => b'H',
        4 => b'R',
        _ => b'K',
    };
    let dress = matches!(look.outfit, 4 | 5 | 12);
    let hc = HAIR_COLORS[look.hair_color as usize % HAIR_COLORS.len()].1;
    let mut b = Builder::new();
    let torso = b.part(None, [0.0, 9.0, 0.0]);
    b.fill(torso, (-2, 2), (-1, 7), (-3, 3), top);
    b.fill(torso, (-1, 1), (8, 8), (-1, 1), b'F');
    b.paint(torso, (-2, 2), (-1, 0), (-3, 3), bottom);
    match look.outfit {
        1 => b.paint(torso, (-2, 2), (4, 4), (-3, 3), b'H'),
        2 => b.paint(torso, (2, 2), (0, 7), (0, 0), b'W'),
        3 => b.paint(torso, (2, 2), (3, 7), (0, 0), b'r'),
        7 => {
            // Áo dài: long front and back panels over the white trousers, gold collar.
            for x in [3, -3] {
                b.fill(torso, (x, x), (-6, 0), (-2, 2), top);
            }
            b.paint(torso, (-2, 2), (7, 7), (-1, 1), b'Y');
        }
        8 => {
            // Hoodie: hood resting on the back, front pocket.
            b.fill(torso, (-3, -3), (5, 8), (-3, 3), top);
            b.paint(torso, (2, 2), (1, 2), (-2, 2), b'l');
        }
        6 => {
            b.paint(torso, (-2, 2), (2, 2), (-3, 3), b'w');
            b.paint(torso, (-2, 2), (5, 5), (-3, 3), b'w');
        }
        9 => {
            for (y, z) in [(1, -2), (3, 1), (5, -1), (6, 2), (2, 2)] {
                b.set(torso, 2, y, z, b'B');
            }
        }
        10 => {
            for y in [1, 4, 7] {
                b.paint(torso, (-2, 2), (y, y), (-3, 3), b'R');
            }
            for z in [-3, 0, 3] {
                b.paint(torso, (-2, 2), (-1, 7), (z, z), b'R');
            }
        }
        11 => {
            b.fill(torso, (-3, 3), (1, 7), (-4, 4), top);
            for y in [2, 5] {
                b.paint(torso, (-3, 3), (y, y), (-4, 4), b'o');
            }
            b.fill(torso, (-2, 2), (8, 8), (-2, 2), top);
        }
        12 => {
            b.paint(torso, (2, 2), (6, 7), (-1, 1), b'H');
        }
        _ => {}
    }
    if dress {
        let low = match look.outfit {
            4 => -3,
            12 => -8,
            _ => -6,
        };
        for y in low..=0 {
            let flare = if y <= low + 1 { 1 } else { 0 };
            b.fill(torso, (-2 - flare, 2 + flare), (y, y), (-3 - flare, 3 + flare), top);
        }
        let dot = if matches!(look.outfit, 4 | 12) { b'H' } else { b'M' };
        for z in [-2, 2] {
            b.set(torso, 3, low + 1, z, dot);
        }
    }
    let head = b.part(Some(torso), [0.0, 9.0, 0.0]);
    b.fill(head, (-4, 3), (0, 8), (-4, 4), b'F');
    for s in [-1, 1] {
        for (x, z) in [(3, 2 * s), (2, 4 * s)] {
            b.set(head, x, 4, z, EYE_TOP);
            b.set(head, x, 3, z, EYE_LOW);
        }
        b.set(head, 3, 2, 3 * s, CHEEK);
    }
    b.set(head, 3, 1, 0, MOUTH);
    // Hair: a cap over the top and back, fringe in front.
    b.fill(head, (-5, 4), (9, 9), (-4, 4), hc);
    b.fill(head, (-5, -5), (2, 9), (-4, 4), hc);
    b.paint(head, (-4, 3), (7, 8), (-4, 4), hc);
    b.paint(head, (-4, 0), (4, 8), (-4, 4), hc);
    for s in [-1, 1] {
        b.fill(head, (-4, 1), (4, 9), (5 * s, 5 * s), hc);
    }
    b.fill(head, (4, 4), (7, 8), (-4, 4), hc);
    b.remove(head, 4, 7, 0);
    b.remove(head, 4, 7, 1);
    match look.hair {
        1 => {
            // Long hair down to the shoulders, behind the face.
            b.fill(head, (-5, -5), (-3, 9), (-4, 4), hc);
            for s in [-1, 1] {
                b.fill(head, (-4, -1), (-3, 3), (5 * s, 5 * s), hc);
            }
        }
        2 => {
            b.fill(head, (-6, -6), (1, 7), (-1, 1), hc);
            b.fill(head, (-7, -7), (-2, 3), (-1, 0), hc);
        }
        _ => {}
    }
    match look.hat {
        1 => {
            b.fill(head, (-5, 4), (10, 11), (-4, 4), b'R');
            b.fill(head, (-5, 4), (9, 9), (-5, 5), b'R');
            b.fill(head, (5, 7), (9, 9), (-3, 3), b'R');
        }
        2 => {
            b.fill(head, (-5, 5), (10, 11), (-4, 4), b'U');
            b.fill(head, (-5, 5), (8, 9), (-5, 5), b'U');
            b.paint(head, (-5, 5), (8, 8), (-5, 5), b'H');
            b.fill(head, (-1, 0), (12, 12), (-1, 0), b'H');
        }
        3 => {
            for (z, y) in [(2, 10), (4, 10), (2, 11), (4, 11)] {
                b.set(head, 0, y, z, b'M');
            }
            b.fill(head, (0, 0), (10, 10), (3, 3), b'm');
        }
        4 => b.fill(head, (1, 2), (8, 8), (5, 6), b'Y'),
        5 => {
            // Crown: a gold band with points and a red jewel in front.
            for x in -4..=3 {
                for z in -4..=4 {
                    if x == -4 || x == 3 || z == -4 || z == 4 {
                        b.set(head, x, 10, z, b'Y');
                    }
                }
            }
            for (x, z) in [(3, 0), (3, -3), (3, 3), (-4, 0), (0, 4), (0, -4)] {
                b.set(head, x, 11, z, b'Y');
            }
            b.set(head, 3, 10, 0, b'R');
        }
        6 => {
            // Party hat: striped cone with a pompom.
            for (y, r) in [(10, 2), (11, 1), (12, 1), (13, 0)] {
                b.fill(head, (-r - 1, r - 1), (y, y), (-r, r), if y % 2 == 0 { b'M' } else { b'Y' });
            }
            b.set(head, -1, 14, 0, b'H');
        }
        8 => {
            // Witch hat: wide brim, a cone bending back, gold band.
            b.fill(head, (-7, 6), (10, 10), (-6, 6), b'v');
            for (y, r, back) in [(11, 3, 0), (12, 2, 0), (13, 2, 1), (14, 1, 2), (15, 0, 3)] {
                b.fill(head, (-r - 1 - back, r - 1 - back), (y, y), (-r, r), if y == 11 { b'Y' } else { b'v' });
            }
        }
        9 => {
            // Cat ears headband.
            for s in [-1, 1] {
                b.fill(head, (-1, 0), (10, 11), (3 * s, 4 * s).min_max(), b'K');
                b.set(head, 0, 12, 3 * s, b'K');
                b.set(head, 1, 10, 3 * s, b'P');
            }
        }
        10 => {
            // Cowboy hat.
            b.fill(head, (-7, 6), (10, 10), (-7, 7), b'b');
            b.fill(head, (-4, 3), (11, 13), (-4, 4), b'b');
            b.paint(head, (-4, 3), (11, 11), (-4, 4), b'h');
            b.remove(head, 3, 13, 0);
        }
        7 => {
            // Flower crown around the hair.
            let colors = [b'P', b'L', b'Y', b'M'];
            let mut i = 0;
            for x in -5..=4 {
                for z in -5..=5 {
                    if (x == -5 || x == 4 || z == -5 || z == 5) && (x + z) % 2 == 0 {
                        b.set(head, x, 9, z, colors[i % 4]);
                        i += 1;
                    }
                }
            }
        }
        _ => {}
    }
    if look.accessory == 5 {
        // Sunglasses: dark lenses over the eyes.
        for s in [-1, 1] {
            b.fill(head, (4, 4), (3, 4), (1 * s, 3 * s).min_max(), b'S');
            b.set(head, 2, 4, 4 * s, b'K');
        }
        b.set(head, 4, 4, 0, b'K');
    } else if look.glasses {
        for s in [-1, 1] {
            b.fill(head, (4, 4), (5, 5), (1 * s, 3 * s).min_max(), b'K');
            b.set(head, 4, 4, 3 * s, b'K');
            b.set(head, 4, 3, 3 * s, b'K');
        }
        b.set(head, 4, 4, 0, b'K');
    }
    match look.accessory {
        1 => b.fill(torso, (2, 3), (7, 7), (-2, 2), b'Y'),
        2 => b.fill(torso, (-1, 1), (0, 3), (-5, -4), b'b'),
        3 => {
            b.set(head, 0, 2, 5, b'Y');
            b.set(head, 0, 2, -5, b'Y');
        }
        4 => {
            // Striped scarf round the neck, one end hanging in front.
            for x in -3..=3 {
                for z in -4..=4 {
                    if x == -3 || x == 3 || z == -4 || z == 4 {
                        b.set(torso, x, 8, z, if (x + z).rem_euclid(3) == 0 { b'U' } else { b'B' });
                    }
                }
            }
            b.fill(torso, (3, 3), (4, 7), (1, 2), b'B');
            b.paint(torso, (3, 3), (5, 5), (1, 2), b'U');
        }
        6 => {
            // Backpack on the back, straps in front.
            b.fill(torso, (-5, -3), (1, 6), (-2, 2), b'b');
            b.paint(torso, (-5, -5), (2, 4), (-1, 1), b'h');
            for z in [-2, 2] {
                b.paint(torso, (2, 2), (2, 7), (z, z), b'b');
            }
        }
        _ => {}
    }
    let sleeve = |b: &mut Builder, p: usize, z: (i32, i32)| {
        b.fill(p, (-1, 0), (-3, 0), z, top);
    };
    for (i, s) in [1, -1].into_iter().enumerate() {
        let z = if s > 0 { (0, 1) } else { (-1, 0) };
        let arm = b.part(Some(torso), [0.0, 7.0, 4.0 * s as f32]);
        debug_assert_eq!(arm, H_ARM[i]);
        sleeve(&mut b, arm, z);
        let fore = b.part(Some(arm), [0.0, -4.0, 0.0]);
        b.fill(fore, (-1, 0), (-3, 0), z, top);
        b.paint(fore, (-1, 0), (-3, -2), z, b'F');
        if look.accessory == 7 && i == 0 {
            // Wristwatch on the left arm.
            b.paint(fore, (-1, 0), (-1, -1), z, b'Y');
        }
        if look.outfit == 1 {
            b.paint(fore, (-1, 0), (-1, 0), z, b'F');
        }
        let thigh = b.part(Some(torso), [0.0, -1.0, 2.0 * s as f32]);
        debug_assert_eq!(thigh, H_THIGH[i]);
        b.fill(thigh, (-1, 1), (-4, 0), (-1, 1), if dress { b'F' } else { bottom });
        let shin = b.part(Some(thigh), [0.0, -4.0, 0.0]);
        let leg = if dress || look.outfit == 1 { b'F' } else { bottom };
        b.fill(shin, (-1, 1), (-3, 0), (-1, 1), leg);
        b.fill(shin, (-1, 2), (-3, -2), (-1, 1), shoe);
    }
    b.build(b'F')
}

/// Person pose: arm `(forward, outward, elbow bend, elbow outward)` per side, leg `(hip, knee)`.
struct Body {
    p: Pose,
}

impl Body {
    fn new() -> Self {
        let mut b = Body { p: Pose::new() };
        b.arms((0.0, 0.08, 0.1, 0.0), (0.0, 0.08, 0.1, 0.0));
        b
    }
    fn arm(&mut self, i: usize, (fwd, out, bend, bend_out): (f32, f32, f32, f32)) -> &mut Self {
        let s = if i == 0 { 1.0 } else { -1.0 };
        self.p.rot[H_ARM[i]] = [-s * out, 0.0, fwd];
        self.p.rot[H_FORE[i]] = [-s * bend_out, 0.0, bend];
        self
    }
    fn arms(&mut self, l: (f32, f32, f32, f32), r: (f32, f32, f32, f32)) -> &mut Self {
        self.arm(0, l).arm(1, r)
    }
    fn leg(&mut self, i: usize, hip: f32, knee: f32) -> &mut Self {
        self.p.rot[H_THIGH[i]][2] = hip;
        self.p.rot[H_SHIN[i]][2] = knee;
        self
    }
    fn legs(&mut self, l: (f32, f32), r: (f32, f32)) -> &mut Self {
        self.leg(0, l.0, l.1).leg(1, r.0, r.1)
    }
    /// Seated on a chair: thighs level, shins down.
    fn sit(&mut self) -> &mut Self {
        self.legs((FRAC_PI_2, -FRAC_PI_2), (FRAC_PI_2, -FRAC_PI_2));
        self.arms((0.45, 0.05, 0.9, 0.0), (0.45, 0.05, 0.9, 0.0))
    }
    /// Lying on the back with the head toward the facing direction (the pillow side).
    fn lie(&mut self) -> &mut Self {
        self.p.rot[H_TORSO] = [PI, 0.0, FRAC_PI_2];
        self.p.shift[0] = -5.0;
        self.arms((0.0, 0.15, 0.0, 0.0), (0.0, 0.15, 0.0, 0.0))
    }
    /// Torso leaning forward (negative) or back, legs kept upright.
    fn lean(&mut self, a: f32) -> &mut Self {
        self.p.rot[H_TORSO][2] = a;
        for i in 0..2 {
            self.p.rot[H_THIGH[i]][2] -= a;
        }
        self
    }
    fn head(&mut self, nod: f32, turn: f32, tilt: f32) -> &mut Self {
        self.p.rot[H_HEAD] = [tilt, turn, nod];
        self
    }
    fn face(&mut self, e: Eyes) -> &mut Self {
        self.p.eyes = e;
        self
    }
    fn done(&mut self) -> Pose {
        self.p
    }
}

pub fn person_pose(key: Key) -> Pose {
    let mut b = Body::new();
    let hand_to_face = (0.65, 0.2, 2.35, 0.0);
    match key {
        Key::Stand | Key::Back => {}
        Key::Blink => {
            b.face(Eyes::Closed);
        }
        Key::Tail => {
            b.head(0.0, 0.0, 0.12);
        }
        Key::Walk0 | Key::Walk2 => {
            let s = if key == Key::Walk0 { 1.0 } else { -1.0 };
            b.legs((0.5 * s, if s < 0.0 { -0.5 } else { -0.1 }), (-0.5 * s, if s > 0.0 { -0.5 } else { -0.1 }));
            b.arms((-0.45 * s, 0.08, 0.3, 0.0), (0.45 * s, 0.08, 0.3, 0.0));
        }
        Key::Walk1 | Key::Walk3 => {
            b.legs((0.08, -0.15), (-0.08, -0.05));
        }
        Key::Loaf | Key::LoafBlink | Key::ChinRest => {
            b.legs((1.45, -0.1), (1.45, -0.1)).arms((0.5, 0.15, 0.4, 0.0), (0.5, 0.15, 0.4, 0.0));
            if key == Key::LoafBlink {
                b.face(Eyes::Closed);
            }
            if key == Key::ChinRest {
                b.arms((0.95, 0.15, 2.0, 0.0), (0.95, 0.15, 2.0, 0.0)).head(0.15, 0.0, 0.1).face(Eyes::Sad);
            }
        }
        Key::Sleep | Key::Curl | Key::CurlBreath | Key::BellyUp => {
            b.lie().face(Eyes::Closed);
            if key != Key::Sleep {
                b.legs((0.35, -0.5), (0.2, -0.3));
            }
            if key == Key::CurlBreath {
                b.arm(0, (0.3, 0.2, 0.4, 0.0));
            }
        }
        Key::Happy | Key::Lick => {
            b.arms((2.5, 0.5, 0.3, 0.0), (2.5, 0.5, 0.3, 0.0)).face(Eyes::Happy).p.mouth = true;
        }
        Key::Alert => {
            b.arms((0.1, 0.35, 0.3, 0.0), (0.1, 0.35, 0.3, 0.0)).face(Eyes::Wide);
        }
        Key::Air => {
            b.arms((2.3, 0.8, 0.2, 0.0), (2.3, 0.8, 0.2, 0.0)).legs((0.35, -0.6), (-0.2, -0.3)).face(Eyes::Wide);
        }
        Key::Drag => {
            b.arms((2.9, 0.3, 0.0, 0.0), (0.3, 0.2, 0.2, 0.0)).legs((0.25, -0.2), (-0.1, 0.0)).head(-0.2, 0.0, 0.25).face(Eyes::Wide);
        }
        Key::Dangle0 | Key::Dangle1 => {
            // Seated on an edge, both legs swinging together, hands holding on beside.
            let k = if key == Key::Dangle0 { -0.75 } else { -2.0 };
            b.sit().legs((FRAC_PI_2, k), (FRAC_PI_2 - 0.1, k - 0.15));
            b.arms((0.25, 0.25, 0.3, 0.0), (0.25, 0.25, 0.3, 0.0)).face(Eyes::Happy);
        }
        Key::SitKnee => {
            // On the floor, one knee drawn up with the forearm resting on it, the other leg
            // folded flat.
            b.legs((FRAC_PI_2, -PI + 0.35), (2.35, -2.5)).lean(0.15);
            b.arm(1, (0.9, 0.2, 0.6, 0.0)).arm(0, (-0.35, 0.3, 0.1, 0.0));
        }
        Key::SitBack => {
            // On the floor leaning back on straight arms, legs stretched out in front.
            b.legs((FRAC_PI_2, -0.05), (FRAC_PI_2 - 0.1, -0.1)).lean(0.5);
            b.arms((-0.9, 0.25, 0.0, 0.0), (-0.9, 0.25, 0.0, 0.0)).head(0.25, 0.0, 0.0);
        }
        Key::Kneel => {
            // Upright on both knees, shins flat on the floor behind, hands resting on the thighs.
            b.legs((0.0, -FRAC_PI_2), (0.05, -FRAC_PI_2));
            b.arms((0.35, 0.12, 0.45, 0.0), (0.35, 0.12, 0.45, 0.0)).head(-0.1, 0.0, 0.0);
        }
        Key::SitSide => {
            // On the floor with both legs folded to one side, propped on one hand.
            b.legs((FRAC_PI_2, -PI + 0.3), (FRAC_PI_2 - 0.15, -PI + 0.3)).lean(0.1);
            b.p.rot[H_THIGH[0]][1] = 0.7;
            b.p.rot[H_THIGH[1]][1] = 0.7;
            b.p.rot[H_TORSO][0] = 0.15;
            b.arm(0, (-0.2, 0.6, 0.0, 0.0)).head(0.0, 0.0, -0.15).face(Eyes::Happy);
        }
        Key::SitDown => {
            // Knees bent halfway, leaning forward, hands reaching for the seat.
            b.legs((0.95, -1.4), (0.95, -1.4)).lean(-0.25);
            b.arms((0.5, 0.15, 0.4, 0.0), (0.5, 0.15, 0.4, 0.0));
        }
        Key::Sit | Key::SitBlink | Key::BackSit => {
            b.sit();
            if key == Key::SitBlink {
                b.face(Eyes::Closed);
            }
        }
        Key::Paw => {
            b.sit().arm(1, (1.2, 0.2, 1.0, 0.0));
        }
        Key::Lie | Key::LieBlink => {
            b.lie();
            if key == Key::LieBlink {
                b.face(Eyes::Closed);
            }
        }
        Key::Eat0 | Key::Eat1 => {
            let a = if key == Key::Eat0 { -0.45 } else { -0.3 };
            b.lean(a).arms((0.9, 0.1, 0.4, 0.0), (0.9, 0.1, 0.4, 0.0)).face(Eyes::Closed);
        }
        Key::Crouch | Key::Squat | Key::Pee | Key::Roll0 | Key::Roll1 | Key::Roll2 | Key::Roll3 => {
            b.legs((1.6, -2.2), (1.6, -2.2)).lean(-0.35);
            let a = if key == Key::Squat { (1.45, 0.1, 0.1, 0.0) } else { (0.7, 0.15, 0.4, 0.0) };
            b.arms(a, a).face(if key == Key::Crouch { Eyes::Wide } else { Eyes::Open });
        }
        Key::Climb0 | Key::Climb1 => {
            let s = if key == Key::Climb0 { 0 } else { 1 };
            b.arm(s, (PI - 0.25, 0.1, 0.2, 0.0)).arm(1 - s, (2.1, 0.15, 0.9, 0.0));
            b.leg(s, 0.9, -1.3).leg(1 - s, 0.1, -0.1).head(0.3, 0.0, 0.0);
        }
        Key::Yawn => {
            b.arm(1, hand_to_face).head(0.2, 0.0, 0.0).face(Eyes::Closed).p.mouth = true;
        }
        Key::Stretch => {
            b.arms((PI, 0.15, 0.0, 0.0), (PI, 0.15, 0.0, 0.0)).face(Eyes::Closed);
        }
        Key::RubEyes | Key::Cry0 => {
            b.arms(hand_to_face, hand_to_face).face(if key == Key::Cry0 { Eyes::Sad } else { Eyes::Closed });
        }
        Key::Cry1 => {
            b.arm(1, hand_to_face).head(-0.25, 0.0, 0.0).face(Eyes::Sad).p.mouth = true;
        }
        Key::Reach => {
            // The front arm held out forward, clear of the head: it is taken off the frame and
            // the giant arm leaves from the shoulder.
            b.arm(1, (2.05, 0.1, 0.1, 0.0)).head(0.15, 0.0, 0.0).face(Eyes::Happy);
        }
        Key::Wave0 | Key::Wave1 => {
            let e = if key == Key::Wave0 { 0.2 } else { 0.9 };
            b.arm(1, (0.3, 2.5, e, 0.0)).face(Eyes::Happy);
        }
        Key::Sad => {
            b.arms((0.15, 0.0, 0.2, 0.0), (0.15, 0.0, 0.2, 0.0)).head(-0.3, 0.0, 0.0).face(Eyes::Sad);
        }
        Key::Angry => {
            b.arms((-0.15, 0.7, 0.3, -1.4), (-0.15, 0.7, 0.3, -1.4)).face(Eyes::Angry).p.mouth = true;
        }
        Key::Shake0 | Key::Shake1 => {
            let s = if key == Key::Shake0 { 1.0 } else { -1.0 };
            b.p.rot[H_TORSO][0] = 0.12 * s;
            b.head(0.0, 0.0, -0.25 * s).arms((0.0, 0.3, 0.2, 0.0), (0.0, 0.3, 0.2, 0.0)).face(Eyes::Closed);
        }
        // Standing at the desk or table, as the flat person does.
        Key::Type0 | Key::Type1 => {
            let (l, r) = if key == Key::Type0 { (0.95, 1.1) } else { (1.1, 0.95) };
            b.arms((l, 0.1, 0.65, 0.0), (r, 0.1, 0.65, 0.0)).head(-0.1, 0.0, 0.0);
        }
        Key::Spoon => {
            b.arm(0, (0.95, 0.1, 0.6, 0.0)).arm(1, hand_to_face);
        }
        Key::Scrub0 | Key::Scrub1 => {
            let (l, r) = if key == Key::Scrub0 { (2.2, 2.0) } else { (2.0, 2.2) };
            b.arms((0.3, l, 0.0, 1.8), (0.3, r, 0.0, 1.8)).face(Eyes::Closed);
        }
        Key::ArmsUp => {
            b.arms((PI - 0.1, 0.2, 0.0, 0.0), (PI - 0.1, 0.2, 0.0, 0.0)).face(Eyes::Happy);
        }
        Key::ArmsOut => {
            b.arms((0.0, FRAC_PI_2, 0.0, 0.0), (0.0, FRAC_PI_2, 0.0, 0.0));
        }
        // Seated with both hands in the lap: gamepad on the beanbag, exercise bike, wooden fish.
        Key::Pad0 | Key::Pad1 => {
            let d = if key == Key::Pad0 { 0.0 } else { 0.12 };
            b.sit().arms((0.55 + d, 0.1, 1.2, 0.0), (0.55 - d, 0.1, 1.2, 0.0));
        }
        Key::Lift => {
            b.arms((0.0, 1.25, 0.0, 1.9), (0.0, 1.25, 0.0, 1.9)).legs((0.0, 0.0), (0.0, 0.0));
        }
        Key::Tree => {
            b.arms((PI, -0.12, 0.0, 0.0), (PI, -0.12, 0.0, 0.0));
            b.p.rot[H_THIGH[0]] = [-1.1, 0.0, 0.35];
            b.p.rot[H_SHIN[0]][2] = -2.3;
            b.face(Eyes::Closed);
        }
        Key::Tired => {
            b.lean(-0.22).arms((0.3, 0.0, 0.1, 0.0), (0.3, 0.0, 0.1, 0.0)).head(-0.35, 0.0, 0.0).face(Eyes::Sad);
        }
        Key::Comb => {
            b.arm(1, (0.2, 2.1, 0.0, 1.6));
        }
        Key::Pose => {
            b.arm(0, (-0.15, 0.7, 0.3, -1.4)).arm(1, (PI - 0.3, 0.5, 0.2, 0.0)).face(Eyes::Happy).head(0.0, 0.0, 0.15);
        }
        Key::Shy => {
            b.arms((0.5, 0.1, 2.5, 0.0), (0.5, 0.1, 2.5, 0.0)).head(-0.1, 0.0, 0.2).face(Eyes::Happy).p.blush = true;
        }
        Key::Selfie => {
            b.arm(1, (2.2, 0.45, 0.3, 0.0)).head(0.1, 0.0, 0.2).face(Eyes::Happy);
        }
        Key::Nod => {
            b.head(-0.35, 0.0, 0.0);
        }
        Key::Tilt => {
            b.head(0.0, 0.0, 0.3);
        }
        Key::Punch => {
            // One fist straight out, the other guarding the chin.
            b.lean(-0.12).arm(1, (FRAC_PI_2, 0.05, 0.0, 0.0)).arm(0, (0.9, 0.15, 2.0, 0.0)).face(Eyes::Angry);
        }
        Key::Kick => {
            b.leg(1, 1.35, -0.1).leg(0, -0.1, -0.1).lean(0.15);
            b.arms((0.6, 0.9, 0.6, 0.0), (0.6, 0.9, 0.6, 0.0)).face(Eyes::Angry);
        }
        Key::Leg => {
            // The front leg kicked out toward the giant foot, arms out for balance.
            b.leg(1, 1.35, -0.1).leg(0, -0.1, -0.1).lean(0.15);
            b.arms((0.6, 0.9, 0.6, 0.0), (0.6, 0.9, 0.6, 0.0)).face(Eyes::Happy);
        }
        Key::SitSway0 | Key::SitSway1 => {
            let s = if key == Key::SitSway0 { 1.0 } else { -1.0 };
            b.sit().head(0.0, 0.0, 0.3 * s);
            b.p.rot[H_TORSO][0] = 0.14 * s;
        }
        Key::Crawl0 | Key::Crawl1 => {
            // On hands and knees: torso level, thighs straight down, shins flat behind.
            let s = if key == Key::Crawl0 { 1.0 } else { -1.0 };
            b.lean(-1.45);
            b.leg(0, 1.45 + 0.25 * s, -1.5).leg(1, 1.45 - 0.25 * s, -1.5);
            b.arms((1.45 - 0.25 * s, 0.08, 0.0, 0.0), (1.45 + 0.25 * s, 0.08, 0.0, 0.0)).head(1.1, 0.0, 0.0);
        }
        Key::Run0 | Key::Run1 => {
            // Leaning into a long stride, elbows bent and swinging against the legs.
            let s = if key == Key::Run0 { 1.0 } else { -1.0 };
            b.legs((0.95 * s, if s < 0.0 { -1.4 } else { -0.25 }), (-0.95 * s, if s > 0.0 { -1.4 } else { -0.25 }));
            b.lean(-0.22);
            b.arms((-0.8 * s, 0.1, 1.5, 0.0), (0.8 * s, 0.1, 1.5, 0.0)).p.mouth = true;
        }
        Key::Sprawl => {
            // Stretched out on the back, arms flung over the head, legs apart.
            b.lie().arms((PI - 0.2, 0.35, 0.0, 0.0), (PI - 0.2, 0.35, 0.0, 0.0)).face(Eyes::Happy);
            b.p.rot[H_THIGH[0]][0] = 0.25;
            b.p.rot[H_THIGH[1]][0] = -0.25;
        }
        Key::Beg => {
            // Hands clasped under the chin, head tilted, pleading.
            b.arms((0.75, -0.2, 2.0, 0.0), (0.75, -0.2, 2.0, 0.0)).head(0.1, 0.0, 0.2).face(Eyes::Happy).p.blush = true;
        }
    }
    b.done()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::look::Look;

    /// Poses that must show shut eyes (blinking, dozing, sleeping).
    const SHUT: [Key; 7] = [Key::Blink, Key::LoafBlink, Key::Sleep, Key::SitBlink, Key::LieBlink, Key::Curl, Key::CurlBreath];

    #[test]
    fn sleeping_and_blinking_poses_close_the_eyes() {
        let mut poses: Vec<(&str, fn(Key) -> Pose)> = vec![("person", person_pose)];
        for sp in Species::ALL {
            poses.push((sp.id(), sp.pose()));
        }
        for (name, pose) in poses {
            for k in SHUT {
                assert_eq!(pose(k).eyes, Eyes::Closed, "{name} {k:?}");
            }
            assert_ne!(pose(Key::Stand).eyes, Eyes::Closed, "{name} stands with open eyes");
        }
    }

    #[test]
    fn closed_eyes_change_the_picture() {
        let m = person_model(&Look::for_gender(true));
        let yaw = view_yaw(3);
        let open = m.render(&person_pose(Key::Stand), yaw);
        let shut = m.render(&person_pose(Key::Blink), yaw);
        assert_eq!((open.w, open.h), (shut.w, shut.h));
        assert_ne!(open.px, shut.px);
    }
}
