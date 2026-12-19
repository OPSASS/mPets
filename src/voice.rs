use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::RECT;
use windows_sys::Win32::Graphics::Gdi::HFONT;
use windows_sys::Win32::Media::Audio::{
    waveInAddBuffer, waveInClose, waveInOpen, waveInPrepareHeader, waveInReset, waveInStart, waveInUnprepareHeader, HWAVEIN,
    WAVEFORMATEX, WAVEHDR, WAVE_FORMAT_PCM, WAVE_MAPPER, WHDR_DONE,
};

use crate::character::{Character, Key};
use crate::setup::{blend, BG, GREEN, GREEN_D, INK, PINK, PINK_D, PINK_L, RED, SKY, SKY_D, SOFT, WHITE, YELLOW, YELLOW_D};
use crate::sound::{Sound, Sfx};
use crate::tabs::{self, Switch, Tab, TabRow};
use crate::win::{self, Dib, EvKind, PetWindow, WinKind};

const RATE: u32 = 22050;
/// Longest recording or upload kept (seconds).
const MAX_SECS: f32 = 6.0;

/// The pet's actions that can get their own voice: sound, label, picture of the pet doing it.
pub const ACTIONS: [(Sfx, &str, &str, Key); 41] = [
    (Sfx::Meow, "meow", "Kêu, chào", Key::Wave0),
    (Sfx::Happy, "happy", "Vui vẻ, cười", Key::Happy),
    (Sfx::Hum, "hum", "Ngân nga", Key::Tilt),
    (Sfx::Talk, "talk", "Nói bâng quơ", Key::Nod),
    (Sfx::Sing, "sing", "Hát", Key::Happy),
    (Sfx::Purr, "petted", "Được vuốt ve", Key::Shy),
    (Sfx::Sad, "sad", "Buồn, thở dài", Key::Sad),
    (Sfx::Sob, "cry", "Khóc", Key::Cry0),
    (Sfx::Startle, "startle", "Giật mình", Key::Alert),
    (Sfx::Hiss, "angry", "Tức giận", Key::Angry),
    (Sfx::Growl, "growl", "Gầm gừ", Key::Shake1),
    (Sfx::Rant, "quarrel", "Cãi nhau, chửi", Key::Angry),
    (Sfx::Yowl, "fight", "Đánh nhau", Key::Crouch),
    (Sfx::Munch, "eat", "Ăn", Key::Eat0),
    (Sfx::Yawn, "yawn", "Ngáp", Key::Yawn),
    (Sfx::Snore, "sleep", "Ngủ, ngáy", Key::Sleep),
    (Sfx::Play, "play", "Chơi đùa", Key::Paw),
    (Sfx::Sneeze, "sneeze", "Hắt hơi", Key::Shake0),
    (Sfx::Cough, "cough", "Ho", Key::Tired),
    (Sfx::Splash, "splash", "Tắm, té nước", Key::Scrub0),
    (Sfx::Step, "step", "Bước chân", Key::Walk0),
    (Sfx::Drop, "drop", "Rơi, đặt đồ", Key::Air),
    (Sfx::Coin, "coin", "Nhận xu", Key::ArmsUp),
    (Sfx::Dig, "dig", "Đào bới", Key::Eat1),
    (Sfx::Scratch, "scratch", "Cào màn hình", Key::Paw),
    (Sfx::Shutter, "selfie", "Chụp ảnh", Key::Selfie),
    (Sfx::Kiss, "kiss", "Hôn, nũng nịu", Key::Shy),
    (Sfx::Fart, "fart", "Xì hơi", Key::Alert),
    (Sfx::Burp, "burp", "Ợ no", Key::Happy),
    (Sfx::Drink, "drink", "Uống nước", Key::Spoon),
    (Sfx::Clap, "clap", "Vỗ tay, thắng", Key::ArmsUp),
    (Sfx::Ouch, "ouch", "Kêu đau khi ngã", Key::Shake0),
    (Sfx::Pant, "pant", "Thở dốc khi tập", Key::Tired),
    (Sfx::Swish, "rope", "Nhảy dây", Key::Air),
    (Sfx::Boing, "bounce", "Nhảy cẫng", Key::ArmsUp),
    (Sfx::Type, "type", "Gõ phím", Key::Type0),
    (Sfx::Shower, "shower", "Tắm vòi sen", Key::Scrub1),
    (Sfx::Zip, "dress", "Thay đồ", Key::Pose),
    (Sfx::Squeak, "squeak", "Chuột đồ chơi", Key::Paw),
    (Sfx::Dizzy, "dizzy", "Chóng mặt khi bị lắc", Key::Tilt),
    (Sfx::Vomit, "vomit", "Nôn khi lắc quá lâu", Key::Tired),
];

pub fn dir() -> PathBuf {
    crate::config::data_dir().join("voices")
}

