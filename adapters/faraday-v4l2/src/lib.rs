//! An adapter: V4L2 capture (09 §6).

#![warn(missing_docs)]

mod ioctl;

use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::sync::mpsc::SyncSender;
use std::thread::JoinHandle;
use std::time::Duration;

pub use faraday_camera::Frame;
pub use ioctl::{grab_input, wait_vblank};

/// The most frames a second a `Camera` sends on.
pub const MAX_FPS: u8 = 10;

/// A capture size.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Size {
    /// The width in pixels.
    pub width: u16,
    /// The height in pixels.
    pub height: u16,
}

impl Size {
    /// A VGA capture size.
    pub const VGA: Size = Size {
        width: 640,
        height: 480,
    };
    /// A high-definition capture size.
    pub const HD: Size = Size {
        width: 1280,
        height: 720,
    };
    /// A full high-definition capture size.
    pub const FULL_HD: Size = Size {
        width: 1920,
        height: 1080,
    };
}

/// Why a camera did not open, as far as the kernel's error says.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Failure {
    /// No camera was found.
    NotFound,
    /// The camera is in use.
    InUse,
    /// The camera refused.
    Refused,
}

impl Failure {
    /// The reason an I/O error from opening or setting up a camera gives.
    #[must_use]
    pub fn of_io(_error: &io::Error) -> Option<Failure> {
        todo!()
    }
}

/// What a camera counted since it opened.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Stats {
    /// The buffers taken from the camera.
    pub dequeued: u32,
    /// The buffers the camera flagged.
    pub flagged: u32,
    /// The buffers that came in short.
    pub short: u32,
}

/// An open capture device; dropping it wipes and unmaps its buffers (P28).
pub struct Camera {
    _private: (),
}

impl Camera {
    /// Opens the camera at the path, asking for the size.
    pub fn open(_path: &Path, _want: Size) -> io::Result<Camera> {
        todo!()
    }

    /// The size the camera gives.
    #[must_use]
    pub fn size(&self) -> Size {
        todo!()
    }

    /// Sets the most frames a second to take.
    pub fn set_max_fps(&mut self, _fps: u8) {
        todo!()
    }

    /// What the camera counted so far.
    #[must_use]
    pub fn stats(&self) -> Stats {
        todo!()
    }

    /// The pixel format the camera gives, as text.
    #[must_use]
    pub fn format(&self) -> String {
        todo!()
    }

    /// Takes the next frame, waiting no longer than the timeout.
    pub fn frame(&mut self, _timeout: Duration) -> io::Result<Option<Frame>> {
        todo!()
    }
}

/// The first capture device, if there is one.
#[must_use]
pub fn find() -> Option<PathBuf> {
    todo!()
}

/// Finds a camera, or gives the failure.
pub fn find_or_failure() -> Result<PathBuf, Failure> {
    todo!()
}

/// Runs a camera on its own thread, sending each frame.
pub fn spawn(_camera: Camera, _tx: SyncSender<Frame>, _stop: Arc<AtomicBool>) -> JoinHandle<()> {
    todo!()
}
