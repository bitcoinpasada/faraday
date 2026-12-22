//! KEF as a person or a Krux device would notice it (`docs/KEF.md` §14): Krux's own codes open, in
//! all twelve versions; versions 20 and 5 make codes that open again and match Krux's byte for
//! byte, and no other version is written; what Krux refuses to write is refused, and a count of
//! 100,000,000 stops when told. What is a code at all is `faraday-codec`'s to say.

use faraday_crypto::work::Compute;
use faraday_kef::*;

fn compute() -> Compute {
    Compute::new(faraday_crypto::work::Hooks {
        count: |_| {},
        stop: || false,
        progress: |_, _| {},
    })
}

fn unhex(s: &str) -> Vec<u8> {
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap())
        .collect()
}

/// Krux's own test data.
fn vectors() -> serde_json::Value {
    serde_json::from_str(include_str!("../../../../tools/vectors/kef/vectors.json")).unwrap()
}

/// Codes made by Krux's own code for every version (`krux_codes.json`), under [`KEY`].
fn krux_codes() -> serde_json::Value {
    serde_json::from_str(include_str!(
        "../../../../tools/vectors/kef/krux_codes.json"
    ))
    .unwrap()
}

/// Krux's code of version `v` for the plaintext it names `name`.
pub fn krux_code(v: u8, name: &str) -> Vec<u8> {
    unhex(
        krux_codes()["codes"][v.to_string()][name]["code"]
            .as_str()
            .unwrap(),
    )
}

/// `code` with its version byte changed to `v`.
pub fn reversioned(code: &[u8], v: u8) -> Vec<u8> {
    let mut out = code.to_vec();
    out[1 + usize::from(code[0])] = v;
    out
}

fn open_vector(v: &serde_json::Value, passphrase: &str) -> Result<Opened, OpenError> {
    let env = unwrap(&unhex(v["envelope"].as_str().unwrap())).unwrap();
    open(&compute(), passphrase.as_bytes(), &env, &mut |_| true)
}

pub const KEY: [u8; 32] = [7; 32];

fn iv_for(v: u8) -> Vec<u8> {
    (0..spec_of(v).unwrap().iv_len() as u8)
        .map(|i| i.wrapping_mul(37).wrapping_add(11))
        .collect()
}

fn seal_k(plain: &[u8], v: u8) -> Result<Vec<u8>, SealError> {
    seal_with_key(&KEY, plain, v, b"an id", 10_000, &iv_for(v))
}

fn open_k(bytes: &[u8]) -> Result<Opened, OpenError> {
    open_with_key(&KEY, &unwrap(bytes).unwrap())
}

/// Invariant: Krux's published encrypted seeds open to their entropy under their passphrases.
/// Regression: The key is worked out with the passphrase and the id swapped, or with the count's quotient in place of the count.
/// Owner: domain
#[test]
fn the_codes_krux_publishes_open_to_their_entropy() {
    for name in ["ctr", "gcm"] {
        let v = &vectors()[name];
        let got = open_vector(v, v["passphrase"].as_str().unwrap()).unwrap();
        let want = unhex(v["plaintext"].as_str().unwrap());
        assert_eq!(*got.plaintext, want, "{name}");
    }
}

/// Invariant: A code of any version with its last byte or a byte of its contents changed does not open.
/// Regression: One version's check is not compared, or is compared over fewer bytes than it has, so a damaged code opens as another seed.
/// Owner: domain
#[test]
fn a_changed_byte_in_a_code_of_any_version_does_not_open() {
    for v in VERSIONS {
        let code = krux_code(v, "entropy32");
        let contents = 1 + usize::from(code[0]) + 4 + iv_for(v).len();
        for at in [contents, code.len() - 1] {
            let mut changed = code.clone();
            changed[at] ^= 1;
            assert_eq!(
                open_k(&changed).err(),
                Some(OpenError::Failed),
                "version {v}, byte {at}"
            );
        }
    }
}

/// Invariant: Krux's version 5 code opens under its passphrase, and under a wrong one that passes its three-byte check gives the bytes Krux gets.
/// Regression: The check is compared over another number of bytes than Krux writes, so its codes do not open or its known false pass is reported as a failure.
/// Owner: domain
#[test]
fn krux_version_5_code_opens_and_a_wrong_passphrase_that_passes_gives_other_bytes() {
    let v = vectors();
    for case in ["right", "wrong_that_passes"] {
        let passphrase = v["grind"][case]["passphrase"].as_str().unwrap();
        let got = open_vector(&v["grind"], passphrase).unwrap();
        let want = match case {
            "right" => b"I'm 16 raw bytes".to_vec(),
            _ => unhex(v["grind"][case]["plaintext"].as_str().unwrap()),
        };
        assert_eq!(*got.plaintext, want, "{case}");
    }
}

