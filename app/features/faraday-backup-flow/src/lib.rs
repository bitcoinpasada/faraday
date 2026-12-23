//! A step-flow feature of the app: the backup flow.
//! Section 09 §4.4: the `StepFlow` type in place of the unit struct, and its `Step`.
#![expect(dead_code, reason = "the fields are read once the bodies are written")]
#![cfg_attr(
    not(test),
    deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)
)]

mod bind;
mod board_host;
mod edit;
mod figures;
mod flow;
mod gone;
mod gpg_name;
mod gpg_restore;
mod handed;
mod holds;
mod kept;
mod key_backup;
mod kind;
mod layout;
mod let_go;
mod live;
mod lock_list;
mod make;
mod model;
mod msg;
mod pills;
mod plan;
mod present;
mod round_copy;
mod sealings;
mod seed_names;
mod state;
mod stick_files;
mod sticks;
mod update;
mod vaults_step;
mod wallet;
mod wallet_edit;
mod write;

#[cfg(test)]
mod flow_tests;
#[cfg(test)]
mod kept_tests;
#[cfg(test)]
mod lock_tests;
#[cfg(test)]
mod screen_tests;
#[cfg(any(test, feature = "test-support"))]
pub mod test_support;
#[cfg(test)]
mod tests;

use faraday_kernel::{CarryName, JobKind};
use faraday_port::values::Anchor;

pub use bind::READ_VAULT;
pub use flow::{BackupFlow, Dropped};
pub use gpg_name::{is_public_key, scanned_gpg_name};
pub use handed::{Handed, HandedVault, Marked, PlanNow};
pub use holds::{HOLDS, Hold, Holds};
pub use kept::{KEPT, Kept};
pub use key_backup::KeyBackup;
pub use kind::{Kind, MIN_PLACES, Step};
pub use make::{Entry, KeysNotMade, MAKE, MadeKeys, MakeWhy};
pub use model::Model;
pub use msg::{KeepPress, LinePress, Msg, Out, Own, Press, RoomRead, Said, Wrote};
pub use pills::SticksWanted;
pub use plan::{Plan, PublicOn, Target, Tidied, VaultPlan, stick_target, target_stick};
pub use state::State;
pub use sticks::{Bound, Confirm, Pick, Problem, Sealed, Slot, Subject, VaultRead, Written};
pub use update::{Answer, Refusal};
pub use wallet::{Again, SeedKept, ShapeKept, WalletPart};
pub use wallet_edit::Stays;
pub use write::{READ_BACK, Sending, Taken, Taking, WRITE};

/// The jobs this feature runs.
pub const JOBS: &[JobKind] = &[WRITE, READ_BACK, MAKE, READ_VAULT];
/// The values this feature carries across a lock.
pub const CARRY: &[CarryName] = &[HOLDS, KEPT];
/// Each page (06 §4.2).
pub const ANCHORS: &[Anchor] = &[Anchor {
    scope: "backup_flow.BackupFlow",
    n: 0,
}];
