//! A Bitcoin Core wallet read as Core reads it: a creation time is Core's
//! unsigned 64 bits, a range or next index Core's
//! `CheckDescriptorRangeBounds` refuses is a failed record, a record that
//! does not hold together fails by what is wrong with it, and a wallet that
//! is not Core's descriptor wallet of this network is refused whole.

use faraday_bip::descriptor::descriptor_checksum;
use faraday_bip::keys::Network;
use faraday_core_wallet::{Fault, Refusal, Wallet, read, read_file};

use super::{REGTEST, Record, c, key, kind, read_records, records};

/// The plain wallet's file, as Bitcoin Core wrote it.
const PLAIN: &[u8] = include_bytes!("../../../../tools/vectors/core-wallet/plain.dat");

/// The wallet `records` state.
fn wallet(records: &[Record]) -> Wallet {
    read_records(records).expect("the wallet reads")
}

/// The place of the first record of type `name`.
fn first(records: &[Record], name: &str) -> usize {
    let at = records.iter().position(|(k, _)| kind(k) == name);
    at.unwrap_or_else(|| panic!("a {name} record"))
}

/// The first descriptor of the plain wallet: its records, its id, and the place of its
/// `walletdescriptor` record, whose value's last 20 bytes are the creation time
/// (u64), the next index, the range's start and its end (i32 each), all
/// little-endian.
fn plain() -> (Vec<Record>, [u8; 32], usize) {
    let records = records("plain");
    let at = first(&records, "walletdescriptor");
    let id = records[at].0[17..].try_into().expect("an id");
    (records, id, at)
}

/// The record at `at` with its next index, range start and range end
/// written over.
fn with_range(records: &[Record], at: usize, next: i32, start: i32, end: i32) -> Vec<Record> {
    let mut records = records.to_vec();
    let value = &mut records[at].1;
    let tail = value.len() - 12;
    value[tail..tail + 4].copy_from_slice(&next.to_le_bytes());
    value[tail + 4..tail + 8].copy_from_slice(&start.to_le_bytes());
    value[tail + 8..].copy_from_slice(&end.to_le_bytes());
    records
}

/// The value of a `walletdescriptor` record of `body` with its checksum, whose range ends
/// before `end`.
fn descriptor(body: &str, end: i32) -> Vec<u8> {
    let sum = descriptor_checksum(body).expect("a checksum");
    let text = format!("{body}#{}", std::str::from_utf8(&sum).expect("letters"));
    let mut value = vec![u8::try_from(text.len()).expect("under 253 bytes")];
    value.extend(text.as_bytes());
    value.extend([0; 16]);
    value.extend(end.to_le_bytes());
    value
}

/// Invariant: A descriptor record whose creation time has its top bit set lists that time as the unsigned 64-bit number Core writes, and the wallet stays whole.
/// Regression: A descriptor whose creation time has the top bit set was listed as a negative time (main d9bf89852)
/// Owner: domain
#[test]
fn a_creation_time_with_its_top_bit_set_is_read_unsigned() {
    let (records, id, at) = plain();
    let mut changed = records.clone();
    let value = &mut changed[at].1;
    let time = value.len() - 20;
    let was = u64::from_le_bytes(value[time..time + 8].try_into().unwrap());
    let set = was | 1 << 63;
    value[time..time + 8].copy_from_slice(&set.to_le_bytes());
    let w = wallet(&changed);
    assert!(w.is_whole(), "{:?}", w.failures);
    assert_eq!(w.descriptor(&id).expect("still listed").creation_time, set);
}

/// Invariant: A descriptor record whose range spans a million indexes or more, or whose next index is a million or more, is a failed record of its range and is not listed, while a small range that starts past a million is listed whole.
/// Regression: A Core wallet file with a range or next index of 1,000,000 or more was accepted and listed (main df76fb29a)
/// Owner: domain
#[test]
fn a_range_or_next_index_core_refuses_is_a_failed_record() {
    let (records, id, at) = plain();
    for (what, next, start, end) in [
        ("a range of a million indexes", 0, 0, 1_000_001),
        ("a next index of a million", 1_000_000, 0, 1_000),
    ] {
        let w = wallet(&with_range(&records, at, next, start, end));
        assert!(w.descriptor(&id).is_none(), "{what}");
        assert!(
            w.failures.iter().any(|f| f.fault == Fault::Range),
            "{what}: {:?}",
            w.failures
        );
    }
    let w = wallet(&with_range(&records, at, 0, 5_000_000, 5_000_010));
    assert!(
        !w.failures.iter().any(|f| f.fault == Fault::Range),
        "{:?}",
        w.failures
    );
    assert_eq!(
        w.descriptor(&id)
            .expect("a small range starting high")
            .range,
        Some((5_000_000, 5_000_009))
    );
}

