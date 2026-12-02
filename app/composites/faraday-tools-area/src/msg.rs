use faraday_kernel::{Ending, Gate, Message, SampleAsk, ScanFor, Tool};
use faraday_present::{FlowPress, Pressed};

use faraday_text::secret::SecretText;

use crate::{Ask, Page};

#[derive(Message)]
pub enum Msg {
    Calculators(faraday_calculators::Msg),
    Lightning(faraday_lightning::Msg),
    OtsCheck(faraday_ots_check::Msg),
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
            Press::Catalog(_) | Press::Focus | Press::Clear | Press::Session(_) => {
                Msg::Press(press)
            }
        }
    }
}

/// What the composite tells its parent.
#[derive(Message)]
pub enum Out {
    Open(Page),
    Leave(Ending),
    Scan(ScanFor),
    Sample(SampleAsk),
    Go(Tool),
    /// A descriptor was taken to Wallets: the parent shows them.
    ShowWallets,
    /// Lightning's reveal of the node's private key waits on this gate.
    Reveal(Gate),
    /// The words typed in Find a tool and whether the typing goes to it: the bar shows them.
    Search {
        typed: faraday_text::Text,
        focused: bool,
    },
}

/// What a press on a child's page sends.
#[derive(Clone, PartialEq, Pressed)]
pub enum Press {
    Catalog(Tool),
    /// A row of the session pane, which the frame filled in: the session answers none, and so
    /// does the page.
    Session(faraday_present::SessionPress),
    /// Find a tool is pressed: the typing goes to it.
    Focus,
    /// Find a tool's x.
    Clear,
    Calculators(faraday_calculators::Press),
    Lightning(faraday_lightning::Press),
    OtsCheck(FlowPress<faraday_ots_check::Step, faraday_ots_check::Press>),
}
