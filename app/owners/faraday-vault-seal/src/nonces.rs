//! The nonce record's codec and its write at a seal (03 §7.5, `main`'s `docs/VAULT.md` §7, record
//! type 17, `faraday.nonces.{tx}`): one record per transaction holding the signatures its nonce
//! check found valid, each key, nonce and message of 32 bytes. Only the vault owner reads and
//! writes it (A37); the store is the vault composite's, so these are plain functions that take it,
//! as the plan's are, and the caller counts a vault changed where a function says it wrote
//! (`main`'s `memory/nonces.rs` and `vault/seal.rs` `seal_nonces`, `vault/area.rs` `add_memory`).

use std::collections::{BTreeSet, HashMap, HashSet};

use faraday_crypto::work::Compute;
use faraday_kernel::vaults::{NONCE_CAP, NonceEntry};
use faraday_keys::vault::{OpenVaults, VaultId};
use faraday_vault::Record;
use faraday_vault::records::{field, kind};

/// An entry of a vault's nonce record: key, nonce and message, 32 bytes each.
#[must_use]
pub fn from_bytes(b: &[u8]) -> Option<NonceEntry> {
    let b: &[u8; 96] = b.try_into().ok()?;
    Some(NonceEntry {
        key: b[..32].try_into().ok()?,
        r: b[32..64].try_into().ok()?,
        msg: b[64..].try_into().ok()?,
    })
}

/// The title a vault gives the custom value of transaction `tx`'s nonce record: its key
/// `faraday.nonces.<tx in hex>`, cut to the vault's 64 characters.
#[must_use]
pub fn title_of(tx: &[u8; 32]) -> String {
    let hex: String = tx.iter().map(|b| format!("{b:02x}")).collect();
    format!("faraday.nonces.{hex}").chars().take(64).collect()
}

