//! The wipe of faraday-psbt's secret type, under the leak allocator (07 §6.2, F336).
#![allow(
    clippy::disallowed_methods,
    reason = "a leak test copies the secret it plants, to name the form it looks for"
)]

use faraday_leak_scan::Leak;
use faraday_psbt::MusigSession;

#[global_allocator]
static LEAK: Leak = Leak::new();

/// Invariant: a `MusigSession` wipes the seed its nonces are drawn from when it drops.
/// Regression: `MusigSession`'s `Drop` stopped zeroizing its seed, so a signing session's nonce seed stayed in its block.
/// Owner: domain
#[test]
fn a_dropped_musig_session_wipes_its_nonce_seed() {
    let seed: [u8; 32] = core::array::from_fn(|i| (i as u8).wrapping_mul(13).wrapping_add(0x51));
    let txid: bitcoin::Txid = "00".repeat(32).parse().expect("a txid");
    assert!(Leak::wiped(&seed, || MusigSession::new(txid, &seed)));
}
