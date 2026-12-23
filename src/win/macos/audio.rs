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