fn file(id: &str) -> PathBuf {
    dir().join(format!("{id}.wav"))
}

/// Every recorded or uploaded voice, ready for the mixer.
pub fn load_all() -> Vec<(Sfx, Arc<[i16]>)> {
    ACTIONS
        .iter()
        .filter_map(|(s, id, _, _)| std::fs::read(file(id)).ok().and_then(|b| decode(&b)).map(|d| (*s, Arc::from(d))))
        .collect()
}

/// Packs recordings to send to another computer: per clip `[sfx][u32 length][8-bit mu-law
/// samples at half rate]`, about 11 KB per second of sound.
pub fn pack(clips: &[(Sfx, Arc<[i16]>)]) -> Vec<u8> {
    let mut out = Vec::new();
    for (s, data) in clips {
        let half: Vec<u8> = data.chunks(2).take((MAX_SECS * RATE as f32) as usize / 2).map(|c| mu_law(c.iter().map(|&v| v as i32).sum::<i32>() / c.len() as i32)).collect();
        out.push(*s as u8);
        out.extend_from_slice(&(half.len() as u32).to_le_bytes());
        out.extend_from_slice(&half);
    }
    out
}

/// Reads what `pack` wrote; anything malformed or too long is dropped.
pub fn unpack(data: &[u8]) -> Vec<(Sfx, Arc<[i16]>)> {
    let max = (MAX_SECS * RATE as f32) as usize / 2;
    let mut out = Vec::new();
    let mut pos = 0;
    while pos + 5 <= data.len() && out.len() < ACTIONS.len() {
        let s = Sfx::from_u8(data[pos]);
        let n = u32::from_le_bytes(data[pos + 1..pos + 5].try_into().unwrap_or_default()) as usize;
        pos += 5;
        if n > max || pos + n > data.len() {
            break;
        }
        let half: Vec<i16> = data[pos..pos + n].iter().map(|&b| un_mu_law(b)).collect();
        pos += n;
        // Back to full rate by linear interpolation.
        let mut full = Vec::with_capacity(n * 2);
        for (i, &v) in half.iter().enumerate() {
            let next = half.get(i + 1).copied().unwrap_or(v);
            full.push(v);
            full.push(((v as i32 + next as i32) / 2) as i16);
        }
        if let Some(s) = s.filter(|s| ACTIONS.iter().any(|a| a.0 == *s)) {
            out.push((s, Arc::from(full)));
        }
    }
    out
}

fn mu_law(v: i32) -> u8 {
    let x = (v as f32 / 32768.0).clamp(-1.0, 1.0);
    let y = x.signum() * (1.0 + 255.0 * x.abs()).ln() / 256f32.ln();
    ((y * 127.0).round() as i32 + 128).clamp(0, 255) as u8
}

fn un_mu_law(b: u8) -> i16 {
    let y = (b as f32 - 128.0) / 127.0;
    let x = y.signum() * ((1.0 + 255f32).powf(y.abs()) - 1.0) / 255.0;
    (x * 32767.0).clamp(-32768.0, 32767.0) as i16
}

/// Mono 16-bit samples at RATE from a PCM or float WAV of any rate and channel count.
pub fn decode(wav: &[u8]) -> Option<Vec<i16>> {
    if wav.len() < 12 || &wav[..4] != b"RIFF" || &wav[8..12] != b"WAVE" {
        return None;
    }
    let (mut fmt, mut data) = (None, None);
    let mut pos = 12;
    while pos + 8 <= wav.len() {
        let size = u32::from_le_bytes(wav[pos + 4..pos + 8].try_into().ok()?) as usize;
        let body = &wav[pos + 8..(pos + 8 + size).min(wav.len())];
        match &wav[pos..pos + 4] {
            b"fmt " if body.len() >= 16 => fmt = Some(body),
            b"data" => data = Some(body),
            _ => {}
        }
        pos += 8 + size + (size & 1);
    }
    let (fmt, data) = (fmt?, data?);
    let tag = u16::from_le_bytes([fmt[0], fmt[1]]);
    let ch = u16::from_le_bytes([fmt[2], fmt[3]]).max(1) as usize;
    let rate = u32::from_le_bytes([fmt[4], fmt[5], fmt[6], fmt[7]]).max(1);
    let bits = u16::from_le_bytes([fmt[14], fmt[15]]) as usize;
    // WAVE_FORMAT_EXTENSIBLE keeps the real format in its sub-format GUID.
    let tag = if tag == 0xFFFE && fmt.len() >= 26 { u16::from_le_bytes([fmt[24], fmt[25]]) } else { tag };
    let bytes = bits / 8;
    if bytes == 0 {
        return None;
    }
    let frame = bytes * ch;
    let sample = |b: &[u8]| -> f32 {
        match (tag, bits) {
            (3, 32) => f32::from_le_bytes([b[0], b[1], b[2], b[3]]),
            (1, 8) => (b[0] as f32 - 128.0) / 128.0,
            (1, 16) => i16::from_le_bytes([b[0], b[1]]) as f32 / 32768.0,
            (1, 24) => ((b[0] as i32) << 8 | (b[1] as i32) << 16 | (b[2] as i32) << 24) as f32 / 2_147_483_648.0,
            (1, 32) => i32::from_le_bytes([b[0], b[1], b[2], b[3]]) as f32 / 2_147_483_648.0,
            _ => 0.0,
        }
    };
    if !matches!((tag, bits), (3, 32) | (1, 8) | (1, 16) | (1, 24) | (1, 32)) {
        return None;
    }
    let mono: Vec<f32> = data.chunks_exact(frame).map(|f| f.chunks_exact(bytes).map(sample).sum::<f32>() / ch as f32).collect();
    Some(tidy(&resample(&mono, rate)))
}

