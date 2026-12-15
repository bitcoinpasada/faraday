use faraday_kernel::Public;
use faraday_kernel::{FileId, KeyId, Message};
use faraday_present::Pressed;

use crate::Going;

/// What the feature is told.
#[derive(Message)]
pub enum Msg {
    /// The press of a drawn hit on the page.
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
    /// The Start button's menu comes up (06 §4.5).
    Start,
    /// Begin Make a new wallet (06 §4.3).
    CreateWallet,
    /// Begin Restore an existing wallet.
    RestoreWallet,
    /// Begin Spend from a backup.
    SpendBackup,
    /// Open the guide.
    Guide,
    /// Open the guide at its Tips page.
    Tips,
    /// Sign the PSBT held in Files.
    SignPsbt(FileId),
    /// Carry on the backup of a key made here.
    FinishBackup(KeyId),
    /// Show one of the places the Pi's Home lists.
    Place(Place),
    /// Lock, from the Pi's foot: the lock asks first where something would be lost.
    Lock,
    /// Power off, from the Pi's foot: the Power sheet opens.
    PowerOff,
    /// Scan, the button that floats on the Pi's Home and the phone-size window: the camera reads
    /// what it is shown and the read goes where `docs/SCANNING.md` §4.2 sends it.
    Scan,
}

/// What a press on this feature's page sends.
#[derive(Clone, PartialEq, Pressed)]
pub enum Press {
    /// A row of the session pane, which the frame filled in: the session answers none, and so
    /// does the page.
    Session(faraday_present::SessionPress),
    /// The Start button: its menu of the first actions comes up.
    Start,
    /// The Make action.
    Make,
    /// The Restore action.
    Restore,
    /// The Spend a backup action.
    SpendBackup,
    /// The Tips action: the guide at its Tips page.
    Tips,
    /// The lead: sign a PSBT held in Files.
    Sign(FileId),
    /// The lead: finish a backup.
    FinishBackup(KeyId),
    /// A place on the Pi's Home.
    Place(Place),
    /// The Guide row of the Pi's Home.
    Guide,
    /// The Lock button at the Pi's foot.
    Lock,
    /// The Power off button at the Pi's foot.
    PowerOff,
    /// The floating Scan button.
    Scan,
}

/// The places the Pi's Home lists, in the panel's order.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Place {
    /// The Wallets place.
    Wallets,
    /// The Check place.
    Check,
    /// The Backups place, while a wallet is known.
    Backups,
    /// The Files place.
    Files,
    /// The Vaults place.
    Vaults,
    /// The Tools place.
    Tools,
    /// The Settings place.
    Settings,
}
