//! The mutation sweeps of the crate's parsers (docs/spec/07-tests.md §7.4).

use faraday_qr::cbor::Value;
use faraday_qr::{Assembler, Step, classify_text, envelope, registry, specter, transaction_hex};
use faraday_test_support::sweep;

/// Invariant: No damaged numbered part makes the part reader panic.
/// Regression: The part numbers are sliced out of the frame at a fixed place past its end.
/// Owner: domain
#[test]
fn hostile_qr_specter() {
    sweep(
        "qr_specter",
        &[include_bytes!(
            "../../../../fuzz/faraday/corpus/qr_specter/part.txt"
        )],
        |bytes| {
            if let Ok(text) = std::str::from_utf8(bytes) {
                let _ = specter::parse(text);
            }
        },
    );
}

/// Invariant: No damaged registry message, read as any of the types the registry reads, makes it panic.
/// Regression: A key path's components or an account's outputs are indexed past what the message holds.
/// Owner: domain
#[test]
fn hostile_ur_registry() {
    const TYPES: [&str; 8] = [
        "psbt",
        "crypto-hdkey",
        "crypto-account",
        "crypto-output",
        "hdkey",
        "account-descriptor",
        "output-descriptor",
        "crypto-seed",
    ];
    sweep(
        "ur_registry",
        &[
            include_bytes!("../../../../fuzz/faraday/corpus/ur_registry/account.bin"),
            include_bytes!("../../../../fuzz/faraday/corpus/ur_registry/hdkey.bin"),
            include_bytes!("../../../../fuzz/faraday/corpus/ur_registry/output-pkh.bin"),
        ],
        |bytes| {
            let Some((&first, cbor)) = bytes.split_first() else {
                return;
            };
            let _ = registry::read(TYPES[usize::from(first) % TYPES.len()], cbor);
            let _ = Value::decode(cbor);
        },
    );
}

/// Invariant: No damaged scanned text, fed to the assembler line by line or whole, read as an envelope, a transaction or text, makes it panic.
/// Regression: A BBQr header's count or an envelope's field is read past the end of the text.
/// Owner: domain
#[test]
fn hostile_qr_assembler() {
    sweep(
        "qr_assembler",
        &[
            include_bytes!("../../../../fuzz/faraday/corpus/qr_assembler/envelope.txt"),
            include_bytes!("../../../../fuzz/faraday/corpus/qr_assembler/transaction-hex.txt"),
            include_bytes!("../../../../fuzz/faraday/corpus/qr_assembler/bbqr-zlib-psbt.txt"),
        ],
        |bytes| {
            let _ = envelope::looks_like(bytes);
            let _ = envelope::unpack(bytes);
            let Ok(text) = std::str::from_utf8(bytes) else {
                return;
            };
            let mut assembler = Assembler::default();
            for line in text.lines() {
                if let Step::Done(_) = assembler.feed(line) {
                    assembler = Assembler::default();
                }
            }
            let _ = Assembler::default().feed(text);
            let _ = classify_text(text);
            let _ = transaction_hex(text);
        },
    );
}
