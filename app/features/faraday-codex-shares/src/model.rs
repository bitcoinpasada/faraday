use faraday_organisms::content::Content;

use crate::Press;
use crate::make::Make;

/// What `present` works out for the screen (04 §2): the flow, read, and the blocks of its cards
/// laid out from it, not worked out again.
pub struct Model<'s> {
    /// The flow, as it stands.
    pub make: &'s Make,
    /// The blocks of the cards, laid out.
    pub blocks: Content<'s, Press>,
    /// The sheet's tools, which the sheet's template draws at its head: the eye.
    pub tools: Vec<faraday_organisms::nav::BarTool<'s, Press>>,
    /// The open cell's working, a dialog over the flow.
    pub cell: Option<faraday_organisms::sheet::DialogModel<'s, Press>>,
    /// The ask before entries are lost, over everything of the flow.
    pub asking: Option<Box<faraday_organisms::sheet::DialogModel<'s, Press>>>,
    /// Which begin of the worksheet this is: its scroll's place.
    pub round: u32,
}
