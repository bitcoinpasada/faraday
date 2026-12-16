use faraday_kernel::{Ending, Message, ScanFor, Ticket};
use faraday_port::Failure;
use faraday_present::Pressed;
use faraday_text::secret::SecretText;

use crate::{ExplorePress, Page, Step};

#[derive(Message)]
/// What Explore's pages send.
pub enum Msg {
    /// A press on the page.
    Press(Press),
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
    /// The device check's answer to an eye's ask.
    Revealed(faraday_kernel::reveal::Answer),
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
    /// **Open Files**: the page of Files is shown.
    Files,
    /// **Bring in from** the stick that is in: its visit, from this page.
    Stick,
    /// Show a public value as a code on the QR sheet: what it is, and its text as the page prints
    /// it (`docs/QR.md` §7.1).
    Code(faraday_kernel::CodeOf, faraday_text::Text),
    /// Check an address ended: Back from its first card, Escape, a Cancel or Done.
    Leave(Ending),
    /// Sign a message with the address a find is (`ways::sign`): the signing area's Sign a
    /// message, begun there.
    SignMessage(faraday_kernel::session::MessageAt),
    /// An eye asks the device check before its secret shows (06 §7).
    Reveal(faraday_kernel::Gate),
}

/// What a press on Explore's pages sends.
#[derive(Clone, PartialEq, Pressed)]
pub enum Press {
    /// A press on Explore's pages.
    Explore(ExplorePress),
}
