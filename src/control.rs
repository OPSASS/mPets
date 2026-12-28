use super::*;

/// What the user has the pet do with its hands (keys G, T, K, J on the gamepad).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum HandAct {
    /// Picks up the nearest text, icon or button, or drops what it holds.
    Grab,
    /// Throws what it holds (picking up the nearest thing first if empty-handed).
    Toss,
    Kick,
    Punch,
}

/// Seconds between two hand actions: each one may capture part of the screen, so key spam
/// (also from another computer) is held back.
const HAND_GAP: f64 = 0.35;
/// Most screen copies lying or flying about at once; the oldest goes home when another is taken.
const MAX_LOOSE: usize = 10;
/// Seconds a screen capture is reused for the next picks nearby.
const SCAN_KEEP: f64 = 1.5;
/// Most cracks left on the screen at once.
pub(crate) const MAX_CRACKS: usize = 6;
/// How far from the pet's fist or foot a window frame or screen edge still gets hit, screen px.
const EDGE_REACH: f32 = 200.0;

impl App {
    /// App windows and busy areas the screen scan must skip.
    pub(crate) fn scan_avoid(&self) -> Vec<RECT> {
        let mut avoid = vec![self.win.rect()];
        avoid.extend(self.prop_views.values().map(|o| o.win.rect()));
        avoid.extend(self.mis.rects());
        avoid.extend(self.speech.rects());
        if let Some(sc) = &self.props.scene {
            let s = self.props.s;
            let (l, r) = scene::Scene::extent(sc.kind);
            avoid.push(RECT { left: (sc.x - l * s) as i32, right: (sc.x + r * s) as i32, top: (sc.y - 30.0 * s) as i32, bottom: sc.y as i32 + 2 });
        }
        if let Some(f) = &self.friend {
            avoid.push(f.win.rect());
        }
        avoid.extend(self.tank.rects());
        avoid.extend(self.farms.iter().flat_map(|f| f.rects()));
        avoid.extend(self.graves.rects());
        avoid
    }

    /// Every window of the app on screen (pet, props, bubbles, screen copies, tricks), so
    /// checks of the screen underneath can leave them out.
    pub(crate) fn own_rects(&self) -> Vec<RECT> {
        let mut v = self.scan_avoid();
        v.extend(self.grab_views.values().map(|g| g.top.win.rect()));
        let mut hwnds: Vec<usize> = Vec::new();
        hwnds.extend(self.bubble.as_ref().map(|b| b.hwnd()));
        hwnds.extend(self.giant.as_ref().map(|g| g.hwnd()));
        hwnds.extend(self.splats.iter().map(|s| s.hwnd()));
        hwnds.extend(self.cracks.iter().map(|c| c.hwnd()));
        hwnds.extend(self.glitch.as_ref().map(|g| g.hwnd()));
        hwnds.extend(self.net.pad.as_ref().map(|p| p.hwnd()));
        hwnds.extend(self.net.remote_pad.as_ref().map(|p| p.1.hwnd()));
        v.extend(hwnds.into_iter().filter_map(world::window_rect));
        v
    }

