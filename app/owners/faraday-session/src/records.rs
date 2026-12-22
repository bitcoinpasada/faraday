//! `RecordSet`: the set Convert made of a held key's seed, recorded on the key once it is saved
//! (03 §7.3; `main`'s `convert::set::record` over `Keys::set_xor`, `set_slip39` and
//! `replace_slip39`): public facts only, no part or share. And `KeepStrings`: the strings of a held
//! key's codex32 set a backup typed back or made, kept with the key in `faraday-keys`.

use faraday_crypto::work::Compute;
use faraday_kernel::session::{self, KeepStrings, RecordRefusal, RecordSet, SetMade, StringsKept};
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

/// Costs what `Keys::keep_codex32` costs. Keeps the strings of `keep` with their key, each proved to
/// be of it; nothing in a moving session.
pub(crate) fn keep_strings(
    state: &mut State,
    id: ChangeId,
    keep: KeepStrings,
    c: &Compute,
) -> Effects<Msg, Out> {
    let kept = if state.moving() {
        StringsKept::Nothing
    } else {
        kept_strings(state.store.keys_mut(), &keep, c)
    };
    if kept == StringsKept::Kept {
        state.changed();
    }
    crate::update::answer(id, session::Done::KeepStrings(kept))
}

fn kept_strings(keys: &mut faraday_keys::Keys, keep: &KeepStrings, c: &Compute) -> StringsKept {
    let Some(i) = keys.position_of(keep.key.0) else {
        return StringsKept::Nothing;
    };
    let was = keys.info(i).and_then(|k| k.codex32.clone());
    let same = was.as_ref().filter(|w| {
        w.threshold == keep.set.threshold
            && w.identifier.eq_ignore_ascii_case(&keep.set.identifier)
            && w.length == keep.set.length
    });
    // The key's own string stays, whatever the others are: one of an older set reads like it.
    let differs = |s: &faraday_text::secret::SecretText| {
        let index = s.as_str().as_bytes().get(8);
        index.and_then(|&x| keys.codex32_differs_at(i, x.to_ascii_lowercase(), s.as_str()))
    };
    if same.is_some()
        && keep
            .strings
            .iter()
            .any(|s| matches!(differs(s), Some(Some(_))))
    {
        return StringsKept::Differs;
    }
    // The set the key knows gains the strings it did not know of.
    let facts = match same {
        Some(was) => {
            let mut facts = was.clone();
            for x in &keep.set.strings {
                if !facts.strings.iter().any(|(at, _)| *at == x.0) {
                    facts.strings.push(*x);
                }
            }
            facts
        }
        None => keep.set.clone(),
    };
    let other = same.is_none();
    if other {
        // Proved on the strings alone before the key's own set gives way.
        let read = |s: &faraday_text::secret::SecretText| faraday_intake::codex32::read(s.as_str());
        let parts: Vec<_> = keep.strings.iter().filter_map(read).collect();
        if keys.codex32_rebuilds(c, i, &parts) != Some(true) {
            return StringsKept::Nothing;
        }
    }
    if !keys.set_codex32(i, Some(facts)) {
        return StringsKept::Nothing;
    }
    let strings: Vec<&str> = keep.strings.iter().map(|s| s.as_str()).collect();
    if keys.keep_codex32(c, i, &strings) > 0 || other {
        StringsKept::Kept
    } else {
        StringsKept::Nothing
    }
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
