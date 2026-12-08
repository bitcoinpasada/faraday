use faraday_kernel::{Message, Public};
use faraday_port::Text;
use faraday_port::ask::Failure;
use faraday_present::Pressed;

use crate::Page;

#[derive(Message)]
/// What the feature's `update` takes.
pub enum Msg {
    /// A press on one of the page's controls.
    Press(Press),
    /// The PDF saved to Downloads, or why not.
    #[withheld]
    Saved(Result<Text, Failure>),
    /// The PDF printed, or why not.
    #[withheld]
    Printed(Result<Text, Failure>),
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
}

/// What is copied onto the sheet (`faraday_paper::blank::BlankCopy`): one of what the forms
/// registry writes a BIP-39 key as on paper, or both.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum CopyOnto {
    /// The word lines.
    Words,
    /// The SeedQR grid.
    SeedQr,
    /// Both on one sheet.
    Both,
}

/// What a press on this feature's page sends.
#[derive(Clone, PartialEq, Pressed)]
pub enum Press {
    /// How many words the sheet has lines for: 12 or 24.
    WordCount(u8),
    /// What is copied onto the sheet.
    Copy(CopyOnto),
    /// One place fewer to fill in by hand.
    Fewer,
    /// One place more.
    More,
    /// Print the PDF.
    Print,
    /// Save the PDF to Downloads.
    Save,
}

