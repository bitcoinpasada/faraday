//! A key or descriptor text far longer than any key can be is refused, not
//! worked through: the base58 decoder is quadratic, so each long case here
//! is long enough that reading it would not end in any useful time.
//!
//! A long key is refused with or without the length checks; only the time
//! tells them apart. So the refusal tests here are slow by design: a check
//! left off a route shows as a read that does not end before the run's own
//! time limit stops it.

use faraday_bip::descriptor::{descriptor_checksum, reads_as_descriptor};
use faraday_bip::miniscript::DescriptorPublicKey;
use faraday_bip::policy::{WalletPolicy, parse_script_descriptor};
use faraday_crypto::work::Compute;

const XPUB: &str = "xpub661MyMwAqRbcFtXgS5sYJABqqG9YLmC4Q1Rdap9gSE8NqtwybGhePY2gZ29ESFjqJoCu1Rupje8YtGqsefD265TMg7usUDFdp6W1EGMcet8";
const XPUB2: &str = "xpub68Gmy5EdvgibQVfPdqkBBCHxA5htiqg55crXYuXoQRKfDBFA1WEjWgP6LHhwBZeNK1VTsfTFUHCdrfp1bgwQ9xv5ski8PX9rL2dZXvgGDnw";
/// The generator point, compressed and uncompressed.
const G66: &str = "0279be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798";
const G130: &str = "0479be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798483ada7726a3c4655da4fbfc0e1108a8fd17b448a68554199c47d08ffb10d4b8";
/// A key of base58 characters this long is quadratic in all of it, so it
/// would not be read to its end in hours.
const LONG: usize = 1 << 20;
/// A tail of other characters after a key's valid start costs the start's
/// length times the tail's, so the tail is longer.
const LONG_TAIL: usize = 16 << 20;

fn c() -> Compute {
    Compute::unchecked()
}

fn long_xpub() -> String {
    format!("xpub{}", "F".repeat(LONG))
}

fn with_checksum(body: &str) -> String {
    format!(
        "{body}#{}",
        String::from_utf8(descriptor_checksum(body).unwrap().to_vec()).unwrap()
    )
}

/// Invariant: A descriptor with a key far longer than any key is refused at once by each reader that hands a descriptor to `miniscript`, the key's origin not counted toward its length.
/// Regression: A reader gives the text to `miniscript` without the length check, or counts only the origin, so the read does not end (seen as this test stopped by the run's time limit).
/// Owner: domain
///
/// Slow by design (see the module's note).
#[test]
fn a_descriptor_with_a_key_far_longer_than_any_key_is_refused() {
    let key = long_xpub();
    let text = format!("wpkh([00000000/84h/0h/0h]{key}/<0;1>/*)");
    assert!(!reads_as_descriptor(&c(), &text));
    assert!(WalletPolicy::from_descriptor(&c(), &text).is_err());
    assert!(parse_script_descriptor::<DescriptorPublicKey>(&c(), &text).is_err());
}

/// Invariant: The longest key forms a descriptor holds still read past the length checks: an uncompressed raw key, a hash, an extended key behind an origin with a multipath step, two keys in one script, each with and without a checksum.
/// Regression: The limit on one key's text is set below the longest real key, or a checksum's `#` is counted into the last key.
/// Owner: domain
#[test]
fn every_key_form_a_descriptor_holds_still_reads() {
    let sha = "ab".repeat(32);
    for body in [
        format!("wpkh([deadbeef/84h/0h/0h]{XPUB}/<0;1>/*)"),
        format!("pkh({G130})"),
        format!("wsh(multi(2,[deadbeef/48h/0h/0h/2h]{XPUB}/<0;1>/*,{XPUB2}/<0;1>/*))"),
        format!("wsh(and_v(v:pk({G66}),sha256({sha})))"),
    ] {
        assert!(reads_as_descriptor(&c(), &body), "{body}");
        assert!(reads_as_descriptor(&c(), &with_checksum(&body)), "{body}");
    }
}

