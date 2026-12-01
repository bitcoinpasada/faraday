//! A silent payments wallet's label count in the open vaults' wallet records (03 §7.6, rule A39):
//! raised, never lowered, and only in records of the same wallet.

use faraday_bip::policy::WalletPolicy;
use faraday_bip::silent_wallet::SilentWallet;
use faraday_crypto::work::Compute;
use faraday_kernel::vaults::{LabelsRefusal, NotRaised, RaiseLabels, Unraised};
use faraday_keys::vault::{NotSet, VaultId};
use faraday_vault::records::{field, kind};

use crate::State;

/// Costs a parse of each wallet record of each open vault and a write where one is raised. Every
/// record of the wallet `change.policy` holds in an open vault with a count below `labels` is
/// written with the count raised. The vaults raised, and the answer: `NoVault` where no open
/// vault holds the wallet, `NotAll` naming each vault not raised.
pub(crate) fn raise(
    state: &mut State,
    change: &RaiseLabels,
    c: &Compute,
) -> (Result<(), LabelsRefusal>, Vec<VaultId>) {
    let same = change.policy.same_text();
    let (mut found, mut raised, mut refused) = (false, Vec::new(), Vec::new());
    let ids: Vec<VaultId> = state.open.each().iter().map(|o| o.id).collect();
    for id in ids {
        let mut why = None;
        let mut wrote = false;
        let mut held = false;
        for (place, text) in wallets(state, id) {
            let Ok(policy) = WalletPolicy::parse_any(c, &text) else {
                continue;
            };
            if *policy.same_text() != *same || policy.id() != change.policy.id() {
                continue;
            }
            let Some(silent) = policy.silent() else {
                continue;
            };
            held = true;
            if silent.labels >= change.labels {
                continue;
            }
            let store = &mut state.open.store;
            if store.read_only(id).is_some() {
                why = Some(Unraised::ReadOnly);
                continue;
            }
            if store.is_locked(id) {
                why = Some(Unraised::Sealing);
                continue;
            }
            let mut up: SilentWallet = silent.clone();
            up.labels = change.labels;
            let text = up.to_text();
            // A count the record's format refuses is never written.
            if SilentWallet::parse(&text).is_none() {
                why = Some(Unraised::NoRoom);
                continue;
            }
            match store.set_publics_in(c, id, place, &[(field::WALLET, text.as_bytes())]) {
                Ok(()) => wrote = true,
                Err(NotSet::Full) => why = Some(Unraised::NoRoom),
                Err(NotSet::Unwritable) => why = Some(Unraised::Unwritable),
                Err(NotSet::Short(len)) => {
                    let mib = faraday_vault_contents::short_need_mib(store, id, len);
                    why = Some(Unraised::Short(mib));
                }
            }
        }
        found |= held;
        if wrote {
            raised.push(id);
        }
        if let Some(why) = why {
            refused.push(NotRaised { vault: id, why });
        }
    }
    let answer = if !found {
        Err(LabelsRefusal::NoVault)
    } else if refused.is_empty() {
        Ok(())
    } else {
        Err(LabelsRefusal::NotAll(refused))
    };
    (answer, raised)
}

/// The wallet records of open vault `id`: their places and the text of each.
fn wallets(state: &State, id: VaultId) -> Vec<(usize, String)> {
    state
        .open
        .store
        .records(id)
        .of(kind::WALLET)
        .filter_map(|(i, r)| Some((i, r.public_text(field::WALLET)?.to_owned())))
        .collect()
}
