//! The wipe of faraday-pgp's secret type, under the leak allocator (07 §6.2, F336).
#![allow(
    clippy::disallowed_methods,
    reason = "a leak test copies the secret it plants, to name the form it looks for"
)]

use faraday_leak_scan::Leak;
use faraday_pgp::Key;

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
