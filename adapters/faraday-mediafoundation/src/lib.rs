//! An adapter: Media Foundation capture (09 §6).
//!
//! On Windows the capture is `src/camera.c`, one C file behind a two-function C ABI
//! (`docs/deps/cc.md`): `faraday_mf_list` calls back once for each video capture device with its
//! name and symbolic link, and `faraday_mf_capture` opens one device, asks Media Foundation's
//! source reader for NV12 frames at the device's own size nearest 1280 by 720 and calls back once
//! for each sample until the callback says to stop or the stream fails. Media Foundation's own
//! libraries are loaded at run time from System32, so a Windows edition without them (the N
//! editions) still starts and simply has no camera.
//!
//! What the answers mean (which failure an `HRESULT` or `camera.c`'s status stands for, and which
//! planes make a [`Frame`]) is read here with no Windows call in it, and tested on every
//! platform. Off Windows there is no Media Foundation: [`devices`] lists none and a [`Camera`]
//! says at once that the camera is not found.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender, SyncSender};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

pub use faraday_camera::{Failure, Frame};

#[cfg(test)]
mod tests;

/// The widest frame kept, in pixels.
pub const MAX_WIDTH: usize = 1280;

/// The most frames a second a `Camera` sends on.
pub const MAX_FPS: u8 = 10;

/// `E_ACCESSDENIED`: Windows' camera privacy setting refuses this program, or a policy does.
const E_ACCESSDENIED: u32 = 0x8007_0005;
/// `HRESULT_FROM_WIN32(ERROR_SHARING_VIOLATION)`: another program has the device open.
const E_SHARING_VIOLATION: u32 = 0x8007_0020;
/// `MF_E_HW_MFT_FAILED_START_STREAMING`: the device would not stream, which is what a camera
/// another program holds answers.
const MF_E_HW_MFT_FAILED_START_STREAMING: u32 = 0xC00D_3704;
/// `HRESULT_FROM_WIN32(ERROR_FILE_NOT_FOUND)`: the chosen device's link leads nowhere now.
const E_FILE_NOT_FOUND: u32 = 0x8007_0002;
/// `HRESULT_FROM_WIN32(ERROR_DEVICE_NOT_CONNECTED)`: the device is not attached.
const E_DEVICE_NOT_CONNECTED: u32 = 0x8007_048F;
/// `HRESULT_FROM_WIN32(ERROR_NOT_FOUND)`: the device is not found.
const E_NOT_FOUND: u32 = 0x8007_0490;
/// `MF_E_VIDEO_RECORDING_DEVICE_INVALIDATED`: the camera went while it was capturing (unplugged).
const MF_E_DEVICE_INVALIDATED: u32 = 0xC00D_3E85;
/// `MF_E_VIDEO_RECORDING_DEVICE_PREEMPTED`: another program took the camera while it was
/// capturing.
const MF_E_DEVICE_PREEMPTED: u32 = 0xC00D_3E86;

/// `camera.c`'s status when there is no camera to open: none listed, the chosen one not among
/// them, or no Media Foundation on this Windows.
const NO_CAMERA: i32 = 1;

/// A frame from a plane Media Foundation gave: NV12's luma plane laid out `stride` bytes a row,
/// and its chroma plane with its own stride when there is one, shrunk to at most [`MAX_WIDTH`]
/// pixels across. `None` for a size NV12 cannot have (no width, under two rows, an odd width or
/// height), a stride narrower than the width, or a plane shorter than the rows it claims.
#[must_use]
pub fn from_plane(
    plane: &[u8],
    width: usize,
    height: usize,
    stride: usize,
    chroma: Option<(&[u8], usize)>,
) -> Option<Frame> {
    if width == 0
        || height < 2
        || !width.is_multiple_of(2)
        || !height.is_multiple_of(2)
        || stride < width
    {
        return None;
    }
    Frame::from_nv12(plane, width, height, stride, chroma, MAX_WIDTH)
}

