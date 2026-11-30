use faraday_organisms::content::Content;

use crate::Press;

/// What `present` works out for the screen (04 §2): the page's blocks, for the list or for
/// Create.
pub struct Model<'s>(pub Content<'s, Press>);
