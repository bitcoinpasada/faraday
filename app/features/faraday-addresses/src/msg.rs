use faraday_kernel::{FileId, Message, ScanFor, Ticket};
use faraday_keys::Refusal as KeysRefusal;
use faraday_port::Failure;
use faraday_port::bytes::Bytes;
use faraday_present::Pressed;
use faraday_text::secret::SecretText;

use crate::{ExplorePress, Page, Step, Stepped};

#[derive(Message)]
/// What the feature's pages send.
pub enum Msg {
    /// A press on the page.
    Press(Press),
    /// A key, a pointer press, Shift or what the last frame drew, for the address field: the
    /// text-field part's own message. Withheld: it carries typed characters.
    #[withheld]
    Field(faraday_text_field::Msg),
    /// The clipboard's text (Ctrl+V), checked at once. Withheld, as the text typed is.
    #[withheld]
    Pasted(SecretText),
    /// A scan's answer: the page opens empty on it and it is checked at once.
    #[withheld]
    Scanned(SecretText),
    /// The clipboard's answer to the ask this ticket made.
    #[withheld]
    Clipboard(Ticket, Result<SecretText, Failure>),
    /// The session's answer to the file asked for under this ticket.
    #[withheld]
    Taken(Ticket, FileId, Result<Bytes, KeysRefusal>),
    /// A chunk of the look further, answered under the ticket of the look that asked.
    Looked(Ticket, Stepped),
    /// The session's answer to the wallet a find's account asked to make, under the ticket of
    /// that ask.
    Added(
        Ticket,
        Result<faraday_kernel::WalletId, Box<faraday_kernel::session::AddRefusal>>,
    ),
    /// A key or a press on Explore's path box. Withheld: it carries typed characters.
    #[withheld]
    PathField(faraday_text_field::Msg),
    /// A key or a press on Explore's search box. Withheld, as the text typed is.
    #[withheld]
    QueryField(faraday_text_field::Msg),
    /// The clipboard's answer to the ask Explore's paste made.
    #[withheld]
    ExploreClipboard(Ticket, Result<SecretText, Failure>),
    /// A chunk of Explore's search, answered under the ticket of the ask that made it.
    Found(Ticket, Step),
    /// The session's answer to the wallet Explore asked to add.
    Made(
        Ticket,
        Result<faraday_kernel::WalletId, Box<faraday_kernel::session::AddRefusal>>,
    ),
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
    /// Open the wallet a find is in, or the wallet made from the find's account.
    OpenWallet(faraday_kernel::WalletId),
    /// Ask for a scan.
    Scan(ScanFor),
    /// Show a public value as a code on the QR sheet: what it is, and its text as the page prints
    /// it (`docs/QR.md` §7.1).
    Code(faraday_kernel::CodeOf, faraday_text::Text),
}

/// What a press on this feature's page sends.
#[derive(Clone, PartialEq, Pressed)]
pub enum Press {
    /// Scan an address.
    Scan,
    /// The clipboard's text into the field, checked at once.
    Paste,
    /// The text file held in the Inbox, read for its addresses.
    File(FileId),
    /// The address at this place of a file's list, its answer shown.
    Row(u8),
    /// Back from a row's answer to the list.
    Back,
    /// **Look further** to the depth at this place of `DEPTHS`.
    LookTo(u8),
    /// **Stop** the look further.
    Stop,
    /// Another: the page again, empty, to check the next address.
    Another,
    /// The field's box: typing goes to it.
    Field(faraday_text_field::Press),
    /// A way over from the find on show: open its wallet, or make a wallet of its account.
    Way(crate::Way),
    /// A press on Explore's pages.
    Explore(ExplorePress),
}
