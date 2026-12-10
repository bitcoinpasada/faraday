//! Fingerprints, key origins and derivation paths (`faraday_bip::origin`) against BIP-32's test
//! vectors, BIP-380's key origin vectors and rust-bitcoin's `bip32` types, an implementation
//! Faraday did not write.

use std::str::FromStr;

use bitcoin::bip32::{self, DerivationPath, Xpub};
use faraday_bip::origin::{self, Fingerprint, KeyOrigin, MAX_PATH_STEPS, Path};
use faraday_bip::policy::PolicyKey;

use crate::bip32::VECTORS;

/// BIP-380's "Extended public key" vector, the key its origin examples are written on.
const XPUB: &str = "xpub6ERApfZwUNrhLCkDtcHTcxd75RbzS1ed54G1LkBUHQVHQKqhMkhgbmJbZRkrgZw4koxb5JaHWkY4ALHY2grBGRjaDMzQLcgJvLJuZZvRcEL";

/// Invariant: Every path of BIP-32's test vectors reads as the path rust-bitcoin reads, and is written back as the vector writes it (`h`) and as a screen writes it (`'`).
/// Regression: A path reads to other steps than another implementation's, or is written with another mark or head than the screens and descriptors use.
/// Owner: domain
#[test]
fn bip32_vector_paths_read_and_write_as_rust_bitcoin_reads_them() {
    let mut checked = 0;
    for v in VECTORS {
        for (text, _, _) in v.chain {
            let ours = Path::from_str(text).unwrap();
            let theirs = DerivationPath::from_str(text).unwrap();
            assert_eq!(ours.as_derivation_path(), &theirs, "{text}");
            assert_eq!(format!("{ours:#}"), *text);
            let screen = if theirs.is_empty() {
                "m".to_string()
            } else {
                format!("m/{theirs}")
            };
            assert_eq!(ours.to_string(), screen, "{text}");
            assert_eq!(Path::from_str(&screen).unwrap(), ours, "{screen}");
            checked += 1;
        }
    }
    // The vectors list 17 paths.
    assert_eq!(checked, 17, "the vectors were read");
}

/// Invariant: A fingerprint reads from eight hex digits of either case and is written as eight lower-case ones, as rust-bitcoin reads and writes BIP-32's key identifiers.
/// Regression: A fingerprint written upper case, cut short or padded, or read as other bytes, so that two screens show one master differently.
/// Owner: domain
#[test]
fn bip32_vector_fingerprints_read_and_write_as_rust_bitcoin_does() {
    for v in VECTORS {
        for (_, xpub, _) in v.chain {
            let key = Xpub::from_str(xpub).unwrap();
            for theirs in [key.fingerprint(), key.parent_fingerprint] {
                let text = theirs.to_string();
                let ours: Fingerprint = text.parse().unwrap();
                assert_eq!(ours, Fingerprint::from(theirs));
                assert_eq!(ours.to_string(), text);
                assert_eq!(bip32::Fingerprint::from(ours), theirs);
                assert_eq!(text.to_ascii_uppercase().parse::<Fingerprint>(), Ok(ours));
            }
        }
    }
    // Vector 1's master, which its first child names as its parent.
    let m = Xpub::from_str(VECTORS[0].chain[0].1).unwrap();
    assert_eq!(Fingerprint::from(m.fingerprint()).to_string(), "3442193e");
    for bad in [
        "3442193",
        "3442193e0",
        "3442193g",
        " 3442193e",
        "3442193e ",
        "",
    ] {
        assert_eq!(
            bad.parse::<Fingerprint>(),
            Err(origin::Error::Fingerprint),
            "{bad:?}"
        );
    }
}

