use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
use windows_sys::Win32::Media::Audio::{
    waveInAddBuffer, waveInClose, waveInOpen, waveInPrepareHeader, waveInReset, waveInStart, waveInUnprepareHeader,
    waveOutClose, waveOutOpen, waveOutPrepareHeader, waveOutReset, waveOutUnprepareHeader, waveOutWrite, CALLBACK_EVENT,
    HWAVEIN, HWAVEOUT, WAVEFORMATEX, WAVEHDR, WAVE_FORMAT_PCM, WAVE_MAPPER, WHDR_DONE,
};
use windows_sys::Win32::System::Threading::{CreateEventW, WaitForSingleObject};

const HDR: u32 = std::mem::size_of::<WAVEHDR>() as u32;

fn mono16(rate: u32) -> WAVEFORMATEX {
    WAVEFORMATEX {
        wFormatTag: WAVE_FORMAT_PCM as u16,
        nChannels: 1,
        nSamplesPerSec: rate,
        nAvgBytesPerSec: rate * 2,
        nBlockAlign: 2,
        wBitsPerSample: 16,
        cbSize: 0,
    }
}

/// Reads a header's flags, which the driver sets from its own thread. WAVEHDR is packed, so the
/// field is read through a raw pointer without assuming alignment.
fn done(hdr: &WAVEHDR) -> bool {
    let flags = unsafe { std::ptr::addr_of!(hdr.dwFlags).read_unaligned() };
    flags & WHDR_DONE != 0
}

/// Mono 16-bit output on the default device: a few short buffers that are refilled as they finish.
pub struct AudioOut {
    dev: HWAVEOUT,
    ev: HANDLE,
    bufs: Vec<Box<[i16; Self::LEN]>>,
    hdrs: Vec<Box<WAVEHDR>>,
    busy: [bool; Self::BUFS],
}

impl AudioOut {
    const BUFS: usize = 4;
    const LEN: usize = 1024;

    pub fn open(rate: u32) -> Option<AudioOut> {
        // SAFETY: plain winmm calls. Buffers and headers are boxed, so they stay put until Drop
        // resets the device and unprepares them.
        unsafe {
            let ev = CreateEventW(std::ptr::null(), 0, 0, std::ptr::null());
            let mut dev: HWAVEOUT = std::mem::zeroed();
            if waveOutOpen(&mut dev, WAVE_MAPPER, &mono16(rate), ev as usize, 0, CALLBACK_EVENT) != 0 {
                CloseHandle(ev);
                return None;
            }
            let mut out = AudioOut { dev, ev, bufs: Vec::new(), hdrs: Vec::new(), busy: [false; Self::BUFS] };
            for _ in 0..Self::BUFS {
                let mut buf = Box::new([0i16; Self::LEN]);
                let mut hdr: Box<WAVEHDR> = Box::new(std::mem::zeroed());
                hdr.lpData = buf.as_mut_ptr() as *mut u8;
                hdr.dwBufferLength = (Self::LEN * 2) as u32;
                waveOutPrepareHeader(dev, &mut *hdr, HDR);
                out.bufs.push(buf);
                out.hdrs.push(hdr);
            }
            Some(out)
        }
    }

    /// Whether any buffer is still queued on the device.
    pub fn playing(&mut self) -> bool {
        for i in 0..Self::BUFS {
            if self.busy[i] && done(&self.hdrs[i]) {
                self.busy[i] = false;
            }
        }
        self.busy.iter().any(|&b| b)
    }

    /// Hands each free buffer to `fill` and queues it, until `fill` returns false.
    pub fn fill(&mut self, mut fill: impl FnMut(&mut [i16]) -> bool) {
        for i in 0..Self::BUFS {
            if self.busy[i] {
                continue;
            }
            if !fill(&mut self.bufs[i][..]) {
                return;
            }
            self.hdrs[i].dwFlags &= !WHDR_DONE;
            // SAFETY: the header was prepared on this device in `open`.
            unsafe { waveOutWrite(self.dev, &mut *self.hdrs[i], HDR) };
            self.busy[i] = true;
        }
    }

