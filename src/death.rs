use super::*;

/// Seconds at 100% hunger, with the user around, before the pet starves to death.
const STARVE_TIME: f32 = 3.0 * 3600.0;
/// No input for this long: nobody is there to feed the pet, so it holds out.
const AWAY_IDLE: f32 = 600.0;
/// Height of the pet's spirit over its grave, in dots.
const SPIRIT: usize = 24;
/// Seconds of care between checks of whether the user's handling changed the pet's personality.
const TEMPER_CHECK: f32 = 600.0;

/// Why the pet died.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Cause {
    Starved,
    OldAge,
}

impl App {
    /// Brings the graves in line with the config at start: exactly one belongs to a dead pet.
    pub(crate) fn init_graves(&mut self) {
        if !self.cfg.dead {
            for g in &mut self.graves.list {
                g.ours = false;
            }
            return;
        }
        if self.graves.ours().is_none() {
            let a = win::work_area();
            self.graves.bury(&self.pet_name(), (a.left * 3 + a.right) / 4, a.bottom);
        }
        self.win.set_visible(false);
        self.pet_shown = false;
        self.intro = false;
        self.graves.set_spirit(self.ch.mini(Key::Happy, SPIRIT));
        self.tray.set_tip(&format!("MPets - {} đã mất", self.pet_name()));
    }

    /// Tray tooltip: the pet's name and stage of life.
    pub(crate) fn tray_tip(&self) -> String {
        if self.cfg.tank_pet || self.cfg.skeleton {
            return format!("MPets - {}", self.cfg.name);
        }
        format!("MPets - {} ({})", self.cfg.name, self.cfg.stage().name().to_lowercase())
    }

    /// The pet grows up and grows old while it is out on the desktop, and its personality
    /// follows how the user treats it.
    pub(crate) fn life_tick(&mut self, dt: f32) {
        if self.cfg.no_pet() || self.cfg.skeleton {
            return;
        }
        let dt = dt * self.pet.needs.speed;
        let before = self.cfg.stage();
        let n = &self.pet.needs;
        let rate = life::age_rate(before, n.hunger, n.mood, self.pet.brain.affection);
        // Without the "can die" setting an old pet stays old instead of passing away.
        let cap = if self.cfg.mortal { f32::MAX } else { life::END_AT - 1.0 };
        self.cfg.age = (self.cfg.age + dt * rate).min(cap);
        let now = self.cfg.stage();
        let name = self.pet_name();
        if now != before {
            self.reload_character();
            self.tray.notify("MPets", &life::grow_line(now, &name));
            self.save();
        }
        self.temper_t += dt;
        if self.temper_t >= TEMPER_CHECK {
            self.temper_t = 0.0;
            let b = &mut self.pet.brain;
            if let Some(p) = b.temper.shift(b.personality) {
                b.personality = p;
                self.cfg.personality = Personality::ALL.iter().position(|q| *q == p);
                self.talker.persona = persona(&self.cfg);
                self.tray.notify("MPets", &life::shift_line(p, &name));
                self.save();
            }
        }
        if self.cfg.age >= life::END_AT && win::input_idle_secs() < AWAY_IDLE {
            self.die(Cause::OldAge);
        }
    }

    pub(crate) fn pet_name(&self) -> String {
        if self.cfg.name.trim().is_empty() { "Pet".into() } else { self.cfg.name.clone() }
    }