fn resample(x: &[f32], rate: u32) -> Vec<f32> {
    if rate == RATE || x.is_empty() {
        return x.to_vec();
    }
    let step = rate as f64 / RATE as f64;
    let n = (x.len() as f64 / step) as usize;
    (0..n)
        .map(|i| {
            let p = i as f64 * step;
            let (j, f) = (p as usize, (p.fract()) as f32);
            let a = x[j.min(x.len() - 1)];
            let b = x[(j + 1).min(x.len() - 1)];
            a + (b - a) * f
        })
        .collect()
}

/// Cuts the silence at both ends, keeps at most MAX_SECS, evens out the loudness and fades
/// the edges so it never clicks.
pub(crate) fn tidy(x: &[f32]) -> Vec<i16> {
    let peak = x.iter().fold(0.0f32, |m, v| m.max(v.abs()));
    if peak < 1e-4 {
        return Vec::new();
    }
    let gate = peak * 0.06;
    let start = x.iter().position(|v| v.abs() > gate).unwrap_or(0).saturating_sub((RATE / 50) as usize);
    let end = (x.iter().rposition(|v| v.abs() > gate).unwrap_or(x.len() - 1) + (RATE / 20) as usize).min(x.len());
    let max = (MAX_SECS * RATE as f32) as usize;
    let seg = &x[start..end.min(start + max)];
    let k = 0.9 / peak;
    let fade = (RATE / 100) as usize;
    let n = seg.len();
    seg.iter()
        .enumerate()
        .map(|(i, v)| {
            let edge = (i.min(n - 1 - i) as f32 / fade as f32).min(1.0);
            (v * k * edge * 32767.0).clamp(-32767.0, 32767.0) as i16
        })
        .collect()
}

/// Mono 16-bit WAV file bytes.
pub fn encode(s: &[i16]) -> Vec<u8> {
    let data = s.len() as u32 * 2;
    let mut v = Vec::with_capacity(44 + data as usize);
    v.extend_from_slice(b"RIFF");
    v.extend_from_slice(&(36 + data).to_le_bytes());
    v.extend_from_slice(b"WAVEfmt ");
    v.extend_from_slice(&16u32.to_le_bytes());
    v.extend_from_slice(&1u16.to_le_bytes());
    v.extend_from_slice(&1u16.to_le_bytes());
    v.extend_from_slice(&RATE.to_le_bytes());
    v.extend_from_slice(&(RATE * 2).to_le_bytes());
    v.extend_from_slice(&2u16.to_le_bytes());
    v.extend_from_slice(&16u16.to_le_bytes());
    v.extend_from_slice(b"data");
    v.extend_from_slice(&data.to_le_bytes());
    for x in s {
        v.extend_from_slice(&x.to_le_bytes());
    }
    v
}

/// Microphone recording into one buffer of up to MAX_SECS.
struct Recorder {
    dev: HWAVEIN,
    hdr: Box<WAVEHDR>,
    buf: Box<[i16]>,
    started: Instant,
}

impl Recorder {
    fn start() -> Option<Recorder> {
        let fmt = WAVEFORMATEX {
            wFormatTag: WAVE_FORMAT_PCM as u16,
            nChannels: 1,
            nSamplesPerSec: RATE,
            nAvgBytesPerSec: RATE * 2,
            nBlockAlign: 2,
            wBitsPerSample: 16,
            cbSize: 0,
        };
        let mut buf: Box<[i16]> = vec![0i16; (MAX_SECS * RATE as f32) as usize].into_boxed_slice();
        // SAFETY: the buffer and header are boxed, so they stay put until `finish` unprepares them.
        unsafe {
            let mut dev: HWAVEIN = std::mem::zeroed();
            if waveInOpen(&mut dev, WAVE_MAPPER, &fmt, 0, 0, 0) != 0 {
                return None;
            }
            let mut hdr: Box<WAVEHDR> = Box::new(std::mem::zeroed());
            hdr.lpData = buf.as_mut_ptr() as *mut u8;
            hdr.dwBufferLength = (buf.len() * 2) as u32;
            let size = std::mem::size_of::<WAVEHDR>() as u32;
            if waveInPrepareHeader(dev, &mut *hdr, size) != 0 || waveInAddBuffer(dev, &mut *hdr, size) != 0 || waveInStart(dev) != 0 {
                waveInClose(dev);
                return None;
            }
            Some(Recorder { dev, hdr, buf, started: Instant::now() })
        }
    }

