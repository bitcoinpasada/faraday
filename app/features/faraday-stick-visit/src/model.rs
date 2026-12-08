use core::marker::PhantomData;

use faraday_organisms::content::{Block, Content};

use crate::Press;

/// What `present` works out for the visit (04 §2): its two cards, declared in the visit's own
/// press. The visit places neither: the Files page holds them (In Faraday and On the stick,
/// F328) and the menu page template draws them; the sheet on show is [`crate::sheet`]'s.
pub struct Model<'s> {
    /// In Faraday's card: the Outbox by exposure and the Inbox, each file with its tick and its
    /// ⋮, Select all, Write, and the last write's receipt.
    pub(crate) faraday: Content<'static, Press>,
    /// On the stick's card: its chips, its files with their ticks and ⋮, Import, Delete files,
    /// or why there is no stick to use.
    pub(crate) stick: Content<'static, Press>,
    /// The log's last two lines, at the foot of the stick's card.
    pub(crate) log: Content<'static, Press>,
    pub(crate) held: PhantomData<&'s ()>,
}

impl Model<'_> {
    /// The lines of the stick's card that tell which secret files are left on it, as drawn.
    #[must_use]
    pub fn notices(&self) -> Vec<&str> {
        self.stick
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

    /// The two cards, In Faraday's and On the stick's, for the page that holds them.
    #[must_use]
    pub fn into_cards(self) -> (Content<'static, Press>, Content<'static, Press>) {
        let mut stick = self.stick;
        stick.0.extend(self.log.0);
        (self.faraday, stick)
    }
}