/// Invariant: BIP-380's valid key origins read, with either hardened mark or both, to rust-bitcoin's path, and are written with lower-case hex and every hardened step `h`.
/// Regression: A key origin a descriptor may carry is refused, or is written back in another form than the descriptors Faraday writes.
/// Owner: domain
#[test]
fn bip380_valid_key_origins_read_and_write_one_way() {
    // Not one of BIP 380's own: an upper-case fingerprint and a mix of steps.
    let upper: KeyOrigin = "[DEADBEEF/1/2'/3/4']".parse().unwrap();
    assert_eq!(upper.to_string(), "[deadbeef/1/2h/3/4h]");
    for (text, written) in [
        ("[deadbeef/0h/0h/0h]", "[deadbeef/0h/0h/0h]"),
        ("[deadbeef/0'/0'/0']", "[deadbeef/0h/0h/0h]"),
        ("[deadbeef/0'/0h/0']", "[deadbeef/0h/0h/0h]"),
        ("[deadbeef/0h/1h/2h]", "[deadbeef/0h/1h/2h]"),
        ("[deadbeef/0h/1h/2]", "[deadbeef/0h/1h/2]"),
        ("[deadbeef]", "[deadbeef]"),
    ] {
        let read: KeyOrigin = text.parse().unwrap();
        assert_eq!(read.to_string(), written, "{text}");
        let inner = &text[1..text.len() - 1];
        let path = inner
            .split_once('/')
            .map_or("m".to_string(), |(_, p)| format!("m/{p}"));
        assert_eq!(
            read.path,
            DerivationPath::from_str(&path).unwrap(),
            "{text}"
        );
        assert_eq!(written.parse::<KeyOrigin>(), Ok(read), "{written}");
    }
}

/// Invariant: BIP-380's invalid key origins are refused: a wildcard or an empty step in the origin, a fingerprint of other than eight hex digits, an `H`, `f` or `-` step, a step at or above 2^31, two origins.
/// Regression: A malformed origin is read as a master and path the coordinator did not state, and the device checks keys against a guessed origin.
/// Owner: domain
#[test]
fn bip380_invalid_key_origins_are_refused() {
    for (text, why) in [
        ("[deadbeef/0h/0h/0h/*]", origin::Error::Path),
        ("[deadbeef/0h/0h/0h/]", origin::Error::Path),
        ("[deadbef/0h/0h/0h]", origin::Error::Fingerprint),
        ("[deadbeeef/0h/0h/0h]", origin::Error::Fingerprint),
        ("[deadbeef/0f/0f/0f]", origin::Error::Path),
        ("[deadbeef/-0/-0/-0]", origin::Error::Path),
        ("[deadbeef/0H/0H/0H]", origin::Error::Path),
        ("[deadbeef/2147483648]", origin::Error::Index),
        ("[deadbeef/2147483648h]", origin::Error::Index),
        ("[deadbeef/1aa]", origin::Error::Path),
        ("[gaaaaaaa]", origin::Error::Fingerprint),
        ("[aaaaaaaa][aaaaaaaa]", origin::Error::Fingerprint),
        ("aaaaaaaa]", origin::Error::Path),
        ("[deadbeef/m/0h]", origin::Error::Path),
    ] {
        assert_eq!(text.parse::<KeyOrigin>(), Err(why), "{text}");
    }
    // The highest index both ways is read.
    let top: KeyOrigin = "[deadbeef/2147483647h/2147483647]".parse().unwrap();
    assert_eq!(top.to_string(), "[deadbeef/2147483647h/2147483647]");
}

