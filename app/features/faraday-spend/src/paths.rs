//! The ways a wallet with several spends can be taken, read against one transaction (`main`'s
//! `wallet::paths` and `PathView`): the keys each way needs, the waits it holds, and whether the
//! transaction's first input satisfies its relative waits. Facts only; `present` words them.

use faraday_bip::keys::Fingerprint;
use faraday_bip::policy::WalletPolicy;
use faraday_bip::spend::Lock;
use faraday_psbt::Psbt;

use crate::held::Held;

/// One key a way needs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PathKey {
    /// Its place in the wallet's key list, from 1.
    pub slot: usize,
    /// The key's fingerprint, where it states one.
    pub fingerprint: Option<Fingerprint>,
    /// Whether the key is held here.
    pub here: bool,
}

/// What one way of a wallet with several needs, and whether this transaction can take it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PathView {
    /// The keys the way needs.
    pub keys: Vec<PathKey>,
    /// Its waits.
    pub locks: Vec<Lock>,
    /// Whether the first input's sequence allows every relative wait; absolute ones are not
    /// checked here.
    pub sequence_ok: bool,
}

/// Every way of `policy`, read against the first input of `psbt`.
#[must_use]
pub(crate) fn paths(held: &Held<'_>, policy: &WalletPolicy, psbt: &Psbt) -> Vec<PathView> {
    let sequence = psbt
        .unsigned_tx()
        .input
        .first()
        .map_or(0xffff_ffff, |i| i.sequence.0);
    // BIP-68: a relative wait is in force when bit 31 is clear; bit 22 chooses 512-second
    // intervals over blocks; the low 16 bits count.
    let relative = sequence & (1 << 31) == 0;
    let in_time = sequence & (1 << 22) != 0;
    let value = sequence & 0xffff;
    let keys = policy.keys();
    policy
        .spend_paths()
        .iter()
        .map(|p| {
            let mut sequence_ok = true;
            for lock in &p.locks {
                sequence_ok &= match lock {
                    Lock::Blocks(n) => relative && !in_time && value >= *n,
                    Lock::Intervals(n) => relative && in_time && value >= *n,
                    Lock::Height(_) | Lock::Time(_) | Lock::Preimage => true,
                };
            }
            PathView {
                keys: p
                    .keys
                    .iter()
                    .map(|&k| {
                        let fingerprint = keys.get(k).and_then(|key| key.fingerprint());
                        PathKey {
                            slot: k + 1,
                            fingerprint,
                            here: fingerprint.is_some_and(|fp| held.holds(fp)),
                        }
                    })
                    .collect(),
                locks: p.locks.clone(),
                sequence_ok,
            }
        })
        .collect()
}
