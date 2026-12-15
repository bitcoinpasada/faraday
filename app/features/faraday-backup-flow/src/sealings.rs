//! What each vault of the plan was sealed as (`main`'s `flow_sealed`): recorded from the vault
//! owner's account of a seal, at the start after a lock and when a vault is locked by itself, and
//! only for a vault that holds the key. A copy of a vault without the key is no backup of it.

use faraday_kernel::View;
use faraday_kernel::vaults::SealedCopy;
use faraday_keys::vault::VaultId;

use crate::make::record_in;
use crate::sticks::Sealed;
use crate::write::outbox_len;
use crate::{BackupFlow, Step};

/// A vault file a seal wrote to the Outbox, with its size.
pub(crate) struct SealedFile {
    copy: SealedCopy,
    len: usize,
}

impl SealedFile {
    fn of(copy: SealedCopy, view: &View<'_>) -> SealedFile {
        let len = usize::try_from(outbox_len(&copy.name, view)).unwrap_or(0);
        SealedFile { copy, len }
    }

    /// The vaults the lock before this build sealed.
    pub(crate) fn at_lock(view: &View<'_>) -> Vec<SealedFile> {
        let sealed = view.vaults.sealed_at_lock();
        sealed
            .into_iter()
            .map(|c| SealedFile::of(c, view))
            .collect()
    }
}

impl BackupFlow {
    /// The files the lock before this build sealed are the sealings of the plan's vaults that
    /// hold the key: the writes use the last made.
    pub(crate) fn sealed(&mut self, written: &[SealedFile]) {
        if !self.made || self.step == Step::Done {
            return;
        }
        for SealedFile { copy, len } in written {
            for v in self.plan.used_vaults() {
                let Some(vp) = self.plan.vaults.get_mut(v) else {
                    continue;
                };
                if vp.salt.is_none() || vp.salt != copy.vault || !self.made_in.contains(&v) {
                    continue;
                }
                vp.file = Some(copy.name.clone());
                if !self
                    .sealing
                    .iter()
                    .any(|s| s.vault == v && s.sha == copy.sha)
                {
                    self.sealing.push(Sealed {
                        vault: v,
                        name: copy.name.clone(),
                        len: *len,
                        sha: copy.sha,
                    });
                }
            }
        }
    }

    /// Open vault `id` was closed: what its seal wrote is recorded, here and in the flows beside.
    pub(crate) fn closed_one(&mut self, id: VaultId, view: &View<'_>) {
        self.vault_closed(id);
        let Some(copy) = view.vaults.sealed_now(id) else {
            return;
        };
        let written = [SealedFile::of(copy, view)];
        self.sealed(&written);
        for f in &mut self.beside {
            f.vault_closed(id);
            f.sealed(&written);
        }
    }

    /// A record of open vault `id` came or went: a vault the key was taken out of is not one the
    /// key is in, so its seal is no copy of the key, and the key put back there is in it again.
    pub(crate) fn vault_edited(&mut self, id: VaultId, view: &View<'_>) {
        let open = view.vaults.open();
        let Some(salt) = open.vault_id(id) else {
            return;
        };
        // While a key is written into the vaults, the answer says which hold it. A wallet's
        // vaults hold what its plan puts in them.
        if !self.made || self.kind.is_wallet() || self.live.asked.is_some() {
            return;
        }
        let (Some(v), Some(subject)) = (
            (0..self.plan.vaults.len()).find(|&v| self.plan.vaults[v].salt == Some(salt)),
            self.subject.as_ref(),
        ) else {
            return;
        };
        let holds = record_in(open, id, self.kind, subject).is_some();
        let known = self.made_in.contains(&v);
        if known && !holds {
            self.made_in.retain(|&u| u != v);
        } else if holds && !known && !self.adding {
            self.made_in.push(v);
            self.made_in.sort_unstable();
        }
    }
}
