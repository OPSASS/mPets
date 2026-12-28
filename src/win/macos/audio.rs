use std::collections::VecDeque;
use std::ffi::c_void;
use std::ptr::null_mut;
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

use super::ffi::*;

fn mono16(rate: u32) -> AudioStreamBasicDescription {
    AudioStreamBasicDescription {
        mSampleRate: rate as f64,
        mFormatID: kAudioFormatLinearPCM,
        mFormatFlags: kAudioFormatFlagIsSignedInteger | kAudioFormatFlagIsPacked,
        mBytesPerPacket: 2,
        mFramesPerPacket: 1,
        mBytesPerFrame: 2,
        mChannelsPerFrame: 1,
        mBitsPerChannel: 16,
        mReserved: 0,
    }
}

/// Which output buffers are queued, shared with the audio queue's own thread.
struct OutState {
    busy: Mutex<Vec<bool>>,
    done: Condvar,
}

/// The buffer the queue has finished with is free again.
unsafe extern "C" fn out_done(user: *mut c_void, _q: AudioQueueRef, buf: AudioQueueBufferRef) {
    let st = unsafe { &*(user as *const OutState) };
    let i = unsafe { (*buf).mUserData } as usize;
    if let Ok(mut b) = st.busy.lock() {
        if let Some(x) = b.get_mut(i) {
            *x = false;
        }
    }
    st.done.notify_all();
}

/// Mono 16-bit output on the default device: a few short buffers that are refilled as they finish.
pub struct AudioOut {
    q: AudioQueueRef,
    bufs: Vec<AudioQueueBufferRef>,
    state: Arc<OutState>,
    started: bool,
}

impl AudioOut {
    const BUFS: usize = 4;
    const LEN: usize = 1024;

    pub fn open(rate: u32) -> Option<AudioOut> {
        let state = Arc::new(OutState { busy: Mutex::new(vec![false; Self::BUFS]), done: Condvar::new() });
        let mut q: AudioQueueRef = null_mut();
        // SAFETY: the state outlives the queue, which is disposed in Drop before the Arc goes.
        unsafe {
            let user = Arc::as_ptr(&state) as *mut c_void;
            if AudioQueueNewOutput(&mono16(rate), out_done, user, null_mut(), std::ptr::null(), 0, &mut q) != 0 {
                return None;
            }
            let mut bufs = Vec::with_capacity(Self::BUFS);
            for i in 0..Self::BUFS {
                let mut b: AudioQueueBufferRef = null_mut();
                if AudioQueueAllocateBuffer(q, (Self::LEN * 2) as u32, &mut b) != 0 {
                    AudioQueueDispose(q, 1);
                    return None;
                }
                (*b).mUserData = i as *mut c_void;
                bufs.push(b);
            }
            Some(AudioOut { q, bufs, state, started: false })
        }
    }

    /// Whether any buffer is still queued on the device.
    pub fn playing(&mut self) -> bool {
        self.state.busy.lock().map(|b| b.iter().any(|&x| x)).unwrap_or(false)
    }

    /// Hands each free buffer to `fill` and queues it, until `fill` returns false.
    pub fn fill(&mut self, mut fill: impl FnMut(&mut [i16]) -> bool) {
        // A queue that failed to start (the device was busy) keeps its buffers forever: try again,
        // or nothing would ever be heard.
        if !self.started && self.playing() {
            self.started = unsafe { AudioQueueStart(self.q, std::ptr::null()) } == 0;
        }
        for i in 0..Self::BUFS {
            if self.state.busy.lock().map(|b| b[i]).unwrap_or(true) {
                continue;
            }
            let b = self.bufs[i];
            // SAFETY: a free buffer is not used by the queue until it is enqueued again.
            let data = unsafe { std::slice::from_raw_parts_mut((*b).mAudioData as *mut i16, Self::LEN) };
            if !fill(data) {
                return;
            }
            unsafe { (*b).mAudioDataByteSize = (Self::LEN * 2) as u32 };
            if let Ok(mut busy) = self.state.busy.lock() {
                busy[i] = true;
            }
            if unsafe { AudioQueueEnqueueBuffer(self.q, b, 0, std::ptr::null()) } != 0 {
                if let Ok(mut busy) = self.state.busy.lock() {
                    busy[i] = false;
                }
                continue;
            }
            if !self.started {
                self.started = unsafe { AudioQueueStart(self.q, std::ptr::null()) } == 0;
            }
        }
    }