/// Invariant: A wallet file whose database version is not 0, or with its journal beside it, is refused before any record is read, as Core's Verify refuses it, while the file as Core wrote it reads.
/// Regression: The wallet.dat parser accepted a database version other than 0, unreachable pages, an over-large `main` table and a journal beside the file (main 283a2b8c2)
/// Owner: domain
#[test]
fn a_file_cores_verify_refuses_is_refused_whole() {
    let none: [&str; 0] = [];
    let w = read_file(&c(), "wallet.dat", PLAIN, &none, Network::Regtest, None);
    assert!(w.is_ok_and(|w| w.is_whole()));

    let mut versioned = PLAIN.to_vec();
    versioned[60..64].copy_from_slice(&1i32.to_be_bytes());
    assert_eq!(
        read_file(
            &c(),
            "wallet.dat",
            &versioned,
            &none,
            Network::Regtest,
            None
        )
        .err(),
        Some(Refusal::SchemaVersion(1))
    );

    let beside = ["WALLET.DAT-JOURNAL"];
    assert!(matches!(
        read_file(&c(), "wallet.dat", PLAIN, &beside, Network::Regtest, None),
        Err(Refusal::Beside(_))
    ));
}

/// Invariant: Records of another network, of a legacy wallet or of none Core marks as holding descriptors, and a descriptor with a key that carries no origin, are refused whole: nothing of the wallet is given.
/// Regression: The refusal became a failed record, so the rest of a wallet Faraday cannot place is still offered.
/// Owner: domain
#[test]
fn a_wallet_faraday_cannot_place_is_refused_whole() {
    let (records, ..) = plain();
    let c = c();
    assert_eq!(
        read(&c, 7, &records, Network::Regtest, None).err(),
        Some(Refusal::Application(7))
    );
    assert_eq!(
        read(&c, REGTEST, &records, Network::Mainnet, None).err(),
        Some(Refusal::Network {
            offered: Network::Regtest,
            loaded: Network::Mainnet,
        })
    );

    let mut legacy = records.clone();
    legacy.push((key("ckey", &[2; 33]), vec![0; 48]));
    let refused = read_records(&legacy).err();
    assert!(
        matches!(&refused, Some(Refusal::Legacy(found)) if found.len() == 1),
        "{refused:?}"
    );

    let mut unmarked = records.clone();
    unmarked.retain(|(k, _)| kind(k) != "flags");
    assert_eq!(read_records(&unmarked).err(), Some(Refusal::NotDescriptors));

    // An account key of this very wallet, its origin left off.
    let listed = &wallet(&records).descriptors[0].listed;
    let account = listed.split_once(']').expect("an origin").1;
    let account = account.split_once('/').expect("a path").0;
    let mut bare = records.clone();
    bare.push((
        key("walletdescriptor", &[7; 32]),
        descriptor(&format!("wpkh({account}/0/*)"), 1000),
    ));
    let refused = read_records(&bare).err();
    assert!(matches!(refused, Some(Refusal::NoOrigin(_))), "{refused:?}");
}

/// A change to a wallet's records.
type Change = fn(&mut Vec<Record>);

