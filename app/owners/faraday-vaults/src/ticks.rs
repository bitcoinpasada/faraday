//! A register sheet's key ticks in the open vaults' wallet records (03 §7): added, never
//! cleared, each key matched by itself and never by its place, and only in records of the same
//! wallet.

use faraday_bip::policy::WalletPolicy;
use faraday_crypto::work::Compute;
use faraday_kernel::vaults::{KeepTicks, NotKept, TicksRefusal, Unkept};
use faraday_keys::vault::VaultId;
use faraday_vault::records::{self, field, kind};

use crate::State;

/// Costs a parse of each wallet record of each open vault. Every record of the wallet
/// `change.policy` in an open vault takes the keys the sheet ticked, as the places of its own
/// keys; a place the record cannot hold is left out. The vaults written, and the answer: `NoVault`
/// where no open vault holds the wallet, `NotAll` naming each vault not written. A sheet with
/// nothing ticked, or whose ticks do not match its keys in number, writes nothing and finds
/// nothing wrong.
pub(crate) fn keep(
    state: &mut State,
    change: &KeepTicks,
    c: &Compute,
) -> (Result<(), TicksRefusal>, Vec<VaultId>) {
    if change.from.keys().len() != change.ticks.len() || !change.ticks.iter().any(|t| *t) {
        return (Ok(()), Vec::new());
    }
    let same = change.policy.same_text();
    let (mut found, mut written, mut refused) = (false, Vec::new(), Vec::new());
    let ids: Vec<VaultId> = state.open.each().iter().map(|o| o.id).collect();
    for id in ids {
        let mut why = None;
        let mut wrote = false;
        for (place, text, have) in wallets(state, id) {
            let Ok(own) = WalletPolicy::parse_any(c, &text) else {
                continue;
            };
            if *own.same_text() != *same {
                continue;
            }
            found = true;
            let mut places = have.clone();
            places.extend(ticked_places(&own, &change.from, &change.ticks));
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

/// The places of `own`'s keys that are ticked on the sheet (`from`, ticks `ticks` by its own
/// places): by key, never by place.
fn ticked_places(own: &WalletPolicy, from: &WalletPolicy, ticks: &[bool]) -> Vec<usize> {
    own.keys()
        .iter()
        .enumerate()
        .filter(|(_, key)| from.keys().iter().zip(ticks).any(|(f, t)| *t && f == *key))
        .map(|(i, _)| i)
        .collect()
}

/// The wallet records of open vault `id`: their places, their text and the places of the keys
/// they have ticked.
pub(crate) fn wallets(state: &State, id: VaultId) -> Vec<(usize, String, Vec<usize>)> {
    state
        .open
        .store
        .records(id)
        .of(kind::WALLET)
        .filter_map(|(i, r)| {
            Some((
                i,
                r.public_text(field::WALLET)?.to_owned(),
                r.keys_checked(),
            ))
        })
        .collect()
}
