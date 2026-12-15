use faraday_organisms::sheet::DialogModel;
use faraday_templates::menu_page::MenuPageModel;

use crate::Press;

/// What `present` works out for the screen (04 §2): the Start page as the menu page's model.
pub struct Model<'s> {
    pub(crate) page: MenuPageModel<'s, Press>,
}

/// What `sheet` works out for the Restart sheet over a page: the dialog that asks once.
pub struct SheetModel<'s> {
    pub(crate) dialog: DialogModel<'s, Press>,
}
