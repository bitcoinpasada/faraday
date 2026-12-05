use faraday_organisms::content::Content;

use crate::Press;

/// What `present` works out for the screen (04 §2): the page's blocks, and the search view's
/// way out while the search is open (04 §12.6.5, V29).
pub struct Model<'s>(pub Content<'s, Press>, pub Option<Press>);
