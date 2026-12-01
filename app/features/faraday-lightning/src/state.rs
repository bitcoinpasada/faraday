use faraday_kernel::{AtLock, Flow};

use crate::{InvoiceFlow, LightningFlow, Page};

/// What a lock drops: the invoice's text and what it read.
#[derive(AtLock)]
pub struct State {
    /// The page on show.
    #[lock(public)]
    pub(crate) page: Page,
    #[lock(session)]
    pub(crate) lightning: Flow<LightningFlow>,
    #[lock(session)]
    pub(crate) invoice: Flow<InvoiceFlow>,
}