    /// Runs the fish tank and the graves, which live on whether the pet does or not.
    pub(crate) fn tick_places(&mut self, dt: f32) {
        let cursor = win::cursor();
        let idle = win::input_idle_secs();
        let world = &self.world;
        let area_at = |x: f32, y: f32| world.monitor_at(x as i32, y as i32).map_or_else(win::work_area, |m| m.work);
        self.tank.tick(dt, cursor, &area_at, idle);
        if self.bubble.is_none() {
            self.told = None;
        }
        for f in &mut self.farms {
            if let Some(level) = self.told {
                f.stay(level);
            }
            f.tick(dt, cursor, &area_at, idle);
        }
        self.graves.tick(dt, cursor, &area_at);
        // Droppings of the birds outside join the pets' on the screen, a few at most.
        for (x, y) in self.farms.iter_mut().flat_map(|f| f.screen_poop.drain(..)) {
            if self.props.poops.len() < 12 {
                self.props.poops.push(crate::props::Poop::new(x, y));
            }
        }
        let coins = std::mem::take(&mut self.tank.pearls) + self.farms.iter_mut().map(|f| std::mem::take(&mut f.coins)).sum::<u32>();
        if coins > 0 {
            self.pet.needs.coins += coins;
            self.sound.play(Sfx::Coin);
        }
        for s in self.tank.sounds.drain(..).chain(self.farms.iter_mut().flat_map(|f| f.sounds.drain(..))).chain(self.graves.sounds.drain(..)) {
            self.sound.play_other(sound::Who::Animal(Species::Cat), s, None);
        }
        for n in self.tank.notes.drain(..).chain(self.farms.iter_mut().flat_map(|f| f.notes.drain(..))).chain(self.graves.notes.drain(..)) {
            self.tray.notify("MPets", &n);
        }
        if let Some(at) = self.graves.risen.take() {
            if self.cfg.dead {
                self.rise(at);
            }
        }
        if std::mem::take(&mut self.tank.restack) | self.farms.iter_mut().fold(false, |r, f| r | std::mem::take(&mut f.restack)) | std::mem::take(&mut self.graves.restack) {
            self.restack();
        }
        if std::mem::take(&mut self.tank.changed) {
            self.tank.save();
        }
        if std::mem::take(&mut self.graves.changed) {
            self.graves.save();
        }
        for f in &mut self.farms {
            if std::mem::take(&mut f.changed) {
                f.save();
            }
        }
    }

    /// Mouse events on the tank, its fish or a grave; true when `ev` was one.
    pub(crate) fn place_event(&mut self, ev: &Ev, c: (f32, f32)) -> bool {
        if self.tank.owns(ev.hwnd) {
            if let aquarium::Ui::Open(level) = self.tank.event(ev.hwnd, ev.kind, c) {
                self.tank_bubble(level);
            }
            return true;
        }
        if let Some(f) = self.farms.iter_mut().find(|f| f.owns(ev.hwnd)) {
            if let farm::Ui::Open(level) = f.event(ev.hwnd, ev.kind, c) {
                self.farm_bubble(level);
            }
            return true;
        }
        if self.graves.owns(ev.hwnd) {
            if self.graves.event(ev.hwnd, ev.kind, c) {
                self.grave_bubble();
            }
            return true;
        }
        false
    }

    fn open_panel(&mut self, panel: bubble::Panel, at: (f32, f32)) {
        self.bubble = None;
        let area = self.world.monitor_at(at.0 as i32, at.1 as i32 - 1).map_or_else(win::work_area, |m| m.work);
        self.bubble = Some(BubbleMenu::open_panel(panel, at, area, self.win.dpi_scale()));
    }

    /// Opens one level of the tank's buttons, along its edges.
    pub(crate) fn tank_bubble(&mut self, level: u32) {
        self.bubble = None;
        let thing = self.tank.anchor(level);
        let area = self.world.monitor_at((thing.left + thing.right) / 2, (thing.top + thing.bottom) / 2).map_or_else(win::work_area, |m| m.work);
        self.bubble = Some(BubbleMenu::open_dock(self.tank.panel(level, self.pet.needs.coins), thing, area, self.win.dpi_scale()));
    }

    /// Opens one level of a yard's buttons, along its edges.
    pub(crate) fn farm_bubble(&mut self, level: u32) {
        self.bubble = None;
        self.sync_keeper();
        let Some(f) = self.farms.iter().find(|f| f.is_level(level)) else { return };
        // About one animal they lie over its head, wherever it is; it stands still meanwhile.
        let about = f.animal_rect(level);
        let thing = about.unwrap_or_else(|| f.anchor());
        let area = self.world.monitor_at((thing.left + thing.right) / 2, (thing.top + thing.bottom) / 2).map_or_else(win::work_area, |m| m.work);
        self.bubble = Some(BubbleMenu::open_dock(f.panel(level, self.pet.needs.coins), thing, area, self.win.dpi_scale()));
        self.told = about.map(|_| level);
    }

