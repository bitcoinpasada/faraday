use faraday_kernel::session::AddRefusal;
use faraday_kernel::{FileId, Message, SampleAsk, ScanFor, Ticket, WalletId};
use faraday_keys::Refusal as KeysRefusal;
use faraday_port::bytes::Bytes;
use faraday_present::Pressed;
use faraday_text::secret::SecretText;

use crate::state::{Read, Script, Tool};

/// A message to the calculators: a press, a typed key, an answer.
#[derive(Message)]
pub enum Msg {
    /// A press on a drawn control of the page.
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

impl From<Press> for Msg {
    fn from(press: Press) -> Msg {
        Msg::Press(press)
    }
}

/// What the feature tells its parent.
#[derive(Message)]
pub enum Out {
    /// Ask for a scan.
    Scan(ScanFor),
    /// Load a published sample.
    Sample(SampleAsk),
    /// Escape, or a calculator taken to Wallets: the page is left.
    Leave,
    /// A descriptor was taken to Wallets: show them.
    ShowWallets,
}

/// What a press on this feature's page sends.
#[derive(Clone, PartialEq, Pressed)]
pub enum Press {
    /// A calculator is chosen.
    Tool(Tool),
    /// The field's box: typing goes to it.
    Field(faraday_text_field::Press),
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
    /// The Input card or the Result card.
    Card(crate::state::Card),
    /// Scan the text.
    Scan,
    /// A held file is read into the field.
    File(FileId),
    /// Key `n` of the key file whose keys stand under the field.
    FileKey(u8),
    /// The descriptor's Take to Wallets: the wallet's name and where it came from, in words.
    Take(faraday_text::Text, faraday_text::Text),
}
