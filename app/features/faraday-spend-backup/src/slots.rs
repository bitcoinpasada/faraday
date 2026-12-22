//! Which of a wallet's keys the session holds (`main`'s `Session::slots`, `wallet_key_found`,
//! `held_toward_quorum`).

use faraday_bip::keys::Fingerprint;
use faraday_kernel::View;
use faraday_kernel::session::WalletView;
use faraday_keys::Keys;

/// One key of a wallet and whether a loaded key has its fingerprint.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Slot {
    /// The key's fingerprint, if it has one.
    pub fingerprint: Option<Fingerprint>,
    /// Whether a loaded key has this fingerprint.
    pub held: bool,
}

/// What a read or a choice found of a wallet's keys.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Found {
    /// Key n of the wallet (from 0), not here.
    Missing(usize),
    /// Key n of the wallet (from 0), here already.
    Here(usize),
    /// No key of the wallet.
    None,
}

/// The wallet's keys in its order. A silent payments wallet's one slot is the key its two halves
/// were derived from.
#[must_use]
pub fn slots(wallet: &WalletView, keys: &Keys) -> Vec<Slot> {
    let held = |fp: Fingerprint| keys.find(fp).is_some();
    if let Some(silent) = wallet.policy.silent() {
        return vec![Slot {
            fingerprint: Some(silent.fingerprint),
            held: held(silent.fingerprint),
        }];
    }
    wallet
        .policy
        .keys()
        .iter()
        .map(|k| {
            let fingerprint = k.fingerprint();
            Slot {
                fingerprint,
                held: fingerprint.is_some_and(held),
            }
        })
        .collect()
}

/// Which of the wallet's keys `fp` is.
#[must_use]
pub fn found(slots: &[Slot], fp: Fingerprint) -> Found {
    match slots.iter().position(|s| s.fingerprint == Some(fp)) {
        Some(n) if slots[n].held => Found::Here(n),
        Some(n) => Found::Missing(n),
        None => Found::None,
    }
}

/// How many of the seeds a spend needs are held here, at most `m`: where the script states a
/// quorum, key slots, else distinct seeds.
#[must_use]
pub fn held_toward_quorum(slots: &[Slot], m: usize, stated: bool) -> usize {
    let held = slots.iter().filter(|s| s.held);
    let count = if stated {
        held.count()
    } else {
        let mut fps: Vec<_> = held.filter_map(|s| s.fingerprint).collect();
        fps.sort_by_key(|f| f.0);
        fps.dedup();
        fps.len()
    };
    count.min(m)
}

/// Whether the keys held make the signatures the wallet needs.
pub(crate) fn can_sign(w: &WalletView, keys: &Keys) -> bool {
    let (m, stated) = crate::needed(w);
    held_toward_quorum(&slots(w, keys), m, stated) >= m
}

/// The loaded keys no loaded wallet uses (`main`'s `lonely_keys`).
pub(crate) fn lonely(view: &View<'_>) -> Vec<Fingerprint> {
    let keys = view.session.keys();
    let wallets = view.session.wallets();
    let used = |fp| {
        let has = |w: &WalletView| found(&slots(w, keys), fp) != Found::None;
        wallets.iter().any(has)
    };
    keys.all()
        .map(|k| k.fingerprint)
        .filter(|fp| !used(*fp))
        .collect()
}

/// Whether an open vault holds a key the wallet lacks here.
pub(crate) fn vault_holds_missing(w: &WalletView, view: &View<'_>) -> bool {
    slots(w, view.session.keys())
        .iter()
        .filter(|slot| !slot.held)
        .filter_map(|slot| slot.fingerprint)
        .any(|fp| faraday_present::vault_keys::row_of(view, fp).is_some())
}

/// Whether a loaded wallet is short of keys that no open vault holds.
pub(crate) fn any_short(view: &View<'_>) -> bool {
    let session = view.session;
    session
        .wallets()
        .iter()
        .any(|w| !can_sign(w, session.keys()) && !vault_holds_missing(w, view))
}
