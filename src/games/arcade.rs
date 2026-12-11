use windows_sys::Win32::Foundation::RECT;
use windows_sys::Win32::Graphics::Gdi::HFONT;

use super::{fill, Blocks, GameKind, Shooter, COLS, GOAL_KILLS, GOAL_LINES, HANDOVER, ROWS};
use crate::rng::Rng;
use crate::win::{self, PetWindow, WinKind};

/// Levels of a solo run; a match is played on one of them.
pub const LEVELS: u32 = 5;
/// Seconds of a match against the bot or another player.
const MATCH_TIME: f32 = 120.0;
const COUNTDOWN: f32 = 3.0;
/// Seconds an invitation to a match waits for someone to join.
const WAIT_TIME: f32 = 30.0;
/// The other player is taken as gone after this long without news.
const RIVAL_LOST: f32 = 8.0;
const SEND_EVERY: f32 = 0.5;
/// Seconds the result stays on the screens before the cabinet goes.
const DONE_TIME: f32 = 2.5;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    Solo,
    Bot,
    Duel,
}

const MODES: [Mode; 3] = [Mode::Solo, Mode::Bot, Mode::Duel];

/// How a match ended for the user.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum End {
    Win,
    Lose,
    /// Closed with no result (nobody joined, the match was full).
    Quit,
}

/// Messages for the other player of a match, sent by the app over the room.
#[derive(Clone, PartialEq, Debug)]
pub enum Out {
    Invite { kind: GameKind, level: u32, seed: u64 },
    Score { to: u8, seed: u64, score: u32, done: bool },
    Quit { to: u8, seed: u64 },
    /// A badminton rally message for the other player (see `Badminton::court_msg`).
    Court { to: u8, seed: u64, text: String },
}

/// The other player of a match over the room.
pub struct Rival {
    pub id: u8,
    pub name: String,
    pub score: u32,
    pub done: bool,
    heard: f32,
}

enum Game {
    Blocks(Blocks),
    Shooter(Shooter),
}

impl Game {
    /// `endless`: no goal, it runs until the board is lost or the match time is up.
    fn new(kind: GameKind, level: u32, endless: bool, rng: &mut Rng) -> Game {
        match kind {
            GameKind::Shooter => Game::Shooter(Shooter::at_level(level, (!endless).then_some(GOAL_KILLS))),
            _ => Game::Blocks(Blocks::at_level(rng, level, (!endless).then_some(GOAL_LINES))),
        }
    }

    /// Plays as the bot of `level`: slower and sloppier on the first levels.
    fn as_bot(&mut self, level: u32) {
        let t = (level.clamp(1, LEVELS) - 1) as f32 / (LEVELS - 1) as f32;
        match self {
            Game::Blocks(b) => {
                b.ai_step = 0.45 - 0.33 * t;
                b.blunder = 0.3 * (1.0 - t);
            }
            Game::Shooter(s) => s.skill = 0.45 + 0.55 * t,
        }
    }

    fn update(&mut self, dt: f32, ai: bool, rng: &mut Rng) {
        match self {
            Game::Blocks(b) => b.update(dt, ai, rng),
            Game::Shooter(s) => s.update(dt, ai, rng),
        }
    }

    fn key(&mut self, vk: u16, down: bool, rng: &mut Rng) {
        match self {
            Game::Blocks(b) if down => b.key(vk, rng),
            Game::Shooter(s) => s.key(vk, down),
            _ => {}
        }
    }

    fn score(&self) -> u32 {
        match self {
            Game::Blocks(b) => b.score,
            Game::Shooter(s) => s.score,
        }
    }

    fn over(&self) -> Option<bool> {
        match self {
            Game::Blocks(b) => b.over,
            Game::Shooter(s) => s.over,
        }
    }

    /// Lines or kills so far, and the goal.
    fn progress(&self) -> (u32, Option<u32>) {
        match self {
            Game::Blocks(b) => (b.lines, b.goal),
            Game::Shooter(s) => (s.kills, s.goal),
        }
    }

    fn lives(&self) -> Option<u32> {
        match self {
            Game::Blocks(_) => None,
            Game::Shooter(s) => Some(s.lives),
        }
    }

    fn draw(&self, buf: &mut [u32], w: usize, h: usize, sx: i32, sy: i32, cell: i32) {
        match self {
            Game::Blocks(b) => b.draw(buf, w, h, sx, sy, cell),
            Game::Shooter(s) => s.draw(buf, w, h, sx, sy, cell),
        }
    }
}

enum Phase {
    /// Picking the mode and the level.
    Menu,
    /// Invitation sent, seconds left for someone to join.
    Wait(f32),
    /// Seconds left before the boards start.
    Count(f32),
    Play,
    /// Seconds shown, the text on the screens.
    Done(f32, String),
}

#[derive(Clone, Copy)]
enum Hit {
    Mode(usize),
    LevelDown,
    LevelUp,
}

