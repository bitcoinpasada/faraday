use faraday_kernel::{AtLock, Flow, Ticket, Waiting, WaitingSet};
use faraday_psbt::Psbt;

use crate::kind::{Step, opens_round};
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
    /// The held file asked for to open as a spend: its answer is awaited, of the file asked for
    /// last and of no spend given up since.
    #[lock(public)]
    pub(crate) opening: Waiting,
    /// The stick Import and sign brought the spend's PSBT in from, by its identity; none for a
    /// spend opened any other way (`main`'s `sign_from`).
    #[lock(session)]
    pub(crate) from_stick: Option<faraday_port::Text>,
    /// The review's other transactions spending the same inputs: what each PSBT and finished
    /// transaction of Files spends, and each one's fee bump result (`docs/COMPARE.md` §4).
    #[lock(session)]
    pub(crate) others: crate::others::Others,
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
            opening: Waiting::default(),
            from_stick: None,
            others: crate::others::Others::default(),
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

    /// Whether the open step leads to a press that draws the system's randomness: a spend that
    /// opens a MuSig2 round, on its Sign, Collect or Nonces step
    /// (`docs/OWN-RANDOMNESS.md` §8.1 row 13).
    #[must_use]
    pub fn draws_at_press(&self) -> bool {
        self.open.as_ref().is_some_and(|o| {
            o.work.spend.finished.is_none()
                && matches!(
                    faraday_kernel::StepFlow::at(self),
                    Step::Sign | Step::Collect | Step::Nonces
                )
                && opens_round(&o.work.inspection)
        })
    }

    /// The number of the step the open spend stands at, and its steps' numbers in order; none
    /// with no spend open.
    #[must_use]
    pub fn step_numbers(&self) -> Option<(u8, Vec<u8>)> {
        self.open.as_ref()?;
        let number = |s: Step| u8::try_from(s.index()).unwrap_or(u8::MAX);
        let steps = faraday_kernel::StepFlow::steps(self).list;
        Some((
            number(faraday_kernel::StepFlow::at(self)),
            steps.into_iter().map(number).collect(),
        ))
    }

    /// The spend under way as the session's needs count it: its wallet where one is loaded and
    /// the signatures it has of those it needs (Collect's count). None with no transaction read,
    /// and none once it is complete: a spend with every signature needs nothing more.
    #[must_use]
    pub fn under_way(&self) -> Option<faraday_kernel::session::SpendUnder> {
        self.open.as_ref().filter(|o| !o.work.complete).map(|o| {
            faraday_kernel::session::SpendUnder {
                wallet: o.work.spend.wallet_id,
                signed: o.work.signers.len(),
                of: o.work.needed,
            }
        })
    }

    /// The open spend, finished or not, as Spend from a backup follows it. It is begun once any
    /// step is done (`main`'s `cancel_loses`).
    #[must_use]
    pub fn spends(&self) -> Option<faraday_kernel::session::SpendOpen> {
        self.open
            .as_ref()
            .map(|o| faraday_kernel::session::SpendOpen {
                wallet: o.work.spend.wallet_id,
                source: o.work.spend.source.clone(),
                txid: faraday_bip::bitcoin::hashes::Hash::to_byte_array(o.work.spend.txid),
                begun: o.work.done.iter().any(|done| *done),
                finished: o.work.spend.finished.is_some(),
            })
    }

    /// Costs a PSBT's parse. Whether `bytes` read as a PSBT of the transaction the open spend is
    /// under way with: another device's copy of it (`docs/SCANNING.md` §4.2, "One of the spend
    /// under way"). False with no spend under way, and for anything that is no PSBT.
    #[must_use]
    pub fn holds_copy(&self, cx: &faraday_kernel::Ctx<'_>, bytes: &[u8]) -> bool {
        let Some(open) = self.open.as_ref().filter(|o| !o.work.complete) else {
            return false;
        };
        faraday_psbt::Psbt::read(cx.compute, bytes)
            .is_some_and(|copy| copy.unsigned_tx() == open.work.spend.psbt.unsigned_tx())
    }
}
