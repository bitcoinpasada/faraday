//! Video4Linux2 capture for the Linux shells: find a camera, stream it,
//! and hand back 8-bit luma frames, with the colour beside them where
//! the device has colour to give.
//!
//! The order the formats are asked for is colour first, because the core
//! draws the viewfinder's preview in colour when a frame carries chroma,
//! and decodes from the luma either way: `YUYV`, `NV12`, `YU12`, then
//! `GREY` at 1280 x 720 and below. Above that size the planar formats
//! come first, `YU12`, `NV12`, `YUYV`, `GREY`, since a frame of them is
//! three quarters of the bytes of a `YUYV` one, and a Pi's camera gives
//! frames at 1920 x 1080 in `YU12` where `YUYV` gives none.
//!
//! # Why this crate may use `unsafe`
//!
//! The workspace forbids `unsafe`; this crate is one of the listed exceptions (`docs/deps/libc.md`),
//! and its `Cargo.toml` denies the lint rather than inheriting the workspace's. The reason:
//!
//! > Raw `ioctl`s through `libc` (already in the dependency graph): query capabilities, set a
//! > format, four memory-mapped buffers, stream, `poll`, dequeue, hand the luma to the core,
//! > requeue. The V4L2 structs and request numbers are declared in the crate, about two hundred
//! > lines; no `v4l` crate.
//!
//! The alternative was a camera library, and the owner's rule is that one is acceptable only if it
//! is minimal, vendored and small enough to review in full. No `v4l` crate is; this is. `ioctl`,
//! `mmap` and `poll` have no safe equivalent in `std`, so the choice was a dependency we cannot
//! read or a page of `unsafe` we can. Every `unsafe` block carries a `// SAFETY:` comment naming
//! the invariant it relies on and an `#[expect(unsafe_code)]` of its own, and the public API,
//! [`find`], [`Camera`], [`Frame`] and [`spawn`], is entirely safe: no raw pointer, no file
//! descriptor and no mapped buffer crosses it.
//!
//! The capture buffers hold the camera's last pictures, so `Camera`'s `Drop` writes zeros over each
//! mapping (`wipe`, volatile writes the optimiser cannot drop) after the stream is off and before
//! it unmaps it.
//!
//! The same crate holds two calls that are not the camera's, in `ioctl`: [`wait_vblank`], the
//! framebuffer's `FBIO_WAITFORVSYNC`, which the stick adapter's writer thread uses to write a frame
//! just after a screen refresh, and [`grab_input`], `EVIOCGRAB` on an input device, so that the
//! kernel's own keyboard handling is given nothing of what is typed. Each takes a borrowed `File`
//! and returns an `io::Result`.
//!
//! # Shape
//!
//! ```no_run
//! # use std::sync::atomic::AtomicBool;
//! # use std::sync::mpsc::sync_channel;
//! # use std::sync::Arc;
//! # use faraday_v4l2::{Camera, Size};
//! let path = faraday_v4l2::find().expect("no camera");
//! let camera = Camera::open(&path, Size::VGA)?;
//! let (tx, rx) = sync_channel(2);
//! let stop = Arc::new(AtomicBool::new(false));
//! let thread = faraday_v4l2::spawn(camera, tx, Arc::clone(&stop));
//! // ... rx.try_recv() for frames, then:
//! stop.store(true, std::sync::atomic::Ordering::Relaxed);
//! let _ = thread.join();
//! # Ok::<(), std::io::Error>(())
//! ```

#![warn(clippy::arithmetic_side_effects)]

mod abi;
mod convert;
mod ioctl;

use std::ffi::{c_int, c_void};
use std::fs::{File, OpenOptions};
use std::io;
use std::os::fd::{AsRawFd, RawFd};
use std::path::{Path, PathBuf};
use std::ptr;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::SyncSender;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

pub use ioctl::{grab_input, wait_vblank};

/// How many `/dev/videoN` nodes [`find`] looks at.
const MAX_NODES: u8 = 32;

/// Buffers in the driver's queue. Four is the usual minimum that lets a
/// driver keep filling while one is dequeued.
const BUFFERS: u32 = 4;

/// The longest a frame is allowed to be, as a guard against a driver
/// that reports an absurd `sizeimage`: 4096 × 4096 of luma.
const MAX_FRAME_BYTES: usize = 4096 * 4096;

/// The frame size to ask a driver for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Size {
    /// Width in pixels.
    pub width: u16,
    /// Height in pixels.
    pub height: u16,
}

impl Size {
    /// 640 × 480: what a driver is probed with when looking for a
    /// camera. A driver may give something else, and the shell takes
    /// what it gets.
    pub const VGA: Size = Size {
        width: 640,
        height: 480,
    };

    /// 1280 × 720: what the desktop shell asks for, so that a dense code
    /// has pixels enough to read. A camera without that mode gives the
    /// nearest one it has, and the shell takes what it gets.
    pub const HD: Size = Size {
        width: 1280,
        height: 720,
    };

    /// 1920 × 1080: what the stick and the Pi ask for, since a dense
    /// code (version 23 at error correction H) reads reliably only with
    /// several pixels a module. A camera without that mode gives the
    /// nearest one it has, and the shell takes what it gets.
    pub const FULL_HD: Size = Size {
        width: 1920,
        height: 1080,
    };
}

