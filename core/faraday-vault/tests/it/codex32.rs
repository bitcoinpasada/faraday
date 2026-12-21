//! A vault keeps a codex32 key's set as its plain facts and no string,
//! and one string of a set without its seed, as a codex32 share record
//! (`docs/VAULT.md` §7, `docs/CODEX32.md` §9.4, §9.5); the committed
//! vector holds both, and a vault holding neither reads as it always did.

use crate::made as vectors;

use faraday_vault::Record;
use faraday_vault::codex32::{SetFacts, State, set_of, set_payload};
use faraday_vault::records::{Fault, field, kind};

fn committed(name: &str) -> Vec<u8> {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tools/vectors/vault")
        .join(name);
    std::fs::read(path).expect("the committed vector")
}

fn two_of_three() -> SetFacts {
    SetFacts {
        threshold: 2,
        identifier: *b"name",
        length: 48,
        unknown: 0,
        strings: vec![
            (b'a', State::Placed),
            (b'c', State::Placed),
            (b'd', State::Made),
        ],
    }
}

/// The records, when every one of them passes its type's rules.
fn checked(records: Vec<Record>) -> Result<Vec<Record>, Fault> {
    for r in &records {
        r.check()?;
    }
    Ok(records)
}

/// Invariant: The committed vault of a codex32 key and one share opens with the set, the state of each string and the share as they were put in.
/// Regression: The set was read from another custom data key than the vault holds, so the key opened without its set.
/// Owner: domain
#[test]
fn the_codex32_vector_opens_with_its_key_set_and_share() {
    use faraday_vault::kdbx::items::Body;
    let c = vectors::compute();
    let bytes = committed(vectors::CODEX32);
    let o = faraday_vault::file::open(&c, &bytes, vectors::PASSPHRASE).expect("opens");
    let of = |k: u8| {
        o.read()
            .items
            .iter()
            .find_map(|i| match &i.body {
                Body::Record(r) if r.kind == k => Some(r.duplicate()),
                _ => None,
            })
            .expect("a record of the kind")
    };
    let key = of(kind::KEY);
    let set = set_of(key.field(field::KEY_CODEX32).expect("the set")).expect("reads");
    assert_eq!(set, two_of_three());
    assert_eq!(set.state(b'd'), Some(State::Made));
    let share = of(kind::CODEX32_SHARE);
    assert_eq!(share.text(field::CODEX32_STRING), Some(vectors::VECTOR_2.1));
    assert_eq!(
        share.field(field::CODEX32_KEY),
        Some(&vectors::VECTOR_2.2[..])
    );
}

/// Invariant: A key record keeps a codex32 set as its threshold, identifier, length and each string's index and state, and nothing of a string.
/// Regression: The saved layout changed, so a set already saved read as another, or a string went in with the facts.
/// Owner: domain
#[test]
fn a_key_record_keeps_the_sets_facts_and_no_string() {
    let payload = set_payload(&two_of_three()).expect("sound");
    // k, the identifier, the length, the unknown count, and two bytes a
    // string: nothing a string could be read from.
    assert_eq!(payload, b"\x02name\x30\x00a\x01c\x01d\x00");
    let back = checked(vec![
        Record::new(kind::KEY)
            .with(
                field::KEY,
                &faraday_vault::layouts::seed_payload(&[7; 16]).unwrap(),
            )
            .with(field::KEY_CODEX32, &payload),
    ])
    .expect("reads");
    let key = &back[0];
    assert_eq!(
        set_of(key.field(field::KEY_CODEX32).unwrap()),
        Some(two_of_three())
    );
}

/// Invariant: A codex32 set with strings of unknown index, or of the secret alone, keeps its saved bytes and reads back, whatever the state of its strings.
/// Regression: The states were numbered again, so a destroyed string of a vault already saved read as another state.
/// Owner: domain
#[test]
fn a_set_of_strings_whose_indices_are_not_all_known_reads_back() {
    let facts = SetFacts {
        threshold: 3,
        identifier: *b"w0za",
        length: 74,
        unknown: 2,
        strings: vec![
            (b'c', State::Made),
            (b'd', State::Lost),
            (b'e', State::Exposed),
        ],
    };
    let saved = set_payload(&facts).unwrap();
    assert_eq!(saved, b"\x03w0za\x4a\x02c\x00d\x02e\x03");
    assert_eq!(set_of(&saved), Some(facts));
    let secret = SetFacts {
        threshold: 0,
        identifier: *b"leet",
        length: 127,
        unknown: 0,
        strings: vec![(b's', State::Destroyed)],
    };
    let saved = set_payload(&secret).unwrap();
    assert_eq!(saved, b"\x00leet\x7f\x00s\x04");
    assert_eq!(set_of(&saved), Some(secret));
}