    fn full(&self) -> bool {
        self.hdr.dwFlags & WHDR_DONE != 0
    }

    /// Stops and returns what was recorded.
    fn finish(mut self) -> Vec<i16> {
        // SAFETY: same device and header as in `start`.
        unsafe {
            waveInReset(self.dev);
            let n = (self.hdr.dwBytesRecorded / 2) as usize;
            waveInUnprepareHeader(self.dev, &mut *self.hdr, std::mem::size_of::<WAVEHDR>() as u32);
            waveInClose(self.dev);
            let raw: Vec<f32> = self.buf[..n.min(self.buf.len())].iter().map(|v| *v as f32 / 32768.0).collect();
            tidy(&raw)
        }
    }
}

const COLS: i32 = 7;
const W: i32 = 8 * 2 + COLS * 116 + (COLS - 1) * 6;
const CARD: (i32, i32) = (116, 66);
const GRID: (i32, i32) = (8, 62);
type Rect = (i32, i32, i32, i32);

pub(crate) fn size() -> (i32, i32) {
    (W, height())
}

fn height() -> i32 {
    let rows = (ACTIONS.len() as i32 + COLS - 1) / COLS;
    GRID.1 + rows * (CARD.1 + 6) + 6
}

fn card(i: usize) -> Rect {
    let (c, r) = (i as i32 % COLS, i as i32 / COLS);
    (GRID.0 + c * (CARD.0 + 6), GRID.1 + r * (CARD.1 + 6), CARD.0, CARD.1)
}

/// The four buttons of a card: record, upload, play, reset.
fn buttons(i: usize) -> [Rect; 4] {
    let c = card(i);
    let (y, bw) = (c.1 + c.3 - 19, 25);
    std::array::from_fn(|k| (c.0 + 5 + k as i32 * (bw + 3), y, bw, 15))
}

/// The sound switch and the volume steps on the row under the header.
const MUTE_BTN: Rect = (W - 300, 41, 84, 16);
const VOLUMES: [&str; 4] = ["Nhỏ", "Vừa", "To", "Rất to"];

