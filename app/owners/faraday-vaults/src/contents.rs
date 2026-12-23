//! What each open vault holds, for a page that lists it (`vaults::Read::contents_of`), and what is
//! remembered of its file once it is locked (`main`'s `vault_summaries_write`): wallets by name,
//! shape and id, the plans and the seeds. Public facts only.

use faraday_bip::policy::WalletPolicy;
use faraday_crypto::work::Compute;
use faraday_kernel::vaults::{KnownKey, KnownWallet, VaultHolds};
use faraday_keys::vault::{OpenVaults, VaultId};
use faraday_strings::EN;
use faraday_text::Text;
use faraday_vault::records::{field, kind};

use crate::State;
use crate::state::Open;

/// Costs a parse of each wallet and plan record of vault `id`. What it holds, its seeds not
/// worked out: a job of this owner does that ([`crate::keys_read`]).
fn read(store: &OpenVaults, c: &Compute, id: VaultId) -> VaultHolds {
    let records = store.records(id);
    let wallets = records
        .of(kind::WALLET)
        .filter_map(|(_, r)| {
            let policy = WalletPolicy::parse_any(c, r.public_text(field::WALLET)?).ok()?;
            let name = r
                .public_text(field::WALLET_NAME)
                .filter(|n| !n.trim().is_empty());
            Some(KnownWallet {
                id: Text::of(&policy.id().to_hex()),
                name: Text::of(name.unwrap_or(EN.vaults_wallet)),
                shape: faraday_kernel::session::kind_line(&policy, &EN),
                sum: Text::of(policy.checksum()),
            })
        })
        .collect();
    let plans = records
        .of(kind::PLAN)
        .filter_map(|(_, r)| {
            let policy = WalletPolicy::parse_any(c, r.public_text(field::PLAN_WALLET)?).ok()?;
            Some(Text::of(&policy.id().to_hex()))
        })
        .collect();
    VaultHolds {
        wallets,
        plans,
        keys: None,
    }
}

impl Open {
    /// Costs what [`read`] costs for each open vault whose records changed since the last read.
    pub(crate) fn read_contents(&mut self, c: &Compute) {
        self.contents
            .retain(|(id, _, _)| self.each.iter().any(|o| o.id == *id));
        self.filed
            .retain(|(id, _)| self.each.iter().any(|o| o.id == *id));
        for o in &self.each {
            let version = self.store.version(o.id);
            match self.contents.iter_mut().find(|(id, _, _)| *id == o.id) {
                Some((_, v, _)) if *v == version => {}
                Some((_, v, held)) => {
                    *v = version;
                    *held = read(&self.store, c, o.id);
                }
                None => self
                    .contents
                    .push((o.id, version, read(&self.store, c, o.id))),
            }
        }
    }

    /// The seeds vault `id` holds at the store's `version` of it, as the job answered them.
    pub(crate) fn seeds_answered(&mut self, id: VaultId, version: u64, seeds: Vec<KnownKey>) {
        let mut all = self.contents.iter_mut();
        if let Some((_, _, held)) = all.find(|(v, at, _)| *v == id && *at == version) {
            held.keys = Some(seeds);
        }
    }

    /// What open vault `id` holds, as read.
    pub(crate) fn contents_of(&self, id: VaultId) -> Option<&VaultHolds> {
        let mut all = self.contents.iter();
        all.find(|(v, _, _)| *v == id).map(|(_, _, held)| held)
    }
}

/// What open vault `id` holds is what its file holds: it was opened from it, or sealed into it.
/// The file is the one of the vault's digest, which a seal replaces before it calls this.
pub(crate) fn remember(state: &mut State, id: VaultId) {
    let vault = state.open.each().iter().find(|o| o.id == id);
    let mut read = state.open.contents.iter();
    if let (Some(o), Some((_, version, held))) = (vault, read.find(|(v, _, _)| *v == id)) {
        state
            .summaries
            .contents_are(&o.vault_id, o.digest, held.clone());
        let at = (id, *version);
        state.open.filed.retain(|(v, _)| *v != id);
        state.open.filed.push(at);
    }
}
