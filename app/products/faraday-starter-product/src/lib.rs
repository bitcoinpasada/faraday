//! The Starter's product crate: the settings owner and the Starter's composite outside the lock
//! scope; the session, the vaults and the online app inside it.
//! Section 09 §4.8: the product's shape (06 §2, §4, §5.3).

#![cfg_attr(
    not(test),
    deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)
)]

mod l1;
mod model;
mod msg;
mod page;
mod practice;
mod present;
mod starter;
mod state;
#[cfg(test)]
mod tests;
mod update;

pub use model::{Body, DemoBody, DemoOver, DemoScreen, Over};
pub use msg::{Msg, Press};
pub use starter::{MODES, Starter, StarterOptions, version_line, window_title};
pub use state::StarterApp;

/// The Starter's composite as a top state: `Feature<State = StarterApp, Out = Top>`.
pub struct Outside;
