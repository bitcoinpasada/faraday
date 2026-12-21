//! The mutation sweep of the crate's parser of typed entropy, for its fuzz target (07 §7.4),
//! seeded from the fuzz corpus and read as the target reads a case.

use faraday_test_support::sweep;

/// Invariant: No damaged copy of typed hex entropy makes the raw hex parser panic or hang.
/// Regression: An off-by-one in the digits kept reads past the 64 that a full entry holds.
/// Owner: domain
#[test]
fn hostile_raw_hex() {
    sweep(
        "raw_hex",
        &[
            include_bytes!("../../../../fuzz/corpus/raw_hex/hex32.txt"),
            include_bytes!("../../../../fuzz/corpus/raw_hex/hex64.txt"),
        ],
        |bytes| {
            if let Ok(text) = core::str::from_utf8(bytes) {
                let _ = faraday_entropy::RawHex::parse(text);
            }
        },
    );
}
