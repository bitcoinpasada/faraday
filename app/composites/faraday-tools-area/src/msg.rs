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
    /// A key typed on the Tools page goes to Find a tool.
    Typed(char),
    /// Backspace in Find a tool.
    Erase,
    /// A child's reveal or scan on its way up: the composite records the child, then asks.
    Asked(Ask),
    /// The device check cleared a gate: Lightning is told if it asked under it.
    Cleared(Gate),
    /// The scan read this text: the child that asked is told.
    #[withheld]
    Scanned(SecretText),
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
            Press::Catalog(_) | Press::Focus | Press::Clear => Msg::Press(press),
        }
    }
}

/// What the composite tells its parent.
#[derive(Message)]
pub enum Out {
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
    /// The words typed in Find a tool and whether the typing goes to it: the bar shows them.
    Search {
        /// The words typed.
        typed: faraday_text::Text,
        /// Whether the typing goes to the field.
        focused: bool,
    },
}

/// What a press on a child's page sends.
#[derive(Clone, PartialEq, Pressed)]
pub enum Press {
    /// Opens a tool of the catalog.
    Catalog(Tool),
    /// Find a tool is pressed: the typing goes to it.
    Focus,
    /// Find a tool's x.
    Clear,
    /// A press on the calculators page.
    Calculators(faraday_calculators::Press),
    /// A press on the lightning page.
    Lightning(faraday_lightning::Press),
    /// A press on the ots check page.
    OtsCheck(FlowPress<faraday_ots_check::Step, faraday_ots_check::Press>),
}
