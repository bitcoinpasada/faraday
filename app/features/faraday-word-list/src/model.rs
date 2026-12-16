use faraday_organisms::word_sheet::WordSheetModel;

use crate::Press;

/// What `present` works out for the screen (04 §2): the sheet, none while it is closed.
pub struct Model<'s> {
    pub(crate) sheet: Option<WordSheetModel<'s, Press>>,
}

impl Model<'_> {
    /// The sheet is open.
    #[must_use]
    pub fn is_open(&self) -> bool {
        self.sheet.is_some()
    }
}
