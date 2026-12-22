use faraday_kernel::AtLock;
use faraday_port::Text;

use crate::{CodexCopy, CopyOnto, Template};

#[derive(AtLock)]
/// The choices and what became of the last save or print. A blank template holds no secret and
/// nothing of a plan (`faraday_paper::blank`).
pub struct State {
    /// The form: words, codex32 or a Krux code.
    #[lock(public)]
    pub(crate) form: Template,
    /// Codex32: 48, 74 or 127 characters.
    #[lock(public)]
    pub(crate) chars: u8,
    /// Codex32: what is copied onto the card.
    #[lock(public)]
    pub(crate) codex_copy: CodexCopy,
    /// Codex32: the booklet's worksheets are printed too (none at 127).
    #[lock(public)]
    pub(crate) worksheets: bool,
    /// Krux code: squares a side, one of 25, 29, 33 and 37.
    #[lock(public)]
    pub(crate) size: u8,
    /// 12 or 24 words.
    #[lock(public)]
    pub(crate) words: u8,
    /// What is copied onto the sheet.
    #[lock(public)]
    pub(crate) copy: CopyOnto,
    /// Places to fill in by hand: one or more.
    #[lock(public)]
    pub(crate) places: usize,
    /// A save or a print is under way.
    #[lock(public)]
    pub(crate) busy: bool,
    /// Where the last save put the PDF.
    #[lock(public)]
    pub(crate) saved: Option<Text>,
    /// The saved PDF did not open.
    #[lock(public)]
    pub(crate) open_failed: bool,
    /// The last save or print did not happen.
    #[lock(public)]
    pub(crate) failed: bool,
}
