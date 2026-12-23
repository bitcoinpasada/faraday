//! A vault keeps a key's Seed XOR set and SLIP-39 set as plain facts and
//! no part or share (`docs/VAULT.md` §7): written and read in a key
//! record and in a file vault's custom data, refused when they are not a
//! set, and a key record without them reads as it always did.

use faraday_vault::contents::{
    Why, read_slip39_facts, read_xor_facts, write_slip39_facts, write_xor_facts,
};
use faraday_vault::records::{Fault, field, kind};
use faraday_vault::slip39::{Group, Slip39Facts, slip39_of};
use faraday_vault::xor::{XorFacts, xor_of};
use faraday_vault::{Record, slip39, xor};

fn key() -> Record {
    Record::new(kind::KEY).with(
        field::KEY,
        &faraday_vault::layouts::seed_payload(&[7; 16]).unwrap(),
    )
}

fn halves() -> XorFacts {
    XorFacts {
        parts: vec![[0xde, 0xad, 0xbe, 0xef], [1, 2, 3, 4], [0; 4]],
    }
}

fn two_groups() -> Slip39Facts {
    Slip39Facts {
        identifier: 0x7abc,
        exponent: 3,
        threshold: 2,
        groups: vec![
            Group {
                threshold: 2,
                count: 3,
                made: 0b101,
            },
            Group {
                threshold: 2,
                count: 16,
                made: 0x8000,
            },
        ],
        prints: Vec::new(),
    }
}

/// [`two_groups`] with the fingerprint of each of its three shares.
fn with_prints() -> Slip39Facts {
    Slip39Facts {
        prints: vec![[1, 2, 3, 4], [0xde, 0xad, 0xbe, 0xef], [0; 4]],
        ..two_groups()
    }
}

/// Invariant: A key record keeps a Seed XOR set as the count and fingerprint of its parts, in the bytes vaults already hold.
/// Regression: The saved layout changed on both the writing and the reading side, so sets already saved no longer read.
/// Owner: domain
#[test]
fn a_seed_xor_set_is_kept_as_its_parts_fingerprints_and_nothing_else() {
    let payload = xor::payload(&halves()).unwrap();
    assert_eq!(payload, b"\x03\xde\xad\xbe\xef\x01\x02\x03\x04\0\0\0\0");
    let r = key().with(field::KEY_XOR, &payload);
    assert_eq!(r.check(), Ok(()));
    assert_eq!(xor_of(r.field(field::KEY_XOR).unwrap()), Some(halves()));
}

/// Invariant: A key record keeps a SLIP-39 set as its identifier, exponent, thresholds, counts and the members made, in the bytes vaults already hold.
/// Regression: The mask of the members made was written in the other byte order, so another member was shown as made.
/// Owner: domain
#[test]
fn a_slip39_set_is_kept_as_its_public_facts_and_nothing_else() {
    let payload = slip39::payload(&two_groups()).unwrap();
    assert_eq!(
        payload,
        b"\xbc\x7a\x03\x02\x02\x02\x03\x05\x00\x02\x10\x00\x80"
    );
    let r = key().with(field::KEY_SLIP39, &payload);
    assert_eq!(r.check(), Ok(()));
    assert_eq!(
        slip39_of(r.field(field::KEY_SLIP39).unwrap()),
        Some(two_groups())
    );
}