    /// Sleeps until a buffer finishes or `ms` pass.
    pub fn wait(&self, ms: u32) {
        if let Ok(b) = self.state.busy.lock() {
            if b.iter().any(|&x| x) {
                let _ = self.state.done.wait_timeout(b, Duration::from_millis(ms as u64));
                return;
            }
        }
        std::thread::sleep(Duration::from_millis(ms as u64));
    }
}

impl Drop for AudioOut {
    fn drop(&mut self) {
        // SAFETY: disposing stops the callbacks before the shared state is freed.
        unsafe {
            AudioQueueStop(self.q, 1);
            AudioQueueDispose(self.q, 1);
        }
    }
}

/// Filled chunks waiting for `drain`, shared with the audio queue's own thread.
struct InState {
    chunks: Mutex<VecDeque<Vec<i16>>>,
    got: Condvar,
    stopping: std::sync::atomic::AtomicBool,
}

unsafe extern "C" fn in_done(user: *mut c_void, q: AudioQueueRef, buf: AudioQueueBufferRef, _: *const c_void, _: u32, _: *const c_void) {
    let st = unsafe { &*(user as *const InState) };
    let n = unsafe { (*buf).mAudioDataByteSize } as usize / 2;
    let data = unsafe { std::slice::from_raw_parts((*buf).mAudioData as *const i16, n) }.to_vec();
    if let Ok(mut c) = st.chunks.lock() {
        // Two seconds of chunks at most, like the buffers queued with the driver on Windows.
        if c.len() > 64 {
            c.pop_front();
        }
        c.push_back(data);
    }
    st.got.notify_all();
    if !st.stopping.load(std::sync::atomic::Ordering::Relaxed) {
        unsafe { AudioQueueEnqueueBuffer(q, buf, 0, std::ptr::null()) };
    }
}

/// Mono 16-bit input from the default microphone, filled in `bufs` chunks of `chunk` samples
/// each. What it hears stays in memory.
pub struct MicIn {
    q: AudioQueueRef,
    state: Arc<InState>,
}

impl MicIn {
    pub fn open(rate: u32, chunk: usize, bufs: usize) -> Option<MicIn> {
        let state = Arc::new(InState { chunks: Mutex::new(VecDeque::new()), got: Condvar::new(), stopping: false.into() });
        let mut q: AudioQueueRef = null_mut();
        // SAFETY: the state outlives the queue, which is disposed in Drop before the Arc goes.
        unsafe {
            let user = Arc::as_ptr(&state) as *mut c_void;
            if AudioQueueNewInput(&mono16(rate), in_done, user, null_mut(), std::ptr::null(), 0, &mut q) != 0 {
                return None;
            }
            let mic = MicIn { q, state };
            for _ in 0..bufs.clamp(1, 32) {
                let mut b: AudioQueueBufferRef = null_mut();
                if AudioQueueAllocateBuffer(q, (chunk * 2) as u32, &mut b) != 0 || AudioQueueEnqueueBuffer(q, b, 0, std::ptr::null()) != 0 {
                    return None;
                }
            }
            if AudioQueueStart(q, std::ptr::null()) != 0 {
                return None;
            }
            Some(mic)
        }
    }

    /// Passes every chunk filled so far to `f`, oldest first.
    pub fn drain(&mut self, mut f: impl FnMut(&[i16])) {
        let chunks: Vec<Vec<i16>> = self.state.chunks.lock().map(|mut c| c.drain(..).collect()).unwrap_or_default();
        for c in &chunks {
            f(c);
        }
    }

