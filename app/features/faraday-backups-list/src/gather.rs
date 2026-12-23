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

/// The vaults, open and locked.
pub(crate) fn vaults(view: &View<'_>, visit: &Visit) -> Vaults {
    let owner = view.vaults;
    let remembered = owner.remembered();
    let session = view.session;
    let of_vaults = || {
        let all = session.outbox().iter().chain(session.inbox());
        all.filter(|f| f.kind == FileKind::Vault)
    };
    let ids: Vec<FileId> = of_vaults().map(|f| f.id).collect();
    let files: Vec<VaultFile> = of_vaults()
        .map(|f| {
            let sha = owner.file_sha(f.id);
            let known = |r: &Remembered<'_>| sha.is_some() && r.contents_file == sha;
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
            OpenVault {
                read: true,
                seeds: held.keys.clone(),
                wallets: held
                    .wallets
                    .iter()
                    .map(|w| (w.sum.clone(), w.id.clone()))
                    .collect(),
                source: ids.iter().position(|id| id == source),
            }
        })
        .collect();
    let file_of = |r: &Remembered<'_>| {
        let of = |is: &dyn Fn(&[u8; 32]) -> bool| {
            let mut all = files.iter().zip(&ids);
            all.find(|(f, _)| f.open.is_none() && f.sha.as_ref().is_some_and(is))
                .map(|(_, id)| *id)
        };
        of(&|d| r.contents_file == Some(*d)).or_else(|| of(&|d| r.copies.contains(d)))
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
    Summary {
        name: r.name.clone(),
        seeds: r.contents.keys.clone(),
        wallets: r
            .contents
            .wallets
            .iter()
            .map(|w| (w.name.clone(), w.shape.clone()))
            .collect(),
        sums: of(|w| &w.sum),
        wallet_ids: of(|w| &w.id),
        contents_file: r.contents_file,
        plan_ids: r.contents.plans.clone(),
        file,
    }
}
