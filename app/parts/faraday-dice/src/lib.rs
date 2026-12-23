//! A part of the app: the computer's die (`docs/CODEX32.md` §5.6), apart from Add randomness so
//! that no feature depends on another. The roller holds the logic only: its drawing is the host
//! feature's, because a part names no kit crate.

#![cfg_attr(
    not(test),
    deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)
)]

mod pad;
mod roller;
mod timing;

pub use pad::{Pad, STRONG_BITS};
pub use roller::{Act, PerClick, Roller, Sim};
