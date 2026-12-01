use faraday_kernel::{AtLock, Flow};
use faraday_psbt::Psbt;

use crate::open::Open;

/// The flow's own state: the spend open, and the signing waiting on the session's answer.
#[derive(AtLock)]
pub struct Spend {
    /// The transaction being signed.
    #[lock(session)]
    pub(crate) open: Option<Open>,
    /// The signing asked of the session: its ticket and the PSBT it was asked for. Dropped by a
    /// lock, a Cancel and a new spend.
    #[lock(session)]
    pub(crate) pending: Option<Pending>,
    /// Files asked of the session's Outbox and not yet answered.
    #[lock(session)]
    pub(crate) outs: Vec<crate::outbox::OutWait>,
    /// The last ticket given.
    #[lock(public)]
    pub(crate) ticket: u32,
}

/// A signing out: the ticket and the PSBT it was asked for.
pub struct Pending {
    pub(crate) ticket: u32,
    pub(crate) from: Psbt,
}

faraday_kernel::plain_at_lock!(Pending);

/// The state of the flow: the kernel's part and the flow's own.
pub type State = Flow<Spend>;

impl Spend {
    pub(crate) fn new() -> Spend {
        Spend {
            open: None,
            pending: None,
            outs: Vec::new(),
            ticket: 0,
        }
    }

    /// The spend open, if one is.
    #[must_use]
    pub fn open(&self) -> Option<&Open> {
        self.open.as_ref()
    }
}