pub use faraday_camera::Frame;

/// The first `/dev/videoN` that is a video capture node, can stream, and
/// accepts one of the four pixel formats we read, preferring one that
/// gives colour.
///
/// The Pi exposes ISP, codec and metadata nodes alongside the camera;
/// they fail one of those three tests, which is how they are skipped. A
/// laptop with face login has an infrared camera beside its colour one,
/// which offers `GREY` alone and sees nothing on a phone's screen; it is
/// taken only when no node gives colour. No device is chosen by name:
/// the first one that passes is the camera. Nothing is set on a node
/// that is only probed — the format test is `VIDIOC_TRY_FMT`.
pub fn find() -> Option<PathBuf> {
    search().0
}

/// [`find`], and when it finds nothing, why: the strongest reason any
/// node gave for not opening ([`Failure::Refused`] over
/// [`Failure::InUse`] over [`Failure::NotFound`]). A box with no
/// `/dev/video*` at all is `NotFound`.
pub fn find_or_failure() -> Result<PathBuf, Failure> {
    match search() {
        (Some(path), _) => Ok(path),
        (None, why) => Err(why.unwrap_or(Failure::NotFound)),
    }
}

/// The camera [`find`] picks, and the strongest reason a node refused to
/// open.
fn search() -> (Option<PathBuf>, Option<Failure>) {
    let mut grey = None;
    let mut why: Option<Failure> = None;
    for n in 0..MAX_NODES {
        let path = PathBuf::from(format!("/dev/video{n}"));
        match capture(&path) {
            Ok(Some(Capture::Colour)) => return (Some(path), None),
            Ok(Some(Capture::Grey)) => {
                grey.get_or_insert(path);
            }
            Ok(None) => {}
            Err(e) => {
                why = why.max(Failure::of_io(&e));
            }
        }
    }
    (grey, why)
}

/// Why a camera did not open, as far as the kernel's error says.
///
/// Ordered by how much the person can do about it: a refused camera
/// outranks one in use, which outranks one that is not there.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Failure {
    /// There is no such device (`ENOENT`, `ENODEV`, `ENXIO`).
    NotFound,
    /// Another program holds it (`EBUSY`).
    InUse,
    /// The user may not open it (`EACCES`, `EPERM`).
    Refused,
}

impl Failure {
    /// The reason an `errno` gives, or `None` for any other error.
    #[must_use]
    pub(crate) fn of_errno(errno: i32) -> Option<Failure> {
        match errno {
            libc::ENOENT | libc::ENODEV | libc::ENXIO => Some(Failure::NotFound),
            libc::EBUSY => Some(Failure::InUse),
            libc::EACCES | libc::EPERM => Some(Failure::Refused),
            _ => None,
        }
    }

    /// The reason an I/O error from opening or setting up a camera
    /// gives, or `None` when it carries no OS error or an unrelated one.
    #[must_use]
    pub fn of_io(error: &io::Error) -> Option<Failure> {
        error.raw_os_error().and_then(Failure::of_errno)
    }
}

/// What a node that can capture gives.
enum Capture {
    /// One of the formats with chroma.
    Colour,
    /// `GREY` alone.
    Grey,
}

/// Whether one node is a streaming video capture device that takes a
/// format we can convert, and whether that format has colour.
fn capture(path: &Path) -> io::Result<Option<Capture>> {
    let file = match open_rw(path) {
        Ok(file) => file,
        // A node that is not there is not a failure to report.
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e),
    };
    let fd = file.as_raw_fd();
    let Ok(caps) = query_cap(fd).map(|c| c.node_caps()) else {
        return Ok(None);
    };
    if caps & abi::CAP_VIDEO_CAPTURE == 0 || caps & abi::CAP_STREAMING == 0 {
        return Ok(None);
    }
    let granted: Vec<u32> = abi::FORMATS
        .iter()
        .filter_map(|&want| try_format(fd, abi::VIDIOC_TRY_FMT, want, Size::VGA).ok())
        .map(|f| f.pix.pixelformat)
        .filter(|&f| convert::luma_step(f).is_some())
        .collect();
    Ok(if granted.iter().any(|&f| f != abi::PIX_FMT_GREY) {
        Some(Capture::Colour)
    } else if granted.is_empty() {
        None
    } else {
        Some(Capture::Grey)
    })
}

/// A streaming camera: the device, its negotiated format, and the four
/// mapped buffers.
///
/// Dropping it stops the stream, unmaps every buffer and closes the
/// device, in that order.
pub struct Camera {
    file: File,
    /// The negotiated FourCC, one of the four we accept.
    format: u32,
    /// Bytes between neighbouring luma samples.
    step: usize,
    width: usize,
    height: usize,
    stride: usize,
    /// How much a frame is shrunk before it leaves this crate.
    factor: usize,
    /// The most frames a second [`spawn`] sends on, [`MAX_FPS`] until a
    /// caller asks for another rate.
    max_fps: u8,
    buffers: Vec<Mapped>,
    streaming: bool,
    stats: Stats,
}

