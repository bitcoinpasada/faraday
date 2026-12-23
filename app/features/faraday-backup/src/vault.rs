//! A vault item's **Save into {vault}** (`docs/BACKUP-FLOW.md` §10.2): what the plan puts in one of
//! its vaults (each seed, its passphrase where the plan keeps it there, the wallet's description
//! and a copy of the plan) written by the vault owner into the current open vault in one press.
//! The item is done once the vault took what the plan now puts in it; a refusal names the vault.

use faraday_kernel::vaults::{
    BackupRefusal, BackupSave, BackupSaved, Bars, KnownRecord, Name, Need, Part, SaveFrom,
    ShareText, Stays, is_as_planned, read_vault, share_digest, stays, vault_bars, vault_holds,
    vault_needs, wallet_same,
};
use faraday_kernel::{Ctx, FlowFx, Public, View};
use faraday_keys::fp_text;
use faraday_keys::vault::VaultId;
use faraday_plan::Mapped;
use faraday_present::keep::KeepAsk;
use faraday_text::Text;
use faraday_vault::records::kind;

use crate::msg::KeepPress;
use crate::{BackUp, Own, Refusal};

/// The sheet while it is up: the vault item whose Save into waits, and the seeds it asks about.
#[derive(Public, PartialEq, Eq)]
pub(crate) struct Keeping {
    /// The plan's vault.
    pub(crate) vault: usize,
    /// The name of the open vault saved into, as the sheet opened.
    pub(crate) into: Text,
    /// The seeds, each with what its record keeps.
    pub(crate) asks: Vec<KeepAsk>,
}

/// What the plan makes of one of its vaults.
#[derive(Public, PartialEq, Eq)]
pub(crate) struct Planned {
    /// What it puts there.
    pub(crate) needs: Vec<Need>,
    /// What it keeps out of there.
    pub(crate) bars: Bars,
}

/// The question whether to replace the strings the open vault holds under the names of the plan's:
/// a set made anew under its old identifier.
#[derive(Public, PartialEq, Eq)]
pub(crate) struct Replacing {
    /// The plan's vault whose Save into waits.
    pub(crate) vault: usize,
    /// The open vault, by its identifier.
    pub(crate) id: Option<[u8; 32]>,
    /// Its name.
    pub(crate) into: Text,
    /// Each string, by its place in its set.
    pub(crate) strings: Vec<usize>,
}

/// A Save into that waits for its answer: the plan's vault and the identifier of the open vault it
/// was sent to.
pub(crate) type Saving = (usize, Option<[u8; 32]>);

/// An open vault Save into was pressed for in this backup, by its identifier.
#[derive(Public, PartialEq, Eq)]
pub(crate) struct SavedInto {
    /// The vault's identifier.
    pub(crate) id: [u8; 32],
    /// The plan's vault it is, once a save was sent to it.
    pub(crate) number: Option<usize>,
    /// It is open now.
    pub(crate) open: bool,
    /// What it holds (`faraday_kernel::vaults::vault_holds`): read at a save's answer and whenever
    /// the vaults or the keys change; as it was last seen while it is locked.
    pub(crate) holds: Vec<KnownRecord>,
    /// What this backup wrote into it, of what it holds. The rest is the person's, which a change
    /// of the plan after the lock never takes out (`docs/BACKUP-FLOW.md` §15.8).
    pub(crate) wrote: Vec<Name>,
}

impl BackUp {
    /// Costs a PBKDF2 per seed with a passphrase whose words alone are not known yet. Each seed of
    /// the plan without its passphrase, by its number (`main`'s `wallet_seed_bases`).
    pub(crate) fn bases_now(&self, cx: &Ctx<'_>) -> Vec<Text> {
        let keys = cx.view.session.keys();
        let seeds = self.shape().seeds.iter().enumerate();
        seeds
            .map(|(i, seed)| {
                if let Some(known) = self.bases().get(i).filter(|b| **b != seed.name) {
                    return known.clone();
                }
                self.fingerprint_of(i)
                    .filter(|_| seed.passphrase)
                    .and_then(|fp| keys.position(fp))
                    .and_then(|k| keys.words_fingerprint(cx.compute, k))
                    .map_or_else(|| seed.name.clone(), fp_text)
            })
            .collect()
    }