fn vol_btn(i: u32) -> Rect {
    (W - 210 + i as i32 * 50, 41, 46, 16)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Hit {
    Record(usize),
    Upload(usize),
    Play(usize),
    Reset(usize),
    /// Sound on or off, and the four volume steps.
    Mute,
    Volume(u32),
    Close,
    Header,
}

fn inside(r: Rect, x: i32, y: i32) -> bool {
    x >= r.0 && y >= r.1 && x < r.0 + r.2 && y < r.1 + r.3
}

fn hit(x: i32, y: i32) -> Option<Hit> {
    if inside((W - 22, 7, 15, 15), x, y) {
        return Some(Hit::Close);
    }
    if (0..38).contains(&y) {
        return Some(Hit::Header);
    }
    if inside(MUTE_BTN, x, y) {
        return Some(Hit::Mute);
    }
    if let Some(i) = (0..4).find(|&i| inside(vol_btn(i), x, y)) {
        return Some(Hit::Volume(i));
    }
    for i in 0..ACTIONS.len() {
        let b = buttons(i);
        let make = [Hit::Record(i), Hit::Upload(i), Hit::Play(i), Hit::Reset(i)];
        for k in 0..4 {
            if inside(b[k], x, y) {
                return Some(make[k]);
            }
        }
    }
    None
}

struct Ui {
    win: PetWindow,
    dib: Dib,
    p: i32,
    h: i32,
    font: HFONT,
    bold: HFONT,
    big: HFONT,
    logo: (usize, usize, Vec<u32>),
    pics: Vec<(usize, usize, Vec<u32>)>,
    tabs: TabRow,
}

impl Ui {
    fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, c: u32) {
        let hh = self.h;
        let px = self.dib.buffer();
        for yy in y.max(0)..(y + h).min(hh) {
            for xx in x.max(0)..(x + w).min(W) {
                px[(yy * W + xx) as usize] = 0xFF00_0000 | c;
            }
        }
    }

    fn panel(&mut self, (x, y, w, h): Rect, fill: u32, line: u32, shadow: Option<u32>) {
        if let Some(s) = shadow {
            self.rect(x + 2, y + h, w - 2, 2, s);
            self.rect(x + w, y + 2, 2, h - 2, s);
        }
        self.rect(x + 1, y, w - 2, h, line);
        self.rect(x, y + 1, w, h - 2, line);
        self.rect(x + 1, y + 1, w - 2, h - 2, fill);
    }

    fn text(&self, s: &str, r: Rect, font: HFONT, color: u32) {
        win::draw_text(self.dib.dc(), font, s, RECT { left: r.0, top: r.1, right: r.0 + r.2, bottom: r.1 + r.3 }, color);
    }

    fn center(&self, s: &str, (x, y, w, h): Rect, font: HFONT, color: u32) {
        let (tw, th) = win::measure_text(self.dib.dc(), font, s, w);
        self.text(s, (x + (w - tw) / 2, y + (h - th) / 2, tw + 2, th), font, color);
    }

    fn draw(&mut self, custom: &[bool], recording: Option<(usize, f32)>, hover: Option<Hit>, tab_hover: Option<Tab>, (on, volume): (bool, u32), note: &str) {
        let h = self.h;
        self.rect(0, 0, W, h, BG);
        self.rect(0, 0, W, 38, PINK);
        self.rect(0, 34, W, 4, PINK_D);
        for x in (0..W).step_by(8) {
            self.rect(x, 31, 4, 2, PINK_L);
        }
        self.panel((W - 22, 7, 15, 15), if hover == Some(Hit::Close) { RED } else { PINK_L }, INK, None);
        let n = (W * h) as usize;
        self.tabs.paint(&mut self.dib.buffer()[..n], W, tab_hover);
        let hot = hover == Some(Hit::Mute);
        let (fill, dark) = if on { (GREEN, GREEN_D) } else { (0xE0D8D0, 0xC8BEB4) };
        self.panel(MUTE_BTN, if hot { 0xFFF6D8 } else { fill }, INK, None);
        self.rect(MUTE_BTN.0 + 2, MUTE_BTN.1 + MUTE_BTN.3 - 3, MUTE_BTN.2 - 4, 2, dark);
        let step = volume.div_ceil(25).clamp(1, 4) - 1;
        for i in 0..4 {
            let b = vol_btn(i);
            let hot = hover == Some(Hit::Volume(i));
            let (fill, dark) = if i == step { (YELLOW, YELLOW_D) } else { (WHITE, 0xE8D8B8) };
            self.panel(b, if hot { 0xFFF6D8 } else { fill }, INK, None);
            self.rect(b.0 + 2, b.1 + b.3 - 3, b.2 - 4, 2, dark);
        }
        for i in 0..ACTIONS.len() {
            let c = card(i);
            let rec = recording.is_some_and(|(r, _)| r == i);
            self.panel(c, if rec { 0xFFE8EE } else { WHITE }, if rec { RED } else { INK }, Some(0xE8D8B8));
            self.panel((c.0 + 4, c.1 + 4, 36, 36), SKY, SKY_D, None);
            let b = buttons(i);
            let colors = [(if rec { RED } else { PINK_L }, PINK_D), (YELLOW, YELLOW_D), (GREEN, GREEN_D), (0xE0D8D0, 0xC8BEB4)];
            for k in 0..4 {
                let hot = matches!((k, hover), (0, Some(Hit::Record(j))) | (1, Some(Hit::Upload(j))) | (2, Some(Hit::Play(j))) | (3, Some(Hit::Reset(j))) if j == i);
                let (fill, dark) = colors[k];
                self.panel(b[k], if hot { 0xFFF6D8 } else { fill }, INK, None);
                self.rect(b[k].0 + 2, b[k].1 + b[k].3 - 3, b[k].2 - 4, 2, dark);
            }
        }
        self.text("Âm thanh", (38, 2, 260, 18), self.big, WHITE);
        self.tabs.label(self.dib.dc(), self.font);
        self.text("×", (W - 18, 6, 12, 14), self.bold, INK);
        self.text(note, (10, 43, W - 320, 14), self.font, SOFT);
        self.center(if on { "Âm thanh: Bật" } else { "Âm thanh: Tắt" }, (MUTE_BTN.0, MUTE_BTN.1, MUTE_BTN.2, MUTE_BTN.3 - 2), self.font, INK);
        for (i, label) in VOLUMES.iter().enumerate() {
            let b = vol_btn(i as u32);
            self.center(label, (b.0, b.1, b.2, b.3 - 2), self.font, INK);
        }
        for (i, (_, _, name, _)) in ACTIONS.iter().enumerate() {
            let c = card(i);
            self.text(name, (c.0 + 44, c.1 + 6, c.2 - 48, 14), self.bold, INK);
            let status = match recording {
                Some((r, t)) if r == i => format!("Đang ghi {:.1}s", t),
                _ if custom[i] => "Giọng tự ghi".to_string(),
                _ => "Âm gốc".to_string(),
            };
            self.text(&status, (c.0 + 44, c.1 + 22, c.2 - 48, 14), self.font, if custom[i] { GREEN_D } else { SOFT });
            let b = buttons(i);
            let rec = recording.is_some_and(|(r, _)| r == i);
            for (k, label) in [if rec { "Dừng" } else { "Ghi" }, "Tải", "Nghe", "Xoá"].iter().enumerate() {
                self.center(label, (b[k].0, b[k].1, b[k].2, b[k].3 - 2), self.font, INK);
            }
        }
        let p = self.p as usize;
        let (ww, wh) = (W as usize * p, h as usize * p);
        let low: Vec<u32> = self.dib.buffer()[..(W * h) as usize].iter().map(|c| c | 0xFF00_0000).collect();
        let logo = self.logo.clone();
        let buf = self.win.buffer();
        for y in 0..wh {
            let src = &low[(y / p) * W as usize..];
            for (x, o) in buf[y * ww..(y + 1) * ww].iter_mut().enumerate() {
                *o = src[x / p];
            }
        }
        for (cx, cy) in [(0, 0), (W - 1, 0), (0, h - 1), (W - 1, h - 1)] {
            for yy in 0..p {
                for xx in 0..p {
                    buf[(cy as usize * p + yy) * ww + cx as usize * p + xx] = 0;
                }
            }
        }
        blend(buf, ww, &logo, 8 * p, 4 * p);
        // Each action shows the pet itself doing it.
        for (i, pic) in self.pics.iter().enumerate() {
            let c = card(i);
            let (bx, by) = ((c.0 + 4) as usize * p, (c.1 + 4) as usize * p);
            let (pw, ph, _) = pic;
            let side = 36 * p;
            blend(buf, ww, pic, bx + side.saturating_sub(*pw) / 2, by + side.saturating_sub(*ph) / 2);
        }
    }
}

