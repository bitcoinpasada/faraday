use faraday_bip::keys::Fingerprint;
use faraday_kernel::{Ending, FlowMsg, Gate, Message, Public, ScanFor};
use faraday_present::Pressed;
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
    /// Type the words into the open slot.
    SlotWords,
    /// Another form into the open slot, by its code.
    SlotForm(u8),
    /// Other forms: its rows open or close.
    SlotForms,
    /// Add a key's answer: a key came in for the slot, or was in already.
    Took(Fingerprint),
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
    /// Fill the open slot by typing its words.
    SlotWords,
    /// Open the slot's form by its place in the list.
    SlotForm(u8),
    /// Show the slot's other forms.
    SlotForms,
}

impl core::convert::From<Press> for Own {
    fn from(press: Press) -> Own {
        match press {
            Press::Kind(i) => Own::Kind(i),
            Press::MoreKinds => Own::MoreKinds,
            Press::Signatures(c) => Own::Signatures(c),
            Press::Keys(c) => Own::Keys(c),
            Press::Seeds => Own::Seeds,
            Press::SlotWords => Own::SlotWords,
            Press::SlotForm(code) => Own::SlotForm(code),
            Press::SlotForms => Own::SlotForms,
        }
    }
}
