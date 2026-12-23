use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use crate::talk::fold;

#[cfg(target_os = "macos")]
mod coreaudio;
#[cfg(windows)]
mod wasapi;
#[cfg(target_os = "macos")]
use coreaudio::listen;
#[cfg(windows)]
use wasapi::listen;

/// What the music playing on the computer makes the pet do.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Groove {
    /// Slow or sad songs without a beat: the pet sways and hums along.
    Calm,
    /// A steady mid-tempo beat: it bobs its head and sways on its feet.
    Sway,
    /// Fast music with strong drums: it dances.
    Dance,
    /// Four-on-the-floor house: it dances, and the disco ball comes down.
    House,
}

impl Groove {
    pub fn name(self) -> &'static str {
        match self {
            Groove::Calm => "Nhạc nhẹ, nhạc buồn",
            Groove::Sway => "Nhạc vừa phải",
            Groove::Dance => "Nhạc sôi động",
            Groove::House => "Nhạc house",
        }
    }
}

/// The music as the pet hears it right now.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Beat {
    pub groove: Groove,
    /// Seconds per beat.
    pub period: f32,
    /// Position inside the current beat, 0 right on it.
    pub phase: f32,
    /// How loud and busy it is, 0..1.
    pub energy: f32,
}

/// Analysis frames per second.
const FPS: f32 = 50.0;
/// Frames of history kept: 10 seconds.
const KEEP: usize = 500;
/// Frames looked at for tempo and style: 8 seconds, and the 6 seconds of steady sound needed first.
const LOOK: usize = 400;
const STEADY: usize = 300;
/// Quieter frames than this count as silence (about -52 dBFS).
const QUIET: f32 = 0.0025;

/// What the listening thread found last.
#[derive(Clone, Default)]
struct Reading {
    groove: Option<Groove>,
    period: f32,
    beat_at: Option<Instant>,
    energy: f32,
}

struct Worker {
    stop: Arc<AtomicBool>,
    hush: Arc<AtomicBool>,
    out: Arc<Mutex<Reading>>,
    thread: Option<JoinHandle<()>>,
}

impl Drop for Worker {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

/// Listens to what the computer plays (never the microphone) on a thread of its own and tells
/// what kind of music it is and where the beat falls.
pub struct Music {
    worker: Option<Worker>,
}

impl Music {
    pub fn new() -> Music {
        Music { worker: None }
    }

    /// Starts or stops listening.
    pub fn set_on(&mut self, on: bool) {
        if on == self.worker.is_some() {
            return;
        }
        if !on {
            self.worker = None;
            return;
        }
        let stop = Arc::new(AtomicBool::new(false));
        let hush = Arc::new(AtomicBool::new(false));
        let out = Arc::new(Mutex::new(Reading::default()));
        let (s, h, o) = (stop.clone(), hush.clone(), out.clone());
        let thread = std::thread::Builder::new().name("music".into()).spawn(move || listen(&s, &h, &o)).ok();
        self.worker = Some(Worker { stop, hush, out, thread });
    }

    /// The app is playing a long sound of its own (snoring, purring, the sea): it must not be
    /// taken for music starting.
    pub fn hush(&self, on: bool) {
        if let Some(w) = &self.worker {
            w.hush.store(on, Ordering::Relaxed);
        }
    }

    pub fn beat(&self) -> Option<Beat> {
        let r = self.worker.as_ref()?.out.lock().ok()?.clone();
        let groove = r.groove?;
        let phase = r.beat_at.map_or(0.0, |at| (at.elapsed().as_secs_f32() / r.period).fract());
        Some(Beat { groove, period: r.period, phase, energy: r.energy })
    }
}

/// Turns the analyzer's judgements, twice a second, into what the pet shows: a style has to win
/// most of the last few votes before the pet changes what it does.
struct Votes {
    votes: VecDeque<Option<Groove>>,
    hint: Option<Groove>,
    judge_t: Instant,
    title_t: Instant,
}

impl Votes {
    fn new() -> Votes {
        Votes { votes: VecDeque::new(), hint: None, judge_t: Instant::now(), title_t: Instant::now() - Duration::from_secs(10) }
    }

