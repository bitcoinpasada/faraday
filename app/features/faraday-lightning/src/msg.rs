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
    /// The node key out as a file: the secrets sheet asks first.
    Secret(Box<faraday_kernel::SecretOut>),
    /// The node id as a code on the QR sheet: what it holds and its text.
    Code(faraday_kernel::CodeOf, faraday_text::Text),
    /// Open a tool's page: the vaults, to make or unlock one; the flow keeps its place for the
    /// way back.
    Go(faraday_kernel::Tool),
}

impl From<Ending> for Out {
    fn from(ending: Ending) -> Out {
        Out::Leave(ending)
    }
}

/// What a press on Decode a Lightning invoice's own controls sends.
#[derive(Clone, PartialEq, Pressed)]
pub enum InvoicePress {
    /// Scan an invoice or offer.
    Scan,
    /// The field's box: typing goes to it, the caret where the press landed.
    Field(faraday_text_field::Press),
    /// A key typed in the field, from the route the runtime sends keys through (04 §12.6.7).
    FieldKey(faraday_port::event::Typed),
    /// Clear the field and the result.
    Clear,
    /// The clipboard's text into the field.
    Paste,
    /// A text file in Files into the field.
    File(faraday_kernel::FileId),
}

impl From<InvoicePress> for InvoiceOwn {
    fn from(press: InvoicePress) -> InvoiceOwn {
        match press {
            InvoicePress::Scan => InvoiceOwn::Scan,
            InvoicePress::Field(p) => InvoiceOwn::Field(faraday_text_field::Msg::Press(p)),
            InvoicePress::FieldKey(t) => InvoiceOwn::Field(faraday_text_field::Msg::Key(t.key)),
            InvoicePress::Clear => InvoiceOwn::Clear,
            InvoicePress::Paste => InvoiceOwn::Paste,
            InvoicePress::File(id) => InvoiceOwn::File(id),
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
    /// Show the node key, or hide it while it shows.
    Show,
    /// The node id as a code.
    Code,
    /// Start again with another key.
    Another,
    /// Read Core Lightning's `hsm_secret` file in Files.
    File(faraday_kernel::FileId),
    /// The node key into the open vault.
    Save,
    /// The node key out as a file, unprotected.
    Out,
    /// The vaults page, to make or unlock a vault where none is open.
    Vault,
    /// The words' box: typing goes to it.
    Words(faraday_text_field::Press),
    /// The passphrase's box or eye.
    Pass(faraday_pass_field::Press),
    /// A key typed in the words' box, from the route the runtime sends keys through (04 §12.6.7).
    WordsKey(faraday_port::event::Typed),
    /// A key typed in the passphrase's box, by the same route.
    PassKey(faraday_port::event::Typed),
}

impl From<LightningPress> for LightningOwn {
    fn from(press: LightningPress) -> LightningOwn {
        match press {
            LightningPress::Pick(s) => LightningOwn::Pick(s),
            LightningPress::Show => LightningOwn::Show,
            LightningPress::Code => LightningOwn::Code,
            LightningPress::Another => LightningOwn::Another,
            LightningPress::File(id) => LightningOwn::File(id),
            LightningPress::Save => LightningOwn::Save,
            LightningPress::Out => LightningOwn::Out,
            LightningPress::Vault => LightningOwn::Vault,
            LightningPress::Words(p) => LightningOwn::Words(faraday_text_field::Msg::Press(p)),
            LightningPress::Pass(p) => LightningOwn::Pass(faraday_pass_field::Msg::Press(p)),
            // A typed key can be a secret: it becomes the part's withheld message.
            LightningPress::WordsKey(t) => LightningOwn::Words(faraday_text_field::Msg::Key(t.key)),
            LightningPress::PassKey(t) => {
                LightningOwn::Pass(faraday_pass_field::Msg::Key(t.key, t.by.into()))
            }
        }
    }
}
