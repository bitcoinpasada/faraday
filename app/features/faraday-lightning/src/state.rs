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

impl State {
    /// The Guide's section of the card Lightning node key stands at.
    #[must_use]
    pub fn lightning_guide_part(&self) -> Option<&'static str> {
        self.lightning.guide_part()
    }

    /// The Guide's section of the card Read an invoice stands at.
    #[must_use]
    pub fn invoice_guide_part(&self) -> Option<&'static str> {
        self.invoice.guide_part()
    }

    /// The card Lightning node key is on: the words card's field has the typing.
    #[must_use]
    pub fn lightning_step(&self) -> crate::LightningStep {
        faraday_kernel::StepFlow::at(self.lightning.inner())
    }

    /// Words or a passphrase typed for a node are held.
    #[must_use]
    pub fn words_typed(&self) -> bool {
        self.lightning.inner().holds_typed()
    }

    /// An invoice typed and not decoded yet is in the field.
    #[must_use]
    pub fn invoice_typed(&self) -> bool {
        self.invoice.inner().holds_typed()
    }

    /// The node's private key is on screen.
    #[must_use]
    pub fn private_key_shown(&self) -> bool {
        self.lightning.inner().shown()
    }
}
