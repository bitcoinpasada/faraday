use faraday_templates::menu_page::MenuPageModel;

use crate::Press;

/// What `present` works out for the screen (04 §2): the menu page's model, whose sections are
/// the This computer card, the checklist, the other cards and the Settings group.
pub struct Model<'s> {
    pub(crate) page: MenuPageModel<'s, Press>,
}
