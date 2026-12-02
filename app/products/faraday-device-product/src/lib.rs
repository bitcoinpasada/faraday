//! The device app's product crate: the owners, the device app (its frame and the device
//! composite), and the runtime's `Root` for it.
//! Section 09 §4.8: the product's shape (06 §2, §4, §5.1).

#![warn(missing_docs)]

#![cfg_attr(
    not(test),
    deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)
)]

mod l1;
mod model;
mod msg;
mod page;
mod present;
mod root;
mod state;
#[cfg(test)]
mod tests;
mod update;

use faraday_kernel::Public;

pub use faraday_present::Pressed;
pub use model::{Body, Over};
pub use msg::{AppPress, Msg, Press};
pub use root::{Device, MODES, NoOptions};
pub use state::DeviceApp;
pub use update::Refusal;

/// The app: `Feature<State = DeviceApp, Out = Top>`.
pub struct App;

/// Its pages (06 §4.2).
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Page {
    /// The device's pages.
    Device(faraday_device::Page),
    /// The vault area's pages.
    Vaults(faraday_vaults::Page),
    /// The Settings pages.
    Settings(faraday_settings::Page),
    /// The page that tells the self-test failed.
    SelfTestFailed,
}
