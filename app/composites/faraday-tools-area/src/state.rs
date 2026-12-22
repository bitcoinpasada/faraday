use crate::asked::Asked;
use faraday_kernel::{AtLock, Carried, Ctx, Feature};

/// Whether a child is built: its `update`, `notice`, `refuses` and `carry` are no longer stubs.
/// A child that is not built is told nothing and answers nothing, so no message or notice of
/// its reaches a `todo!()`; the ticket that builds a child sets its line to `true` (09 §4.6).
pub(crate) mod built {
    pub(crate) const CALCULATORS: bool = true;
    pub(crate) const LIGHTNING: bool = true;
    pub(crate) const OTS_CHECK: bool = true;
}

/// The area's state.
#[derive(AtLock)]
pub struct State {
    #[lock(kept)]
    pub(crate) calculators: faraday_calculators::State,
    #[lock(kept)]
    pub(crate) lightning: faraday_lightning::State,
    #[lock(kept)]
    pub(crate) ots_check: faraday_ots_check::State,
    /// The reveal and the scan in flight, and which child asked each.
    #[lock(kept)]
    pub(crate) asked: Asked,
}

impl State {
    /// What the Lightning pages hold, for a read card's way over to them.
    #[must_use]
    pub fn lightning(&self) -> &faraday_lightning::State {
        &self.lightning
    }

    /// The guide's section of the card the page on show stands at, none where the page is no
    /// flow or the guide's page has no section for the card.
    #[must_use]
    pub fn guide_part(&self, page: crate::Page) -> Option<&'static str> {
        match page {
            crate::Page::Lightning => self.lightning.lightning_guide_part(),
            crate::Page::Invoice => self.lightning.invoice_guide_part(),
            crate::Page::OtsCheck => self.ots_check.guide_part(),
            _ => None,
        }
    }

    /// Every child started from what the last build carried; what a child's start tells is
    /// nothing yet.
    pub(crate) fn start(carried: &mut Carried, cx: &Ctx<'_>) -> State {
        State {
            calculators: <faraday_calculators::Calculators as Feature>::start(carried, cx).0,
            lightning: <faraday_lightning::Lightning as Feature>::start(carried, cx).0,
            ots_check: <faraday_ots_check::OtsCheck as Feature>::start(carried, cx).0,
            asked: Asked::default(),
        }
    }
}
