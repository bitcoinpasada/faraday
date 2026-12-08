//! The wipe of faraday-qr's secret type, under the leak allocator (07 §6.2, F336).
#![allow(
    clippy::disallowed_methods,
    reason = "a leak test copies the secret it plants, to name the form it looks for"
)]

use faraday_leak_scan::Leak;
use faraday_qr::specter::Collector;

#[global_allocator]
static LEAK: Leak = Leak::new();

/// Invariant: a Specter `Collector` wipes the parts of the animated code it collected when it drops.
/// Regression: a `Collector`'s part stopped being a wiping `Text`, so a scanned seed's parts stayed in their blocks.
/// Owner: domain
#[test]
fn a_dropped_specter_collector_wipes_its_parts() {
    let body = "qzpry9x8gf2tvdw0s3jn54khce6mua7lqzpry9x8gf2tvdw0s3jn54khce6mua7l";
    assert!(Leak::wiped(body.as_bytes(), || {
        let mut collector = Collector::default();
        collector.add(1, 2, body);
        collector
    }));
}
