//! What stands after a step, taken out of the app for the test: what the session, the open vaults
//! and the files hold, and what Back up and the backup flow say.

use faraday_backup::test_support::Said;
use faraday_backup_flow::test_support::WalletSaid;
use faraday_bip::keys::Fingerprint;
use faraday_kernel::{FileId, KeyId, View, WalletId};
use faraday_keys::vault::VaultId;
use faraday_wallets_area::State as AreaState;

use crate::read::{self, Kept};

/// A vault open in the app.
pub struct OpenVault {
    /// Its handle.
    pub at: VaultId,
    /// Its identifier, which its file keeps.
    pub id: [u8; 32],
    /// What a backup may have written in it, or the person had there.
    pub holds: Vec<Kept>,
    /// The place of each of its records, with its kind.
    pub records: Vec<(usize, u8)>,
}

/// What stands.
pub struct Look {
    /// The session's keys, and whether each is held for its backup.
    pub keys: Vec<(KeyId, Fingerprint, bool)>,
    /// The wallets loaded, by descriptor.
    pub wallets: Vec<(WalletId, String)>,
    /// The vaults open.
    pub open: Vec<OpenVault>,
    /// The current one.
    pub current: Option<VaultId>,
    /// The files of the Inbox and the Outbox.
    pub files: Vec<(FileId, String)>,
    /// What Back up says.
    pub said: Said,
    /// What the wallet's backup flow says, while one is in progress.
    pub flow: Option<WalletSaid>,
}

/// What stands in `view` and `area`.
pub fn look(area: &AreaState, view: &View<'_>) -> Look {
    let session = view.session;
    let store = view.vaults.open();
    let (backup, flow) = area.backups_for_tests();
    Look {
        keys: session
            .key_ids()
            .into_iter()
            .filter_map(|id| session.key(id).map(|k| (id, k.fingerprint, k.held)))
            .collect(),
        wallets: session
            .wallets()
            .iter()
            .map(|w| (w.id, w.policy.to_descriptor_checksummed().to_string()))
            .collect(),
        open: store
            .ids()
            .filter_map(|at| {
                let records = store.contents_for_tests(at);
                Some(OpenVault {
                    at,
                    id: store.vault_id(at)?,
                    holds: read::kept(records.iter()),
                    records: records.iter().map(|r| r.kind).enumerate().collect(),
                })
            })
            .collect(),
        current: view.vaults.current(),
        files: session
            .inbox()
            .iter()
            .chain(session.outbox())
            .map(|f| (f.id, f.name.to_string()))
            .collect(),
        said: faraday_backup::test_support::said(backup, view),
        flow: faraday_backup_flow::test_support::wallet_said(flow),
    }
}