    /// Stops and returns what was recorded since the last `drain`.
    pub fn stop(self) -> Vec<i16> {
        self.state.stopping.store(true, std::sync::atomic::Ordering::Relaxed);
        // A stop that is not immediate hands over the chunk being filled first.
        unsafe { AudioQueueStop(self.q, 0) };
        if let Ok(c) = self.state.chunks.lock() {
            let _ = self.state.got.wait_timeout_while(c, Duration::from_millis(300), |c| c.is_empty());
        }
        let out: Vec<i16> = self.state.chunks.lock().map(|mut c| c.drain(..).flatten().collect()).unwrap_or_default();
        out
    }
}

impl Drop for MicIn {
    fn drop(&mut self) {
        self.state.stopping.store(true, std::sync::atomic::Ordering::Relaxed);
        // SAFETY: disposing stops the callbacks before the shared state is freed.
        unsafe {
            AudioQueueStop(self.q, 1);
            AudioQueueDispose(self.q, 1);
        }
    }
}

/// Samples kept for the listener at most, about a second at 48 kHz.
const TAP_KEEP: usize = 48_000;

/// What the speakers play, heard through a Core Audio process tap (macOS 14.2 and later).
pub struct SystemTap {
    pub rate: u32,
    tap: AudioObjectID,
    agg: AudioObjectID,
    proc_id: AudioDeviceIOProcID,
    output: AudioObjectID,
    heard: *mut Mutex<VecDeque<f32>>,
    /// Leaves this app's own sounds out: Core Audio knows the app only once it has used audio.
    pub without_own: bool,
    destroy_tap: unsafe extern "C" fn(AudioObjectID) -> OSStatus,
}

// SAFETY: the Core Audio ids may be used from any thread, and the sample queue is behind a lock.
unsafe impl Send for SystemTap {}

/// Mixes each block the tap delivers down to mono and queues it for the listener.
unsafe extern "C" fn tap_proc(
    _dev: AudioObjectID,
    _now: *const c_void,
    input: *const AudioBufferList,
    _input_time: *const c_void,
    _output: *mut AudioBufferList,
    _output_time: *const c_void,
    user: *mut c_void,
) -> OSStatus {
    if input.is_null() || user.is_null() {
        return 0;
    }
    // SAFETY: Core Audio hands over a buffer list of `mNumberBuffers` float buffers, valid for
    // this call, and `user` is the queue the tap owns until the IOProc is destroyed.
    unsafe {
        let heard = &*(user as *const Mutex<VecDeque<f32>>);
        // The audio thread must never wait: a busy queue loses this block.
        let Ok(mut q) = heard.try_lock() else { return 0 };
        let n = (*input).mNumberBuffers as usize;
        let bufs = std::slice::from_raw_parts((*input).mBuffers.as_ptr(), n);
        let data = |b: &AudioBuffer| std::slice::from_raw_parts(b.mData as *const f32, b.mDataByteSize as usize / 4);
        if n == 1 && !bufs[0].mData.is_null() {
            let ch = bufs[0].mNumberChannels.max(1) as usize;
            for frame in data(&bufs[0]).chunks_exact(ch) {
                q.push_back(frame.iter().sum::<f32>() / ch as f32);
            }
        } else if n > 1 && bufs.iter().all(|b| !b.mData.is_null()) {
            let planes: Vec<&[f32]> = bufs.iter().map(|b| data(b)).collect();
            let frames = planes.iter().map(|p| p.len()).min().unwrap_or(0);
            for f in 0..frames {
                q.push_back(planes.iter().map(|p| p[f]).sum::<f32>() / n as f32);
            }
        }
        let extra = q.len().saturating_sub(TAP_KEEP);
        q.drain(..extra);
    }
    0
}

/// A global property of the audio system or of one of its objects.
unsafe fn property<T: Default>(obj: AudioObjectID, selector: u32, qual: Option<&i32>) -> Option<T> {
    let addr = AudioObjectPropertyAddress { mSelector: selector, mScope: kAudioObjectPropertyScopeGlobal, mElement: kAudioObjectPropertyElementMain };
    let mut out = T::default();
    let mut size = std::mem::size_of::<T>() as u32;
    let (qs, qp) = qual.map_or((0, std::ptr::null()), |q| (4, q as *const i32 as *const c_void));
    // SAFETY: `out` has room for `size` bytes of the property's type.
    let st = unsafe { AudioObjectGetPropertyData(obj, &addr, qs, qp, &mut size, &mut out as *mut T as *mut c_void) };
    (st == 0).then_some(out)
}