    /// Judges `ana` when it is time and publishes the result in `out`. `title` names the style
    /// the playing song's title hints at; it is asked only now and then, while music plays.
    fn tick(&mut self, ana: &Analyzer, now: Instant, out: &Mutex<Reading>, hush: &AtomicBool, title: impl FnOnce() -> Option<Groove>) {
        if now - self.judge_t < Duration::from_millis(500) {
            return;
        }
        self.judge_t = now;
        let j = ana.judge();
        if j.is_some() && self.title_t.elapsed() > Duration::from_secs(4) {
            self.title_t = Instant::now();
            self.hint = title();
        }
        let votes = &mut self.votes;
        let mut r = out.lock().map(|r| r.clone()).unwrap_or_default();
        match j {
            None => {
                votes.clear();
                r.groove = None;
            }
            Some(j) => {
                let g = j.groove.map(|g| blend(g, self.hint, j.bpm));
                votes.push_back(g);
                if votes.len() > 6 {
                    votes.pop_front();
                }
                let count = |g: Option<Groove>| votes.iter().filter(|v| **v == g).count();
                let best = votes.iter().copied().max_by_key(|g| count(*g)).flatten();
                let need = if r.groove.is_some() { 4 } else { 3 };
                if count(best) >= need && !(r.groove.is_none() && hush.load(Ordering::Relaxed)) {
                    r.groove = best;
                }
                if votes.len() >= 4 && votes.iter().rev().take(4).all(|v| v.is_none()) {
                    r.groove = None;
                }
                r.period = j.period / FPS;
                r.beat_at = Some(now - Duration::from_secs_f32(j.ago / FPS));
                r.energy = j.energy;
            }
        }
        if let Ok(mut o) = out.lock() {
            *o = r;
        }
    }
}

/// The style the sound suggests, nudged by what the song's title says.
fn blend(audio: Groove, hint: Option<Groove>, bpm: f32) -> Groove {
    match (audio, hint) {
        (Groove::Sway | Groove::Dance | Groove::House, Some(Groove::House)) => Groove::House,
        (Groove::Sway, Some(Groove::Dance)) => Groove::Dance,
        (Groove::Sway, Some(Groove::Calm)) => Groove::Calm,
        (Groove::Dance, Some(Groove::Calm)) if bpm < 100.0 => Groove::Calm,
        (a, _) => a,
    }
}

/// Tempo, beat and style worked out from the last seconds of sound.
#[derive(Clone, Copy, Debug)]
struct Judged {
    /// None while it does not sound like music (talk, a video call).
    groove: Option<Groove>,
    bpm: f32,
    /// Frames per beat, and frames since the last beat.
    period: f32,
    ago: f32,
    energy: f32,
    /// How regular the beat is (-1..1), and how sharply sounds start: shown when a test fails.
    #[allow(dead_code)]
    strength: f32,
    #[allow(dead_code)]
    punch: f32,
}

/// Turns samples into band energies, FPS times a second.
struct Analyzer {
    rate: u32,
    hop: usize,
    n: usize,
    /// Loudest sample since it was last taken.
    peak: f32,
    /// Fed with the output's level meter: loudness only, no bands.
    metered: bool,
    acc: [f32; 3],
    lo: f32,
    mid: f32,
    k_lo: f32,
    k_mid: f32,
    full: VecDeque<f32>,
    low: VecDeque<f32>,
    high: VecDeque<f32>,
}

impl Analyzer {
    fn new(rate: u32) -> Analyzer {
        let k = |hz: f32| 1.0 - (-std::f32::consts::TAU * hz / rate as f32).exp();
        Analyzer {
            rate,
            hop: (rate as f32 / FPS) as usize,
            n: 0,
            peak: 0.0,
            metered: false,
            acc: [0.0; 3],
            lo: 0.0,
            mid: 0.0,
            k_lo: k(150.0),
            k_mid: k(3000.0),
            full: VecDeque::with_capacity(KEEP),
            low: VecDeque::with_capacity(KEEP),
            high: VecDeque::with_capacity(KEEP),
        }
    }

