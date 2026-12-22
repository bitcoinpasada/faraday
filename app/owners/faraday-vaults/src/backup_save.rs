//! Back up's **Save into {vault}** and the question its **Lock and write** asks
//! (`docs/BACKUP-FLOW.md` §10.2): everything the plan puts in one of its vaults written into the
//! open vault given, in one press, with the checks of every put and the vault read back; and
//! whether every vault of the plan holds what the plan puts in it. A plan kept for the other key
//! order refuses before anything is written; a refusal names the vault.

use faraday_bip::keys::Fingerprint;
use faraday_kernel::vaults::{
    BackupLock, BackupRefusal, BackupRefused, BackupSave, BackupSaved, LockRefused, LockVault,
    Need, Part, PlanRefusal, PlanSave, PutRefusal, SaveFrom, ShareText, VaultRecord, first_missing,
    no_longer, read_vault, vault_others, vault_token, vault_tokens, wallet_same,
};
use faraday_kernel::{Ctx, Effects};
use faraday_keys::vault::{Staged, VaultId};
use faraday_keys::{Part as Kept, Reveal};
use faraday_text::Text;
use faraday_vault::Record;
use faraday_vault::records::{field, kind};

use crate::save::{Unsaved, key_record, wallet_record};
use crate::update::{put_staged, put_told, save_plan};
use crate::{Msg, Out, State};

/// Costs what `read_vault` costs, twice, and what a plan's save costs. Each thing the vault does
/// not hold yet, in the order given, then the plan, then what this backup wrote and the plan no
/// longer puts there taken out: a put that is refused stops the save there, and what was written
/// before it stays (each record is whole on its own); the vault is told changed where anything
/// was written. The answer is what the vault holds, read back.
pub(crate) fn save(
    state: &mut State,
    mut save: BackupSave,
    cx: &Ctx<'_>,
) -> (BackupSaved, Effects<Msg, Out>) {
    let v = save.vault;
    let label = state.open.label_of(v).unwrap_or_default();
    let refused = |why| {
        Some(BackupRefused {
            vault: label.clone(),
            why,
        })
    };
    let ids: Vec<VaultId> = state.open.store.ids().collect();
    // A plan the vaults keep for the other key order is not written over, nor anything beside it.
    let first = if !ids.contains(&v) {
        Some(BackupRefusal::Put(PutRefusal::NoVault))
    } else if save.plan.as_ref().is_some_and(|plan| {
        ids.iter().any(|&o| {
            faraday_vault_seal::plan::refused(&state.open.store, cx.compute, o, &plan.policy)
        })
    }) {
        Some(BackupRefusal::Plan(PlanRefusal::OtherOrder))
    } else {
        None
    };
    let (_, held) = read(state, v, cx);
    if let Some(why) = first {
        let saved = BackupSaved {
            holds: held,
            wrote: save.wrote,
            stopped: refused(why),
        };
        return (saved, Effects::none());
    }
    let mut wrote = false;
    let plan = save.plan.take().map(|mut plan| {
        plan.flow = vec![v];
        plan.left_out.clear();
        plan
    });
    let result = write(state, &save, &held, cx, &mut wrote).and_then(|()| match &plan {
        Some(plan) => {
            wrote = true;
            save_the_plan(state, plan, &ids, cx)
        }
        None => Ok(()),
    });
    if result.is_ok() {
        let needs: Vec<&Need> = save.parts.iter().map(|p| &p.0).collect();
        let gone = no_longer(&needs, &save.wrote);
        wrote |= take_out(state, v, &save.wallet, &gone, cx);
        // One of them another wallet's record needs stays, and is the vault's own from here on.
        save.wrote.retain(|t| !gone.contains(t));
    }
    let (_, holds) = read(state, v, cx);
    let mut ours = save.wrote;
    ours.extend(holds.iter().filter(|t| !held.contains(t)).cloned());
    ours.retain(|t| holds.contains(t));
    ours.dedup();
    let lacks = save.parts.iter().find(|p| !p.0.is_held(&holds));
    let stopped = match (result, lacks) {
        (Err(why), _) => refused(why),
        (Ok(()), Some((need, _))) => refused(BackupRefusal::Lacks(need.part)),
        (Ok(()), None) => None,
    };
    let fx = if wrote {
        put_told(state, Some(v), cx)
    } else {
        Effects::none()
    };
    let saved = BackupSaved {
        holds,
        wrote: ours,
        stopped,
    };
    (saved, fx)
}

/// Costs what `read_vault` costs. The records of open vault `v`, read, and what they are told by.
fn read(state: &State, v: VaultId, cx: &Ctx<'_>) -> (Vec<VaultRecord>, Vec<Text>) {
    let store = &state.open.store;
    let network = cx.view.session.keys().network();
    let read = read_vault(store, cx.compute, network, v, &|t| {
        faraday_intake::wallet::described(cx.compute, t)
    });
    let tokens = vault_tokens(store, v, &read);
    (read, tokens)
}

