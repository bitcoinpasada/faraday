//! The camera's asks and value types (02 §3.7, §4.4).

use faraday_text::Text;

use crate::ask::{Answer, Ask, AskId, request};
use crate::bytes::Bytes;

/// The adapter's name for a camera, as `CameraInfo::id` gives it.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct CameraId(pub Text);

/// A camera an adapter can open: its id and the name it gives.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CameraInfo {
    /// The camera's id.
    pub id: CameraId,
    /// The camera's name as the system gives it.
    pub name: Text,
}

/// Starts a stream on the chosen camera, or the adapter's first.
pub struct On {
    /// The camera to start; `None` is the system's default.
    pub camera: Option<CameraId>,
}
request!(On => Result<Started, Failure>;
    into a => Ask::Camera(a);
    take r @ Answer::Camera(r),
    fault Err(Failure::Adapter));

/// A stream is on: named by the `AskId` of the `On` that started it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Started {
    /// The ask that started the stream these frames belong to.
    pub stream: AskId,
}

/// Why the camera gives no frames.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Failure {
    /// The person or the system refused the camera.
    Refused,
    /// Another program holds the camera.
    InUse,
    /// The named camera is not there.
    NotFound,
    /// No camera answers now.
    Unavailable,
    /// The camera gives no format the scan reads.
    Unsupported,
    /// P9: the wrong answer for the ask.
    Adapter,
}

/// One camera frame in grey levels.
pub struct CameraFrame {
    /// The frame's width in pixels.
    pub width: u16,
    /// The frame's height in pixels.
    pub height: u16,
    /// One luma byte per pixel, row by row.
    pub luma: Bytes,
    /// NV12's plane; a grey preview without it.
    pub chroma: Option<Bytes>,
}

/// What one scan pass saw of a code.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct QrSeen {
    /// The frame's size.
    pub width: u16,
    /// The frame's height in pixels.
    pub height: u16,
    /// The code's corners in the frame: top-left, top-right, bottom-right, bottom-left.
    pub corners: [(u16, u16); 4],
    /// One module's side, in frame pixels.
    pub module_px: f32,
    /// The pass read it.
    pub read: bool,
    /// The pass looked at the whole frame, not a reduced copy of it.
    pub whole: bool,
}
