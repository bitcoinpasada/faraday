//! The spend open in the flow: its public work and the MuSig2 round this device holds, the one
//! secret a spend keeps (`main`'s `SpendState.musig`).

use faraday_kernel::{AtLock, Holds, Underway, Wiped};
use faraday_psbt::MusigSession;

use crate::work::Work;

/// A transaction being signed. A lock drops it, with the round's secret nonces.
#[derive(AtLock)]
pub struct Open {
    /// A spend under way is something a lock loses.
    #[lock(session)]
    under: Underway,
    #[lock(session)]
    pub(crate) work: Work,
    /// A MuSig2 round this device opened: its secret nonces, until every one has signed.
    #[lock(typed)]
    round: Wiped<Option<MusigSession>>,
}

impl Open {
    pub(crate) fn new(work: Work) -> Open {
        Open {
            under: Underway,
            work,
            round: Wiped::new(
                None,
                |r| Holds::secret(r.is_some()),
                |r| *r = None,
            ),
        }
    }

    /// Whether this device holds a round.
    #[must_use]
    pub fn round_held(&self) -> bool {
        self.round.is_some()
    }

    /// The round, moved out into a signing (the job takes it, the answer brings it back).
    pub(crate) fn take_round(&mut self) -> Option<MusigSession> {
        self.round.take()
    }

    /// A signing's answer kept: the round it left, where the spend still holds the PSBT `from`.
    pub(crate) fn keep_round(&mut self, from: &faraday_psbt::Psbt, round: Option<MusigSession>) -> bool {
        if self.work.spend.psbt != *from {
            return false;
        }
        *self.round = round;
        true
    }

    /// Ends a round every nonce of which has signed: the next pass opens a new one.
    pub(crate) fn end_spent_round(&mut self) {
        if self.round.as_ref().is_some_and(MusigSession::is_empty) {
            *self.round = None;
        }
    }

    pub(crate) fn view(&self) -> Option<faraday_psbt::MusigSessionView> {
        self.round.as_ref().map(MusigSession::view)
    }
}