/// Where the parts of the cabinet are, in window px.
struct Lay {
    w: i32,
    h: i32,
    side: i32,
    marquee: i32,
    /// Top of the score line, and of the screens.
    header: i32,
    top: i32,
    sw: i32,
    sh: i32,
    /// Left edge of each screen.
    screens: [i32; 2],
    two: bool,
    panel: i32,
    body: i32,
}

/// An arcade cabinet standing on the floor: the block puzzle or the plane shooter, alone through
/// the levels, against a bot side by side, or against another player of the room.
pub struct Arcade {
    kind: GameKind,
    win: PetWindow,
    k: f32,
    cell: i32,
    /// Title, text, small, big, menu.
    fonts: [HFONT; 5],
    area: RECT,
    /// Bottom center wanted on screen (the window is kept inside `area`).
    x: f32,
    y: f32,
    phase: Phase,
    sel: usize,
    level: u32,
    can_duel: bool,
    mode: Mode,
    me: Option<Game>,
    rng: Rng,
    bot: Option<(Game, Rng)>,
    rival: Option<Rival>,
    seed: u64,
    clock: f32,
    /// Score of the levels already cleared in a solo run.
    total: u32,
    /// Seconds since the user last pressed a game key (the pet plays on after `HANDOVER`).
    pub user_t: f32,
    out: Vec<Out>,
    end: Option<End>,
    reported: bool,
    send_t: f32,
    frame: u64,
    shown: u64,
    hits: Vec<(Hit, RECT)>,
}

impl Arcade {
    pub fn new(kind: GameKind, area: RECT, x: f32, y: f32, k: f32, can_duel: bool) -> Arcade {
        let win = PetWindow::create(WinKind::Menu);
        let fonts = [win::font((17.0 * k) as i32, true), win::font((13.0 * k) as i32, true), win::font((10.5 * k) as i32, false), win::font((44.0 * k) as i32, true), win::font((11.5 * k) as i32, true)];
        let mut a = Arcade {
            kind,
            win,
            k,
            cell: (11.0 * k).round() as i32,
            fonts,
            area,
            x,
            y,
            phase: Phase::Menu,
            sel: 0,
            level: 1,
            can_duel,
            mode: Mode::Solo,
            me: None,
            rng: Rng::new(),
            bot: None,
            rival: None,
            seed: 0,
            clock: MATCH_TIME,
            total: 0,
            user_t: 0.0,
            out: Vec::new(),
            end: None,
            reported: false,
            send_t: 0.0,
            frame: 0,
            shown: u64::MAX,
            hits: Vec::new(),
        };
        a.render();
        a.win.activate();
        a
    }

    /// Joins the match `seed` another player of the room (`rival`, named `name`) invited us to.
    #[allow(clippy::too_many_arguments)]
    pub fn joined(kind: GameKind, area: RECT, x: f32, y: f32, k: f32, level: u32, seed: u64, rival: u8, name: &str) -> Arcade {
        let mut a = Arcade::new(kind, area, x, y, k, true);
        a.level = level.clamp(1, LEVELS);
        a.mode = Mode::Duel;
        a.seed = seed;
        a.begin_boards();
        a.rival = Some(Rival { id: rival, name: name.to_string(), score: 0, done: false, heard: 0.0 });
        a.phase = Phase::Count(COUNTDOWN);
        a
    }

    pub fn hwnd(&self) -> usize {
        self.win.hwnd as usize
    }

    /// Center x and width of the cabinet as placed on screen.
    pub fn span(&self) -> (f32, f32) {
        let (w, _) = (self.win.w, self.win.h);
        let left = (self.x as i32 - w / 2).clamp(self.area.left, (self.area.right - w).max(self.area.left));
        (left as f32 + w as f32 / 2.0, w as f32)
    }

    /// The pet plays the solo board by itself when the user leaves it alone.
    pub fn pet_plays(&self) -> bool {
        self.mode == Mode::Solo && matches!(self.phase, Phase::Play) && self.user_t > HANDOVER
    }

    pub fn take_out(&mut self) -> Vec<Out> {
        std::mem::take(&mut self.out)
    }

    /// The message telling the other player we left, while a match is on.
    pub fn leaving(&self) -> Option<Out> {
        let r = self.rival.as_ref()?;
        (self.mode == Mode::Duel && matches!(self.phase, Phase::Count(_) | Phase::Play)).then_some(Out::Quit { to: r.id, seed: self.seed })
    }

    /// Someone accepted our invitation: true when they get the match (the first one does).
    pub fn rival_joined(&mut self, id: u8, name: &str, seed: u64) -> bool {
        if self.mode != Mode::Duel || seed != self.seed || self.rival.is_some() || !matches!(self.phase, Phase::Wait(_)) {
            return false;
        }
        self.rival = Some(Rival { id, name: name.to_string(), score: 0, done: false, heard: 0.0 });
        self.phase = Phase::Count(COUNTDOWN);
        true
    }