    /// Costs what `sheets_rebuild` costs where the plan puts a share in a vault. The shares of the
    /// wallet's description as a vault keeps them, by number; none where they do not rebuild the
    /// wallet, and then none is written (`main`'s rule).
    fn vault_share_texts(&self, mapped: &Mapped, cx: &Ctx<'_>) -> Vec<ShareText> {
        let made = self.answers().vaults_made(self.kept_shape());
        let Some(wallet) = self.wallet().and_then(|id| cx.view.session.wallet(id)) else {
            return Vec::new();
        };
        if made.iter().all(|&v| mapped.vault_shares(v).is_empty()) {
            return Vec::new();
        }
        let inputs =
            faraday_present::wallet_files::inputs_of(wallet, Some(self.answers().omit), cx);
        faraday_present::wallet_files::vault_shares(cx.compute, &inputs)
    }

    /// Costs what `vault_share_texts` costs. The digest of each of those shares, by number.
    pub(crate) fn share_digests(&self, mapped: &Mapped, cx: &Ctx<'_>) -> Vec<Option<Text>> {
        let texts = self.vault_share_texts(mapped, cx);
        texts.iter().map(|s| Some(share_digest(&s.text))).collect()
    }

    /// Costs what `vault_share_texts` costs. What the plan makes of each of its vaults, by number.
    pub(crate) fn vault_plans(&self, mapped: &Mapped, cx: &Ctx<'_>) -> Vec<Planned> {
        let Some(wallet) = self.wallet().and_then(|id| cx.view.session.wallet(id)) else {
            return Vec::new();
        };
        let shares = self.share_digests(mapped, cx);
        let planned = faraday_kernel::vaults::Planned {
            shape: self.kept_shape(),
            answers: self.answers(),
            map: mapped,
            base: self.bases(),
            same: &wallet_same(&wallet.policy),
            shares: &shares,
        };
        let made = self.answers().vaults_made(self.kept_shape());
        let n = made.iter().max().map_or(0, |v| v + 1);
        let of = |v| Planned {
            needs: vault_needs(&planned, v),
            bars: vault_bars(&planned, v),
        };
        (0..n).map(of).collect()
    }

    /// Whether each of the plan's vaults is as the plan has it now: it holds everything the plan
    /// puts there, no seed another of them is to hold, and nothing a save would take out.
    pub(crate) fn vaults_whole(&self) -> Vec<bool> {
        (0..self.vaults_planned())
            .map(|v| self.is_whole(v))
            .collect()
    }

    /// As on `main` (`backup_vault_fits`): a vault locked by itself since it was saved into counts by
    /// what it was last seen to hold, but where the plan puts a string, a share or a passphrase alone
    /// there it is done only while it is open; and after a lock each is unlocked first.
    fn is_whole(&self, v: usize) -> bool {
        let piece = |n: &Need| {
            matches!(
                n.part,
                Part::String(..) | Part::Share(_) | Part::Passphrase(_)
            )
        };
        let pieces = self.want(v).iter().any(piece);
        let saved = self.saved_into().iter().find(|s| s.number == Some(v));
        let saved = saved.filter(|s| s.open || !pieces);
        saved
            .zip(self.barred(v))
            .is_some_and(|(s, bars)| is_as_planned(self.want(v), bars, &s.holds, &s.wrote))
    }

    /// What the open vault that is the plan's vault `v` holds beside what the plan puts there, which
    /// no save takes out: its item names it.
    pub(crate) fn staying(&self, v: usize) -> Vec<Stays> {
        let saved = self.saved_into().iter().find(|s| s.number == Some(v));
        saved
            .zip(self.barred(v))
            .map_or_else(Vec::new, |(s, bars)| {
                stays(self.want(v), bars, &s.holds, &s.wrote)
            })
    }

    /// Costs a PBKDF2 per key record of each open vault this backup saved into. The vaults changed,
    /// or one was unlocked (an older copy of it, perhaps): what each holds is read again, and the
    /// items follow it.
    pub(crate) fn vaults_reread(&mut self, cx: &Ctx<'_>) {
        if self.saved_into().is_empty() {
            return;
        }
        let (store, keys) = (cx.view.vaults.open(), cx.view.session.keys());
        for s in self.saved_into_mut().iter_mut() {
            let open = store.ids().find(|&v| store.vault_id(v) == Some(s.id));
            s.open = open.is_some();
            let Some(open) = open else { continue };
            let read = read_vault(store, cx.compute, keys, open, &|t| {
                faraday_intake::wallet::described(cx.compute, t)
            });
            s.holds = vault_holds(&read);
            let holds = &s.holds;
            s.wrote.retain(|n| holds.iter().any(|h| h.name == *n));
        }
        self.remark();
    }

