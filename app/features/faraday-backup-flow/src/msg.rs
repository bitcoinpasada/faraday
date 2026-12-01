use faraday_kernel::{Ending, FlowMsg, Gate, Message, ScanFor};
use faraday_present::Pressed;

use crate::Step;

/// What a flow's `update` takes: the runner's messages and the flow's own.
pub type Msg = FlowMsg<Step, Own>;

/// The flow's own messages (presses on a step's card, answers).
#[derive(Message)]
pub enum Own {
    /// Another place on the Where card, keeping the first vault in use.
    AddPlace,
    /// Place `p` taken out before its write.
    RemovePlace(usize),
    /// Place `p` taken out after its write, as "I destroyed this copy".
    Destroyed(usize),
    /// Place `p` keeps only vault `v`'s stick.
    PlaceVault(usize, usize),
    /// Place `p` also keeps, or stops keeping, the stick of vault `v`.
    AlsoVault(usize, usize),
    /// **One stick for both** at place `p`.
    Together(usize),
    /// The stick of place `p` carries the key's public files.
    PublicAt(usize),
    /// Continue on the Where card.
    Continue,
    /// The figure of slot `s` pressed: the next stick is for it, or its sheet opens.
    Want(usize),
    /// **Check it later** pressed on slot `s`.
    AskLater(usize),
    /// **Check it later** chosen in its dialog.
    PutOff,
    /// **Use another** on the stick being read.
    UseAnother,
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
    /// Lock, and write on the other side of it: the Lock card's one press.
    LockAndWrite,
    /// Vaults no place keeps any more, by salt: the session closes each open one that holds only
    /// this flow's key.
    Dropped(Vec<[u8; 32]>),
}

impl core::convert::From<Ending> for Out {
    fn from(ending: Ending) -> Out {
        Out::Leave(ending)
    }
}

/// What a press on one of the flow's own controls sends.
#[derive(Clone, PartialEq, Pressed)]
pub enum Press {}

impl core::convert::From<Press> for Own {
    fn from(press: Press) -> Own {
        match press {}
    }
}
