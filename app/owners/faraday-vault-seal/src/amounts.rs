//! The signed-amount record's codec and its write at a seal (03 §7.7, `main`'s `docs/VAULT.md` §7,
//! record type 10, `faraday.signed.{tx}`): one record per transaction holding the amount each of
//! its inputs stated when it was signed here, in satoshis. Only the vault owner reads and writes
//! it (A40); the store is the vault composite's, so these are plain functions that take it, as
//! the nonce record's are, and the caller counts a vault changed where a function says it wrote.

use std::collections::HashSet;

use faraday_crypto::work::Compute;
use faraday_kernel::vaults::SignedAmounts;
use faraday_kernel::{CarryName, CarryValue, Public};
use faraday_keys::vault::{OpenVaults, VaultId};
use faraday_port::bytes::Bytes;
use faraday_vault::Record;
use faraday_vault::records::{field, kind};

use crate::nonces::make_room;

/// What waits for a seal, carried across a lock as `main`'s memory was (05 §7.4); `any_mode`, as the
/// amounts are public and a mode move must not let a coordinator get a second signature.
pub const WAITING: CarryName = CarryName::new("vault-seal.signed-amounts", false, true);

/// The transactions that wait for a seal at a lock, oldest first. Not secret.
#[derive(Public, Default, PartialEq, Eq)]
pub struct Waiting(pub Vec<SignedAmounts>);

impl CarryValue for Waiting {
    /// Per transaction: its hash (32 bytes), the number of amounts (four bytes) and each amount in
    /// eight bytes, little-endian.
    fn encode(&self) -> Bytes {
        let mut out = Vec::new();
        for e in &self.0 {
            out.extend_from_slice(&e.tx);
            out.extend_from_slice(&(e.amounts.len() as u32).to_le_bytes());
            for a in &e.amounts {
                out.extend_from_slice(&a.to_le_bytes());
            }
        }
        Bytes::new(out)
    }

    fn decode(mut bytes: &[u8]) -> Option<Self> {
        let mut all = Vec::new();
        while !bytes.is_empty() {
            let (tx, rest) = bytes.split_first_chunk::<32>()?;
            let (n, mut rest) = rest.split_first_chunk::<4>()?;
            let mut amounts = Vec::new();
            for _ in 0..u32::from_le_bytes(*n) {
                let (a, r) = rest.split_first_chunk::<8>()?;
                amounts.push(u64::from_le_bytes(*a));
                rest = r;
            }
            all.push(SignedAmounts { tx: *tx, amounts });
            bytes = rest;
        }
        Some(Waiting(all))
    }
}

/// The title a vault gives the custom value of transaction `tx`'s record: its key
/// `faraday.signed.<tx in hex>`, cut to the vault's 64 characters.
#[must_use]
pub fn title_of(tx: &[u8; 32]) -> String {
    let hex: String = tx.iter().map(|b| format!("{b:02x}")).collect();
    format!("faraday.signed.{hex}").chars().take(64).collect()
}

/// The vault's record of one signed transaction.
#[must_use]
pub fn record_of(e: &SignedAmounts) -> Record {
    let mut r = Record::new(kind::AMOUNTS).with(field::AMOUNTS_TX, &e.tx);
    for a in &e.amounts {
        r.push(field::AMOUNTS_INPUT, &a.to_le_bytes());
    }
    r
}

/// A signed transaction from a record's parts; `None` where the hash is not 32 bytes or an
/// amount is not 8.
fn entry_of(r: faraday_keys::vault::RecordView<'_>) -> Option<SignedAmounts> {
    let tx: [u8; 32] = r.public(field::AMOUNTS_TX)?.try_into().ok()?;
    let amounts = r
        .public_all(field::AMOUNTS_INPUT)
        .map(|b| <[u8; 8]>::try_from(b).ok().map(u64::from_le_bytes))
        .collect::<Option<Vec<u64>>>()?;
    Some(SignedAmounts { tx, amounts })
}

/// Costs a walk of the vault's records. The signed transactions open vault `id` holds; a record
/// that does not read is left out.
#[must_use]
pub fn read(store: &OpenVaults, id: VaultId) -> Vec<SignedAmounts> {
    store
        .records(id)
        .of(kind::AMOUNTS)
        .filter_map(|(_, r)| entry_of(r))
        .collect()
}

/// The records of `pending` the vault lacks, as new records; `None` where the vault cannot be
/// written. A transaction the vault has a record of by its hash, readable or not, is not put again,
/// and one whose value does not read under its very title is left as written.
fn puts(store: &OpenVaults, id: VaultId, pending: &[SignedAmounts]) -> Option<Vec<Record>> {
    if store.read_only(id).is_some() || store.is_locked(id) {
        return None;
    }
    let have: HashSet<[u8; 32]> = store
        .records(id)
        .of(kind::AMOUNTS)
        .filter_map(|(_, r)| r.public(field::AMOUNTS_TX).and_then(|t| t.try_into().ok()))
        .collect();
    let unreadable: HashSet<&str> = store
        .unreadable(id)
        .iter()
        .filter(|u| u.uuid.is_none())
        .map(|u| &*u.title)
        .collect();
    Some(
        pending
            .iter()
            .filter(|e| !have.contains(&e.tx) && !unreadable.contains(title_of(&e.tx).as_str()))
            .map(record_of)
            .collect(),
    )
}

/// Whether a seal would write something of `pending` into open vault `id`: what `lock_blocks` and
/// `seal_answers` count as a change (03 §7.7).
#[must_use]
pub fn lacks(store: &OpenVaults, id: VaultId, pending: &[SignedAmounts]) -> bool {
    puts(store, id, pending).is_some_and(|p| !p.is_empty())
}

/// Costs what [`lacks`] costs and what `nonces::make_room` costs. Puts into open vault `id` a
/// record for each transaction of `pending` it has none of, then makes room while the vault is past
/// its ceiling (nonce records first, then the oldest signed amounts). Whether the vault changed.
pub fn write(store: &mut OpenVaults, c: &Compute, id: VaultId, pending: &[SignedAmounts]) -> bool {
    let Some(new) = puts(store, id, pending).filter(|p| !p.is_empty()) else {
        return false;
    };
    for r in new {
        store.insert(id, r);
    }
    make_room(store, c, id);
    true
}
