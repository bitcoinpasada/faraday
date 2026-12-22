use faraday_kernel::AtLock;
use faraday_port::Text;

use crate::CopyOnto;

#[derive(AtLock)]
/// The choices and what became of the last save or print. A blank template holds no secret and
/// nothing of a plan (`faraday_paper::blank`).
pub struct State {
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
    /// The last save or print did not happen.
    #[lock(public)]
    pub(crate) failed: bool,
}