    pub fn rival_score(&mut self, id: u8, seed: u64, score: u32, done: bool) {
        if let Some(r) = self.rival.as_mut().filter(|r| r.id == id && seed == self.seed) {
            r.score = r.score.max(score);
            r.done |= done;
            r.heard = 0.0;
        }
    }

    pub fn rival_quit(&mut self, id: u8, seed: u64) {
        if self.rival.as_ref().is_some_and(|r| r.id == id) && seed == self.seed && matches!(self.phase, Phase::Count(_) | Phase::Play) {
            self.finish(End::Win, "Đối thủ đã rời trận".into());
        }
    }

    /// The match we joined was already full.
    pub fn refused(&mut self, seed: u64) {
        if seed == self.seed && self.mode == Mode::Duel {
            self.finish(End::Quit, "Trận đã đủ người".into());
        }
    }

    pub fn key(&mut self, vk: u16, down: bool, rng: &mut Rng) {
        if let Phase::Menu = self.phase {
            if !down {
                return;
            }
            match vk {
                0x26 | 0x57 => self.sel = (self.sel + MODES.len() - 1) % MODES.len(),
                0x28 | 0x53 => self.sel = (self.sel + 1) % MODES.len(),
                0x25 | 0x41 => self.level = (self.level - 1).max(1),
                0x27 | 0x44 => self.level = (self.level + 1).min(LEVELS),
                0x0D | 0x20 => self.start(MODES[self.sel], rng),
                _ => {}
            }
            return;
        }
        if !matches!(self.phase, Phase::Play) {
            return;
        }
        if matches!(vk, 0x20 | 0x25..=0x28 | 0x41 | 0x44 | 0x53 | 0x57) {
            self.user_t = 0.0;
        }
        if let Some(g) = &mut self.me {
            g.key(vk, down, &mut self.rng);
        }
    }

    /// A click at screen point `c`: picks a menu row or changes the level.
    pub fn click(&mut self, c: (f32, f32), rng: &mut Rng) {
        let (cx, _) = self.span();
        let left = cx - self.win.w as f32 / 2.0;
        let top = self.y - self.win.h as f32;
        let (x, y) = ((c.0 - left) as i32, (c.1 - top) as i32);
        let hit = self.hits.iter().find(|(_, r)| x >= r.left && x < r.right && y >= r.top && y < r.bottom).map(|h| h.0);
        match hit {
            Some(Hit::Mode(i)) => {
                self.sel = i;
                self.start(MODES[i], rng);
            }
            Some(Hit::LevelDown) => self.level = (self.level - 1).max(1),
            Some(Hit::LevelUp) => self.level = (self.level + 1).min(LEVELS),
            None => {}
        }
    }

    fn start(&mut self, mode: Mode, rng: &mut Rng) {
        if mode == Mode::Duel && !self.can_duel {
            return;
        }
        self.mode = mode;
        self.seed = rng.next_u64() >> 12;
        self.begin_boards();
        self.phase = if mode == Mode::Duel {
            self.out.push(Out::Invite { kind: self.kind, level: self.level, seed: self.seed });
            Phase::Wait(WAIT_TIME)
        } else {
            Phase::Count(COUNTDOWN)
        };
    }

    /// Fresh boards for the current mode and level, dealt from the match seed so both sides of
    /// a match get the same pieces and planes.
    fn begin_boards(&mut self) {
        let endless = self.mode != Mode::Solo;
        let mut rng = Rng::seeded(self.seed ^ self.level as u64);
        self.me = Some(Game::new(self.kind, self.level, endless, &mut rng));
        self.rng = rng;
        self.bot = (self.mode == Mode::Bot).then(|| {
            let mut rng = Rng::seeded(self.seed ^ self.level as u64);
            let mut g = Game::new(self.kind, self.level, true, &mut rng);
            g.as_bot(self.level);
            (g, rng)
        });
        self.clock = MATCH_TIME;
        self.user_t = 0.0;
    }

    fn finish(&mut self, end: End, text: String) {
        if let (Some(r), Some(g)) = (&self.rival, &self.me) {
            if self.mode == Mode::Duel {
                self.out.push(Out::Score { to: r.id, seed: self.seed, score: g.score(), done: true });
            }
        }
        self.end = Some(end);
        self.phase = Phase::Done(0.0, text);
    }

    fn my_score(&self) -> u32 {
        self.total + self.me.as_ref().map_or(0, |g| g.score())
    }

    /// Runs the boards; returns how it ended, once, when the result is up.
    pub fn update(&mut self, dt: f32) -> Option<End> {
        self.frame += 1;
        match &mut self.phase {
            Phase::Menu => {}
            Phase::Wait(t) => {
                *t -= dt;
                if *t <= 0.0 {
                    self.finish(End::Quit, "Chưa ai vào trận".into());
                }
            }
            Phase::Count(t) => {
                *t -= dt;
                if *t <= 0.0 {
                    self.phase = Phase::Play;
                }
            }
            Phase::Play => self.play(dt),
            Phase::Done(t, _) => {
                *t += dt;
                if *t >= DONE_TIME && !self.reported {
                    self.reported = true;
                    return self.end;
                }
            }
        }
        None
    }

