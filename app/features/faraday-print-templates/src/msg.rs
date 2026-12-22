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
    /// The page was opened again from Tools.
    Shown,
    /// The PDF saved to Downloads, or why not.
    #[withheld]
    Saved(Result<Text, Failure>),
    /// The PDF printed, or why not.
    #[withheld]
    Printed(Result<Text, Failure>),
    /// The saved PDF opened in the system's viewer, or why not.
    #[withheld]
    Opened(Result<(), Failure>),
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

/// Which form a blank template is for (`docs/CODEX32.md` §11).
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Template {
    /// BIP-39 words.
    Words,
    /// A codex32 share.
    Codex32,
    /// A Krux encrypted code copied by hand (`docs/KEF.md` §15.5).
    Krux,
}

/// What a codex32 card is copied onto: the string's boxes, the Codex32QR grid, or both.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum CodexCopy {
    /// The boxes of the string.
    String,
    /// The Codex32QR grid, at 48 characters.
    Codex32Qr,
    /// Both, the string's card and the grid's page, at 48 characters.
    Both,
    /// Four smaller Codex32QR grids on one page, at 48 characters.
    Grids,
}

/// What a press on this feature's page sends.
#[derive(Clone, PartialEq, Pressed)]
pub enum Press {
    /// Which form the template is for.
    Template(Template),
    /// A codex32 string's length in characters: 48, 74 or 127.
    Length(u8),
    /// What a codex32 card is copied onto.
    CodexCopy(CodexCopy),
    /// The booklet's worksheets printed too, or not.
    Worksheets(bool),
    /// A Krux code's squares a side: 25, 29, 33 or 37.
    Size(u8),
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
    /// Open the saved PDF in the system's viewer.
    Open,
}