    /// Asks for a name for the fish or bird just bought, with a suggested one filled in.
    fn name_bubble(&mut self) {
        let new = self.farms.iter().find_map(|f| f.bought.as_ref().map(|n| (f.level_of(n).and_then(|l| f.animal_rect(l)).unwrap_or_else(|| f.anchor()), n.clone())));
        let (thing, name) = match (new, &self.tank.bought) {
            (Some(new), _) => new,
            (None, Some(n)) => (self.tank.anchor(aquarium::LEVEL0), n.clone()),
            _ => return,
        };
        self.bubble = None;
        let at = ((thing.left + thing.right) as f32 / 2.0, thing.top as f32);
        let area = self.world.monitor_at(at.0 as i32, at.1 as i32).map_or_else(win::work_area, |m| m.work);
        let bar = bubble::Bar { hint: Some("Đặt tên"), info: String::new(), tap: None, name: true, buttons: vec![(cmd::NAME_OK, bubble::ICON_CHECK, 0xFF3F_9E52)] };
        let dice = BubbleItem { id: cmd::NAME_DICE, icon: Icon::Rows(bubble::ICON_DICE), enabled: true, color: 0xFFFF_B703 };
        let mut menu = BubbleMenu::open(vec![dice], Vec::new(), Some(bar), at, (0.0, 0.0), area, self.win.dpi_scale());
        menu.text = name;
        menu.set_tips(|id| self.bubble_tip(id));
        self.bubble = Some(menu);
    }

    /// Gives the animal being named the typed name; an empty field keeps the suggested one.
    pub(crate) fn keep_name(&mut self, typed: &str) {
        let typed = typed.trim();
        if let Some((f, old)) = self.farms.iter_mut().find_map(|f| f.bought.take().map(|n| (f, n))) {
            if !typed.is_empty() {
                f.rename(&old, typed);
            }
        } else if let Some(old) = self.tank.bought.take() {
            if !typed.is_empty() {
                self.tank.rename(&old, typed);
            }
        }
        self.save();
    }

    /// Renames the animal being named to another suggestion and asks again.
    pub(crate) fn roll_name(&mut self) {
        if let Some((f, old)) = self.farms.iter_mut().find_map(|f| f.bought.clone().map(|n| (f, n))) {
            let new = f.suggest_name(&old);
            f.rename(&old, &new);
            f.bought = Some(new);
        } else if let Some(old) = self.tank.bought.clone() {
            let new = self.tank.suggest_name(&old);
            self.tank.rename(&old, &new);
            self.tank.bought = Some(new);
        }
        self.name_bubble();
    }

    /// Opens the bubbles of the grave chosen last.
    pub(crate) fn grave_bubble(&mut self) {
        if !self.graves.list.is_empty() {
            self.open_panel(self.graves.panel(self.pet.needs.coins), self.graves.anchor());
        }
    }

    /// Runs a tank or grave command; true when `id` was one.
    pub(crate) fn place_command(&mut self, id: u32) -> bool {
        match id {
            aquarium::LEVEL0..=aquarium::LEVEL_LAST => {
                self.tank_bubble(id);
                return true;
            }
            aquarium::TOGGLE if self.cfg.tank_pet => return true,
            _ if self.farms.iter().any(|f| f.is_level(id)) => {
                self.farm_bubble(id);
                return true;
            }
            _ if self.farms.iter().any(|f| f.is_command(id)) => {
                let i = self.farms.iter().position(|f| f.is_command(id)).unwrap_or(0);
                if let Some(errand) = self.farms[i].errand(id) {
                    self.start_visit(i, errand, true);
                    return true;
                }
                self.farms.iter_mut().for_each(|f| f.bought = None);
                let f = &mut self.farms[i];
                f.command(id, &mut self.pet.needs.coins);
                if f.is_clean(id) {
                    self.props.poops.clear();
                }
                if f.bought.is_some() {
                    self.tank.bought = None;
                    self.name_bubble();
                } else if let Some(level) = f.level_after(id) {
                    self.farm_bubble(level);
                }
            }
            aquarium::FIRST..=aquarium::LAST => {
                self.tank.bought = None;
                self.tank.command(id, &mut self.pet.needs.coins);
                if self.tank.bought.is_some() {
                    self.farms.iter_mut().for_each(|f| f.bought = None);
                    self.name_bubble();
                } else if let Some(level) = aquarium::Tank::level_after(id) {
                    self.tank_bubble(level);
                }
            }
            grave::FIRST..=grave::LAST => match self.graves.command(id, &mut self.pet.needs.coins) {
                grave::Act::None => {}
                grave::Act::NewPet => self.new_pet(),
                grave::Act::Revive => {
                    self.live_again(None);
                    self.tray.notify("MPets", &format!("{} đã sống lại!", self.pet_name()));
                }
                grave::Act::Settings => {
                    self.settings_menu();
                    return true;
                }
            },
            _ => return false,
        }
        self.save();
        true
    }

