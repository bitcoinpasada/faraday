//! The hostile-input sweep (`docs/spec/07-tests.md` §7.4), reading a case as the fuzz target `kef`
//! does: a code under a key already worked out, so that a damaged count runs no PBKDF2.

use faraday_kef::{INFLATE_LIMIT, open_with_key, recognize, seal_with_key, unwrap};

use crate::kef::{KEY, krux_code, reversioned};

/// Invariant: No damaged copy of an encrypted code makes its reader panic or hang, and no damaged compressed contents inflate past 100 KiB.
/// Regression: The length of a code's padding or of its check is taken off contents shorter than it.
/// Owner: domain
/// GCM's check stops every damaged compressed code before it is inflated, so a stream is also
/// damaged alone and sealed again: a seed's first byte says which way it is read.
#[test]
fn hostile_kef() {
    // One code of each mode and padding (ECB and NUL, CBC and PKCS #7, CTR), its padding damaged by
    // a change to the last block; and the stream of a compressed one.
    let mut seeds: Vec<Vec<u8>> = [0, 5, 11, 15]
        .iter()
        .map(|&v| [&[0], &krux_code(v, "text")[..]].concat())
        .collect();
    let compressed = reversioned(&krux_code(21, "text"), 20);
    let stream = open_with_key(&KEY, &unwrap(&compressed).unwrap()).unwrap();
    seeds.push([&[1], &stream.plaintext[..]].concat());
    let seeds: Vec<&[u8]> = seeds.iter().map(Vec::as_slice).collect();
    faraday_test_support::sweep("kef", &seeds, |case| match case.split_first() {
        Some((1, stream)) => {
            if let Ok(code) = seal_with_key(&KEY, stream, 20, b"id", 10_000, &[0; 12]) {
                let envelope = unwrap(&reversioned(&code, 21)).expect("a code made here");
                if let Ok(opened) = open_with_key(&KEY, &envelope) {
                    assert!(opened.plaintext.len() <= INFLATE_LIMIT);
                }
            }
        }
        Some((_, code)) => {
            let _ = recognize(code);
            if let Ok(envelope) = unwrap(code) {
                let _ = open_with_key(&KEY, &envelope);
            }
        }
        None => {}
    });
}
