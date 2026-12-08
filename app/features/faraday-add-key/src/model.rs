use faraday_organisms::content::Content;

use crate::Press;

/// What `present` works out for the screen (04 §2): the page's blocks, in order, and the
/// passphrase field drawn, whose Practice aid (**Use faraday**) the frame stands in the host strip.
pub struct Model<'s>(
    pub(crate) Content<'s, Press>,
    pub(crate) Option<faraday_pass_field::Read<'s>>,
);
