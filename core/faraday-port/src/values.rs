//! The display's and the machine's facts the kit may name (P4).

/// The name the app gives a place it draws; the kernel's view orders and the kit's motion store
/// key by it (section 04, K10).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Anchor {
    /// The area the place belongs to.
    pub scope: &'static str,
    /// The place's number within its area.
    pub n: u32,
}

/// Which way a panel shows the app.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Orientation {
    /// Wider than tall.
    #[default]
    Landscape,
    /// Taller than wide.
    Portrait,
}

/// A point in whole pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Point {
    /// The horizontal coordinate.
    pub x: i32,
    /// The vertical coordinate.
    pub y: i32,
}

/// What the removable medium is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Medium {
    #[default]
    /// A USB stick.
    Stick,
    /// An SD card in the computer's card reader.
    SdCard,
    /// The desktop's own disk.
    Desktop,
}

/// Faraday Demo's preview of a device's size: the size shown, in dp; `None` is the window's
/// own size.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Preview {
    /// The size chosen, or `None`.
    pub chosen: Option<(u16, u16)>,
    /// The window's own size in pixels, whatever size is chosen: what the Size menu names for This
    /// window (`docs/DESKTOP-HOST.md` §10.1). The window's adapter says it in the display it
    /// hands; zero where it has not.
    pub window: (u16, u16),
}

impl Preview {
    /// A preview of `chosen` with the window's size not yet said.
    #[must_use]
    pub const fn of(chosen: Option<(u16, u16)>) -> Self {
        Self {
            chosen,
            window: (0, 0),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
/// The display's size and density.
pub struct Display {
    /// The width in dp.
    pub width: u16,
    /// The height in dp.
    pub height: u16,
    /// The dots per inch.
    pub dpi: u16,
    /// The display's orientation.
    pub orientation: Orientation,
    /// The screen may be turned; its native orientation.
    pub rotation_offered: Option<Orientation>,
    /// The picture goes to an external screen.
    pub external: bool,
    /// Faraday Demo's preview of a device's size, and the size chosen.
    pub preview: Option<Preview>,
}

/// How soon the next tick wants to come (02 §3.3): the kit's frame output says it, and the
/// port's frame carries it to the adapter.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pace {
    /// The scroll is at rest.
    Rest,
    /// The scroll is moving.
    Moving,
}
pub use crate::event::{Key, KeyBy, Typed};
