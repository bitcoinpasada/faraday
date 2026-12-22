//! A feature of the app: the scan sheet, its read card and the QR view.
//! Section 09 §4.4 and §4.6, §4.7: the feature's shape.

#![cfg_attr(
    not(test),
    deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)
)]

#[cfg(test)]
mod hostile_tests;
mod model;
mod msg;
mod page;
mod present;
#[cfg(test)]
mod purposes_tests;
mod qr;
mod state;
#[cfg(test)]
mod tests;
mod update;
mod words;

use faraday_kernel::{CarryName, JobKind};
use faraday_port::values::Anchor;

pub use faraday_scan_part::{
    Gone, Kind, OpenedFile, Route, Way, Whole, on_chain, opened_file, opened_kind, said,
    unknown_kind,
};
pub use model::Model;
pub use msg::{Beside, Msg, Out, Press};
pub use qr::{Enveloped, Fault, QrShow, QrView, Title};
pub use state::State;
pub use update::{Refusal, Said};
pub use words::{fact, made, way};

/// How long after the camera was asked a frame is waited for before the picture's line says the
/// camera sends none (`docs/QR.md` §8 item 6).
pub(crate) const NO_PICTURE_MS: u64 = faraday_organisms::NO_PICTURE_MS;

/// How long a code seen at a size the scanner reads, and not read, is waited on before the picture's
/// line says how to hold it (`docs/QR.md` §8 item 8).
pub(crate) const POOR_PICTURE_MS: u64 = faraday_organisms::POOR_PICTURE_MS;

/// The feature: `Feature`, `Present` and `faraday_present::Page`.
pub struct Scan;

/// The kernel jobs this feature starts.
pub const JOBS: &[JobKind] = &[];
/// The entries this feature carries over a lock.
pub const CARRY: &[CarryName] = &[];
/// The anchor the frame reports whether the page stood the session pane under (`Laid::Room`).
pub const PANE_ROOM: Anchor = Anchor {
    scope: "scan.Pane",
    n: 4,
};
/// Each page and sheet (06 §4.2).
pub const ANCHORS: &[Anchor] = &[
    Anchor {
        scope: "scan.Scan",
        n: 0,
    },
    Anchor {
        scope: "scan.Qr",
        n: 1,
    },
    page::SCROLL,
    page::COVER,
    PANE_ROOM,
];