/// Whether `title`, an unreadable custom value's, is the one [`title_of`] gives some transaction.
#[must_use]
pub fn is_record_title(title: &str) -> bool {
    title.len() == 64
        && title
            .strip_prefix("faraday.nonces.")
            .is_some_and(|h| h.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')))
}

/// The vault's nonce record of transaction `tx` holding `entries`.
#[must_use]
pub fn record_of(tx: &[u8; 32], entries: &[NonceEntry]) -> Record {
    let mut r = Record::new(kind::NONCES).with(field::NONCES_TX, tx);
    for e in entries {
        let mut b = [0u8; 96];
        b[..32].copy_from_slice(&e.key);
        b[32..64].copy_from_slice(&e.r);
        b[64..].copy_from_slice(&e.msg);
        r.push(field::NONCES_ENTRY, &b);
    }
    r
}

/// Costs a walk of the vault's records and unreadable values. The nonce entries open vault `id`
/// holds, and how many of its unreadable custom values are nonce records'. A vault whose custom
/// data is read-only or ambiguous (every value unreadable, no record read) holds no entries.
#[must_use]
pub fn read(store: &OpenVaults, id: VaultId) -> (Vec<NonceEntry>, usize) {
    let mut entries = Vec::new();
    for (_, r) in store.records(id).of(kind::NONCES) {
        entries.extend(r.public_all(field::NONCES_ENTRY).filter_map(from_bytes));
    }
    let unreadable = store
        .unreadable(id)
        .iter()
        .filter(|u| u.uuid.is_none() && is_record_title(&u.title))
        .count();
    (entries, unreadable)
}

/// What a seal would put into one vault: the transactions whose record is replaced and the
/// records that replace them.
struct Puts {
    replace: Vec<[u8; 32]>,
    new: Vec<Record>,
}

/// Costs one walk of the vault's nonce records and unreadable values and a set lookup for each
/// waiting entry. For each transaction of `pending` whose entries open vault `id` lacks, its
/// record becomes the union of the vault's own and the waiting entries, the newest. A value that
/// does not read under the transaction's very key is left as written, and the transaction is not
/// written to this vault. `None` where the vault cannot be written.
fn puts(store: &OpenVaults, id: VaultId, pending: &[([u8; 32], Vec<NonceEntry>)]) -> Option<Puts> {
    if store.read_only(id).is_some() || store.is_locked(id) {
        return None;
    }
    let mut held: HashMap<[u8; 32], (Vec<NonceEntry>, BTreeSet<NonceEntry>)> = HashMap::new();
    for (_, r) in store.records(id).of(kind::NONCES) {
        let Some(tx) = r
            .public(field::NONCES_TX)
            .and_then(|t| <[u8; 32]>::try_from(t).ok())
        else {
            continue;
        };
        let (list, set) = held.entry(tx).or_default();
        for e in r.public_all(field::NONCES_ENTRY).filter_map(from_bytes) {
            if set.insert(e) {
                list.push(e);
            }
        }
    }
    let unreadable: HashSet<&str> = store
        .unreadable(id)
        .iter()
        .filter(|u| u.uuid.is_none())
        .map(|u| &*u.title)
        .collect();
    let mut out = Puts {
        replace: Vec::new(),
        new: Vec::new(),
    };
    for (tx, waiting) in pending {
        if unreadable.contains(title_of(tx).as_str()) {
            continue;
        }
        let (mut list, mut set) = held.get(tx).cloned().unwrap_or_default();
        let mut added = false;
        for e in waiting {
            if set.insert(*e) {
                list.push(*e);
                added = true;
            }
        }
        if added {
            out.replace.push(*tx);
            out.new.push(record_of(tx, &list));
        }
    }
    Some(out)
}

/// Whether a seal would write something of `pending` into open vault `id`: what `lock_blocks` and
/// `seal_answers` count as a change (03 §7.5).
#[must_use]
pub fn lacks(store: &OpenVaults, id: VaultId, pending: &[([u8; 32], Vec<NonceEntry>)]) -> bool {
    puts(store, id, pending).is_some_and(|p| !p.new.is_empty())
}

/// Costs what [`lacks`] costs, a read of each record changed and, past the ceiling by the bound,
/// a document write for each pass. Writes what `pending` adds into open vault `id`: each record
/// put in place of the vault's own of that transaction, the oldest nonce records leaving while
/// the vault holds over [`NONCE_CAP`] entries (those put in by this call stay), and, only while
/// the vault is past its ceiling, for room: a nonce record before any signed amounts. Whether
/// the vault changed.
pub fn write(
    store: &mut OpenVaults,
    c: &Compute,
    id: VaultId,
    pending: &[([u8; 32], Vec<NonceEntry>)],
) -> bool {
    let Some(Puts { replace, new }) = puts(store, id, pending).filter(|p| !p.new.is_empty()) else {
        return false;
    };
    for tx in &replace {
        let at = store
            .records(id)
            .of(kind::NONCES)
            .find_map(|(k, r)| (r.public(field::NONCES_TX) == Some(&tx[..])).then_some(k));
        if let Some(k) = at {
            store.remove(id, k);
        }
    }
    for r in new {
        store.insert(id, r);
    }
    let entries = |s: &OpenVaults| {
        s.records(id)
            .of(kind::NONCES)
            .map(|(_, r)| r.public_all(field::NONCES_ENTRY).count())
            .sum::<usize>()
    };
    while entries(store) > NONCE_CAP {
        // Only older records go, oldest first; those put in by this call stay, so the vault may
        // remain over the cap until a later seal.
        let oldest = store
            .records(id)
            .of(kind::NONCES)
            .find(|(_, r)| {
                !r.public(field::NONCES_TX)
                    .is_some_and(|t| replace.iter().any(|p| &p[..] == t))
            })
            .map(|(k, _)| k);
        match oldest {
            Some(k) if store.remove(id, k) => {}
            _ => break,
        }
    }
    make_room(store, c, id);
    true
}

/// Costs one count of the vault's document for each pass, and a document write. Trimmed only on an
/// exact count past the ceiling, one count for each pass: a vault the seal refuses for another
/// reason, or that memory is too short to count, loses nothing here. While past it, a nonce record
/// leaves before any signed amounts, the oldest first (`docs/VAULT.md` §5).
pub(crate) fn make_room(store: &mut OpenVaults, c: &Compute, id: VaultId) {
    let limit = store.limit_of(id).unwrap_or(faraday_vault::file::CEILING);
    while store.read_only(id).is_none()
        && store
            .records(id)
            .counted(c)
            .is_some_and(|n| n != usize::MAX && n > limit)
    {
        let oldest = store
            .records(id)
            .iter()
            .find(|(_, r)| r.kind() == kind::NONCES)
            .or_else(|| {
                store
                    .records(id)
                    .iter()
                    .find(|(_, r)| r.kind() == kind::AMOUNTS)
            });
        match oldest.map(|(k, _)| k) {
            Some(k) if store.remove(id, k) => {}
            _ => break,
        }
    }
}
