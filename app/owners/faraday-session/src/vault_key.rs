//! `LoadVaultKey`: a key record of an open vault loaded into the session for Convert (03 §7.3;
//! `main`'s `Faraday::vault_key_load`).
//!
//! The owner builds the job (A35) over the open vault's record (`OpenVaults::load_job`), which
//! stretches the record's words with the passphrase it stores, and joins the key as `AddLoaded`
//! joins a vault's keys, so the stick, Practice, network and duplicate refusals are the store's
//! own. The vault is only read: it stays open and unchanged. The owner keeps the ids of the loads
//! out, the vault and its version each started from and the fingerprint each was chosen for, never
//! a secret; a lock drops them and the late result is dropped, and wiped, when it comes, as is
//! one whose vault closed or changed while the job waited (the vault owner's own Load does the
//! same).

use std::collections::{BTreeMap, BTreeSet};

use faraday_bip::keys::Fingerprint;
use faraday_crypto::work::Compute;
use faraday_kernel::session::{self, LoadVaultKey, VaultKeyRefusal};
use faraday_kernel::{AtLock, ChangeId, Ctx, Effects, Job, JobKind, Public, WalletId};
use faraday_keys::Refusal;
use faraday_keys::job::{KeysJob, KeysLoaded};
use faraday_keys::vault::VaultId;

use crate::{Msg, Out, State};
use faraday_kernel::medium::stick_in_the_way;

/// The job that stretches the record's words and makes the key's master key.
pub(crate) const VAULT_KEY: JobKind = JobKind("session.vault_key");

/// A load out: its id, the vault and the version of it the job was built from, and the fingerprint
/// chosen. Public values.
#[derive(Public, PartialEq, Eq)]
struct LoadOut {
    id: ChangeId,
    vault: VaultId,
    version: u64,
    chosen: Fingerprint,
    /// The wallet the key is for, where it must be one of that wallet's.
    wallet: Option<WalletId>,
}

/// The loads out, public values.
#[derive(AtLock, Default)]
pub(crate) struct VaultKeys {
    #[lock(public)]
    out: Vec<LoadOut>,
}

/// The job's input: what the key store built, wiped as the job ends.
struct Work {
    id: ChangeId,
    chosen: Fingerprint,
    job: KeysJob,
}

/// Costs a parse of the record's words, a PBKDF2 (BIP 39's 2048 rounds of HMAC-SHA512) and an
/// elliptic-curve multiplication, as `KeysJob::run` costs.
fn run(work: Work, c: &Compute) -> Msg {
    Msg::VaultKeyLoaded(work.id, work.chosen, work.job.run(c))
}

fn refused(id: ChangeId, why: VaultKeyRefusal) -> Effects<Msg, Out> {
    crate::update::answer(id, session::Done::LoadVaultKey(Err(why)))
}

/// A moving session takes no key.
pub(crate) fn moving(id: ChangeId) -> Effects<Msg, Out> {
    refused(id, VaultKeyRefusal::Moving)
}

/// A lock stopped at the seal: each load out is answered `Stopped`, and its result dropped when
/// it comes.
pub(crate) fn stopped(state: &mut State) -> Effects<Msg, Out> {
    let mut fx = Effects::none();
    for load in core::mem::take(&mut state.vault_keys.out) {
        fx = fx.and(refused(load.id, VaultKeyRefusal::Stopped));
    }
    fx
}

/// The change: refused before any work with a stick attached or the self-test not passed, else
/// the job over the record.
pub(crate) fn start(
    state: &mut State,
    id: ChangeId,
    change: LoadVaultKey,
    cx: &Ctx<'_>,
) -> Effects<Msg, Out> {
    if let Some(noun) = stick_in_the_way(cx.view.facts) {
        return refused(id, VaultKeyRefusal::Keys(Refusal::StickAttached(noun)));
    }
    if !cx.view.facts.may_load_keys() {
        return refused(id, VaultKeyRefusal::SelfTest);
    }
    let LoadVaultKey {
        vault,
        record,
        fingerprint,
        wallet,
    } = change;
    let mut job = cx.view.vaults.open().load_job(
        cx.compute,
        state.store.keys().network(),
        vault,
        &BTreeSet::from([record]),
        &BTreeMap::new(),
    );
    if job.is_empty() {
        return refused(id, VaultKeyRefusal::Gone);
    }
    if let Some(wallet) = wallet {
        let Some(w) = <State as session::Read>::wallet(state, wallet) else {
            return refused(id, VaultKeyRefusal::Gone);
        };
        job.check_at(&w.policy);
    }
    state.vault_keys.out.push(LoadOut {
        id,
        vault,
        version: cx.view.vaults.open().version(vault),
        chosen: fingerprint,
        wallet,
    });
    Effects::none().job(
        Job::new(
            VAULT_KEY,
            Work {
                id,
                chosen: fingerprint,
                job,
            },
            run,
        )
        .heavy(),
    )
}

/// The job ended. Dropped, and wiped, unless its load is still out; a vault closed or changed
/// since the job was built answers `Gone`; a key of another fingerprint than the one chosen is
/// not added, nor is one that is not a key of the wallet it was asked for; else the key joins and the answer is its fingerprint (a key
/// already held answers the same).
pub(crate) fn loaded(
    state: &mut State,
    id: ChangeId,
    chosen: Fingerprint,
    loaded: KeysLoaded,
    cx: &Ctx<'_>,
) -> Effects<Msg, Out> {
    let Some(at) = state.vault_keys.out.iter().position(|l| l.id == id) else {
        return Effects::none();
    };
    let load = state.vault_keys.out.remove(at);
    if state.moving() {
        return refused(id, VaultKeyRefusal::Moving);
    }
    let open = cx.view.vaults.open();
    if !open.ids().any(|v| v == load.vault) || open.version(load.vault) != load.version {
        // The vault closed, or was edited, while the job waited: the key it made is not the
        // record's now.
        return refused(id, VaultKeyRefusal::Gone);
    }
    if loaded.fingerprints().first() != Some(&chosen) {
        // The record is not the key the person chose (it moved), or made no key.
        return match loaded.first_refusal() {
            Some(why) => refused(id, VaultKeyRefusal::Keys(why.clone())),
            None => refused(id, VaultKeyRefusal::Gone),
        };
    }
    if let Some(wallet) = load.wallet
        && !<State as session::Read>::wallet(state, wallet)
            .is_some_and(|w| loaded.is_key_of(&w.policy))
    {
        // Another key under the wallet key's fingerprint, or the wallet is gone.
        return refused(id, VaultKeyRefusal::Gone);
    }
    let (keys, left_out) = state.store.add_loaded(cx.compute, loaded);
    let came = keys.clone();
    if came.is_empty() {
        // Already held: the key is there, which is what was asked for.
        return match (state.store.id_of(chosen), left_out.first()) {
            (Some(_), Some(Refusal::Duplicate(_))) => {
                crate::update::answer(id, session::Done::LoadVaultKey(Ok(chosen)))
            }
            (_, Some(why)) => refused(id, VaultKeyRefusal::Keys(why.clone())),
            (_, None) => refused(id, VaultKeyRefusal::Gone),
        };
    }
    state.changed();
    let mut fx = crate::update::answer(id, session::Done::LoadVaultKey(Ok(chosen)));
    for key in came {
        fx = fx.out(crate::update::said(session::Changed::KeyCame(key)));
    }
    fx.and(crate::update::forged(state, cx))
}