/// Invariant: Facts that are no Seed XOR or SLIP-39 set are not written, and a key record whose bytes are cut short or miscounted is refused.
/// Regression: A threshold over the count was saved, so a set was shown that no number of shares recovers.
/// Owner: domain
#[test]
fn what_is_not_a_set_is_not_written_and_a_record_holding_it_is_refused() {
    let xor_bad = |parts: Vec<[u8; 4]>| XorFacts { parts };
    assert_eq!(xor::payload(&xor_bad(vec![[1; 4]])), None, "one part");
    assert_eq!(xor::payload(&xor_bad(vec![[1; 4]; 5])), None, "5 parts");
    let bad = |f: &dyn Fn(&mut Slip39Facts)| {
        let mut s = two_groups();
        f(&mut s);
        s
    };
    for facts in [
        bad(&|s| s.identifier = 0x8000),
        bad(&|s| s.exponent = 16),
        bad(&|s| {
            s.groups[0] = Group {
                threshold: 1,
                count: 3,
                made: 0b101,
            }
        }),
        bad(&|s| s.threshold = 3),
        bad(&|s| s.threshold = 0),
        bad(&|s| s.threshold = 1),
        bad(&|s| s.groups[0].threshold = 4),
        bad(&|s| s.groups[0].count = 17),
        bad(&|s| s.groups[0].made = 0b1000),
        bad(&|s| s.groups.clear()),
    ] {
        assert_eq!(slip39::payload(&facts), None, "{facts:?}");
    }
    // Bytes that are not the layout: a count that disagrees with the length.
    let r = key().with(field::KEY_XOR, b"\x03\x01\x02\x03\x04");
    assert_eq!(r.check(), Err(Fault::Value(kind::KEY, field::KEY_XOR)));
    let mut raw = slip39::payload(&two_groups()).unwrap();
    raw.pop();
    let r = key().with(field::KEY_SLIP39, &raw);
    assert_eq!(r.check(), Err(Fault::Value(kind::KEY, field::KEY_SLIP39)));
}

/// Invariant: Seed XOR and SLIP-39 sets are written in a vault file in the fixed form its vaults hold and read back as the same sets.
/// Regression: A key of the written form was renamed on both sides, so sets already saved were refused.
/// Owner: domain
#[test]
fn a_set_is_written_in_a_file_vaults_custom_data_and_read_back() {
    let text = write_xor_facts(&halves()).unwrap();
    assert_eq!(
        std::str::from_utf8(&text).unwrap(),
        "{parts = [\"deadbeef\", \"01020304\", \"00000000\"]}"
    );
    assert_eq!(read_xor_facts(&text).unwrap(), halves());
    let text = write_slip39_facts(&two_groups()).unwrap();
    assert_eq!(
        std::str::from_utf8(&text).unwrap(),
        "{id = 31420, exponent = 3, threshold = 2, groups = [{threshold = 2, count = 3, \
         made = [0, 2]}, {threshold = 2, count = 16, made = [15]}]}"
    );
    assert_eq!(read_slip39_facts(&text).unwrap(), two_groups());
}

/// Invariant: A Seed XOR or SLIP-39 set in a vault file with a part missing, short hex, an unknown key or a member outside its group or named twice is refused naming the key.
/// Regression: A member named twice was folded into one, so a set with fewer shares made than it states was read.
/// Owner: domain
#[test]
fn custom_data_that_is_not_a_set_is_refused_naming_the_key() {
    let xor = |t: &str| {
        let r = read_xor_facts(t.as_bytes()).unwrap_err();
        (r.why, r.key)
    };
    assert_eq!(xor("{parts = [\"01020304\"]}"), (Why::BadSplit, "".into()));
    assert_eq!(
        xor("{parts = [\"0102030\", \"01020304\"]}"),
        (Why::BadHex, "parts".into())
    );
    assert_eq!(
        xor("{parts = [\"01020304\", \"01020304\"], x = 1}"),
        (Why::Unknown, "x".into())
    );
    assert_eq!(xor("{}"), (Why::Missing, "parts".into()));
    let slip = |t: &str| {
        let r = read_slip39_facts(t.as_bytes()).unwrap_err();
        (r.why, r.key)
    };
    assert_eq!(
        slip(
            "{id = 1, exponent = 0, threshold = 1, groups = [{threshold = 2, count = 2, made = [0]}, \
             {threshold = 2, count = 2, made = [0]}]}"
        ),
        (Why::BadSplit, "".into())
    );
    assert_eq!(
        slip(
            "{id = 1, exponent = 0, threshold = 1, groups = [{threshold = 2, count = 2, made = [2]}]}"
        ),
        (Why::Range, "groups.made".into())
    );
    assert_eq!(
        slip(
            "{id = 1, exponent = 0, threshold = 1, groups = [{threshold = 2, count = 2, made = [0, 0]}]}"
        ),
        (Why::BadSplit, "groups.made".into())
    );
}

