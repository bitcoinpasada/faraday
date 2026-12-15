//! A key's tick set or cleared by hand on a wallet's card, in the open vaults' wallet records
//! (03 §7, `main`'s `vault_toggle_tick`): the key matched by itself and never by its place, and
//! only in records of the same wallet. Unlike a register sheet's ticks (`ticks`), a tick taken off
//! is cleared, so no vault keeps vouching for a key the person unticked.

use faraday_bip::policy::WalletPolicy;
use faraday_crypto::work::Compute;
use faraday_kernel::vaults::{NotKept, SetTick, TicksRefusal, Unkept};
use faraday_keys::vault::VaultId;
use faraday_vault::records;

use crate::State;

/// Costs a parse of each wallet record of each open vault. Every record of the wallet
/// `change.policy` in an open vault sets (`on`) or clears the places of its own keys that are the
/// key at `change.key`; a place the record cannot hold is left out, and a record that would not
/// change is not written. The vaults written, and the answer: `NoVault` where no open vault holds
/// the wallet, `NotAll` naming each vault not written. A key the policy has not writes nothing and
/// finds nothing wrong.
pub(crate) fn set(
    state: &mut State,
    change: &SetTick,
    c: &Compute,
) -> (Result<(), TicksRefusal>, Vec<VaultId>) {
    let Some(key) = change.policy.keys().get(change.key) else {
        return (Ok(()), Vec::new());
    };
    let same = change.policy.same_text();
    let (mut found, mut written, mut refused) = (false, Vec::new(), Vec::new());
    let ids: Vec<VaultId> = state.open.each().iter().map(|o| o.id).collect();
    for id in ids {
        let mut why = None;
        let mut wrote = false;
        for (place, text, have) in crate::ticks::wallets(state, id) {
            let Ok(own) = WalletPolicy::parse_any(c, &text) else {
                continue;
            };
            if *own.same_text() != *same {
                continue;
            }
            found = true;
            let mine: Vec<usize> = own
                .keys()
                .iter()
                .enumerate()
                .filter(|(_, k)| *k == key)
                .map(|(i, _)| i)
                .collect();
            let mut places = have.clone();
            if change.on {
                places.extend(mine);
            } else {
                places.retain(|p| !mine.contains(p));
            }
            places.retain(|p| *p < records::MAX_CHECKED_KEYS);
            places.sort_unstable();
            places.dedup();
            if places == have {
                continue;
            }
            let store = &mut state.open.store;
            if store.read_only(id).is_some() {
                why = Some(Unkept::ReadOnly);
                continue;
            }
            if store.is_locked(id) {
                why = Some(Unkept::Sealing);
                continue;
            }
            wrote |= store.set_keys_checked(id, place, &places);
        }
        if wrote {
            written.push(id);
        }
        if let Some(why) = why {
            refused.push(NotKept { vault: id, why });
        }
    }
    let answer = if !found {
        Err(TicksRefusal::NoVault)
    } else if refused.is_empty() {
        Ok(())
    } else {
        Err(TicksRefusal::NotAll(refused))
    };
    (answer, written)
}