/// Each part the vault, which holds `held`, lacks, put into it; the plan is saved after them.
fn write(
    state: &mut State,
    save: &BackupSave,
    held: &[Text],
    cx: &Ctx<'_>,
    wrote: &mut bool,
) -> Result<(), BackupRefusal> {
    let v = save.vault;
    for (need, from) in &save.parts {
        if need.is_held(held) && !another_passphrase(state, v, from, cx) && !wants_less(save, need)
        {
            continue;
        }
        let staged = match from {
            // What cannot be written is found missing once the vault is read back.
            SaveFrom::Nowhere | SaveFrom::Plan => continue,
            SaveFrom::Key(key, fp, with) => {
                let left = save.without.iter().filter(|l| l.0 == *fp);
                let left: Vec<u8> = left.map(|l| l.1).collect();
                key_record(*key, *fp, *with, &left, cx).map(Staged::Held)
            }
            SaveFrom::Passphrase(fp) => {
                let keys = cx.view.session.keys();
                keys.position(*fp)
                    .and_then(|k| keys.passphrase_record(k, Reveal::VaultEntry(Kept::Passphrase)))
                    .map(Staged::Held)
            }
            SaveFrom::String(fp, index) => string(*fp, *index, cx).map(Staged::Held),
            SaveFrom::Share(share) => {
                *wrote |= drop_share(state, v, &save.wallet, share.number, cx);
                Some(Staged::Made(share_record(share)))
            }
            SaveFrom::Wallet(wallet) => match wallet_record(state, v, *wallet, cx) {
                Ok(record) => record.map(Staged::Made),
                Err(Unsaved::Put(why)) => return Err(BackupRefusal::Put(why)),
                Err(Unsaved::Sealing | Unsaved::SilentDiffers(_)) => {
                    return Err(BackupRefusal::Put(PutRefusal::Unwritable));
                }
            },
        };
        if let Some(staged) = staged {
            put(state, v, staged, cx, wrote)?;
        }
    }
    Ok(())
}

/// The plan into the vault saved into, and into every open vault that keeps it already.
fn save_the_plan(
    state: &mut State,
    plan: &PlanSave,
    ids: &[VaultId],
    cx: &Ctx<'_>,
) -> Result<(), BackupRefusal> {
    let keepers = keepers(state, plan, ids, cx);
    save_plan(state, plan, ids, &keepers, cx).map_err(BackupRefusal::Plan)
}

/// Costs a parse per plan record. Those of the open vaults `ids` that keep a plan of the wallet.
fn keepers(state: &State, plan: &PlanSave, ids: &[VaultId], cx: &Ctx<'_>) -> Vec<VaultId> {
    let store = &state.open.store;
    let keeps = |o: &VaultId| {
        !faraday_vault_seal::plan::ours(store, cx.compute, *o, &plan.policy).is_empty()
    };
    ids.iter().copied().filter(keeps).collect()
}

/// The plan as it is at Lock and write, into each of its open vaults `found` that is to keep a copy
/// of it and each open vault that kept one; those the answers leave out of keeping it lose theirs.
/// One it could not be written into is found to lack it.
fn lock_plan(
    state: &mut State,
    vaults: &[LockVault],
    mut plan: PlanSave,
    found: &[VaultId],
    cx: &Ctx<'_>,
) {
    let mut ids = found.to_vec();
    let keepers = keepers(
        state,
        &plan,
        &state.open.store.ids().collect::<Vec<_>>(),
        cx,
    );
    ids.extend(keepers.iter().filter(|v| !found.contains(v)));
    for (vault, &v) in vaults.iter().zip(found) {
        if vault.needs.iter().any(|n| n.part == Part::Plan) {
            plan.flow.push(v);
        } else {
            plan.left_out.push(v);
        }
    }
    let _ = save_plan(state, &plan, &ids, &keepers, cx);
}

/// Whether the vault keeps for the key a passphrase that is not the one it is loaded with.
fn another_passphrase(state: &State, v: VaultId, from: &SaveFrom, cx: &Ctx<'_>) -> bool {
    let SaveFrom::Passphrase(fp) = from else {
        return false;
    };
    let keys = cx.view.session.keys();
    let store = &state.open.store;
    keys.position(*fp).is_some_and(|k| {
        !store
            .records(v)
            .of(kind::PASSPHRASE)
            .any(|(_, r)| store.passphrase_record_is(r, keys, k))
    })
}

/// Whether what the vault holds for `need` is more than the plan asks and this backup's own: the
/// record asked for goes in, and that one is taken out after it.
fn wants_less(save: &BackupSave, need: &Need) -> bool {
    need.more.as_ref().is_some_and(|t| save.wrote.contains(t))
        && need.is.as_ref().is_some_and(|t| !save.wrote.contains(t))
}

/// String `index` of key `fp`'s codex32 set, as its record.
fn string(fp: Fingerprint, index: u8, cx: &Ctx<'_>) -> Option<faraday_keys::Held<Record>> {
    let keys = cx.view.session.keys();
    keys.codex32_share_record(
        keys.position(fp)?,
        index,
        cx.view.mode.online,
        Reveal::VaultEntry(Kept::Codex32),
    )
}

