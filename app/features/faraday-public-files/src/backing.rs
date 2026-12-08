//! What a wallet's files need of the backup and the restore (`main`'s `wallet_backup` and
//! `restore`): the multisig config and whether it rebuilds the wallet, the split shares and
//! whether their sheets rebuild it, the wallet's `.json` and the sheets' text. Those belong to
//! Backing up a wallet and to Restore; this crate takes them as the one trait, so that the
//! refusals that depend on them are held here (`files::made`) and neither crate reads the other.

use faraday_bip::keys::{Fingerprint, Network};
use faraday_crypto::work::Compute;

/// The backup's and the restore's part of making a wallet's files, for one wallet.
pub trait Backing {
    /// Whether the wallet has a multisig config at all (`wallet_backup::multisig_config`).
    fn has_multisig_config(&self) -> bool;

    /// Costs what `restore::checked_config` costs. The multisig config, only when it rebuilds
    /// the wallet.
    fn checked_config(&self, c: &Compute, network: Network) -> Option<String>;

    /// Whether the wallet is backed up as split shares (`wallet_backup::splits`).
    fn splits(&self) -> bool;

    /// Which keys each of `n` keys' shares holds, `m` of them enough, `omit` keys left off a
    /// sheet (`wallet_backup::split_plan`).
    fn split_plan(&self, n: usize, m: usize, omit: usize) -> Vec<Vec<usize>>;

    /// Costs what `restore::sheets_rebuild` costs. Whether the sheets of `plan` rebuild the
    /// wallet.
    fn sheets_rebuild(&self, c: &Compute, network: Network, plan: &[Vec<usize>]) -> bool;

    /// The wallet's `.json` (`wallet_backup::wallet_json`).
    fn wallet_json(&self) -> String;

    /// Costs what `wallet_backup::sheet_wallet_on` costs. The text of the wallet's backup sheet;
    /// `held` leaves its address's code off, as the key waits for its backup.
    fn sheet(
        &self,
        c: &Compute,
        network: Network,
        slots: &[Option<Fingerprint>],
        held: bool,
    ) -> String;

    /// The text of the share a plan row holds (`wallet_backup::split_share`); `None` where the
    /// row makes none.
    fn split_share(&self, row: &[usize]) -> Option<String>;

    /// The text of the sheet of share `i` of `of` (`wallet_backup::sheet_share`).
    fn sheet_share(&self, i: usize, of: usize, share: &str) -> String;
}

/// The backup's and the restore's part where they are not built: no multisig config, no split
/// shares, no wallet file and no sheet text. The kinds that need them (`PublicFile::MultisigConfig`,
/// `PublicFile::SplitShares`, `PublicFile::WalletJson` and `PublicFile::BackupSheet`) are
/// not offered, so none of these answers is written into a file.
pub struct Unbuilt;

impl Backing for Unbuilt {
    fn has_multisig_config(&self) -> bool {
        false
    }

    fn checked_config(&self, _c: &Compute, _network: Network) -> Option<String> {
        None
    }

    fn splits(&self) -> bool {
        false
    }

    fn split_plan(&self, _n: usize, _m: usize, _omit: usize) -> Vec<Vec<usize>> {
        Vec::new()
    }

    fn sheets_rebuild(&self, _c: &Compute, _network: Network, _plan: &[Vec<usize>]) -> bool {
        false
    }

    fn wallet_json(&self) -> String {
        String::new()
    }

    fn sheet(
        &self,
        _c: &Compute,
        _network: Network,
        _slots: &[Option<Fingerprint>],
        _held: bool,
    ) -> String {
        String::new()
    }

    fn split_share(&self, _row: &[usize]) -> Option<String> {
        None
    }

    fn sheet_share(&self, _i: usize, _of: usize, _share: &str) -> String {
        String::new()
    }
}