    fn play(&mut self, dt: f32) {
        self.user_t += dt;
        let ai = self.pet_plays();
        if let Some(g) = &mut self.me {
            if g.over().is_none() {
                g.update(dt, ai, &mut self.rng);
            }
        }
        if let Some((g, rng)) = &mut self.bot {
            if g.over().is_none() {
                g.update(dt, true, rng);
            }
        }
        if self.mode != Mode::Solo {
            self.clock -= dt;
        }
        let mine = self.my_score();
        let my_over = self.me.as_ref().and_then(|g| g.over());
        match self.mode {
            Mode::Solo => match my_over {
                Some(true) if self.level < LEVELS => {
                    self.total = mine;
                    self.level += 1;
                    let endless = false;
                    let mut rng = Rng::seeded(self.seed ^ self.level as u64);
                    self.me = Some(Game::new(self.kind, self.level, endless, &mut rng));
                    self.rng = rng;
                    self.phase = Phase::Count(2.0);
                }
                Some(true) => self.finish(End::Win, format!("Qua hết {LEVELS} bàn!")),
                Some(false) => self.finish(End::Lose, format!("Thua ở bàn {}", self.level)),
                None => {}
            },
            Mode::Bot => {
                let (theirs, bot_over) = self.bot.as_ref().map_or((0, true), |(g, _)| (g.score(), g.over().is_some()));
                if self.clock <= 0.0 || (my_over.is_some() && bot_over) {
                    self.decide(mine, theirs);
                }
            }
            Mode::Duel => {
                self.send_t -= dt;
                let Some(r) = &mut self.rival else { return };
                r.heard += dt;
                let (id, theirs, their_done, lost) = (r.id, r.score, r.done, r.heard > RIVAL_LOST);
                if self.send_t <= 0.0 {
                    self.send_t = SEND_EVERY;
                    self.out.push(Out::Score { to: id, seed: self.seed, score: mine, done: my_over.is_some() });
                }
                if lost {
                    self.finish(End::Win, "Đối thủ đã rời trận".into());
                } else if self.clock <= 0.0 || (my_over.is_some() && their_done) {
                    self.decide(mine, theirs);
                }
            }
        }
    }

    fn decide(&mut self, mine: u32, theirs: u32) {
        match mine.cmp(&theirs) {
            std::cmp::Ordering::Greater => self.finish(End::Win, "Bạn thắng!".into()),
            std::cmp::Ordering::Less => self.finish(End::Lose, "Bạn thua rồi".into()),
            std::cmp::Ordering::Equal => self.finish(End::Win, "Hòa nhau!".into()),
        }
    }

    fn two_screens(&self) -> bool {
        self.mode != Mode::Solo && !matches!(self.phase, Phase::Menu)
    }

    fn lay(&self) -> Lay {
        let (k, cell) = (self.k, self.cell);
        let two = self.two_screens();
        let (sw, sh) = (COLS as i32 * cell, ROWS as i32 * cell);
        let gap = (14.0 * k) as i32;
        let side = (20.0 * k) as i32;
        let screens_w = if two { sw * 2 + gap } else { sw };
        let w = screens_w + side * 2;
        let marquee = (40.0 * k) as i32;
        let header = marquee + (6.0 * k) as i32;
        let top = header + (22.0 * k) as i32;
        let panel = top + sh + (10.0 * k) as i32;
        let body = panel + (36.0 * k) as i32;
        let h = body + (64.0 * k) as i32;
        Lay { w, h, side, marquee, header, top, sw, sh, screens: [side, side + sw + gap], two, panel, body }
    }

    fn state_key(&self) -> u64 {
        let phase = match &self.phase {
            Phase::Menu => 1 + (self.sel as u64) * 8 + (self.level as u64) * 64 + (self.frame / 20) * 1024,
            Phase::Wait(t) => 2 + (*t as u64) * 8 + (self.frame / 20) * 1024,
            _ => self.frame << 2,
        };
        phase ^ (self.win.w as u64) << 48
    }

