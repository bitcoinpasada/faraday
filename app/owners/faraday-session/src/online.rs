//! The mark "made on an online computer" for a key that is in the session already (`main`'s
//! `note_added_keys` and `vault_gather_codex32`): a vault's record written on an online computer
//! marks every key here of its words, whichever came first. A key loaded from the record is marked
//! as it loads (`faraday-keys`).

use faraday_kernel::{Ctx, Effects, Job, JobKind};
use faraday_keys::job::MadeOnlineDone;
use faraday_keys::vault::VaultId;

use crate::{Msg, Out, State};

/// The job that works out which keys an open vault's marked records of words stand for, where the
/// words alone do not say: a key with no words, or a child whose parent is not here.
pub(crate) const MADE_ONLINE: JobKind = JobKind("session.made_online");

/// Costs what `note_made_online_keys` costs when another set of vaults is open, and a parse of the
/// words of each key added since. The open vaults' marks noted on the keys here, and the job begun
/// where one is needed: once for each set of open vaults.
pub(crate) fn note(state: &mut State, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    let vaults = cx.view.vaults.open();
    let open: Vec<VaultId> = vaults.ids().collect();
    let other = state.online_read != open;
    let keys = state.store.keys_mut();
    let added = keys.take_added();
    if open.is_empty() {
        state.online_read = open;
        return Effects::none();
    }
    if other {
        vaults.note_made_online_keys(cx.compute, keys);
        state.online_read = open;
    } else if !added.is_empty() {
        vaults.note_made_online_added(cx.compute, keys, &added);
    }
    if other || !added.is_empty() {
        state.changed();
    }
    match vaults.made_online_job(cx.compute, state.store.keys()) {
        Some(job) => Effects::none().job(Job::new(MADE_ONLINE, job, |job, c| {
            Msg::MadeOnline(job.run(c))
        })),
        None => Effects::none(),
    }
}

/// The job's answer: each fingerprint it names is marked, held now or added later.
pub(crate) fn noted(state: &mut State, done: MadeOnlineDone, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    cx.view
        .vaults
        .open()
        .note_made_online_done(state.store.keys_mut(), done);
    state.changed();
    Effects::none()
}

/// A lock that stopped dropped the job: it is begun again at the next change.
pub(crate) fn stopped(cx: &Ctx<'_>) {
    cx.view.vaults.open().made_online_again();
}
