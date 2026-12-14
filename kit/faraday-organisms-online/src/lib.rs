//! The kit's organisms level: faraday-ui's host strip drawing (faraday-host's). Section 09 §3.3.

pub mod strip;

pub use faraday_atoms::{Drawn, Laid, Offered, PlainRef, Pressed, Shown, Style, Ui};
/// The resolution in pixels each of them stands for, named in the menu.
pub use faraday_tokens::dims::PREVIEW_PIXELS;
/// The screens the strip's Size menu lists, width and height in dp.
pub use faraday_tokens::dims::PREVIEW_SIZES;
