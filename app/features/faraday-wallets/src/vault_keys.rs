//! The keys the open vaults keep for a wallet, from its chart (`main`'s chart key node's way in):
//! a key not held that an open vault keeps for the wallet loads from it while the wallet is short
//! of keys (**Load from vault**), and else, where an open vault keeps a seed with no passphrase, the
//! vaults' sheet of those seeds opens for the wallet (**Load with a passphrase**, F62).

use faraday_bip::keys::Fingerprint;
use faraday_kernel::session::{LoadVaultKey, VaultKeyRefusal};
use faraday_kernel::{Ctx, Effects, Public, View, WalletId};
use faraday_present::vault_keys::{passphrase_seeds, row_for};
use faraday_text::Text;

use crate::{Msg, Out, Press};

/// What the chart's Load from vault says once the session answers.
#[derive(Public)]
pub(crate) enum Said {
    /// The key of this fingerprint was loaded from the vault of this name.
    Loaded(Fingerprint, Text),
    /// The self-test has not passed: a vault's keys load once it has.
    SelfTest,
    /// The record is no longer there, or is not the wallet's key.
    Gone,
    /// The keys refused it.
    Keys(faraday_keys::Refusal),
    /// A lock dropped the check of the chart's passphrase and then stopped.
    CheckStopped,
}

/// The way in a key node of the chart offers for key `fp` of wallet `wallet`: Load from vault
/// while the wallet is short and an open vault keeps the wallet's own key (F65), else Load with a
/// passphrase while an open vault keeps a seed with none. `None` for a key held here. A lookup.
pub(crate) fn way_in(
    view: &View<'_>,
    wallet: WalletId,
    fp: Fingerprint,
    (held, short): (bool, bool),
) -> Option<Press> {
    if held {
        return None;
    }
    if short && row_for(view, wallet, fp).is_some() {
        return Some(Press::LoadFromVault { wallet, key: fp });
    }
    (!passphrase_seeds(view).is_empty()).then_some(Press::VaultSeeds(wallet))
}

/// Load from vault: the session loads the wallet's key of this fingerprint from the open vault
/// that keeps it, and checks again that it is the wallet's.
pub(crate) fn load(wallet: WalletId, fp: Fingerprint, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    let Some(row) = row_for(&cx.view, wallet, fp) else {
        return Effects::none().note(Said::Gone);
    };
    let change = LoadVaultKey {
        vault: row.vault,
        record: row.record,
        fingerprint: row.fingerprint,
        wallet: Some(wallet),
    };
    Effects::none().change(change, row.vault_name, |vault, done| Msg::VaultKey {
        vault,
        done,
    })
}

/// The session's answer: the key and the vault it came from, or why it was not loaded. The card
/// reads the session again by itself.
pub(crate) fn loaded(vault: Text, done: Result<Fingerprint, VaultKeyRefusal>) -> Effects<Msg, Out> {
    let said = match done {
        Ok(fp) => Said::Loaded(fp, vault),
        // A moving session and a lock say so themselves.
        Err(VaultKeyRefusal::Moving | VaultKeyRefusal::Stopped) => return Effects::none(),
        Err(VaultKeyRefusal::SelfTest) => Said::SelfTest,
        Err(VaultKeyRefusal::Gone) => Said::Gone,
        Err(VaultKeyRefusal::Keys(why)) => Said::Keys(why),
    };
    Effects::none().note(said)
}
