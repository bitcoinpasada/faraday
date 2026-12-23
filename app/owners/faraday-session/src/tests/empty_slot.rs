//! The one key slot of a wallet with no key here: what Add a key on the wallet's row asks for.

use faraday_bip::keys::Fingerprint;
use faraday_bip::policy::WalletPolicy;
use faraday_kernel::session::one_empty_slot;

/// Invariant: A wallet with one key slot empty asks for that slot's key, whole; with two empty, or with none, it asks for no one key.
/// Regression: The first of two empty slots asked for, so the other of the wallet's missing keys is refused; or a key held taken as the slot that is empty.
/// Owner: app
#[test]
fn one_slot_is_asked_for_only_where_one_is_empty() {
    let compute = faraday_app_test::test_compute();
    let Ok(policy) = WalletPolicy::parse(compute, super::TWO_OF_THREE_POLICY) else {
        panic!("the 2 of 3 does not read");
    };
    let fps: Vec<Fingerprint> = policy
        .keys()
        .iter()
        .filter_map(|k| k.fingerprint())
        .collect();
    let [a, b, c] = fps[..] else {
        panic!("three keys with their origins");
    };
    let slot = one_empty_slot(&policy, |fp| fp == a || fp == c);
    assert!(slot.is_some() && slot == policy.keys()[1].stated());
    assert!(slot.is_some_and(|(fp, ..)| fp == b));
    assert!(one_empty_slot(&policy, |fp| fp == a).is_none(), "two empty");
    assert!(one_empty_slot(&policy, |_| true).is_none(), "none empty");
}
