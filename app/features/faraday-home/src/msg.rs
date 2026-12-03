use faraday_kernel::Public;
use faraday_kernel::{FileId, KeyId, Message};
use faraday_present::Pressed;

use crate::Going;

#[derive(Message)]
pub enum Msg {
    Press(Press),
    /// A flow's line stands above the lead now.
    FlowShown(Going),
    /// A flow's line no longer stands above the lead.
    FlowHidden(Going),
}

impl From<Press> for Msg {
    fn from(press: Press) -> Msg {
        Msg::Press(press)
    }
}

/// What the feature tells its parent.
#[derive(Message)]
pub enum Out {
    /// Begin Make a new wallet (06 §4.3).
    CreateWallet,
    /// Begin Restore an existing wallet.
    RestoreWallet,
    /// Begin Spend from a backup.
    SpendBackup,
    /// Open the guide.
    Guide,
    /// Sign the PSBT held in Files.
    SignPsbt(FileId),
    /// Carry on the backup of a key made here.
    FinishBackup(KeyId),
    /// Show one of the places the Pi's Home lists.
    Place(Place),
}

/// What a press on this feature's page sends.
#[derive(Clone, PartialEq, Pressed)]
pub enum Press {
    /// A row of the session pane, which the frame filled in: the session answers none, and so
    /// does the page.
    Session(faraday_present::SessionPress),
    Make,
    Restore,
    SpendBackup,
    /// The lead: sign a PSBT held in Files.
    Sign(FileId),
    /// The lead: finish a backup.
    FinishBackup(KeyId),
    /// A place on the Pi's Home.
    Place(Place),
    /// The Guide row of the Pi's Home.
    Guide,
}

/// The places the Pi's Home lists, in the panel's order.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Place {
    Wallets,
    Check,
    Files,
    Vaults,
    Tools,
    Settings,
}
