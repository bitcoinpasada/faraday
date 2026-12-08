//! The wipe of faraday-pgp's secret types, under the leak allocator (07 §6.2, F336).
#![allow(
    clippy::disallowed_methods,
    reason = "a leak test copies the secret it plants, to name the form it looks for"
)]

use faraday_leak_scan::Leak;
use faraday_pgp::{Key, Restored};
use zeroize::Zeroizing;

#[global_allocator]
static LEAK: Leak = Leak::new();

/// Invariant: a PGP `Key` wipes its primary and subkey seeds when it drops.
/// Regression: `Key` lost its `ZeroizeOnDrop`, so a dropped GPG key's seeds stayed in their block.
/// Owner: domain
#[test]
fn a_dropped_pgp_key_wipes_its_seeds() {
    let primary: [u8; 32] = core::array::from_fn(|i| (i as u8).wrapping_mul(7).wrapping_add(0x30));
    let subkey: [u8; 32] = core::array::from_fn(|i| 0xa0 ^ (i as u8).wrapping_mul(11));
    let make = |seed: [u8; 32]| Key {
        primary_seed: seed,
        created: 1_700_000_000,
        subkey_seed: subkey,
        subkey_created: 1_700_000_000,
        user_ids: Vec::new(),
        expiry: 0,
    };
    assert!(Leak::wiped(&primary, || make(primary)));
    assert!(Leak::wiped(&subkey, || make(primary)));
}

/// Invariant: a restored PGP key wipes its seeds and the revocation it keeps when it drops.
/// Regression: `Restored`'s revocation stopped being a wiping buffer, so a restored key's kept revocation stayed in its block.
/// Owner: domain
#[test]
fn a_dropped_restored_key_wipes_its_seeds_and_revocation() {
    let primary: [u8; 32] = core::array::from_fn(|i| (i as u8).wrapping_mul(5).wrapping_add(0x41));
    let revocation: Vec<u8> = (0..48u8)
        .map(|i| i.wrapping_mul(23).wrapping_add(0x17))
        .collect();
    let make = || Restored {
        key: Key {
            primary_seed: primary,
            created: 1_700_000_000,
            subkey_seed: [0x5a; 32],
            subkey_created: 1_700_000_000,
            user_ids: Vec::new(),
            expiry: 0,
        },
        certificate: Vec::new(),
        revocation: Zeroizing::new(revocation.clone()),
        revoked: None,
        certified_at: 1_700_000_000,
        set_aside: 0,
    };
    assert!(Leak::wiped(&primary, make));
    assert!(Leak::wiped(&revocation[8..40], make));
}
