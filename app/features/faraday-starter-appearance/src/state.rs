use faraday_kernel::AtLock;

use crate::Page;

#[derive(AtLock)]
/// The feature's own state: the page shown. The appearance itself is the settings owner's.
pub struct State {
    #[lock(public)]
    pub(crate) page: Page,
}