/// Invariant: A record that does not hold together with the rest fails by what is wrong with it, and the wallet is not whole: a descriptor under another checksum or id, an account key that is missing, that its master key does not give or that no private key was there to check, a key of another network, a private key that is damaged or has no place, a master key past what is opened, and an active descriptor that is not there or is a `combo()`.
/// Regression: One of the checks is skipped or its answer dropped, so a damaged or altered wallet file reads as whole and its wallet is taken.
/// Owner: domain
#[test]
fn a_record_that_does_not_hold_together_is_a_failed_one() {
    /// The value of the first record of a type.
    fn value<'r>(records: &'r mut [Record], name: &str) -> &'r mut Vec<u8> {
        let at = first(records, name);
        &mut records[at].1
    }
    let cases: [(&str, Fault, Change); 15] = [
        ("plain", Fault::Checksum, |r| {
            let text = value(r, "walletdescriptor");
            let last = usize::from(text[0]);
            text[last] = if text[last] == b'q' { b'p' } else { b'q' };
        }),
        ("plain", Fault::Id, |r| {
            let at = first(r, "walletdescriptor");
            r[at].0[17] ^= 1;
        }),
        ("plain", Fault::CacheMissing, |r| {
            let at = first(r, "walletdescriptorlhcache");
            r.remove(at);
        }),
        // Another account key of the same wallet, at the same depth and child number.
        ("plain", Fault::CacheKey, |r| {
            let at = first(r, "walletdescriptorlhcache");
            let own = r[at].1.clone();
            let other = r
                .iter()
                .find(|(k, v)| kind(k) == "walletdescriptorlhcache" && *v != own)
                .expect("another account");
            r[at].1 = other.1.clone();
        }),
        ("plain", Fault::CacheUnchecked, |r| {
            let at = first(r, "walletdescriptorkey");
            r.remove(at);
        }),
        ("plain", Fault::Repeated, |r| {
            let at = first(r, "walletdescriptor");
            r.push(r[at].clone());
        }),
        ("plain", Fault::KeyNetwork, |r| {
            let mainnet = "wpkh([73c5da0a/84h/0h/0h]xpub6CatWdiZiodmUeTDp8LT5or8nmbKNcuyvz7WyksVFkKB4RHwCD3XyuvPEbvqAQY3rAPshWcMLoP2fMFMKHPJ4ZeZXYVUhLv1VMrjPC7PW6V/0/*)";
            r.push((key("walletdescriptor", &[7; 32]), descriptor(mainnet, 1000)));
        }),
        ("plain", Fault::KeyHash, |r| {
            value(r, "walletdescriptorkey")[20] ^= 1;
        }),
        ("plain", Fault::NoMasterKey, |r| {
            let at = first(r, "walletdescriptorkey");
            let (own, sealed) = r[at].clone();
            r.push((key("walletdescriptorckey", &own[20..]), sealed));
        }),
        ("plain", Fault::PlainKeyEncrypted, |r| {
            let encrypted = records("encrypted");
            r.push(encrypted[first(&encrypted, "mkey")].clone());
        }),
        ("encrypted", Fault::ManyMasterKeys, |r| {
            let again = value(r, "mkey").clone();
            r.push((key("mkey", &9u32.to_le_bytes()), again));
        }),
        // The rounds, after the key's 49 bytes, the salt's 9 and the method: past the cap.
        ("encrypted", Fault::MasterRounds, |r| {
            value(r, "mkey")[62..66].fill(0xff);
        }),
        ("plain", Fault::NotHeld, |r| {
            value(r, "activeexternalspk").fill(9);
        }),
        ("migrated", Fault::NotHeld, |r| {
            let combo = r.iter().find(|(k, v)| {
                kind(k) == "walletdescriptor" && v.windows(6).any(|w| w == b"combo(")
            });
            let id = combo.expect("a combo").0[17..].to_vec();
            *value(r, "activeexternalspk") = id;
        }),
        // One key and no `*`, with a range of a thousand indexes.
        ("uncompressed", Fault::Range, |r| {
            let one = r
                .iter_mut()
                .find(|(k, v)| kind(k) == "walletdescriptor" && !v.contains(&b'*'));
            let stored = &mut one.expect("a descriptor of one key").1;
            let end = stored.len() - 4;
            stored[end..].copy_from_slice(&1000i32.to_le_bytes());
        }),
    ];
    for (name, fault, change) in cases {
        let mut changed = records(name);
        change(&mut changed);
        let w = wallet(&changed);
        assert!(!w.is_whole(), "{name}: {fault:?}");
        assert!(
            w.failures.iter().any(|f| f.fault == fault),
            "{name}: {fault:?} in {:?}",
            w.failures
        );
    }
}
