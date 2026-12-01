use faraday_kernel::{AtLock, Flow};

use crate::{CheckFlow, Page, SignFlow};

/// What a lock drops: a message to sign and its signature are public, and a typed message that
/// is itself a secret is emptied (`main`'s `MessageArea::clear`).
#[derive(AtLock)]
pub struct State {
    /// The page on show.
    #[lock(public)]
    pub(crate) page: Page,
    #[lock(session)]
    pub(crate) sign: Flow<SignFlow>,
    #[lock(session)]
    pub(crate) check: Flow<CheckFlow>,
}
