use faraday_kernel::{Ending, FlowMsg, Gate, Message, ScanFor};
use faraday_port::event::Key;
use faraday_present::Pressed;

use crate::Step;

/// What a flow's `update` takes: the runner's messages and the flow's own.
pub type Msg = FlowMsg<Step, Own>;

/// The flow's own messages (presses on a step's card, answers).
#[derive(Message)]
pub enum Own {
    /// A press on a drawn control of a step's card.
    Press(Press),
    /// A key typed: digits go to the index on its card.
    #[withheld]
    Key(Key),
    /// The device check's answer to a reveal ask.
    Reveal(faraday_kernel::reveal::Answer),
    /// The open vault's answer to the record put, by the ticket of the ask.
    Put(u32, Result<(), faraday_kernel::vaults::PutRefusal>),
    /// What this computer has free, MiB, after a put refused for want of memory: the ticket of
    /// the ask and the MiB the put needs.
    Memory((u32, u32), Option<u32>),
    /// The session's answer to the child added as a key, by the ticket of the ask.
    Loaded(u32, Result<faraday_kernel::KeyId, faraday_keys::Refusal>),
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
}

impl core::convert::From<Ending> for Out {
    fn from(ending: Ending) -> Out {
        Out::Leave(ending)
    }
}

/// What a press on one of the flow's own controls sends.
#[derive(Clone, PartialEq, Pressed)]
pub enum Press {
    /// A key of the Key card, by its fingerprint.
    Pick([u8; 4]),
    /// An application, by its place in `App::ALL`.
    App(u8),
    /// The length one step shorter (false) or longer (true).
    Length(bool),
    /// The index one lower (false) or higher (true).
    Index(bool),
    /// The eye.
    Show,
    /// Save the value into the open vault.
    Save,
    /// Load the child words as a key of the session.
    Load,
    /// The answer to "Record it as a child seed?".
    Record(bool),
    /// Start again on the same key.
    Another,
}

impl core::convert::From<Press> for Own {
    fn from(press: Press) -> Own {
        Own::Press(press)
    }
}
