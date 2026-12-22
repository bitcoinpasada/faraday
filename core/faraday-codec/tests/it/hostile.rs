//! The mutation sweeps of the crate's parsers, one for each fuzz target (07 §7.4), seeded from
//! the fuzz corpus. Each reads a case as its fuzz target does.

use faraday_test_support::sweep;

/// Each case as text, as the fuzz targets that take text read it.
fn as_text(bytes: &[u8], read: impl Fn(&str)) {
    if let Ok(text) = core::str::from_utf8(bytes) {
        read(text);
    }
}

/// Invariant: No damaged copy of a text file makes the address finder panic or hang.
/// Regression: A cut after a multi-byte character slices a token off a character boundary.
/// Owner: domain
#[test]
fn hostile_address_text() {
    sweep(
        "address_text",
        &[include_bytes!(
            "../../../../fuzz/corpus/address_text/link.txt"
        )],
        |b| {
            as_text(b, |t| {
                let _ = faraday_codec::address_text::find(t);
            })
        },
    );
}

/// Invariant: No damaged bitcoin: link makes the BIP-21 reader panic or hang.
/// Regression: A percent escape at the end of a value is read past the text's end.
/// Owner: domain
#[test]
fn hostile_bip21() {
    sweep(
        "bip21",
        &[include_bytes!(
            "../../../../fuzz/corpus/bip21/encoded-key.txt"
        )],
        |b| {
            as_text(b, |t| {
                let _ = faraday_codec::bip21::parse(t);
            })
        },
    );
}

/// Invariant: No damaged Lightning invoice makes the BOLT #11 reader panic or hang.
/// Regression: A field's stated length is taken without checking what is left of the invoice.
/// Owner: domain
#[test]
fn hostile_bolt11() {
    sweep(
        "bolt11",
        &[include_bytes!(
            "../../../../fuzz/corpus/bolt11/26-invalid.txt"
        )],
        |b| {
            as_text(b, |t| {
                let _ = faraday_codec::bolt11::decode(t);
            })
        },
    );
}

/// Invariant: No damaged Lightning offer makes the BOLT #12 reader panic or hang.
/// Regression: A record's length past the offer's end is read as far as it says.
/// Owner: domain
#[test]
fn hostile_bolt12() {
    sweep(
        "bolt12",
        &[include_bytes!(
            "../../../../fuzz/corpus/bolt12/25-invalid.txt"
        )],
        |b| {
            as_text(b, |t| {
                let _ = faraday_codec::bolt12::decode(t);
            })
        },
    );
}

/// Invariant: No damaged scanned payload makes the classifier panic or hang.
/// Regression: A kind's check slices the payload at a length it did not check.
/// Owner: domain
#[test]
fn hostile_classify() {
    sweep(
        "classify",
        &[
            include_bytes!("../../../../fuzz/corpus/classify/compactseedqr.bin"),
            include_bytes!("../../../../fuzz/corpus/classify/address.txt"),
        ],
        |b| {
            let _ = faraday_codec::classify(b);
        },
    );
}

/// Invariant: No damaged camera frame or picture makes the QR reader panic or hang.
/// Regression: A corner found at the frame's edge is followed off the picture.
/// Owner: domain
#[cfg(feature = "decode")]
#[test]
fn hostile_decode_luma() {
    sweep(
        "decode_luma",
        &[include_bytes!(
            "../../../../fuzz/corpus/decode_luma/rqrr-perspective-map.bin"
        )],
        |b| {
            // Two bytes for the frame's size, the rest its pixels, as the fuzz target reads them.
            let [w, h, rest @ ..] = b else {
                return;
            };
            let (width, height) = (usize::from(*w) % 256 + 1, usize::from(*h) % 256 + 1);
            let mut frame = vec![0u8; width * height];
            let n = rest.len().min(frame.len());
            frame[..n].copy_from_slice(&rest[..n]);
            let c = faraday_crypto::work::Compute::unchecked();
            let _ = faraday_codec::decode_luma(&c, width, height, &frame);
            let _ = faraday_codec::decode::decode_picture(&c, width, height, &frame);
        },
    );
}

/// Invariant: No damaged text makes the encodings reader panic or hang, in any mode.
/// Regression: A bech32 string's separator found at its end is split past it.
/// Owner: domain
#[test]
fn hostile_encodings() {
    use faraday_codec::encodings::{self, ReadAs};
    sweep(
        "encodings",
        &[include_bytes!(
            "../../../../fuzz/corpus/encodings/bech32.txt"
        )],
        |b| {
            as_text(b, |t| {
                let _ = encodings::read(t);
                let _ = encodings::from_hex(t);
                for as_ in ReadAs::ALL {
                    let _ = encodings::read_input(t, as_);
                }
            });
        },
    );
}

/// Invariant: No damaged file makes the reader of a file's text forms panic or hang.
/// Regression: An odd last byte of a UTF-16 text is read as half a unit past the end.
/// Owner: domain
#[test]
fn hostile_readings() {
    sweep(
        "readings",
        &[
            include_bytes!("../../../../fuzz/corpus/readings/utf16le.txt"),
            include_bytes!("../../../../fuzz/corpus/readings/latin1.txt"),
        ],
        |b| {
            let _ = faraday_codec::readings::readings(b);
            let _ = faraday_codec::readings::reads_as_text(b);
        },
    );
}

/// Invariant: No damaged SeedQR, in any wordlist, makes its readers panic or hang.
/// Regression: A digit group past the last word's place is written into the indices.
/// Owner: domain
#[test]
fn hostile_seedqr() {
    use faraday_bip::bip39::Language;
    use faraday_codec::seedqr;
    sweep(
        "seedqr",
        &[
            include_bytes!("../../../../fuzz/corpus/seedqr/english-entropy.bin"),
            include_bytes!("../../../../fuzz/corpus/seedqr/english-digits.bin"),
        ],
        |b| {
            // The first byte picks the wordlist, as the fuzz target reads it.
            let Some((&first, rest)) = b.split_first() else {
                return;
            };
            let lang = Language::ALL[usize::from(first) % Language::ALL.len()];
            let _ = seedqr::from_digits(rest, lang);
            let _ = seedqr::from_entropy(rest, lang);
        },
    );
}

/// Invariant: No damaged run of UR parts makes the UR decoder panic or hang.
/// Regression: A part's claimed fragment count sets aside memory before the part is checked.
/// Owner: domain
#[test]
fn hostile_ur_receive() {
    use faraday_codec::ur::{self, Decoder};
    sweep(
        "ur_receive",
        &[include_bytes!(
            "../../../../fuzz/corpus/ur_receive/part-1.txt"
        )],
        |b| {
            as_text(b, |t| {
                let _ = ur::is_ur(t);
                let mut one = Decoder::new();
                let _ = one.receive(t);
                let _ = one.progress();
                let _ = one.into_message();
                // Each line a part, as a scan hands them over.
                let mut many = Decoder::new();
                for part in t.split('\n') {
                    if matches!(many.receive(part), Ok(true)) {
                        break;
                    }
                }
                let _ = many.into_message();
            });
        },
    );
}

/// Invariant: No damaged single-part UR makes its reader panic or hang.
/// Regression: The CBOR inside a part states a length past its bytes and is read that far.
/// Owner: domain
#[test]
fn hostile_ur_single() {
    sweep(
        "ur_single",
        &[include_bytes!(
            "../../../../fuzz/corpus/ur_single/single-part.txt"
        )],
        |b| {
            as_text(b, |t| {
                let _ = faraday_codec::ur::decode_single(t);
            })
        },
    );
}