/// What the driver has handed back since the stream started, for a shell
/// that logs why a camera gave no picture.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Stats {
    /// Buffers taken off the driver's queue, good or not.
    pub dequeued: u32,
    /// Of those, buffers the driver flagged as damaged.
    pub flagged: u32,
    /// Of those, unflagged buffers too short for the negotiated frame.
    pub short: u32,
}

/// One mmap'd capture buffer.
struct Mapped {
    ptr: *mut c_void,
    len: usize,
}

impl Camera {
    /// Opens `path`, negotiates a format at `want`, maps four buffers
    /// and starts the stream.
    ///
    /// The formats are asked for colour first - `YUYV`, `NV12`, `YU12`,
    /// then `GREY`; above 1280 x 720 `YU12`, `NV12`, `YUYV`, `GREY` -
    /// and the first the driver grants is used. A driver
    /// is free to adjust the size, and whatever it returns is what the
    /// frames will be; a mode much wider than 1280 pixels is shrunk by an
    /// integer factor before the frame leaves this crate.
    pub fn open(path: &Path, want: Size) -> io::Result<Camera> {
        let file = open_rw(path)?;
        let fd = file.as_raw_fd();

        let cap = query_cap(fd)?;
        let caps = cap.node_caps();
        if caps & abi::CAP_VIDEO_CAPTURE == 0 || caps & abi::CAP_STREAMING == 0 {
            return Err(io::Error::other(format!(
                // not shown: a developer's error text; the app maps the failure to a typed reason and no screen shows this
                "{} is not a streaming video capture device",
                path.display()
            )));
        }

        let pix = negotiate(fd, want)?;
        let mut camera = Camera::with_format(file, path, pix)?;
        camera.map_buffers()?;
        camera.stream_on()?;
        Ok(camera)
    }

    /// The camera at `path` in the format its driver granted, with no
    /// buffer mapped yet and not streaming.
    fn with_format(file: File, path: &Path, pix: abi::PixFormat) -> io::Result<Camera> {
        let step = convert::luma_step(pix.pixelformat).ok_or_else(|| {
            io::Error::other(format!(
                // not shown: a developer's error text; the app maps the failure to a typed reason and no screen shows this
                "{} offers no pixel format this shell can read",
                path.display()
            ))
        })?;
        let width = pix.width as usize;
        let height = pix.height as usize;
        let packed =
            convert::packed_stride(pix.pixelformat, width).unwrap_or(width.saturating_mul(step));
        let stride = if pix.bytesperline as usize >= packed {
            pix.bytesperline as usize
        } else {
            packed
        };
        if width == 0 || height == 0 || stride.saturating_mul(height) > MAX_FRAME_BYTES {
            return Err(io::Error::other(format!(
                // not shown: a developer's error text; the app maps the failure to a typed reason and no screen shows this
                "{} reports an unusable frame size {width}x{height}",
                path.display()
            )));
        }

        Ok(Camera {
            file,
            format: pix.pixelformat,
            step,
            width,
            height,
            stride,
            factor: faraday_camera::scale::scale_factor(width, height, convert::MAX_WIDTH),
            max_fps: MAX_FPS,
            buffers: Vec::new(),
            streaming: false,
            stats: Stats::default(),
        })
    }

    /// The negotiated frame size, before any downscale.
    pub fn size(&self) -> Size {
        Size {
            width: self.width.min(u16::MAX as usize) as u16,
            height: self.height.min(u16::MAX as usize) as u16,
        }
    }

    /// Asks [`spawn`] for at most `fps` frames a second instead of
    /// [`MAX_FPS`], for a shell whose loop can afford them. Zero means
    /// one: a camera that sends nothing is a camera that is off.
    pub fn set_max_fps(&mut self, fps: u8) {
        self.max_fps = fps.max(1);
    }

    /// The most frames a second [`spawn`] will send on for this camera.
    pub(crate) fn max_fps(&self) -> u8 {
        self.max_fps
    }

    /// The buffers the driver has handed back so far.
    pub fn stats(&self) -> Stats {
        self.stats
    }

    /// The negotiated FourCC as its four characters (`GREY`, `YUYV`).
    pub fn format(&self) -> String {
        String::from_utf8_lossy(&self.format.to_le_bytes()).into_owned()
    }

