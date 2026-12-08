//! The feature's state: what runs on the computer now, and what the last run ended with, as
//! values `present` words.

use faraday_kernel::{AtLock, Public};
use faraday_port::Text;
use faraday_port::system::Reason;

/// What runs on the computer now.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Doing {
    /// Installing or updating.
    Installing,
    /// Uninstalling.
    Uninstalling,
    /// Removing the boot entry.
    Removing,
}

/// What the last run left to say, as `update` decided it: `present` words it (A30).
pub enum Said {
    /// The install, the uninstall or the boot entry's removal did not happen, for this reason.
    Failed(Reason),
    /// The uninstall finished and kept the Faraday stick boot entry, for this reason.
    EntryKept(Reason),
}

faraday_kernel::plain_at_lock!(Said);

#[derive(AtLock)]
/// The feature's own state: what runs, what the last one ended with. Nothing is a secret.
pub struct State {
    /// What runs now.
    #[lock(public)]
    pub(crate) doing: Option<Doing>,
    /// Uninstall was pressed and asks once.
    #[lock(public)]
    pub(crate) asking: bool,
    /// Where the install went, once Done.
    #[lock(public)]
    pub(crate) done: Option<Text>,
    /// The last line to show: why it failed, or what an uninstall left.
    #[lock(session)]
    pub(crate) line: Option<Said>,
}
