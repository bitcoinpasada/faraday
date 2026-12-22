use faraday_organisms::sheet::DialogModel;
use faraday_templates::menu_page::MenuPageModel;

use crate::Press;

/// What `present` works out for the Files page: the menu page's model, whose sections are In
/// Faraday (the files waiting for the stick and the files that came from it) and, with a stick
/// in or attached, On the stick, the stick visit's card (F328).
pub struct Model<'s> {
    pub(crate) page: MenuPageModel<'s, Press>,
}

/// The page under the sheets: one variant per page.
pub enum Body<'s> {
    /// The files page's model.
    Files(Box<Model<'s>>),
}

/// The sheets over a page: the file menu, the Rename popup or the Details sheet of a file, which
/// are never up together; the stick visit's sheet; and the Delete files or Zeroing sheet of
/// zeroing. The boot import's list is the page's, in On the stick's place; its passphrase and
/// picture steps are its sheet over the page.
pub enum Over<'s> {
    /// The file sheet's model.
    File(DialogModel<'s, Press>),
    /// The sheet that makes a wallet of a seed or an account key, with its passphrase where it
    /// takes one.
    Potential(
        Box<DialogModel<'s, Press>>,
        Option<faraday_pass_field::Read<'s>>,
    ),
    /// The stick visit's sheet (Already on the stick, a vault's name taken, Write out, Pull, a
    /// stick file's menu), in the visit's own press.
    Visit(DialogModel<'s, faraday_stick_visit::Press>),
    /// The boot import's passphrase or picture step, drawn by the import.
    Import(faraday_boot_import::Model<'s>),
    /// The zeroing sheet's model.
    Zeroing(faraday_zeroing::Model<'s>),
}