    /// Each string, by its seed and its place in its set, that a vault this backup saved into is to
    /// hold and does not, as far as is known, and that the session does not hold: it is typed in its
    /// set's item.
    pub(crate) fn strings_to_type(&self, view: &View<'_>) -> Vec<(usize, usize)> {
        let keys = view.session.keys();
        let here = |i: usize, j: usize| {
            self.answers().c32(i)?;
            let k = self.fingerprint_of(i).and_then(|fp| keys.position(fp))?;
            let known = self.c32_own(i, view).is_some();
            Some(known && keys.holds_codex32(k, faraday_plan::codex32::CHARSET[j]))
        };
        let mut out = Vec::new();
        for s in self.saved_into() {
            let needs = s.number.map_or(&[][..], |v| self.want(v)).iter();
            out.extend(needs.filter_map(|n| match n.part {
                Part::String(i, j) if !n.is_held(&s.holds) && here(i, j) == Some(false) => {
                    Some((i, j))
                }
                _ => None,
            }));
        }
        out.sort_unstable();
        out.dedup();
        out
    }

    /// The open vault with identifier `id` is sent what the plan puts in its vault `v`: it is that
    /// vault, and no other of the plan's.
    fn is_vault(&mut self, v: usize, id: [u8; 32]) {
        for s in self.saved_into_mut().iter_mut() {
            if s.number == Some(v) {
                s.number = None;
            }
        }
        match self.saved_into_mut().iter_mut().find(|s| s.id == id) {
            Some(s) => s.number = Some(v),
            None => self.saved_into_mut().push(SavedInto {
                id,
                number: Some(v),
                open: true,
                holds: Vec::new(),
                wrote: Vec::new(),
            }),
        }
    }

    /// The other vault of the plan the current open vault is, whole: one vault file is never two
    /// of the plan's.
    fn taken_by(&self, v: usize, view: &View<'_>) -> Option<usize> {
        let id = view.vaults.open().vault_id(Self::vault_target(view)?)?;
        let s = self.saved_into().iter().find(|s| s.id == id)?;
        s.number.filter(|&n| {
            !crate::brk("two_vaults_of_the_plan_are_never_one_open_vault")
                && n != v
                && self.is_whole(n)
        })
    }

    /// The open vault a vault item saves into: the current one. This backup is begun outside a
    /// wallet's flow, which has no vault set up for a plan vault of its own.
    pub(crate) fn vault_target(view: &View<'_>) -> Option<VaultId> {
        view.vaults.current()
    }

    /// The name the vault Save into writes shows, while one is open.
    pub(crate) fn vault_target_name(view: &View<'_>) -> Option<Text> {
        let v = Self::vault_target(view)?;
        Some(view.vaults.name_of(v).cloned().unwrap_or_default())
    }

    /// Why Save into is not offered for plan vault `v`: no vault is open, or the open one is another
    /// of the plan's.
    pub(crate) fn vault_refusal(&self, v: usize, view: &View<'_>) -> Option<Refusal> {
        // A vault open keeps the wallet's plan for the other key order: nothing is written into
        // any vault, whether or not it keeps the plan (`main` 4911dc5c9).
        if self.other_order() {
            return Some(Refusal::OtherKeyOrder);
        }
        if Self::vault_target(view).is_none() {
            // One this backup saved into is to be unlocked, not made.
            let saved = self.saved_into().iter().any(|s| s.number == Some(v));
            return Some(if saved || self.past_lock() {
                Refusal::UnlockFirst
            } else {
                Refusal::NoVaultOpen
            });
        }
        self.taken_by(v, view).map(Refusal::VaultTaken)
    }