/// The failure an HRESULT stands for, if it stands for one: refused (the privacy setting), in use
/// (another program holds the camera), or not found (no camera, or the chosen one has gone).
/// `None` for any other code, which the app shows as the camera unavailable.
#[must_use]
pub fn failure_of_hresult(hr: u32) -> Option<Failure> {
    match hr {
        E_ACCESSDENIED => Some(Failure::Refused),
        E_SHARING_VIOLATION | MF_E_HW_MFT_FAILED_START_STREAMING | MF_E_DEVICE_PREEMPTED => {
            Some(Failure::InUse)
        }
        E_FILE_NOT_FOUND | E_DEVICE_NOT_CONNECTED | E_NOT_FOUND | MF_E_DEVICE_INVALIDATED => {
            Some(Failure::NotFound)
        }
        _ => None,
    }
}

/// The failure a status of `camera.c` stands for, if it stands for one: 1 is no camera to open
/// (not found); 3, a stream that ended or failed without an `HRESULT`, and any other is none of
/// the three.
#[must_use]
pub fn failure_of_status(status: i32) -> Option<Failure> {
    (status == NO_CAMERA).then_some(Failure::NotFound)
}

/// What ended a capture, as `faraday_mf_capture` returns it: zero when it was asked to stop, a
/// negative value an `HRESULT`, a positive one `camera.c`'s status. `None` when the capture
/// stopped as asked, else the failure if one is known.
fn ended(end: i32) -> Option<Option<Failure>> {
    match end {
        0 => None,
        e if e < 0 => Some(failure_of_hresult(u32::from_ne_bytes(e.to_ne_bytes()))),
        s => Some(failure_of_status(s)),
    }
}

/// What a running `Camera` sends.
#[derive(Debug, PartialEq, Eq)]
pub enum Message {
    /// A frame was captured.
    Frame(Frame),
    /// The camera is unavailable, with the failure if one is known.
    Unavailable(Option<Failure>),
}

/// A video capture device, as the scan sheet offers it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Device {
    /// The camera's name.
    pub name: String,
    /// The link that opens it.
    pub link: String,
}

/// The cameras found, in Media Foundation's order: the first is the one a capture with no link
/// opens. None off Windows, and none where Media Foundation is missing or fails.
#[must_use]
pub fn devices() -> Vec<Device> {
    #[cfg(windows)]
    {
        ffi::devices()
    }
    #[cfg(not(windows))]
    {
        Vec::new()
    }
}

/// What the capture thread hands each frame to: the channel, the stop flag and the rate cap.
#[cfg_attr(
    not(windows),
    allow(dead_code, reason = "frames are sent on Windows only")
)]
struct Sink {
    tx: SyncSender<Message>,
    stop: Arc<AtomicBool>,
    /// The time from which the next frame may be sent: it advances by the interval, so the rate
    /// averages out to [`MAX_FPS`] whatever the device's own.
    next: Instant,
    interval: Duration,
}

impl Sink {
    fn new(tx: SyncSender<Message>, stop: Arc<AtomicBool>) -> Sink {
        Sink {
            tx,
            stop,
            next: Instant::now(),
            interval: Duration::from_millis(1000 / u64::from(MAX_FPS.max(1))),
        }
    }

    /// Whether the capture is to stop.
    fn stopped(&self) -> bool {
        self.stop.load(Ordering::Relaxed)
    }

    /// Sends a frame when the rate allows and the channel has room; a full channel means the app
    /// is still on the last frame, and this one is dropped.
    #[cfg_attr(
        not(windows),
        allow(dead_code, reason = "frames are sent on Windows only")
    )]
    fn frame(&mut self, frame: Frame) {
        let now = Instant::now();
        if now >= self.next && self.tx.try_send(Message::Frame(frame)).is_ok() {
            self.next = self.next.checked_add(self.interval).unwrap_or(now);
            if self.next < now {
                self.next = now;
            }
        }
    }

    /// Says why the capture ended, unless it was asked to stop.
    fn ended(&self, why: Option<Failure>) {
        if !self.stopped() {
            let _ = self.tx.try_send(Message::Unavailable(why));
        }
    }
}

