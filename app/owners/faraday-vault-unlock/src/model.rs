use faraday_organisms::Offered;
use faraday_organisms::content::Content;

use crate::Press;

/// What `present` works out for the screen (04 §2): the page's blocks, and the passphrase field
/// as read with the gate of **Use faraday**, Practice's aid, which the frame stands in the host
/// strip.
pub struct Model<'s>(
    pub Content<'s, Press>,
    pub(crate) Option<(faraday_pass_field::Read<'s>, Offered<Press>)>,
);
