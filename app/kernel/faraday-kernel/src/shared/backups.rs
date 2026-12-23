//! What the app's states say of the backups under way, for the screens that cannot read them: the
//! session's key details, the Lock sheet and Remove every key. The runtime fills it from
//! `AtLock::backups` and it is read through `Facts::backups` (03 §2.3). Public values only:
//! fingerprints, wallet ids and descriptor checksums.

use faraday_bip::keys::Fingerprint;
use faraday_text::Text;

use crate::handle::WalletId;
use crate::shared::session::WalletView;

/// The backups under way now.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Backups {
    copied: Vec<Fingerprint>,
    part_way: Vec<WalletId>,
    unwritten: Vec<Text>,
}

impl Backups {
    /// No backup under way.
    #[must_use]
    pub fn none() -> Backups {
        Backups::default()
    }

    /// The copy by hand of key `fp`, its passphrase included, is made and checked in the backup
    /// under way.
    pub fn add_copied(&mut self, fp: Fingerprint) {
        if !self.copied.contains(&fp) {
            self.copied.push(fp);
        }
    }

    /// The backup of `wallet` was begun and is not done.
    pub fn add_part_way(&mut self, wallet: WalletId) {
        self.part_way.push(wallet);
    }

    /// The backup of the wallet with this descriptor checksum waits for its sticks.
    pub fn add_unwritten(&mut self, checksum: &Text) {
        self.unwritten.push(checksum.clone());
    }

    /// Whether the copy by hand of key `fp` is checked: its words and, where it has one, its
    /// passphrase.
    #[must_use]
    pub fn copied(&self, fp: Fingerprint) -> bool {
        self.copied.contains(&fp)
    }

    /// Whether the backup of `wallet` was left part way: its checklist, or its sticks.
    #[must_use]
    pub fn part_way(&self, wallet: &WalletView) -> bool {
        self.part_way.contains(&wallet.id)
            || self
                .unwritten
                .iter()
                .any(|sum| sum.as_str() == wallet.policy.checksum())
    }

    /// Forget everything, before the next collection.
    pub fn clear(&mut self) {
        self.copied.clear();
        self.part_way.clear();
        self.unwritten.clear();
    }
}
