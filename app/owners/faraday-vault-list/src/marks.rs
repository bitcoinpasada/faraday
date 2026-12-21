//! The vault marks of Vaults' pane (`docs/SESSION-PANE.md` §2, Vaults' mode): while exactly one
//! vault is open, what it holds of each session key and wallet, read in the vault owner's update
//! and never while drawing. The pane draws them on its rows; the list gives them as row marks.

use faraday_bip::keys::Fingerprint;
use faraday_bip::policy::WalletPolicy;
use faraday_crypto::work::Compute;
use faraday_kernel::session::Read;
use faraday_kernel::{Edits, KeyId, WalletId};
use faraday_keys::vault::{OpenVaults, VaultId};
use faraday_vault::records::{field, kind};

/// What the one open vault holds of a session key or wallet.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum VaultMark {
    /// The vault holds it: a key's words or seed with its passphrase, or none for a key with
    /// none; a wallet's descriptor.
    InVault,
    /// The vault holds a key's words or seed without its passphrase, or with one it does not
    /// have.
    Words,
    /// The vault does not hold it.
    NotSaved,
}

/// The marks as read: none while no vault or more than one is open.
#[derive(Default)]
pub struct Marks {
    /// The vault, its version, the session's edits and whether it was writable, when read.
    read: Option<(VaultId, u64, Edits, bool)>,
    /// Whether the vault can be written: Save is offered only then.
    writable: bool,
    /// Each session key with its fingerprint, its mark and whether a vault can hold it (it has
    /// words or seed bytes).
    keys: Vec<(KeyId, Fingerprint, VaultMark, bool)>,
    /// Each session wallet with its mark.
    wallets: Vec<(WalletId, VaultMark)>,
}

impl Marks {
    /// Costs a parse of the vault's wallet records and of each key record's words, but only
    /// after the vault or the session changed since the last read. `one` is the open vault where
    /// exactly one is open; with none the marks go.
    pub fn read(
        &mut self,
        c: &Compute,
        store: &OpenVaults,
        one: Option<VaultId>,
        session: &dyn Read,
    ) {
        let Some(id) = one else {
            *self = Marks::default();
            return;
        };
        let writable = store.read_only(id).is_none();
        let now = (id, store.version(id), session.edits(), writable);
        if self.read == Some(now) {
            return;
        }
        let wallets: Vec<_> = store
            .records(id)
            .of(kind::WALLET)
            .filter_map(|(_, r)| r.public_text(field::WALLET))
            .filter_map(|t| WalletPolicy::parse_any(c, t).ok())
            .map(|p| p.same_text())
            .collect();
        self.wallets = session
            .wallets()
            .iter()
            .map(|w| {
                let same = w.policy.same_text();
                let held = wallets.iter().any(|t| **t == *same);
                (
                    w.id,
                    if held {
                        VaultMark::InVault
                    } else {
                        VaultMark::NotSaved
                    },
                )
            })
            .collect();
        let keys = session.keys();
        self.keys = session
            .key_ids()
            .into_iter()
            .filter_map(|key| {
                let fp = session.key(key)?.fingerprint;
                let k = keys.position(fp)?;
                let holds = |with_pass: bool| {
                    store
                        .records(id)
                        .of(kind::KEY)
                        .any(|(i, r)| store.key_record_holds(c, keys, id, (i, r), k, with_pass))
                };
                let mark = if holds(true) {
                    VaultMark::InVault
                } else if holds(false) {
                    VaultMark::Words
                } else {
                    VaultMark::NotSaved
                };
                // A key of a master xprv alone has neither: no key record can be made of it.
                let savable = keys.has_words(k) || keys.holds_seed_bytes(k);
                Some((key, fp, mark, savable))
            })
            .collect();
        self.writable = writable;
        self.read = Some(now);
    }

    /// Each session key's handle, fingerprint, mark and whether a vault can hold it, while one
    /// vault is open.
    pub fn keys(&self) -> impl Iterator<Item = (KeyId, Fingerprint, VaultMark, bool)> + '_ {
        self.keys.iter().copied()
    }

    /// The keys that carry Save: not held by the one open vault, one a vault can hold, and the
    /// vault can be written (`main`'s `key_save`).
    pub fn saves(&self) -> impl Iterator<Item = (KeyId, Fingerprint)> + '_ {
        self.keys
            .iter()
            .filter(|(_, _, mark, savable)| {
                self.writable && *savable && *mark == VaultMark::NotSaved
            })
            .map(|(id, fp, _, _)| (*id, *fp))
    }

    /// Each session wallet's handle and mark, while one vault is open.
    pub fn wallets(&self) -> impl Iterator<Item = (WalletId, VaultMark)> + '_ {
        self.wallets.iter().copied()
    }

    /// A lookup. Whether the one open vault can be written.
    pub fn writable(&self) -> bool {
        self.writable
    }
}

// Public facts only, read again from the vault and the session at each update: a lock, which
// closes every vault, leaves none to read.
faraday_kernel::plain_at_lock!(Marks);
