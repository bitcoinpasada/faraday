//! Which files Check a signer takes for its two cards by itself, and when a file is one it holds
//! (`docs/SIGNER-CHECK.md` §3).

use faraday_app_test::test_compute;
use faraday_kernel::FileId;
use faraday_text::Text;

use super::{PSBT, PSBT_ADDED, SIGNER_SENT, SIGNER_SIGNED};
use crate::signer::side::{Seen, default_pair, raw_bytes, same_bytes, sent_for};

/// These PSBTs as the files of Files, in order.
fn files(texts: &[&str]) -> Vec<Seen> {
    let seen = |(n, text): (usize, &&str)| {
        let id = FileId::minted(u32::try_from(n).unwrap_or(0));
        let bytes = text.trim().as_bytes();
        Seen::of(test_compute(), id, Text::of("a.psbt"), bytes).expect("a PSBT")
    };
    texts.iter().enumerate().map(seen).collect()
}

/// Invariant: Two PSBTs of one transaction are taken for Sent, the one with fewer signatures, and Returned; where a third copy, a second such pair or an equal count leaves a doubt, none is taken.
/// Regression: The first two files were taken whatever else Files holds, so a check read as clean for a pair the person did not mean.
/// Owner: app
#[test]
fn a_pair_is_taken_only_where_one_can_be_meant() {
    let (sent, signed) = (SIGNER_SENT, SIGNER_SIGNED);
    let pair = |texts: &[&str]| default_pair(&files(texts));
    assert_eq!(pair(&[sent, PSBT, signed]), Some((0, 2)));
    assert_eq!(pair(&[signed, sent]), Some((1, 0)));
    assert_eq!(pair(&[sent, signed, sent]), None);
    assert_eq!(pair(&[sent, sent]), None);
    assert_eq!(pair(&[sent, signed, PSBT, PSBT]), None);
}

/// Invariant: From a returned file, Sent is the one other copy with fewer signatures, else the one file that spends an input of it; with two such copies none is taken.
/// Regression: The first copy with fewer signatures was taken for Sent though another stands beside it.
/// Owner: app
#[test]
fn sent_is_taken_only_where_one_file_can_be_it() {
    let (sent, signed) = (SIGNER_SENT, SIGNER_SIGNED);
    assert_eq!(sent_for(&files(&[PSBT, signed, sent]), 1), Some(2));
    assert_eq!(sent_for(&files(&[sent, signed, sent]), 1), None);
    assert_eq!(sent_for(&files(&[sent, signed]), 0), None);
    let bumped = files(&[PSBT, sent, PSBT_ADDED]);
    assert_eq!(sent_for(&bumped, 2), Some(0));
}

/// Invariant: A base64 file is the same file as the bytes it holds, whatever its padding and with a line break at its end, and a file of other bytes is not.
/// Regression: The bound that spares a decode counts the padding wrong, so a file still in Files is said to have changed.
/// Owner: app
#[test]
fn a_base64_file_is_the_same_as_its_bytes() {
    let raw = raw_bytes(SIGNER_SENT.trim().as_bytes());
    assert!(raw.starts_with(b"psbt\xff"));
    for cut in 0..3 {
        let kept = &raw[..raw.len() - cut];
        let text = faraday_bip::base64::encode(kept);
        assert!(same_bytes(format!("{text}\n").as_bytes(), kept), "{cut}");
        assert!(!same_bytes(text.as_bytes(), &raw[..raw.len() - cut - 1]));
    }
    assert!(same_bytes(&raw, &raw));
}
