//! The keys the vaults hold for a spend short of one (`docs/WALLETS.md` §4, `main`'s **Load from
//! vault** and **Unlock**): a missing key an open vault keeps loads from it, with the passphrase
//! its record stores, and a locked vault is unlocked and the person comes back to the spend.

use faraday_bip::keys::Fingerprint;
use faraday_kernel::session::{LoadVaultKey, VaultKeyRefusal};
use faraday_kernel::{Ctx, FileId, FlowFx, FlowMsg, Public, View};
use faraday_keys::Refusal as KeysRefusal;
use faraday_port::Text;
use faraday_present::vault_keys::{VaultKeyRow, locked, row_for};

use crate::msg::{Out, Own};
use crate::register::Said;
use crate::state::Spend;
use crate::work::Work;

/// Why a key an open vault keeps was not loaded, for the note.
#[derive(Public, PartialEq, Eq)]
pub enum NoVaultKey {
    /// The self-test has not passed.
    SelfTest,
    /// The record is no longer there, or is not the key chosen.
    Gone,
    /// The keys refused it.
    Keys(KeysRefusal),
}

impl Spend {
    /// The open vault's record of the key `fp` of the spend's wallet, the wallet's own key and not
    /// another of its fingerprint (F65); `None` where no wallet is loaded for the spend.
    pub(crate) fn in_vault(w: &Work, view: &View<'_>, fp: Fingerprint) -> Option<VaultKeyRow> {
        row_for(view, w.spend.wallet_id?, fp)
    }

    /// Load from vault: the session loads the wallet's key of this fingerprint from the open vault
    /// that keeps it, and checks again that it is the wallet's.
    pub(crate) fn load_from_vault(&self, fp: Fingerprint, cx: &Ctx<'_>) -> FlowFx<Spend> {
        let work = self.open.as_ref().map(|o| &o.work);
        let Some((row, w)) = work.and_then(|w| Some((Self::in_vault(w, &cx.view, fp)?, w))) else {
            return FlowFx::<Spend>::none().note(Said::NoVaultKey(NoVaultKey::Gone));
        };
        let change = LoadVaultKey {
            vault: row.vault,
            record: row.record,
            fingerprint: row.fingerprint,
            wallet: w.spend.wallet_id,
        };
        FlowFx::<Spend>::none().change(change, row.vault_name, |vault, done| {
            FlowMsg::Own(Own::VaultKey { vault, done })
        })
    }

    /// The session's answer: the key and the vault it came from, or why it was not loaded. The
    /// spend reads the session again by itself.
    pub(crate) fn loaded_from_vault(
        vault: Text,
        done: Result<Fingerprint, VaultKeyRefusal>,
    ) -> FlowFx<Spend> {
        let why = match done {
            Ok(fp) => return FlowFx::<Spend>::none().note(Said::LoadedFrom(fp, vault)),
            // A moving session and a lock say so themselves.
            Err(VaultKeyRefusal::Moving | VaultKeyRefusal::Stopped) => {
                return FlowFx::<Spend>::none();
            }
            Err(VaultKeyRefusal::SelfTest) => NoVaultKey::SelfTest,
            Err(VaultKeyRefusal::Gone) => NoVaultKey::Gone,
            Err(VaultKeyRefusal::Keys(why)) => NoVaultKey::Keys(why),
        };
        FlowFx::<Spend>::none().note(Said::NoVaultKey(why))
    }

    /// Load with a passphrase: the vaults' sheet of the seeds kept with none opens over the spend,
    /// for the wallet it is from.
    pub(crate) fn vault_seeds(&self) -> FlowFx<Spend> {
        let wallet = self.open.as_ref().and_then(|o| o.work.spend.wallet_id);
        wallet.map_or_else(FlowFx::<Spend>::none, |wallet| {
            FlowFx::<Spend>::none().out(Out::VaultSeeds(wallet))
        })
    }

    /// Unlock: the vault of this file is asked for, while it is still held and locked.
    pub(crate) fn unlock(file: FileId, cx: &Ctx<'_>) -> FlowFx<Spend> {
        match locked(&cx.view).1.into_iter().find(|v| v.file == file) {
            Some(v) => FlowFx::<Spend>::none().out(Out::Unlock(v.file, v.name)),
            None => FlowFx::<Spend>::none(),
        }
    }
}
