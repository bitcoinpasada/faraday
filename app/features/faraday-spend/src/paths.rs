//! The ways a wallet with several spends can be taken, read against one transaction (`main`'s
//! `wallet::paths` and `PathView`): the keys each way needs, the waits it holds, and whether the
//! transaction's inputs have aged enough for them (WALLETS §4, the Path step). Facts only;
//! `present` words them.

use faraday_bip::keys::Fingerprint;
use faraday_bip::policy::WalletPolicy;
use faraday_bip::spend::Lock;
use faraday_kernel::Public;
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

/// Why a transaction cannot take a way yet.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum NotAged {
    /// A relative wait (`older`) the inputs' sequences, or the transaction's version, do not
    /// meet (BIP 68, BIP 112).
    Sequence,
    /// An absolute wait (`after`) the transaction's locktime does not meet (BIP 65).
    Locktime,
}

/// What one way of a wallet with several needs, and whether this transaction can take it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PathView {
    /// The keys the way needs.
    pub keys: Vec<PathKey>,
    /// Its waits.
    pub locks: Vec<Lock>,
    /// Why the transaction cannot take the way yet; none where every wait is met. A hash's
    /// preimage is no wait and is not judged here.
    pub not_aged: Option<NotAged>,
}

impl PathView {
    /// Whether the transaction's inputs have aged enough for every wait of the way.
    #[must_use]
    pub fn aged(&self) -> bool {
        self.not_aged.is_none()
    }

    /// How many seeds the way needs: one per fingerprint, once each; none where a key states no
    /// fingerprint or the way needs a preimage, which no seed gives.
    #[must_use]
    pub fn seeds(&self) -> Option<usize> {
        if self.locks.contains(&Lock::Preimage) {
            return None;
        }
        let mut fps: Vec<Fingerprint> = Vec::new();
        for k in &self.keys {
            let fp = k.fingerprint?;
            if !fps.contains(&fp) {
                fps.push(fp);
            }
        }
        (!fps.is_empty()).then_some(fps.len())
    }
}

/// Whether every input of `tx` meets the relative wait `lock` (BIP 112's `CheckSequence`): the
/// transaction is version 2 or later, and each input's sequence has the disable bit clear, counts
/// in the wait's unit (bit 22 set for 512-second intervals) and reaches it in its low 16 bits.
fn sequence_meets(tx: &faraday_bip::bitcoin::Transaction, lock: Lock) -> bool {
    let (want, in_time) = match lock {
        Lock::Blocks(n) => (n, false),
        Lock::Intervals(n) => (n, true),
        _ => return true,
    };
    tx.version.0 >= 2
        && !tx.input.is_empty()
        && tx.input.iter().all(|i| {
            let s = i.sequence.0;
            s & (1 << 31) == 0 && (s & (1 << 22) != 0) == in_time && s & 0xffff >= want
        })
}

/// Whether `tx` meets the absolute wait `lock` (BIP 65's `CheckLockTime`): its locktime is of the
/// wait's kind (a height below 500 000 000, a time at or above it) and reaches it, and no input's
/// sequence is final, which would turn the locktime off.
fn locktime_meets(tx: &faraday_bip::bitcoin::Transaction, lock: Lock) -> bool {
    const THRESHOLD: u32 = 500_000_000;
    let locktime = tx.lock_time.to_consensus_u32();
    let kind_and_value = match lock {
        Lock::Height(n) => locktime < THRESHOLD && locktime >= n,
        Lock::Time(n) => locktime >= THRESHOLD && locktime >= n,
        _ => return true,
    };
    kind_and_value && !tx.input.is_empty() && tx.input.iter().all(|i| i.sequence.0 != 0xffff_ffff)
}

/// Costs what `spend_paths` costs and a look at each input per wait. Every way of `policy`, read
/// against every input of `psbt` and its version and locktime: a wait is met only where each
/// input meets it, never guessed from the first.
#[must_use]
pub(crate) fn paths(held: &Held<'_>, policy: &WalletPolicy, psbt: &Psbt) -> Vec<PathView> {
    let tx = psbt.unsigned_tx();
    let keys = policy.keys();
    policy
        .spend_paths()
        .iter()
        .map(|p| {
            let not_aged = if p.locks.iter().any(|&l| !sequence_meets(tx, l)) {
                Some(NotAged::Sequence)
            } else if p.locks.iter().any(|&l| !locktime_meets(tx, l)) {
                Some(NotAged::Locktime)
            } else {
                None
            };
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
                not_aged,
            }
        })
        .collect()
}