/// Invariant: A descriptor of many keys reads, however long its whole text: the limit is on one key's text, not on the descriptor's.
/// Regression: The length check is applied to the whole text, so a large multisig wallet is refused.
/// Owner: domain
#[test]
fn a_descriptor_of_many_keys_reads() {
    let keys: Vec<String> = (0..20).map(|_| format!("{XPUB}/<0;1>/*")).collect();
    let body = format!("wsh(multi(2,{}))", keys.join(","));
    assert!(reads_as_descriptor(&c(), &body));
}

/// Invariant: Path indexes written with many leading zeros, in an origin and in a key's path, still read: neither counts toward the key's length.
/// Regression: The origin is no longer cut off before the key is measured, or the measure runs past the key's first `/`.
/// Owner: domain
#[test]
fn long_path_indexes_still_read() {
    let zeros = "0".repeat(2000);
    for body in [
        format!("wpkh([deadbeef/{zeros}84h/0h/0h]{XPUB})"),
        format!("wpkh({XPUB}/{zeros}1/*)"),
    ] {
        assert!(reads_as_descriptor(&c(), &body), "{}", &body[..40]);
        assert!(
            parse_script_descriptor::<DescriptorPublicKey>(&c(), &body).is_ok(),
            "{}",
            &body[..40]
        );
    }
}

/// Invariant: White space round a `tr()` of one `sortedmulti_a` leaf is trimmed before it is read, so however much of it there is, the text reads.
/// Regression: The length check is run on the text as given rather than on its `multi_a` twin, so the padding is measured as a key and the wallet is refused.
/// Owner: domain
#[test]
fn a_sorted_taproot_leaf_with_long_padding_still_reads() {
    let body = format!("tr({XPUB},sortedmulti_a(1,{XPUB2},{}))", &G66[2..]);
    assert!(reads_as_descriptor(&c(), &body));
    let padding = " ".repeat(2000);
    assert!(reads_as_descriptor(&c(), &format!("{body}{padding}")));
    assert!(reads_as_descriptor(&c(), &format!("{padding}{body}")));
}

/// Invariant: A key whose valid start is followed by a long tail is refused at once by the descriptor check and the script reader, with or without an origin.
/// Regression: One of the two routes hands the text to `miniscript` before measuring its keys, so the decoder sizes its work from the tail (seen as this test stopped by the run's time limit).
/// Owner: domain
///
/// A key that stops being base58 early is as far from reading as a long one,
/// and the decoder would still size its work from the whole of it, whichever
/// character follows the valid start. Slow by design (see the module's note).
#[test]
fn a_key_with_a_long_tail_is_refused() {
    let start = "2".repeat(1020);
    // Which tail characters are measured is the unit test of `tokens_fit`'s; here, one tail
    // shows that both routes measure before they read.
    let tail = ".".repeat(LONG_TAIL);
    for text in [
        format!("wsh(pk(xpub{start}{tail}))"),
        format!("wsh(pk([deadbeef/0h]xpub{start}{tail}/0))"),
    ] {
        assert!(!reads_as_descriptor(&c(), &text));
        assert!(parse_script_descriptor::<DescriptorPublicKey>(&c(), &text).is_err());
    }
}

/// Invariant: A long key inside a miniscript wallet's descriptor (Liana's shape) is refused at once, whether it is all key characters or ends in the `(` and `,` the descriptor is split on.
/// Regression: The miniscript route reads the keys before the length check, or splits on `(` and `,` so that the tail is not measured (seen as this test stopped by the run's time limit).
/// Owner: domain
///
/// Slow by design (see the module's note).
#[test]
fn a_long_key_inside_a_liana_shaped_descriptor_is_refused() {
    let start = "2".repeat(1020);
    for key in [
        long_xpub(),
        format!("xpub{start}{}", "(".repeat(LONG_TAIL)),
        format!("xpub{start}{}", ",".repeat(LONG_TAIL)),
    ] {
        let text =
            format!("wsh(or_d(pk({key}/<0;1>/*),and_v(v:pkh({XPUB2}/<0;1>/*),older(1000))))");
        assert!(WalletPolicy::from_descriptor(&c(), &text).is_err());
    }
}
