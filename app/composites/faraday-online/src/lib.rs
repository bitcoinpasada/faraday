//! The online composite: the device composite, the Demo's strip and Transfer.
//! Section 09 §4.7: the composite's shape (06 §1, §4.1, §4.2).
#![cfg_attr(
    not(test),
    deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)
)]

mod model;
mod msg;
mod page;
mod present;
mod state;
mod update;

use faraday_kernel::{CarryName, JobKind, Public, settings, vaults};
use faraday_port::values::Anchor;

pub use faraday_device::frame::FrameSheetModel;
pub use faraday_organisms_online::strip::above as above_strip;
pub use model::{Body, Over};
pub use msg::{Msg, Out, Press};
pub use present::{body, frame_model, guide_spot, osk_press, over, shown, strip};
pub use state::{OnlineApp, State};
pub use update::Refusal;

/// The feature: `Feature<State = OnlineApp, Out = Top>`.
pub struct Online;

/// Its screens (06 §4.2).
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Page {
    /// The device page.
    Device(faraday_device::Page),
    /// The transfer page.
    Transfer,
    /// An owner's page: the kernel's type; the product presents it (06 §4.2).
    Vaults(vaults::Page),
    /// The settings page.
    Settings(settings::Page),
    /// The self test failed page.
    SelfTestFailed,
}

/// The jobs the area starts: none.
pub const JOBS: &[JobKind] = &[];
/// What the area keeps across a lock: nothing.
pub const CARRY: &[CarryName] = &[];
/// The anchors the area declares: none.
pub const ANCHORS: &[Anchor] = &[];

#[cfg(test)]
mod tests;
