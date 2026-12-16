//! A part of the app: the computer's dice, the one-die roller and the five-dice roller
//! (`docs/CODEX32.md` §5.6), shared by Add randomness and the codex32 worksheet so that no
//! feature depends on another. The rollers hold the logic only: their drawing is the host
//! feature's, because a part names no kit crate.

#![cfg_attr(
    not(test),
    deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)
)]

mod five;
mod pad;
mod roller;
#[cfg(test)]
mod tests;
mod timing;

pub use five::{Act as FiveAct, FiveRoller, REACHES, Reach, Where};
pub use pad::{Pad, STRONG_BITS};
pub use roller::{Act, PerClick, Roller, Sim};
