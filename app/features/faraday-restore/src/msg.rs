use faraday_bip::keys::Fingerprint;
use faraday_kernel::session::AddRefusal;
use faraday_kernel::{CodeOf, Ending, FlowMsg, Gate, Message, Public, ScanFor, WalletId};
use faraday_present::Pressed;
use faraday_text::Text;
use faraday_ways_in::{Opening, Wants};

use crate::Step;

/// What a flow's `update` takes: the runner's messages and the flow's own.
pub type Msg = FlowMsg<Step, Own>;

/// The flow's own messages (presses on a step's card, answers).
#[derive(Message)]
pub enum Own {
    /// A Kind row: its place among the kinds.
    Kind(u8),
    /// More kinds.
    MoreKinds,
    /// One more or one fewer signature needed.
    Signatures(Count),
    /// One more or one fewer key.
    Keys(Count),
    /// I have the seed, or I do not have it: the wallet comes from the seeds alone.
    Seeds,
    /// A way in over the open slot: a form to fill it on, or Other forms.
    Ways(faraday_ways_in::Press),
    /// Add a key's answer: a key came in for the slot, or was in already.
    Took(Fingerprint),
    /// The Account row's Change, or a step of its stepper.
    Account(Option<Count>),
    /// I have nothing to compare: Check answered as It matches my record is.
    NothingToCompare,
    /// The descriptor row: its code.
    Descriptor,
    /// A way on from Done.
    Then(Then),
    /// The session's answer to the wallet added.
    WalletAdded(Result<WalletId, Box<AddRefusal>>),
    /// The session's answer to the wallet the person confirmed.
    Confirmed(Result<WalletId, faraday_keys::Refusal>),
    /// The session's answer to the wallet marked checked.
    Marked(Result<(), faraday_keys::Refusal>),
}

/// Where Done goes on to with the wallet restored.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Then {
    /// Back up this wallet.
    BackUp,
    /// Another wallet from these seeds: Make a new wallet, filled from this one.
    Another,
    /// Wallets, on the wallet's page.
    Wallets,
}

/// A count stepped up or down.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Count {
    /// One fewer.
    Fewer,
    /// One more.
    More,
}

/// What Restore asks Add a key for: the open slot's key, which Add a key checks against what the
/// slots want before anything loads.
#[derive(Public, PartialEq, Eq)]
pub struct Slot {
    /// Which opener draws the ways in.
    pub opening: Opening,
    /// The form to begin on, by its code, where one was pressed; the words otherwise.
    pub form: Option<u8>,
    /// What the slots take.
    pub wants: Wants,
}

/// What the flow tells its parent.
#[derive(Message)]
pub enum Out {
    /// The flow ended.
    Leave(Ending),
    /// Ask for a scan.
    Scan(ScanFor),
    /// A press that would show a secret.
    Reveal(Gate),
    /// Open Add a key for the open slot.
    Slot(Slot),
    /// A public value to show as a code: the wallet's descriptor.
    Code(CodeOf, Text),
    /// Back up begins on the wallet restored.
    BackUp(WalletId),
    /// Make a new wallet begins from the wallet restored, at its next account.
    Another(WalletId),
    /// The wallet's page on Wallets.
    Wallet(WalletId),
}

impl core::convert::From<Ending> for Out {
    fn from(ending: Ending) -> Out {
        Out::Leave(ending)
    }
}

/// What a press on one of the flow's own controls sends.
#[derive(Clone, PartialEq, Pressed)]
pub enum Press {
    /// Pick a kind of wallet by its place in the list.
    Kind(u8),
    /// Show more kinds of wallet.
    MoreKinds,
    /// Step the number of signatures needed.
    Signatures(Count),
    /// Step the number of keys.
    Keys(Count),
    /// Go on to the seeds.
    Seeds,
    /// A way in over the open slot.
    Ways(faraday_ways_in::Press),
    /// The Account row's Change, or a step of its stepper.
    Account(Option<Count>),
    /// I have nothing to compare.
    NothingToCompare,
    /// The descriptor row.
    Descriptor,
    /// A way on from Done.
    Then(Then),
}

impl core::convert::From<Press> for Own {
    fn from(press: Press) -> Own {
        match press {
            Press::Kind(i) => Own::Kind(i),
            Press::MoreKinds => Own::MoreKinds,
            Press::Signatures(c) => Own::Signatures(c),
            Press::Keys(c) => Own::Keys(c),
            Press::Seeds => Own::Seeds,
            Press::Ways(p) => Own::Ways(p),
            Press::Account(by) => Own::Account(by),
            Press::NothingToCompare => Own::NothingToCompare,
            Press::Descriptor => Own::Descriptor,
            Press::Then(t) => Own::Then(t),
        }
    }
}
