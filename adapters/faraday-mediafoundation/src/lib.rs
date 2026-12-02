//! An adapter: Media Foundation capture (09 §6).

#![warn(missing_docs)]

use std::sync::mpsc::SyncSender;

pub use faraday_camera::{Failure, Frame};

/// The widest frame kept, in pixels.
pub const MAX_WIDTH: usize = 1280;

/// The most frames a second a `Camera` sends on.
pub const MAX_FPS: u8 = 10;

/// A frame from a plane Media Foundation gave.
#[must_use]
pub fn from_plane(
    _plane: &[u8],
    _width: usize,
    _height: usize,
    _stride: usize,
    _chroma: Option<(&[u8], usize)>,
) -> Option<Frame> {
    todo!()
}

/// The failure an HRESULT stands for, if it stands for one.
#[must_use]
pub fn failure_of_hresult(_hr: u32) -> Option<Failure> {
    todo!()
}

/// The failure a stream status stands for, if it stands for one.
#[must_use]
pub fn failure_of_status(_status: i32) -> Option<Failure> {
    todo!()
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

/// The cameras found.
#[must_use]
pub fn devices() -> Vec<Device> {
    todo!()
}

/// A camera that is open.
pub struct Camera {
    _private: (),
}

impl Camera {
    /// Starts a camera and sends its frames down the channel.
    pub fn start(_link: Option<&str>, _tx: SyncSender<Message>) -> Camera {
        todo!()
    }
}
