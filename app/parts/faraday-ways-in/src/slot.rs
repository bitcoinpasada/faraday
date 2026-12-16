//! What Restore's slots want of a key: `main`'s `restore_refusal`, held where both Restore (which
//! knows the slots) and Add a key (which meets the key before anything loads) can read it. A
//! feature never depends on another feature, so the rule is a part's.

use core::str::FromStr;

use faraday_bip::bitcoin::bip32::{DerivationPath, Xpub};
use faraday_bip::keys::Fingerprint;
use faraday_bip::policy::{PolicyKey, WalletPolicy};
use faraday_kernel::Public;
use faraday_text::Text;

/// One slot of a described wallet: the fingerprint its key names and, where the description gives
/// them, the path and the whole extended public key (both public, as text).
#[derive(Public, PartialEq, Eq)]
pub struct SlotKey {
    /// The fingerprint the slot's key names.
    pub fingerprint: Fingerprint,
    /// The path and the extended public key of the slot.
    pub key: Option<(Text, Text)>,
}

impl SlotKey {
    /// The slot of one key of a wallet's policy: its whole key at its own path. `None` for a key
    /// that names no fingerprint or no path.
    #[must_use]
    pub fn of(key: &PolicyKey) -> Option<SlotKey> {
        let (fingerprint, path) = (key.fingerprint()?, key.path()?);
        // As `DerivationPath` reads it back: `m`, then each step.
        let at = faraday_text::text!("{}", faraday_bip::origin::Path::from(path));
        Some(SlotKey {
            fingerprint,
            key: Some((at, faraday_text::text!("{}", key.xpub()))),
        })
    }
}

/// What a key must be to be taken for the open slot.
#[derive(Public, PartialEq, Eq, Default)]
pub enum Wants {
    /// Nothing is checked: the key is not for a slot, or the wallet is made and no key added now
    /// is one of its seeds.
    #[default]
    Any,
    /// A described wallet: the key must be one of its slots' keys, the whole extended key at the
    /// slot's path, not its four-byte fingerprint alone.
    Described(Vec<SlotKey>),
    /// A wallet made from the seeds: a key already taken is taken again as it is; a new one needs
    /// a slot with room.
    Seeds {
        /// The fingerprints of the seeds taken so far.
        taken: Vec<Fingerprint>,
        /// A slot is still empty.
        room: bool,
    },
}

/// Why a key is not taken for the slot.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Refusal {
    /// A described wallet has no such key.
    NotAKey,
    /// Every slot is filled.
    EverySlot,
}

/// A seed's extended public key at a path, where it can be worked out.
pub type KeyAt<'a> = dyn Fn(&DerivationPath) -> Option<Xpub> + 'a;

impl Wants {
    /// A key of the loaded wallet `policy`: one of its keys, all of it. A silent payments
    /// wallet's one key is the seed its two halves were derived from, named by its fingerprint.
    /// A key with no origin is no seed's, so none is taken for it.
    #[must_use]
    pub fn wallet(policy: &WalletPolicy) -> Wants {
        Wants::Described(match policy.silent() {
            Some(silent) => vec![SlotKey {
                fingerprint: silent.fingerprint,
                key: None,
            }],
            None => policy.keys().iter().filter_map(SlotKey::of).collect(),
        })
    }

    /// Whether anything is checked.
    #[must_use]
    pub fn checks(&self) -> bool {
        !matches!(self, Wants::Any)
    }

    /// Whether a typo in the passphrase is caught: the key it makes is refused. Not while any
    /// seed is taken (no check, or a slot with room), where the typo is only another key.
    #[must_use]
    pub fn tells_a_typo(&self) -> bool {
        match self {
            Wants::Any => false,
            Wants::Described(_) => true,
            Wants::Seeds { room, .. } => !room,
        }
    }

    /// Why the seed of fingerprint `fp` is not taken, if it is not. `key_at` gives the seed's
    /// extended public key at a path: a slot of its fingerprint is its slot only when the slot's
    /// key is that key, all of it. Without it the fingerprint finds the slot and the key is
    /// matched once it is loaded.
    #[must_use]
    pub fn refusal(&self, fp: Fingerprint, key_at: Option<&KeyAt<'_>>) -> Option<Refusal> {
        match self {
            Wants::Any => None,
            Wants::Described(slots) => {
                let ours = slots.iter().any(|s| {
                    s.fingerprint == fp
                        && match (key_at, s.key.as_ref()) {
                            (Some(at), Some((path, xpub))) => {
                                let (Ok(path), Ok(xpub)) =
                                    (DerivationPath::from_str(path), Xpub::from_str(xpub))
                                else {
                                    return false;
                                };
                                at(&path).is_some_and(|x| {
                                    x.public_key == xpub.public_key
                                        && x.chain_code == xpub.chain_code
                                })
                            }
                            _ => true,
                        }
                });
                (!ours).then_some(Refusal::NotAKey)
            }
            Wants::Seeds { taken, room } => {
                (!taken.contains(&fp) && !room).then_some(Refusal::EverySlot)
            }
        }
    }
}
