//! What each key of a wallet of several keys is known by (`main`'s `wallet/keycheck.rs` and
//! `wallet/confirm.rs`): a loaded key gives it, the person ticked it as compared with its own
//! device, or nothing vouches for it. Worked out when the wallet comes and when a key is loaded or
//! removed, never while drawing; the person's ticks are kept apart from what the keys give so that
//! both survive.
//!
//! A row holds typed values (a fingerprint, a path, a key); `present` words them. Nothing here is
//! secret: the loaded keys give public keys only, through `faraday-keys`.

use faraday_bip::bitcoin::bip32::{ChildNumber, DerivationPath, Xpub};
use faraday_bip::keys::Fingerprint;
use faraday_bip::policy::{PolicyKey, WalletPolicy};
use faraday_crypto::work::Compute;
use faraday_keys::Keys;

/// What vouches for one key of a wallet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum KeyCheck {
    /// A loaded key gives this extended key at its path.
    Yours,
    /// The person ticked it.
    Checked,
    /// Nothing vouches for it.
    Unchecked,
    /// Under a loaded key's fingerprint and not that key's.
    Wrong,
}

/// What a cosigner's row says of the keys loaded here and of the person.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Mark {
    /// A loaded key's extended key at the path; `single` at a single-key account's path.
    Yours { single: bool },
    /// The person ticked it as compared with its own device.
    Checked,
    /// Nothing vouches for it.
    Unchecked,
    /// The fingerprint is a loaded key's, the key at the path is not.
    Wrong {
        fingerprint: Fingerprint,
        path: DerivationPath,
    },
}

impl Mark {
    /// The state this mark shows.
    pub(crate) fn state(&self) -> KeyCheck {
        match self {
            Mark::Yours { .. } => KeyCheck::Yours,
            Mark::Checked => KeyCheck::Checked,
            Mark::Unchecked => KeyCheck::Unchecked,
            Mark::Wrong { .. } => KeyCheck::Wrong,
        }
    }
}

/// One cosigner's row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct KeyRow {
    /// The key's place in the wallet, from 1.
    pub(crate) number: usize,
    pub(crate) fingerprint: Option<Fingerprint>,
    pub(crate) path: Option<DerivationPath>,
    pub(crate) xpub: Xpub,
    pub(crate) mark: Mark,
}

impl KeyRow {
    /// A `Yours` key whose backup is not done (`held`: the fingerprints of the keys held for
    /// their backup) signs once it is.
    pub(crate) fn waits(&self, held: &[Fingerprint]) -> bool {
        matches!(self.mark, Mark::Yours { .. })
            && self.fingerprint.is_some_and(|f| held.contains(&f))
    }
}

/// What loaded keys gave at origin paths, worked out already: by the fingerprint of the key and the
/// path, so that no derivation is made twice.
type Gives = Vec<(Fingerprint, DerivationPath, Option<Xpub>)>;

/// Whether `path` is a single-key account's: three steps, the first hardened 44, 49, 84 or 86.
fn path_is_single_account(path: &DerivationPath) -> bool {
    let steps: Vec<&ChildNumber> = path.into_iter().collect();
    steps.len() == 3
        && matches!(
            steps[0],
            ChildNumber::Hardened {
                index: 44 | 49 | 84 | 86
            }
        )
}

/// Costs a key derivation where a loaded key is the cosigner's and `memo` does not have what it
/// gives: whether a key loaded here is this cosigner. A key is Yours only if its public key and
/// chain code equal the loaded key's at that path; Unchecked if the fingerprint is not loaded;
/// Wrong otherwise.
fn mark_of(
    keys: &Keys,
    c: &Compute,
    memo: &mut Gives,
    cosigner: &Xpub,
    fingerprint: Fingerprint,
    path: &DerivationPath,
) -> Mark {
    let Some(i) = keys.position(fingerprint) else {
        return Mark::Unchecked;
    };
    let gives = match memo.iter().find(|(f, p, _)| *f == fingerprint && p == path) {
        Some((_, _, x)) => *x,
        None => {
            let x = keys.xpub_at(c, i, path);
            memo.push((fingerprint, path.clone(), x));
            x
        }
    };
    match gives {
        Some(x) if x.public_key == cosigner.public_key && x.chain_code == cosigner.chain_code => {
            Mark::Yours {
                single: path_is_single_account(path),
            }
        }
        _ => Mark::Wrong {
            fingerprint,
            path: path.clone(),
        },
    }
}

/// Costs what [`mark_of`] costs: the row of key `i` of a policy, its mark what the loaded keys
/// give, or unchecked.
fn key_row(keys: &Keys, c: &Compute, memo: &mut Gives, i: usize, k: &PolicyKey) -> KeyRow {
    let fingerprint = k.fingerprint();
    let path = k.path();
    let mark = match (fingerprint, path) {
        (Some(fp), Some(path)) => mark_of(keys, c, memo, k.xpub(), fp, path),
        _ => Mark::Unchecked,
    };
    KeyRow {
        number: i + 1,
        fingerprint,
        path: path.cloned(),
        xpub: *k.xpub(),
        mark,
    }
}

/// Costs what [`key_row`] costs for each key of `policy`.
pub(crate) fn key_rows(keys: &Keys, c: &Compute, policy: &WalletPolicy) -> Vec<KeyRow> {
    let mut memo = Gives::new();
    policy
        .keys()
        .iter()
        .enumerate()
        .map(|(i, k)| key_row(keys, c, &mut memo, i, k))
        .collect()
}

