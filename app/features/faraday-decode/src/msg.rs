use faraday_kernel::{FileId, Message, ScanFor};
use faraday_keys::Refusal as KeysRefusal;
use faraday_port::bytes::Bytes;
use faraday_present::Pressed;
use faraday_text::secret::SecretText;

use crate::Page;

/// What the feature is told.
#[derive(Message)]
pub enum Msg {
    /// The press of a drawn hit on the page.
    Press(Press),
    /// A key, a pointer press, Shift or what the last frame drew, for Type it's field: the
    /// text-field part's own message (the caret, a character mended in the middle, Enter as Next).
    /// Withheld: it carries typed characters and a fill, which may be a mistyped secret.
    #[withheld]
    Field(faraday_text_field::Msg),
    /// The clipboard's text, for the field. Withheld, as the text typed is.
    #[withheld]
    Pasted(SecretText),
    /// A scan's answer: the text is read as if typed, and Next pressed.
    #[withheld]
    Scanned(SecretText),
    /// A held file is decoded: the file, and the page Back returns to.
    File(FileId, Page),
    /// The session's answer to a file asked for.
    #[withheld]
    Taken(FileId, Page, Result<Bytes, KeysRefusal>),
}

impl From<Press> for Msg {
    fn from(press: Press) -> Msg {
        Msg::Press(press)
    }
}

/// What the feature tells its parent.
#[derive(Message)]
pub enum Out {
    /// Show one of its pages (06 §4.3).
    Open(Page),
    /// Ask for a scan.
    Scan(ScanFor),
    /// Back from a transaction that Decode's own landing opened: to the page that opened Decode.
    Leave,
}

/// What a press on this feature's page sends.
#[derive(Clone, PartialEq, Pressed)]
pub enum Press {
    /// Type it: the field opens.
    TypeIt,
    /// Another transaction: the field again, its text kept to be mended.
    Another,
    /// The field's box: typing goes to it.
    Field(faraday_text_field::Press),
    /// The field's Clear.
    Clear,
    /// The field's Next: its text is read.
    Next,
    /// The transaction's hex is shown or hidden.
    Hex,
    /// Back from the result.
    Back,
    /// A held transaction is chosen.
    File(FileId),
    /// Scan a transaction.
    Scan,
}
