//! A Bitcoin Core wallet read as Core reads it: a creation time is Core's
//! unsigned 64 bits, a range or next index Core's
//! `CheckDescriptorRangeBounds` refuses is a failed record, and a file
//! Core's `SQLiteDatabase::Verify` refuses is refused whole. The file is
//! the plain wallet Bitcoin Core wrote (`tools/vectors/core-wallet/`).

use faraday_bip::keys::Network;
use faraday_core_wallet::{Fault, Refusal, Wallet, network_of_application_id, read, read_file};
use faraday_crypto::work::Compute;

const PLAIN: &[u8] = include_bytes!("../../../tools/vectors/core-wallet/plain.dat");

#[expect(clippy::disallowed_methods, reason = "a mint: the Core wallet's tests")]
fn c() -> Compute {
    Compute::new(faraday_crypto::work::Hooks {
        count: |_| {},
        stop: || false,
        progress: |_, _| {},
    })
}

/// A record of the wallet's `main` table: its key and its value.
type Record = (Vec<u8>, Vec<u8>);

/// The wallet's application id and every record of its `main` table.
fn records() -> (u32, Vec<Record>) {
    let db = faraday_sqlite::Database::open(PLAIN).expect("the vector is a database");
    let rows = db.rows("main").expect("the main table");
    let rows = rows.into_iter().map(|(k, v)| (k, v.to_vec())).collect();
    (db.header().application_id, rows)
}

fn mode(application_id: u32) -> Network {
    network_of_application_id(application_id).expect("a network Faraday has")
}

/// The wallet `records` state.
fn wallet(application_id: u32, records: &[Record]) -> Wallet {
    read(&c(), application_id, records, mode(application_id), None).expect("the wallet reads")
}

/// The first descriptor the wallet lists, and the value of its
/// `walletdescriptor` record, whose last 20 bytes are the creation time
/// (u64), the next index, the range's start and its end (i32 each), all
/// little-endian.
fn first_descriptor(application_id: u32, records: &[(Vec<u8>, Vec<u8>)]) -> ([u8; 32], usize) {
    let whole = wallet(application_id, records);
    assert!(whole.is_whole(), "{:?}", whole.failures);
    let id = whole.descriptors.first().expect("a descriptor").id;
    let key = [&b"\x10walletdescriptor"[..], &id].concat();
    let at = records
        .iter()
        .position(|(k, _)| *k == key)
        .expect("the descriptor's record");
    (id, at)
}

/// The record at `at` with its next index, range start and range end
/// written over.
fn with_range(
    records: &[(Vec<u8>, Vec<u8>)],
    at: usize,
    next: i32,
    start: i32,
    end: i32,
) -> Vec<(Vec<u8>, Vec<u8>)> {
    let mut records = records.to_vec();
    let value = &mut records[at].1;
    let tail = value.len() - 12;
    value[tail..tail + 4].copy_from_slice(&next.to_le_bytes());
    value[tail + 4..tail + 8].copy_from_slice(&start.to_le_bytes());
    value[tail + 8..].copy_from_slice(&end.to_le_bytes());
    records
}

/// Invariant: A descriptor record whose creation time has its top bit set lists that time as the unsigned 64-bit number Core writes, and the wallet stays whole.
/// Regression: A descriptor whose creation time has the top bit set was listed as a negative time (main d9bf89852)
/// Owner: domain
#[test]
fn a_creation_time_with_its_top_bit_set_is_read_unsigned() {
    let (app, records) = records();
    let (id, at) = first_descriptor(app, &records);
    let mut changed = records.clone();
    let value = &mut changed[at].1;
    let time = value.len() - 20;
    let was = u64::from_le_bytes(value[time..time + 8].try_into().unwrap());
    let set = was | 1 << 63;
    value[time..time + 8].copy_from_slice(&set.to_le_bytes());
    let w = wallet(app, &changed);
    assert!(w.is_whole(), "{:?}", w.failures);
    assert_eq!(w.descriptor(&id).expect("still listed").creation_time, set);
}

/// Invariant: A descriptor record whose range spans a million indexes or more, or whose next index is a million or more, is a failed record of its range and is not listed, while a small range that starts past a million is listed whole.
/// Regression: A Core wallet file with a range or next index of 1,000,000 or more was accepted and listed (main df76fb29a)
/// Owner: domain
#[test]
fn a_range_or_next_index_core_refuses_is_a_failed_record() {
    let (app, records) = records();
    let (id, at) = first_descriptor(app, &records);
    for (what, next, start, end) in [
        ("a range of a million indexes", 0, 0, 1_000_001),
        ("a next index of a million", 1_000_000, 0, 1_000),
    ] {
        let w = wallet(app, &with_range(&records, at, next, start, end));
        assert!(w.descriptor(&id).is_none(), "{what}");
        assert!(
            w.failures.iter().any(|f| f.fault == Fault::Range),
            "{what}: {:?}",
            w.failures
        );
    }
    let w = wallet(app, &with_range(&records, at, 0, 5_000_000, 5_000_010));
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
    let (app, _) = records();
    let none: [&str; 0] = [];
    let w = read_file(&c(), "wallet.dat", PLAIN, &none, mode(app), None);
    assert!(w.is_ok_and(|w| w.is_whole()));

    let mut versioned = PLAIN.to_vec();
    versioned[60..64].copy_from_slice(&1i32.to_be_bytes());
    assert_eq!(
        read_file(&c(), "wallet.dat", &versioned, &none, mode(app), None).err(),
        Some(Refusal::SchemaVersion(1))
    );

    let beside = ["WALLET.DAT-JOURNAL"];
    assert!(matches!(
        read_file(&c(), "wallet.dat", PLAIN, &beside, mode(app), None),
        Err(Refusal::Beside(_))
    ));
}
