//! An older copy of a vault told by its seal count (`docs/VAULT.md` §11, `main`'s
//! `vault/seals.rs`): what the session knows of each vault, for the `seals` lines of the backup
//! plans, and those lines compared with the vaults open.

use faraday_crypto::work::Compute;
use faraday_kernel::{Ctx, Effects, Feature, Public};
use faraday_keys::vault::VaultId;
use faraday_vault_seal::seals::{self, Seen};
use faraday_vault_unlock::Older;

use crate::state::OpenVault;
use crate::{Msg, Out, State, Vaults};

/// An open vault whose copy is not the newest seen (`main`'s `SealWarn`).
#[derive(Public)]
pub(crate) struct Warn {
    /// The vault.
    pub(crate) id: VaultId,
    /// What is said of its copy.
    pub(crate) older: Older,
    /// The vault's head says it.
    told: bool,
}

/// Costs a parse per wallet and plan record of open vault `id`. Its wallets are remembered with
/// it, so that a plan of one kept in another vault records its seals while it is locked too.
pub(crate) fn remember(state: &mut State, c: &Compute, id: VaultId) {
    if let Some(o) = state.open.each().iter().find(|o| o.id == id) {
        let wallets = seals::wallets_of(&state.open.store, c, id);
        state.summaries.wallets_are(&o.vault_id, wallets);
    }
}

/// Costs what [`remember`] costs for each open vault. What the session knows of every vault seen
/// since power-on, for a plan's `seals` lines.
pub(crate) fn known(state: &mut State, c: &Compute) -> Vec<Seen> {
    let open: Vec<VaultId> = state.open.each().iter().map(|o| o.id).collect();
    for id in open {
        remember(state, c, id);
    }
    let all = state.summaries.all().iter();
    all.filter_map(|s| {
        let (count, digest) = s.seen?;
        Some(Seen {
            id: s.id,
            count,
            digest,
            wallets: s.wallets.clone(),
        })
    })
    .collect()
}

/// The vaults whose plans the seal gave a new line hold a change, as after any edit.
pub(crate) fn count_lines(state: &mut State) {
    for id in state.seal.take_lined() {
        state.open.edited(id);
    }
}

/// Vault `new`, just unlocked, sealed `count` times, where one sealed `seen` times was open since
/// power-on (`None` where this copy is the newest): kept for the question and the vault's head.
/// Then the `seals` lines of every open vault's plans and of its own are compared with each vault
/// open and with it (`main`'s `plan_seals_check`): a line is a copy seen, so a higher count makes
/// the vault an older copy, and the same count with other bytes says so. Whether `new` is to be
/// asked about. It never refuses.
pub(crate) fn unlocked(state: &mut State, new: &OpenVault, count: u64, seen: Option<u64>) -> bool {
    if let Some(seen) = seen {
        state.open.warn(
            new.id,
            Older {
                mine: count,
                seen,
                from: None,
            },
        );
    }
    let open: Vec<OpenVault> = state.open.each().iter().chain([new]).cloned().collect();
    let store = &state.open.store;
    let lines: Vec<_> = open
        .iter()
        .flat_map(|o| {
            let from = state.open.vault_label(o);
            seals::lines_in(store, o.id)
                .into_iter()
                .map(move |l| (from.clone(), l))
        })
        .collect();
    for (from, l) in lines {
        for o in open.iter().filter(|o| o.vault_id == l.id) {
            let Some(mine) = state.open.store.seal_state(o.id).map(|(_, s)| s.count) else {
                continue;
            };
            let held = state.open.warned(o.id);
            let older = l.count > mine && held.is_none_or(|w| w.seen <= mine || l.count > w.seen);
            let other =
                held.is_none() && l.count == mine && o.digest.is_some_and(|d| d != l.digest);
            if older || other {
                state.open.warn(
                    o.id,
                    Older {
                        mine,
                        seen: l.count,
                        from: older.then(|| from.clone()),
                    },
                );
            }
        }
        state.summaries.copy_counted(&l.id, l.count, l.digest);
    }
    state.open.warned(new.id).is_some()
}

/// The head of each open vault that is not the newest copy seen is told so, once.
pub(crate) fn tell(state: &mut State, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    let open: Vec<VaultId> = state.open.each().iter().map(|o| o.id).collect();
    let mut say: Vec<(VaultId, Older)> = Vec::new();
    for w in &mut state.open.warns {
        if !w.told && open.contains(&w.id) {
            w.told = true;
            say.push((w.id, w.older.clone()));
        }
    }
    say.into_iter().fold(Effects::none(), |fx, (id, o)| {
        let msg = faraday_vault_contents::Msg::Older(id, o.mine, o.seen, o.from);
        fx.and(Vaults::update(state, Msg::Contents(msg), cx))
    })
}

impl crate::state::Open {
    /// What is said of open vault `id`'s copy, where it is not the newest seen.
    pub(crate) fn warned(&self, id: VaultId) -> Option<&Older> {
        self.warns.iter().find(|w| w.id == id).map(|w| &w.older)
    }

    /// `older` is said of vault `id`'s copy, over what was.
    fn warn(&mut self, id: VaultId, older: Older) {
        self.unwarn(id);
        self.warns.push(Warn {
            id,
            older,
            told: false,
        });
    }

    /// Vault `id`'s open copy is an older one, as an unlock says it.
    #[cfg(test)]
    pub(crate) fn warn_older(&mut self, id: VaultId) {
        let older = Older {
            mine: 1,
            seen: 2,
            from: None,
        };
        self.warn(id, older);
    }

    /// Nothing is said of vault `id` any more: it was kept locked.
    pub(crate) fn unwarn(&mut self, id: VaultId) {
        self.warns.retain(|w| w.id != id);
    }
}
