use faraday_kernel::{Ending, Message, SampleAsk, ScanFor, Tool};
use faraday_present::{FlowPress, Pressed};

use crate::Page;

#[derive(Message)]
pub enum Msg {
    Calculators(faraday_calculators::Msg),
    Lightning(faraday_lightning::Msg),
    OtsCheck(faraday_ots_check::Msg),
    Press(Press),
    /// A key typed on the Tools page goes to Find a tool.
    Typed(char),
    /// Backspace in Find a tool.
    Erase,
}

impl From<Press> for Msg {
    /// A press of a child's page reaches its child; a child that is not built draws no page, so
    /// none is pressed until the ticket that builds it routes it.
    fn from(press: Press) -> Msg {
        match press {
            Press::Calculators(p) => match p {},
            Press::Lightning(p) => match p {},
            Press::OtsCheck(p) => Msg::OtsCheck(p.into()),
            Press::Catalog(_) | Press::Focus | Press::Clear => Msg::Press(press),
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
    /// Find a tool is pressed: the typing goes to it.
    Focus,
    /// Find a tool's x.
    Clear,
    Calculators(faraday_calculators::Press),
    Lightning(faraday_lightning::Press),
    OtsCheck(FlowPress<faraday_ots_check::Step, faraday_ots_check::Press>),
}
