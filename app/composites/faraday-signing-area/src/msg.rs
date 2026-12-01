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

impl From<Press> for Msg {
    /// A child whose page presses nothing yet is routed by the ticket that builds it.
    fn from(press: Press) -> Msg {
        match press {
            Press::Spend(p) => Msg::Spend(p.into()),
            Press::Decode(p) => Msg::Decode(p.into()),
            Press::Messages(p) => match p {},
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
