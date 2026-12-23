//! What stands after a step, taken out of the app for the test: what the session, the open vaults
//! and the files hold, and what Back up and the backup flow say.

use faraday_backup::test_support::Said;
use faraday_backup_flow::test_support::WalletSaid;
use faraday_bip::keys::Fingerprint;
use faraday_kernel::{FileId, KeyId, View, WalletId};
use faraday_keys::vault::VaultId;
use faraday_wallets_area::State as AreaState;

use crate::read::{self, Kept};

/// A key of the session.
pub struct Key {
    pub id: KeyId,
    pub fp: Fingerprint,
    /// It is held for its backup.
    pub held: bool,
    /// It was loaded with its passphrase or Electrum's extension: a vault's record of an Electrum
    /// seed alone gives the same key without it.
    pub pass: bool,
    /// A plan can place it: it has words, or a set the session knows. A seed read as bytes alone is
    /// one the plan leaves to the person, as a key that is not here.
    pub placed: bool,
    /// The strings of its codex32 set the session holds, by their share indices.
    pub strings: Vec<char>,
}

/// A vault open in the app.
pub struct OpenVault {
    /// Its handle.
    pub at: VaultId,
    /// Its identifier, which its file keeps.
    pub id: [u8; 32],
    /// What a backup may have written in it, or the person had there.
    pub holds: Vec<Kept>,
    /// The place among its records of each of those.
    pub places: Vec<usize>,
    /// The file it was opened from, or was last sealed to.
    pub file: Option<FileId>,
    /// How many records it has.
    pub records: usize,
}

/// What stands.
pub struct Look {
    /// The session's keys.
    pub keys: Vec<Key>,
    /// The wallets loaded, by descriptor.
    pub wallets: Vec<(WalletId, String)>,
    /// The vaults open.
    pub open: Vec<OpenVault>,
    /// The files of the Inbox and the Outbox.
    pub files: Vec<(FileId, String)>,
    /// What Back up says.
    pub said: Said,
    /// The vaults the last lock sealed, by name, and how many things of a backup each file holds.
    pub sealed: Vec<(String, Option<[u8; 32]>, Option<usize>)>,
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
            .filter_map(|id| {
                let (key, keys) = (session.key(id)?, session.keys());
                let at = keys.position(key.fingerprint)?;
                Some(Key {
                    id,
                    fp: key.fingerprint,
                    held: key.held,
                    pass: keys.info(at)?.has_passphrase || keys.has_extension(at),
                    placed: {
                        let k = keys.info(at)?;
                        k.has_words() || k.electrum.is_some() || k.codex32.is_some()
                    },
                    strings: faraday_plan::codex32::CHARSET
                        .iter()
                        .filter(|&&x| keys.holds_codex32(at, x))
                        .map(|&x| char::from(x))
                        .collect(),
                })
            })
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
                    places: (0..records.len())
                        .filter(|&n| !read::kept(records[n..=n].iter()).is_empty())
                        .collect(),
                    file: view.vaults.source_of(at),
                    records: records.len(),
                })
            })
            .collect(),
        files: session
            .inbox()
            .iter()
            .chain(session.outbox())
            .map(|f| (f.id, f.name.to_string()))
            .collect(),
        said: faraday_backup::test_support::said(backup, view),
        sealed: view
            .vaults
            .sealed_at_lock()
            .into_iter()
            .map(|c| (c.name.to_string(), c.vault, c.holds.map(|h| h.len())))
            .collect(),
        flow: faraday_backup_flow::test_support::wallet_said(flow, view),
    }
}
