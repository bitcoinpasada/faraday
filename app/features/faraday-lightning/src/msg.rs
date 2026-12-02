use faraday_kernel::{Ending, FlowMsg, Message};
use faraday_present::{PressOf, Pressed};

use crate::{
    InvoiceFlow, InvoiceOwn, InvoiceStep, LightningFlow, LightningOwn, LightningStep, NodeSource,
    Page,
};

#[derive(Message)]
/// What the feature's `update` takes: one flow's messages.
pub enum Msg {
    /// A message of the Lightning keys flow.
    Lightning(FlowMsg<LightningStep, LightningOwn>),
    /// A message of the invoice flow.
    Invoice(FlowMsg<InvoiceStep, InvoiceOwn>),
    /// Show a page of the feature: its flow stands as it was left.
    Show(Page),
}

impl From<Press> for Msg {
    fn from(press: Press) -> Msg {
        match press {
            Press::Lightning(p) => Msg::Lightning(p.into()),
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
    /// A press that would show the node's private key.
    Reveal(faraday_kernel::Gate),
}

impl From<Ending> for Out {
    fn from(ending: Ending) -> Out {
        Out::Leave(ending)
    }
}

/// What a press on Decode a Lightning invoice's own controls sends.
#[derive(Clone, PartialEq, Pressed)]
pub enum InvoicePress {
    /// Read the pasted invoice or offer.
    Decode,
    /// Scan an invoice or offer.
    Scan,
    /// Clear the field and the result.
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
    /// A press on the Lightning keys flow's controls.
    Lightning(PressOf<LightningFlow>),
    /// A press on the invoice flow's controls.
    Invoice(PressOf<InvoiceFlow>),
}

/// What a press on Lightning node key's own controls sends.
#[derive(Clone, PartialEq, Pressed)]
pub enum LightningPress {
    /// Pick where the node key comes from.
    Pick(NodeSource),
    /// Read the node key from the words entered.
    Read,
    /// Show the node key.
    Show,
    /// Hide the node key.
    Hide,
    /// Start again with another key.
    Another,
    /// The words' box: typing goes to it.
    Words(faraday_text_field::Press),
    /// The passphrase's box or eye.
    Pass(faraday_pass_field::Press),
}

impl From<LightningPress> for LightningOwn {
    fn from(press: LightningPress) -> LightningOwn {
        match press {
            LightningPress::Pick(s) => LightningOwn::Pick(s),
            LightningPress::Read => LightningOwn::Read,
            LightningPress::Show => LightningOwn::Show,
            LightningPress::Hide => LightningOwn::Hide,
            LightningPress::Another => LightningOwn::Another,
            LightningPress::Words(p) => LightningOwn::Words(faraday_text_field::Msg::Press(p)),
            LightningPress::Pass(p) => LightningOwn::Pass(faraday_pass_field::Msg::Press(p)),
        }
    }
}