    /// Waits up to `timeout` for a frame, converts it to luma and
    /// requeues the buffer. `None` when the timeout passed with nothing
    /// to dequeue, and for a frame the driver marked damaged or wrote
    /// short of its size: that buffer is given back and the stream goes
    /// on, and [`Camera::stats`] counts it as flagged or short. A UVC
    /// webcam waking from USB autosuspend may hand back such a frame
    /// first, and the kernel passes it on flagged rather than dropping
    /// it; the error is only for the device itself failing.
    pub fn frame(&mut self, timeout: Duration) -> io::Result<Option<Frame>> {
        if !self.wait(timeout)? {
            return Ok(None);
        }
        let mut buf = abi::Buffer {
            type_: abi::BUF_TYPE_VIDEO_CAPTURE,
            memory: abi::MEMORY_MMAP,
            ..abi::Buffer::default()
        };
        match ioctl(self.file.as_raw_fd(), abi::VIDIOC_DQBUF, &raw mut buf) {
            Ok(()) => {}
            // Nothing ready after all: `poll` can wake for an event.
            Err(e) if e.raw_os_error() == Some(libc::EAGAIN) => return Ok(None),
            Err(e) => return Err(e),
        }

        self.stats.dequeued = self.stats.dequeued.saturating_add(1);
        let index = buf.index as usize;
        let Some(mapped) = self.buffers.get(index) else {
            return Err(io::Error::other(format!(
                // not shown: a developer's error text; the app maps the failure to a typed reason and no screen shows this
                "the driver returned buffer {index}, which it never mapped"
            )));
        };
        let frame = if buf.flags & abi::BUF_FLAG_ERROR == 0 {
            let used = (buf.bytesused as usize).min(mapped.len);
            let frame = self.convert(mapped.as_slice(used));
            if frame.is_none() {
                self.stats.short = self.stats.short.saturating_add(1);
            }
            frame
        } else {
            self.stats.flagged = self.stats.flagged.saturating_add(1);
            None
        };

        // The buffer goes back whether or not the conversion worked; a
        // queue that leaks buffers stops after four frames.
        ioctl(self.file.as_raw_fd(), abi::VIDIOC_QBUF, &raw mut buf)?;
        Ok(frame)
    }

    /// Luma and, where the format has it, chroma out of one dequeued
    /// buffer, both shrunk to at most 1280 pixels across.
    fn convert(&self, bytes: &[u8]) -> Option<Frame> {
        let luma = convert::luma(bytes, self.width, self.height, self.stride, self.step)?;
        let chroma =
            convert::chroma(self.format, bytes, self.width, self.height, self.stride).map(|uv| {
                faraday_camera::scale::downscale_chroma(uv, self.width, self.height, self.factor)
            });
        let (w, h, luma) =
            faraday_camera::scale::downscale(luma, self.width, self.height, self.factor);
        Some(Frame::new(
            u16::try_from(w).ok()?,
            u16::try_from(h).ok()?,
            luma,
            chroma,
        ))
    }

    /// `poll` for readability; `true` when a buffer is ready.
    fn wait(&self, timeout: Duration) -> io::Result<bool> {
        let ms = c_int::try_from(timeout.as_millis()).unwrap_or(c_int::MAX);
        let mut fds = libc::pollfd {
            fd: self.file.as_raw_fd(),
            events: libc::POLLIN,
            revents: 0,
        };
        // SAFETY: `fds` is one initialised `pollfd` owned by this stack
        // frame and the count passed is 1, so `poll` writes only inside
        // it. The fd is owned by `self.file` and outlives the call.
        #[expect(unsafe_code, reason = "one poll on a local the count sizes")]
        let n = unsafe { libc::poll(&raw mut fds, 1, ms) };
        if n < 0 {
            let e = io::Error::last_os_error();
            // A signal is not a failure; the caller polls again.
            if e.raw_os_error() == Some(libc::EINTR) {
                return Ok(false);
            }
            return Err(e);
        }
        Ok(n > 0 && fds.revents & libc::POLLIN != 0)
    }

    /// `REQBUFS`, then `QUERYBUF` + `mmap` + `QBUF` for each buffer.
    fn map_buffers(&mut self) -> io::Result<()> {
        let fd = self.file.as_raw_fd();
        let mut req = abi::RequestBuffers {
            count: BUFFERS,
            type_: abi::BUF_TYPE_VIDEO_CAPTURE,
            memory: abi::MEMORY_MMAP,
            ..abi::RequestBuffers::default()
        };
        ioctl(fd, abi::VIDIOC_REQBUFS, &raw mut req)?;
        if req.count < 2 {
            return Err(io::Error::other(format!(
                // not shown: a developer's error text; the app maps the failure to a typed reason and no screen shows this
                "the driver granted {} capture buffers, which is too few",
                req.count
            )));
        }
        for index in 0..req.count {
            let mut buf = abi::Buffer {
                index,
                type_: abi::BUF_TYPE_VIDEO_CAPTURE,
                memory: abi::MEMORY_MMAP,
                ..abi::Buffer::default()
            };
            ioctl(fd, abi::VIDIOC_QUERYBUF, &raw mut buf)?;
            let len = buf.length as usize;
            if len == 0 || len > MAX_FRAME_BYTES {
                return Err(io::Error::other(format!(
                    // not shown: a developer's error text; the app maps the failure to a typed reason and no screen shows this
                    "the driver reports a {len}-byte capture buffer"
                )));
            }
            self.buffers
                .push(Mapped::map(&self.file, len, buf.m as libc::off_t)?);
            ioctl(fd, abi::VIDIOC_QBUF, &raw mut buf)?;
        }
        Ok(())
    }

    fn stream_on(&mut self) -> io::Result<()> {
        let mut type_ = abi::BUF_TYPE_VIDEO_CAPTURE as c_int;
        ioctl(self.file.as_raw_fd(), abi::VIDIOC_STREAMON, &raw mut type_)?;
        self.streaming = true;
        Ok(())
    }
}

