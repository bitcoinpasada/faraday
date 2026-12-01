use faraday_organisms::content::Content;
use faraday_port::values::Anchor;

use crate::Press;

/// What `present` works out for the screen (04 §2): the page's blocks, in order, and where its
/// scroll stands.
pub struct Model<'s> {
    pub(crate) content: Content<'s, Press>,
    pub(crate) scroll: Anchor,
}