    /// Costs what `read_vault` costs. Whether the current open vault holds a seed or passphrase that
    /// only another vault of the plan than `v` is to hold, but for what this backup itself wrote
    /// there: a save would put enough to spend in one vault (`main`'s `backup_vault_taken`).
    fn holds_anothers(&self, v: usize, cx: &Ctx<'_>) -> Option<Part> {
        let bars = self.barred(v).filter(|b| {
            !crate::brk("a_vault_that_holds_anothers_seed_is_not_saved_into")
                && !b.others.is_empty()
        })?;
        let (store, keys) = (cx.view.vaults.open(), cx.view.session.keys());
        let vault = Self::vault_target(&cx.view)?;
        let read = read_vault(store, cx.compute, keys, vault, &|t| {
            faraday_intake::wallet::described(cx.compute, t)
        });
        let holds = vault_holds(&read);
        let id = store.vault_id(vault);
        let saved = self.saved_into().iter().find(|s| Some(s.id) == id);
        bars.taken(&holds, saved.map_or(&[], |s| s.wrote.as_slice()))
    }

    /// A Save into waits for its answer.
    pub(crate) fn vault_saving(&self) -> bool {
        self.saving_vault().is_some()
    }

    /// Costs a parse of the words of the vault's key records, per seed the plan puts there. Save
    /// into for plan vault `v`: a seed about to be saved with a codex32 set or a BIP-85 origin
    /// asks first, once in this backup, and the sheet's Save comes back here. Then the vault owner writes into the current vault each seed the
    /// plan puts there that the vault does not hold, the wallet where the plan puts it there, and
    /// the plan where the vault keeps a copy of it.
    pub(crate) fn vault_save(&mut self, v: usize, cx: &Ctx<'_>) -> Result<FlowFx<BackUp>, Refusal> {
        self.vault_save_with(v, false, cx)
    }

    /// [`BackUp::vault_save`], with `replace` the strings the vault holds under the names of the
    /// plan's replaced, which the person said yes to.
    fn vault_save_with(
        &mut self,
        v: usize,
        replace: bool,
        cx: &Ctx<'_>,
    ) -> Result<FlowFx<BackUp>, Refusal> {
        // Enter under the sheet answers nothing on it.
        if self.vault_saving() || self.keeping().is_some() || self.replacing().is_some() {
            return Ok(FlowFx::<BackUp>::none());
        }
        if let Some(why) = self.vault_refusal(v, &cx.view) {
            return Err(why);
        }
        if self.holds_anothers(v, cx).is_some() {
            let into = Self::vault_target_name(&cx.view).unwrap_or_default();
            return Err(Refusal::VaultHoldsAnothers(into));
        }
        let vault = Self::vault_target(&cx.view).ok_or(Refusal::NoVaultOpen)?;
        let Some(wallet) = self.wallet().and_then(|id| cx.view.session.wallet(id)) else {
            return Err(Refusal::NoWallet);
        };
        let session = cx.view.session;
        let parts = self.parts_from(v, wallet.id, cx);
        let keys: Vec<_> = parts
            .iter()
            .filter_map(|(_, from)| match *from {
                SaveFrom::Key(id, fp, with) => Some((id, fp, with)),
                _ => None,
            })
            .collect();
        let (store, held) = (cx.view.vaults.open(), session.keys());
        let unsaved: Vec<_> = keys
            .iter()
            .filter(|&&(_, fp, with)| {
                held.position(fp).is_some_and(|k| {
                    !store.records(vault).of(kind::KEY).any(|(i, r)| {
                        store.key_record_holds(cx.compute, held, vault, (i, r), k, with)
                    })
                })
            })
            .map(|k| k.1)
            .collect();
        let asks = self.keeps().asks(&cx.view, &unsaved);
        if !asks.is_empty() {
            let into = Self::vault_target_name(&cx.view).unwrap_or_default();
            self.keeping_mut().set(Some(Keeping {
                vault: v,
                into,
                asks,
            }));
            return Ok(FlowFx::<BackUp>::none());
        }
        let without = keys
            .iter()
            .flat_map(|k| self.keeps().left_out(k.1).into_iter().map(|n| (k.1, n)))
            .collect();
        let id = cx.view.vaults.open().vault_id(vault);
        let wrote = self.saved_into().iter().find(|s| Some(s.id) == id);
        let save = BackupSave {
            vault,
            wallet: wallet_same(&wallet.policy),
            wrote: wrote.map(|s| s.wrote.clone()).unwrap_or_default(),
            bars: self.barred(v).cloned().unwrap_or_default(),
            replace,
            without,
            plan: parts
                .iter()
                .any(|p| p.0.part == Part::Plan)
                .then(|| self.plan_save(wallet, cx)),
            parts,
        };
        if let Some(id) = id {
            self.is_vault(v, id);
        }
        self.set_saving_vault(Some((v, id)));
        Ok(FlowFx::<BackUp>::none().change(save, false, |_, done| {
            faraday_kernel::FlowMsg::Own(Own::VaultSaved(done))
        }))
    }

