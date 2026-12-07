use faraday_organisms::sheet::DialogModel;

use crate::Press;

/// What `present` works out for the screen (04 §2): the sheet that is up. The seed passphrase
/// sheet and the Sweep sheet are never up together; the seeds piece is drawn by the screens that
/// hold it.
pub struct Model<'s> {
    /// The sheet that is up, if any.
    pub sheet: Option<DialogModel<'s, Press>>,
}
