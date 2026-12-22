use faraday_kernel::{Ending, Gate, Message, SampleAsk, ScanFor, Tool};
use faraday_present::{FlowPress, Pressed};

use faraday_text::secret::SecretText;

use crate::{Ask, Page};

/// A message the area's update takes.
#[derive(Message)]
pub enum Msg {
    /// A message from the calculators page.
    Calculators(faraday_calculators::Msg),
    /// A message from the lightning page.
    Lightning(faraday_lightning::Msg),
    /// A message from the ots check page.
    OtsCheck(faraday_ots_check::Msg),
    /// A press on a drawn hit.
    Press(Press),
    /// A key typed on a page of the area: the page's feature takes it for its field.
    #[withheld]
    Key(Page, faraday_port::event::Key),
    /// A child's reveal or scan on its way up: the composite records the child, then asks.
    Asked(Ask),
    /// The device check cleared a gate: Lightning is told if it asked under it.
    Cleared(Gate),
    /// The scan read this text: the child that asked is told.
    #[withheld]
    Scanned(SecretText),
    /// The scan read a code that is no text: the child that asked is told, if it takes one.
    #[withheld]
    ScannedCode(faraday_port::bytes::Bytes),
    /// The Devices sheet was put away without an answer.
    Dropped,
    /// A page of the area was left: what waited for an answer is dropped.
    Left,
}

impl From<Press> for Msg {
    /// A press of a child's page reaches its child.
    fn from(press: Press) -> Msg {
        match press {
            Press::Calculators(p) => Msg::Calculators(p.into()),
            Press::Lightning(p) => Msg::Lightning(p.into()),
            Press::OtsCheck(p) => Msg::OtsCheck(p.into()),
            Press::Catalog(_) | Press::Session(_) => Msg::Press(press),
        }
    }
}

/// What the composite tells its parent.
#[derive(Message)]
pub enum Out {
    /// **Open Files** of a tool with nothing to work on: the page of Files is shown.
    Files,
    /// **Bring in from** the stick that is in: its visit, from the page shown.
    Visit,
    /// Opens a page.
    Open(Page),
    /// Leaves the area with the given ending.
    Leave(Ending),
    /// Asks for a scan for the given purpose.
    Scan(ScanFor),
    /// Asks for a sample of the given kind.
    Sample(SampleAsk),
    /// Opens the chosen tool.
    Go(Tool),
    /// A descriptor was taken to Wallets: the parent shows them.
    ShowWallets,
    /// Lightning's reveal of the node's private key waits on this gate.
    Reveal(Gate),
    /// Lightning's node key out as a file: the secrets sheet asks first.
    Secret(Box<faraday_kernel::SecretOut>),
    /// A public value as a code on the QR sheet: what it holds and its text.
    Code(faraday_kernel::CodeOf, faraday_text::Text),
}

/// What a press on a child's page sends.
#[derive(Clone, PartialEq, Pressed)]
pub enum Press {
    /// Opens a tool of the catalog.
    Catalog(Tool),
    /// A row of the session pane, which the frame filled in: the session answers none, and so
    /// does the page.
    Session(faraday_present::SessionPress),
    /// A press on the calculators page.
    Calculators(FlowPress<faraday_calculators::Card, faraday_calculators::Press>),
    /// A press on the lightning page.
    Lightning(faraday_lightning::Press),
    /// A press on the ots check page.
    OtsCheck(FlowPress<faraday_ots_check::Step, faraday_ots_check::Press>),
}

impl Msg {
    /// The Lightning node key page picks the held key `fp`, read as ldk-node reads its seed (a
    /// key details' Lightning node key offer).
    #[must_use]
    pub fn lightning_key(fp: [u8; 4]) -> Msg {
        Msg::Lightning(faraday_lightning::Msg::Lightning(
            faraday_kernel::FlowMsg::Own(faraday_lightning::LightningOwn::Pick(
                faraday_lightning::NodeSource::Key(fp),
            )),
        ))
    }

    /// The Lightning node key page takes LND's aezeed a scan read, by these messages in turn: the
    /// source picked, then the words put in as typed; the passphrase is still to type.
    #[must_use]
    pub fn lightning_aezeed(words: SecretText) -> [Msg; 2] {
        use faraday_lightning::{LightningOwn, NodeSource};
        [
            LightningOwn::Pick(NodeSource::Aezeed),
            LightningOwn::Words(faraday_text_field::Msg::Fill(words)),
        ]
        .map(|own| {
            Msg::Lightning(faraday_lightning::Msg::Lightning(
                faraday_kernel::FlowMsg::Own(own),
            ))
        })
    }

    /// Decode a Lightning invoice takes the invoice or offer a scan read, and decodes it.
    #[must_use]
    pub fn invoice_text(text: &str) -> Msg {
        Msg::Lightning(faraday_lightning::Msg::Invoice(
            faraday_kernel::FlowMsg::Own(faraday_lightning::InvoiceOwn::Brought(
                faraday_text::Text::of(text),
            )),
        ))
    }
}
