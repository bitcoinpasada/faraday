use faraday_kernel::{Ending, FlowMsg, Message};
use faraday_present::{PressOf, Pressed};

use crate::{InvoiceFlow, InvoiceOwn, InvoiceStep, Page};

#[derive(Message)]
pub enum Msg {
    Invoice(FlowMsg<InvoiceStep, InvoiceOwn>),
    /// Show a page of the feature: its flow stands as it was left.
    Show(Page),
}

impl From<Press> for Msg {
    fn from(press: Press) -> Msg {
        match press {
            Press::Invoice(p) => Msg::Invoice(p.into()),
        }
    }
}

/// What the feature tells its parent.
#[derive(Message)]
pub enum Out {
    /// Show one of its pages (06 §4.3).
    Open(Page),
    /// Ask for a scan.
    Scan(faraday_kernel::ScanFor),
    /// A flow ended.
    Leave(Ending),
}

impl From<Ending> for Out {
    fn from(ending: Ending) -> Out {
        Out::Leave(ending)
    }
}

/// What a press on Decode a Lightning invoice's own controls sends.
#[derive(Clone, PartialEq, Pressed)]
pub enum InvoicePress {
    Decode,
    Scan,
    Clear,
}

impl From<InvoicePress> for InvoiceOwn {
    fn from(press: InvoicePress) -> InvoiceOwn {
        match press {
            InvoicePress::Decode => InvoiceOwn::Decode,
            InvoicePress::Scan => InvoiceOwn::Scan,
            InvoicePress::Clear => InvoiceOwn::Clear,
        }
    }
}

/// What a press on this feature's page sends: the flow shown's.
#[derive(Clone, PartialEq, Pressed)]
pub enum Press {
    Invoice(PressOf<InvoiceFlow>),
}