    /// Counts how long the pet has been starving and lets it die in the end.
    pub(crate) fn starve_tick(&mut self, dt: f32) {
        if self.pet.needs.hunger < 90.0 {
            self.cfg.starve = 0.0;
            return;
        }
        if self.pet.needs.hunger < 100.0 || !self.cfg.mortal || self.cfg.skeleton || win::input_idle_secs() > AWAY_IDLE {
            return;
        }
        let before = self.cfg.starve / STARVE_TIME;
        self.cfg.starve += dt * self.pet.needs.speed;
        let now = self.cfg.starve / STARVE_TIME;
        if now >= 1.0 {
            self.die(Cause::Starved);
        } else if (before < 1.0 / 3.0 && now >= 1.0 / 3.0) || (before < 2.0 / 3.0 && now >= 2.0 / 3.0) {
            let name = self.pet_name();
            let line = if now < 0.5 { format!("{name} đói lả rồi, cho ăn đi nhé.") } else { format!("{name} sắp chết đói! Cho ăn ngay đi.") };
            self.tray.notify("MPets", &line);
            self.pet_says("Đói quá... cho mình ăn với...".into());
        }
    }

    /// Takes the pet and all it was doing off the desktop.
    fn leave_desktop(&mut self) {
        self.end_calm();
        self.stop_game();
        if self.net.lan.is_some() {
            self.lan_leave(None);
        }
        self.pet.end_activity(&mut self.props, &mut self.mis);
        let (s, ps) = (self.props.s, self.props.cursor_ps);
        self.props = Props::new();
        (self.props.s, self.props.cursor_ps) = (s, ps);
        self.grab_real = None;
        self.laser_game = None;
        (self.drag_poop, self.drag_ball, self.drag_item) = (None, None, None);
        self.mis.clear();
        self.grab_views.clear();
        self.prop_views.clear();
        self.bubble = None;
        self.giant = None;
        self.visit = None;
        self.emote = None;
        self.night.clear();
        self.speech = Speech::new(win::system_scale());
        self.sound.set_loop(None);
        self.furniture.clear();
        self.world.set_extra(Vec::new());
        self.win.set_visible(false);
        self.pet_shown = false;
    }

    /// Follows a change of `cfg.tank_pet`: the tank takes the pet's place, or makes way for it.
    pub(crate) fn settle_kind(&mut self) {
        let tank = self.cfg.tank_pet;
        self.tank.main = tank;
        self.tank.title = if tank { self.pet_name() } else { "Bể cá".into() };
        if self.tank_main == tank {
            return;
        }
        self.tank_main = tank;
        if tank {
            self.leave_desktop();
            self.intro = false;
        }
        if self.tank.on != tank {
            self.tank.command(aquarium::TOGGLE, &mut self.pet.needs.coins);
        }
        if !tank && !self.cfg.dead {
            self.stand_at(None);
        }
    }

    /// The pet dies: it leaves the desktop and a grave comes up where it was.
    fn die(&mut self, cause: Cause) {
        self.leave_desktop();
        let area = self.world.monitor_at(self.pet.x as i32, self.pet.y as i32 - 1).map_or_else(win::work_area, |m| m.work);
        let mut x = self.pet.x as i32;
        let room = (80.0 * self.win.dpi_scale()) as i32;
        for r in self.tank.rects().into_iter().chain(self.farms.iter().flat_map(|f| f.rects())) {
            // Not in front of the fish tank or a yard.
            if x > r.left - room && x < r.right + room {
                x = if (r.left + r.right) / 2 > (area.left + area.right) / 2 { r.left - room } else { r.right + room };
            }
        }
        let name = self.pet_name();
        self.graves.bury(&name, x, area.bottom);
        self.graves.set_spirit(self.ch.mini(Key::Happy, SPIRIT));
        self.graves.sounds.push(Sfx::Dig);
        self.cfg.dead = true;
        self.cfg.starve = 0.0;
        self.cfg.old_age = cause == Cause::OldAge;
        self.tray.set_tip(&format!("MPets - {name} đã mất"));
        let why = match cause {
            Cause::Starved => format!("{name} đã chết vì bị bỏ đói quá lâu."),
            Cause::OldAge => format!("{name} đã ra đi thanh thản vì tuổi già."),
        };
        self.tray.notify("MPets", &format!("{why} Bấm chuột phải vào mộ để thắp hương và dọn cỏ."));
        self.save();
        self.graves.save();
    }

