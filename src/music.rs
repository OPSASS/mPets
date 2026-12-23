use std::collections::VecDeque;
use std::ffi::c_void;
use std::mem::transmute;
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use windows_sys::core::GUID;
use windows_sys::Win32::Foundation::{CloseHandle, BOOL, HANDLE, HWND, LPARAM, WAIT_OBJECT_0};
use windows_sys::Win32::Media::Audio::WAVEFORMATEX;
use windows_sys::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_ALL, COINIT_MULTITHREADED};
use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
use windows_sys::Win32::System::Threading::{
    CreateEventW, CreateWaitableTimerExW, GetCurrentProcessId, OpenProcess, QueryFullProcessImageNameW, SetEvent, SetWaitableTimer, WaitForSingleObject,
    INFINITE, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{EnumWindows, GetWindowTextW, GetWindowThreadProcessId, IsWindowVisible};

use crate::talk::fold;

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

/// The listening thread: captures the speakers' mix, keeps judging it until told to stop.
fn listen(stop: &AtomicBool, hush: &AtomicBool, out: &Mutex<Reading>) {
    // SAFETY: COM is started once for this thread and shut down when it ends.
    unsafe { CoInitializeEx(null(), COINIT_MULTITHREADED as u32) };
    let mut cap: Option<Capture> = None;
    let mut meter: Option<Meter> = None;
    let mut retry = Instant::now();
    let mut ana = Analyzer::new(48_000);
    // Takes the stream while the meter is followed instead, only to hear when it has sound.
    let mut probe = Analyzer::new(48_000);
    let mut source = Source::Quiet;
    let mut judge_t = Instant::now();
    let mut title_t = Instant::now() - Duration::from_secs(10);
    let mut device_t = Instant::now();
    let long_ago = Instant::now() - Duration::from_secs(60);
    let (mut heard, mut metered) = (long_ago, long_ago);
    let mut fed = Instant::now();
    let mut last = Instant::now();
    let mut votes: VecDeque<Option<Groove>> = VecDeque::new();
    let mut hint: Option<Groove> = None;
    // The meter is read every 10 ms; plain sleeps are too coarse for that (15.6 ms steps).
    // SAFETY: a plain timer object, closed when the thread ends.
    let timer = unsafe { CreateWaitableTimerExW(null(), null(), 0x2, 0x1F_0003) };
    let (mut loudest, mut owed) = (0.0f32, 0.0f32);
    while !stop.load(Ordering::Relaxed) {
        if (cap.is_none() || meter.is_none()) && Instant::now() >= retry {
            retry = Instant::now() + Duration::from_secs(3);
            // SAFETY: COM is up on this thread.
            unsafe {
                if cap.is_none() {
                    cap = Capture::open_apps().or_else(|| Capture::open());
                }
                if meter.is_none() {
                    meter = Meter::open();
                }
            }
        }
        // Headphones plugged in or the output changed: follow the new default device.
        if device_t.elapsed() > Duration::from_secs(10) {
            device_t = Instant::now();
            // SAFETY: the COM objects are alive.
            unsafe {
                if cap.as_ref().is_some_and(|c| !c.still_default()) {
                    cap = None;
                }
                if meter.as_ref().is_some_and(|m| !m.still_default()) {
                    meter = None;
                }
            }
            retry = Instant::now();
        }
        let now = Instant::now();
        // Sound is taken from the stream when it carries any. Some outputs (Bluetooth or USB
        // audio offloaded to the sound chip) give a silent stream: then the beat is read off the
        // device's level meter.
        let want = if now - heard < Duration::from_secs(2) {
            Source::Stream
        } else if now - metered < Duration::from_secs(2) {
            Source::Meter
        } else {
            Source::Quiet
        };
        if want != source {
            if want != Source::Quiet || source == Source::Meter {
                ana = Analyzer::new(cap.as_ref().map_or(48_000, |c| c.rate));
            }
            ana.metered = want == Source::Meter;
            source = want;
        }
        if let Some(c) = cap.as_ref().filter(|c| c.rate != probe.rate) {
            probe = Analyzer::new(c.rate);
        }
        let into = if source == Source::Meter { &mut probe } else { &mut ana };
        let got = match &cap {
            // SAFETY: the capture's COM objects are alive.
            Some(c) => unsafe { c.drain(into) },
            None => Some(0),
        };
        let Some(got) = got else {
            cap = None;
            retry = Instant::now() + Duration::from_secs(1);
            continue;
        };
        if std::mem::take(&mut ana.peak).max(std::mem::take(&mut probe.peak)) > 0.001 {
            heard = now;
        }
        // SAFETY: the meter's COM objects are alive.
        let level = meter.as_ref().and_then(|m| unsafe { m.peak() });
        if level.is_none() && meter.is_some() {
            meter = None;
        }
        let level = level.unwrap_or(0.0);
        if level > 0.002 {
            metered = now;
        }
        if source == Source::Meter {
            // Frames at a steady FPS, each the loudest reading taken during it.
            loudest = loudest.max(level);
            owed += (now - last).as_secs_f32() * FPS;
            if owed >= 1.0 {
                ana.silence_or(loudest, owed as usize);
                owed = owed.fract();
                loudest = 0.0;
            }
        } else if got > 0 {
            fed = now;
        } else if now - fed > Duration::from_millis(200) {
            // Nothing playing: the loopback stream delivers no data at all, so the gap is filled
            // in with silence to keep the timeline going.
            ana.silence(((now - last).as_secs_f32() * FPS) as usize);
        }
        last = now;
        if now - judge_t >= Duration::from_millis(500) {
            judge_t = now;
            let j = ana.judge();
            let quiet = j.is_none();
            if !quiet && title_t.elapsed() > Duration::from_secs(4) {
                title_t = Instant::now();
                hint = player_title();
            }
            let mut r = out.lock().map(|r| r.clone()).unwrap_or_default();
            match j {
                None => {
                    votes.clear();
                    r.groove = None;
                }
                Some(j) => {
                    let g = j.groove.map(|g| blend(g, hint, j.bpm));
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
        // A stream of the apps keeps only a few milliseconds: while it has sound the thread
        // wakes for every packet, the meter is read 50 times a second, and in silence the
        // thread only looks in now and then.
        match (source, cap.as_ref().map_or(null_mut(), |c| c.event)) {
            (Source::Stream, e) if !e.is_null() => {
                // SAFETY: the event belongs to the open capture.
                unsafe { WaitForSingleObject(e, 100) };
            }
            (Source::Stream, _) => std::thread::sleep(Duration::from_millis(60)),
            (Source::Meter, _) if !timer.is_null() => {
                // SAFETY: the timer is alive; a negative due time is relative, in 100 ns.
                unsafe {
                    SetWaitableTimer(timer, &-100_000i64, 0, None, null(), 0);
                    WaitForSingleObject(timer, INFINITE);
                }
            }
            (Source::Meter, _) => std::thread::sleep(Duration::from_millis(10)),
            (Source::Quiet, _) => std::thread::sleep(Duration::from_millis(250)),
        }
    }
    drop(cap);
    drop(meter);
    if !timer.is_null() {
        // SAFETY: made above and no longer used.
        unsafe { CloseHandle(timer) };
    }
    // SAFETY: matches the CoInitializeEx above; every COM object of this thread is released.
    unsafe { CoUninitialize() };
}

/// Where the sound is taken from.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Source {
    Quiet,
    Stream,
    Meter,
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

/// The style hinted by the song a music player or a video site shows in its window title.
fn player_title() -> Option<Groove> {
    unsafe extern "system" fn cb(h: HWND, lp: LPARAM) -> BOOL {
        // SAFETY: `lp` is the list owned by `player_title` for the duration of the call.
        let out = unsafe { &mut *(lp as *mut Vec<String>) };
        if unsafe { IsWindowVisible(h) } == 0 {
            return 1;
        }
        let mut buf = [0u16; 256];
        let n = unsafe { GetWindowTextW(h, buf.as_mut_ptr(), buf.len() as i32) }.max(0) as usize;
        if n == 0 {
            return 1;
        }
        let title = String::from_utf16_lossy(&buf[..n]);
        let t = fold(&title);
        let spotify = !t.starts_with(" spotify") && exe_of(h).is_some_and(|e| e.ends_with("spotify.exe"));
        if spotify || PLAYERS.iter().any(|p| t.contains(p)) {
            out.push(title);
        }
        1
    }
    let mut found: Vec<String> = Vec::new();
    // SAFETY: the list outlives the enumeration.
    unsafe { EnumWindows(Some(cb), &mut found as *mut Vec<String> as LPARAM) };
    found.iter().find_map(|t| title_hint(t))
}

/// Lowercase path of the program that owns window `h`.
fn exe_of(h: HWND) -> Option<String> {
    let mut pid = 0u32;
    // SAFETY: plain queries; the process handle is closed before returning.
    unsafe {
        GetWindowThreadProcessId(h, &mut pid);
        let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if p.is_null() {
            return None;
        }
        let mut buf = [0u16; 260];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(p, 0, buf.as_mut_ptr(), &mut len);
        CloseHandle(p);
        (ok != 0).then(|| String::from_utf16_lossy(&buf[..len as usize]).to_lowercase())
    }
}

type Com = *mut c_void;

const CLSID_ENUMERATOR: GUID = GUID::from_u128(0xBCDE0395_E52F_467C_8E3D_C4579291692E);
const IID_ENUMERATOR: GUID = GUID::from_u128(0xA95664D2_9614_4F35_A746_DE8DB63617E6);
const IID_AUDIO_CLIENT: GUID = GUID::from_u128(0x1CB9AD4C_DBFA_4C32_B178_C2F568A703B2);
const IID_CAPTURE_CLIENT: GUID = GUID::from_u128(0xC8ADBD64_E71E_48A0_A4DE_185C395CD317);
const LOOPBACK: u32 = 0x0002_0000;
const EVENT_CALLBACK: u32 = 0x0004_0000;
const AUTO_CONVERT: u32 = 0x8000_0000;
const IID_UNKNOWN: GUID = GUID::from_u128(0x00000000_0000_0000_C000_000000000046);
const IID_COMPLETION: GUID = GUID::from_u128(0x41D949AB_9862_444A_80F6_C261334DA5EB);
const IID_AGILE: GUID = GUID::from_u128(0x94EA2B94_E9CC_49E0_C0FF_EE64CA8F5B90);

/// AUDIOCLIENT_ACTIVATION_PARAMS for process loopback.
#[repr(C)]
struct ActivationParams {
    kind: i32,
    pid: u32,
    mode: i32,
}

/// A PROPVARIANT holding a blob (VT_BLOB).
#[repr(C)]
struct PropBlob {
    vt: u16,
    r: [u16; 3],
    size: u32,
    data: *const u8,
}

/// IActivateAudioInterfaceCompletionHandler, agile, that signals an event when activation is done.
#[repr(C)]
struct Handler {
    vtbl: *const HandlerVtbl,
    refs: std::sync::atomic::AtomicU32,
    done: HANDLE,
}

#[repr(C)]
struct HandlerVtbl {
    query: unsafe extern "system" fn(Com, *const GUID, *mut Com) -> i32,
    add_ref: unsafe extern "system" fn(Com) -> u32,
    release: unsafe extern "system" fn(Com) -> u32,
    completed: unsafe extern "system" fn(Com, Com) -> i32,
}

static HANDLER_VTBL: HandlerVtbl = HandlerVtbl { query: Handler::query, add_ref: Handler::add_ref, release: Handler::release, completed: Handler::completed };

fn same(a: &GUID, b: &GUID) -> bool {
    (a.data1, a.data2, a.data3, a.data4) == (b.data1, b.data2, b.data3, b.data4)
}

impl Handler {
    /// A new handler with one reference, owned by the caller.
    fn new(done: HANDLE) -> Com {
        Box::into_raw(Box::new(Handler { vtbl: &HANDLER_VTBL, refs: std::sync::atomic::AtomicU32::new(1), done })) as Com
    }

    unsafe extern "system" fn query(this: Com, iid: *const GUID, out: *mut Com) -> i32 {
        // SAFETY: COM passes a valid IID and out pointer.
        unsafe {
            if [IID_UNKNOWN, IID_COMPLETION, IID_AGILE].iter().any(|g| same(g, &*iid)) {
                Handler::add_ref(this);
                *out = this;
                0
            } else {
                *out = null_mut();
                0x8000_4002_u32 as i32
            }
        }
    }

    unsafe extern "system" fn add_ref(this: Com) -> u32 {
        // SAFETY: `this` is a live handler made by `new`.
        unsafe { (*(this as *const Handler)).refs.fetch_add(1, Ordering::AcqRel) + 1 }
    }

    unsafe extern "system" fn release(this: Com) -> u32 {
        // SAFETY: `this` is a live handler made by `new`; the last reference frees it.
        unsafe {
            let left = (*(this as *const Handler)).refs.fetch_sub(1, Ordering::AcqRel) - 1;
            if left == 0 {
                drop(Box::from_raw(this as *mut Handler));
            }
            left
        }
    }

    unsafe extern "system" fn completed(this: Com, _op: Com) -> i32 {
        // SAFETY: `this` is a live handler; its event outlives the wait in `open_apps`.
        unsafe { SetEvent((*(this as *const Handler)).done) };
        0
    }
}
const BUFFER_SILENT: u32 = 0x2;

/// Method `i` of a COM object's table.
unsafe fn method(p: Com, i: usize) -> usize {
    // SAFETY: `p` is a live COM object, whose first field points at its method table.
    unsafe { *(*(p as *const *const usize)).add(i) }
}

unsafe fn release(p: Com) {
    if !p.is_null() {
        // SAFETY: IUnknown::Release is method 2 of every COM object.
        unsafe {
            let f: extern "system" fn(Com) -> u32 = transmute(method(p, 2));
            f(p);
        }
    }
}

#[derive(Clone, Copy)]
enum Format {
    F32,
    I16,
    I32,
}

/// A WASAPI loopback stream of the default speakers.
struct Capture {
    /// Null when listening to the apps rather than to a device.
    enumerator: Com,
    device: Com,
    client: Com,
    capture: Com,
    id: Vec<u16>,
    rate: u32,
    channels: usize,
    format: Format,
    /// Event of an event-driven stream, closed with it.
    event: HANDLE,
}

impl Capture {
    /// Opens the loopback stream. The method numbers are fixed by the COM ABI:
    /// IMMDeviceEnumerator GetDefaultAudioEndpoint 4, IMMDevice Activate 3 and GetId 5,
    /// IAudioClient Initialize 3, GetMixFormat 8, Start 10, GetService 14.
    /// Opens a loopback stream of every app but this one (Windows 10 2004 and later), so the
    /// pet's own sounds are never heard as music. IActivateAudioInterfaceAsyncOperation
    /// GetActivateResult is method 3; IAudioClient SetEventHandle 13.
    unsafe fn open_apps() -> Option<Capture> {
        // SAFETY: the activation parameters and the handler outlive the wait for completion;
        // every object is released by Drop or here.
        unsafe {
            let lib = LoadLibraryW(crate::win::wide("mmdevapi.dll").as_ptr());
            if lib.is_null() {
                return None;
            }
            let f = GetProcAddress(lib, c"ActivateAudioInterfaceAsync".as_ptr() as *const u8)?;
            let activate: extern "system" fn(*const u16, *const GUID, *const PropBlob, Com, *mut Com) -> i32 = transmute(f);
            let params = ActivationParams { kind: 1, pid: GetCurrentProcessId(), mode: 1 };
            let blob = PropBlob { vt: 65, r: [0; 3], size: std::mem::size_of::<ActivationParams>() as u32, data: &params as *const ActivationParams as *const u8 };
            let done = CreateEventW(null(), 1, 0, null());
            if done.is_null() {
                return None;
            }
            let handler = Handler::new(done);
            let mut op: Com = null_mut();
            let path = crate::win::wide("VAD\\Process_Loopback");
            let hr = activate(path.as_ptr(), &IID_AUDIO_CLIENT, &blob, handler, &mut op);
            let waited = hr >= 0 && WaitForSingleObject(done, 5000) == WAIT_OBJECT_0;
            release(handler);
            // A late completion would still signal the event: it is only closed once it has.
            if waited || hr < 0 {
                CloseHandle(done);
            }
            if op.is_null() {
                return None;
            }
            let mut c = Capture { enumerator: null_mut(), device: null_mut(), client: null_mut(), capture: null_mut(), id: Vec::new(), rate: 44_100, channels: 2, format: Format::I16, event: null_mut() };
            if waited {
                let result: extern "system" fn(Com, *mut i32, *mut Com) -> i32 = transmute(method(op, 3));
                let mut ahr = 0;
                if result(op, &mut ahr, &mut c.client) < 0 || ahr < 0 {
                    c.client = null_mut();
                }
            }
            release(op);
            if c.client.is_null() {
                return None;
            }
            // The apps' mix has no format of its own: ask for 16-bit stereo, converted for us.
            let fmt = WAVEFORMATEX { wFormatTag: 1, nChannels: 2, nSamplesPerSec: 44_100, nAvgBytesPerSec: 44_100 * 4, nBlockAlign: 4, wBitsPerSample: 16, cbSize: 0 };
            let init: extern "system" fn(Com, i32, u32, i64, i64, *const WAVEFORMATEX, *const GUID) -> i32 = transmute(method(c.client, 3));
            // Its buffer holds 10 ms whatever is asked: the event says when to read.
            if init(c.client, 0, LOOPBACK | EVENT_CALLBACK | AUTO_CONVERT, 10_000_000, 0, &fmt, null()) < 0 {
                return None;
            }
            // Packets are polled, but an event-driven stream needs its event set before it starts.
            let ev = CreateEventW(null(), 0, 0, null());
            let set: extern "system" fn(Com, HANDLE) -> i32 = transmute(method(c.client, 13));
            if ev.is_null() || set(c.client, ev) < 0 {
                return None;
            }
            c.event = ev;
            c.start()
        }
    }

    unsafe fn open() -> Option<Capture> {
        // SAFETY: every object is released by Drop, also when a later step fails.
        unsafe {
            let mut c = Capture { enumerator: null_mut(), device: null_mut(), client: null_mut(), capture: null_mut(), id: Vec::new(), rate: 48_000, channels: 2, format: Format::F32, event: null_mut() };
            if CoCreateInstance(&CLSID_ENUMERATOR, null_mut(), CLSCTX_ALL, &IID_ENUMERATOR, &mut c.enumerator) < 0 {
                return None;
            }
            c.device = default_device(c.enumerator)?;
            c.id = device_id(c.device)?;
            let activate: extern "system" fn(Com, *const GUID, u32, *const c_void, *mut Com) -> i32 = transmute(method(c.device, 3));
            if activate(c.device, &IID_AUDIO_CLIENT, CLSCTX_ALL, null(), &mut c.client) < 0 {
                return None;
            }
            let mix: extern "system" fn(Com, *mut *mut WAVEFORMATEX) -> i32 = transmute(method(c.client, 8));
            let mut fmt: *mut WAVEFORMATEX = null_mut();
            if mix(c.client, &mut fmt) < 0 || fmt.is_null() {
                return None;
            }
            let wf = std::ptr::read_unaligned(fmt);
            // WAVE_FORMAT_EXTENSIBLE keeps the real sample type in the first field of its SubFormat.
            let sub = if wf.wFormatTag == 0xFFFE { std::ptr::read_unaligned((fmt as *const u8).add(24) as *const u32) } else { wf.wFormatTag as u32 };
            c.rate = wf.nSamplesPerSec;
            c.channels = wf.nChannels.max(1) as usize;
            let format = match (sub, wf.wBitsPerSample) {
                (3, 32) => Some(Format::F32),
                (1, 16) => Some(Format::I16),
                (1, 32) => Some(Format::I32),
                _ => None,
            };
            let init: extern "system" fn(Com, i32, u32, i64, i64, *const WAVEFORMATEX, *const GUID) -> i32 = transmute(method(c.client, 3));
            let ok = format.is_some() && init(c.client, 0, LOOPBACK, 10_000_000, 0, fmt, null()) >= 0;
            CoTaskMemFree(fmt as *const c_void);
            c.format = format?;
            if !ok {
                return None;
            }
            c.start()
        }
    }

    /// Gets the capture service of an initialized client and starts it.
    unsafe fn start(mut self) -> Option<Capture> {
        // SAFETY: the client is alive and initialized.
        unsafe {
            let service: extern "system" fn(Com, *const GUID, *mut Com) -> i32 = transmute(method(self.client, 14));
            if service(self.client, &IID_CAPTURE_CLIENT, &mut self.capture) < 0 {
                return None;
            }
            let start: extern "system" fn(Com) -> i32 = transmute(method(self.client, 10));
            if start(self.client) < 0 {
                return None;
            }
            Some(self)
        }
    }

    /// The speakers being listened to are still the default ones.
    unsafe fn still_default(&self) -> bool {
        // Listening to the apps follows the default speakers by itself.
        if self.enumerator.is_null() {
            return true;
        }
        // SAFETY: the enumerator is alive; the device found is released here.
        unsafe {
            let Some(d) = default_device(self.enumerator) else { return false };
            let id = device_id(d);
            release(d);
            id.is_some_and(|id| id == self.id)
        }
    }

    /// Feeds every packet waiting into `ana`; the number of frames, None when the stream broke.
    /// IAudioCaptureClient: GetBuffer 3, ReleaseBuffer 4, GetNextPacketSize 5.
    unsafe fn drain(&self, ana: &mut Analyzer) -> Option<usize> {
        // SAFETY: the buffer handed out by GetBuffer is read only before ReleaseBuffer, within
        // the frame count it reports.
        unsafe {
            let next: extern "system" fn(Com, *mut u32) -> i32 = transmute(method(self.capture, 5));
            let get: extern "system" fn(Com, *mut *mut u8, *mut u32, *mut u32, *mut u64, *mut u64) -> i32 = transmute(method(self.capture, 3));
            let done: extern "system" fn(Com, u32) -> i32 = transmute(method(self.capture, 4));
            let mut total = 0;
            loop {
                let mut size = 0u32;
                if next(self.capture, &mut size) < 0 {
                    return None;
                }
                if size == 0 {
                    return Some(total);
                }
                let (mut data, mut frames, mut flags) = (null_mut(), 0u32, 0u32);
                if get(self.capture, &mut data, &mut frames, &mut flags, null_mut(), null_mut()) < 0 {
                    return None;
                }
                let ch = self.channels;
                let count = frames as usize * ch;
                if flags & BUFFER_SILENT != 0 || data.is_null() {
                    for _ in 0..frames {
                        ana.push(0.0);
                    }
                } else {
                    let mut mono = |get: &dyn Fn(usize) -> f32| {
                        for f in 0..frames as usize {
                            let s: f32 = (0..ch).map(|c| get(f * ch + c)).sum();
                            ana.push(s / ch as f32);
                        }
                    };
                    match self.format {
                        Format::F32 => {
                            let s = std::slice::from_raw_parts(data as *const f32, count);
                            mono(&|i| s[i]);
                        }
                        Format::I16 => {
                            let s = std::slice::from_raw_parts(data as *const i16, count);
                            mono(&|i| s[i] as f32 / 32768.0);
                        }
                        Format::I32 => {
                            let s = std::slice::from_raw_parts(data as *const i32, count);
                            mono(&|i| s[i] as f32 / 2_147_483_648.0);
                        }
                    }
                }
                done(self.capture, frames);
                total += frames as usize;
            }
        }
    }
}

impl Drop for Capture {
    fn drop(&mut self) {
        // SAFETY: each object is released once; IAudioClient::Stop is method 11.
        unsafe {
            if !self.client.is_null() {
                let stop: extern "system" fn(Com) -> i32 = transmute(method(self.client, 11));
                stop(self.client);
            }
            release(self.capture);
            release(self.client);
            release(self.device);
            release(self.enumerator);
            if !self.event.is_null() {
                CloseHandle(self.event);
            }
        }
    }
}

/// The level meter of the default speakers (IAudioMeterInformation, GetPeakValue is method 3).
struct Meter {
    enumerator: Com,
    device: Com,
    meter: Com,
    id: Vec<u16>,
}

const IID_METER: GUID = GUID::from_u128(0xC02216F6_8C67_4B5B_9D00_D008E73E0064);

impl Meter {
    unsafe fn open() -> Option<Meter> {
        // SAFETY: every object is released by Drop, also when a later step fails.
        unsafe {
            let mut m = Meter { enumerator: null_mut(), device: null_mut(), meter: null_mut(), id: Vec::new() };
            if CoCreateInstance(&CLSID_ENUMERATOR, null_mut(), CLSCTX_ALL, &IID_ENUMERATOR, &mut m.enumerator) < 0 {
                return None;
            }
            m.device = default_device(m.enumerator)?;
            m.id = device_id(m.device)?;
            let activate: extern "system" fn(Com, *const GUID, u32, *const c_void, *mut Com) -> i32 = transmute(method(m.device, 3));
            (activate(m.device, &IID_METER, CLSCTX_ALL, null(), &mut m.meter) >= 0).then_some(m)
        }
    }

    /// Peak level of what plays now, 0..1; None when the device went away.
    unsafe fn peak(&self) -> Option<f32> {
        // SAFETY: the meter is alive.
        unsafe {
            let get: extern "system" fn(Com, *mut f32) -> i32 = transmute(method(self.meter, 3));
            let mut v = 0.0;
            (get(self.meter, &mut v) >= 0).then_some(v)
        }
    }

    unsafe fn still_default(&self) -> bool {
        // SAFETY: the enumerator is alive; the device found is released here.
        unsafe {
            let Some(d) = default_device(self.enumerator) else { return false };
            let id = device_id(d);
            release(d);
            id.is_some_and(|id| id == self.id)
        }
    }
}

impl Drop for Meter {
    fn drop(&mut self) {
        // SAFETY: each object is released once.
        unsafe {
            release(self.meter);
            release(self.device);
            release(self.enumerator);
        }
    }
}

/// The default speakers (render, console role).
unsafe fn default_device(enumerator: Com) -> Option<Com> {
    // SAFETY: IMMDeviceEnumerator::GetDefaultAudioEndpoint is method 4.
    unsafe {
        let get: extern "system" fn(Com, i32, i32, *mut Com) -> i32 = transmute(method(enumerator, 4));
        let mut d: Com = null_mut();
        (get(enumerator, 0, 0, &mut d) >= 0 && !d.is_null()).then_some(d)
    }
}

unsafe fn device_id(device: Com) -> Option<Vec<u16>> {
    // SAFETY: IMMDevice::GetId is method 5; the string it hands out is freed here.
    unsafe {
        let get: extern "system" fn(Com, *mut *mut u16) -> i32 = transmute(method(device, 5));
        let mut p: *mut u16 = null_mut();
        if get(device, &mut p) < 0 || p.is_null() {
            return None;
        }
        let mut n = 0;
        while *p.add(n) != 0 {
            n += 1;
        }
        let id = std::slice::from_raw_parts(p, n).to_vec();
        CoTaskMemFree(p as *const c_void);
        Some(id)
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
    fn listen_live() {
        let mut m = Music::new();
        m.set_on(true);
        std::thread::sleep(Duration::from_millis(500));
        if let Some(w) = std::env::var_os("LIVE_WAV") {
            use windows_sys::Win32::Media::Audio::{PlaySoundW, SND_ASYNC, SND_FILENAME};
            let w = crate::win::wide(&w.to_string_lossy());
            unsafe { PlaySoundW(w.as_ptr(), null_mut(), SND_FILENAME | SND_ASYNC) };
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