/// A lookup: whether every key of `policy` has an origin (its fingerprint and its path) and the
/// fingerprint is a loaded key's. Run after the session found no key under a loaded fingerprint
/// that is not what that key gives at its path, every key is then a loaded key's own at its path:
/// nothing in the wallet came in from outside.
pub fn all_keys_loaded(keys: &Keys, policy: &WalletPolicy) -> bool {
    policy.keys().iter().all(|k| {
        k.fingerprint()
            .is_some_and(|fp| keys.position(fp).is_some())
    })
}

/// What the line under a wallet's keys says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Count {
    /// No line: a wallet of one key, or no key unchecked and one wrong.
    NoLine,
    /// Green: no key is unchecked and none is wrong.
    All,
    /// This many keys are not checked.
    Unchecked(usize),
}

/// The count line of `rows`: none under two keys; "all" only with no unchecked key and no wrong
/// one.
pub(crate) fn count_of(rows: &[KeyRow]) -> Count {
    if rows.len() < 2 {
        return Count::NoLine;
    }
    let unchecked = rows.iter().filter(|k| k.mark == Mark::Unchecked).count();
    let wrong = rows.iter().any(|k| matches!(k.mark, Mark::Wrong { .. }));
    match unchecked {
        0 if wrong => Count::NoLine,
        0 => Count::All,
        n => Count::Unchecked(n),
    }
}

/// A wallet's key states and the rows that show them.
#[derive(Clone, Debug, Default)]
pub(crate) struct KeyChecks {
    /// The rows with what the loaded keys give.
    given: Vec<KeyRow>,
    /// The person's ticks, one per key.
    ticks: Vec<bool>,
    /// The rows as they show, the ticks applied.
    shown: Vec<KeyRow>,
    /// The state of each key.
    states: Vec<KeyCheck>,
}

impl KeyChecks {
    /// Costs a key derivation per key under a loaded fingerprint: the states of `policy`'s keys,
    /// none for a wallet of one key (it has no key checks).
    pub(crate) fn of(keys: &Keys, c: &Compute, policy: &WalletPolicy) -> KeyChecks {
        let mut k = KeyChecks::default();
        if policy.keys().len() > 1 {
            k.ticks = vec![false; policy.keys().len()];
            k.given = key_rows(keys, c, policy);
            k.apply();
        }
        k
    }

    /// Costs a key derivation per key under a fingerprint in `new`: what the loaded keys give
    /// worked out again after keys were loaded (`new`) or removed (not in `now`), the person's
    /// ticks kept.
    pub(crate) fn update(
        &mut self,
        keys: &Keys,
        c: &Compute,
        policy: &WalletPolicy,
        (now, new): (&[Fingerprint], &[Fingerprint]),
    ) {
        if self.ticks.len() != policy.keys().len() {
            return;
        }
        let mut memo = Gives::new();
        for (i, k) in policy.keys().iter().enumerate() {
            let Some(fp) = k.fingerprint() else { continue };
            if new.contains(&fp) {
                self.given[i] = key_row(keys, c, &mut memo, i, k);
            } else if !now.contains(&fp) {
                let row = &mut self.given[i];
                if matches!(row.mark, Mark::Yours { .. } | Mark::Wrong { .. }) {
                    row.mark = Mark::Unchecked;
                }
            }
        }
        self.apply();
    }

    fn apply(&mut self) {
        self.shown = self.given.clone();
        for (row, tick) in self.shown.iter_mut().zip(&self.ticks) {
            if *tick && row.mark == Mark::Unchecked {
                row.mark = Mark::Checked;
            }
        }
        self.states = self.shown.iter().map(|r| r.mark.state()).collect();
    }

    pub(crate) fn rows(&self) -> &[KeyRow] {
        &self.shown
    }

    pub(crate) fn ticks(&self) -> &[bool] {
        &self.ticks
    }

    /// Merges the ticks a sheet took (`ticks`, one per key of `from`, the policy the sheet asked
    /// about) into the person's ticks of `policy`, the policy of the wallet that was added or was
    /// already loaded. A key is matched by itself (fingerprint, path and extended key all equal),
    /// never by its place, since the same wallet can list its keys in another order; a tick the
    /// wallet has stays, and a key of `from` that no key of `policy` equals ticks nothing.
    pub(crate) fn merge_ticks(
        &mut self,
        policy: &WalletPolicy,
        from: &WalletPolicy,
        ticks: &[bool],
    ) {
        if self.ticks.len() != policy.keys().len() || from.keys().len() != ticks.len() {
            return;
        }
        for (key, _) in from.keys().iter().zip(ticks).filter(|(_, t)| **t) {
            for (mine, tick) in policy.keys().iter().zip(self.ticks.iter_mut()) {
                if mine == key {
                    *tick = true;
                }
            }
        }
        self.apply();
    }

    /// Toggles the tick of key `i` where the person's tick decides it (the key is unchecked or
    /// checked by them: never a key a loaded key gives, never a wrong one); whether it did.
    pub(crate) fn tick(&mut self, i: usize) -> bool {
        if matches!(
            self.states.get(i),
            Some(KeyCheck::Unchecked | KeyCheck::Checked)
        ) && let Some(t) = self.ticks.get_mut(i)
        {
            *t = !*t;
            self.apply();
            return true;
        }
        false
    }

    /// How many keys are not checked: what the caution over the receive addresses counts, none
    /// showing while none is.
    pub(crate) fn unchecked(&self) -> usize {
        self.states
            .iter()
            .filter(|s| **s == KeyCheck::Unchecked)
            .count()
    }

    /// The line under the keys.
    pub(crate) fn count(&self) -> Count {
        count_of(&self.shown)
    }
}