    /// One mono sample, -1..1.
    fn push(&mut self, x: f32) {
        self.peak = self.peak.max(x.abs());
        // Kick drums live under 150 Hz, hi-hats over 3 kHz.
        self.lo += self.k_lo * (x - self.lo);
        self.mid += self.k_mid * (x - self.mid);
        let hi = x - self.mid;
        self.acc[0] += x * x;
        self.acc[1] += self.lo * self.lo;
        self.acc[2] += hi * hi;
        self.n += 1;
        if self.n >= self.hop {
            let n = self.n as f32;
            let [f, l, h] = self.acc.map(|a| (a / n).sqrt());
            self.frame(f, l, h);
            self.n = 0;
            self.acc = [0.0; 3];
        }
    }

    fn frame(&mut self, f: f32, l: f32, h: f32) {
        for (q, v) in [(&mut self.full, f), (&mut self.low, l), (&mut self.high, h)] {
            if q.len() >= KEEP {
                q.pop_front();
            }
            q.push_back(v);
        }
    }

    /// `frames` frames at meter level `level`.
    #[cfg_attr(not(windows), allow(dead_code))]
    fn silence_or(&mut self, level: f32, frames: usize) {
        for _ in 0..frames.min(KEEP) {
            self.frame(level, level, 0.0);
        }
    }

    fn silence(&mut self, frames: usize) {
        for _ in 0..frames.min(KEEP) {
            self.frame(0.0, 0.0, 0.0);
        }
        self.lo = 0.0;
        self.mid = 0.0;
    }

