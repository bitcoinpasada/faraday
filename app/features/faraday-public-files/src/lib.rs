//! A feature of the app: a wallet's public files.
//! Section 09 §4.4 and §4.6, §4.7: the feature's shape.

#![cfg_attr(
    not(test),
    deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)
)]

mod backing;
mod checklist;
mod code;
mod files;
mod keys;
mod kind;
mod model;
mod msg;
mod page;
mod pictures;
mod present;
mod sheets;
mod sp;
mod state;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_built;
mod update;

use faraday_kernel::{CarryName, JobKind};
use faraday_port::values::Anchor;

pub use backing::Backing;
pub(crate) use checklist::address_waits;
pub use checklist::{Order, inputs_of, kinds, parts};
pub use files::{
    Inputs, Made, Part, Shown, Then, answer_kept, code_head, file_stem, file_text, files, made,
    parts_made,
};
pub(crate) use keys::{account_key_files, is_here, key_code, key_rows, one_key_file};
pub use kind::{CodeRow, MORE, OFFERED, PublicFile, offers};
pub use model::Model;
pub use msg::{KeyOut, Msg, Out, Press, Ready};
pub(crate) use pictures::pngs;
pub use pictures::{Codes, Picture, part_line};
pub use present::{Refusal, Toast};
pub use sheets::Built;
pub use state::State;

/// The feature: `Feature`, `Present` and `faraday_present::Page`.
pub struct PublicFiles;

/// The kernel jobs this feature starts.
pub const JOBS: &[JobKind] = &[update::MAKE];
/// The entries this feature carries over a lock.
pub const CARRY: &[CarryName] = &[];
/// The anchors this feature names.
pub const ANCHORS: &[Anchor] = &[
    Anchor {
        scope: "public_files.Sheet",
        n: 0,
    },
    present::SCROLL,
];
