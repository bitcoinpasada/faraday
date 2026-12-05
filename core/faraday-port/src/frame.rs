//! The frame out (02 §5).

use crate::values::Pace;

/// An axis-aligned rectangle in whole pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rect {
    /// The left edge in pixels.
    pub x: i32,
    /// The top edge in pixels.
    pub y: i32,
    /// The width in pixels.
    pub w: i32,
    /// The height in pixels.
    pub h: i32,
}

/// A band moved vertically since the last frame (a scroll): the rows the adapter last took
/// inside `band` now stand `dy` rows lower (higher for a negative `dy`), but for the rows the
/// move brought into view, which the frame painted. An adapter that ignores it is right.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Moved {
    /// The rows the move covers.
    pub band: Rect,
    /// How many rows lower the band's rows now stand.
    pub dy: i16,
}

/// A place a press belongs to the window, not the app.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Region {
    /// A press there moves the window.
    MovesWindow(Rect),
}

/// One frame the app hands the adapter to show.
pub struct Frame<'a> {
    /// The frame's width in pixels.
    pub width: u16,
    /// The frame's height in pixels.
    pub height: u16,
    /// Premultiplied RGBA8888, row-major, width x height x 4 bytes; the
    /// adapter converts to its panel's format.
    pub rgba: &'a [u8],
    /// Rectangles that may have changed since the last frame.
    pub changed: &'a [Rect],
    /// A band moved by dy since the last frame (a scroll).
    pub moved: Option<Moved>,
    /// Places a press belongs to the window, not the app.
    pub regions: &'a [Region],
    /// How soon the next frame is wanted.
    pub pace: Pace,
}
