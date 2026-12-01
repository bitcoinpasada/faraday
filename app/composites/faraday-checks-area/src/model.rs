use faraday_organisms::sheet::DialogModel;
use faraday_templates::menu_page::MenuPageModel;

use crate::Press;

/// What `present` works out for the composite's own page: the Check page on the menu page.
pub struct Model<'s> {
    pub(crate) page: MenuPageModel<'s, Press>,
}

/// The page under the sheets: one variant per page.
pub enum Body<'s> {
    Check(Box<Model<'s>>),
    SeedCheck(Box<faraday_seed_checks::Model<'s>>),
    MultisigCheck(Box<faraday_seed_checks::Model<'s>>),
}

/// The sheets over a page.
pub enum Over<'s> {
    /// Check a backup: the forms it takes, as a dialog.
    Backups(Box<DialogModel<'s, Press>>),
}