/// Invariant: A code Krux made in any of the twelve versions opens to its contents, and versions 20 and 5 are written as Krux writes them, byte for byte, or refused where Krux refuses.
/// Regression: One version's mode, padding, check or compression is not Krux's, so a seed encrypted on a Krux does not open, or Faraday's code does not open there.
/// Owner: domain
#[test]
fn every_version_opens_a_code_krux_made_and_the_two_written_match_it() {
    let all = krux_codes();
    for v in VERSIONS {
        for (name, entry) in all["codes"][v.to_string()].as_object().unwrap() {
            let plain = unhex(entry["plain"].as_str().unwrap());
            let code = entry["code"].as_str().map(unhex);
            if let Some(code) = &code {
                let got = open_k(code).unwrap();
                assert_eq!(*got.plaintext, plain, "version {v}, {name}");
                assert!(!got.retried);
            }
            if WRITTEN_VERSIONS.contains(&v) {
                assert_eq!(seal_k(&plain, v).ok(), code, "version {v}, {name}");
            }
        }
    }
}

/// Invariant: No version but 20 and 5 is written.
/// Regression: A version Faraday only reads is let through to be written, with a mode it does not seal in.
/// Owner: domain
#[test]
fn only_versions_20_and_5_are_written() {
    for v in VERSIONS.iter().filter(|v| !WRITTEN_VERSIONS.contains(v)) {
        assert_eq!(
            seal_k(&[1, 2, 3, 4], *v),
            Err(SealError::Refused(Refusal::Version)),
            "{v}"
        );
    }
}

/// Invariant: Contents version 5 cannot hold, two equal blocks or a NUL at the end, are refused with the version that can, and so are empty contents and an IV of the wrong length.
/// Regression: Equal blocks are looked for only side by side, or before the padding, so a code shows that part of its contents repeats.
/// Owner: domain
#[test]
fn what_krux_refuses_to_write_is_refused_and_names_a_version_that_works() {
    let apart = [[5; 16], [6; 16], [5; 16]].concat();
    assert_eq!(seal_k(&apart, 5), Err(SealError::Duplicate { instead: 20 }));
    assert_eq!(
        seal_k(&[1, 2, 3, 0], 5),
        Err(SealError::NulEnd { instead: 20 })
    );
    assert_eq!(seal_k(&[], 20), Err(SealError::Empty));
    assert_eq!(
        seal_with_key(&KEY, &[1; 16], 20, b"id", 10_000, &[0; 16]),
        Err(SealError::Iv)
    );
}

/// Invariant: An id of up to 252 bytes and every count Krux can state are read back as written, and a longer id or another count is refused.
/// Regression: A count that is no multiple of 10,000 is rounded to one, so the code's key cannot be worked out again.
/// Owner: domain
#[test]
fn ids_and_counts_are_written_as_krux_writes_them() {
    let sealed = |id: &[u8], count| seal_with_key(&KEY, &[1; 16], 20, id, count, &[0; 12]);
    for (id, count) in [
        (&[][..], 10_000),
        (&[4; 252], 10_001),
        (b"id", 16_777_215),
        (b"id", 100_000_000),
    ] {
        let env = unwrap(&sealed(id, count).unwrap()).unwrap();
        assert_eq!((&env.id[..], env.count), (id, count));
    }
    assert_eq!(
        sealed(&[0; 253], 100_000),
        Err(SealError::Refused(Refusal::IdLength))
    );
    for count in [0, 9_999, 16_777_216] {
        assert_eq!(
            sealed(b"id", count),
            Err(SealError::Refused(Refusal::Count)),
            "{count}"
        );
    }
}

/// Invariant: A code whose encrypted part is missing or is not whole blocks is refused as it is read.
/// Regression: The part is handed to the cipher as it is, which takes whole blocks alone.
/// Owner: domain
#[test]
fn a_code_with_part_of_a_block_is_refused() {
    let code = krux_code(5, "entropy16");
    assert_eq!(unwrap(&code[..code.len() - 1]), Err(Refusal::Payload));
    let header = 1 + usize::from(code[0]) + 4;
    assert_eq!(unwrap(&code[..header]), Err(Refusal::Payload));
}