/// A CF dictionary of string keys; the values are released once it holds them.
unsafe fn cf_dict(pairs: &[(&str, CFTypeRef)]) -> CFDictionaryRef {
    let keys: Vec<CFTypeRef> = pairs.iter().map(|(k, _)| cfstr(k)).collect();
    let values: Vec<CFTypeRef> = pairs.iter().map(|(_, v)| *v).collect();
    // SAFETY: both arrays hold `pairs.len()` live CF objects.
    unsafe {
        let d = CFDictionaryCreate(
            std::ptr::null(),
            keys.as_ptr(),
            values.as_ptr(),
            pairs.len() as CFIndex,
            &kCFTypeDictionaryKeyCallBacks,
            &kCFTypeDictionaryValueCallBacks,
        );
        keys.iter().chain(values.iter()).for_each(|o| CFRelease(*o));
        d
    }
}

unsafe fn cf_int(v: i64) -> CFTypeRef {
    // SAFETY: `v` is a 64-bit integer as the type says.
    unsafe { CFNumberCreate(std::ptr::null(), kCFNumberSInt64Type, &v as *const i64 as *const c_void) }
}

/// A CF array of `items`, which it then holds alone.
unsafe fn cf_array(items: &[CFTypeRef]) -> CFTypeRef {
    // SAFETY: `items` are live CF objects.
    unsafe {
        let a = CFArrayCreate(std::ptr::null(), items.as_ptr(), items.len() as CFIndex, &kCFTypeArrayCallBacks as *const c_void);
        items.iter().for_each(|o| CFRelease(*o));
        a
    }
}

impl SystemTap {
    /// Starts hearing everything played except this app's own sounds. None before macOS 14.2,
    /// or when the system refuses.
    pub fn open() -> Option<SystemTap> {
        objc2::rc::autoreleasepool(|_| unsafe { Self::open_inner() })
    }

