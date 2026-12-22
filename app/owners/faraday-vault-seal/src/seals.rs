//! The `seals` lines of a backup plan (`docs/VAULT.md` §11, `main`'s `vault/seals.rs`): a plan
//! kept in a vault records how many times each other vault of its wallet was sealed, as this
//! session last saw it, so that an older copy of one is known after a power-off. The store is the
//! vault composite's, so these are plain functions that take it.

use faraday_bip::policy::WalletPolicy;
use faraday_crypto::work::Compute;
use faraday_kernel::Public;
use faraday_keys::vault::{OpenVaults, VaultId};
use faraday_plan::text::{SealLine, seals_in, with_seals};
use faraday_text::Text;
use faraday_vault::records::{field, kind};

/// What the session knows of a vault, open or locked: the highest seal count seen of it, the
/// SHA-256 of its file at that count, and its wallets.
#[derive(Public, PartialEq, Eq)]
pub struct Seen {
    /// The vault's identifier: the root group's UUID in hex.
    pub id: [u8; 32],
    /// The highest seal count seen.
    pub count: u64,
    /// The SHA-256 of the file at that count.
    pub digest: [u8; 32],
    /// The ids, in hex, of the wallets it holds or keeps a plan of.
    pub wallets: Vec<Text>,
}

/// Costs a parse per wallet and plan record. The ids, in hex, of the wallets open vault `id`
/// holds or keeps a plan of.
pub fn wallets_of(store: &OpenVaults, c: &Compute, id: VaultId) -> Vec<Text> {
    let records = store.records(id);
    let held = records
        .of(kind::WALLET)
        .filter_map(|(_, r)| WalletPolicy::parse_any(c, r.public_text(field::WALLET)?).ok())
        .map(|p| p.id().to_hex());
    let planned = crate::plan::kept(store, c, id)
        .into_iter()
        .map(|(_, _, d)| d.policy.id().to_hex());
    let mut out: Vec<Text> = held.chain(planned).collect();
    out.sort_unstable_by(|a, b| a.as_str().cmp(b.as_str()));
    out.dedup();
    out
}

/// The `seals` lines of every plan open vault `id` keeps.
pub fn lines_in(store: &OpenVaults, id: VaultId) -> Vec<SealLine> {
    store
        .records(id)
        .of(kind::PLAN)
        .filter_map(|(_, r)| r.public_text(field::PLAN_ANSWERS))
        .flat_map(seals_in)
        .collect()
}

/// The lines a plan of wallet `wallet` (its id in hex) kept in the vault `own` holds, from those
/// it held: one for each other vault that holds the wallet or keeps its plan. A line is replaced
/// only by a higher count, or the same count seen this session; one of a vault not seen this
/// session stays. The plan's own vault has none: it would roll back with it.
pub(crate) fn merged(
    mut lines: Vec<SealLine>,
    own: &[u8; 32],
    wallet: &str,
    seen: &[Seen],
) -> Vec<SealLine> {
    for s in seen {
        if &s.id == own || s.count == 0 || !s.wallets.iter().any(|w| w.as_str() == wallet) {
            continue;
        }
        let new = SealLine {
            id: s.id,
            count: s.count,
            digest: s.digest,
        };
        match lines.iter_mut().find(|l| l.same_vault(&new)) {
            Some(l) if new.count >= l.count => *l = new,
            Some(_) => {}
            None => lines.push(new),
        }
    }
    lines
}

/// Costs a parse per plan record. Open vault `id`'s plans given the lines of the other vaults of
/// their wallets `seen` this session (`main`'s `seals_write`). Whether any changed, which the
/// caller counts as a change of the vault. Nothing is written into a read-only vault or one being
/// sealed.
pub fn write(store: &mut OpenVaults, c: &Compute, id: VaultId, seen: &[Seen]) -> bool {
    let Some(own) = store.vault_id(id) else {
        return false;
    };
    if store.read_only(id).is_some() || store.is_locked(id) {
        return false;
    }
    let edits: Vec<(usize, Text)> = crate::plan::kept(store, c, id)
        .into_iter()
        .filter_map(|(at, r, d)| {
            let old = r.public_text(field::PLAN_ANSWERS)?;
            let kept = seals_in(old);
            let lines = merged(kept.clone(), &own, &d.policy.id().to_hex(), seen);
            (lines != kept).then(|| (at, with_seals(old, &lines)))
        })
        .collect();
    let mut changed = false;
    for (at, text) in &edits {
        changed |= store.set_public(id, *at, field::PLAN_ANSWERS, text.as_bytes());
    }
    changed
}