impl Drop for Camera {
    fn drop(&mut self) {
        if self.streaming {
            let mut type_ = abi::BUF_TYPE_VIDEO_CAPTURE as c_int;
            let _ = ioctl(self.file.as_raw_fd(), abi::VIDIOC_STREAMOFF, &raw mut type_);
        }
        for b in self.buffers.drain(..) {
            // SAFETY: `b.ptr` and `b.len` are the address and length of
            // one live `mmap` made with `PROT_READ | PROT_WRITE`, so the
            // whole range is valid for writes; the stream is off (or was
            // never on), so the driver no longer writes it, and `drain`
            // leaves no other reference to the mapping.
            #[expect(unsafe_code, reason = "one slice over the live mapping, to wipe it")]
            let mapping = unsafe { std::slice::from_raw_parts_mut(b.ptr.cast::<u8>(), b.len) };
            wipe(mapping);
            // SAFETY: `b.ptr` and `b.len` are the address and length one
            // `mmap` in `Mapped::map` returned, this is the only place
            // they are unmapped, and `drain` means no other copy of them
            // survives the loop.
            #[expect(unsafe_code, reason = "one munmap of the mapping Mapped::map made")]
            unsafe {
                libc::munmap(b.ptr, b.len);
            }
        }
        // `self.file` closes the device as it drops, after the unmaps.
    }
}

/// Overwrites `buf` with zeros by volatile writes, so the optimiser
/// cannot drop them before the memory is unmapped.
fn wipe(buf: &mut [u8]) {
    for byte in buf.iter_mut() {
        // SAFETY: `byte` is a valid, aligned `&mut u8`.
        #[expect(unsafe_code, reason = "one volatile write the optimiser cannot drop")]
        unsafe {
            ptr::write_volatile(byte, 0);
        }
    }
    std::sync::atomic::compiler_fence(Ordering::SeqCst);
}

impl Mapped {
    /// `len` bytes of `file` from `offset`, shared with whoever else maps
    /// them.
    fn map(file: &File, len: usize, offset: libc::off_t) -> io::Result<Mapped> {
        // SAFETY: a null hint lets the kernel choose the address; `file`
        // is open, and `len` and `offset` are the ones its driver just
        // reported for this buffer (a range outside the file is an error
        // of the call). The mapping is owned by the value returned, which
        // `Camera` keeps in `buffers` and unmaps exactly once, in `Drop`.
        #[expect(unsafe_code, reason = "one mmap of the buffer the driver reported")]
        let ptr = unsafe {
            libc::mmap(
                ptr::null_mut(),
                len,
                libc::PROT_READ | libc::PROT_WRITE,
                libc::MAP_SHARED,
                file.as_raw_fd(),
                offset,
            )
        };
        if ptr == libc::MAP_FAILED {
            return Err(io::Error::last_os_error());
        }
        Ok(Mapped { ptr, len })
    }

    /// The first `len` bytes of the mapping.
    #[expect(unsafe_code, reason = "one slice over the live mapping, read-only")]
    fn as_slice(&self, len: usize) -> &[u8] {
        // SAFETY: `self.ptr` is a live `MAP_SHARED` mapping of
        // `self.len` bytes that outlives the returned slice (it is
        // unmapped only in `Camera::drop`), `len` is clamped to
        // `self.len` by the caller, and the driver has handed the
        // buffer back to us with `DQBUF`, so nothing else writes it
        // while the slice lives.
        unsafe { std::slice::from_raw_parts(self.ptr.cast::<u8>(), len.min(self.len)) }
    }
}

// The mapping is only ever read through `&Camera`, and the fd it belongs
// to moves with it, so a `Camera` can be sent to the capture thread.
// SAFETY: `Mapped` is a plain address and length; nothing in this crate
// shares one between threads, and the mapping is created and destroyed
// on whichever single thread owns the `Camera`.
#[expect(unsafe_code, reason = "a Camera moves to the capture thread whole")]
unsafe impl Send for Camera {}

/// Runs `camera` on a thread, sending frames to `tx` until `stop` is set.
///
/// The channel is expected to be bounded: a full channel drops the frame
/// rather than blocking, because the shell's decoder runs at its own pace
/// and a frame it gets late is worth nothing. Sends are capped for the
/// same reason — the shell's loop has to fold each frame in, and a Pi
/// 3B+ has better things to do than take thirty frames a second. The cap
/// is [`MAX_FPS`] unless the caller asked for another with
/// [`Camera::set_max_fps`]: a shell that reduces the frame before it
/// reaches its loop pays less for one and can afford more of them.
///
/// The camera is dropped on the thread, so joining the returned handle
/// is what guarantees the device is closed.
pub fn spawn(camera: Camera, tx: SyncSender<Frame>, stop: Arc<AtomicBool>) -> JoinHandle<()> {
    spawn_reporting(camera, tx, stop, Duration::MAX, |_, _, _| {})
}

