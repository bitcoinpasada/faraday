use faraday_kernel::session::{AddRefusal, NotSigned, Signed};
use faraday_kernel::{Ending, FlowMsg, Message, ScanFor, Ticket};
use faraday_kernel::{FileId, WalletId};
use faraday_keys::Refusal as KeyRefusal;
use faraday_port::Text;
use faraday_port::bytes::Bytes;
use faraday_port::event::Key;
use faraday_present::Pressed;

use crate::Step;

/// What a flow's `update` takes: the runner's messages and the flow's own.
pub type Msg = FlowMsg<Step, Own>;

/// The flow's own messages.
#[derive(Message)]
pub enum Own {
    /// A press on one of the flow's own controls.
    Press(Press),
    /// A held file is asked for to open as a spend: its bytes come back as `Taken`.
    File(FileId),
    /// The held file's bytes (or why there are none).
    #[withheld]
    Taken(FileId, Result<Bytes, KeyRefusal>),
    /// A PSBT offered to open as a spend: the name of the file or scan it came from, and its
    /// bytes.
    #[withheld]
    Offer { name: Text, bytes: Bytes },
    /// Another device's PSBT to merge into the spend: its name and bytes.
    #[withheld]
    Collect { name: Text, bytes: Bytes },
    /// The session's answer to a signing: the ticket it was asked under.
    #[withheld]
    Signed {
        ticket: Ticket,
        done: Result<Signed, NotSigned>,
    },
    /// The nonce check holds the spend (or no longer does).
    NonceHold(bool),
    /// The Outbox took, or refused, a file: the ticket it was put under.
    Put { ticket: u32, ok: bool },
    /// The file waiting in the Outbox under a name, read before one goes beside it.
    #[withheld]
    Waiting {
        ticket: u32,
        got: Result<Bytes, KeyRefusal>,
    },
    /// A file was taken back out of the Outbox.
    TakenBack,
    /// The vaults answered the note of what a signing stated.
    AmountsNoted,
    /// A key of the computer's keyboard while the register sheet's name is typed.
    #[withheld]
    Key(Key),
    /// The session answered the wallet the register sheet adds.
    Registered(Result<WalletId, Box<AddRefusal>>),
    /// The session answered the confirmation of that wallet.
    #[withheld]
    Confirmed(Result<WalletId, KeyRefusal>),
}

/// What the flow tells its parent.
#[derive(Message)]
pub enum Out {
    /// The flow ended.
    Leave(Ending),
    /// Ask for a scan.
    Scan(ScanFor),
}

impl core::convert::From<Ending> for Out {
    fn from(ending: Ending) -> Out {
        Out::Leave(ending)
    }
}

/// What a press on one of the flow's own controls sends.
#[derive(Clone, PartialEq, Pressed)]
pub enum Press {
    /// Hold the holdable dangers on Review (F136).
    Hold,
    /// Sign with the keys held here.
    SignHere,
    /// The signed PSBT to the Outbox.
    SignedToOutbox,
    /// The finished transaction to the Outbox.
    TxToOutbox,
    /// Open the register sheet.
    RegisterOpen,
    /// The register sheet's name field.
    RegisterField,
    /// The register sheet reads the keys as reading `k`.
    RegisterReading(u8),
    /// Tick key `i` of the register sheet as compared with its own device.
    RegisterTick(u8),
    /// Register the wallet the spend defines (a hold).
    RegisterHold,
    /// Close the register sheet.
    RegisterCancel,
}

impl core::convert::From<Press> for Own {
    fn from(press: Press) -> Own {
        Own::Press(press)
    }
}
