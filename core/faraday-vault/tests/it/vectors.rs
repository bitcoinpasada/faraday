//! The committed vectors (`tools/vectors/vault/`, `docs/VAULT.md` §10) are
//! what this build writes; each opens under its passphrase to what it was
//! made from, and each refused file is refused under its name.

use crate::made as vectors;

use faraday_vault::Record;
use faraday_vault::file::{self, Error, file_len};
use faraday_vault::kdbx::items::Format;
use faraday_vault::kdbx::{self, Unsupported};

fn committed(name: &str) -> Vec<u8> {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tools/vectors/vault")
        .join(name);
    std::fs::read(path).expect("the committed vector")
}

fn open(name: &str, passphrase: &str) -> file::Opened {
    match file::open(&vectors::compute(), &committed(name), passphrase) {
        Ok(o) => o,
        Err(e) => panic!("{name} does not open: {e:?}"),
    }
}

/// Invariant: From the same contents and random bytes, a vault is written byte for byte as the committed vectors, which another reader opens.
/// Regression: The written form changed (an element, the order of fields, what the random bytes are used for) without the vectors and their outside reader being run again.
/// Owner: domain
#[test]
fn the_committed_vectors_are_what_this_build_writes() {
    for (name, bytes) in vectors::vectors() {
        assert!(
            committed(name) == bytes,
            "{name} differs from what this build writes"
        );
    }
}

/// Invariant: The committed vault with an item of every kind opens with all of them readable and its size and cost as stated, and a wrong or empty passphrase is refused by name.
/// Regression: A kind of item a vault already holds was no longer read.
/// Owner: domain
#[test]
fn the_vault_of_every_kind_opens_to_what_it_was_made_from() {
    let o = open(vectors::ALL, vectors::PASSPHRASE);
    let read = o.read();
    assert_eq!(read.label, "Everything");
    assert_eq!(read.format, Format::Faraday);
    assert_eq!(
        (read.seals, read.sealed.as_deref()),
        (1, Some("2023-11-14T22:13:20Z"))
    );
    assert_eq!(o.vault_id(), *b"01010101010101010101010101010101");
    // Twelve items, a plan, signed amounts and a nonce record, none unreadable.
    assert_eq!(read.items.len(), 12);
    assert_eq!(read.custom.len(), 3);
    assert!(read.unreadable.is_empty());
    assert_eq!(read.history + read.recycle_bin, 0);
    // The size and cost the file states.
    let facts = o.facts();
    assert_eq!(facts.size, Some(vectors::BIG_SIZE));
    assert_eq!(facts.len, file_len(vectors::BIG_SIZE));
    assert_eq!(facts.header.cost, vectors::COST);
    // A wrong passphrase is named, and so is none.
    assert_eq!(
        file::open(&vectors::compute(), &committed(vectors::ALL), "not it").err(),
        Some(Error::Kdbx(kdbx::Error::Passphrase))
    );
    assert_eq!(
        file::open(&vectors::compute(), &committed(vectors::ALL), "").err(),
        Some(Error::Kdbx(kdbx::Error::EmptyPassphrase))
    );
}

/// Invariant: A vault whose passphrase was typed with combining accents opens under it typed either way.
/// Regression: The passphrase was no longer put in NFC, so one keyboard's é did not open what another's had closed.
/// Owner: domain
#[test]
fn the_nfd_vector_opens_under_either_form() {
    for p in [vectors::NFD_PASSPHRASE, vectors::NFD_AS_NFC] {
        let o = open(vectors::NFD, p);
        assert_eq!(o.read().label, "Accents");
        assert_eq!(o.read().seals, 1);
    }
}

/// Invariant: A vault file whose stream of blocks ends before its last block is refused as damaged.
/// Regression: The missing end block was taken as the end, so a file cut short on a stick opened with part of what it held.
/// Owner: domain
#[test]
fn a_stream_that_ends_early_is_damage() {
    assert_eq!(
        file::open(
            &vectors::compute(),
            &committed(vectors::CUT),
            vectors::PASSPHRASE
        )
        .err(),
        Some(Error::Kdbx(kdbx::Error::Damaged))
    );
}

/// Invariant: Each committed file with one thing wrong in its header, its blocks or its contents is refused for that reason.
/// Regression: A check was moved behind the passphrase, so a damaged file was reported as a wrong passphrase.
/// Owner: domain
#[test]
fn each_refused_file_is_refused_under_its_name() {
    for (name, bytes, why) in vectors::refused() {
        assert!(
            committed(name) == bytes,
            "{name} is not what this build writes"
        );
        let got = file::open(&vectors::compute(), &bytes, vectors::PASSPHRASE).err();
        assert_eq!(got, Some(why), "{name}");
    }
}

/// Invariant: KeePassXC's KDBX 3.1 file and pykeepass's Twofish file are refused by name.
/// Regression: An older or Twofish database was reported as damaged or as a wrong passphrase, so its owner was not told to save it again.
/// Owner: domain
#[test]
fn the_foreign_files_of_an_older_version_and_of_twofish_are_refused() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tools/vectors/kdbx");
    let old = std::fs::read(dir.join("keepassxc-3.1-aeskdf.kdbx")).unwrap();
    assert_eq!(
        file::open(&vectors::compute(), &old, "pw").err(),
        Some(Error::Kdbx(kdbx::Error::Older { major: 3 }))
    );
    let twofish = std::fs::read(dir.join("pykeepass-twofish-argon2d-gzip.kdbx")).unwrap();
    assert_eq!(
        file::open(&vectors::compute(), &twofish, "kdbx vector passphrase").err(),
        Some(Error::Kdbx(kdbx::Error::Unsupported(Unsupported::Twofish)))
    );
}

/// Invariant: A vault is never made with an empty passphrase.
/// Regression: The check was left to the screens, so a vault no passphrase protects was written.
/// Owner: domain
#[test]
fn an_empty_passphrase_is_refused_at_create() {
    let got = file::create(
        &vectors::compute(),
        [1; 16],
        "Empty",
        vectors::COST,
        "",
        &vectors::random(1),
        None,
    );
    assert_eq!(got.err(), Some(Error::Kdbx(kdbx::Error::EmptyPassphrase)));
}

/// Invariant: A seed in the committed vault reads back with its label, its BIP-39 passphrase and its codex32, BIP-85, Seed XOR and SLIP-39 facts.
/// Regression: One of a seed's facts was read from another key than it is written under, and was dropped at the next seal.
/// Owner: domain
#[test]
fn the_seed_reads_back_with_its_fields_and_facts() {
    use faraday_vault::records::{field, kind};
    let o = open(vectors::ALL, vectors::PASSPHRASE);
    let seed: &Record = o
        .read()
        .items
        .iter()
        .find_map(|i| match &i.body {
            faraday_vault::kdbx::items::Body::Record(r) if r.kind == kind::KEY => Some(r),
            _ => None,
        })
        .expect("a seed");
    assert_eq!(seed.text(field::KEY_LABEL), Some("Savings"));
    assert_eq!(seed.text(field::KEY_PASSPHRASE), Some("TREZOR"));
    assert!(seed.field(field::KEY_CODEX32).is_some());
    assert!(seed.field(field::KEY_CHILD).is_some());
    let xor = faraday_vault::xor::xor_of(seed.field(field::KEY_XOR).expect("the Seed XOR set"));
    assert_eq!(xor.expect("reads").parts.len(), 2);
    let slip =
        faraday_vault::slip39::slip39_of(seed.field(field::KEY_SLIP39).expect("the SLIP-39 set"));
    assert_eq!(slip.expect("reads").identifier, 0x1234);
}
