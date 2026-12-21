//! The mutation sweep of the hex reader (docs/spec/07-tests.md §7.4).

use faraday_crypto::hex::{decode_exact, decode_into, decode_vec};
use faraday_test_support::sweep;

/// Invariant: No damaged hex text makes the hex reader panic, and its three readers agree on what any text spells.
/// Regression: A length or a buffer size worked out from the text indexes past the end of the bytes it fills.
/// Owner: domain
#[test]
fn hostile_hex_decode() {
    sweep(
        "hex_decode",
        &[
            include_bytes!("../../../../fuzz/corpus/hex_decode/hex16.txt"),
            include_bytes!("../../../../fuzz/corpus/hex_decode/mixed.txt"),
        ],
        |bytes| {
            let Ok(text) = core::str::from_utf8(bytes) else {
                return;
            };
            let vec = decode_vec(text);
            let mut buf = vec![0u8; text.len() / 2 + 1];
            let into = decode_into(text, &mut buf);
            assert_eq!(into, vec.as_ref().map(Vec::len));
            let one = decode_exact::<1>(text).map(|a| a.to_vec());
            let sixteen = decode_exact::<16>(text).map(|a| a.to_vec());
            assert_eq!(one, vec.clone().filter(|v| v.len() == 1));
            assert_eq!(sixteen, vec.filter(|v| v.len() == 16));
        },
    );
}
