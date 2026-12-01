use faraday_kernel::session::HeldDigest;
use faraday_kernel::{Ending, FileId, FlowMsg, Message, ScanFor, Ticket};
use faraday_port::Text;
use faraday_port::bytes::Bytes;
use faraday_present::Pressed;

use crate::Step;
use crate::read::HashName;
use crate::state::{Field, Which};

/// What a flow's `update` takes: the runner's messages and the flow's own.
pub type Msg = FlowMsg<Step, Own>;

/// The flow's own messages (presses on a step's card, answers).
#[derive(Message)]
pub enum Own {
    /// A held file is chosen for a card.
    Pick(Which, FileId),
    /// A field takes focus.
    Focus(Field),
    /// The field's whole text, as typed (the owner of keystrokes sends it). Withheld: typed.
    /// A key or a press for the field typing goes to. Withheld: it carries typed characters.
    #[withheld]
    Field(faraday_text_field::Msg),
    /// What is typed in the field is taken.
    Use(Field),
    /// The scanner for the block header.
    Scan,
    /// What the scanner read for the header. Withheld: scanned text.
    #[withheld]
    Scanned(Text),
    /// The tool again, empty.
    Another,
    /// The session's answer to a file asked for: what it was for, and its bytes.
    #[withheld]
    Taken {
        ticket: Ticket,
        which: Which,
        id: FileId,
        name: Text,
        again: bool,
        bytes: Result<Bytes, ()>,
    },
    /// The session's answer to what a held file it keeps as a secret is to the proof's SHA-256:
    /// its text, its whole, neither or gone; the file's bytes never come.
    Matched {
        ticket: Ticket,
        id: FileId,
        name: Text,
        held: HeldDigest,
    },
    /// A file hashed on the worker.
    Hashed {
        ticket: Ticket,
        id: FileId,
        name: Text,
        again: bool,
        op: HashName,
        digest: Vec<u8>,
        text_digest: Option<Vec<u8>>,
    },
}

/// What the flow tells its parent.
#[derive(Message)]
pub enum Out {
    /// The flow ended.
    Leave(Ending),
    /// Ask for a scan (the header's).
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
    Pick(Which, FileId),
    Focus(Field),
    Use(Field),
    ScanHeader,
    Another,
}

impl core::convert::From<Press> for Own {
    fn from(press: Press) -> Own {
        match press {
            Press::Pick(w, id) => Own::Pick(w, id),
            Press::Focus(f) => Own::Focus(f),
            Press::Use(f) => Own::Use(f),
            Press::ScanHeader => Own::Scan,
            Press::Another => Own::Another,
        }
    }
}