/// Invariant: Facts that are not a codex32 set (a threshold, length, index or count a set cannot have, an index twice) are not written, and a key record holding such bytes is refused.
/// Regression: A check of the set was dropped, so a set with one index twice was saved and its vault then refused.
/// Owner: domain
#[test]
fn a_set_that_is_not_a_codex32_set_is_not_written_and_a_record_holding_one_is_refused() {
    let bad = |f: &dyn Fn(&mut SetFacts)| {
        let mut s = two_of_three();
        f(&mut s);
        s
    };
    let refused = [
        bad(&|s| s.threshold = 1),
        bad(&|s| s.threshold = 10),
        bad(&|s| s.identifier = *b"nbme"),
        bad(&|s| s.length = 49),
        bad(&|s| s.strings.push((b'a', State::Made))),
        bad(&|s| s.strings.push((b'B', State::Made))),
        bad(&|s| s.unknown = 29),
        bad(&|s| {
            s.threshold = 0;
            s.strings = vec![(b'a', State::Made)];
        }),
    ];
    for facts in refused {
        assert_eq!(set_payload(&facts), None, "{facts:?}");
    }
    let mut raw = set_payload(&two_of_three()).unwrap();
    raw[8] = 9;
    let r = Record::new(kind::KEY)
        .with(
            field::KEY,
            &faraday_vault::layouts::seed_payload(&[7; 16]).unwrap(),
        )
        .with(field::KEY_CODEX32, &raw);
    assert_eq!(r.check(), Err(Fault::Value(kind::KEY, field::KEY_CODEX32)));
    assert_eq!(
        Record::new(kind::KEY)
            .with(
                field::KEY,
                &faraday_vault::layouts::seed_payload(&[7; 16]).unwrap()
            )
            .with(field::KEY_CODEX32, &raw[..8])
            .check(),
        Err(Fault::Value(kind::KEY, field::KEY_CODEX32))
    );
}

/// Invariant: A codex32 share record holds one share in lower case with its key's fingerprint, never the secret string, an unsplit one or one with a wrong checksum.
/// Regression: The secret string was taken as a share, so the seed itself was kept and shown as one share of a set.
/// Owner: domain
#[test]
fn a_codex32_share_record_holds_only_a_share() {
    let fp = vectors::VECTOR_2.2;
    let share = |s: &str| {
        Record::new(kind::CODEX32_SHARE)
            .with(field::CODEX32_STRING, s.as_bytes())
            .with(field::CODEX32_KEY, &fp)
    };
    let back = checked(vec![share(vectors::VECTOR_2.1)]).expect("reads");
    assert_eq!(
        back[0].text(field::CODEX32_STRING),
        Some(vectors::VECTOR_2.1)
    );
    // The secret is the seed, kept as a key record; upper case, a broken
    // checksum and an unsplit secret are not a share.
    for s in [
        "ms12names6xqguzttxkeqnjsjzv4jv3nz5k3kwgsphuh6evw",
        "MS12NAMECACDEFGHJKLMNPQRSTUVWXYZ023FTR2GDZMPY6PN",
        "ms12namecacdefghjklmnpqrstuvwxyz023ftr2gdzmpy6pp",
        "ms10testsxxxxxxxxxxxxxxxxxxxxxxxxxx4nzvca9cmczlw",
    ] {
        assert_eq!(
            share(s).check(),
            Err(Fault::Value(kind::CODEX32_SHARE, field::CODEX32_STRING)),
            "{s}"
        );
    }
    let no_key = Record::new(kind::CODEX32_SHARE)
        .with(field::CODEX32_STRING, vectors::VECTOR_2.1.as_bytes());
    assert_eq!(
        no_key.check(),
        Err(Fault::Missing(kind::CODEX32_SHARE, field::CODEX32_KEY))
    );
}
