//! What the session says that the tab's rules ask (`main`'s `spend_backup_ready`,
//! `spend_backup_described`, `spend_backup_guessed_wallet`, `wallets.spend()`), read once from the
//! view.

use faraday_bip::keys::Fingerprint;
use faraday_kernel::View;
use faraday_kernel::session::{WaitingItem, WalletSource, WalletView};

use crate::slots::{Found, found, slots};
use crate::state::{Asked, SpendBackup, Standing};
use crate::tab::Came;

/// The facts of the session the tab reads, worked out from the view.
#[derive(Clone, Copy, Debug)]
pub struct Around {
    /// A wallet is chosen and open.
    pub ready: bool,
    /// The chosen wallet is checked this power-on.
    pub checked: bool,
    /// A spend is open from the chosen wallet.
    pub spend: bool,
    /// The chosen wallet came from a description (not typed words or seeds).
    pub described: bool,
    /// The chosen wallet was worked out from seeds alone.
    pub guessed: bool,
    /// The session holds wallets.
    pub wallets: bool,
    /// How many of the seeds that came in are still in the session.
    pub seeds_here: usize,
}

impl Around {
    #[must_use]
    /// What stands around the tab, worked out from its state and the session's view.
    pub fn of(state: &SpendBackup, view: &View<'_>) -> Around {
        let chosen = state.wallet().and_then(|id| view.session.wallet(id));
        let seeds_here = state
            .came()
            .iter()
            .filter(|c| match c {
                Came::Seed(fp) => view.session.keys().find(*fp).is_some(),
                Came::File(_) => false,
            })
            .count();
        Around {
            ready: chosen.is_some(),
            checked: chosen.is_some_and(|w| w.checked),
            // No spend is open in what the view shows: `faraday-spend` publishes it. A PSBT that
            // waits is not one under way (`main` read `wallets.spend()`).
            spend: false,
            described: chosen.is_some_and(|w| !typed(w)),
            guessed: chosen.is_some_and(typed),
            wallets: !view.session.wallets().is_empty(),
            seeds_here,
        }
    }

    /// What the chosen wallet is, for the rules that ask whether a guess stands.
    #[must_use]
    pub fn standing(&self) -> Standing {
        match (self.ready, self.guessed) {
            (false, _) => Standing::None,
            (true, true) => Standing::Guessed,
            (true, false) => Standing::Described,
        }
    }

    /// What the question asks of the session.
    #[must_use]
    pub fn asked(&self) -> Asked {
        Asked {
            ready: self.ready,
            described: self.described,
            wallets: self.wallets,
            seeds_here: self.seeds_here,
        }
    }
}

/// A wallet worked out from typed words or typed seeds.
fn typed(w: &WalletView) -> bool {
    matches!(
        w.source,
        WalletSource::TypedWords | WalletSource::TypedSeeds
    )
}

/// The seeds that came in that are none of the described wallet's keys, in the order they came
/// (`main`'s `spend_backup_strays`).
#[must_use]
pub fn strays(state: &SpendBackup, view: &View<'_>) -> Vec<Fingerprint> {
    let Some(wallet) = state
        .wallet()
        .and_then(|id| view.session.wallet(id))
        .filter(|w| !typed(w))
    else {
        return Vec::new();
    };
    let slots = slots(wallet, view.session.keys());
    state
        .came()
        .iter()
        .filter_map(|c| match c {
            Came::Seed(fp) => Some(*fp),
            Came::File(_) => None,
        })
        .filter(|fp| view.session.keys().find(*fp).is_some())
        .filter(|fp| found(&slots, *fp) == Found::None)
        .collect()
}

/// Whether a wallet's addresses may be listed (`main`'s `awaits_caution`, `receive_held_on`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Withheld {
    /// Nothing holds them back.
    No,
    /// One of the wallet's keys waits on the published-words caution: nothing is drawn.
    Caution,
    /// One of the wallet's keys is held until its backup is written: the rows say to back up
    /// first.
    Held,
}

/// What holds back the addresses of `wallet`, if anything: the caution first.
#[must_use]
pub fn withheld(wallet: &WalletView, view: &View<'_>) -> Withheld {
    let keys = view.session.keys();
    let slots = slots(wallet, keys);
    let has = |fp: Fingerprint| slots.iter().any(|s| s.fingerprint == Some(fp));
    if keys.published_pending().is_some_and(has) {
        return Withheld::Caution;
    }
    let held = view.session.waiting().iter().any(|w| match w {
        WaitingItem::Held(id) => view
            .session
            .key(*id)
            .is_some_and(|k| k.held && has(k.fingerprint)),
        WaitingItem::Psbt(_) => false,
    });
    if held { Withheld::Held } else { Withheld::No }
}
