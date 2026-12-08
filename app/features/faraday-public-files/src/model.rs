use faraday_organisms::sheet::DialogModel;

use crate::Press;

/// What `present` works out for the screen (04 §2): the sheet that is up, if any.
pub struct Model<'s> {
    /// The Public files sheet, while a wallet's is open.
    pub sheet: Option<DialogModel<'s, Press>>,
}
