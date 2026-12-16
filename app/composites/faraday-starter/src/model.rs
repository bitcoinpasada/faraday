use faraday_templates::menu_page::MenuPageModel;

use crate::Press;

/// What `present` works out for the composite's own page, the Tools destination: Transfer and
/// Blank templates, a card each (`docs/STARTER.md` §3.1d).
pub struct Model<'s> {
    pub(crate) page: MenuPageModel<'s, Press>,
}

/// The page under the sheets: one variant per page, the Demo's apart (06 §4.2).
pub enum Body<'s> {
    /// The home page's model.
    Home(faraday_starter_home::Model<'s>),
    /// The make page's model.
    Make(Box<faraday_make_stick::Model<'s>>),
    /// The start page's model.
    Start(faraday_starter_start::Model<'s>),
    /// The tools page's model.
    Tools(Box<Model<'s>>),
    /// The Make destination's model: its two cards.
    Cards(Box<Model<'s>>),
    /// The templates page's model.
    Templates(faraday_print_templates::Model<'s>),
    /// The guide page's model.
    Guide(faraday_starter_guide::Model<'s>),
    /// The install page's model.
    Install(faraday_install::Model<'s>),
    /// The appearance page's model.
    Appearance(faraday_starter_appearance::Model<'s>),
    /// The about page's model.
    About(faraday_starter_appearance::Model<'s>),
    /// The transfer page's model.
    Transfer(faraday_transfer::Model<'s>),
}

/// The sheets over a page.
pub enum Over<'s> {
    /// The scan sheet's model.
    Scan(Box<faraday_scan::Model<'s>>),
    /// The sheet that asks for the hold before a received secret is saved.
    Secrets(Box<faraday_organisms::sheet::DialogModel<'s, Press>>),
    /// The install sheet's model.
    Install(Box<faraday_install::Model<'s>>),
    /// The Restart sheet's model.
    Start(faraday_starter_start::SheetModel<'s>),
    /// The reading sheet's model: one guide's text.
    Guide(Box<faraday_starter_guide::SheetModel<'s>>),
}