    /// Sleeps until a buffer finishes or `ms` pass.
    pub fn wait(&self, ms: u32) {
        unsafe { WaitForSingleObject(self.ev, ms) };
    }
}

impl Drop for AudioOut {
    fn drop(&mut self) {
        // SAFETY: reset hands every buffer back before they are unprepared and freed.
        unsafe {
            waveOutReset(self.dev);
            for h in self.hdrs.iter_mut() {
                waveOutUnprepareHeader(self.dev, &mut **h, HDR);
            }
            waveOutClose(self.dev);
            CloseHandle(self.ev);
        }
    }
}

/// Mono 16-bit input from the default microphone, filled by the driver in `bufs` chunks of
/// `chunk` samples each. What it hears stays in memory.
pub struct MicIn {
    dev: HWAVEIN,
    bufs: Vec<(Box<WAVEHDR>, Box<[i16]>)>,
    next: usize,
}

impl MicIn {
    pub fn open(rate: u32, chunk: usize, bufs: usize) -> Option<MicIn> {
        // SAFETY: headers and buffers are boxed, so they stay put while the driver fills them.
        // Drop resets the device and unprepares them before they are freed.
        unsafe {
            let mut dev: HWAVEIN = std::mem::zeroed();
            if waveInOpen(&mut dev, WAVE_MAPPER, &mono16(rate), 0, 0, 0) != 0 {
                return None;
            }
            let mut mic = MicIn { dev, bufs: Vec::with_capacity(bufs), next: 0 };
            for _ in 0..bufs {
                let mut buf: Box<[i16]> = vec![0i16; chunk].into_boxed_slice();
                let mut hdr: Box<WAVEHDR> = Box::new(std::mem::zeroed());
                hdr.lpData = buf.as_mut_ptr() as *mut u8;
                hdr.dwBufferLength = (chunk * 2) as u32;
                if waveInPrepareHeader(dev, &mut *hdr, HDR) != 0 {
                    return None;
                }
                mic.bufs.push((hdr, buf));
                let last = mic.bufs.len() - 1;
                if waveInAddBuffer(dev, &mut *mic.bufs[last].0, HDR) != 0 {
                    return None;
                }
            }
            if waveInStart(dev) != 0 {
                return None;
            }
            Some(mic)
        }
    }

    /// Passes every chunk the driver has filled to `f`, oldest first, and queues it again.
    pub fn drain(&mut self, mut f: impl FnMut(&[i16])) {
        for _ in 0..self.bufs.len() {
            let (hdr, buf) = &mut self.bufs[self.next];
            if !done(hdr) {
                break;
            }
            let n = (hdr.dwBytesRecorded as usize / 2).min(buf.len());
            f(&buf[..n]);
            hdr.dwFlags &= !WHDR_DONE;
            hdr.dwBytesRecorded = 0;
            // SAFETY: the header is still prepared on this device.
            unsafe { waveInAddBuffer(self.dev, &mut **hdr, HDR) };
            self.next = (self.next + 1) % self.bufs.len();
        }
    }

    /// Stops and returns what the chunk being filled holds so far.
    pub fn stop(mut self) -> Vec<i16> {
        // SAFETY: reset marks the current buffer done with what it recorded.
        unsafe { waveInReset(self.dev) };
        let (hdr, buf) = &self.bufs[self.next];
        let n = (hdr.dwBytesRecorded as usize / 2).min(buf.len());
        let out = buf[..n].to_vec();
        self.close();
        out
    }

    fn close(&mut self) {
        if self.bufs.is_empty() {
            return;
        }
        // SAFETY: reset hands every buffer back before they are unprepared and freed.
        unsafe {
            waveInReset(self.dev);
            for (hdr, _) in &mut self.bufs {
                waveInUnprepareHeader(self.dev, &mut **hdr, HDR);
            }
            waveInClose(self.dev);
        }
        self.bufs.clear();
    }
}

impl Drop for MicIn {
    fn drop(&mut self) {
        self.close();
    }
}
