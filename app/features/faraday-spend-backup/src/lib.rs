//! A step-flow feature of the app: Spend from a backup.
//! Section 09 §4.4: the `StepFlow` type in place of the unit struct, and its `Step`.

#![cfg_attr(
    not(test),
    deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)
)]

mod accounts;
mod around;
mod guess;
mod intake;
mod kept;
mod model;
mod msg;
mod opens;
mod payers;
mod present;
mod several;
mod several_card;
mod slots;
mod state;
mod tab;
#[cfg(test)]
mod tests;
mod update;
mod vault;

use faraday_kernel::{CarryName, JobKind};
use faraday_port::values::Anchor;

pub use accounts::Accounts;
pub use around::{Around, strays};
pub use guess::{Guess, GuessWay, Kind, MULTI_ORDER, SINGLE, Stepped};
pub use intake::{
    Arrived, AutoOpen, FileTaken, PartForm, PartRead, PsbtArrival, SeedRead, UnderWay, WalletFile,
    arrived, auto_open, file_taken, may_rebuild, part_form, part_read, psbt_arrival,
    seed_fingerprint, seed_read,
};
pub use model::Model;
pub use msg::{Ask, Msg, Out, Own, Press, Why};
pub use opens::{Opens, Sheet, Sheets};
pub use several::{Form, Lacks, NotTaken, Several};
pub use slots::{Found, Slot, found, held_toward_quorum, slots};
pub use state::{Asked, Lines, SpendBackup, Standing, State};
pub use tab::{Came, From, Open, Page, Question, Route};
pub use update::{Answer, Refusal, Step, needed};

/// The kernel jobs this feature starts.
pub const JOBS: &[JobKind] = &[];
/// The entries this feature carries over a lock.
pub const CARRY: &[CarryName] = &[kept::KEPT];
/// Each page (06 §4.2).
pub const ANCHORS: &[Anchor] = &[Anchor {
    scope: "spend_backup.SpendBackup",
    n: 0,
}];
