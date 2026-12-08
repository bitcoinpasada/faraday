use faraday_templates::menu_page::MenuPageModel;

use crate::Press;

/// What `present` works out for the screen (04 §2): the Guide destination's list, or the page
/// open, as the menu page's model.
pub struct Model<'s> {
    pub(crate) page: MenuPageModel<'s, Press>,
}
