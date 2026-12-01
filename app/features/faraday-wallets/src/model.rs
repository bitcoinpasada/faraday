use faraday_templates::menu_page::MenuPageModel;

use crate::Press;

/// What `present` works out for the screen (04 §2): the menu page's model, whose sections are the
/// wallets held and the ways in. Both pages of this feature show it: the wallet card is drawn by
/// an organism that is not built.
pub struct Model<'s> {
    pub(crate) page: MenuPageModel<'s, Press>,
}
