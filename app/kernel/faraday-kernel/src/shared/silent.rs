//! A silent payments record against the session's loaded keys (`main`'s `silent/mod.rs`
//! `check_record`, `other_key_gives`): the one rule that decides whether a record's address may
//! be shown and used, and whether a vault item may write the record out. Here, below the
//! features, so that the silent page and the vault owners read one rule.

use faraday_bip::keys::Fingerprint;
use faraday_bip::silent_wallet::SilentWallet;
use faraday_crypto::work::Compute;
use crate::message::Public;
use faraday_keys::Keys;
use faraday_keys::silent::Receiver;

/// How a record stands against the loaded keys.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum RecordCheck {
    /// A loaded key with the record's fingerprint gives both its points at its account.
    Matches,
    /// A key contradicts it: no address, no labels, no scan key, no code.
    Differs,
    /// No loaded key has its fingerprint and none gives its points.
    Unchecked,
}

/// Costs two key derivations per loaded key with the record's fingerprint; where none has it, two
/// per loaded key of another fingerprint (four at an account other than 0). The record `w`
/// checked against the loaded keys, with the receiver of the key that gives both its points.
/// A match under the record's own fingerprint wins; a key of another fingerprint that gives its
/// points makes it differ.
pub fn check_record(
    c: &Compute,
    keys: &Keys,
    w: &SilentWallet,
) -> (RecordCheck, Option<Receiver>) {
    let mut differs = false;
    let mut own = false;
    for place in 0..keys.len() {
        let Some(info) = keys.info(place) else {
            continue;
        };
        if info.fingerprint != w.fingerprint {
            continue;
        }
        own = true;
        let Some(r) = keys.silent_receiver(c, place, w.account) else {
            continue;
        };
        if r.scan_public_key() == w.scan && r.spend_public_key() == w.spend {
            return (RecordCheck::Matches, Some(r));
        }
        differs = true;
    }
    if !own {
        differs = other_key_gives(c, keys, w).is_some();
    }
    let check = if differs {
        RecordCheck::Differs
    } else {
        RecordCheck::Unchecked
    };
    (check, None)
}

/// Costs `check_record`'s derivations. How the record `w` stands against the loaded keys, for
/// an owner that must not save or write out a record a loaded key contradicts (Vaults' Save,
/// `main`'s `vault_save_wallet`; a vault item's Save to a stick), without the receiver.
pub fn record_check(c: &Compute, keys: &Keys, w: &SilentWallet) -> RecordCheck {
    check_record(c, keys, w).0
}

/// Costs two key derivations per loaded key (four at an account other than 0). The fingerprint
/// of the first loaded key that gives both of the record's points, at its account or at account
/// 0, while the record states a fingerprint that no loaded key has.
fn other_key_gives(c: &Compute, keys: &Keys, w: &SilentWallet) -> Option<Fingerprint> {
    if keys.all().any(|k| k.fingerprint == w.fingerprint) {
        return None;
    }
    let gives = |place: usize, account: u32| {
        keys.silent_receiver(c, place, account)
            .is_some_and(|r| r.scan_public_key() == w.scan && r.spend_public_key() == w.spend)
    };
    (0..keys.len())
        .find(|&place| gives(place, w.account) || (w.account != 0 && gives(place, 0)))
        .and_then(|place| keys.info(place).map(|k| k.fingerprint))
}
