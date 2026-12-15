//! A feature of the app: Secure Boot keys: its flow in KeyGen and Backup.
//! Section 09 §4.4 and §4.6, §4.7: the feature's shape.
//!
//! Making an owner's keys for the backup flow (`Msg::Make`, answered by `Out::Made` with the
//! record, the owner GUID and the enrolment files), and the sheet over an open vault's Secure
//! Boot record: the enrolment policy and files, Sign or check for the EFI images of the Inbox,
//! and a boot program signed only when it is a Faraday release's own (F134). The keys and the
//! signing are `faraday-keys`' and `faraday-sb`'s: this crate never holds a key, builds no
//! signing job and reaches the private keys only through the open vaults' own calls.

#![cfg_attr(
    not(test),
    deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)
)]

mod facts;
mod make;
mod model;
mod msg;
mod page;
mod present;
mod release;
mod said;
mod state;
#[cfg(test)]
mod tests;
mod update;

use faraday_kernel::{CarryName, JobKind};
use faraday_port::values::Anchor;

pub use facts::{Failure, Shown, guid_text};
pub use make::{Built, MakeRefusal};
pub use model::Model;
pub use msg::{Msg, Out, Part, Press};
pub use release::Judged;
pub use said::Said;
pub use state::{Backup, Page, State, Subject};
pub use update::Refusal;

/// The feature: `Feature`, `Present` and `faraday_present::Page`.
pub struct SecureBoot;

/// The keys made on the pool: three RSA key generations and the enrolment's signatures.
pub(crate) const JOB_MAKE: JobKind = JobKind("secure-boot.make");

/// The kernel jobs this feature starts.
pub const JOBS: &[JobKind] = &[JOB_MAKE];
/// The entries this feature carries over a lock.
pub const CARRY: &[CarryName] = &[];

/// Where a page's scroll stands.
pub(crate) fn scroll(n: u32) -> Anchor {
    ANCHORS[SCROLLS_AT + n as usize]
}

/// Where the page scrolls' entries start in `ANCHORS`.
const SCROLLS_AT: usize = 3;

/// Hold for enrolment files.
pub(crate) const ENROL: Anchor = Anchor {
    scope: "secure_boot.Hold",
    n: 3,
};
/// Hold to sign.
pub(crate) const SIGN: Anchor = Anchor {
    scope: "secure_boot.Hold",
    n: 4,
};

/// Each page and sheet (06 §4.2).
pub const ANCHORS: &[Anchor] = &[
    Anchor {
        scope: "secure_boot.SecureBoot",
        n: 0,
    },
    ENROL,
    SIGN,
    Anchor {
        scope: "secure_boot.Scroll",
        n: 0,
    },
    Anchor {
        scope: "secure_boot.Scroll",
        n: 1,
    },
    Anchor {
        scope: "secure_boot.Scroll",
        n: 2,
    },
];