    fn judge(&self) -> Option<Judged> {
        let n = self.full.len();
        if n < STEADY {
            return None;
        }
        let take = |q: &VecDeque<f32>| q.iter().skip(n - n.min(LOOK)).copied().collect::<Vec<f32>>();
        judge(&take(&self.full), &take(&self.low), &take(&self.high), self.metered)
    }
}

/// Positive jumps in loudness from frame to frame: where notes and drum hits start.
fn flux(v: &[f32]) -> Vec<f32> {
    let ln = |e: f32| (e + 1e-4).ln();
    (1..v.len()).map(|i| (ln(v[i]) - ln(v[i - 1])).max(0.0)).collect()
}

/// How well `o` lines up with itself `lag` frames later, -1..1.
fn self_match(d: &[f32], lag: usize, e0: f32) -> f32 {
    let m = d.len();
    let s: f32 = (lag..m).map(|i| d[i] * d[i - lag]).sum();
    s / e0 * m as f32 / (m - lag) as f32
}

/// Sum of `o` on a grid of beats `period` apart, the newest `ago` frames back.
fn on_grid(o: &[f32], period: f32, ago: f32) -> f32 {
    let last = o.len() as f32 - 1.0 - ago;
    let mut s = 0.0;
    let mut j = 0.0;
    while last - j * period >= 0.0 {
        s += o[(last - j * period).round() as usize];
        j += 1.0;
    }
    s / j.max(1.0)
}

/// Judges `LOOK` frames of band energies: is it music, how fast, which style.
fn judge(full: &[f32], low: &[f32], high: &[f32], metered: bool) -> Option<Judged> {
    let n = full.len();
    let on = |v: &[f32]| v.iter().filter(|e| **e > QUIET).count() as f32 / v.len() as f32;
    // Paused, or not yet six seconds of steady sound.
    if on(&full[n - 75..]) < 0.4 || on(&full[n - STEADY..]) < 0.85 {
        return None;
    }
    let energy = (20.0 * (full.iter().sum::<f32>() / n as f32).max(1e-6).log10() + 45.0) / 35.0;
    let energy = energy.clamp(0.0, 1.0);
    // Talk stops between words and sentences; music keeps sounding.
    let mut sorted = full[n - STEADY..].to_vec();
    sorted.sort_by(|a, b| a.total_cmp(b));
    let median = sorted[STEADY / 2];
    let dips = full[n - STEADY..].iter().filter(|e| **e < median * 0.15).count() as f32 / STEADY as f32;
    if dips > 0.2 {
        return Some(Judged { groove: None, bpm: 0.0, period: FPS, ago: 0.0, energy, strength: 0.0, punch: 0.0 });
    }
    let (fl, ff, fh) = (flux(low), flux(full), flux(high));
    let o: Vec<f32> = fl.iter().zip(&ff).map(|(l, f)| l + 0.5 * f).collect();
    let mean = o.iter().sum::<f32>() / o.len() as f32;
    let d: Vec<f32> = o.iter().map(|v| v - mean).collect();
    let e0: f32 = d.iter().map(|v| v * v).sum();
    if e0 < 1e-6 {
        // A steady tone or drone: no beat at all.
        return Some(Judged { groove: Some(Groove::Calm), bpm: 70.0, period: FPS * 60.0 / 70.0, ago: 0.0, energy, strength: 0.0, punch: 0.0 });
    }
    // Lags from 200 down to 58 beats a minute; tempos near 120 are the likelier reading.
    let r: Vec<f32> = (0..=56).map(|lag| if lag < 14 { 0.0 } else { self_match(&d, lag, e0) }).collect();
    let prior = |lag: f32| (-0.5 * ((FPS * 60.0 / lag / 120.0).log2() / 0.8).powi(2)).exp();
    let mut best = (15..=52).max_by(|a, b| (r[*a] * prior(*a as f32)).total_cmp(&(r[*b] * prior(*b as f32)))).unwrap_or(25);
    // A slow reading whose half also repeats well is a bar of two beats: take the beat.
    let half = (best as f32 / 2.0).round() as usize;
    if FPS * 60.0 / (best as f32) < 100.0 && half >= 15 && r[half - 1].max(r[half]).max(r[half + 1]) >= 0.5 * r[best] {
        best = (half - 1..=half + 1).max_by(|a, b| r[*a].total_cmp(&r[*b])).unwrap_or(half);
    }
    let strength = r[best];
    let (a, b, c) = (r[best - 1], r[best], r[best + 1]);
    let bend = a - 2.0 * b + c;
    let period = best as f32 + if bend < 0.0 { (0.5 * (a - c) / bend).clamp(-0.5, 0.5) } else { 0.0 };
    let bpm = FPS * 60.0 / period;
    // Where the beat falls: the offset whose grid collects the most onsets.
    let ago = (0..period.round() as usize).max_by(|x, y| on_grid(&o, period, *x as f32).total_cmp(&on_grid(&o, period, *y as f32))).unwrap_or(0) as f32;
    // House keeps the hi-hat between the kicks.
    let hats = fh.iter().sum::<f32>() / fh.len() as f32;
    let offbeat = if hats > 1e-4 { on_grid(&fh, period, ago + period / 2.0) / hats } else { 0.0 };
    let bass = low.iter().map(|v| v * v).sum::<f32>() / full.iter().map(|v| v * v).sum::<f32>().max(1e-9);
    // A level meter has no bands, and its readings jitter: a song needs a clearer beat to count
    // as one, and a strong steady beat at house tempo has to do for house.
    let (offbeat, strength_house) = if metered { (2.0, 0.4) } else { (offbeat, 0.3) };
    let (no_beat, slow_beat, dance_beat) = if metered { (0.25, 0.35, 0.3) } else { (0.12, 0.3, 0.22) };
    // Mean onset: how sharply notes and hits start. Pads, strings and soft voices barely do.
    let punch = mean;
    let groove = if punch < 0.05 || strength < no_beat || (bpm < 92.0 && strength < slow_beat) || (energy < 0.25 && strength < 0.25) {
        Groove::Calm
    } else if (115.0..=134.0).contains(&bpm) && strength >= strength_house && bass >= 0.2 && offbeat >= 1.3 {
        Groove::House
    } else if bpm >= 98.0 && strength >= dance_beat {
        Groove::Dance
    } else {
        Groove::Sway
    };
    Some(Judged { groove: Some(groove), bpm, period, ago: ago + 1.0, energy, strength, punch })
}

#[cfg_attr(not(windows), allow(dead_code))]
const PLAYERS: &[&str] = &[
    " youtube ", " spotify ", " soundcloud ", " zing mp3 ", " zingmp3 ", " nhaccuatui ", " apple music ", " deezer ", " tidal ",
    " tiktok ", " mp3 ", " vlc media player ", " aimp ", " foobar2000 ", " winamp ", " musicbee ", " media player ",
];
const HOUSE_WORDS: &[&str] = &[" house ", " vinahouse ", " nonstop ", " bay phong ", " disco "];
const CALM_WORDS: &[&str] = &[
    " sad ", " buon ", " ballad ", " acoustic ", " piano ", " lofi ", " lo fi ", " chill ", " sleep ", " ru ngu ", " bolero ", " tam trang ",
    " nhe nhang ", " relax ", " that tinh ", " khoc ", " co don ", " guitar ", " violin ", " instrumental ", " thu gian ", " healing ",
];
const DANCE_WORDS: &[&str] = &[
    " edm ", " remix ", " dance ", " dj ", " party ", " club ", " electro ", " dubstep ", " trance ", " techno ", " phonk ", " kpop ", " k pop ",
    " zumba ", " aerobic ",
];

/// Style named by a song title, if any.
fn title_hint(title: &str) -> Option<Groove> {
    let t = fold(title);
    let has = |words: &[&str]| words.iter().any(|w| t.contains(w));
    if has(HOUSE_WORDS) {
        Some(Groove::House)
    } else if has(CALM_WORDS) {
        Some(Groove::Calm)
    } else if has(DANCE_WORDS) {
        Some(Groove::Dance)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rng::Rng;

    /// Runs `secs` of a synthetic track through the analyzer.
    fn hear(secs: f32, sample: impl Fn(f32, &mut Rng) -> f32) -> Option<Judged> {
        let rate = 22_050;
        let mut a = Analyzer::new(rate);
        let mut rng = Rng::new();
        for i in 0..(secs * rate as f32) as usize {
            let s = sample(i as f32 / rate as f32, &mut rng);
            a.push(s);
        }
        a.judge()
    }

    fn kick(t: f32, bpm: f32) -> f32 {
        let at = t % (60.0 / bpm);
        (-at * 30.0).exp() * (std::f32::consts::TAU * 55.0 * at).sin() * 0.8
    }

    fn hat(t: f32, bpm: f32, rng: &mut Rng) -> f32 {
        let p = 60.0 / bpm;
        let at = (t + p / 2.0) % p;
        (-at * 120.0).exp() * rng.range(-0.3, 0.3)
    }

    fn pad(t: f32) -> f32 {
        0.08 * (std::f32::consts::TAU * 220.0 * t).sin() + 0.05 * (std::f32::consts::TAU * 330.0 * t).sin()
    }

    /// The same track as the output's level meter shows it: the peak of each 10 ms, read
    /// every 10 ms, a frame the loudest of two readings.
    fn meter(secs: f32, sample: impl Fn(f32, &mut Rng) -> f32) -> Option<Judged> {
        let rate = 22_050;
        let mut a = Analyzer::new(rate);
        a.metered = true;
        let mut rng = Rng::new();
        let chunk = rate as usize / 100;
        let mut loud = 0.0f32;
        for k in 0..(secs * 100.0) as usize {
            let p = (0..chunk).map(|i| sample((k * chunk + i) as f32 / rate as f32, &mut rng).abs()).fold(0.0, f32::max);
            loud = loud.max(p);
            if k % 2 == 1 {
                a.silence_or(loud, 1);
                loud = 0.0;
            }
        }
        a.judge()
    }

    fn piano(t: f32) -> f32 {
        let notes = [220.0, 261.6, 329.6, 293.7, 246.9, 196.0];
        let dur = 60.0 / 66.0 * 2.0;
        let k = (t / dur) as usize;
        let at = t - k as f32 * dur;
        let f = notes[k % notes.len()];
        let env = (at / 0.25).min(1.0) * (-at * 0.6).exp();
        0.25 * env * ((std::f32::consts::TAU * f * t).sin() + 0.4 * (std::f32::consts::TAU * 2.0 * f * t).sin()) + 0.05 * (std::f32::consts::TAU * 110.0 * t).sin()
    }

    #[test]
    fn the_level_meter_alone_tells_house_from_a_slow_song() {
        let j = meter(9.0, |t, r| kick(t, 124.0) + hat(t, 124.0, r) + pad(t)).unwrap();
        assert!((j.bpm - 124.0).abs() < 4.0 && j.groove == Some(Groove::House), "{j:?}");
        let j = meter(9.0, |t, _| piano(t)).unwrap();
        assert_eq!(j.groove, Some(Groove::Calm), "{j:?}");
        let j = hear(9.0, |t, _| piano(t)).unwrap();
        assert_eq!(j.groove, Some(Groove::Calm), "{j:?}");
    }

    #[test]
    fn house_has_kicks_on_every_beat_and_hats_between() {
        let j = hear(9.0, |t, r| kick(t, 124.0) + hat(t, 124.0, r) + pad(t)).unwrap();
        assert!((j.bpm - 124.0).abs() < 4.0, "bpm {}", j.bpm);
        assert_eq!(j.groove, Some(Groove::House));
        // The last kick of 9 s at 124 bpm hit 0.29 s before the end.
        let p = 60.0 / 124.0;
        let off = (j.ago / FPS - 9.0 % p).abs();
        assert!(off.min(p - off) < 0.06, "beat {} s ago", j.ago / FPS);
    }

    #[test]
    fn fast_drums_without_offbeat_hats_are_dance() {
        let snare = |t: f32, r: &mut Rng| {
            let at = (t + 60.0 / 140.0) % (120.0 / 140.0);
            (-at * 25.0).exp() * r.range(-0.4, 0.4)
        };
        let j = hear(9.0, |t, r| kick(t, 140.0) + snare(t, r) + pad(t)).unwrap();
        assert!(matches!(j.groove, Some(Groove::Dance | Groove::House)), "{j:?}");
        assert!((j.bpm - 140.0).abs() < 6.0, "bpm {}", j.bpm);
    }

    #[test]
    fn a_slow_pad_without_drums_is_calm() {
        let j = hear(9.0, |t, _| pad(t) * (1.0 + 0.3 * (t * 0.7).sin())).unwrap();
        assert_eq!(j.groove, Some(Groove::Calm));
    }

    #[test]
    fn talk_with_pauses_is_not_music() {
        let j = hear(9.0, |t, r| if (t * 2.3).fract() < 0.55 { r.range(-0.2, 0.2) * (t * 40.0).sin().abs() } else { 0.0 });
        assert!(j.is_none_or(|j| j.groove.is_none()), "{j:?}");
    }

    #[test]
    fn silence_and_short_sounds_are_not_music() {
        assert!(hear(9.0, |_, _| 0.0).is_none());
        assert!(hear(9.0, |t, r| if t > 7.0 { r.range(-0.3, 0.3) } else { 0.0 }).is_none(), "a meow is not a song");
    }

    /// The whole listener on the real computer, with `LIVE_WAV` played meanwhile.
    #[test]
    #[ignore]
    #[cfg(windows)]
    fn listen_live() {
        use std::time::Duration;
        let mut m = Music::new();
        m.set_on(true);
        std::thread::sleep(Duration::from_millis(500));
        if let Some(w) = std::env::var_os("LIVE_WAV") {
            use windows_sys::Win32::Media::Audio::{PlaySoundW, SND_ASYNC, SND_FILENAME};
            let w = crate::win::wide(&w.to_string_lossy());
            unsafe { PlaySoundW(w.as_ptr(), std::ptr::null_mut(), SND_FILENAME | SND_ASYNC) };
        }
        for i in 0..18 {
            std::thread::sleep(Duration::from_secs(1));
            eprintln!("{i}s {:?}", m.beat().map(|b| (b.groove, (60.0 / b.period).round(), b.energy)));
        }
        m.set_on(false);
    }

    #[test]
    fn titles_hint_the_style() {
        assert_eq!(title_hint("Nonstop Vinahouse 2026 - Bay Phòng - YouTube"), Some(Groove::House));
        assert_eq!(title_hint("Nhạc Buồn Tâm Trạng Hay Nhất - YouTube"), Some(Groove::Calm));
        assert_eq!(title_hint("Alan Walker - Faded (Remix)"), Some(Groove::Dance));
        assert_eq!(title_hint("Báo cáo quý 4.xlsx - Excel"), None);
        assert_eq!(blend(Groove::Sway, Some(Groove::House), 128.0), Groove::House);
        assert_eq!(blend(Groove::Dance, Some(Groove::Calm), 128.0), Groove::Dance);
    }
}