    /// One loop turn with no pet on the desktop: only its friend, the speech bubbles and the timers run.
    pub(crate) fn tick_dead(&mut self, dt: f32) {
        if self.friend.is_some() {
            let cursor = win::cursor();
            let area = self.world.monitor_at(cursor.0 as i32, cursor.1 as i32).map_or(self.world.virt, |m| m.work);
            let inp = Input { cursor, hover: false, buttons: win::mouse_busy(), stinky: false, night: self.late, bedtime: self.bedtime(), back: false };
            if let Some(f) = &mut self.friend {
                let a = self.world.monitor_at(f.pet.x as i32, f.pet.y as i32 - 1).map_or(area, |m| m.work);
                let a = [a.left as f32, a.top as f32, a.right as f32, a.bottom as f32];
                f.pet.roam = self.cfg.roam;
                f.pet.roam_area = a;
                f.pet.buddy = None;
                f.props.floor = self.cfg.roam.then_some((f.pet.y, a[0], a[2]));
            }
            let own = if self.mis.active() { self.own_rects() } else { Vec::new() };
            self.mis.update(dt, &self.world, &own);
            self.tick_friend(dt, &inp);
            self.grab_pointer(dt);
        }
        self.speech.update(dt);
        self.tick_bubble(dt);
    }

    /// The pet is back, at screen position `at` or else where its grave was.
    fn live_again(&mut self, at: Option<(i32, i32)>) {
        self.cfg.dead = false;
        self.cfg.starve = 0.0;
        // Brought back from old age it gets the years of a grown pet again.
        if self.cfg.age >= life::ELDER_AT {
            self.cfg.age = life::ADULT_AT;
        }
        self.cfg.old_age = false;
        let n = &mut self.pet.needs;
        (n.hunger, n.dirt, n.mood) = (30.0, 0.0, 65.0);
        self.reload_character();
        self.stand_at(at);
        self.save();
    }

    /// Puts the pet on the floor at screen position `at`, or where it was last.
    fn stand_at(&mut self, at: Option<(i32, i32)>) {
        self.world.refresh();
        let x = at.map_or(self.pet.x, |p| p.0 as f32);
        let m = self.world.monitor_at(x as i32, at.map_or(self.pet.y as i32, |p| p.1) - 10).map_or_else(win::work_area, |m| m.work);
        match self.world.surfaces.iter().find(|s| s.hwnd == 0 && s.y == m.bottom).copied() {
            Some(floor) => self.pet.put_on(floor, x),
            None => self.pet.summon(x, m.top as f32),
        }
        self.last_content = None;
    }

    /// The pet digs itself out of its neglected grave, nothing but bones.
    fn rise(&mut self, at: (i32, i32)) {
        self.cfg.skeleton = true;
        self.live_again(Some(at));
        self.graves.sounds.push(Sfx::Dig);
        self.tray.notify("MPets", &format!("{} vừa đào mộ chui lên, giờ là một bộ xương!", self.pet_name()));
        self.pet_says("Sao không ai dọn mộ cho mình hết vậy? Mình tự chui lên luôn!".into());
    }

    /// Sets up a new pet while the old one rests in its grave.
    fn new_pet(&mut self) {
        let old = profile_of(&self.cfg);
        let kind = if self.cfg.human { 0 } else { 1 };
        let fresh = Profile { name: String::new(), kind, ..old };
        let (Some(p), _) = setup::run(&fresh, None, true, None) else {
            self.graves.keep_ours();
            return;
        };
        self.cfg.fresh_character();
        self.cfg.mod_char = None;
        apply_profile(&mut self.cfg, &p);
        // Each newborn comes with its own temperament, which the user's handling then reshapes.
        let born = (self.rng.next_u64() % Personality::ALL.len() as u64) as usize;
        self.cfg.personality = Some(born);
        self.pet.brain = Brain::new(Personality::from_index(born), 80.0, 50.0);
        self.talker.persona = persona(&self.cfg);
        self.cfg.age = 0.0;
        self.cfg.temper = Some(self.pet.brain.temper);
        self.temper_t = 0.0;
        self.intro = !self.cfg.tank_pet;
        self.live_again(None);
    }
}