/// How long dropping a [`Camera`] waits for the capture thread to release the device. A device
/// that has stopped sending leaves the capture thread inside Media Foundation's read, where it
/// cannot see the stop flag; the drop does not wait for it for ever.
const RELEASE_WITHIN: Duration = Duration::from_secs(2);

/// A camera that is open: its capture thread, which holds the device, and the flag that stops it.
/// Dropping it stops the capture and waits, for [`RELEASE_WITHIN`] at most, until the device is
/// released.
pub struct Camera {
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
    /// Disconnects when the capture thread ends, however it ends.
    ended: Receiver<()>,
}

impl Camera {
    /// Starts a camera and sends its frames down the channel. `link` is the symbolic link of the
    /// camera to open ([`Device::link`]), or the first camera when it is `None`. Starting is
    /// asynchronous: no camera, the privacy setting and a device that fails all answer on the
    /// channel as [`Message::Unavailable`], never here.
    pub fn start(link: Option<&str>, tx: SyncSender<Message>) -> Camera {
        let stop = Arc::new(AtomicBool::new(false));
        let sink = Sink::new(tx, Arc::clone(&stop));
        let (over, ended) = mpsc::channel();
        let thread = capture(link, sink, over);
        Camera {
            stop,
            thread,
            ended,
        }
    }

    /// Stops the capture and waits up to `within` for the thread that holds the device to end. A
    /// thread still inside a read that never returns is left to end by itself: the app goes on.
    fn release(&mut self, within: Duration) {
        self.stop.store(true, Ordering::Relaxed);
        let Some(thread) = self.thread.take() else {
            return;
        };
        match self.ended.recv_timeout(within) {
            // The device is released on that thread, so its end is what closes it.
            Ok(()) | Err(RecvTimeoutError::Disconnected) => {
                let _ = thread.join();
            }
            Err(RecvTimeoutError::Timeout) => drop(thread),
        }
    }
}

impl Drop for Camera {
    fn drop(&mut self) {
        self.release(RELEASE_WITHIN);
    }
}

/// Runs the capture on a thread of its own.
#[cfg(windows)]
fn capture(link: Option<&str>, mut sink: Sink, over: Sender<()>) -> Option<JoinHandle<()>> {
    let link: Option<Vec<u16>> = link.map(|l| l.encode_utf16().chain([0]).collect());
    std::thread::Builder::new()
        .name(String::from("mediafoundation"))
        .spawn(move || {
            // Dropped when the thread ends, which is what the drop of the `Camera` waits for.
            let _over = over;
            let end = ffi::capture(link.as_deref(), &mut sink);
            if let Some(why) = ended(end) {
                sink.ended(why);
            }
        })
        .ok()
}

/// Off Windows there is no Media Foundation: the camera is not found, said at once, read as an end
/// on Windows is read.
#[cfg(not(windows))]
fn capture(_link: Option<&str>, sink: Sink, _over: Sender<()>) -> Option<JoinHandle<()>> {
    if let Some(why) = ended(NO_CAMERA) {
        sink.ended(why);
    }
    None
}

/// The two C functions of `camera.c` and the callbacks they call. Every `unsafe` block is here.
#[cfg(windows)]
#[allow(
    unsafe_code,
    reason = "the two calls into camera.c and the callbacks reading the buffers it lends (docs/deps/cc.md)"
)]
mod ffi {
    use std::ffi::c_void;

    use super::{Device, Sink, from_plane};

    /// Called once for each device: its name and symbolic link in UTF-16, lengths in code units.
    type DeviceFn = extern "C" fn(*mut c_void, *const u16, u32, *const u16, u32);
    /// Called once for each sample: the NV12 planes, or null planes for a sample with no whole
    /// picture (a stream tick, a frame of a size NV12 cannot have). Returns non-zero to stop the
    /// capture.
    type FrameFn = extern "C" fn(*mut c_void, *const u8, u32, u32, u32, u32, *const u8, u32) -> i32;