/// Invariant: Hex in mixed case, which Krux does not write or read, is not taken for a code.
/// Regression: Hex is read without its case being looked at.
/// Owner: domain
#[test]
fn hex_in_mixed_case_is_not_a_code() {
    use faraday_codec::kef::{Form, encode};
    let hex = encode(Form::Hex, &krux_code(20, "entropy16")).unwrap();
    assert!(recognize(hex.as_bytes()).is_some());
    // One letter of the case the rest is not in.
    let letter = hex.find(|c: char| c.is_ascii_alphabetic()).unwrap();
    let mut mixed = hex.into_bytes();
    mixed[letter] ^= 0x20;
    assert!(mixed.iter().any(u8::is_ascii_lowercase) && mixed.iter().any(u8::is_ascii_uppercase));
    assert!(recognize(&mixed).is_none());
}

/// `data`, NUL-padded, in AES-256-ECB under [`KEY`], as a writer other than Faraday would.
fn ecb(data: &[u8]) -> Vec<u8> {
    use aes::cipher::{BlockCipherEncrypt, KeyInit};
    let cipher = aes::Aes256::new_from_slice(&KEY).unwrap();
    let mut data = data.to_vec();
    data.resize(data.len().next_multiple_of(16), 0);
    let mut out = Vec::new();
    for chunk in data.chunks(16) {
        let mut block = aes::Block::try_from(chunk).unwrap();
        cipher.encrypt_block(&mut block);
        out.extend_from_slice(&block);
    }
    out
}

/// Invariant: A code whose contents end in a NUL, from a writer that skipped Krux's rule, opens whole, and the person is told.
/// Regression: The NUL is stripped with the padding and never put back, so the code does not open.
/// Owner: domain
/// Version 5 is NUL-padded, with a check over the version, the contents and the key.
#[test]
fn a_plaintext_that_ends_in_nul_opens_from_a_writer_that_skipped_the_rule() {
    use sha2::{Digest, Sha256};
    let plain = [9u8, 8, 7, 6, 5, 4, 3, 2, 1, 0];
    let check = Sha256::digest([&[5], &plain[..], &KEY].concat());
    let payload = [&ecb(&plain)[..], &check[..3]].concat();
    let code = faraday_codec::kef::wrap(b"id", 5, 10_000, &payload).unwrap();
    let got = open_k(&code).unwrap();
    assert_eq!(*got.plaintext, plain);
    assert!(got.retried);
}

/// Invariant: A code whose hidden check ends in a NUL, from a writer that skipped Krux's rule, opens whole, and the person is told.
/// Regression: The byte the check lost to the padding is taken from the contents and not given back.
/// Owner: domain
/// Version 0 is NUL-padded, with 16 bytes of a check hidden after the contents.
#[test]
fn a_hidden_check_ending_in_nul_opens_from_a_writer_that_skipped_the_rule() {
    use sha2::{Digest, Sha256};
    let (plain, check) = (0u16..)
        .map(|n| [n as u8, (n >> 8) as u8, 7, 7])
        .map(|plain| (plain, Sha256::digest(plain)))
        .find(|(_, check)| check[15] == 0)
        .unwrap();
    let payload = ecb(&[&plain[..], &check[..16]].concat());
    let code = faraday_codec::kef::wrap(b"id", 0, 10_000, &payload).unwrap();
    let got = open_k(&code).unwrap();
    assert_eq!(*got.plaintext, plain);
    assert!(got.retried);
}

/// Invariant: A compressed code opens up to 100 KiB of contents, and one byte more does not open.
/// Regression: The contents are inflated to their end before their size is looked at, so a small code fills the device's memory.
/// Owner: domain
#[test]
fn a_code_that_inflates_past_100_kib_does_not_open() {
    // Krux sealed the deflated bytes as version 15's plaintext; read as version 16 (compressed) they
    // are the stream: same key, same layout, same check.
    let all = krux_codes();
    let read = |name: &str| {
        let code = unhex(all[name]["code"].as_str().unwrap());
        open_k(&reversioned(&code, 16)).map(|got| got.plaintext.len())
    };
    assert_eq!(read("inflate_at").ok(), Some(INFLATE_LIMIT));
    assert_eq!(read("inflate_over").err(), Some(OpenError::Failed));
}

/// Invariant: Opening a code that states 100,000,000 rounds stops as soon as it is told to.
/// Regression: The key is worked out in one go, so a hostile code holds the device for hours.
/// Owner: domain
#[test]
fn a_count_of_100_million_stops_when_told() {
    let code = seal_with_key(&KEY, &[1; 16], 20, b"id", 100_000_000, &[0; 12]).unwrap();
    let mut calls = 0;
    let out = open(&compute(), b"pw", &unwrap(&code).unwrap(), &mut |_| {
        calls += 1;
        calls < 4
    });
    assert_eq!(out.err(), Some(OpenError::Cancelled));
    assert_eq!(calls, 4);
}

