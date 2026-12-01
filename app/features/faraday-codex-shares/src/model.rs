use faraday_organisms::content::Content;

use crate::Press;
use crate::make::Make;

/// What `present` works out for the screen (04 §2): the flow, read, and the blocks of its cards
/// laid out from it, not worked out again.
pub struct Model<'s> {
    pub make: &'s Make,
    pub blocks: Content<'s, Press>,
}
