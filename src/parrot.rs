use std::sync::Arc;

use windows_sys::Win32::Media::Audio::{
    waveInAddBuffer, waveInClose, waveInOpen, waveInPrepareHeader, waveInReset, waveInStart, waveInUnprepareHeader, HWAVEIN,
    WAVEFORMATEX, WAVEHDR, WAVE_FORMAT_PCM, WAVE_MAPPER, WHDR_DONE,
};

const RATE: u32 = 22050;
/// One buffer: a tenth of a second.
const CHUNK: usize = RATE as usize / 10;
/// Buffers queued with the driver: two seconds of slack for a main loop that sleeps.
const BUFS: usize = 20;
const CHUNK_SECS: f32 = 0.1;
/// Longest phrase kept.
const MAX_PHRASE: f32 = 4.0;
/// Quiet that ends a phrase.
const END_QUIET: f32 = 0.6;
/// Loud time a phrase needs, so a cough or a knock on the desk is not one.
const MIN_VOICED: f32 = 0.3;
/// Loudness (RMS of 16-bit samples) under which nothing counts as speech, however quiet the room.
const MIN_LOUD: f32 = 500.0;
/// Seconds of pure zeros after which the microphone is taken to be blocked or muted.
const BLOCKED_AFTER: f32 = 3.0;

/// Picks phrases out of a stream of chunks: stretches clearly louder than the room's noise,
/// with a chunk of lead-in so the first sound is not cut.
pub struct Phrases {
    noise: f32,
    prev: Vec<i16>,
    cur: Vec<i16>,
    on: bool,
    voiced: f32,
    quiet: f32,
    heard: bool,
    zero_secs: f32,
}

impl Phrases {
    pub fn new() -> Self {
        Phrases { noise: 300.0, prev: Vec::new(), cur: Vec::new(), on: false, voiced: 0.0, quiet: 0.0, heard: false, zero_secs: 0.0 }
    }

    /// Takes the next chunk; returns a whole phrase when one has just ended.
    pub fn feed(&mut self, chunk: &[i16]) -> Option<Vec<i16>> {
        if chunk.iter().any(|&v| v != 0) {
            self.heard = true;
        } else {
            self.zero_secs += CHUNK_SECS;
        }
        let rms = (chunk.iter().map(|&v| (v as f32) * (v as f32)).sum::<f32>() / chunk.len().max(1) as f32).sqrt();
        let loud = rms > (self.noise * 3.0).max(MIN_LOUD);
        if !loud {
            // Falls fast and rises slowly, so it follows the room, not the speaker.
            self.noise += (rms - self.noise) * if rms < self.noise { 0.3 } else { 0.05 };
        }
        if !self.on {
            if loud {
                self.on = true;
                self.cur = std::mem::take(&mut self.prev);
                self.cur.extend_from_slice(chunk);
                self.voiced = CHUNK_SECS;
                self.quiet = 0.0;
            } else {
                self.prev.clear();
                self.prev.extend_from_slice(chunk);
            }
            return None;
        }
        self.cur.extend_from_slice(chunk);
        if loud {
            self.voiced += CHUNK_SECS;
            self.quiet = 0.0;
        } else {
            self.quiet += CHUNK_SECS;
        }
        if self.quiet >= END_QUIET || self.cur.len() as f32 >= MAX_PHRASE * RATE as f32 {
            self.on = false;
            let p = std::mem::take(&mut self.cur);
            if self.voiced >= MIN_VOICED {
                return Some(p);
            }
        }
        None
    }

    /// Drops a phrase in progress (the pet's own voice came in).
    pub fn reset(&mut self) {
        self.on = false;
        self.cur.clear();
        self.prev.clear();
    }

    /// Nothing but zeros so far: Windows keeps the microphone from apps, or it is muted.
    pub fn blocked(&self) -> bool {
        !self.heard && self.zero_secs >= BLOCKED_AFTER
    }
}

/// The parrot's ear: the default microphone, read in small chunks while the app runs.
/// What it hears stays in memory and is never written anywhere.
pub struct Ear {
    dev: HWAVEIN,
    bufs: Vec<(Box<WAVEHDR>, Box<[i16]>)>,
    next: usize,
    phrases: Phrases,
}