    /// Everything the plan puts in its vault `v`, each with where the session has it.
    fn parts_from(
        &self,
        v: usize,
        wallet: faraday_kernel::WalletId,
        cx: &Ctx<'_>,
    ) -> Vec<(Need, SaveFrom)> {
        let session = cx.view.session;
        let mut shares = match self.mapped() {
            Some(m) => self.vault_share_texts(m, cx),
            None => Vec::new(),
        };
        let from = |need: &Need| match need.part {
            Part::Seed(i) => {
                let fp = self.fingerprint_of(i)?;
                let is = |k: &faraday_kernel::KeyId| {
                    session.key(*k).is_some_and(|k| k.fingerprint == fp)
                };
                let id = session.key_ids().into_iter().find(is)?;
                let whole =
                    crate::brk("a_passphrase_is_saved_only_into_the_vault_the_plan_keeps_it_in")
                        || matches!(need.is, Some(Name::Key(_, true)));
                Some(SaveFrom::Key(id, fp, whole))
            }
            Part::Passphrase(i) => self.fingerprint_of(i).map(SaveFrom::Passphrase),
            // Only a string of the plan's set: a key loaded with another set holds others.
            Part::String(i, j) => {
                let fp = self.fingerprint_of(i)?;
                let set = self.answers().c32(i)?;
                let keys = session.keys();
                let held = keys.info(keys.position(fp)?)?.codex32.as_ref()?;
                (held.threshold == set.k && held.identifier.eq_ignore_ascii_case(&set.identifier))
                    .then(|| u8::try_from(faraday_plan::codex32::index_char(j)).ok())
                    .flatten()
                    .map(|index| SaveFrom::String(fp, index))
            }
            Part::OldString(..) => None,
            Part::Share(j) => shares
                .iter()
                .position(|s| usize::from(s.number) == j + 1)
                .map(|at| SaveFrom::Share(Box::new(shares.swap_remove(at)))),
            Part::Wallet => Some(SaveFrom::Wallet(wallet)),
            Part::Plan => Some(SaveFrom::Plan),
        };
        let mut from = from;
        let needs = self.want(v).iter();
        needs
            .map(|n| (n.clone(), from(n).unwrap_or(SaveFrom::Nowhere)))
            .collect()
    }

    /// A press on the sheet that asks what the seeds' records keep. Save goes on with the save that
    /// waited; Cancel saves nothing and the item stays to do.
    pub(crate) fn keep_press(&mut self, p: KeepPress, cx: &Ctx<'_>) -> FlowFx<BackUp> {
        let none = FlowFx::<BackUp>::none();
        if self.keeping().is_none() {
            return none;
        }
        match p {
            KeepPress::Tick(i, n) => {
                if let Some(f) = self
                    .keeping_mut()
                    .as_mut()
                    .and_then(|k| k.asks.get_mut(i))
                    .and_then(|a| a.keeps.get_mut(n))
                {
                    f.1 = !f.1;
                }
                none
            }
            KeepPress::Cancel => {
                self.keeping_mut().put(None);
                none
            }
            KeepPress::Save => {
                let Some(k) = self.keeping_mut().take() else {
                    return none;
                };
                self.keeps_mut().answered(&k.asks);
                match self.vault_save(k.vault, cx) {
                    Ok(fx) => fx,
                    Err(why) => none.note(why),
                }
            }
        }
    }

