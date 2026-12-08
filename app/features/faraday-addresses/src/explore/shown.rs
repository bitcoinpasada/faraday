//! Explore's eyes (`main`'s `explore/shown.rs`): the key's own secret (its master seed and codex32
//! strings, where it has no words), its extended private keys (the root's and the account's) and
//! an address's private key, each behind its own eye. One press shows, the next hides; everything
//! is hidden when Explore opens. What an eye shows is made once, at the press that opens it, by the
//! reveal that names it, and wiped when it is hidden, at a step change, on a change of key, at Hide
//! and at a lock. A key's words and passphrase are lent from the store each frame, so only whether
//! their eye is open is kept.

use faraday_bip::bitcoin::bip32::{ChildNumber, DerivationPath};
use faraday_bip::keys::{Fingerprint, Network, WifAscii, XprivAscii};
use faraday_kernel::{AtLock, Holds, Public};
use faraday_keys::Held;
use faraday_text::Text;

use super::Tab;
use crate::path::{PAGE, account_of};

/// One eye.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Eye {
    /// The key's secret.
    Secret,
    /// The extended private keys of the root and of the explored account.
    Xprv,
    /// The private key of the address at the explored path.
    Wif,
    /// The private key of a listed address: its chain and index.
    Row(bool, u32),
}

/// What the eyes show now.
#[derive(Default)]
pub struct Shown {
    /// The key and network the secrets are of: another key or network drops them.
    of: Option<(Fingerprint, Network)>,
    secret: bool,
    seed: Option<Held<Vec<Text>>>,
    xprv: Option<(DerivationPath, Held<XprivAscii>, Held<XprivAscii>)>,
    wifs: Vec<(DerivationPath, Held<WifAscii>)>,
}

impl Shown {
    pub(crate) fn secret(&self) -> bool {
        self.secret
    }

    pub(crate) fn seed(&self) -> Option<&[Text]> {
        self.seed.as_deref().map(Vec::as_slice)
    }

    pub(crate) fn xprvs(&self) -> Option<(&DerivationPath, &str, &str)> {
        self.xprv
            .as_ref()
            .map(|(p, root, account)| (p, root.as_str(), account.as_str()))
    }

    pub(crate) fn wif(&self, path: &DerivationPath) -> Option<&str> {
        self.wifs
            .iter()
            .find(|(p, _)| p == path)
            .map(|(_, w)| w.as_str())
    }

    pub(crate) fn any(&self) -> bool {
        self.secret || self.xprv.is_some() || !self.wifs.is_empty()
    }

    /// Makes `of` the key shown for: what was shown for another is dropped.
    pub(crate) fn for_key(&mut self, of: (Fingerprint, Network)) {
        if self.of != Some(of) {
            *self = Shown {
                of: Some(of),
                ..Shown::default()
            };
        }
    }

    pub(crate) fn set_secret(&mut self, seed: Option<Held<Vec<Text>>>) {
        self.secret = true;
        self.seed = seed;
    }

    pub(crate) fn close_secret(&mut self) {
        self.secret = false;
        self.seed = None;
    }

    pub(crate) fn xprv_open(&self) -> bool {
        self.xprv.is_some()
    }

    pub(crate) fn set_xprv(
        &mut self,
        at: DerivationPath,
        root: Held<XprivAscii>,
        a: Held<XprivAscii>,
    ) {
        self.xprv = Some((at, root, a));
    }

    pub(crate) fn close_xprv(&mut self) {
        self.xprv = None;
    }

    /// The address key at `at` opened or closed, `made` the key when it opens.
    pub(crate) fn toggle_wif(
        &mut self,
        at: DerivationPath,
        made: impl FnOnce() -> Option<Held<WifAscii>>,
    ) {
        if let Some(k) = self.wifs.iter().position(|(p, _)| *p == at) {
            self.wifs.remove(k);
        } else if let Some(w) = made() {
            self.wifs.push((at, w));
        }
    }

    /// What a step change or a press keeps (`main`'s `prune`): on the Path page the account's
    /// extended keys only for the explored path and the address key only for the path; on the
    /// Addresses page the listed rows' keys alone; on Find nothing. `loaded` is the key and
    /// network of a key still loaded.
    pub(crate) fn prune(
        &mut self,
        loaded: Option<(Fingerprint, Network)>,
        tab: Tab,
        path: Option<DerivationPath>,
        list: (bool, u32),
    ) {
        if self.of.is_some() && self.of != loaded {
            *self = Shown::default();
            return;
        }
        match (tab, path) {
            (Tab::Path, Some(path)) => {
                let at = xprv_path(&path);
                if self.xprv.as_ref().is_some_and(|(p, ..)| *p != at) {
                    self.xprv = None;
                }
                self.wifs.retain(|(p, _)| *p == path);
            }
            (Tab::Addresses, Some(path)) => {
                self.close_secret();
                self.xprv = None;
                let Some(account) = account_of(&path) else {
                    self.wifs.clear();
                    return;
                };
                let (change, from) = list;
                let listed: Vec<DerivationPath> = (from..from.saturating_add(PAGE))
                    .map(|i| address_path(&account, change, i))
                    .collect();
                self.wifs.retain(|(p, _)| listed.contains(p));
            }
            (Tab::Path, None) => {
                self.xprv = None;
                self.wifs.clear();
            }
            _ => *self = Shown::default(),
        }
    }

    /// Every secret gone.
    pub(crate) fn clear(&mut self) {
        *self = Shown::default();
    }
}

/// The path the account's extended private key is at: the account's, or the path itself where it
/// has none.
pub(crate) fn xprv_path(path: &DerivationPath) -> DerivationPath {
    account_of(path).unwrap_or_else(|| path.clone())
}

/// The path of the address at `change`/`index` of `account`.
pub(crate) fn address_path(account: &DerivationPath, change: bool, index: u32) -> DerivationPath {
    let level = |i: u32| ChildNumber::Normal { index: i };
    account.child(level(u32::from(change))).child(level(index))
}

impl AtLock for Shown {
    // No passphrase field.
    fn stick_arrived(&mut self) {}

    fn holds(&self) -> Holds {
        Holds::secret(self.any())
    }

    fn hide(&mut self) {
        self.clear();
    }

    fn at_lock(&mut self) {
        self.clear();
    }
}
