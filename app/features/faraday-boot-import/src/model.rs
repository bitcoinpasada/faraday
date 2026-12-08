use faraday_organisms::content::Content;
use faraday_organisms::sheet::DialogModel;

use crate::Press;

/// Which step of the import is drawn.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Step {
    /// The list: every file with its tick, then Import and Later; while Import reads, the count.
    List,
    /// The passphrase of the vault offered.
    Vault,
    /// A picture's code that also reads as a seed asks Load or Leave.
    TextSeed,
}

/// What `present` works out for the screen (04 §2): the step and its blocks, in order; the
/// passphrase and picture steps as the sheet they are drawn on (F328 point 5).
pub struct Model<'s> {
    pub(crate) step: Step,
    pub(crate) content: Content<'s, Press>,
    pub(crate) sheet: Option<DialogModel<'s, Press>>,
}

impl<'s> Model<'s> {
    /// Which step this is: the list is the Files page's tile, the others are sheets.
    #[must_use]
    pub fn step(&self) -> Step {
        self.step
    }

    /// The step's blocks, for the page that places them: the list's are the card Files draws in On
    /// the stick's place (F328 point 1). The sheets' steps have none.
    #[must_use]
    pub fn into_content(self) -> Content<'s, Press> {
        self.content
    }

    /// Whether this step is a sheet over the page (the passphrase or the picture step).
    #[must_use]
    pub fn is_sheet(&self) -> bool {
        self.sheet.is_some()
    }
}