    /// The vault owner's answer: what the vault holds now, against which the item reads done; a
    /// refusal is said, naming the vault, and the item stays to do.
    pub(crate) fn vault_saved(&mut self, done: BackupSaved, cx: &Ctx<'_>) -> FlowFx<BackUp> {
        let Some((v, id)) = self.saving_vault().cloned() else {
            return FlowFx::<BackUp>::none();
        };
        self.set_saving_vault(None);
        if let Some(s) = self.saved_into_mut().iter_mut().find(|s| Some(s.id) == id) {
            s.holds = done.holds;
            s.open = true;
            s.wrote = done.wrote;
        }
        let kept = self.want(v).iter().any(|n| n.part == Part::Plan);
        if done.stopped.is_none() && kept {
            self.edits_saved();
            self.set_saved(true);
        }
        // Worked out again and not only marked: a string found to be missing is listed to be typed.
        self.rebuild(cx);
        // Another string under the name of one of the plan's is the person's to replace.
        if let Some(why) = &done.stopped
            && matches!(why.why, BackupRefusal::Put(put) if put.asks())
        {
            let strings = self.under_the_names(v);
            if !strings.is_empty() {
                self.set_replacing(Some(Replacing {
                    vault: v,
                    id,
                    into: why.vault.clone(),
                    strings,
                }));
                return FlowFx::<BackUp>::none();
            }
        }
        match done.stopped {
            None => FlowFx::<BackUp>::none(),
            Some(why) => FlowFx::<BackUp>::none().note(Refusal::VaultNotSaved(why)),
        }
    }

    /// The strings of the plan's vault `v`, by their places in their sets, under whose names the
    /// vault saved into holds another string.
    fn under_the_names(&self, v: usize) -> Vec<usize> {
        let saved = self.saved_into().iter().find(|s| s.number == Some(v));
        let holds = saved.map_or(&[][..], |s| s.holds.as_slice());
        let needs = self.want(v).iter();
        needs
            .filter_map(|n| match n.part {
                Part::String(_, j) => (!n.is_held(holds) && n.is_another(holds)).then_some(j),
                _ => None,
            })
            .collect()
    }

    /// The answer to the question whether to replace those strings: the save goes on with a yes, and
    /// the vault stays as it is without.
    pub(crate) fn replace_answered(&mut self, yes: bool, cx: &Ctx<'_>) -> FlowFx<BackUp> {
        let none = FlowFx::<BackUp>::none();
        let Some((vault, id)) = self.replacing().map(|r| (r.vault, r.id)) else {
            return none;
        };
        self.set_replacing(None);
        // The yes is for the vault the question named: with another one current now, nothing goes.
        let open = Self::vault_target(&cx.view).and_then(|v| cx.view.vaults.open().vault_id(v));
        if !yes || open != id {
            return none;
        }
        match self.vault_save_with(vault, true, cx) {
            Ok(fx) => fx,
            Err(why) => none.note(why),
        }
    }

    /// Each thing [`BackUp::staying`] names, as the need its row is worded from.
    pub(crate) fn staying_needs(&self, v: usize) -> Vec<Need> {
        let need = |part, is| Need {
            part,
            is,
            more: None,
        };
        let stays = self.staying(v).into_iter();
        stays
            .filter_map(|s| match s {
                Stays::WithWords(i) => {
                    (!crate::brk("a_passphrase_beside_words_wanted_alone_is_named"))
                        .then_some(need(Part::Passphrase(i), None))
                }
                Stays::Part(part) => Some(need(part, None)),
                Stays::Record(name) => Some(need(self.part_of(&name)?, Some(name))),
            })
            .collect()
    }

    /// What the plan calls the record of this name: the seed of its fingerprint, with or without its
    /// passphrase, and what it is of it, or the description or a share of it.
    fn part_of(&self, name: &Name) -> Option<Part> {
        let seed = |fp: &Text| {
            let named = self.shape().seeds.iter().map(|s| &s.name);
            named
                .zip(self.bases())
                .position(|(n, b)| n == fp || b == fp)
        };
        match name {
            Name::Key(fp, _) => seed(fp).map(Part::Seed),
            Name::Passphrase(fp) => seed(fp).map(Part::Passphrase),
            Name::String(set, index) => {
                let at = faraday_plan::codex32::index_of(*index)?;
                Some(Part::String(seed(&set.fp)?, at))
            }
            Name::Share(_, n, _) => Some(Part::Share(usize::from(*n).checked_sub(1)?)),
            Name::Wallet(_) => Some(Part::Wallet),
            Name::Plan(..) => None,
        }
    }
}
