//! What the rules read of the vaults ([`crate::facts::Vaults`]), gathered from what the vault owner
//! read of them: the open vaults, the vault files of Files and the vaults remembered. Lookups
//! only: the page is drawn from this.

use faraday_kernel::session::FileKind;
use faraday_kernel::vaults::{Currency, Remembered};
use faraday_kernel::{FileId, View};
use faraday_text::Text;

use crate::facts::{OpenVault, Receipt, Summary, VaultFile, Vaults};

/// What the last stick visit left, which the parent gives: its receipt, and where each vault file
/// of Files stands against what was written.
#[derive(Default)]
pub struct Visit {
    /// The receipt of the last write.
    pub receipt: Option<Receipt>,
    /// Each vault file of Files and where it stands.
    pub files: Vec<(FileId, Currency)>,
}

/// The master id of each seed the session holds, by fingerprint.
pub(crate) fn session_keys(view: &View<'_>) -> Vec<([u8; 4], [u8; 32])> {
    let keys = view.session.keys().all();
    keys.map(|k| (k.fingerprint.0, k.id.0)).collect()
}

/// The vaults, open and locked, `keys` the session's seeds.
pub(crate) fn vaults(view: &View<'_>, visit: &Visit, keys: &[([u8; 4], [u8; 32])]) -> Vaults {
    let owner = view.vaults;
    let remembered = owner.remembered();
    let session = view.session;
    let files: Vec<VaultFile> = session
        .outbox()
        .iter()
        .chain(session.inbox())
        .filter(|f| f.kind == FileKind::Vault)
        .map(|f| {
            let sha = owner.file_sha(f.id);
            let known = |r: &Remembered<'_>| sha.is_some_and(|d| r.copies.contains(&d));
            let mut stands = visit.files.iter();
            VaultFile {
                name: f.name.clone(),
                open: owner.open_at(f.id),
                sha,
                summarised: remembered.iter().any(known),
                currency: stands.find(|(id, _)| *id == f.id).map(|(_, c)| c.clone()),
            }
        })
        .collect();
    let open = owner
        .open_sources()
        .iter()
        .map(|source| {
            let held = owner
                .opened_from(*source)
                .and_then(|v| owner.contents_of(v));
            let Some(held) = held else {
                return OpenVault::default();
            };
            // A seed of the vault is the session's own only by all 32 bytes of its id.
            let same = |fp: &[u8; 4], id: &Option<[u8; 32]>| {
                id.is_some_and(|id| keys.contains(&(*fp, id)))
            };
            OpenVault {
                keys: held
                    .keys
                    .iter()
                    .flatten()
                    .filter(|k| same(&k.fingerprint, &k.id))
                    .map(|k| k.fingerprint)
                    .collect(),
                wallets: held
                    .wallets
                    .iter()
                    .map(|w| (w.sum.clone(), w.id.clone()))
                    .collect(),
            }
        })
        .collect();
    let file_of = |r: &Remembered<'_>| {
        let mut all = session.outbox().iter().chain(session.inbox());
        all.find(|f| {
            f.kind == FileKind::Vault
                && owner.open_at(f.id).is_none()
                && owner.file_sha(f.id).is_some_and(|d| r.copies.contains(&d))
        })
        .map(|f| f.id)
    };
    let summaries = remembered.iter().map(|r| summary(r, file_of(r))).collect();
    Vaults {
        open,
        files,
        summaries,
    }
}

/// What is remembered of a locked vault, as the rules read it.
fn summary(r: &Remembered<'_>, file: Option<FileId>) -> Summary {
    let of = |f: fn(&faraday_kernel::vaults::KnownWallet) -> &Text| {
        r.contents.wallets.iter().map(|w| f(w).clone()).collect()
    };
    let keys = r.contents.keys.as_deref().unwrap_or_default();
    Summary {
        name: r.name.clone(),
        keys: keys.iter().map(|k| k.fingerprint).collect(),
        ids: keys.iter().map(|k| k.id).collect(),
        wallets: r
            .contents
            .wallets
            .iter()
            .map(|w| (w.name.clone(), w.shape.clone()))
            .collect(),
        sums: of(|w| &w.sum),
        wallet_ids: of(|w| &w.id),
        copies: r.copies.to_vec(),
        plan_ids: r.contents.plans.clone(),
        keys_unread: r.contents.keys.is_none(),
        file,
    }
}