/// A share of the wallet's description as its record (`main`'s fields).
fn share_record(s: &ShareText) -> Record {
    Record::new(kind::WALLET_SHARE)
        .with(field::SHARE, s.text.as_bytes())
        .with(field::SHARE_WALLET_NAME, s.name.as_bytes())
        .with(field::SHARE_NUMBER, &[s.number])
        .with(field::SHARE_OF, &[s.of])
        .with(field::SHARE_WALLET, s.wallet.as_bytes())
}

/// This wallet's share of number `n`, told by the wallet and never by its name, taken out: another
/// text of it takes its place.
fn drop_share(state: &mut State, v: VaultId, wallet: &str, n: u8, cx: &Ctx<'_>) -> bool {
    let store = &mut state.open.store;
    store.remove_where(v, |r| {
        r.kind() == kind::WALLET_SHARE
            && r.public(field::SHARE_NUMBER) == Some(&[n][..])
            && r.public_text(field::SHARE_WALLET)
                .and_then(|t| faraday_intake::wallet::described(cx.compute, t))
                .is_some_and(|p| *wallet_same(&p) == *wallet)
    }) > 0
}

/// Costs what `read_vault` costs. What this backup itself wrote into the vault and the plan no
/// longer puts there, taken out: never a record the vault held before, never a key while the vault
/// holds a record of another wallet, never the plan, which its own save sees to.
fn take_out(state: &mut State, v: VaultId, wallet: &str, gone: &[Text], cx: &Ctx<'_>) -> bool {
    if gone.is_empty() {
        return false;
    }
    let (reads, _) = read(state, v, cx);
    let shared = !vault_others(&reads, &|p| *wallet_same(p) == *wallet).is_empty();
    let records = state.open.store.records(v);
    let at: Vec<usize> = reads
        .iter()
        .filter(|r| r.kind != kind::PLAN && !(r.kind == kind::KEY && shared))
        .filter(|r| {
            let token = records.get(r.at).and_then(|x| vault_token(x, r));
            token.is_some_and(|t| gone.contains(&t))
        })
        .map(|r| r.at)
        .collect();
    for &i in at.iter().rev() {
        state.open.store.remove(v, i);
    }
    if !at.is_empty() {
        state.open.edited(v);
    }
    !at.is_empty()
}

/// One record put into vault `v`: a vault that holds it already is no refusal.
fn put(
    state: &mut State,
    v: VaultId,
    staged: Staged,
    cx: &Ctx<'_>,
    wrote: &mut bool,
) -> Result<(), BackupRefusal> {
    match put_staged(state, Some(v), staged, false, cx) {
        Ok(_) => {
            *wrote = true;
            Ok(())
        }
        Err(PutRefusal::Holds) => Ok(()),
        Err(why) => Err(BackupRefusal::Put(why)),
    }
}

/// Costs what `read_vault` costs, twice per vault of the plan, and what a plan's save costs. Lock
/// and write's question: every vault of the plan is open, can be sealed and holds what the plan
/// puts in it; the plan itself is saved into them first (`main`'s `plan_save_with`), so that an
/// older copy of a vault takes it as it is now. Each then counts as changed
/// (`main`'s `bump`), so that the lock that follows writes its file whether or not it was changed
/// since it was opened; a refusal marks none.
pub(crate) fn lock(state: &mut State, ask: BackupLock, cx: &Ctx<'_>) -> Result<(), LockRefused> {
    let BackupLock { vaults, plan } = ask;
    let mut found = Vec::new();
    for vault in &vaults {
        let store = &state.open.store;
        let open = store
            .ids()
            .find(|&v| store.vault_id(v) == Some(vault.id))
            .ok_or(LockRefused::NotOpen(vault.number))?;
        let refused = |why| LockRefused::Vault(state.open.label_of(open).unwrap_or_default(), why);
        if state.seal.sealing() || store.read_only(open).is_some() {
            return Err(refused(PutRefusal::Unwritable));
        }
        match faraday_vault_seal::cannot_seal(store, cx.compute, open) {
            Some(faraday_vault_seal::Cannot::Over(_)) => return Err(refused(PutRefusal::NoRoom)),
            Some(faraday_vault_seal::Cannot::Unwritable) => {
                return Err(refused(PutRefusal::Unwritable));
            }
            None => {}
        }
        let (_, holds) = read(state, open, cx);
        match first_missing(&vault.needs, &holds) {
            None | Some(Part::Plan) => {}
            Some(part) => return Err(LockRefused::Lacks(vault.number, part)),
        }
        found.push(open);
    }
    lock_plan(state, &vaults, plan, &found, cx);
    for (vault, &open) in vaults.iter().zip(&found) {
        let (_, holds) = read(state, open, cx);
        if let Some(part) = first_missing(&vault.needs, &holds) {
            return Err(LockRefused::Lacks(vault.number, part));
        }
    }
    for v in found {
        state.open.edited(v);
    }
    Ok(())
}
