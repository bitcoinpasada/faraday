use faraday_kernel::{AtLock, Flow, Ticket, Waiting, WaitingSet};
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
    /// The signing's answer awaited: its ticket is live while `pending` holds the PSBT asked.
    #[lock(public)]
    pub(crate) signing: Waiting,
    /// The files the Outbox is asked for, one live ask per piece (several wait at once): a later
    /// ask of a piece makes the earlier one stale.
    #[lock(session)]
    pub(crate) waits: WaitingSet<crate::outbox::Piece>,
    /// The session answered `Moves` to a PSBT offered: what the next build opens again (05 §7.4,
    /// A36). Put at the lock that follows, never at a plain lock.
    #[lock(public)]
    pub(crate) moved: Option<crate::kept::Offered>,
}

/// A signing out: the ticket and the PSBT it was asked for.
pub struct Pending {
    /// The ticket `signing` gave. Only the update tests read it, to answer the ask they made.
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "`Waiting` decides the answer; a test names the ticket"
        )
    )]
    pub(crate) ticket: Ticket,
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
            signing: Waiting::default(),
            waits: WaitingSet::default(),
            moved: None,
        }
    }

    /// The signing asked is no longer awaited: its answer, if it comes, is stale.
    pub(crate) fn drop_signing(&mut self) {
        self.signing.forget();
        self.pending = None;
    }

    /// The spend open, if one is.
    #[must_use]
    pub fn open(&self) -> Option<&Open> {
        self.open.as_ref()
    }
}
