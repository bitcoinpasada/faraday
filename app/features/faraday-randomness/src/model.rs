use faraday_organisms::content::Content;

use crate::Press;

/// What `present` works out for the screen (04 §2): the page's state and the session's counts,
/// read and laid out as the blocks the page draws, and not worked out again.
pub struct Model<'s>(pub Content<'s, Press>);
