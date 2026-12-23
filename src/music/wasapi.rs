use std::collections::VecDeque;
use std::ffi::c_void;
use std::mem::transmute;
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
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

use super::{blend, title_hint, Analyzer, Groove, Reading, FPS, PLAYERS};
use crate::talk::fold;

/// The listening thread: captures the speakers' mix, keeps judging it until told to stop.
pub(super) fn listen(stop: &AtomicBool, hush: &AtomicBool, out: &Mutex<Reading>) {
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

