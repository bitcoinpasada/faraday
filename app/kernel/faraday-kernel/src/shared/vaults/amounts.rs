//! The signed amounts (03 §7.7): what each transaction signed here stated for its inputs, so that
//! the same transaction stating other amounts is refused (`main`'s `memory::MemoryArea`).

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use faraday_bip::bitcoin::consensus::serialize;
use faraday_bip::bitcoin::hashes::{Hash, sha256};
use faraday_keys::vault::VaultId;

use super::Before;
use crate::lock::{AtLock, CarryValue, Holds};
use crate::message::Public;

/// The most transactions the memory holds waiting for a seal (`main`'s `MAX`).
pub const AMOUNTS_CAP: usize = 1000;

/// One signed transaction: the SHA-256 of its unsigned form and the amount each input stated, in
/// satoshis. Not secret.
#[derive(Public, CarryValue, PartialEq, Eq)]
pub struct SignedAmounts {
    /// The transaction's hash.
    pub tx: [u8; 32],
    /// The amounts of its inputs.
    pub amounts: Vec<u64>,
}

impl SignedAmounts {
    /// Costs a txid per input with a previous transaction. What a PSBT states: the SHA-256 of its
    /// unsigned transaction and the amount each input states, as the PSBT's own checks read them
    /// (`main`'s `memory::stated`). None when any input states no amount: nothing is then
    /// noted, and `Sign` asks `Amounts::knows` of the hash instead. The one rule the session's `Sign` and Spend's note both use.
    #[must_use]
    pub fn stated(psbt: &faraday_psbt::Psbt) -> Option<Self> {
        let inner = psbt.inner();
        let tx = Self::hash_of(psbt);
        let amounts = faraday_psbt::verify::spent_outputs(inner)
            .into_iter()
            .map(|out| out.map(|o| o.value.to_sat()))
            .collect::<Option<Vec<u64>>>()?;
        Some(Self { tx, amounts })
    }

    /// The SHA-256 of a PSBT's unsigned transaction, the key the signed amounts are kept by.
    #[must_use]
    pub fn hash_of(psbt: &faraday_psbt::Psbt) -> [u8; 32] {
        sha256::Hash::hash(&serialize(&psbt.inner().unsigned_tx)).to_byte_array()
    }
}

/// Every amounts list a transaction was signed with, by transaction.
type Index = BTreeMap<[u8; 32], Vec<Vec<u64>>>;

fn add(index: &mut Index, e: &SignedAmounts) {
    let lists = index.entry(e.tx).or_default();
    if !lists.contains(&e.amounts) {
        lists.push(e.amounts.clone());
    }
}

/// What a signing compares against: what each open vault held when it was read, and what was
/// noted here since (03 §7.7). Not secret. Its fields are private and the vault owner alone
/// changes it (A40); a clone shares its maps.
#[derive(Clone)]
pub struct Amounts {
    /// The setting, as the owner last read it: it decides only what a seal writes (`write_into`,
    /// `lacks`); what is compared and noted never reads it. On from the start, as `main`'s was.
    on: bool,
    /// What each open vault holds. A vault's `None` is a test's (`of_entries`).
    held: Vec<(Option<VaultId>, Arc<Index>)>,
    /// Noted here and not yet in a vault, the oldest first.
    pending: Arc<Vec<SignedAmounts>>,
    /// Goes up when the memory changes.
    generation: u64,
}

impl Amounts {
    /// Costs a map lookup per open vault. Where `tx` was signed with amounts other than
    /// `amounts` (an open vault's record is named before one noted here), whatever the setting.
    #[must_use]
    pub fn refused(&self, tx: &[u8; 32], amounts: &[u64]) -> Option<Before> {
        let other = |i: &Index| {
            i.get(tx)
                .is_some_and(|lists| lists.iter().any(|a| a.as_slice() != amounts))
        };
        self.held
            .iter()
            .find(|(_, h)| other(h))
            .map(|(v, _)| v.map_or(Before::Here, Before::Vault))
            .or_else(|| {
                self.pending
                    .iter()
                    .any(|e| e.tx == *tx && e.amounts.as_slice() != amounts)
                    .then_some(Before::Here)
            })
    }

    /// Costs a map lookup per open vault. Whether `tx` was signed before, in an open vault's record
    /// or noted here: what `Sign` asks when a PSBT states no amount for some input, which it
    /// refuses for a transaction known (03 §7.4).
    #[must_use]
    pub fn knows(&self, tx: &[u8; 32]) -> bool {
        self.held.iter().any(|(_, h)| h.contains_key(tx))
            || self.pending.iter().any(|e| e.tx == *tx)
    }

