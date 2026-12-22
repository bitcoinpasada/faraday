//! Back up's **Save into {vault}** (`docs/BACKUP-FLOW.md` §10.2): what the plan puts in one of its
//! vaults written into the open vault given, in one press, with the checks of every put. A plan
//! kept for the other key order refuses before anything is written; a refusal names the vault.

use faraday_kernel::vaults::{BackupRefusal, BackupRefused, BackupSave, PlanRefusal, PutRefusal};
use faraday_kernel::{Ctx, Effects};
use faraday_keys::vault::{Staged, VaultId};
use faraday_vault::records::kind;

use crate::save::{Unsaved, key_record, wallet_record};
use crate::update::{put_staged, put_told, save_plan};
use crate::{Msg, Out, State};

/// Costs a parse of the words of each key record of the vault per key saved, and what a plan's
/// save costs. Each key the vault does not hold yet, then the wallet, then the plan: a put that
/// is refused stops the save there, and what was written before it stays (each record is whole on
/// its own); the vault is told changed where anything was written.
pub(crate) fn save(
    state: &mut State,
    save: BackupSave,
    cx: &Ctx<'_>,
) -> (Result<(), BackupRefused>, Effects<Msg, Out>) {
    let v = save.vault;
    let refused = |state: &State, why: BackupRefusal| BackupRefused {
        vault: state.open.label_of(v).unwrap_or_default(),
        why,
    };
    let ids: Vec<VaultId> = state.open.store.ids().collect();
    if !ids.contains(&v) {
        return (
            Err(refused(state, BackupRefusal::Put(PutRefusal::NoVault))),
            Effects::none(),
        );
    }
    // A plan the vaults keep for the other key order is not written over, nor anything beside it.
    if let Some(plan) = save.plan.as_ref()
        && ids.iter().any(|&o| {
            faraday_vault_seal::plan::refused(&state.open.store, cx.compute, o, &plan.policy)
        })
    {
        return (
            Err(refused(state, BackupRefusal::Plan(PlanRefusal::OtherOrder))),
            Effects::none(),
        );
    }
    let mut wrote = false;
    let result = put_all(state, &save, cx, &mut wrote).and_then(|()| match save.plan {
        Some(mut plan) => {
            plan.flow = vec![v];
            plan.left_out.clear();
            let keepers: Vec<VaultId> = ids
                .iter()
                .copied()
                .filter(|&o| {
                    !faraday_vault_seal::plan::ours(&state.open.store, cx.compute, o, &plan.policy)
                        .is_empty()
                })
                .collect();
            wrote = true;
            save_plan(state, &plan, &ids, &keepers, cx).map_err(BackupRefusal::Plan)
        }
        None => Ok(()),
    });
    // The lock that follows seals the vault for the plan's sticks, one that held everything already
    // too: a vault with no change is let go as it is, with no file to write (`main`'s `bump`).
    if result.is_ok() {
        state.open.edited(v);
    }
    let fx = if wrote {
        put_told(state, Some(v), cx)
    } else {
        Effects::none()
    };
    (result.map_err(|why| refused(state, why)), fx)
}

/// The keys and the wallet, each put where the vault does not hold it yet.
fn put_all(
    state: &mut State,
    save: &BackupSave,
    cx: &Ctx<'_>,
    wrote: &mut bool,
) -> Result<(), BackupRefusal> {
    let v = save.vault;
    for &(key, fp, with) in &save.keys {
        if holds(state, v, fp, with, cx) {
            continue;
        }
        let without: Vec<u8> = save
            .without
            .iter()
            .filter(|l| l.0 == fp)
            .map(|l| l.1)
            .collect();
        let Some(record) = key_record(key, fp, with, &without, cx) else {
            continue;
        };
        put(state, v, Staged::Held(record), cx, wrote)?;
    }
    if let Some(wallet) = save.wallet {
        match wallet_record(state, v, wallet, cx) {
            Ok(Some(record)) => put(state, v, Staged::Made(record), cx, wrote)?,
            Ok(None) => {}
            Err(Unsaved::Put(why)) => return Err(BackupRefusal::Put(why)),
            Err(Unsaved::Sealing | Unsaved::SilentDiffers(_)) => {
                return Err(BackupRefusal::Put(PutRefusal::Unwritable));
            }
        }
    }
    Ok(())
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

/// Costs a parse of the words of each key record of vault `v`. Whether vault `v` holds a key
/// record of the session key `fp` (with its passphrase where `with`).
fn holds(
    state: &State,
    v: VaultId,
    fp: faraday_bip::keys::Fingerprint,
    with: bool,
    cx: &Ctx<'_>,
) -> bool {
    let keys = cx.view.session.keys();
    let Some(k) = keys.position(fp) else {
        return false;
    };
    let store = &state.open.store;
    store
        .records(v)
        .of(kind::KEY)
        .any(|(i, r)| store.key_record_holds(cx.compute, keys, v, (i, r), k, with))
}