    pub fn render(&mut self) {
        let lay = self.lay();
        if self.win.w != lay.w || self.win.h != lay.h {
            self.win.resize(lay.w, lay.h);
            self.shown = u64::MAX;
        }
        let key = self.state_key();
        let (cx, _) = self.span();
        let (x, y) = ((cx - lay.w as f32 / 2.0) as i32, (self.y - lay.h as f32) as i32);
        if key == self.shown {
            self.win.move_to(x, y);
            return;
        }
        self.shown = key;
        // Font, text, box, color; fonts 0 and 3 and the `CENTER` flag are centered in the box.
        let mut texts: Vec<(usize, String, RECT, u32)> = Vec::new();
        const CENTER: usize = 16;
        self.hits.clear();
        let (w, h) = (lay.w as usize, lay.h as usize);
        let k = self.k;
        let blink = (self.frame / 20) % 2 == 0;
        let title = match self.kind {
            GameKind::Shooter => "BẮN MÁY BAY",
            _ => "XẾP HÌNH",
        };
        let buf = self.win.buffer();
        buf.fill(0);
        draw_cabinet(buf, w, h, &lay, k, blink);
        texts.push((0, title.into(), RECT { left: 0, top: (9.0 * k) as i32, right: lay.w, bottom: lay.marquee }, 0xFFD166));
        let sc = |i: usize| RECT { left: lay.screens[i], top: lay.top, right: lay.screens[i] + lay.sw, bottom: lay.top + lay.sh };
        let head = |i: usize| RECT { left: lay.screens[i], top: lay.header, right: lay.screens[i] + lay.sw, bottom: lay.top - 2 };
        match &self.phase {
            Phase::Menu => {
                let r = sc(0);
                let row_h = (30.0 * k) as i32;
                let pad = (8.0 * k) as i32;
                let mut yy = r.top + (34.0 * k) as i32;
                texts.push((1, "Chọn cách chơi".into(), RECT { top: r.top + pad, bottom: r.top + pad + row_h, ..r }, 0x9AD8FF));
                let names = ["Chơi một mình", "Đấu với bot", "Đấu 2 người"];
                for (i, name) in names.iter().enumerate() {
                    let enabled = MODES[i] != Mode::Duel || self.can_duel;
                    let row = RECT { left: r.left + pad, top: yy, right: r.right - pad, bottom: yy + row_h - (4.0 * k) as i32 };
                    if i == self.sel {
                        fill(buf, w, h, row.left, row.top, row.right - row.left, row.bottom - row.top, 0xFF3E_2A6B);
                        fill(buf, w, h, row.left, row.top, (3.0 * k) as i32, row.bottom - row.top, 0xFFFF_4FD8);
                    }
                    let color = if !enabled { 0x6B6377 } else if i == self.sel { 0xFFFFFF } else { 0xC9C2D6 };
                    texts.push((4, (*name).into(), RECT { left: row.left + (8.0 * k) as i32, top: row.top + (6.0 * k) as i32, ..row }, color));
                    self.hits.push((Hit::Mode(i), row));
                    yy += row_h;
                }
                if !self.can_duel {
                    texts.push((2, "Vào phòng LAN để đấu 2 người".into(), RECT { left: r.left + pad, top: yy - (4.0 * k) as i32, right: r.right - pad, bottom: yy + row_h }, 0x8A8496));
                }
                yy += (22.0 * k) as i32;
                let lv = RECT { left: r.left + pad, top: yy, right: r.right - pad, bottom: yy + row_h };
                let arrow = (lv.bottom - lv.top).min((28.0 * k) as i32);
                fill(buf, w, h, lv.left, lv.top, arrow, arrow, 0xFF3E_2A6B);
                fill(buf, w, h, lv.right - arrow, lv.top, arrow, arrow, 0xFF3E_2A6B);
                let ty = lv.top + (5.0 * k) as i32;
                texts.push((1 | CENTER, "<".into(), RECT { left: lv.left, top: ty, right: lv.left + arrow, bottom: lv.bottom }, 0xFFD166));
                texts.push((1 | CENTER, ">".into(), RECT { left: lv.right - arrow, top: ty, right: lv.right, bottom: lv.bottom }, 0xFFD166));
                texts.push((1 | CENTER, format!("Bàn {}", self.level), RECT { left: lv.left + arrow, top: ty, right: lv.right - arrow, bottom: lv.bottom }, 0xFFD166));
                self.hits.push((Hit::LevelDown, RECT { right: lv.left + arrow, ..lv }));
                self.hits.push((Hit::LevelUp, RECT { left: lv.right - arrow, ..lv }));
                texts.push((2, "Lên, xuống: chọn\nTrái, phải: đổi bàn\nEnter: chơi. Esc: thoát".into(), RECT { left: r.left + pad, top: lv.bottom + (6.0 * k) as i32, right: r.right - pad, bottom: r.bottom }, 0x8A8496));
            }
            phase => {
                let mine = self.total + self.me.as_ref().map_or(0, |g| g.score());
                if let Some(g) = &self.me {
                    g.draw(buf, w, h, lay.screens[0], lay.top, self.cell);
                    if let Some(l) = g.lives() {
                        let ps = (2.0 * k).round().max(1.0) as i32;
                        for i in 0..l as i32 {
                            fill(buf, w, h, lay.screens[0] + lay.sw - (i + 1) * 5 * ps, lay.top + 2 * ps, 3 * ps, 3 * ps, 0xFFFF_4D6D);
                        }
                    }
                }
                let me_label = if self.mode == Mode::Solo { format!("Bàn {}   {} điểm", self.level, mine) } else { format!("Bạn: {mine}") };
                texts.push((1, me_label, head(0), 0xFFFFFF));
                if self.mode == Mode::Solo {
                    if let Some((n, Some(goal))) = self.me.as_ref().map(|g| g.progress()) {
                        let r = head(0);
                        let bw = r.right - r.left;
                        let bar_y = r.bottom - (4.0 * k) as i32;
                        fill(buf, w, h, r.left, bar_y, bw, (3.0 * k) as i32, 0xFF20_2030);
                        fill(buf, w, h, r.left, bar_y, bw * n.min(goal) as i32 / goal as i32, (3.0 * k) as i32, 0xFF7C_E38B);
                    }
                }
                if lay.two {
                    let (label, color) = match self.mode {
                        Mode::Bot => (format!("Bot: {}", self.bot.as_ref().map_or(0, |(g, _)| g.score())), 0xFF8FAB),
                        _ => (format!("{}: {}", self.rival.as_ref().map_or("Đối thủ", |r| r.name.as_str()), self.rival.as_ref().map_or(0, |r| r.score)), 0x9AD8FF),
                    };
                    texts.push((1, label, head(1), color));
                    match (&self.bot, &self.rival) {
                        (Some((g, _)), _) => g.draw(buf, w, h, lay.screens[1], lay.top, self.cell),
                        (None, Some(r)) => {
                            let s = sc(1);
                            texts.push((2, if r.done { "Đã xong".into() } else { "Đang chơi trên máy bên kia".into() }, RECT { top: s.top + (40.0 * k) as i32, ..s }, 0x8A8496));
                            texts.push((3, r.score.to_string(), RECT { top: s.top + (80.0 * k) as i32, ..s }, 0x9AD8FF));
                        }
                        _ => {}
                    }
                    if matches!(phase, Phase::Play) {
                        let secs = self.clock.max(0.0).ceil() as u32;
                        // The clock on the control panel, between the two players.
                        let mid = (lay.screens[0] + lay.sw + lay.screens[1]) / 2;
                        let (bx, by, bw, bh) = (mid - (24.0 * k) as i32, lay.panel + (8.0 * k) as i32, (48.0 * k) as i32, (20.0 * k) as i32);
                        fill(buf, w, h, bx, by, bw, bh, 0xFF10_1820);
                        texts.push((1 | CENTER, format!("{}:{:02}", secs / 60, secs % 60), RECT { left: bx, top: by + (2.0 * k) as i32, right: bx + bw, bottom: by + bh }, 0xFFD166));
                    }
                }
                let all = RECT { left: lay.screens[0], top: lay.top, right: if lay.two { lay.screens[1] + lay.sw } else { lay.screens[0] + lay.sw }, bottom: lay.top + lay.sh };
                let mid = RECT { top: all.top + lay.sh / 3, ..all };
                match phase {
                    Phase::Wait(t) => {
                        fill(buf, w, h, all.left, mid.top - (6.0 * k) as i32, all.right - all.left, (70.0 * k) as i32, 0xE010_1820);
                        texts.push((1, "Đang chờ người chơi vào trận".into(), RECT { left: all.left + (6.0 * k) as i32, ..mid }, 0xFFFFFF));
                        texts.push((2, format!("Còn {} giây. Esc để thôi.", t.ceil() as u32), RECT { left: all.left + (6.0 * k) as i32, top: mid.top + (28.0 * k) as i32, ..mid }, 0x9AD8FF));
                    }
                    Phase::Count(t) => {
                        let n = t.ceil().max(1.0) as u32;
                        if self.mode == Mode::Solo {
                            texts.push((1, format!("Bàn {}", self.level), RECT { top: mid.top - (34.0 * k) as i32, ..all }, 0xFFD166));
                        }
                        texts.push((3, n.to_string(), mid, 0xFFFFFF));
                    }
                    Phase::Done(_, text) => {
                        fill(buf, w, h, all.left, mid.top - (6.0 * k) as i32, all.right - all.left, (60.0 * k) as i32, 0xE010_1820);
                        texts.push((0, text.clone(), mid, 0xFFD166));
                    }
                    _ => {}
                }
            }
        }
        let dc = self.win.dc();
        for (f, text, r, color) in &texts {
            let centered = f & CENTER != 0 || matches!(f, 0 | 3);
            let f = &(f & !CENTER);
            let r = if centered {
                let (tw, _) = win::measure_text(dc, self.fonts[*f], text, 4000);
                let cx = (r.left + r.right) / 2;
                RECT { left: cx - tw / 2, right: cx + tw / 2 + 2, ..*r }
            } else {
                *r
            };
            win::draw_text(dc, self.fonts[*f], text, r, *color);
        }
        // GDI leaves the alpha of the text it draws at 0: the cabinet behind it is opaque.
        let buf = self.win.buffer();
        for (_, _, r, _) in &texts {
            for yy in r.top.max(0)..r.bottom.min(lay.h) {
                for xx in r.left.max(0)..r.right.min(lay.w) {
                    buf[(yy * lay.w + xx) as usize] |= 0xFF00_0000;
                }
            }
        }
        self.win.present(x, y);
    }
}

