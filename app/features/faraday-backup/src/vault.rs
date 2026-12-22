//! A vault item's **Save into {vault}** (`docs/BACKUP-FLOW.md` §10.2): what the plan puts in one of
//! its vaults (each seed, its passphrase where the plan keeps it there, the wallet's description
//! and a copy of the plan) written by the vault owner into the current open vault in one press.
//! The item is done once the vault took what the plan now puts in it; a refusal names the vault.

use faraday_kernel::vaults::{
    BackupRefusal, BackupRefused, BackupSave, BackupSaved, Bars, Need, Part, SaveFrom, ShareText,
    Stays, first_missing, is_as_planned, other_token, read_vault, share_digest, stays,
    unread_token, vault_bars, vault_needs, vault_tokens, wallet_same,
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
    /// The opening of it that `holds` was read in.
    pub(crate) open: Option<VaultId>,
    /// What it holds (`faraday_kernel::vaults::vault_tokens`): read at a save's answer and
    /// whenever the vaults change; as it was last seen while it is locked.
    pub(crate) holds: Vec<Text>,
    /// What this backup wrote into it, of what it holds. The rest is the person's, which a change
    /// of the plan after the lock never takes out (`docs/BACKUP-FLOW.md` §15.8).
    pub(crate) wrote: Vec<Text>,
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

    fn is_whole(&self, v: usize) -> bool {
        let saved = self.saved_into().iter().find(|s| s.number == Some(v));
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
        let Some(wallet) = self.wallet().and_then(|id| cx.view.session.wallet(id)) else {
            return;
        };
        let same = wallet_same(&wallet.policy);
        let (store, keys) = (cx.view.vaults.open(), cx.view.session.keys());
        for s in self.saved_into_mut().iter_mut() {
            let Some(open) = store.ids().find(|&v| store.vault_id(v) == Some(s.id)) else {
                continue;
            };
            let read = read_vault(store, cx.compute, keys, open, &|t| {
                faraday_intake::wallet::described(cx.compute, t)
            });
            s.holds = compared(
                &vault_tokens(store, open, &read, &same),
                &s.holds,
                s.open == Some(open),
            );
            s.open = Some(open);
            let holds = &s.holds;
            s.wrote.retain(|t| holds.contains(t));
        }
        self.remark();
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
                open: None,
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
        s.number.filter(|&n| n != v && self.is_whole(n))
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
            return Some(Refusal::NoVaultOpen);
        }
        self.taken_by(v, view).map(Refusal::VaultTaken)
    }

    /// Costs what `read_vault` costs. Whether the current open vault holds a seed or passphrase that
    /// only another vault of the plan than `v` is to hold, but for what this backup itself wrote
    /// there: a save would put enough to spend in one vault (`main`'s `backup_vault_taken`).
    fn holds_anothers(&self, v: usize, cx: &Ctx<'_>) -> Option<Part> {
        let bars = self.barred(v).filter(|b| !b.others.is_empty())?;
        let (store, keys) = (cx.view.vaults.open(), cx.view.session.keys());
        let vault = Self::vault_target(&cx.view)?;
        let wallet = self.wallet().and_then(|id| cx.view.session.wallet(id))?;
        let read = read_vault(store, cx.compute, keys, vault, &|t| {
            faraday_intake::wallet::described(cx.compute, t)
        });
        let holds = vault_tokens(store, vault, &read, &wallet_same(&wallet.policy));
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
                let whole = need.is.as_ref().is_some_and(|t| t.starts_with('p'));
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
        let store = cx.view.vaults.open();
        let open = store.ids().find(|&v| store.vault_id(v) == id);
        if let Some(s) = self.saved_into_mut().iter_mut().find(|s| Some(s.id) == id) {
            s.holds = compared(&done.holds, &s.holds, s.open == open);
            s.open = open;
            s.wrote = done.wrote;
        }
        let kept = self.want(v).iter().any(|n| n.part == Part::Plan);
        if done.stopped.is_none() && kept {
            self.edits_saved();
            self.set_saved(true);
        }
        self.remark();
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
        // The vault owner takes a string for the plan's where its key is gone; this backup saw that
        // it is another.
        let lacks = || {
            let saved = self.saved_into().iter().find(|s| s.number == Some(v))?;
            Some(BackupRefused {
                vault: Self::vault_target_name(&cx.view).unwrap_or_default(),
                why: BackupRefusal::Lacks(first_missing(self.want(v), &saved.holds)?),
            })
        };
        match done.stopped.or_else(lacks) {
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
                Part::String(_, j) => {
                    let is = n.is.as_ref()?;
                    (!holds.contains(is) && holds.contains(&other_token(is))).then_some(j)
                }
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
                Stays::WithWords(i) => Some(need(Part::Passphrase(i), None)),
                Stays::Part(part) => Some(need(part, None)),
                Stays::Record(token) => Some(need(self.part_of(&token)?, Some(token))),
            })
            .collect()
    }

    /// What the plan calls the record of `token`: the seed of its fingerprint, with or without its
    /// passphrase, and what it is of it, or the description or a share of it.
    fn part_of(&self, token: &str) -> Option<Part> {
        let (kind, rest) = token.split_at_checked(1)?;
        let seed = |fp: &str| {
            let named = self.shape().seeds.iter().map(|s| &s.name);
            named
                .zip(self.bases())
                .position(|(n, b)| **n == *fp || **b == *fp)
        };
        match kind {
            "p" | "k" => seed(rest).map(Part::Seed),
            "a" => seed(rest).map(Part::Passphrase),
            "c" => {
                let (fp, set) = rest.split_once(':')?;
                let index = set.bytes().last()?;
                let at = (0..32)
                    .find(|&j| faraday_plan::codex32::index_char(j) as u32 == u32::from(index));
                Some(Part::String(seed(fp)?, at?))
            }
            "s" => {
                let number: usize = rest.split(':').nth(1)?.parse().ok()?;
                Some(Part::Share(number.checked_sub(1)?))
            }
            "w" => Some(Part::Wallet),
            _ => None,
        }
    }
}

/// What a vault holds, read as `now` after it was read as `was`. A string or a passphrase kept alone
/// is told by its name, and is the plan's only once it was compared with the session's: read while
/// its key is not loaded, it is what the last comparison in this opening of the vault (`same`) found
/// it, and another one than the plan's where there was none: its unread token stays beside it, so
/// that its item can name what may be another vault's.
pub(crate) fn compared(now: &[Text], was: &[Text], same: bool) -> Vec<Text> {
    let known = |t: &Text| same && was.contains(t);
    let unread = |t: &Text| now.contains(&unread_token(t)) && !known(t);
    let still = |t: &Text| t.strip_prefix('?').is_none_or(|of| !known(&Text::of(of)));
    let tokens = now.iter().filter(|t| still(t));
    tokens
        .map(|t| if unread(t) { other_token(t) } else { t.clone() })
        .collect()
}