/// [`spawn`], and once, `after` the thread starts, `report` is called
/// with the frame size, the format's four characters and the
/// [`Stats`] so far, for a shell that logs the sustained rate. It runs
/// on the capture thread and is not called when the thread ends first.
pub fn spawn_reporting(
    mut camera: Camera,
    tx: SyncSender<Frame>,
    stop: Arc<AtomicBool>,
    after: Duration,
    report: impl FnOnce(Size, String, Stats) + Send + 'static,
) -> JoinHandle<()> {
    std::thread::spawn(move || {
        let begun = Instant::now();
        let mut report = Some(report);
        let interval = Duration::from_millis(
            1000u64
                .checked_div(u64::from(camera.max_fps()))
                .unwrap_or(1000),
        );
        let mut pace = Pace {
            next: Instant::now(),
            interval,
        };
        while !stop.load(Ordering::Relaxed) {
            if begun.elapsed() >= after
                && let Some(report) = report.take()
            {
                report(camera.size(), camera.format(), camera.stats());
            }
            match camera.frame(POLL) {
                Ok(Some(frame)) => {
                    let now = Instant::now();
                    // A full channel means the core is still on the last
                    // frame; this one is stale already.
                    if pace.due(now) && tx.try_send(frame).is_ok() {
                        pace.sent(now);
                    }
                }
                Ok(None) => {}
                // A device that has gone (unplugged, or the driver
                // unloaded) ends the thread; the shell sees the channel
                // close.
                Err(_) => break,
            }
        }
    })
}

/// When [`spawn`] may send the next frame.
///
/// A deadline that advances by the interval, not by the time of the last
/// send. Comparing against the last send beats against a driver whose own
/// period is a shade under the interval, one frame in two is dropped and
/// the rate halves, while a deadline averages out to the cap whatever the
/// driver's rate.
struct Pace {
    next: Instant,
    interval: Duration,
}

impl Pace {
    /// Whether a frame that came at `now` may be sent.
    fn due(&self, now: Instant) -> bool {
        now >= self.next
    }

    /// The frame that came at `now` was sent. More than an interval behind
    /// (a stalled device, a slow decode), the pace starts again from now
    /// rather than bursting to catch up.
    fn sent(&mut self, now: Instant) {
        self.next = self
            .next
            .checked_add(self.interval)
            .map_or(now, |next| next.max(now));
    }
}

/// How long [`spawn`] waits on each `poll` before checking `stop`.
const POLL: Duration = Duration::from_millis(100);

/// The most frames a second [`spawn`] sends on unless the caller raises
/// it with [`Camera::set_max_fps`].
pub const MAX_FPS: u8 = 10;

// --- the ioctl plumbing --------------------------------------------------

/// Opens a device read-write, which is what the streaming ioctls need.
fn open_rw(path: &Path) -> io::Result<File> {
    OpenOptions::new().read(true).write(true).open(path)
}

/// One `ioctl` with a pointer argument.
///
/// `arg` must point at an initialised value of exactly the type the
/// request number encodes the size of; that is what every caller here
/// does, and it is why the request numbers are derived from `size_of`
/// rather than pasted in.
fn ioctl<T>(fd: RawFd, request: u32, arg: *mut T) -> io::Result<()> {
    // SAFETY: `fd` is a file descriptor owned by a live `File` in every
    // caller, `request` is a `_IOC` number built from `size_of::<T>()`
    // for the same `T` the pointer has, and `arg` points at an
    // initialised, uniquely borrowed `T` that outlives the call. The
    // kernel writes at most `size_of::<T>()` bytes there.
    #[expect(
        unsafe_code,
        reason = "one ioctl with a pointer to a value the request sizes"
    )]
    let r = unsafe { libc::ioctl(fd, request as _, arg.cast::<c_void>()) };
    if r < 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

/// `VIDIOC_QUERYCAP`.
fn query_cap(fd: RawFd) -> io::Result<abi::Capability> {
    let mut cap = abi::Capability::default();
    ioctl(fd, abi::VIDIOC_QUERYCAP, &raw mut cap)?;
    Ok(cap)
}

/// `VIDIOC_S_FMT` or `VIDIOC_TRY_FMT` for one FourCC at one size; the
/// answer is what the driver would give, which may differ in both.
fn try_format(fd: RawFd, request: u32, format: u32, want: Size) -> io::Result<abi::Format> {
    let mut fmt = abi::Format::capture(abi::PixFormat {
        width: u32::from(want.width),
        height: u32::from(want.height),
        pixelformat: format,
        field: abi::FIELD_ANY,
        ..abi::PixFormat::default()
    });
    ioctl(fd, request, &raw mut fmt)?;
    Ok(fmt)
}

/// Sets the first format of the four the driver grants.
///
/// A driver that will not give the format asked for substitutes one of
/// its own and reports success, so the answer is checked rather than the
/// return value. When none of the four is granted outright but the
/// driver's own substitute is one of them, that one is set instead.
fn negotiate(fd: RawFd, want: Size) -> io::Result<abi::PixFormat> {
    negotiate_with(format_order(want), |format| {
        try_format(fd, abi::VIDIOC_S_FMT, format, want).map(|fmt| fmt.pix)
    })
}

