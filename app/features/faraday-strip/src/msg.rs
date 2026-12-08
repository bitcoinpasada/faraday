use faraday_bip::codex32::Codex32;
use faraday_bip::policy::WalletPolicy;
use faraday_kernel::{KeyId, Message, SampleAsk, WalletId};
use faraday_port::storage::StickId;
use faraday_present::Pressed;

use crate::state::{Menu, Pick};

#[derive(Message)]
/// What the feature's `update` takes.
pub enum Msg {
    /// A press on one of the page's controls.
    Press(Press),
    /// The ticked sample wallets' descriptions, read by the load's job: the sample's place and
    /// the wallet, `None` where it did not read.
    Read(Vec<(usize, Option<WalletPolicy>)>),
    /// The window gained or lost the keyboard (the desktop shell's focus).
    Focus(bool),
    /// A file is dragged over the window, or no longer is.
    Dragged(bool),
    /// The session's answer to a wallet sent: the wallet's handle where it was added.
    WalletAdded(Option<WalletId>),
    /// The session's answer to a key sent: the key's handle where it was added.
    KeyAdded(Option<KeyId>),
    /// A published sample a page of the app asked for (its Use a sample or Load sample PSBT, from the strip's aids),
    /// routed here by the online composite: the strip loads what it can answer.
    Ask(SampleAsk),
    /// The session's answer to a sample put in the Inbox: nothing more is done.
    Filed,
}

impl From<Press> for Msg {
    fn from(press: Press) -> Msg {
        Msg::Press(press)
    }
}

/// What the feature tells its parent.
#[derive(Message)]
pub enum Out {
    /// The first wallet a load added, to be shown.
    Show(WalletId),
    /// The codex32 sample asked for (BIP 93's second vector's shares), for the share worksheet.
    Codex32(Vec<Codex32>),
}

/// What a press on this feature's strip or sheet sends.
#[derive(Clone, PartialEq, Pressed)]
pub enum Press {
    /// A menu opened, or closed where it is open. Samples opens the sheet.
    Menu(Menu),
    /// A preview size chosen, in dp; none is the window itself.
    Size(Option<(u16, u16)>),
    /// A stick pill: plugs or pulls that folder stick.
    Stick(StickId),
    /// The strip's row scrolled sideways to this offset, dp.
    Scroll(u16),
    /// A tick box of the sheet.
    Tick(Pick),
    /// Select all, or Unselect all while any is ticked.
    All,
    /// Load ticked.
    Load,
    /// Not now: the sheet closes.
    NotNow,
    /// The sheet's own surface: a press there does nothing and closes nothing.
    Sheet,
}
