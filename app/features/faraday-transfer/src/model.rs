use faraday_organisms::content::Content;

use crate::Press;

/// What `present` works out for the screen (04 §2): the page's blocks, which the menu-page
/// template places and the kit's components draw.
pub type Model<'s> = Content<'s, Press>;
