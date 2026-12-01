use faraday_organisms::content::Content;

use crate::Press;

/// What `present` works out for the screen (04 §2): the page's blocks, in order.
pub struct Model<'s>(pub(crate) Content<'s, Press>);
