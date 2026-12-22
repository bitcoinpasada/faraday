use faraday_kernel::session::AddRefusal;
use faraday_kernel::{Ending, FileId, FlowMsg, Message, SampleAsk, ScanFor, Ticket, WalletId};
use faraday_keys::Refusal as KeysRefusal;
use faraday_port::bytes::Bytes;
use faraday_present::Pressed;
use faraday_text::secret::SecretText;

use crate::state::{Card, Read, Script, Tool};

/// What the flow's `update` takes: the runner's messages and the calculators' own.
pub type Msg = FlowMsg<Card, Own>;

/// The calculators' own messages: a press, a typed key, an answer.
#[derive(Message)]
pub enum Own {
    /// A calculator is opened, from its tile: it starts empty.
    Open(Tool),
    /// A press on a drawn control of a card.
    Press(Press),
    /// A key, a pointer press or what the last frame drew, for the field: the text-field part's
    /// own message. Withheld: it carries typed characters, which may be a mistyped secret.
    #[withheld]
    Field(faraday_text_field::Msg),
    /// A scan's answer: its text goes into the field, or is refused. Withheld, as typed text is.
    #[withheld]
    Scanned(SecretText),
    /// The session's answer to the file asked for: the ask it answers, the file and whether it
    /// is a key file. Withheld: the bytes are the file's.
    #[withheld]
    Taken(Ticket, FileId, bool, Result<Bytes, KeysRefusal>),
    /// The session's answer to the wallet taken: the ask it answers.
    Added(Ticket, Result<WalletId, Box<AddRefusal>>),
}

impl From<Press> for Own {
    fn from(press: Press) -> Own {
        match press {
            Press::FieldKey(t) => Own::Field(faraday_text_field::Msg::Key(t.key)),
            other => Own::Press(other),
        }
    }
}

/// What the flow tells its parent.
#[derive(Message)]
pub enum Out {
    /// Ask for a scan.
    Scan(ScanFor),
    /// Load a published sample.
    Sample(SampleAsk),
    /// The flow ended: Back from its first card, Escape, a Cancel or Done.
    Leave(Ending),
    /// A descriptor was taken to Wallets: show them.
    ShowWallets,
}

impl From<Ending> for Out {
    fn from(ending: Ending) -> Out {
        Out::Leave(ending)
    }
}

/// What a press on one of the calculators' own controls sends.
#[derive(Clone, PartialEq, Pressed)]
pub enum Press {
    /// The field's box: typing goes to it.
    Field(faraday_text_field::Press),
    /// A key typed in the field, from the route the runtime sends keys through (04 §12.6.7).
    FieldKey(faraday_port::event::Typed),
    /// The field's Clear.
    Clear,
    /// Hashes: how the field is read.
    Read(Read),
    /// Miniscript: what the policy is wrapped in.
    Script(Script),
    /// Units: the unit of the shown amount (an index into the unit row).
    Unit(u8),
    /// Units: another amount.
    AddAmount,
    /// Units: amount `n` is shown.
    Amount(u8),
    /// Units: amount `n` goes.
    RemoveAmount(u8),
    /// Scan the text.
    Scan,
    /// A held file is read into the field.
    File(FileId),
    /// Key `n` of the key file whose keys stand under the field.
    FileKey(u8),
    /// The descriptor's Take to Wallets: the wallet's name and where it came from, in words.
    Take(faraday_text::Text, faraday_text::Text),
}
