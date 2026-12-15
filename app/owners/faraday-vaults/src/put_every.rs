//! A backup flow's **Make** (`docs/BACKUP-FLOW.md` §4.4): the key made once, written into every
//! vault given in one action, or into none. A refusal names the vault that refused.

use faraday_kernel::shared::Changed;
use faraday_kernel::vaults::{self, PutEvery, PutEveryRefused, PutRefusal};
use faraday_kernel::{Ctx, Effects};
use faraday_keys::vault::{IntoRecord, VaultId};

use crate::update::{put_staged, put_told};
use crate::{Msg, Out, State};

/// Costs what a put costs, per vault: the count of room and, where a vault is near its ceiling,
/// a copy of its document. Every vault given is checked first (open, not sealing, not
/// read-only); then each takes a copy of the key in turn, with every check of a put. A vault that
/// refuses takes back the copy each vault before it took, so the key is in every vault given or
/// in none; each vault is told changed only where the key stays.
pub(crate) fn put_every(
    state: &mut State,
    every: PutEvery,
    cx: &Ctx<'_>,
) -> (Result<(), PutEveryRefused>, Effects<Msg, Out>) {
    let mut given: Vec<VaultId> = Vec::new();
    for v in every.vaults {
        if !given.contains(&v) {
            given.push(v);
        }
    }
    let refused = |state: &State, v: VaultId, why: PutRefusal| PutEveryRefused {
        vault: state.open.label_of(v).unwrap_or_default(),
        why,
    };
    if given.is_empty() {
        return (
            Err(PutEveryRefused {
                vault: faraday_text::Text::new(),
                why: PutRefusal::NoVault,
            }),
            Effects::none(),
        );
    }
    let ids: Vec<VaultId> = state.open.store.ids().collect();
    for &v in &given {
        let why = if !ids.contains(&v) {
            Some(PutRefusal::NoVault)
        } else if state.seal.sealing() || state.open.store.read_only(v).is_some() {
            Some(PutRefusal::Unwritable)
        } else {
            None
        };
        if let Some(why) = why {
            return (Err(refused(state, v, why)), Effects::none());
        }
    }
    // Each copy goes in last: its place is the count of records before it.
    let mut written: Vec<(VaultId, usize)> = Vec::new();
    for &v in &given {
        let at = state.open.store.records(v).len();
        match put_staged(state, Some(v), IntoRecord::staged(&every.key), false, cx) {
            Ok(_) => written.push((v, at)),
            Err(why) => {
                for &(w, i) in written.iter().rev() {
                    if state.open.store.remove(w, i) {
                        state.open.taken_back(w);
                    }
                }
                return (Err(refused(state, v, why)), Effects::none());
            }
        }
    }
    // Each vault is told changed; what the vaults hold is read again once, after the last.
    let last = written.pop().map(|(v, _)| v);
    let mut fx = Effects::none();
    for (v, _) in written {
        fx = fx.out(Out::Shared(Changed::Vaults(vaults::Changed::Edited(v))));
    }
    (Ok(()), fx.and(put_told(state, last, cx)))
}
