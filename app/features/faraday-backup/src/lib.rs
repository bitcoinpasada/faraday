//! A step-flow feature of the app: Back up: the checklist, its codex32 item and its board.
//! Section 09 §4.4: the `StepFlow` type in place of the unit struct, and its `Step`.
#![cfg_attr(
    not(test),
    deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)
)]

mod board_host;
#[cfg(test)]
mod board_tests;
mod checklist;
mod codex32;
mod copy;
mod files;
mod kef;
mod key;
mod lock;
mod model;
mod msg;
mod old;
mod old_card;
mod plain_files;
mod plan;
mod present;
mod quick;
mod quick_card;
mod release;
mod seed_files;
mod shape;
mod split;
mod split_card;
mod spots;
mod state;
mod stick_files;
mod sticks_item;
#[cfg(feature = "test-support")]
pub mod test_support;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_codex32;
#[cfg(test)]
mod tests_copy;
#[cfg(test)]
mod tests_kef;
#[cfg(test)]
mod tests_names;
#[cfg(test)]
mod tests_plan;
#[cfg(test)]
mod tests_spots;
mod update;
mod vault;

use faraday_kernel::{CarryName, JobKind, Public};
use faraday_port::values::Anchor;

pub use faraday_board as board;

pub use checklist::{Kind, Title};
pub use codex32::rules::{
    Differs, Found, Mark, Proof, Rotation, check, next_index, not_destroyed, prove, rotation,
    stick_name, stick_name_is, stick_names,
};
pub use key::seed_gives_wallet;
pub use lock::{HandedVault, Handover, PlanNow, Returned};
pub use model::Model;
pub use msg::{From, KeepPress, KefMsg, Msg, Out, Own, Press, QuickPress, waits_for_the_stick};
pub use old::Old;
pub use plain_files::PlainPress;
pub use plan::{recorded_plan, without_old};
pub use spots::{KeptBackup, KeptSpot, kept_backup};
pub use state::{BackUp, State};
pub use update::{Answer, ItemState, Refusal, Step};

/// Its screens (06 §4.2).
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Page {
    /// Back up.
    Backup,
}

/// The jobs this feature runs.
pub const JOBS: &[JobKind] = &[];
/// The values this feature carries across a lock.
pub const CARRY: &[CarryName] = &[];
/// Each page (06 §4.2).
pub const ANCHORS: &[Anchor] = &[Anchor {
    scope: "backup.Backup",
    n: 0,
}];