    /// The screen element nearest to `at` within `reach` px, copied so the pet can move it.
    fn element_near(&mut self, at: (f32, f32), reach: f32) -> Option<u32> {
        let v = self.world.virt;
        let region = RECT {
            left: ((at.0 - reach) as i32).max(v.left),
            right: ((at.0 + reach) as i32).min(v.right),
            top: ((at.1 - reach) as i32).max(v.top),
            bottom: ((at.1 + reach) as i32).min(v.bottom),
        };
        if region.right - region.left < 8 || region.bottom - region.top < 8 {
            return None;
        }
        let loose: Vec<u32> = self.mis.grabs.iter().filter(|g| !g.dead && g.state != mischief::GrabState::Held).map(|g| g.id).collect();
        if loose.len() >= MAX_LOOSE {
            self.mis.discard(loose[0]);
        }
        // A part of a window Windows can name (a button, a title bar, a menu...) at or near the
        // hand comes before text and icons found in pixels.
        let taken = self.mis.rects();
        let mut probes = vec![(at.0 as i32, at.1 as i32)];
        probes.extend((0..8).map(|k| {
            let a = k as f32 * std::f32::consts::FRAC_PI_4;
            ((at.0 + a.cos() * reach * 0.45) as i32, (at.1 + a.sin() * reach * 0.45) as i32)
        }));
        let overlaps = |r: &RECT| taken.iter().any(|t| t.left < r.right && r.left < t.right && t.top < r.bottom && r.top < t.bottom);
        let avoid = self.scan_avoid();
        if let Some(el) = mischief::objects::near(&probes, &avoid, 20, 3).into_iter().find(|f| !overlaps(&f.rect)).and_then(|f| mischief::objects::element_of(&f)) {
            return Some(self.mis.add(el));
        }
        // Picks in a row reuse one capture of a wider area (found nothing included), so key spam
        // does not grab and search the screen every time.
        let now = self.now();
        let inside = |r: &RECT| r.left <= region.left && r.top <= region.top && r.right >= region.right && r.bottom >= region.bottom;
        if !self.scan_cache.as_ref().is_some_and(|(r, t, _)| now - t < SCAN_KEEP && inside(r)) {
            let pad = (reach / 2.0) as i32;
            let wide = RECT {
                left: (region.left - pad).max(v.left),
                top: (region.top - pad).max(v.top),
                right: (region.right + pad).min(v.right),
                bottom: (region.bottom + pad).min(v.bottom),
            };
            let avoid = self.scan_avoid();
            self.scan_cache = Some((wide, now, mischief::scan(wide, &avoid)));
        }
        let taken = self.mis.rects();
        let dist = |e: &mischief::Element| {
            let (cx, cy) = (e.x0 as f32 + e.w as f32 / 2.0, e.y0 as f32 + e.h as f32 / 2.0);
            (cx - at.0).hypot(cy - at.1)
        };
        let free = |e: &mischief::Element| {
            let r = e.rect();
            !taken.iter().any(|t| t.left < r.right && r.left < t.right && t.top < r.bottom && r.top < t.bottom)
        };
        let (_, _, els) = self.scan_cache.as_mut()?;
        let i = els.iter().enumerate().filter(|(_, e)| dist(e) <= reach && free(e)).min_by(|a, b| dist(a.1).total_cmp(&dist(b.1))).map(|(i, _)| i)?;
        let el = els.swap_remove(i);
        Some(self.mis.add(el))
    }

    /// A key or menu action for the pet's hands.
    pub(crate) fn hand_act(&mut self, act: HandAct) {
        if self.hidden || matches!(self.pet.mode, Mode::Drag | Mode::Hidden) {
            return;
        }
        let now = self.now();
        let dropping = act == HandAct::Grab && self.pet.held.is_some();
        if !dropping && now - self.hand_t < HAND_GAP {
            return;
        }
        self.hand_t = now;
        let dpi = self.win.dpi_scale();
        let dir = self.pet.facing;
        match act {
            HandAct::Grab => {
                if let Some(id) = self.pet.held.take() {
                    self.mis.keep(id);
                    self.mis.release(id, 0.0, 0.0);
                    return;
                }
                self.pick_up();
            }
            HandAct::Toss => {
                if self.pet.held.is_none() {
                    self.pick_up();
                }
                if let Some(id) = self.pet.held.take() {
                    self.pet.strike(false);
                    self.mis.keep(id);
                    self.mis.release(id, dir * 700.0 * dpi, -650.0 * dpi);
                }
            }
            HandAct::Kick | HandAct::Punch => {
                let kick = act == HandAct::Kick;
                if self.pet.strike(kick) {
                    self.land_hit(kick);
                }
            }
        }
    }