fn save(id: &str, s: &[i16]) -> std::io::Result<()> {
    std::fs::create_dir_all(dir())?;
    std::fs::write(file(id), encode(s))
}

/// The sound window: sound on or off, the volume, and the pet's voices. `ch` draws the action
/// pictures. `sound` plays previews and gets the new voices and settings right away; `on` and
/// `volume` (0..100) are the saved settings. `at`: center of the tab window this one replaces.
/// Gives the tab to open next, if one was clicked.
pub fn run(ch: &Character, sound: &mut Sound, on: &mut bool, volume: &mut u32, at: Option<(i32, i32)>) -> Switch {
    let h = height();
    let p = tabs::scale();
    let (sw, sh) = (W * p, h * p);
    let (mut wx, mut wy) = tabs::origin(at, sw, sh);
    let mut window = PetWindow::create(WinKind::Dialog);
    window.set_title("Âm thanh");
    window.resize(sw, sh);
    let hwnd = window.hwnd as usize;
    let pics = ACTIONS.iter().map(|(_, _, _, k)| ch.mini(*k, 34 * p as usize)).collect();
    let dib = Dib::new(W, h);
    let font = win::pixel_font(10, false);
    let tabs = TabRow::new(dib.dc(), font, 38, Tab::Sound);
    let mut ui = Ui {
        win: window,
        tabs,
        dib,
        p,
        h,
        font,
        bold: win::pixel_font(10, true),
        big: win::pixel_font(15, true),
        logo: Character::cat(0).mini(Key::Happy, 28 * p as usize),
        pics,
    };
    let load = |id: &str| std::fs::read(file(id)).ok().and_then(|b| decode(&b));
    let mut voices: Vec<Option<Vec<i16>>> = ACTIONS.iter().map(|(_, id, _, _)| load(id)).collect();
    let mut rec: Option<(usize, Recorder)> = None;
    let mut note = String::from("Ghi: ghi âm · Tải: file WAV · Nghe: nghe thử · Xoá: về âm gốc");
    let (mut others, mut drag, mut hover, mut dirty, mut shown) = (Vec::new(), None::<(f32, f32)>, None, true, false);
    let mut tick = Instant::now();
    let mut switch: Switch = None;
    let mut tab_hover = None;
    loop {
        if !win::pump() {
            win::post_quit();
            break;
        }
        let c = win::cursor();
        let (ux, uy) = ((c.0 as i32 - wx).div_euclid(p), (c.1 as i32 - wy).div_euclid(p));
        let mut done = false;
        let mut stop_rec = rec.as_ref().is_some_and(|(_, r)| r.full());
        for ev in win::take_events() {
            if ev.hwnd != hwnd {
                others.push(ev);
                continue;
            }
            dirty = true;
            match ev.kind {
                EvKind::LDown if ui.tabs.hit(ux, uy).is_some() => {
                    switch = ui.tabs.hit(ux, uy).map(|t| (t, (wx + sw / 2, wy + sh / 2)));
                    done = true;
                }
                EvKind::LDown => match hit(ux, uy) {
                    Some(Hit::Header) => drag = Some((c.0 - wx as f32, c.1 - wy as f32)),
                    Some(Hit::Close) => done = true,
                    Some(Hit::Mute) => {
                        *on = !*on;
                        sound.enabled = *on;
                        sound.preview_sfx(Sfx::Boing);
                    }
                    Some(Hit::Volume(i)) => {
                        *volume = (i + 1) * 25;
                        sound.set_volume(*volume as f32 / 100.0);
                        sound.preview_sfx(Sfx::Boing);
                    }
                    Some(Hit::Record(i)) => {
                        if rec.as_ref().is_some_and(|(r, _)| *r == i) {
                            stop_rec = true;
                        } else if rec.is_none() {
                            match Recorder::start() {
                                Some(r) => {
                                    sound.stop();
                                    rec = Some((i, r));
                                    note = format!("Đang ghi \"{}\": nói vào micro, bấm Dừng khi xong.", ACTIONS[i].2);
                                }
                                None => note = "Không mở được micro. Kiểm tra micro và quyền Micro trong Cài đặt Windows.".into(),
                            }
                        }
                    }
                    Some(Hit::Upload(i)) => {
                        if let Some(path) = win::open_wav_dialog(ui.win.hwnd) {
                            match std::fs::read(&path).ok().and_then(|b| decode(&b)).filter(|s| !s.is_empty()) {
                                Some(s) => {
                                    note = match save(ACTIONS[i].1, &s) {
                                        Ok(()) => format!("Đã dùng file cho \"{}\".", ACTIONS[i].2),
                                        Err(e) => format!("Không lưu được: {e}"),
                                    };
                                    sound.set_custom(ACTIONS[i].0, Some(Arc::from(s.clone())));
                                    voices[i] = Some(s);
                                }
                                None => note = "File không đọc được: hãy chọn file WAV (không nén).".into(),
                            }
                        }
                    }
                    Some(Hit::Play(i)) => match &voices[i] {
                        Some(s) => sound.preview(Arc::from(s.clone())),
                        None => sound.preview_sfx(ACTIONS[i].0),
                    },
                    Some(Hit::Reset(i)) => {
                        let _ = std::fs::remove_file(file(ACTIONS[i].1));
                        voices[i] = None;
                        sound.set_custom(ACTIONS[i].0, None);
                        note = format!("\"{}\" dùng lại âm gốc.", ACTIONS[i].2);
                    }
                    None => {}
                },
                EvKind::Move => {
                    if let Some((ox, oy)) = drag {
                        wx = (c.0 - ox) as i32;
                        wy = (c.1 - oy) as i32;
                        ui.win.move_to(wx, wy);
                    }
                }
                EvKind::LUp | EvKind::CaptureLost => drag = None,
                EvKind::Escape | EvKind::Close => done = true,
                _ => {}
            }
        }
        if stop_rec || (done && rec.is_some()) {
            if let Some((i, r)) = rec.take() {
                let s = r.finish();
                if s.len() < (RATE / 10) as usize {
                    note = "Không nghe thấy gì, hãy thử ghi lại.".into();
                } else {
                    note = match save(ACTIONS[i].1, &s) {
                        Ok(()) => format!("Đã lưu giọng cho \"{}\" ({:.1}s).", ACTIONS[i].2, s.len() as f32 / RATE as f32),
                        Err(e) => format!("Không lưu được: {e}"),
                    };
                    sound.set_custom(ACTIONS[i].0, Some(Arc::from(s.clone())));
                    voices[i] = Some(s);
                }
                dirty = true;
            }
        }
        if done {
            break;
        }
        let hv = hit(ux, uy).filter(|h| *h != Hit::Header);
        let th = ui.tabs.hit(ux, uy);
        if hv != hover || th != tab_hover {
            hover = hv;
            tab_hover = th;
            dirty = true;
        }
        if rec.is_some() && tick.elapsed() > Duration::from_millis(100) {
            tick = Instant::now();
            dirty = true;
        }
        if dirty {
            dirty = false;
            let custom: Vec<bool> = voices.iter().map(|v| v.is_some()).collect();
            let r = rec.as_ref().map(|(i, r)| (*i, r.started.elapsed().as_secs_f32()));
            ui.draw(&custom, r, hover, tab_hover, (*on, *volume), &note);
            ui.win.present(wx, wy);
            if !shown {
                shown = true;
                ui.win.activate();
            }
        }
        std::thread::sleep(Duration::from_millis(16));
    }
    for f in [ui.font, ui.bold, ui.big] {
        win::delete_font(f);
    }
    drop(ui);
    win::requeue(others);
    switch
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wav_files_of_any_common_format_decode() {
        // 44.1 kHz stereo 16-bit with a quiet lead-in.
        let mut raw = Vec::new();
        for i in 0..44100 {
            let v = if i < 8000 { 0.0 } else { (i as f32 * 0.05).sin() * 0.5 };
            let s = (v * 32767.0) as i16;
            raw.extend_from_slice(&s.to_le_bytes());
            raw.extend_from_slice(&s.to_le_bytes());
        }
        let mut wav = Vec::new();
        wav.extend_from_slice(b"RIFF");
        wav.extend_from_slice(&(36 + raw.len() as u32).to_le_bytes());
        wav.extend_from_slice(b"WAVEfmt ");
        wav.extend_from_slice(&16u32.to_le_bytes());
        wav.extend_from_slice(&1u16.to_le_bytes());
        wav.extend_from_slice(&2u16.to_le_bytes());
        wav.extend_from_slice(&44100u32.to_le_bytes());
        wav.extend_from_slice(&(44100u32 * 4).to_le_bytes());
        wav.extend_from_slice(&4u16.to_le_bytes());
        wav.extend_from_slice(&16u16.to_le_bytes());
        wav.extend_from_slice(b"data");
        wav.extend_from_slice(&(raw.len() as u32).to_le_bytes());
        wav.extend_from_slice(&raw);
        let s = decode(&wav).unwrap();
        // Resampled to 22 kHz, the silent start trimmed, loud enough.
        let secs = s.len() as f32 / RATE as f32;
        assert!((0.75..0.9).contains(&secs), "{secs}");
        assert!(s.iter().map(|v| v.unsigned_abs()).max().unwrap() > 25_000);
        // Our own files read back the same.
        assert_eq!(decode(&encode(&s)).unwrap().len(), s.len());
        assert!(decode(b"not a wav").is_none());
    }

    #[test]
    fn every_card_button_is_reachable() {
        for i in 0..ACTIONS.len() {
            let b = buttons(i);
            assert_eq!(hit(b[0].0 + 2, b[0].1 + 2), Some(Hit::Record(i)));
            assert_eq!(hit(b[3].0 + 2, b[3].1 + 2), Some(Hit::Reset(i)));
            let c = card(i);
            assert!(c.0 + c.2 <= W && c.1 + c.3 <= height());
            assert!(b[3].0 + b[3].2 <= c.0 + c.2 - 2);
        }
    }
}

