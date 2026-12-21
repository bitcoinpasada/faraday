//! The wipe of faraday-codec's secret types, under the leak allocator (07 §6.2, F336).
#![allow(
    clippy::disallowed_methods,
    reason = "a leak test copies the secret it plants, to name the form it looks for"
)]

use faraday_codec::ur::Encoder;
use faraday_codec::{Decoded, Ecc, Payload, PayloadKind, qr};
use faraday_crypto::work::Compute;
use faraday_leak_scan::Leak;
use zeroize::Zeroizing;

#[global_allocator]
static LEAK: Leak = Leak::new();

/// Invariant: a `QrMatrix` that drew a secret wipes its modules when it drops.
/// Regression: `QrMatrix`'s wipe on drop was removed, so a drawn SeedQR stayed in its block (main 3c3d24679).
/// Owner: domain
#[test]
fn a_dropped_qr_matrix_wipes_its_modules() {
    let c = Compute::unchecked();
    let digits = b"0123456789012345678901234567890123456789012345678901234567890123";
    let make = || qr::encode(&c, Payload::Numeric(digits), Ecc::Low).expect("a code");
    let m = make();
    let size = m.size();
    let mut form = vec![0u8; 16];
    for (j, byte) in form.iter_mut().enumerate() {
        for b in 0..8 {
            let i = (8 + j) * 8 + b;
            if m.module(i % size, i / size) {
                *byte |= 1 << b;
            }
        }
    }
    drop(m);
    assert!(Leak::wiped(&form, make));
}

/// Invariant: a multi-part UR `Encoder` wipes the fragments of the message it holds when it drops.
/// Regression: `Encoder`'s `Drop` stopped zeroizing its fragments, so a message being shown as a UR stayed in its blocks (main 3c3d24679).
/// Owner: domain
#[test]
fn a_dropped_ur_encoder_wipes_its_fragments() {
    let message: Vec<u8> = (0..96u8)
        .map(|i| i.wrapping_mul(37).wrapping_add(11))
        .collect();
    assert!(Leak::wiped(&message[8..24], || Encoder::bytes(
        &message, 64
    )
    .expect("an encoder")));
}

/// Invariant: a QR code read from a frame wipes its payload when it drops.
/// Regression: `Decoded`'s bytes stopped being a wiping buffer, so a SeedQR read by the camera stayed in its block.
/// Owner: domain
#[test]
fn a_dropped_decoded_code_wipes_its_payload() {
    let digits = b"193400180120116015011723090502140715078508930391";
    assert!(Leak::wiped(digits, || Decoded {
        bytes: Zeroizing::new(digits.to_vec()),
        kind: PayloadKind::SeedQr { words: 12 },
    }));
}
