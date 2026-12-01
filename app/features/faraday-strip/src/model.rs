use faraday_organisms::sheet::SheetModel;
use faraday_organisms_online::strip::StripModel;

use crate::Press;

/// What `present` works out for the screen (04 §2): the strip along the window's foot, and the
/// Samples sheet over the page while it is open.
pub struct Model<'s> {
    pub(crate) bar: StripModel<'s, Press>,
    pub(crate) sheet: Option<SheetModel<'s, Press>>,
}

impl Model<'_> {
    /// The Samples sheet is open.
    #[must_use]
    pub fn sheet_open(&self) -> bool {
        self.sheet.is_some()
    }
}
