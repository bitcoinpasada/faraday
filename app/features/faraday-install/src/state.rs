use faraday_kernel::{AtLock, Public};
use faraday_port::Text;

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
    #[lock(public)]
    pub(crate) line: Option<Text>,
}