    unsafe extern "C" {
        /// Lists the video capture devices: zero, 1 without Media Foundation, or a negative
        /// `HRESULT`.
        fn faraday_mf_list(each: DeviceFn, ctx: *mut c_void) -> i32;
        /// Captures from the device of the NUL-terminated link (compared without case), or the
        /// first when it is null, until `each` says to stop: zero then, else 1 (no camera), 3
        /// (the stream ended) or a negative `HRESULT`.
        fn faraday_mf_capture(link: *const u16, each: FrameFn, ctx: *mut c_void) -> i32;
    }

    /// A `len`-long slice at `p`, or empty for a null pointer.
    ///
    /// # Safety
    /// `p` is null or points at `len` readable values that stay alive and unchanged for `'a`.
    unsafe fn lent<'a, T>(p: *const T, len: u32) -> &'a [T] {
        if p.is_null() {
            return &[];
        }
        // SAFETY: the caller's promise: `len` values at a non-null `p`, alive for `'a`.
        unsafe { std::slice::from_raw_parts(p, len as usize) }
    }

    extern "C" fn on_device(
        ctx: *mut c_void,
        name: *const u16,
        name_len: u32,
        link: *const u16,
        link_len: u32,
    ) {
        // SAFETY: `ctx` is the `Vec<Device>` `devices` passed, alive and borrowed only here for
        // the length of the call to `faraday_mf_list`, which makes this call.
        let out = unsafe { &mut *ctx.cast::<Vec<Device>>() };
        // SAFETY: camera.c lends the two strings, with their lengths, for this call only.
        let (name, link) = unsafe { (lent(name, name_len), lent(link, link_len)) };
        out.push(Device {
            name: String::from_utf16_lossy(name),
            link: String::from_utf16_lossy(link),
        });
    }

    // The C callback's signature: two planes with their lengths and the frame's size.
    extern "C" fn on_frame(
        ctx: *mut c_void,
        luma: *const u8,
        luma_len: u32,
        width: u32,
        height: u32,
        stride: u32,
        chroma: *const u8,
        chroma_len: u32,
    ) -> i32 {
        // SAFETY: `ctx` is the `Sink` `capture` passed, alive and borrowed only here for the
        // length of the call to `faraday_mf_capture`, which makes this call.
        let sink = unsafe { &mut *ctx.cast::<Sink>() };
        if sink.stopped() {
            return 1;
        }
        if luma.is_null() {
            return 0;
        }
        // SAFETY: camera.c lends the locked buffer's planes, with their lengths, for this call
        // only; they are copied into the frame before it returns.
        let (luma, chroma) = unsafe { (lent(luma, luma_len), lent(chroma, chroma_len)) };
        let stride = stride as usize;
        let chroma = (!chroma.is_empty()).then_some((chroma, stride));
        if let Some(frame) = from_plane(luma, width as usize, height as usize, stride, chroma) {
            sink.frame(frame);
        }
        0
    }

    /// The cameras Media Foundation lists.
    pub(super) fn devices() -> Vec<Device> {
        let mut out: Vec<Device> = Vec::new();
        // SAFETY: `on_device` is called only during this call, with `ctx` the vector above.
        let _hr = unsafe { faraday_mf_list(on_device, (&raw mut out).cast::<c_void>()) };
        out
    }

    /// Captures until the sink says to stop or the stream ends; what `faraday_mf_capture`
    /// returned.
    pub(super) fn capture(link: Option<&[u16]>, sink: &mut Sink) -> i32 {
        let link = link.map_or(std::ptr::null(), <[u16]>::as_ptr);
        // SAFETY: `link` is null or a NUL-terminated UTF-16 string alive for the call;
        // `on_frame` is called only during this call, with `ctx` the sink above.
        unsafe { faraday_mf_capture(link, on_frame, std::ptr::from_mut(sink).cast::<c_void>()) }
    }
}
