use faraday_kernel::Message;
use faraday_port::Text;
use faraday_port::system::{Reason, Uninstalled};
use faraday_present::Pressed;

use crate::Page;

/// What the feature is told.
#[derive(Message)]
pub enum Msg {
    /// The press of a drawn hit on the page.
    Press(Press),
    /// Install, from the top app bar or Home's Update card: the same one press as Install now.
    Install,
    /// Remove the Faraday stick boot entry, from Home's card (§3.1c).
    RemoveEntry,
    /// The install's answer: where it went, or why not.
    #[withheld]
    Installed(Result<Text, Reason>),
    /// The uninstall's answer.
    #[withheld]
    Uninstalled(Result<Uninstalled, Reason>),
    /// The boot entry removal's answer.
    #[withheld]
    EntryRemoved(Result<(), Reason>),
}

impl From<Press> for Msg {
    fn from(press: Press) -> Msg {
        Msg::Press(press)
    }
}

/// What the feature tells its parent.
#[derive(Message)]
pub enum Out {
    /// Show one of its pages (06 §4.3).
    Open(Page),
}

/// What a press on this feature's page sends.
#[derive(Clone, PartialEq, Pressed)]
pub enum Press {
    /// Install now, or Update.
    Install,
    /// Uninstall: it asks once.
    Uninstall,
    /// Uninstall, asked: the files listed are removed.
    UninstallSure,
    /// Cancel the ask.
    Cancel,
}
