#![allow(non_upper_case_globals, non_camel_case_types, non_snake_case, dead_code)]

use std::ffi::{c_char, c_int, c_long, c_void};

use objc2::encode::{Encode, Encoding, RefEncode};

pub type CFTypeRef = *const c_void;
pub type CFStringRef = *const c_void;
pub type CFDictionaryRef = *const c_void;
pub type CFArrayRef = *const c_void;
pub type CFNumberRef = *const c_void;
pub type CFBooleanRef = *const c_void;
pub type CFDataRef = *const c_void;
pub type CFAttributedStringRef = *const c_void;
pub type CFErrorRef = *mut c_void;
pub type CFIndex = isize;
pub type CGContextRef = *mut c_void;
pub type CGImageRef = *mut c_void;
pub type CGColorRef = *mut c_void;
pub type CGColorSpaceRef = *mut c_void;
pub type CGPathRef = *mut c_void;
pub type CGEventRef = *mut c_void;
pub type CTFontRef = *mut c_void;
pub type CTFramesetterRef = *mut c_void;
pub type CTFrameRef = *mut c_void;
pub type SecKeyRef = *mut c_void;
pub type AudioQueueRef = *mut c_void;
pub type OSStatus = i32;

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CGPoint {
    pub x: f64,
    pub y: f64,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CGSize {
    pub width: f64,
    pub height: f64,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CGRect {
    pub origin: CGPoint,
    pub size: CGSize,
}

impl CGRect {
    pub fn new(x: f64, y: f64, w: f64, h: f64) -> CGRect {
        CGRect { origin: CGPoint { x, y }, size: CGSize { width: w, height: h } }
    }
}

unsafe impl Encode for CGPoint {
    const ENCODING: Encoding = Encoding::Struct("CGPoint", &[f64::ENCODING, f64::ENCODING]);
}
unsafe impl RefEncode for CGPoint {
    const ENCODING_REF: Encoding = Encoding::Pointer(&Self::ENCODING);
}
unsafe impl Encode for CGSize {
    const ENCODING: Encoding = Encoding::Struct("CGSize", &[f64::ENCODING, f64::ENCODING]);
}
unsafe impl RefEncode for CGSize {
    const ENCODING_REF: Encoding = Encoding::Pointer(&Self::ENCODING);
}
/// A run of UTF-16 units in a text, as the text input system passes it.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct NSRange {
    pub location: usize,
    pub length: usize,
}

/// `NSNotFound`: no such position.
pub const NS_NOT_FOUND: usize = isize::MAX as usize;

unsafe impl Encode for NSRange {
    const ENCODING: Encoding = Encoding::Struct("_NSRange", &[usize::ENCODING, usize::ENCODING]);
}
unsafe impl RefEncode for NSRange {
    const ENCODING_REF: Encoding = Encoding::Pointer(&Self::ENCODING);
}
unsafe impl Encode for CGRect {
    const ENCODING: Encoding = Encoding::Struct("CGRect", &[CGPoint::ENCODING, CGSize::ENCODING]);
}
unsafe impl RefEncode for CGRect {
    const ENCODING_REF: Encoding = Encoding::Pointer(&Self::ENCODING);
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct CFRange {
    pub location: CFIndex,
    pub length: CFIndex,
}

#[repr(C)]
pub struct CFDictionaryKeyCallBacks {
    _private: [u8; 0],
}
#[repr(C)]
pub struct CFDictionaryValueCallBacks {
    _private: [u8; 0],
}

pub const kCFStringEncodingUTF8: u32 = 0x0800_0100;
pub const kCFNumberSInt64Type: CFIndex = 4;
pub const kCFNumberFloat64Type: CFIndex = 6;

// The Objective-C classes used through objc2 (NSApplication, NSWindow, NSString...) are only
// found at run time when these frameworks are loaded.
#[link(name = "AppKit", kind = "framework")]
unsafe extern "C" {
    pub static NSApp: *mut c_void;
}

#[link(name = "Foundation", kind = "framework")]
unsafe extern "C" {
    pub static NSFoundationVersionNumber: f64;
}

#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    pub static kCFTypeDictionaryKeyCallBacks: CFDictionaryKeyCallBacks;
    pub static kCFTypeDictionaryValueCallBacks: CFDictionaryValueCallBacks;
    pub static kCFBooleanTrue: CFBooleanRef;
    pub static kCFBooleanFalse: CFBooleanRef;
    pub fn CFRelease(cf: CFTypeRef);
    pub fn CFRetain(cf: CFTypeRef) -> CFTypeRef;
    pub fn CFStringCreateWithBytes(alloc: CFTypeRef, bytes: *const u8, len: CFIndex, enc: u32, external: u8) -> CFStringRef;
    pub fn CFStringGetLength(s: CFStringRef) -> CFIndex;
    pub fn CFStringGetCString(s: CFStringRef, buf: *mut c_char, size: CFIndex, enc: u32) -> u8;
    pub fn CFDictionaryCreate(
        alloc: CFTypeRef,
        keys: *const CFTypeRef,
        values: *const CFTypeRef,
        n: CFIndex,
        kcb: *const CFDictionaryKeyCallBacks,
        vcb: *const CFDictionaryValueCallBacks,
    ) -> CFDictionaryRef;
    pub fn CFDictionaryGetValue(d: CFDictionaryRef, key: CFTypeRef) -> CFTypeRef;
    pub fn CFArrayGetCount(a: CFArrayRef) -> CFIndex;
    pub fn CFArrayGetValueAtIndex(a: CFArrayRef, i: CFIndex) -> CFTypeRef;
    pub fn CFNumberGetValue(n: CFNumberRef, kind: CFIndex, out: *mut c_void) -> u8;
    pub fn CFBooleanGetValue(b: CFBooleanRef) -> u8;
    pub fn CFAttributedStringCreate(alloc: CFTypeRef, s: CFStringRef, attrs: CFDictionaryRef) -> CFAttributedStringRef;
    pub fn CFDataCreate(alloc: CFTypeRef, bytes: *const u8, len: CFIndex) -> CFDataRef;
    pub fn CFURLCreateFromFileSystemRepresentation(alloc: CFTypeRef, path: *const u8, len: CFIndex, dir: u8) -> CFTypeRef;
    pub fn CFURLGetFileSystemRepresentation(url: CFTypeRef, absolute: u8, out: *mut u8, max: CFIndex) -> u8;
    pub fn CFRunLoopGetMain() -> *mut c_void;
    pub fn CFRunLoopWakeUp(rl: *mut c_void);
    pub static kCFTypeArrayCallBacks: c_void;
    pub fn CFArrayCreate(alloc: CFTypeRef, values: *const CFTypeRef, n: CFIndex, cb: *const c_void) -> CFArrayRef;
    pub fn CFNumberCreate(alloc: CFTypeRef, kind: CFIndex, value: *const c_void) -> CFNumberRef;
}

pub const kCGImageAlphaPremultipliedFirst: u32 = 2;
pub const kCGBitmapByteOrder32Little: u32 = 2 << 12;
pub const kCGWindowListOptionOnScreenOnly: u32 = 1 << 0;
pub const kCGWindowListOptionIncludingWindow: u32 = 1 << 3;
pub const kCGWindowListExcludeDesktopElements: u32 = 1 << 4;
pub const kCGNullWindowID: u32 = 0;
pub const kCGWindowImageDefault: u32 = 0;
pub const kCGEventSourceStateCombinedSessionState: i32 = 0;
pub const kCGEventSourceStateHIDSystemState: i32 = 1;
pub const kCGAnyInputEventType: u32 = !0;

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    pub static kCGWindowNumber: CFStringRef;
    pub static kCGWindowLayer: CFStringRef;
    pub static kCGWindowBounds: CFStringRef;
    pub static kCGWindowOwnerPID: CFStringRef;
    pub static kCGWindowOwnerName: CFStringRef;
    pub static kCGWindowName: CFStringRef;
    pub static kCGWindowAlpha: CFStringRef;
    pub static kCGWindowIsOnscreen: CFStringRef;
    pub fn CGColorSpaceCreateDeviceRGB() -> CGColorSpaceRef;
    pub fn CGColorSpaceRelease(cs: CGColorSpaceRef);
    pub fn CGBitmapContextCreate(
        data: *mut c_void,
        w: usize,
        h: usize,
        bits: usize,
        stride: usize,
        cs: CGColorSpaceRef,
        info: u32,
    ) -> CGContextRef;
    pub fn CGBitmapContextCreateImage(ctx: CGContextRef) -> CGImageRef;
    pub fn CGBitmapContextGetHeight(ctx: CGContextRef) -> usize;
    pub fn CGContextRelease(ctx: CGContextRef);
    pub fn CGContextSaveGState(ctx: CGContextRef);
    pub fn CGContextRestoreGState(ctx: CGContextRef);
    pub fn CGContextClipToRect(ctx: CGContextRef, r: CGRect);
    pub fn CGContextSetShouldAntialias(ctx: CGContextRef, on: bool);
    pub fn CGContextSetShouldSmoothFonts(ctx: CGContextRef, on: bool);
    pub fn CGContextSetTextMatrix(ctx: CGContextRef, t: CGAffineTransform);
    pub fn CGContextDrawImage(ctx: CGContextRef, r: CGRect, img: CGImageRef);
    pub fn CGImageRelease(img: CGImageRef);
    pub fn CGImageCreate(
        w: usize,
        h: usize,
        bits: usize,
        bpp: usize,
        stride: usize,
        cs: CGColorSpaceRef,
        info: u32,
        provider: *mut c_void,
        decode: *const f64,
        interpolate: bool,
        intent: i32,
    ) -> CGImageRef;
    pub fn CGDataProviderCreateWithData(info: *mut c_void, data: *const c_void, size: usize, release: Option<unsafe extern "C" fn(*mut c_void, *const c_void, usize)>) -> *mut c_void;
    pub fn CGDataProviderCreateWithCFData(data: CFDataRef) -> *mut c_void;
    pub fn CGDataProviderRelease(p: *mut c_void);
    pub fn CGColorCreateSRGB(r: f64, g: f64, b: f64, a: f64) -> CGColorRef;
    pub fn CGColorRelease(c: CGColorRef);
    pub fn CGPathCreateWithRect(r: CGRect, t: *const CGAffineTransform) -> CGPathRef;
    pub fn CGPathCreateMutable() -> CGPathRef;
    pub fn CGPathAddRect(p: CGPathRef, t: *const CGAffineTransform, r: CGRect);
    pub fn CGPathAddEllipseInRect(p: CGPathRef, t: *const CGAffineTransform, r: CGRect);
    pub fn CGPathRelease(p: CGPathRef);
    pub fn CGEventCreate(src: *mut c_void) -> CGEventRef;
    pub fn CGEventGetLocation(e: CGEventRef) -> CGPoint;
    pub fn CGWarpMouseCursorPosition(p: CGPoint) -> i32;
    pub fn CGAssociateMouseAndMouseCursorPosition(connected: bool) -> i32;
    pub fn CGEventSourceSecondsSinceLastEventType(state: i32, kind: u32) -> f64;
    pub fn CGEventSourceButtonState(state: i32, button: u32) -> bool;
    pub fn CGWindowListCopyWindowInfo(opt: u32, rel: u32) -> CFArrayRef;
    pub fn CGWindowListCreateImage(r: CGRect, opt: u32, id: u32, img: u32) -> CGImageRef;
    pub fn CGRectMakeWithDictionaryRepresentation(d: CFDictionaryRef, r: *mut CGRect) -> bool;
    pub fn CGMainDisplayID() -> u32;
    pub fn CGDisplayBounds(id: u32) -> CGRect;
    pub fn CGGetActiveDisplayList(max: u32, ids: *mut u32, count: *mut u32) -> i32;
    pub fn CGPreflightScreenCaptureAccess() -> bool;
    pub fn CGEventCreateKeyboardEvent(src: *mut c_void, key: u16, down: bool) -> CGEventRef;
    pub fn CGEventPost(tap: u32, e: CGEventRef);
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct CGAffineTransform {
    pub a: f64,
    pub b: f64,
    pub c: f64,
    pub d: f64,
    pub tx: f64,
    pub ty: f64,
}

pub const IDENTITY: CGAffineTransform = CGAffineTransform { a: 1.0, b: 0.0, c: 0.0, d: 1.0, tx: 0.0, ty: 0.0 };

pub const kCTFontUIFontSystem: u32 = 2;
pub const kCTFontUIFontEmphasizedSystem: u32 = 3;

#[link(name = "CoreText", kind = "framework")]
unsafe extern "C" {
    pub static kCTFontAttributeName: CFStringRef;
    pub static kCTForegroundColorAttributeName: CFStringRef;
    pub fn CTFontCreateUIFontForLanguage(kind: u32, size: f64, lang: CFStringRef) -> CTFontRef;
    pub fn CTFontCreateWithName(name: CFStringRef, size: f64, matrix: *const CGAffineTransform) -> CTFontRef;
    pub fn CTFramesetterCreateWithAttributedString(s: CFAttributedStringRef) -> CTFramesetterRef;
    pub fn CTFramesetterSuggestFrameSizeWithConstraints(
        fs: CTFramesetterRef,
        range: CFRange,
        attrs: CFDictionaryRef,
        constraints: CGSize,
        fit: *mut CFRange,
    ) -> CGSize;
    pub fn CTFramesetterCreateFrame(fs: CTFramesetterRef, range: CFRange, path: CGPathRef, attrs: CFDictionaryRef) -> CTFrameRef;
    pub fn CTFrameDraw(frame: CTFrameRef, ctx: CGContextRef);
}

#[link(name = "QuartzCore", kind = "framework")]
unsafe extern "C" {
    pub static kCAFillRuleEvenOdd: *mut c_void;
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct AudioStreamBasicDescription {
    pub mSampleRate: f64,
    pub mFormatID: u32,
    pub mFormatFlags: u32,
    pub mBytesPerPacket: u32,
    pub mFramesPerPacket: u32,
    pub mBytesPerFrame: u32,
    pub mChannelsPerFrame: u32,
    pub mBitsPerChannel: u32,
    pub mReserved: u32,
}

#[repr(C)]
pub struct AudioQueueBuffer {
    pub mAudioDataBytesCapacity: u32,
    pub mAudioData: *mut c_void,
    pub mAudioDataByteSize: u32,
    pub mUserData: *mut c_void,
    pub mPacketDescriptionCapacity: u32,
    pub mPacketDescriptions: *mut c_void,
    pub mPacketDescriptionCount: u32,
}

pub type AudioQueueBufferRef = *mut AudioQueueBuffer;
pub type AudioQueueOutputCallback = unsafe extern "C" fn(user: *mut c_void, q: AudioQueueRef, buf: AudioQueueBufferRef);
pub type AudioQueueInputCallback =
    unsafe extern "C" fn(user: *mut c_void, q: AudioQueueRef, buf: AudioQueueBufferRef, start: *const c_void, packets: u32, descs: *const c_void);

pub const kAudioFormatLinearPCM: u32 = 0x6C70_636D;
pub const kAudioFormatFlagIsSignedInteger: u32 = 1 << 2;
pub const kAudioFormatFlagIsPacked: u32 = 1 << 3;

#[link(name = "AudioToolbox", kind = "framework")]
unsafe extern "C" {
    pub fn AudioQueueNewOutput(
        fmt: *const AudioStreamBasicDescription,
        cb: AudioQueueOutputCallback,
        user: *mut c_void,
        run_loop: *mut c_void,
        mode: CFStringRef,
        flags: u32,
        out: *mut AudioQueueRef,
    ) -> OSStatus;
    pub fn AudioQueueNewInput(
        fmt: *const AudioStreamBasicDescription,
        cb: AudioQueueInputCallback,
        user: *mut c_void,
        run_loop: *mut c_void,
        mode: CFStringRef,
        flags: u32,
        out: *mut AudioQueueRef,
    ) -> OSStatus;
    pub fn AudioQueueAllocateBuffer(q: AudioQueueRef, size: u32, out: *mut AudioQueueBufferRef) -> OSStatus;
    pub fn AudioQueueEnqueueBuffer(q: AudioQueueRef, buf: AudioQueueBufferRef, n: u32, descs: *const c_void) -> OSStatus;
    pub fn AudioQueueStart(q: AudioQueueRef, at: *const c_void) -> OSStatus;
    pub fn AudioQueueStop(q: AudioQueueRef, immediate: u8) -> OSStatus;
    pub fn AudioQueueDispose(q: AudioQueueRef, immediate: u8) -> OSStatus;
}

pub type AudioObjectID = u32;

#[repr(C)]
pub struct AudioObjectPropertyAddress {
    pub mSelector: u32,
    pub mScope: u32,
    pub mElement: u32,
}

#[repr(C)]
pub struct AudioBuffer {
    pub mNumberChannels: u32,
    pub mDataByteSize: u32,
    pub mData: *mut c_void,
}

/// `mBuffers` really holds `mNumberBuffers` entries.
#[repr(C)]
pub struct AudioBufferList {
    pub mNumberBuffers: u32,
    pub mBuffers: [AudioBuffer; 1],
}

pub type AudioDeviceIOProc = unsafe extern "C" fn(
    dev: AudioObjectID,
    now: *const c_void,
    input: *const AudioBufferList,
    input_time: *const c_void,
    output: *mut AudioBufferList,
    output_time: *const c_void,
    user: *mut c_void,
) -> OSStatus;
pub type AudioDeviceIOProcID = *mut c_void;

pub const kAudioObjectSystemObject: AudioObjectID = 1;
pub const kAudioObjectPropertyScopeGlobal: u32 = 0x676C_6F62;
pub const kAudioObjectPropertyElementMain: u32 = 0;
pub const kAudioHardwarePropertyDefaultOutputDevice: u32 = 0x644F_7574;
pub const kAudioHardwarePropertyTranslatePIDToProcessObject: u32 = 0x6964_3270;
pub const kAudioDevicePropertyDeviceUID: u32 = 0x7569_6420;
pub const kAudioTapPropertyFormat: u32 = 0x7466_6D74;
pub const kAudioFormatFlagIsFloat: u32 = 1 << 0;
pub const kAudioFormatFlagIsNonInterleaved: u32 = 1 << 5;

#[link(name = "CoreAudio", kind = "framework")]
unsafe extern "C" {
    pub fn AudioObjectGetPropertyData(
        obj: AudioObjectID,
        addr: *const AudioObjectPropertyAddress,
        qual_size: u32,
        qual: *const c_void,
        size: *mut u32,
        out: *mut c_void,
    ) -> OSStatus;
    pub fn AudioHardwareCreateAggregateDevice(desc: CFDictionaryRef, out: *mut AudioObjectID) -> OSStatus;
    pub fn AudioHardwareDestroyAggregateDevice(dev: AudioObjectID) -> OSStatus;
    pub fn AudioDeviceCreateIOProcID(dev: AudioObjectID, proc_: AudioDeviceIOProc, user: *mut c_void, out: *mut AudioDeviceIOProcID) -> OSStatus;
    pub fn AudioDeviceDestroyIOProcID(dev: AudioObjectID, id: AudioDeviceIOProcID) -> OSStatus;
    pub fn AudioDeviceStart(dev: AudioObjectID, id: AudioDeviceIOProcID) -> OSStatus;
    pub fn AudioDeviceStop(dev: AudioObjectID, id: AudioDeviceIOProcID) -> OSStatus;
}

pub type AXUIElementRef = *const c_void;
pub type AXValueRef = *const c_void;
pub const kAXValueCGPointType: u32 = 1;
pub const kAXValueCGSizeType: u32 = 2;

#[link(name = "ApplicationServices", kind = "framework")]
unsafe extern "C" {
    pub static kAXTrustedCheckOptionPrompt: CFStringRef;
    pub fn AXIsProcessTrusted() -> u8;
    pub fn AXIsProcessTrustedWithOptions(options: CFDictionaryRef) -> u8;
    pub fn AXUIElementCreateApplication(pid: c_int) -> AXUIElementRef;
    pub fn AXUIElementCreateSystemWide() -> AXUIElementRef;
    pub fn AXUIElementCopyAttributeValue(el: AXUIElementRef, attr: CFStringRef, out: *mut CFTypeRef) -> i32;
    pub fn AXUIElementSetAttributeValue(el: AXUIElementRef, attr: CFStringRef, value: CFTypeRef) -> i32;
    pub fn AXUIElementPerformAction(el: AXUIElementRef, action: CFStringRef) -> i32;
    pub fn AXUIElementCopyElementAtPosition(app: AXUIElementRef, x: f32, y: f32, out: *mut AXUIElementRef) -> i32;
    pub fn AXUIElementGetPid(el: AXUIElementRef, pid: *mut c_int) -> i32;
    pub fn AXUIElementSetMessagingTimeout(el: AXUIElementRef, secs: f32) -> i32;
    pub fn AXValueCreate(kind: u32, value: *const c_void) -> AXValueRef;
    pub fn AXValueGetValue(v: AXValueRef, kind: u32, out: *mut c_void) -> u8;
}

pub const RTLD_DEFAULT: *mut c_void = -2isize as *mut c_void;

#[link(name = "Security", kind = "framework")]
unsafe extern "C" {
    pub static kSecAttrKeyType: CFStringRef;
    pub static kSecAttrKeyTypeECSECPrimeRandom: CFStringRef;
    pub static kSecAttrKeyClass: CFStringRef;
    pub static kSecAttrKeyClassPublic: CFStringRef;
    pub static kSecKeyAlgorithmECDSASignatureDigestX962SHA256: CFStringRef;
    pub fn SecKeyCreateWithData(data: CFDataRef, attrs: CFDictionaryRef, err: *mut CFErrorRef) -> SecKeyRef;
    pub fn SecKeyVerifySignature(key: SecKeyRef, alg: CFStringRef, signed: CFDataRef, sig: CFDataRef, err: *mut CFErrorRef) -> u8;
    pub fn SSLCreateContext(alloc: CFTypeRef, side: c_int, kind: c_int) -> *mut c_void;
    pub fn SSLSetIOFuncs(
        ctx: *mut c_void,
        read: unsafe extern "C" fn(*const c_void, *mut c_void, *mut usize) -> OSStatus,
        write: unsafe extern "C" fn(*const c_void, *const c_void, *mut usize) -> OSStatus,
    ) -> OSStatus;
    pub fn SSLSetConnection(ctx: *mut c_void, conn: *const c_void) -> OSStatus;
    pub fn SSLSetPeerDomainName(ctx: *mut c_void, name: *const c_char, len: usize) -> OSStatus;
    pub fn SSLHandshake(ctx: *mut c_void) -> OSStatus;
    pub fn SSLRead(ctx: *mut c_void, data: *mut c_void, len: usize, done: *mut usize) -> OSStatus;
    pub fn SSLWrite(ctx: *mut c_void, data: *const c_void, len: usize, done: *mut usize) -> OSStatus;
    pub fn SSLClose(ctx: *mut c_void) -> OSStatus;
}

pub const errSSLWouldBlock: OSStatus = -9803;
pub const errSSLClosedGraceful: OSStatus = -9805;
pub const errSSLClosedAbort: OSStatus = -9806;

/// `struct tm` of the macOS C library.
#[repr(C)]
pub struct Tm {
    pub tm_sec: c_int,
    pub tm_min: c_int,
    pub tm_hour: c_int,
    pub tm_mday: c_int,
    pub tm_mon: c_int,
    pub tm_year: c_int,
    pub tm_wday: c_int,
    pub tm_yday: c_int,
    pub tm_isdst: c_int,
    pub tm_gmtoff: c_long,
    pub tm_zone: *const c_char,
}

/// `struct sockaddr_in` of BSD (with its length byte).
#[repr(C)]
pub struct SockaddrIn {
    pub sin_len: u8,
    pub sin_family: u8,
    pub sin_port: u16,
    pub sin_addr: u32,
    pub sin_zero: [u8; 8],
}

pub const AF_INET: c_int = 2;
pub const SOCK_DGRAM: c_int = 2;
pub const SOL_SOCKET: c_int = 0xFFFF;
pub const SO_REUSEADDR: c_int = 0x0004;
pub const SO_REUSEPORT: c_int = 0x0200;
pub const LOCK_EX: c_int = 2;
pub const LOCK_NB: c_int = 4;

unsafe extern "C" {
    pub fn time(t: *mut i64) -> i64;
    pub fn localtime_r(t: *const i64, out: *mut Tm) -> *mut Tm;
    pub fn getentropy(buf: *mut c_void, len: usize) -> c_int;
    pub fn socket(domain: c_int, kind: c_int, proto: c_int) -> c_int;
    pub fn setsockopt(fd: c_int, level: c_int, name: c_int, val: *const c_void, len: u32) -> c_int;
    pub fn bind(fd: c_int, addr: *const c_void, len: u32) -> c_int;
    pub fn close(fd: c_int) -> c_int;
    pub fn flock(fd: c_int, op: c_int) -> c_int;
    pub fn getpid() -> c_int;
    pub fn pthread_main_np() -> c_int;
    pub fn dlsym(handle: *mut c_void, name: *const c_char) -> *mut c_void;
    pub fn CC_SHA256(data: *const c_void, len: u32, out: *mut u8) -> *mut u8;
}

/// A CFString of `s`; the caller releases it.
pub fn cfstr(s: &str) -> CFStringRef {
    unsafe { CFStringCreateWithBytes(std::ptr::null(), s.as_ptr(), s.len() as CFIndex, kCFStringEncodingUTF8, 0) }
}

/// A Rust string from a CFString (None for null).
pub fn from_cfstr(s: CFStringRef) -> Option<String> {
    if s.is_null() {
        return None;
    }
    let n = unsafe { CFStringGetLength(s) } as usize * 4 + 1;
    let mut buf = vec![0u8; n];
    if unsafe { CFStringGetCString(s, buf.as_mut_ptr() as *mut c_char, n as CFIndex, kCFStringEncodingUTF8) } == 0 {
        return None;
    }
    let end = buf.iter().position(|&b| b == 0).unwrap_or(buf.len());
    Some(String::from_utf8_lossy(&buf[..end]).into_owned())
}