#[cfg(test)]
mod live {
    use super::*;

    /// Screenshot of the voice window: `MPETS_PREVIEW=dir cargo test voice_live -- --ignored`
    #[test]
    #[ignore]
    fn voice_live() {
        let dir = std::env::var("MPETS_PREVIEW").expect("MPETS_PREVIEW");
        unsafe {
            windows_sys::Win32::UI::HiDpi::SetProcessDpiAwarenessContext(
                windows_sys::Win32::UI::HiDpi::DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
            );
        }
        let h = height();
        let shot = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(2500));
            let area = win::work_area();
            let p = crate::import::fit_scale(W, h);
            let (sw, sh) = (W * p, h * p);
            let (x, y) = ((area.left + area.right - sw) / 2, (area.top + area.bottom - sh) / 2);
            let r = RECT { left: x, top: y, right: x + sw, bottom: y + sh };
            if let Some(px) = crate::mischief::capture(r) {
                let (w, h) = ((r.right - r.left) as u32, (r.bottom - r.top) as u32);
                let img = image::RgbaImage::from_fn(w, h, |x, y| {
                    let c = px[(y * w + x) as usize];
                    image::Rgba([(c >> 16) as u8, (c >> 8) as u8, c as u8, 255])
                });
                img.save(format!("{dir}/voice.png")).unwrap();
            }
            unsafe {
                use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
                keybd_event(VK_ESCAPE as u8, 0, 0, 0);
                keybd_event(VK_ESCAPE as u8, 0, KEYEVENTF_KEYUP, 0);
            }
        });
        let ch = Character::cat_3d(1);
        let mut sound = Sound::new(false, 0.5);
        run(&ch, &mut sound, &mut true, &mut 50, None);
        shot.join().unwrap();
    }
}

#[cfg(test)]
mod pack_tests {
    use super::*;

    #[test]
    fn recordings_survive_the_trip() {
        let wave: Vec<i16> = (0..8000).map(|i| ((i as f32 * 0.05).sin() * 12000.0) as i16).collect();
        let clips = vec![(ACTIONS[0].0, Arc::from(wave.clone())), (ACTIONS[3].0, Arc::from(vec![0i16; 10]))];
        let back = unpack(&pack(&clips));
        assert_eq!(back.len(), 2);
        assert_eq!(back[0].0, ACTIONS[0].0);
        assert_eq!(back[0].1.len(), wave.len());
        let err: f32 = back[0].1.iter().zip(&wave).map(|(a, b)| (*a as f32 - *b as f32).abs()).sum::<f32>() / wave.len() as f32;
        assert!(err < 900.0, "{err}");
        assert!(unpack(&[7, 255, 255, 255, 255]).is_empty());
    }
}
