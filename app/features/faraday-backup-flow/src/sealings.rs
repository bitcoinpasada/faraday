//! What each vault of the plan was sealed as (`main`'s `flow_sealed`): recorded from the vault
//! owner's account of a seal, at the start after a lock and when a vault is locked by itself, and
//! only for a vault that holds the key, or everything a wallet's plan puts in it. A copy of a vault
//! without them is no backup of them.

use faraday_crypto::work::Compute;
use faraday_kernel::vaults::{
    Barred, Bars, Need, Planned, SealedCopy, first_barred, vault_bars, vault_needs,
};
use faraday_kernel::{Ctx, View};
use faraday_keys::vault::VaultId;
use faraday_plan::Mapped;

use crate::make::record_in;
use crate::sticks::{Lack, Sealed};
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
    /// Costs a map of the plan where it is a wallet's and one of its vaults is in `written`. The
    /// files the lock before this build sealed are the sealings of the plan's vaults that hold the
    /// key, or everything a wallet's plan puts in them: the writes use the last made. A wallet's
    /// vault sealed without something has no sealing, an older one neither, its sticks are to be
    /// written again, and the round fills it (`main`'s `flow_sealed`). One of the round that a
    /// person filled by hand and locked holds the same as one **Copy the key** filled.
    pub(crate) fn sealed(&mut self, written: &[SealedFile], c: &Compute) {
        if !self.made || self.step == Step::Done {
            return;
        }
        // While a copy is under way its answer says what the vaults hold.
        let by_hand = self.kind.is_wallet() && self.live.asked.is_none();
        for SealedFile { copy, len } in written {
            for v in self.plan.used_vaults() {
                let salt = self.plan.vaults.get(v).and_then(|vp| vp.salt);
                let known = self.made_in.contains(&v);
                if salt.is_none() || salt != copy.vault || !(known || by_hand) {
                    continue;
                }
                // Whole or not, it is the vault's newest file: the round unlocks that one.
                if let Some(vp) = self.plan.vaults.get_mut(v) {
                    vp.file = Some(copy.name.clone());
                }
                if let Err(lacks) = self.sealed_whole(v, copy, c) {
                    let lacked = |w: &crate::wallet::WalletPart| w.lacks.iter().any(|l| l.0 == v);
                    if known || self.wallet.as_ref().is_some_and(lacked) {
                        self.sealed_bare(v, lacks);
                    }
                    continue;
                }
                if !known {
                    self.filled(v);
                }
                if let Some(w) = self.wallet.as_mut() {
                    w.lacks.retain(|(u, _)| *u != v);
                }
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

    /// Costs a map of the plan where it is a wallet's. Whether `copy`, a seal of vault `v` of the
    /// plan, holds everything a wallet's plan puts there, or the first thing it lacks: none named
    /// where what it holds is not known, which is no whole copy either. A key's vault holds its key
    /// while it is in `made_in`.
    fn sealed_whole(&self, v: usize, copy: &SealedCopy, c: &Compute) -> Result<(), Option<Lack>> {
        if !self.kind.is_wallet() {
            return Ok(());
        }
        let (needs, bars) = self.wallet_needs(v, c).ok_or(None)?;
        let holds = copy.holds.as_ref().ok_or(None)?;
        // What another vault of the plan is to hold makes this file no copy of the plan's vault: it
        // may be enough to spend with.
        if let Some(barred) = first_barred(&needs, &bars, holds, &[]) {
            return Err(match barred {
                Barred::Part(part) => Some(Lack::Holds(part)),
                Barred::Record(_) => None,
            });
        }
        match needs.into_iter().find(|n| !n.is_there(holds)) {
            None => Ok(()),
            Some(need) if need.unknown(holds).is_some() => Err(Some(Lack::Unknown(Box::new(need)))),
            Some(need) => Err(Some(Lack::Need(Box::new(need)))),
        }
    }

    /// Costs a map of the plan. What the wallet's plan, as it is now, puts in its vault `v` and what
    /// it keeps out of there: worked
    /// out from what the flow keeps, so a plan changed after the lock is asked as it reads. `None`
    /// for a flow that does not name its wallet.
    fn wallet_needs(&self, v: usize, c: &Compute) -> Option<(Vec<Need>, Bars)> {
        let part = self.wallet.as_ref()?;
        let (shape, answers) = (part.shape.shape(), part.answers()?);
        let map = Mapped::of(c, &shape, &answers);
        let planned = Planned {
            shape: &shape,
            answers: &answers,
            map: &map,
            base: &part.base,
            same: part.same.as_ref()?,
            shares: &part.shares,
        };
        Some((vault_needs(&planned, v), vault_bars(&planned, v)))
    }

    /// Vault `v` of the round holds everything the plan puts there.
    fn filled(&mut self, v: usize) {
        self.made_in.push(v);
        self.made_in.sort_unstable();
        if let Some(w) = self.wallet.as_mut()
            && let Some((_, marks)) = w.takes.iter().find(|(u, _)| *u == v)
        {
            let marks = marks.clone();
            w.sealed.retain(|(u, _)| *u != v);
            w.sealed.push((v, marks));
        }
    }

    /// Vault `v` of the plan was sealed without what the plan puts there, or with what it keeps out
    /// (`lacks`): no file of it is a copy of what the plan
    /// puts there, and no stick of it counts as written, so nothing the backup holds is released. It
    /// is one for the round to fill.
    fn sealed_bare(&mut self, v: usize, lacks: Option<Lack>) {
        self.made_in.retain(|u| *u != v);
        self.sealing.retain(|s| s.vault != v);
        for k in 0..self.slots.len() {
            if self.vaults_of(k).contains(&v) {
                self.slots[k].written = None;
            }
        }
        if let Some(w) = self.wallet.as_mut() {
            w.lacks.retain(|(u, _)| *u != v);
            w.lacks.extend(lacks.map(|lack| (v, lack)));
        }
    }

    /// Costs what `sealed` costs, and a map of the plan where the round changes. What a vault locked
    /// by itself was sealed as; a wallet's flow then begins the round that fills it, or ends one
    /// with no vault left to fill. Not under a write: its card says what the vault lacks, and the
    /// next lock begins the round.
    fn sealed_alone(&mut self, written: &[SealedFile], c: &Compute) {
        let was = (self.step, self.made_in.clone());
        self.sealed(written, c);
        if !self.kind.is_wallet() || self.made_in == was.1 || self.live.writing.is_some() {
            return;
        }
        self.made_plan_changed(false);
        self.end_empty_round();
        self.round_again(c);
        if self.step != was.0 {
            self.live.open = Some(self.step);
        }
    }

    /// Costs what `sealed_alone` costs, per flow. Open vault `id` was closed: what its seal wrote is
    /// recorded, here and in the flows beside.
    pub(crate) fn closed_one(&mut self, id: VaultId, cx: &Ctx<'_>) {
        self.vault_closed(id);
        let Some(copy) = cx.view.vaults.sealed_now(id) else {
            return;
        };
        let written = [SealedFile::of(copy, &cx.view)];
        self.sealed_alone(&written, cx.compute);
        for f in &mut self.beside {
            f.vault_closed(id);
            f.sealed_alone(&written, cx.compute);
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