/// Invariant: A SLIP-39 set kept with its shares' fingerprints reads back with them in both of the vault's forms, and one kept before there were any reads with none and is written back as the same bytes.
/// Regression: An old set was written back with an empty fingerprint field, so an older Faraday no longer read its key.
/// Owner: domain
#[test]
fn a_set_keeps_its_shares_fingerprints_and_an_old_set_its_bytes() {
    let raw = slip39::payload(&with_prints()).unwrap();
    assert_eq!(slip39_of(&raw), Some(with_prints()));
    let text = write_slip39_facts(&with_prints()).unwrap();
    assert!(text.ends_with(b"], prints = \"01020304deadbeef00000000\"}"));
    assert_eq!(read_slip39_facts(&text).unwrap(), with_prints());

    let old = b"\xbc\x7a\x03\x02\x02\x02\x03\x05\x00\x02\x10\x00\x80";
    assert_eq!(slip39_of(old), Some(two_groups()));
    assert_eq!(slip39::payload(&two_groups()).unwrap(), old);
    let old = b"{id = 31420, exponent = 3, threshold = 2, groups = [{threshold = 2, count = 3, \
        made = [0, 2]}, {threshold = 2, count = 16, made = [15]}]}";
    let read = read_slip39_facts(old).unwrap();
    assert_eq!(read, two_groups());
    assert_eq!(write_slip39_facts(&read).unwrap().as_slice(), old);
}

/// Invariant: The largest set SLIP-39 allows is kept with every share's fingerprint.
/// Regression: The fingerprints took the text past the value's limit, so the key of a large set could not be saved.
/// Owner: domain
#[test]
fn the_largest_set_is_kept_with_every_fingerprint() {
    let most = Slip39Facts {
        identifier: 0x7fff,
        exponent: 15,
        threshold: 16,
        groups: vec![
            Group {
                threshold: 16,
                count: 16,
                made: 0xffff,
            };
            16
        ],
        prints: vec![[0xff; 4]; 256],
    };
    let raw = slip39::payload(&most).unwrap();
    assert_eq!(slip39_of(&raw).as_ref(), Some(&most));
    let text = write_slip39_facts(&most).unwrap();
    assert_eq!(read_slip39_facts(&text).unwrap(), most);
}

/// Invariant: Fingerprints that are not whole, or not one for each share made, make the set unreadable in both of the vault's forms; they are never read as a set without fingerprints.
/// Regression: A cut list of fingerprints was passed over, so a damaged record offered no check and said nothing.
/// Owner: domain
#[test]
fn fingerprints_that_are_not_one_a_share_are_refused() {
    let raw = slip39::payload(&with_prints()).unwrap();
    for n in 1..=12 {
        let cut = slip39_of(&raw[..raw.len() - n]);
        // All twelve bytes gone is the set as it was kept before.
        assert_eq!(cut, (n == 12).then(two_groups), "{n} bytes short");
    }
    assert_eq!(slip39_of(&[&raw[..], &[0; 4]].concat()), None);
    let base = write_slip39_facts(&two_groups()).unwrap();
    let base = std::str::from_utf8(&base)
        .unwrap()
        .strip_suffix('}')
        .unwrap();
    for (prints, why) in [
        ("\"\"", Why::BadHex),
        ("\"01020304deadbeef000000\"", Why::BadHex),
        ("\"01020304DEADBEEF00000000\"", Why::BadHex),
        ("\"01020304deadbeef\"", Why::BadSplit),
        ("\"01020304deadbeef0000000000000000\"", Why::BadSplit),
        ("[]", Why::WrongType),
    ] {
        let text = format!("{base}, prints = {prints}}}");
        let r = read_slip39_facts(text.as_bytes()).unwrap_err();
        assert_eq!(r.why, why, "{prints}");
    }
}
