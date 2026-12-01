//! The Krux read's rules: what Open asks, what a late answer does and what a lock leaves.

use faraday_app_test::test_compute;
use faraday_kernel::AtLock;
use faraday_port::bytes::Bytes;

use crate::read::{Go, Landing, OpenFailure, Read, Stage};
use crate::rules::Code;

fn unhex(s: &str) -> Vec<u8> {
    (0..s.len() / 2)
        .map(|i| u8::from_str_radix(&s[2 * i..2 * i + 2], 16).unwrap_or(0))
        .collect()
}

/// Krux's own version 20 code of entropy 0x01..0x10 (`tools/vectors/kef/krux_codes.json`,
/// id "an id", count 10,000), and what it holds.
const CODE_20: &str =
    "05616e206964140000010b30557a9fc4e90e33587da2bce1cde64028e617b2d23a29538b47e56b2f7415";
const PLAIN_20: &str = "0102030405060708090a0b0c0d0e0f10";

fn read(count: u32) -> Read {
    Read::new(
        Code {
            version: 20,
            id: b"an id".to_vec(),
            count,
            wire: Vec::new(),
        },
        0,
    )
}

/// Invariant: A code made by Krux is read as one with its version, id and count from the header, and what it opens to, 16 bytes that are not text, goes the seed's way.
/// Regression: A Krux vector is read with another header or its entropy shown as a note.
/// Owner: app
#[test]
fn krux_s_own_code_is_read_and_its_entropy_is_a_seed() {
    let code = Code::of(&unhex(CODE_20)).expect("a Krux code");
    assert_eq!(
        (code.version, code.count, code.id.as_slice()),
        (20, 10_000, &b"an id"[..])
    );
    let mut r = Read::new(code, 0);
    let Go::Open(t) = r.open(&faraday_text::secret::SecretText::new()) else {
        panic!("open asks")
    };
    let got = r.opened(t, Ok(Bytes::new(unhex(PLAIN_20))), test_compute());
    assert!(matches!(got, Some((_, Some(Landing::Seed)))));
}

/// Invariant: A count above 550,000 needs a second Open, and nothing is asked before it.
/// Regression: One press starts a PBKDF2 of millions of rounds.
/// Owner: app
#[test]
fn a_count_above_what_krux_writes_needs_a_second_open() {
    let mut r = read(600_000);
    assert_eq!(r.open(&faraday_text::secret::SecretText::new()), Go::Nothing);
    assert_eq!(r.stage(), Stage::Ask);
    assert!(matches!(r.open(&faraday_text::secret::SecretText::new()), Go::Open(_)));
}

/// Invariant: A stopped job's late answer is never applied, and a wrong passphrase form tries the next one.
/// Regression: A seal or open stopped by Cancel still shows its contents.
/// Owner: app
#[test]
fn a_stopped_opens_late_answer_is_dropped() {
    let mut r = read(10_000);
    let Go::Open(t) = r.open(&faraday_text::secret::SecretText::new()) else {
        panic!("open asks")
    };
    assert!(r.stop());
    let late = r.opened(t, Ok(Bytes::new(b"a note".to_vec())), test_compute());
    assert!(late.is_none());
    assert_eq!(r.stage(), Stage::Ask);
    assert!(r.shown.is_none());
    let Go::Open(t) = r.open(&faraday_text::secret::SecretText::new()) else {
        panic!("open asks")
    };
    let wrong = r.opened(t, Err(OpenFailure::Wrong), test_compute());
    assert!(matches!(wrong, Some((Go::Nothing, None))));
    assert!(r.failed);
}

/// Invariant: A lock leaves nothing of the read: the passphrase typed and the contents shown are gone.
/// Regression: A lock leaves the opened note or the typed passphrase in the state.
/// Owner: app
#[test]
fn a_lock_empties_the_passphrase_and_the_contents() {
    let mut r = read(10_000);
    let Go::Open(t) = r.open(&faraday_text::secret::SecretText::new()) else {
        panic!("open asks")
    };
    let _ = r.opened(t, Ok(Bytes::new(b"a plain note".to_vec())), test_compute());
    assert!(r.holds().typed);
    r.at_lock();
    assert!(!r.holds().typed);
    assert!(r.shown.is_none());
}
