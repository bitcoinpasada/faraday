use core::marker::PhantomData;

use faraday_organisms::content::{Block, Content};
use faraday_organisms::sheet::DialogModel;

use crate::Press;

/// What `present` works out for the screen (04 §2): the visit's page and the sheet on show.
pub struct Model<'s> {
    pub(crate) page: Box<Page>,
    pub(crate) sheet: Option<Box<DialogModel<'static, Press>>>,
    pub(crate) held: PhantomData<&'s ()>,
}

/// The visit's page: In Faraday's column, the stick's, and what stands under them.
pub(crate) struct Page {
    /// A small panel's two tabs, the one on show chosen.
    pub(crate) tabs: Content<'static, Press>,
    /// The stick's tab is the one on show.
    pub(crate) tab_stick: bool,
    pub(crate) faraday: Content<'static, Press>,
    pub(crate) stick: Content<'static, Press>,
    /// The last two lines of the log.
    pub(crate) log: Content<'static, Press>,
}

impl Model<'_> {
    /// The lines of the stick's card that tell which secret files are left on it, as drawn.
    #[must_use]
    pub fn notices(&self) -> Vec<&str> {
        self.page
            .stick
            .0
            .iter()
            .filter_map(|b| {
                if let Block::Lost(c) = b {
                    Some(c.text.as_str())
                } else {
                    None
                }
            })
            .collect()
    }
}