impl Ear {
    pub fn open() -> Option<Ear> {
        let fmt = WAVEFORMATEX {
            wFormatTag: WAVE_FORMAT_PCM as u16,
            nChannels: 1,
            nSamplesPerSec: RATE,
            nAvgBytesPerSec: RATE * 2,
            nBlockAlign: 2,
            wBitsPerSample: 16,
            cbSize: 0,
        };
        let size = std::mem::size_of::<WAVEHDR>() as u32;
        // SAFETY: headers and buffers are boxed, so they stay put while the driver fills them;
        // Drop resets the device and unprepares them before they are freed.
        unsafe {
            let mut dev: HWAVEIN = std::mem::zeroed();
            if waveInOpen(&mut dev, WAVE_MAPPER, &fmt, 0, 0, 0) != 0 {
                return None;
            }
            let mut ear = Ear { dev, bufs: Vec::with_capacity(BUFS), next: 0, phrases: Phrases::new() };
            for _ in 0..BUFS {
                let mut buf: Box<[i16]> = vec![0i16; CHUNK].into_boxed_slice();
                let mut hdr: Box<WAVEHDR> = Box::new(std::mem::zeroed());
                hdr.lpData = buf.as_mut_ptr() as *mut u8;
                hdr.dwBufferLength = (CHUNK * 2) as u32;
                if waveInPrepareHeader(dev, &mut *hdr, size) != 0 {
                    return None;
                }
                ear.bufs.push((hdr, buf));
                let last = ear.bufs.len() - 1;
                if waveInAddBuffer(dev, &mut *ear.bufs[last].0, size) != 0 {
                    return None;
                }
            }
            if waveInStart(dev) != 0 {
                return None;
            }
            Some(ear)
        }
    }

    /// Reads every chunk the driver has filled and queues it again. `deaf`: what came in is
    /// dropped (the pet's own sounds). Returns a phrase, tidied up, once one ends.
    pub fn poll(&mut self, deaf: bool) -> Option<Arc<[i16]>> {
        let size = std::mem::size_of::<WAVEHDR>() as u32;
        let mut out = None;
        for _ in 0..BUFS {
            let (hdr, buf) = &mut self.bufs[self.next];
            // SAFETY: the driver sets the flag from its own thread. WAVEHDR is packed, so the
            // field is read through a raw pointer without assuming alignment.
            let flags = unsafe { std::ptr::addr_of!(hdr.dwFlags).read_unaligned() };
            if flags & WHDR_DONE == 0 {
                break;
            }
            let n = (hdr.dwBytesRecorded as usize / 2).min(buf.len());
            if deaf {
                self.phrases.reset();
            } else if let Some(p) = self.phrases.feed(&buf[..n]) {
                let raw: Vec<f32> = p.iter().map(|&v| v as f32 / 32768.0).collect();
                let clip = crate::voice::tidy(&raw);
                if !clip.is_empty() {
                    out = Some(clip.into());
                }
            }
            hdr.dwFlags &= !WHDR_DONE;
            hdr.dwBytesRecorded = 0;
            // SAFETY: the header is still prepared on this device.
            unsafe { waveInAddBuffer(self.dev, &mut **hdr, size) };
            self.next = (self.next + 1) % BUFS;
        }
        out
    }

    pub fn blocked(&self) -> bool {
        self.phrases.blocked()
    }
}

impl Drop for Ear {
    fn drop(&mut self) {
        let size = std::mem::size_of::<WAVEHDR>() as u32;
        // SAFETY: reset hands every buffer back before they are unprepared and freed.
        unsafe {
            waveInReset(self.dev);
            for (hdr, _) in &mut self.bufs {
                waveInUnprepareHeader(self.dev, &mut **hdr, size);
            }
            waveInClose(self.dev);
        }
    }
}

/// Parrots repeat in a higher, quicker voice.
pub const PITCH: f32 = 1.25;

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(secs: f32, amp: f32) -> Vec<Vec<i16>> {
        let n = (secs / CHUNK_SECS).round() as usize;
        (0..n).map(|c| (0..CHUNK).map(|i| ((((c * CHUNK + i) as f32) * 0.07).sin() * amp) as i16).collect()).collect()
    }

    fn run(p: &mut Phrases, chunks: Vec<Vec<i16>>) -> Vec<usize> {
        chunks.iter().filter_map(|c| p.feed(c)).map(|v| v.len()).collect()
    }

    #[test]
    fn a_spoken_phrase_is_picked_out_of_room_noise() {
        let mut p = Phrases::new();
        assert!(run(&mut p, tone(2.0, 150.0)).is_empty(), "room noise alone is no phrase");
        let got = run(&mut p, [tone(1.2, 6000.0), tone(1.0, 150.0)].concat());
        assert_eq!(got.len(), 1);
        let secs = got[0] as f32 / RATE as f32;
        assert!((1.2..2.2).contains(&secs), "{secs}s");
        assert!(!p.blocked());
    }

    #[test]
    fn a_short_knock_is_no_phrase_and_a_long_talk_is_cut() {
        let mut p = Phrases::new();
        assert!(run(&mut p, [tone(1.0, 150.0), tone(0.1, 9000.0), tone(1.0, 150.0)].concat()).is_empty());
        let got = run(&mut p, [tone(9.0, 6000.0), tone(1.0, 150.0)].concat());
        assert!(!got.is_empty() && got.iter().all(|&n| n as f32 <= (MAX_PHRASE + 0.2) * RATE as f32), "{got:?}");
    }

    #[test]
    fn nothing_but_zeros_means_the_microphone_is_blocked() {
        let mut p = Phrases::new();
        run(&mut p, vec![vec![0; CHUNK]; 40]);
        assert!(p.blocked());
    }
}
