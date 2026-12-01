//! `RecordSet`: the set Convert made of a held key's seed, recorded on the key once it is saved
//! (03 §7.3; `main`'s `convert::set::record` over `Keys::set_xor`, `set_slip39` and
//! `replace_slip39`). Public facts only: no part or share is ever here.

use faraday_kernel::session::{self, RecordRefusal, RecordSet, SetMade};
use faraday_kernel::{ChangeId, Effects};
use faraday_keys::slip39_set::SetFacts;
use faraday_vault::slip39::Slip39Facts;

use crate::{Msg, Out, State};

/// A moving session records nothing.
pub(crate) fn moving(id: ChangeId) -> Effects<Msg, Out> {
    crate::update::answer(id, session::Done::RecordSet(Err(RecordRefusal::Moving)))
}

/// Records `change`, refused as `main` left it unrecorded: no such key, a set of the kind kept
/// already, facts the vault's layout cannot hold.
pub(crate) fn record(state: &mut State, id: ChangeId, change: RecordSet) -> Effects<Msg, Out> {
    let answer = apply(state, change);
    if answer.is_ok() {
        state.changed();
    }
    crate::update::answer(id, session::Done::RecordSet(answer))
}

fn apply(state: &mut State, change: RecordSet) -> Result<(), RecordRefusal> {
    let keys = state.store.keys_mut();
    let held =
        |keys: &faraday_keys::Keys, fp: [u8; 4]| keys.all().position(|k| k.fingerprint.0 == fp);
    let done = |ok: bool| {
        if ok {
            Ok(())
        } else {
            Err(RecordRefusal::Unsound)
        }
    };
    match change.made {
        SetMade::Xor(facts) => {
            let i = held(keys, change.key.0).ok_or(RecordRefusal::NotHeld)?;
            if keys.info(i).is_some_and(|k| k.xor.is_some()) {
                return Err(RecordRefusal::Kept);
            }
            done(keys.set_xor(i, Some(facts)))
        }
        SetMade::Slip39(facts) => {
            let i = held(keys, change.key.0).ok_or(RecordRefusal::NotHeld)?;
            if keys.info(i).is_some_and(|k| k.slip39.is_some()) {
                return Err(RecordRefusal::Kept);
            }
            done(keys.set_slip39(i, Some(facts)))
        }
        SetMade::Slip39Rotated { old, new } => {
            if new.identifier == old.identifier {
                return Err(RecordRefusal::SameIdentifier);
            }
            let i = keys
                .all()
                .position(|k| k.slip39.as_ref().is_some_and(|r| same_set(r, &old)))
                .ok_or(RecordRefusal::NotHeld)?;
            done(keys.replace_slip39(i, new))
        }
    }
}

/// Whether a key's recorded set is the set typed in: the same identifier, iteration exponent,
/// group threshold, group count and, for each group typed, member threshold.
fn same_set(recorded: &Slip39Facts, typed: &SetFacts) -> bool {
    recorded.identifier == typed.identifier
        && recorded.exponent == typed.iteration_exponent
        && recorded.threshold == typed.group_threshold
        && recorded.groups.len() == usize::from(typed.group_count)
        && typed.groups.iter().all(|g| {
            recorded
                .groups
                .get(usize::from(g.index))
                .is_some_and(|r| r.threshold == g.threshold)
        })
}
