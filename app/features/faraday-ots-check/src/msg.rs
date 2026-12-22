use faraday_kernel::session::HeldDigest;
use faraday_kernel::{Ending, FileId, FlowMsg, Message, ScanFor, Ticket};
use faraday_port::Text;
use faraday_port::bytes::Bytes;
use faraday_present::Pressed;
use faraday_text::secret::SecretText;

use crate::Step;
use crate::read::HashName;
use crate::state::{Field, Which};

/// What a flow's `update` takes: the runner's messages and the flow's own.
pub type Msg = FlowMsg<Step, Own>;

/// The flow's own messages (presses on a step's card, answers).
#[derive(Message)]
pub enum Own {
    /// **Open Files**, where a file is brought in.
    Files,
    /// **Bring in from** the stick that is in.
    Stick,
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
    /// The scanner for the file's SHA-256.
    ScanHash,
    /// What the scanner read, for the field it was opened for. Withheld: scanned text, which may
    /// be a secret.
    #[withheld]
    Scanned(SecretText),
    /// The scan read a code that is no text: a block header's 80 bytes as read.
    #[withheld]
    ScannedCode(faraday_port::bytes::Bytes),
    /// The tool again, empty.
    Another,
    /// The session's answer to a file asked for: what it was for, and its bytes.
    #[withheld]
    Taken {
        /// The ticket of the ask.
        ticket: Ticket,
        /// The card the file was asked for.
        which: Which,
        /// The file's id.
        id: FileId,
        /// The file's name.
        name: Text,
        /// Whether the file is read again, for another proof.
        again: bool,
        /// The file's bytes, or that they could not be read.
        bytes: Result<Bytes, ()>,
    },
    /// The session's answer to what a held file it keeps as a secret is to the proof's SHA-256:
    /// its text, its whole, neither or gone; the file's bytes never come.
    Matched {
        /// The ticket of the ask.
        ticket: Ticket,
        /// The file's id.
        id: FileId,
        /// The file's name.
        name: Text,
        /// What the file is to the proof's SHA-256.
        held: HeldDigest,
    },
    /// A file hashed on the worker.
    Hashed {
        /// The ticket of the job.
        ticket: Ticket,
        /// The file's id.
        id: FileId,
        /// The file's name.
        name: Text,
        /// Whether the file is hashed again, for another proof.
        again: bool,
        /// The hash the proof names for the file.
        op: HashName,
        /// The file's digest under that hash.
        digest: Vec<u8>,
        /// The digest of the file read as text, where it holds one.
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
    /// **Open Files**: the page of Files is shown.
    Files,
    /// **Bring in from** the stick that is in: its visit, from this page.
    Stick,
}

impl core::convert::From<Ending> for Out {
    fn from(ending: Ending) -> Out {
        Out::Leave(ending)
    }
}

/// What a press on one of the flow's own controls sends.
#[derive(Clone, PartialEq, Pressed)]
pub enum Press {
    /// Choose a held file for a card.
    Pick(Which, FileId),
    /// Give a field focus.
    Focus(Field),
    /// A press on the field in focus: the caret goes where it landed (`KeyFn::placed`).
    Field(faraday_text_field::Press),
    /// A key typed in the field in focus, from the route the runtime sends keys through (04 §12.6.7).
    FieldKey(faraday_port::event::Typed),
    /// Take what is typed in a field.
    Use(Field),
    /// Scan the block header.
    ScanHeader,
    /// Scan the file's SHA-256.
    ScanHash,
    /// **Open Files**, where a file is brought in.
    Files,
    /// **Bring in from** the stick that is in.
    Stick,
    /// Start again, empty.
    Another,
}

impl core::convert::From<Press> for Own {
    fn from(press: Press) -> Own {
        match press {
            Press::Pick(w, id) => Own::Pick(w, id),
            Press::Focus(f) => Own::Focus(f),
            Press::Field(p) => Own::Field(faraday_text_field::Msg::Press(p)),
            Press::FieldKey(t) => Own::Field(faraday_text_field::Msg::Key(t.key)),
            Press::Use(f) => Own::Use(f),
            Press::ScanHeader => Own::Scan,
            Press::ScanHash => Own::ScanHash,
            Press::Files => Own::Files,
            Press::Stick => Own::Stick,
            Press::Another => Own::Another,
        }
    }
}