/// Invariant: A wallet's key is read through the one origin reader: BIP-380's origins on a key are taken, the invalid ones refused, and a step with a sign or a leading zero, which rust-bitcoin's own reader takes, is refused as the strictest of Faraday's readers refused it.
/// Regression: A descriptor's key is read with an origin one of Faraday's readers would refuse, so that one wallet reads on one screen and not another.
/// Owner: domain
#[test]
fn a_descriptor_key_reads_its_origin_one_way() {
    let key = PolicyKey::parse(&format!("[d34db33f/44'/0h/0']{XPUB}")).unwrap();
    assert_eq!(
        key.key_text().as_str(),
        format!("[d34db33f/44h/0h/0h]{XPUB}")
    );
    assert_eq!(key.fingerprint().unwrap().to_string(), "d34db33f");
    for origin in [
        "[d34db33f/44H/0h/0h]",
        "[d34db33f/044h/0h/0h]",
        "[d34db33f/+44h/0h/0h]",
        "[d34db33f/]",
        "[d34db33f/m/44h]",
        "[d34db33/44h]",
    ] {
        assert!(
            PolicyKey::parse(&format!("{origin}{XPUB}")).is_err(),
            "{origin}"
        );
    }
    // rust-bitcoin takes the sign and the leading zero.
    assert!(DerivationPath::from_str("044h/+0h").is_ok());
}

/// Invariant: A path of the most steps a key is derived along is derivable and one more is not; a hardened path is built only from indexes below 2^31.
/// Regression: A path longer than any wallet's is derived, or an index at 2^31 is taken as a hardened step.
/// Owner: domain
#[test]
fn a_path_holds_its_limits() {
    let steps = vec![0u32; MAX_PATH_STEPS];
    assert!(Path::hardened(&steps).unwrap().derivable());
    let longer = vec![0u32; MAX_PATH_STEPS + 1];
    assert!(!Path::hardened(&longer).unwrap().derivable());
    assert_eq!(Path::hardened(&[1 << 31]), Err(origin::Error::Index));
    assert_eq!(
        Path::hardened(&[84, 0, 0]).unwrap().to_string(),
        "m/84'/0'/0'"
    );
    assert_eq!(
        format!(
            "{:#}",
            Path::hardened(&[84, 0, 0])
                .unwrap()
                .and_normal(&[0, 5])
                .unwrap()
        ),
        "m/84h/0h/0h/0/5"
    );
    assert_eq!(Path::from_str("m").unwrap(), Path::master());
    for bad in ["", "M/84h", "84h", "m/84h/", "m//84h", "/84h"] {
        assert!(Path::from_str(bad).is_err(), "{bad:?}");
    }
}

/// Invariant: A key origin is written with `h` marks, with `'` marks on request, and, read from a file's own fields, with each step's mark as the file wrote it and the fingerprint in lower case; a head of `m/`, a bare `/` or none is taken off a file's path, and only one.
/// Regression: One writer for every origin writes `h` where a file's `'` used to pass through, so an exported key or wallet changes its text.
/// Owner: domain
#[test]
fn an_origin_is_written_with_the_mark_its_writer_keeps() {
    let o = KeyOrigin::from_str("[D34DB33F/48'/0h/0'/2h]").unwrap();
    assert_eq!(o.to_string(), "[d34db33f/48h/0h/0h/2h]");
    assert_eq!(o.with_apostrophes().to_string(), "[d34db33f/48'/0'/0'/2']");
    let read = KeyOrigin::as_read("D34DB33F", "48'/0h/0'/2h").unwrap();
    assert_eq!(read.to_string(), "[d34db33f/48'/0h/0'/2h]");
    assert_eq!(read.origin, o);
    assert_eq!(
        KeyOrigin::as_read("d34db33f", "").unwrap().to_string(),
        "[d34db33f]"
    );
    for bad in ["48'/+0'", "48'/00'", "48H", "m/48'", "48'/"] {
        assert!(KeyOrigin::as_read("d34db33f", bad).is_err(), "{bad}");
    }
    assert!(KeyOrigin::as_read("d34db33", "48'").is_err());
    for (text, steps) in [
        ("m/48'/0'", "48'/0'"),
        ("/48'/0'", "48'/0'"),
        ("48'/0'", "48'/0'"),
        ("m", ""),
        ("m/", ""),
        ("/", ""),
        ("mm//48'", "mm//48'"),
        ("m//48'", "/48'"),
    ] {
        assert_eq!(origin::steps_after_head(text), steps, "{text}");
    }
}
