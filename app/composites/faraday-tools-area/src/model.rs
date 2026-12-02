use core::marker::PhantomData;
use faraday_kernel::Never;
use faraday_templates::menu_page::MenuPageModel;

use crate::Press;

/// What `present` works out for the composite's own page: the Tools catalog on the menu page.
pub struct Model<'s> {
    pub(crate) page: MenuPageModel<'s, Press>,
}

/// The page under the sheets: one variant per page.
pub enum Body<'s> {
    /// Opens a tool of the catalog.
    Catalog(Box<Model<'s>>),
    /// The tools page's model.
    Tools(Box<faraday_calculators::Model<'s>>),
    /// The lightning page's model.
    Lightning(faraday_lightning::Model<'s>),
    /// The invoice page's model.
    Invoice(faraday_lightning::Model<'s>),
    /// The ots check page's model.
    OtsCheck(Box<faraday_ots_check::Model<'s>>),
}

/// The sheets over a page.
pub enum Over<'s> {
    #[doc(hidden)]
    None(Never, PhantomData<&'s ()>),
}