    unsafe fn open_inner() -> Option<SystemTap> {
        use objc2::runtime::{AnyClass, AnyObject};
        use objc2::msg_send;
        // SAFETY: the symbols are looked up at run time so the app still starts on older
        // systems, and called with the signatures Core Audio documents.
        unsafe {
            let create = dlsym(RTLD_DEFAULT, c"AudioHardwareCreateProcessTap".as_ptr());
            let destroy = dlsym(RTLD_DEFAULT, c"AudioHardwareDestroyProcessTap".as_ptr());
            let class = AnyClass::get(c"CATapDescription")?;
            if create.is_null() || destroy.is_null() {
                return None;
            }
            let create: unsafe extern "C" fn(*mut AnyObject, *mut AudioObjectID) -> OSStatus = std::mem::transmute(create);
            let destroy_tap: unsafe extern "C" fn(AudioObjectID) -> OSStatus = std::mem::transmute(destroy);

            let me = getpid();
            let own: AudioObjectID = property(kAudioObjectSystemObject, kAudioHardwarePropertyTranslatePIDToProcessObject, Some(&me)).unwrap_or(0);
            let exclude: *mut AnyObject = if own != 0 {
                let n: *mut AnyObject = msg_send![objc2::class!(NSNumber), numberWithUnsignedInt: own];
                msg_send![objc2::class!(NSArray), arrayWithObject: n]
            } else {
                msg_send![objc2::class!(NSArray), array]
            };
            let desc: *mut AnyObject = msg_send![class, alloc];
            let desc: *mut AnyObject = msg_send![desc, initStereoGlobalTapButExcludeProcesses: exclude];
            if desc.is_null() {
                return None;
            }
            let _: () = msg_send![desc, setPrivate: true];
            let _: () = msg_send![desc, setMuteBehavior: 0isize];
            let uuid: *mut AnyObject = msg_send![desc, UUID];
            let uuid = super::app::from_nsstring(msg_send![uuid, UUIDString]);
            let mut tap: AudioObjectID = 0;
            let st = create(desc, &mut tap);
            let _: () = msg_send![desc, release];
            if st != 0 || tap == 0 {
                return None;
            }
            let fmt: AudioStreamBasicDescription = property(tap, kAudioTapPropertyFormat, None).unwrap_or_default();
            if fmt.mFormatFlags & kAudioFormatFlagIsFloat == 0 || fmt.mSampleRate < 8000.0 {
                destroy_tap(tap);
                return None;
            }

            let output: AudioObjectID = property(kAudioObjectSystemObject, kAudioHardwarePropertyDefaultOutputDevice, None).unwrap_or(0);
            let out_uid = property::<usize>(output, kAudioDevicePropertyDeviceUID, None).unwrap_or(0) as CFStringRef;
            let mut pairs = vec![
                ("name", cfstr("MPets") as CFTypeRef),
                ("uid", cfstr(&format!("vn.mpets.tap.{uuid}"))),
                ("private", cf_int(1)),
                ("stacked", cf_int(0)),
                ("tapautostart", cf_int(1)),
                ("taps", cf_array(&[cf_dict(&[("uid", cfstr(&uuid)), ("drift", cf_int(1))])])),
            ];
            if !out_uid.is_null() {
                // The copied UID is handed to two dictionaries, each taking one reference.
                CFRetain(out_uid);
                pairs.push(("master", out_uid));
                pairs.push(("subdevices", cf_array(&[cf_dict(&[("uid", out_uid)])])));
            }
            let dict = cf_dict(&pairs);
            let mut agg: AudioObjectID = 0;
            let st = AudioHardwareCreateAggregateDevice(dict, &mut agg);
            CFRelease(dict);
            if st != 0 || agg == 0 {
                destroy_tap(tap);
                return None;
            }
            let heard = Box::into_raw(Box::new(Mutex::new(VecDeque::with_capacity(TAP_KEEP))));
            let mut proc_id: AudioDeviceIOProcID = null_mut();
            let ok = AudioDeviceCreateIOProcID(agg, tap_proc, heard as *mut c_void, &mut proc_id) == 0;
            if !ok || AudioDeviceStart(agg, proc_id) != 0 {
                if ok {
                    AudioDeviceDestroyIOProcID(agg, proc_id);
                }
                AudioHardwareDestroyAggregateDevice(agg);
                destroy_tap(tap);
                drop(Box::from_raw(heard));
                return None;
            }
            Some(SystemTap { rate: fmt.mSampleRate as u32, tap, agg, proc_id, output, heard, without_own: own != 0, destroy_tap })
        }
    }

    /// Hands the mono samples heard since the last call to `f`; returns how many there were.
    pub fn drain(&self, mut f: impl FnMut(&[f32])) -> usize {
        // SAFETY: the queue lives until the tap is dropped.
        let got: Vec<f32> = match unsafe { &*self.heard }.lock() {
            Ok(mut q) => q.drain(..).collect(),
            Err(_) => return 0,
        };
        f(&got);
        got.len()
    }

    /// False once the sound goes to another device, such as headphones plugged in.
    pub fn still_default(&self) -> bool {
        // SAFETY: a plain query of the system object.
        unsafe { property::<AudioObjectID>(kAudioObjectSystemObject, kAudioHardwarePropertyDefaultOutputDevice, None) }.is_some_and(|d| d == self.output)
    }
}

impl Drop for SystemTap {
    fn drop(&mut self) {
        // SAFETY: the IOProc is stopped and destroyed before the queue it writes to is freed.
        unsafe {
            AudioDeviceStop(self.agg, self.proc_id);
            AudioDeviceDestroyIOProcID(self.agg, self.proc_id);
            AudioHardwareDestroyAggregateDevice(self.agg);
            (self.destroy_tap)(self.tap);
            drop(Box::from_raw(self.heard));
        }
    }
}
