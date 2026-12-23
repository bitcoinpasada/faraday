//! A key keeps the public facts of one Seed XOR set and one SLIP-39 set
//! its seed was split into (`docs/VAULT.md` §7): never a part or a share;
//! one set of each kind per key; they go into its vault records, come
//! back when the key loads from one, and a record without them loads as
//! it always did.
#![allow(
    clippy::disallowed_methods,
    reason = "tests and examples mint their own work token and keys; library code does not"
)]

use std::collections::BTreeSet;

use faraday_bip::keys::Network;
use faraday_crypto::work::Compute;
use faraday_keys::vault::{self, OpenVaults};
use faraday_keys::{Keys, Part, Reveal};
use faraday_vault::Cost;
use faraday_vault::records::field;
use faraday_vault::slip39::{Group, Slip39Facts};
use faraday_vault::xor::XorFacts;

#[expect(
    clippy::disallowed_methods,
    reason = "a mint: faraday-keys' tests, which cannot reach faraday-core's testkit"
)]
fn compute() -> Compute {
    Compute::new(faraday_crypto::work::Hooks {
        count: ignore,
        stop: || false,
        progress: |_, _| {},
    })
}

fn ignore(_: faraday_crypto::work::Work) {}

fn halves() -> XorFacts {
    XorFacts {
        parts: vec![[1, 2, 3, 4], [5, 6, 7, 8]],
    }
}

fn quorum() -> Slip39Facts {
    Slip39Facts {
        identifier: 0x1234,
        exponent: 1,
        threshold: 1,
        groups: vec![Group {
            threshold: 2,
            count: 3,
            made: 0b011,
        }],
        prints: Vec::new(),
    }
}

fn with_key(c: &Compute) -> Keys {
    let mut keys = Keys::on(Network::Mainnet, true);
    keys.add_seed(c, &[7u8; 16], "Savings").expect("a key");
    keys
}

fn record_of(
    c: &Compute,
    keys: &Keys,
    without: &[u8],
) -> faraday_keys::Held<faraday_vault::Record> {
    keys.key_record(c, 0, None, false, without, Reveal::VaultEntry(Part::Words))
        .expect("a seed key has a record")
}

/// Invariant: A key holds one Seed XOR set and one SLIP-39 set at most, each only of facts the vault can hold, and one taken off leaves room for another.
/// Regression: A second set overwrites the first, so the key's record names parts that were never written down.
/// Owner: domain
#[test]
fn a_key_keeps_one_set_of_each_kind_and_a_second_is_refused() {
    let c = compute();
    let mut keys = with_key(&c);
    assert!(keys.set_xor(0, Some(halves())));
    assert!(keys.set_slip39(0, Some(quorum())));
    assert!(!keys.set_xor(
        0,
        Some(XorFacts {
            parts: vec![[9; 4]; 3]
        })
    ));
    assert!(!keys.set_slip39(
        0,
        Some(Slip39Facts {
            exponent: 2,
            ..quorum()
        })
    ));
    assert_eq!(keys[0].xor, Some(halves()));
    assert_eq!(keys[0].slip39, Some(quorum()));
    // Facts that are not a set.
    assert!(!with_key(&c).set_xor(
        0,
        Some(XorFacts {
            parts: vec![[1; 4]]
        })
    ));
    // Taking the set off leaves room for another.
    assert!(keys.set_xor(0, None));
    assert!(keys.set_xor(
        0,
        Some(XorFacts {
            parts: vec![[9; 4]; 3]
        })
    ));
}

/// Invariant: A key's Seed XOR and SLIP-39 facts are written in its vault record as public fields, left out when the person leaves them out, and come back when the key loads from the vault.
/// Regression: The record drops a set's field, or the load reads the key without its sets.
/// Owner: domain
#[test]
fn the_vault_record_keeps_the_sets_and_they_load_back_with_the_key() {
    let c = compute();
    let mut keys = with_key(&c);
    keys.set_xor(0, Some(halves()));
    keys.set_slip39(0, Some(quorum()));
    let record = record_of(&c, &keys, &[]);
    assert!(record.field(field::KEY_XOR).is_some());
    // Left out when the person leaves the field out.
    let bare = record_of(&c, &keys, &[field::KEY_XOR, field::KEY_SLIP39]);
    assert!(bare.field(field::KEY_XOR).is_none() && bare.field(field::KEY_SLIP39).is_none());
    assert_eq!(keys[0].xor, Some(halves()), "the key keeps them");
    let file = vault::create(
        &c,
        [7u8; 16],
        "Test",
        Cost {
            memory_kib: 8192,
            passes: 1,
            lanes: 1,
        },
        "pass",
        &[7u8; vault::SEAL_RANDOM_LEN],
        None,
    )
    .unwrap();
    let mut store = OpenVaults::default();
    let (id, _) = store.unlock(&c, file, "pass").expect("opens");
    let at = store.insert(id, record).unwrap();
    let r = store.records(id).get(at).unwrap();
    // Public facts: readable without a reveal, and no part in them.
    assert!(r.public(field::KEY_XOR).is_some());
    assert!(r.public(field::KEY_SLIP39).is_some());
    let mut again = Keys::on(Network::Mainnet, true);
    let loaded = store.load_from_vault(
        &c,
        &mut again,
        id,
        &BTreeSet::from([at]),
        &Default::default(),
    );
    assert_eq!(loaded, vec![keys[0].fingerprint]);
    assert_eq!(again[0].xor, Some(halves()));
    assert_eq!(again[0].slip39, Some(quorum()));
}

/// Invariant: Make new parts replaces the Seed XOR set of a key that has one with facts the vault can hold, and refuses a key with none.
/// Regression: Replace sets a first set on a key that had none, or takes facts the layout cannot hold.
/// Owner: domain
#[test]
fn make_new_parts_replaces_a_keys_seed_xor_set() {
    let c = compute();
    let thirds = XorFacts {
        parts: vec![[9; 4], [10; 4], [11; 4]],
    };
    let mut keys = with_key(&c);
    // A key with no set has nothing to replace; no such key either.
    assert!(!keys.replace_xor(0, thirds.clone()));
    assert!(keys.set_xor(0, Some(halves())));
    assert!(!keys.replace_xor(
        0,
        XorFacts {
            parts: vec![[1; 4]]
        }
    ));
    assert_eq!(keys[0].xor, Some(halves()));
    assert!(keys.replace_xor(0, thirds.clone()));
    assert_eq!(keys[0].xor, Some(thirds));
}
