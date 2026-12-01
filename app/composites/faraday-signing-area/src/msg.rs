use faraday_kernel::{Ending, Message, ScanFor};
use faraday_present::{FlowPress, Pressed};
use faraday_text::secret::SecretText;

use crate::Page;

#[derive(Message)]
pub enum Msg {
    Spend(faraday_spend::Msg),
    /// Withheld: Decode's own message carries the typed text, the clipboard's and a scan's.
    #[withheld]
    Decode(faraday_decode::Msg),
    Messages(faraday_messages::Msg),
    Press(Press),
    /// Decode asked for a scan: the answer comes back to it.
    DecodeAsked(ScanFor),
    /// The camera's answer to the scan in flight.
    #[withheld]
    Scanned(SecretText),
}

impl Msg {
    /// A held transaction or PSBT is given to Decode (its Decode page, or Check a signer's with
    /// `signer_check`): the file is read and the page opens on it.
    #[must_use]
    pub fn decode_file(id: faraday_kernel::FileId, signer_check: bool) -> Msg {
        let page = if signer_check {
            faraday_decode::Page::SignerCheck
        } else {
            faraday_decode::Page::Decode
        };
        Msg::Decode(faraday_decode::Msg::File(id, page))
    }
}

impl From<Press> for Msg {
    /// Each child's press goes to that child.
    fn from(press: Press) -> Msg {
        match press {
            Press::Spend(p) => Msg::Spend(p.into()),
            Press::Decode(p) => Msg::Decode(p.into()),
            Press::Messages(p) => Msg::Messages(p.into()),
        }
    }
}

/// What the composite tells its parent.
#[derive(Message)]
pub enum Out {
    Open(Page),
    Leave(Ending),
    Scan(ScanFor),
}

/// What a press on a child's page sends.
#[derive(Clone, PartialEq, Pressed)]
pub enum Press {
    Spend(FlowPress<faraday_spend::Step, faraday_spend::Press>),
    Decode(faraday_decode::Press),
    Messages(faraday_messages::Press),
}
