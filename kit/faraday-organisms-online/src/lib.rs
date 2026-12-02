//! The kit's organisms level: faraday-ui's host strip drawing (faraday-host's). Section 09 §3.3.

#![warn(missing_docs)]
pub mod strip;

pub use faraday_atoms::{Drawn, Laid, Offered, Placement, PlainRef, Pressed, Shown, Style, Ui};
/// The screens the strip's Size menu lists, width and height in dp.
pub use faraday_tokens::dims::PREVIEW_SIZES;