/// The formats in the order they are asked for at `want`: planar first
/// above 1280 x 720, where a smaller frame matters, else colour packed
/// first.
fn format_order(want: Size) -> [u32; 4] {
    if want.width > Size::HD.width || want.height > Size::HD.height {
        abi::FORMATS_LARGE
    } else {
        abi::FORMATS
    }
}

/// [`negotiate`] over any way of setting a format, which answers with
/// what the driver would give.
fn negotiate_with(
    order: [u32; 4],
    mut set: impl FnMut(u32) -> io::Result<abi::PixFormat>,
) -> io::Result<abi::PixFormat> {
    let mut substitute = None;
    // A driver that refuses a format outright, rather than substituting
    // one as the specification asks, is asked for the next; its error is
    // kept for when none is granted, since a device another program holds
    // refuses them all.
    let mut refused = None;
    for &format in &order {
        let fmt = match set(format) {
            Ok(fmt) => fmt,
            Err(e) => {
                refused.get_or_insert(e);
                continue;
            }
        };
        if fmt.pixelformat == format {
            return Ok(fmt);
        }
        if substitute.is_none() && convert::luma_step(fmt.pixelformat).is_some() {
            substitute = Some(fmt.pixelformat);
        }
    }
    let Some(format) = substitute else {
        return Err(refused.unwrap_or_else(|| {
            // not shown: a developer's error text; the app maps the failure to a typed reason and no screen shows this
            io::Error::other("the camera offers none of YUYV, NV12, YU12 or GREY")
        }));
    };
    let fmt = set(format)?;
    if fmt.pixelformat == format {
        Ok(fmt)
    } else {
        Err(io::Error::other(
            // not shown: a developer's error text; the app maps the failure to a typed reason and no screen shows this
            "the camera would not settle on a pixel format",
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A camera over `file` whose driver granted `format` at this size.
    fn camera(file: File, format: u32, width: u32, height: u32) -> io::Result<Camera> {
        let pix = abi::PixFormat {
            width,
            height,
            pixelformat: format,
            ..abi::PixFormat::default()
        };
        Camera::with_format(file, Path::new("a camera"), pix)
    }

    /// Invariant: no picture is left in the camera's memory once the camera is closed.
    /// Regression: the buffers are unmapped without a wipe, or only the first of them is wiped, and the last picture of a seed's code stays in them.
    /// Owner: adapter
    #[test]
    fn a_closed_camera_leaves_no_picture_in_its_buffers() {
        const PAGE: usize = 65_536;
        let path = std::env::temp_dir().join(format!("faraday-v4l2-{}", std::process::id()));
        std::fs::write(&path, vec![0xA5u8; 2 * PAGE]).unwrap();
        let file = open_rw(&path).unwrap();
        let buffers =
            [0, PAGE].map(|offset| Mapped::map(&file, PAGE, offset as libc::off_t).unwrap());
        let mut camera = camera(file, abi::PIX_FMT_GREY, 4, 4).unwrap();
        camera.buffers.extend(buffers);
        drop(camera);
        let left = std::fs::read(&path).unwrap();
        let _ = std::fs::remove_file(&path);
        assert_eq!(left.len(), 2 * PAGE);
        assert!(left.iter().all(|&b| b == 0));
    }

    /// Invariant: a frame taller or wider than the limit is shrunk to it with its colour, and one at the limit passes whole.
    /// Regression: a 1920 by 8700 mode reached the scanner whole and cost it seconds a frame (main 74cd78c7d).
    /// Owner: adapter
    #[test]
    fn a_tall_frame_is_shrunk_to_the_limit() {
        for ((width, height), want) in [
            ((8u16, 1920u16), (8, 1920)),
            ((8, 4000), (2, 1333)),
            ((1920, 8), (1920, 8)),
            ((4000, 8), (1333, 2)),
        ] {
            let dev = File::open("/dev/null").unwrap();
            let (cols, rows) = (u32::from(width), u32::from(height));
            let camera = camera(dev, abi::PIX_FMT_YU12, cols, rows).unwrap();
            let bytes = vec![128u8; usize::from(width) * usize::from(height) * 3 / 2];
            let frame = camera.convert(&bytes).unwrap();
            assert_eq!((frame.width, frame.height), want);
            let (w, h) = (usize::from(want.0), usize::from(want.1));
            assert_eq!(frame.luma.len(), w * h);
            let (cw, ch) = faraday_camera::scale::chroma_size(w, h);
            assert_eq!(frame.chroma.as_ref().unwrap().len(), cw * ch * 2);
        }
    }

    /// Invariant: a frame size no camera has, nothing or more than a buffer may hold, is refused when the camera is opened.
    /// Regression: the driver's word is taken, and each frame asks for the memory it claims.
    /// Owner: adapter
    #[test]
    fn a_frame_size_no_camera_has_is_refused() {
        for (w, h) in [(0, 480), (640, 0), (4096, 4097), (u32::MAX, u32::MAX)] {
            let dev = File::open("/dev/null").unwrap();
            assert!(camera(dev, abi::PIX_FMT_GREY, w, h).is_err(), "{w} x {h}");
        }
    }

    /// Invariant: frames go on at the cap whatever the driver's own rate, and a stall is not made up for with a burst.
    /// Regression: the time since the last frame sent is compared, and a camera a little faster than the cap gives half the frames; or a Pi is handed every frame of a fast one to decode.
    /// Owner: adapter
    #[test]
    fn frames_are_sent_at_the_cap_whatever_the_drivers_rate() {
        let ms = Duration::from_millis;
        // How many frames are sent of those a driver gives, one every
        // `period`, in the ten seconds from `from`.
        fn sent(pace: &mut Pace, from: Instant, period: Duration) -> u32 {
            let mut sent = 0;
            let mut now = from;
            while now < from + Duration::from_secs(10) {
                if pace.due(now) {
                    pace.sent(now);
                    sent += 1;
                }
                now += period;
            }
            sent
        }
        let start = Instant::now();
        let mut pace = Pace {
            next: start,
            interval: ms(100),
        };
        for (n, period) in [33, 95].into_iter().enumerate() {
            let from = start + Duration::from_secs(10) * n as u32;
            let n = sent(&mut pace, from, ms(period));
            assert!((98..=101).contains(&n), "{n} frames at one in {period} ms");
        }
        // A minute with no frame, then a fast driver again.
        let n = sent(&mut pace, start + Duration::from_secs(80), ms(33));
        assert!((98..=101).contains(&n), "{n} frames after a stall");
    }

    /// Invariant: of several nodes' failures the strongest names the thing to fix: refused, then in use, then missing.
    /// Regression: a box with one refused node and one missing said No camera found.
    /// Owner: adapter
    #[test]
    fn refused_outranks_in_use_outranks_missing() {
        assert!(Failure::Refused > Failure::InUse);
        assert!(Failure::InUse > Failure::NotFound);
    }

    /// A driver that grants exactly the formats in `offers` and, for any
    /// other, answers with the first of them, as the specification asks.
    fn driver(
        offers: &[u32],
        asked: &mut Vec<u32>,
    ) -> impl FnMut(u32) -> io::Result<abi::PixFormat> {
        let offers = offers.to_vec();
        move |format| {
            asked.push(format);
            let given = if offers.contains(&format) {
                format
            } else {
                offers[0]
            };
            Ok(abi::PixFormat {
                pixelformat: given,
                ..abi::PixFormat::default()
            })
        }
    }

    /// Invariant: at full HD a camera that offers YU12 is opened in it, on the first ask.
    /// Regression: the planar formats came after packed ones, and a Pi's camera gave no 1080p frames (main 9b1ba5f88).
    /// Owner: adapter
    #[test]
    fn full_hd_opens_in_yu12_when_the_camera_offers_it() {
        let mut asked = Vec::new();
        let got = negotiate_with(
            format_order(Size::FULL_HD),
            driver(&[abi::PIX_FMT_YUYV, abi::PIX_FMT_YU12], &mut asked),
        )
        .unwrap();
        assert_eq!(got.pixelformat, abi::PIX_FMT_YU12);
        assert_eq!(asked, [abi::PIX_FMT_YU12]);
    }

    /// Invariant: a camera that offers only YUYV still opens at full HD, in YUYV.
    /// Regression: a camera without a planar format was refused at 1080p and gave no picture.
    /// Owner: adapter
    #[test]
    fn a_yuyv_only_camera_still_opens_at_full_hd() {
        let mut asked = Vec::new();
        let got = negotiate_with(
            format_order(Size::FULL_HD),
            driver(&[abi::PIX_FMT_YUYV], &mut asked),
        )
        .unwrap();
        assert_eq!(got.pixelformat, abi::PIX_FMT_YUYV);
    }

    /// Invariant: at 720p and below the packed colour format is asked for first.
    /// Regression: the full HD order was used at every size, doubling the bytes of a webcam frame.
    /// Owner: adapter
    #[test]
    fn at_720p_and_below_the_packed_format_stays_first() {
        let mut asked = Vec::new();
        let got = negotiate_with(
            format_order(Size::HD),
            driver(&[abi::PIX_FMT_YUYV, abi::PIX_FMT_YU12], &mut asked),
        )
        .unwrap();
        assert_eq!(got.pixelformat, abi::PIX_FMT_YUYV);
    }

    /// Invariant: a driver that refuses a format with an error is asked for the next, and one that refuses them all gives its own reason.
    /// Regression: the first refusal ends the search, so a camera with another format gives no picture; or a camera another program holds is said to have no format.
    /// Owner: adapter
    #[test]
    fn a_refused_format_is_passed_over_and_its_reason_kept() {
        let busy = || io::Error::from_raw_os_error(libc::EBUSY);
        let got = negotiate_with(abi::FORMATS, |format| {
            if format == abi::PIX_FMT_YUYV {
                return Err(busy());
            }
            Ok(abi::PixFormat {
                pixelformat: format,
                ..abi::PixFormat::default()
            })
        });
        assert_eq!(got.unwrap().pixelformat, abi::PIX_FMT_NV12);
        let Err(none) = negotiate_with(abi::FORMATS, |_| Err(busy())) else {
            panic!("a camera that refuses every format has none");
        };
        assert_eq!(Failure::of_io(&none), Some(Failure::InUse));
    }
}
