use super::*;
use crate::music::Groove;

/// Bubble icon for dancing: two notes.
pub const ICON_NOTE: &[&str] = &[
    "...KKKKKK",
    "...KMMMMK",
    "...KKKKKK",
    "...K....K",
    "...K....K",
    ".KKK..KKK",
    "KMMK.KMMK",
    "KMMK.KMMK",
    ".KK...KK.",
];

impl App {
    /// Listens for music, hands its beat to the pets and brings the disco ball down for a party.
    pub(crate) fn party_tick(&mut self, dt: f32) {
        // The fish dance too, so the tank listens even without a pet on the desktop.
        let on = self.cfg.dance && (!self.cfg.no_pet() || self.tank.on || self.farm.on);
        self.music.set_on(on);
        // A long sound of the app's own must not pass for a song starting.
        self.music.hush(self.cfg.sound && (self.calm.is_some() || self.pet.loop_sfx().is_some()));
        let beat = if on { self.music.beat() } else { None };
        self.pet.music = beat.filter(|_| !self.cfg.no_pet());
        self.tank.music = beat;
        self.farm.music = beat;
        if let Some(f) = &mut self.friend {
            f.pet.music = beat;
        }
        let party = match beat.map(|b| b.groove) {
            Some(Groove::House) => self.cfg.disco >= 1,
            Some(Groove::Dance) => self.cfg.disco >= 2,
            _ => false,
        };
        // The ball stays up through the short gap between two songs while the pet still dances.
        let show = on && (party || (beat.is_none() && self.disco.active() && self.pet.activity == Activity::Dance));
        let (px, py) = (self.pet.x as i32, self.pet.y as i32 - 1);
        let area = self.world.monitor_at(px, py).map_or_else(win::work_area, |m| m.work);
        if !on {
            self.disco.let_go();
        }
        self.disco.tick(dt, show, self.cfg.beams, beat, area);
        if std::mem::take(&mut self.disco.restack) {
            self.restack();
        }
    }

    /// A click on the disco ball switches its lights on or off; true when `ev` was on the ball.
    pub(crate) fn disco_event(&mut self, ev: &Ev) -> bool {
        if !self.disco.owns(ev.hwnd) {
            return false;
        }
        if ev.kind == EvKind::LUp {
            self.cfg.beams = !self.cfg.beams;
            self.save();
        }
        true
    }

    /// Settings for music: dancing to it, the disco ball and its lights.
    pub(crate) fn music_items(&self) -> Vec<Item<'static>> {
        let c = &self.cfg;
        let mut v = vec![
            Item::Sep,
            Item::Cmd(cmd::DANCE_TOGGLE, "Nhảy theo nhạc", c.dance),
            Item::Sub("Quả cầu disco", vec![
                Item::Cmd(cmd::DISCO0, "Tắt", c.disco == 0),
                Item::Cmd(cmd::DISCO0 + 1, "Khi nghe nhạc house", c.disco == 1),
                Item::Cmd(cmd::DISCO0 + 2, "Khi nghe nhạc sôi động", c.disco == 2),
            ]),
            Item::Cmd(cmd::BEAMS, "Đèn chiếu của quả cầu", c.beams),
        ];
        if let Some(b) = self.music.beat().filter(|_| c.dance) {
            v.push(Item::Info(format!("Đang nghe: {}", b.groove.name())));
        }
        v
    }

    pub(crate) fn music_setting(&mut self, id: u32) {
        match id {
            cmd::DANCE_TOGGLE => {
                self.cfg.dance = !self.cfg.dance;
                if !self.cfg.dance && self.pet.activity == Activity::Dance {
                    self.pet.end_activity(&mut self.props, &mut self.mis);
                }
            }
            cmd::BEAMS => self.cfg.beams = !self.cfg.beams,
            _ => self.cfg.disco = (id - cmd::DISCO0) as u8,
        }
        self.save();
    }
}
