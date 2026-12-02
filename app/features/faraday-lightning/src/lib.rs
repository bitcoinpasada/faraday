//! A feature of the app: Lightning keys and invoices.
//! Section 09 §4.4 and §4.6, §4.7: the feature's shape.

#![warn(missing_docs)]

#![cfg_attr(
    not(test),
    deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)
)]

mod invoice;
mod lightning;
mod model;
mod msg;
mod page;
mod present;
mod state;
#[cfg(test)]
mod tests;
mod update;

use faraday_kernel::{CarryName, JobKind, Public};
use faraday_port::values::Anchor;

pub use invoice::{FIELD_MAX, InvoiceFlow, InvoiceOwn, InvoiceRefusal, InvoiceStep, Read};
pub use lightning::{
    LightningFlow, LightningOwn, LightningRefusal, LightningStep, NodeSource, SHOW_GATE,
};
pub use model::Model;
pub use msg::{InvoicePress, LightningPress, Msg, Out, Press};
pub use state::State;
pub use update::Refusal;

/// The feature: `Feature`, `Present` and `faraday_present::Page`.
pub struct Lightning;

/// Its screens (06 §4.2).
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Page {
    /// The Lightning keys flow.
    Lightning,
    /// The invoice and offer reading flow.
    Invoice,
}

/// The kernel jobs this feature starts: none.
pub const JOBS: &[JobKind] = &[];
/// The entries this feature carries over a lock: none.
pub const CARRY: &[CarryName] = &[];
/// Each page and sheet (06 §4.2).
pub const ANCHORS: &[Anchor] = &[
    Anchor {
        scope: "lightning.Lightning",
        n: 0,
    },
    Anchor {
        scope: "lightning.Invoice",
        n: 1,
    },
];
