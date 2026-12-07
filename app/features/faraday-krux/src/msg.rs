use faraday_kernel::session::{KefOpened, NoRandomness, OpenFailure as OpenFailed, SealFailure};
use faraday_kernel::{Ending, FlowMsg, Gate, Message, ScanFor, Ticket};
use faraday_pass_field::{Msg as PassMsg, Press as PassPress};
use faraday_port::bytes::Bytes;
use faraday_present::Pressed;
use faraday_text::secret::SecretText;

use crate::{Slot, Source, Step};

/// What a flow's `update` takes: the runner's messages and the flow's own.
pub type Msg = FlowMsg<Step, Own>;

/// The flow's own messages (presses on a step's card, typed keys, answers).
#[derive(Message)]
pub enum Own {
    /// A press of the flow's own.
    Press(Press),
    /// A message of one passphrase field: a key or a press. Withheld: a key's character is a
    /// secret.
    #[withheld]
    Pass(Slot, PassMsg),
    /// The session's answer to a file asked for, with the ticket of the ask that made it.
    /// Withheld: the bytes are a code, and a lock must not find them in a log.
    #[withheld]
    Taken {
        /// The ticket of the ask that this answers.
        ticket: Ticket,
        /// The file's bytes, or the refusal.
        got: Result<Bytes, faraday_keys::Refusal>,
    },
    /// The session's answer to an open, with the ticket of the ask that made it. Withheld: the
    /// contents are a secret.
    #[withheld]
    Opened {
        /// The ticket of the ask that this answers.
        ticket: Ticket,
        /// What the code opened as, or why not.
        got: Result<KefOpened, OpenFailed>,
    },
    /// The session's answer to the stop of an open: nothing to take from it.
    Ended,
    /// The adapter's bytes for a code to be made, with the ticket of the ask that made it.
    /// Withheld: the bytes are the code's salt-to-be.
    #[withheld]
    Drawn {
        /// The ticket of the ask that this answers.
        ticket: Ticket,
        /// The random bytes, or the adapter's refusal.
        got: Result<Bytes, NoRandomness>,
    },
    /// The session's answer to a seal, with the ticket of the ask that made it. Withheld: a lock
    /// must not find a sealed code in a log.
    #[withheld]
    Sealed {
        /// The ticket of the ask that this answers.
        ticket: Ticket,
        /// The sealed code, or why not.
        got: Result<Vec<u8>, SealFailure>,
    },
    /// A scanned code's text, answered to the scan this flow asked for.
    #[withheld]
    Scanned(SecretText),
    /// The device check's answer to a reveal ask.
    Reveal(faraday_kernel::reveal::Answer),
    /// The session's answer to the short timed run, with the ticket of the ask that made it: the
    /// milliseconds it took, none for a run that was stopped or not started.
    Timed {
        /// The ticket of the ask that this answers.
        ticket: Ticket,
        /// The milliseconds the run took, none if stopped or not started.
        got: Option<u64>,
    },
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
    /// A file of Files, by its place among the Krux codes on offer: it is read.
    File(u8),
    /// Open: the passphrase is tried.
    Open,
    /// Scan a Krux code.
    Scan,
    /// The offered code inside is not encrypted: its bytes are read as they are.
    NotEncrypted,
    /// The note's or bytes' eye: show them, or hide them.
    Eye,
    /// The passphrase as hex bytes or as text.
    Hex,
    /// Cancel on the read: stops the open under way, else closes the read.
    CancelRead,
    /// Cancel on Make while the bytes are drawn or the seal runs: stops the seal.
    CancelMake,
    /// A press of a passphrase field.
    Pass(Slot, PassPress),
    /// A key typed in a passphrase field, from the route the runtime sends keys through
    /// (04 §12.6.7).
    Key(Slot, faraday_port::event::Typed),
    /// A version, 20 or 5, in Options.
    Version(u8),
    /// Low error correction, in Options.
    Low,
    /// A sheet side, in modules, in Options.
    Size(u8),
    /// The id: 8 random bytes or 16.
    Id(u8),
    /// The id: the fingerprint of the loaded key's words, with a key picked.
    IdKey,
    /// What the code is made of: the typed text, or a loaded key's words.
    Source(Source),
}

impl core::convert::From<Press> for Own {
    fn from(press: Press) -> Own {
        match press {
            Press::Pass(slot, p) => Own::Pass(slot, PassMsg::Press(p)),
            // A typed key can be a secret: it becomes the part's withheld message.
            Press::Key(slot, t) => Own::Pass(slot, PassMsg::Key(t.key, t.by.into())),
            other => Own::Press(other),
        }
    }
}