    /// Picks up the nearest bit of the screen in front of the pet, if there is one.
    fn pick_up(&mut self) {
        if self.pet.ground().is_none() {
            return;
        }
        let (bw, bh) = self.ch.body_px();
        let at = (self.pet.x + self.pet.facing * bw * 0.5, self.pet.y - bh * 0.5);
        match self.element_near(at, bh.max(60.0) * 1.2) {
            Some(id) => {
                self.mis.pick(id);
                self.pet.held = Some(id);
                self.sound.play(Sfx::Rustle);
            }
            None => self.pet_says("Gần đây không có chữ hay nút nào để nhặt.".into()),
        }
    }

    /// What a punch or kick hits: what the pet holds, another pet, a bit of the screen, or a
    /// window frame or the screen edge, which cracks (a kick also makes the screen flicker).
    fn land_hit(&mut self, kick: bool) {
        let dpi = self.win.dpi_scale();
        let dir = self.pet.facing;
        let (vx, vy) = (dir * if kick { 600.0 } else { 480.0 } * dpi, if kick { -380.0 } else { -160.0 } * dpi);
        if let Some(id) = self.pet.held.take() {
            self.mis.keep(id);
            self.mis.release(id, vx, vy);
            return;
        }
        let (bw, bh) = self.ch.body_px();
        let hit = self.pet.strike_point(kick);
        if let Some(f) = &mut self.friend {
            let gap = (f.pet.x - self.pet.x) * dir;
            if f.shown && gap > -bw * 0.2 && gap < bw * 1.2 + 50.0 && (f.pet.y - self.pet.y).abs() < bh {
                f.pet.knocked(dir, &mut f.props, &mut self.mis);
                self.sound.play(Sfx::Drop);
                if let Some(from) = self.net.visitor.as_ref().map(|v| v.from) {
                    self.send_hurt(from);
                }
                self.pet_says(if kick { "Bốp! Đá một phát!" } else { "Bụp! Trúng rồi!" }.into());
                return;
            }
        }
        if let Some(id) = self.element_near(hit, bh.max(60.0) * 0.6) {
            self.mis.keep(id);
            self.mis.release(id, vx, vy);
            self.sound.play(Sfx::Drop);
            return;
        }
        // A pet of another computer standing in front of ours is knocked away on its own screen.
        if let Some(to) = self.mirror_in_reach(dir, 50.0) {
            self.send_knock(to, dir, kick);
            self.sound.play(Sfx::Drop);
            let who = self.lan_name(to);
            self.pet_says(format!("{} pet của {who} rồi!", if kick { "Bốp! Đá trúng" } else { "Bụp! Đấm trúng" }));
            return;
        }
        // With pets of other computers shown here, the hit cracks their screens instead.
        if self.synced() {
            self.send_hit(kick);
            self.sound.play(Sfx::Drop);
            return;
        }
        let Some(x) = self.edge_near(hit, dir) else { return };
        let size = (bh * 2.4).clamp(140.0, 340.0);
        if self.cracks.len() >= MAX_CRACKS {
            self.cracks.remove(0);
        }
        self.cracks.push(giant::Crack::new((x, hit.1), size, self.rng.next_u64()));
        if kick {
            let area = self.world.monitor_at(x as i32, hit.1 as i32).map_or(self.world.virt, |m| m.full);
            self.glitch = Some(giant::Glitch::new(x, area, self.rng.next_u64()));
        }
        self.sound.play(Sfx::Drop);
    }

    /// The nearest window side or screen edge ahead of `p` (facing `dir`), at its height.
    pub(crate) fn edge_near(&self, p: (f32, f32), dir: f32) -> Option<f32> {
        self.world
            .walls
            .iter()
            .filter(|w| (w.top as f32..=w.bottom as f32).contains(&p.1))
            .map(|w| w.x as f32)
            .filter(|x| (x - p.0) * dir >= -20.0 && (x - p.0).abs() <= EDGE_REACH)
            .min_by(|a, b| (a - p.0).abs().total_cmp(&(b - p.0).abs()))
    }

    /// Fades the cracks and runs the flicker.
    pub(crate) fn hit_tick(&mut self, dt: f32) {
        self.cracks.retain_mut(|c| c.tick(dt));
        if self.glitch.as_mut().is_some_and(|g| !g.tick(dt)) {
            self.glitch = None;
        }
    }
}