impl Drop for Arcade {
    fn drop(&mut self) {
        for f in self.fonts {
            win::delete_font(f);
        }
    }
}

fn disc(buf: &mut [u32], w: usize, h: usize, cx: i32, cy: i32, r: i32, c: u32) {
    for y in -r..=r {
        for x in -r..=r {
            if x * x + y * y <= r * r {
                let (px, py) = (cx + x, cy + y);
                if px >= 0 && py >= 0 && (px as usize) < w && (py as usize) < h {
                    buf[py as usize * w + px as usize] = c;
                }
            }
        }
    }
}

/// The cabinet: lit sign, bezel round the screens, control panel with sticks and buttons, coin door.
fn draw_cabinet(buf: &mut [u32], w: usize, h: usize, l: &Lay, k: f32, blink: bool) {
    let u = |v: f32| (v * k).round() as i32;
    let (cw, ch) = (l.w, l.h);
    const WOOD: u32 = 0xFF2D_1B4E;
    const DARK: u32 = 0xFF1A_1030;
    const NEON: u32 = 0xFFFF_4FD8;
    const CYAN: u32 = 0xFF5A_E0E6;
    // Body and side trims.
    fill(buf, w, h, 0, 0, cw, ch, WOOD);
    fill(buf, w, h, 0, 0, u(4.0), ch, NEON);
    fill(buf, w, h, cw - u(4.0), 0, u(4.0), ch, NEON);
    fill(buf, w, h, u(4.0), 0, u(2.0), ch, DARK);
    fill(buf, w, h, cw - u(6.0), 0, u(2.0), ch, DARK);
    // Lit sign with a row of bulbs.
    fill(buf, w, h, u(8.0), u(4.0), cw - u(16.0), l.marquee - u(6.0), DARK);
    fill(buf, w, h, u(8.0), l.marquee - u(4.0), cw - u(16.0), u(2.0), CYAN);
    let n = ((cw - u(24.0)) / u(12.0)).max(1);
    for i in 0..n {
        let on = (i % 2 == 0) == blink;
        let c = if on { 0xFFFF_D166 } else { 0xFF6B_4A2A };
        disc(buf, w, h, u(14.0) + i * u(12.0), u(7.0), u(1.6), c);
    }
    // Bezel round the screens.
    let screens_right = if l.two { l.screens[1] + l.sw } else { l.screens[0] + l.sw };
    fill(buf, w, h, l.side - u(6.0), l.header - u(2.0), screens_right - l.side + u(12.0), l.top + l.sh - l.header + u(8.0), 0xFF0B_0B12);
    let screens = if l.two { 2 } else { 1 };
    for s in &l.screens[..screens] {
        fill(buf, w, h, *s, l.top, l.sw, l.sh, 0xFF10_1820);
    }
    // Control panel: a lip and one stick and two buttons per player.
    fill(buf, w, h, u(6.0), l.panel, cw - u(12.0), l.body - l.panel, 0xFF3E_2A6B);
    fill(buf, w, h, u(6.0), l.body - u(6.0), cw - u(12.0), u(6.0), 0xFF24_163F);
    for (i, s) in l.screens[..screens].iter().enumerate() {
        let mid = s + l.sw / 2;
        let cy = l.panel + (l.body - l.panel) / 2 - u(2.0);
        let stick = mid - u(26.0);
        fill(buf, w, h, stick - u(1.0), cy - u(8.0), u(3.0), u(10.0), 0xFF20_2030);
        disc(buf, w, h, stick, cy - u(9.0), u(5.0), if i == 0 { 0xFFFF_4D6D } else { 0xFF5A_A9E6 });
        disc(buf, w, h, stick - u(1.5), cy - u(10.5), u(1.5), 0xFFFF_C2CC);
        disc(buf, w, h, mid + u(8.0), cy, u(5.0), 0xFFFF_D166);
        disc(buf, w, h, mid + u(24.0), cy - u(3.0), u(5.0), CYAN);
    }
    // Coin door and kick plate.
    let door_w = u(56.0).min(cw - u(20.0));
    let dx = (cw - door_w) / 2;
    fill(buf, w, h, dx, l.body + u(10.0), door_w, ch - l.body - u(26.0), DARK);
    for i in 0..2 {
        let sx = dx + door_w / 4 + i * door_w / 2 - u(4.0);
        fill(buf, w, h, sx, l.body + u(18.0), u(8.0), u(12.0), 0xFF24_163F);
        fill(buf, w, h, sx + u(3.0), l.body + u(20.0), u(2.0), u(8.0), 0xFFFF_A94D);
    }
    fill(buf, w, h, 0, ch - u(10.0), cw, u(10.0), 0xFF12_0A22);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn area() -> RECT {
        RECT { left: 0, top: 0, right: 1920, bottom: 1040 }
    }

    /// Runs until the cabinet reports how it ended (or `secs` pass).
    fn run(a: &mut Arcade, secs: f32) -> Option<End> {
        let mut t = 0.0;
        while t < secs {
            if let Some(e) = a.update(1.0 / 60.0) {
                return Some(e);
            }
            t += 1.0 / 60.0;
        }
        None
    }

    #[test]
    fn a_match_against_the_bot_ends_with_a_result_when_the_time_is_up() {
        for kind in [GameKind::Blocks, GameKind::Shooter] {
            let mut a = Arcade::new(kind, area(), 900.0, 1040.0, 1.0, false);
            a.level = 3;
            a.start(Mode::Bot, &mut Rng::new());
            assert!(a.two_screens());
            // Nobody presses a key: the user's board just falls, the bot plays.
            let end = run(&mut a, MATCH_TIME + COUNTDOWN + DONE_TIME + 1.0);
            assert!(matches!(end, Some(End::Win | End::Lose)), "{kind:?}: {end:?}");
            assert!(a.bot.as_ref().is_some_and(|(g, _)| g.score() > 0), "the bot scores");
        }
    }

    #[test]
    fn a_solo_run_moves_up_the_levels_while_the_pet_plays() {
        let mut a = Arcade::new(GameKind::Blocks, area(), 900.0, 1040.0, 1.0, false);
        a.start(Mode::Solo, &mut Rng::new());
        a.user_t = 99.0;
        run(&mut a, 240.0);
        assert!(a.level >= 2, "level {}", a.level);
        assert!(a.my_score() > 0);
    }

    #[test]
    fn a_duel_waits_for_a_player_and_counts_their_score() {
        let mut a = Arcade::new(GameKind::Shooter, area(), 900.0, 1040.0, 1.0, true);
        a.start(Mode::Duel, &mut Rng::new());
        let seed = a.seed;
        assert!(matches!(a.take_out().as_slice(), [Out::Invite { kind: GameKind::Shooter, level: 1, .. }]));
        assert!(!a.rival_joined(5, "Lan", seed + 1), "another match");
        assert!(a.rival_joined(5, "Lan", seed));
        assert!(!a.rival_joined(6, "Minh", seed), "only one rival");
        run(&mut a, COUNTDOWN + 2.0);
        assert!(a.take_out().iter().any(|o| matches!(o, Out::Score { to: 5, .. })), "sends its score");
        // The other side keeps sending its score; it lost its board with a high one.
        let mut end = None;
        for _ in 0..(MATCH_TIME + DONE_TIME) as u32 + 2 {
            a.rival_score(5, seed, 999_999, true);
            end = end.or(run(&mut a, 1.0));
        }
        assert_eq!(end, Some(End::Lose));
    }

    #[test]
    fn the_other_player_going_quiet_wins_the_match() {
        let mut a = Arcade::joined(GameKind::Blocks, area(), 900.0, 1040.0, 1.0, 2, 77, 3, "Lan");
        let end = run(&mut a, COUNTDOWN + RIVAL_LOST + DONE_TIME + 1.0);
        assert_eq!(end, Some(End::Win));
    }

    fn save(a: &mut Arcade, path: String) {
        a.render();
        let (w, h) = (a.win.w as u32, a.win.h as u32);
        let buf = a.win.buffer().to_vec();
        let mut img = image::RgbaImage::from_pixel(w, h, image::Rgba([60, 70, 90, 255]));
        for (i, c) in buf.iter().enumerate() {
            let al = (c >> 24) as f32 / 255.0;
            let bg = img.get_pixel(i as u32 % w, i as u32 / w).0;
            let mix = |s: u32, b: u8| (((c >> s) & 0xFF) as f32 + b as f32 * (1.0 - al)) as u8;
            img.put_pixel(i as u32 % w, i as u32 / w, image::Rgba([mix(16, bg[0]), mix(8, bg[1]), mix(0, bg[2]), 255]));
        }
        img.save(path).unwrap();
    }

    /// Pictures of the cabinet: `MPETS_PREVIEW=dir cargo test arcade_preview -- --ignored`
    #[test]
    #[ignore]
    fn arcade_preview() {
        let dir = std::env::var("MPETS_PREVIEW").expect("MPETS_PREVIEW");
        let mut a = Arcade::new(GameKind::Blocks, area(), 900.0, 1040.0, 1.25, false);
        save(&mut a, format!("{dir}/arcade_menu.png"));
        a.start(Mode::Solo, &mut Rng::new());
        a.user_t = 99.0;
        run(&mut a, 30.0);
        save(&mut a, format!("{dir}/arcade_solo.png"));
        let mut b = Arcade::new(GameKind::Shooter, area(), 900.0, 1040.0, 1.25, false);
        b.level = 4;
        b.start(Mode::Bot, &mut Rng::new());
        run(&mut b, 15.0);
        save(&mut b, format!("{dir}/arcade_bot.png"));
    }
}