/// Invariant: A code made under a passphrase opens under it and under no other.
/// Regression: Making a code works its key out from other fields than opening it does, so no code Faraday makes opens again.
/// Owner: domain
#[test]
fn a_code_made_with_a_passphrase_opens_with_it_only() {
    let c = compute();
    let plain: Vec<u8> = (200..232).collect();
    for v in WRITTEN_VERSIONS {
        let iv = iv_for(v);
        let how = sealing(v, 10_001, &iv);
        let code = seal(&c, b"correct horse", &plain, &how, &mut |_| true).unwrap();
        let env = unwrap(&code).unwrap();
        let got = open(&c, b"correct horse", &env, &mut |_| true).unwrap();
        assert_eq!(*got.plaintext, plain, "version {v}");
        assert_eq!(
            open(&c, b"correct horsf", &env, &mut |_| true).err(),
            Some(OpenError::Failed),
            "version {v}"
        );
    }
}

/// Invariant: A passphrase with an accent is tried as typed and in each other form a keyboard may have given it, and one without is tried once.
/// Regression: Only the typed form is tried, so a code made where é is one character does not open where it is typed as two.
/// Owner: domain
#[test]
fn a_passphrase_with_an_accent_is_tried_in_each_form() {
    let forms = |text: &str| -> Vec<String> {
        reading_passphrases(text)
            .iter()
            .map(|form| String::from_utf8(form.to_vec()).unwrap())
            .collect()
    };
    assert_eq!(forms("plain"), ["plain"]);
    assert_eq!(forms("caf\u{e9}"), ["caf\u{e9}", "cafe\u{301}"]);
    // Typed half one way and half the other: a third form.
    assert_eq!(
        forms("\u{e9}e\u{301}"),
        ["\u{e9}e\u{301}", "\u{e9}\u{e9}", "e\u{301}e\u{301}"]
    );
}

/// Invariant: Version 5 is offered beside version 20 only for contents of at most 32 bytes that it can hold.
/// Regression: Version 5 is offered for contents that end in a NUL or repeat a block, and the seal then refuses.
/// Owner: domain
#[test]
fn version_5_is_offered_only_for_what_it_can_hold() {
    let distinct: Vec<u8> = (1..=33).collect();
    assert_eq!(suggest_versions(&distinct[..32]), [20, 5]);
    assert_eq!(suggest_versions(&distinct), [20]);
    assert_eq!(suggest_versions(&[5; 32]), [20]);
    assert_eq!(suggest_versions(&[1, 2, 0]), [20]);
    assert!(suggest_versions(&[]).is_empty());
}

fn sealing<'a>(version: u8, count: u32, iv: &'a [u8]) -> Sealing<'a> {
    Sealing {
        version,
        id: b"id",
        count,
        iv,
    }
}

/// Invariant: A code that cannot be made, for its passphrase, count, version, id, contents or IV, is refused before any time is spent on its key.
/// Regression: A check is left to the end of the work, so a person waits out the rounds to be refused.
/// Owner: domain
#[test]
fn what_cannot_be_written_is_refused_before_any_work() {
    let c = compute();
    let iv = [0u8; 12];
    let mut calls = 0;
    let mut refused = |pass: &[u8], plain: &[u8], how: Sealing<'_>| {
        seal(&c, pass, plain, &how, &mut |_| {
            calls += 1;
            false
        })
        .unwrap_err()
    };
    let good = sealing(20, 10_000, &iv);
    // None, a letter outside ASCII, a control character, one more than 200.
    for pass in [&b""[..], b"caf\xc3\xa9", b"tab\t", &[b'x'; 201]] {
        assert_eq!(refused(pass, &[1; 16], good), SealError::Passphrase);
    }
    let long_id = Sealing {
        id: &[1; 253],
        ..good
    };
    for (plain, how, why) in [
        (
            &[1; 16][..],
            sealing(20, COUNT_KRUX_MAX + 1, &iv),
            SealError::Refused(Refusal::Count),
        ),
        (
            &[1; 16],
            sealing(21, 10_000, &iv),
            SealError::Refused(Refusal::Version),
        ),
        (&[1; 16], long_id, SealError::Refused(Refusal::IdLength)),
        (&[], good, SealError::Empty),
        (&[1; 16], sealing(20, 10_000, &[0; 16]), SealError::Iv),
        (
            &[3; 32],
            sealing(5, 10_000, &[]),
            SealError::Duplicate { instead: 20 },
        ),
    ] {
        assert_eq!(refused(b"fine", plain, how), why);
    }
    // The longest passphrase and the top of what Krux writes are taken, and the work begins.
    let top = sealing(20, COUNT_KRUX_MAX, &iv);
    assert_eq!(refused(&[b'x'; 200], &[1; 16], top), SealError::Cancelled);
    assert_eq!(calls, 1, "no round was run for a refusal");
}