    /// Costs a map lookup per open vault. The amounts `tx` was signed with, and where, an open
    /// vault's record named before one noted here.
    #[must_use]
    pub fn signed(&self, tx: &[u8; 32]) -> Option<(Vec<u64>, Before)> {
        self.held
            .iter()
            .find_map(|(v, h)| {
                let a = h.get(tx)?.first()?;
                Some((a.clone(), v.map_or(Before::Here, Before::Vault)))
            })
            .or_else(|| {
                self.pending
                    .iter()
                    .find(|e| e.tx == *tx)
                    .map(|e| (e.amounts.clone(), Before::Here))
            })
    }

    /// How many transactions are remembered: those the open vaults hold and those waiting, each
    /// once.
    #[must_use]
    pub fn remembered(&self) -> usize {
        let mut seen = BTreeSet::new();
        for h in self.held.iter().map(|(_, h)| h) {
            seen.extend(h.keys().copied());
        }
        seen.extend(self.pending.iter().map(|e| e.tx));
        seen.len()
    }

    /// Goes up whenever the memory changes.
    #[must_use]
    pub fn generation(&self) -> u64 {
        self.generation
    }

    /// The transactions noted here and not yet in a vault, for the seal.
    #[must_use]
    pub fn pending(&self) -> &[SignedAmounts] {
        &self.pending
    }

    /// The setting as last set.
    #[must_use]
    pub fn is_on(&self) -> bool {
        self.on
    }

    /// Takes in what open vault `id` holds, in place of what it was read to hold before.
    pub fn read_vault(&mut self, id: VaultId, entries: &[SignedAmounts]) {
        let mut index = Index::new();
        for e in entries {
            add(&mut index, e);
        }
        self.held.retain(|(v, _)| *v != Some(id));
        self.held.push((Some(id), Arc::new(index)));
        self.generation += 1;
    }

    /// Adds `tx` with the amounts its inputs stated unless it is waiting already (the first stay);
    /// whether it was added. Past [`AMOUNTS_CAP`] the oldest goes.
    pub fn note(&mut self, tx: [u8; 32], amounts: &[u64]) -> bool {
        if amounts.is_empty() || self.pending.iter().any(|e| e.tx == tx) {
            return false;
        }
        let pending = Arc::make_mut(&mut self.pending);
        pending.push(SignedAmounts {
            tx,
            amounts: amounts.to_vec(),
        });
        if pending.len() > AMOUNTS_CAP {
            pending.remove(0);
        }
        self.generation += 1;
        true
    }

    /// `open` are the vaults open now: what was read from any other leaves. What waits stays until
    /// a lock. Whether anything went.
    pub fn keep_open(&mut self, open: &[VaultId]) -> bool {
        let before = self.held.len();
        self.held
            .retain(|(v, _)| v.is_some_and(|v| open.contains(&v)));
        let changed = self.held.len() != before;
        if changed {
            self.generation += 1;
        }
        changed
    }

    /// What waited at a lock, taken in at the next start: `main`'s carried memory. Only the
    /// vault owner's `start` calls it, on an empty `Amounts`.
    pub fn restore(&mut self, waiting: Vec<SignedAmounts>) {
        let mut pending = Vec::new();
        for e in waiting {
            if !e.amounts.is_empty() && !pending.iter().any(|p: &SignedAmounts| p.tx == e.tx) {
                pending.push(e);
            }
        }
        let over = pending.len().saturating_sub(AMOUNTS_CAP);
        pending.drain(..over);
        self.pending = Arc::new(pending);
        self.generation += 1;
    }

    /// The setting, as the owner reads it. Whether it changed.
    pub fn set_on(&mut self, on: bool) -> bool {
        if self.on == on {
            return false;
        }
        self.on = on;
        self.generation += 1;
        true
    }

    /// One open vault holding `entries`, for a feature's tests.
    #[cfg(any(test, feature = "testkit"))]
    #[must_use]
    pub fn of_entries(entries: &[SignedAmounts]) -> Amounts {
        let mut index = Index::new();
        for e in entries {
            add(&mut index, e);
        }
        Amounts {
            on: true,
            held: vec![(None, Arc::new(index))],
            ..Amounts::default()
        }
    }
}

impl Default for Amounts {
    fn default() -> Self {
        Amounts {
            on: true,
            held: Vec::new(),
            pending: Arc::default(),
            generation: 0,
        }
    }
}

impl AtLock for Amounts {
    // No passphrase field.
    fn stick_arrived(&mut self) {}

    /// What waits is carried across a lock, so it holds nothing a lock would lose; an open vault's
    /// records are the vault's.
    fn holds(&self) -> Holds {
        Holds {
            session: !self.held.is_empty(),
            ..Holds::NONE
        }
    }

    fn hide(&mut self) {}

    /// Empty: not secret, and `pending` is carried by its entry before this (03 §7.7).
    fn at_lock(&mut self) {
        *self = Amounts::default();
    }
}
