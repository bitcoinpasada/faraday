//! The KDBX 4 container (`faraday_vault::kdbx`, `docs/VAULT.md` §1.1,
//! §7.1): the KeePass export's vector written again byte for byte, a file
//! sealed here opening here, a file pykeepass wrote of more than one block,
//! and the refusals the committed files of `vectors.rs` do not reach.

use std::cell::Cell;
use std::path::PathBuf;

use faraday_crypto::sha256;
use faraday_crypto::work::{Compute, Work};
use faraday_vault::Cost;
use faraday_vault::kdbx::{
    Binary, Cipher, Compression, Contents, Error, Kdf, MAX_STORED, RANDOM_LEN, inspect, open, seal,
};

const PASSPHRASE: &str = "kdbx vector passphrase";
/// Argon2 at the least a reader accepts: 8 MiB, one pass, one lane.
const CHEAP: Cost = Cost {
    memory_kib: 8 * 1024,
    passes: 1,
    lanes: 1,
};

thread_local! {
    /// The key-stretching runs this test's thread has counted.
    static STRETCHES: Cell<usize> = const { Cell::new(0) };
}

fn count(work: Work) {
    if matches!(work, Work::Kdf) {
        STRETCHES.set(STRETCHES.get() + 1);
    }
}

#[expect(
    clippy::disallowed_methods,
    reason = "a mint: faraday-vault's tests, which cannot reach faraday-core's testkit"
)]
fn compute() -> Compute {
    Compute::new(faraday_crypto::work::Hooks {
        count,
        stop: || false,
        progress: |_, _| {},
    })
}

fn stretches() -> usize {
    STRETCHES.get()
}

fn vector(dir: &str, name: &str) -> Vec<u8> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../tools/vectors")
        .join(dir)
        .join(name);
    std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// 140 distinct bytes, counted up.
fn random() -> [u8; RANDOM_LEN] {
    std::array::from_fn(|i| i as u8)
}

fn contents<'a>(document: &'a [u8]) -> Contents<'a> {
    Contents {
        document,
        binaries: faraday_vault::kdbx::Binaries::all(&[]),
        public_custom_data: None,
    }
}

fn sealed(document: &[u8], plain_len: usize) -> Vec<u8> {
    seal(
        &compute(),
        PASSPHRASE,
        CHEAP,
        &random(),
        &contents(document),
        plain_len,
    )
    .expect("sealed")
}

fn has(haystack: &[u8], needle: &[u8]) -> bool {
    haystack.windows(needle.len()).any(|w| w == needle)
}

// --- The KeePass export's vector -----------------------------------------

/// Invariant: From the same document and random bytes, a KeePass export is written byte for byte as the committed one, which pykeepass and KeePassXC open.
/// Regression: The container was written another way (a header field, the framing, the padding) without the outside readers being run on it again.
/// Owner: domain
#[test]
fn the_export_vector_opens_and_is_written_again_byte_for_byte() {
    let file = vector("backup", "backup-kdbx-words-12-english.kdbx");
    let c = compute();
    let opened = open(&c, &file, "correct horse battery staple").expect("opens");
    // The export drew its random bytes counted up from zero; the inner header is 83 bytes.
    let again = seal(
        &c,
        "correct horse battery staple",
        opened.header.cost,
        &random(),
        &contents(&opened.document),
        83 + opened.document.len(),
    )
    .expect("sealed");
    assert!(again == file, "the file is written as the export wrote it");
}

// --- Sealing and opening --------------------------------------------------

/// Invariant: A file sealed opens with the document, the attachments with their protection, the public custom data and the inner key it was given, and states the format and cost it was sealed at.
/// Regression: An attachment's protection flag, or the custom data another program keeps in the header, was lost at a seal.
/// Owner: domain
#[test]
fn a_sealed_file_opens_with_everything_it_was_given() {
    let document = b"<KeePassFile>stand-in</KeePassFile>";
    let binaries = [
        Binary {
            protected: true,
            data: b"an attachment".to_vec().into(),
        },
        Binary {
            protected: false,
            data: Vec::new().into(),
        },
    ];
    let custom = [1u8, 2, 3, 4];
    let file = seal(
        &compute(),
        PASSPHRASE,
        CHEAP,
        &random(),
        &Contents {
            document,
            binaries: faraday_vault::kdbx::Binaries::all(&binaries),
            public_custom_data: Some(&custom),
        },
        65_536,
    )
    .expect("sealed");
    let header = inspect(&file).expect("header");
    assert_eq!(
        (
            header.minor,
            header.cipher,
            header.kdf,
            header.compression,
            header.cost
        ),
        (0, Cipher::ChaCha20, Kdf::Argon2id, Compression::None, CHEAP)
    );
    assert_eq!(header.public_custom_data.as_deref(), Some(&custom[..]));
    let opened = open(&compute(), &file, PASSPHRASE).expect("opens");
    assert!(opened.document.starts_with(document));
    assert!(
        opened.document[document.len()..]
            .iter()
            .all(|&b| b == b'\n')
    );
    assert_eq!(opened.binaries.len(), 2);
    assert!(opened.binaries[0].protected && !opened.binaries[1].protected);
    assert_eq!(&opened.binaries[0].data[..], b"an attachment");
    assert!(opened.binaries[1].data.is_empty());
    assert_eq!(&opened.inner_key[..], &random()[76..]);
}

/// Invariant: Contents longer than the size asked for and a cost no reader accepts are refused at a seal, the first with the bytes needed.
/// Regression: The cost was checked only when a file is read, so a vault was written that nothing opens.
/// Owner: domain
#[test]
fn what_does_not_fit_is_not_sealed() {
    let try_seal = |cost, document: &[u8]| {
        let c = contents(document);
        seal(&compute(), PASSPHRASE, cost, &random(), &c, 4096).err()
    };
    assert_eq!(try_seal(CHEAP, &[b'x'; 5000]), Some(Error::Full(83 + 5000)));
    let dear = Cost {
        memory_kib: 2 * 1024 * 1024,
        ..CHEAP
    };
    assert_eq!(try_seal(dear, b"x"), Some(Error::Cost));
}

// --- Headers ---------------------------------------------------------------

const CHACHA20: [u8; 16] = [
    0xD6, 0x03, 0x8A, 0x2B, 0x8B, 0x6F, 0x4C, 0xB5, 0xA5, 0x24, 0x33, 0x9A, 0x31, 0xDB, 0xB5, 0x9A,
];
const ARGON2ID: [u8; 16] = [
    0x9E, 0x29, 0x8B, 0x19, 0x56, 0xDB, 0x47, 0x73, 0xB2, 0x3D, 0xFC, 0x3E, 0xC6, 0xF0, 0xA1, 0xE6,
];
/// A header with each part set, for the refusals.
#[derive(Clone)]
struct Head {
    version: u32,
    cipher: [u8; 16],
    compression: u32,
    kdf: [u8; 16],
    salt_len: usize,
    memory: u64,
    passes: u64,
    lanes: u32,
    argon_version: Option<u32>,
    secret_key: Option<Vec<u8>>,
    extra: Option<u8>,
}

fn head() -> Head {
    Head {
        version: 0x0004_0000,
        cipher: CHACHA20,
        compression: 0,
        kdf: ARGON2ID,
        salt_len: 32,
        memory: 8 * 1024 * 1024,
        passes: 1,
        lanes: 1,
        argon_version: Some(0x13),
        secret_key: None,
        extra: None,
    }
}

fn field(id: u8, value: &[u8], out: &mut Vec<u8>) {
    out.push(id);
    out.extend_from_slice(&(value.len() as u32).to_le_bytes());
    out.extend_from_slice(value);
}

fn item(kind: u8, name: &[u8], value: &[u8], out: &mut Vec<u8>) {
    out.push(kind);
    out.extend_from_slice(&(name.len() as u32).to_le_bytes());
    out.extend_from_slice(name);
    out.extend_from_slice(&(value.len() as u32).to_le_bytes());
    out.extend_from_slice(value);
}

/// A file of the header, its hash and a stand-in HMAC, nothing more.
fn file(h: &Head) -> Vec<u8> {
    let mut out = vec![];
    out.extend_from_slice(&0x9AA2_D903u32.to_le_bytes());
    out.extend_from_slice(&0xB54B_FB67u32.to_le_bytes());
    out.extend_from_slice(&h.version.to_le_bytes());
    field(2, &h.cipher, &mut out);
    field(3, &h.compression.to_le_bytes(), &mut out);
    field(4, &[1; 32], &mut out);
    field(7, &[2; 12], &mut out);
    let mut kdf = vec![0, 1];
    item(0x42, b"$UUID", &h.kdf, &mut kdf);
    item(0x42, b"S", &vec![3; h.salt_len], &mut kdf);
    item(0x05, b"I", &h.passes.to_le_bytes(), &mut kdf);
    item(0x05, b"M", &h.memory.to_le_bytes(), &mut kdf);
    item(0x04, b"P", &h.lanes.to_le_bytes(), &mut kdf);
    if let Some(v) = h.argon_version {
        item(0x04, b"V", &v.to_le_bytes(), &mut kdf);
    }
    if let Some(k) = &h.secret_key {
        item(0x42, b"K", k, &mut kdf);
    }
    kdf.push(0);
    field(11, &kdf, &mut out);
    if let Some(id) = h.extra {
        field(id, b"x", &mut out);
    }
    field(0, &[0x0D, 0x0A, 0x0D, 0x0A], &mut out);
    let hash = sha256(&out);
    out.extend_from_slice(&hash);
    out.extend_from_slice(&[0; 32]);
    out
}

/// Invariant: A header stating the least or the most cost a reader accepts is read, and so is one whose secret key is there but empty, which is what having none is.
/// Regression: A limit was off by one, or an empty secret key was taken for one, so a database another program saved was refused.
/// Owner: domain
#[test]
fn a_header_at_either_end_of_the_limits_is_read() {
    assert_eq!(inspect(&file(&head())).map(|h| h.cost), Ok(CHEAP));
    let most = with(|h| (h.memory, h.passes, h.lanes) = (1 << 30, 100, 64));
    assert!(inspect(&file(&most)).is_ok());
    let empty = with(|h| h.secret_key = Some(vec![]));
    assert!(inspect(&file(&empty)).is_ok());
}

/// Invariant: A stated cost outside the limits is refused before any key derivation, one too large for its number and one that is no whole number of KiB included.
/// Regression: The stated memory or passes were cut to 32 bits before they were checked, so an absurd cost passed as a small one.
/// Owner: domain
#[test]
fn a_cost_outside_the_limits_is_refused_before_any_work() {
    assert_refused(&[
        (with(|h| h.memory = (1 << 30) + 1024), Error::Cost),
        (with(|h| h.memory = (8 << 20) + 1), Error::Cost),
        // Cut to 32 bits, each is the least a reader accepts.
        (with(|h| h.memory = (1 << 42) + (8 << 20)), Error::Cost),
        (with(|h| h.passes = (1 << 32) + 1), Error::Cost),
    ]);
}

/// A header with one change.
fn with(change: impl FnOnce(&mut Head)) -> Head {
    let mut h = head();
    change(&mut h);
    h
}

/// Every header is refused as its error, by `inspect` and by `open`, with no
/// key derivation run.
fn assert_refused(cases: &[(Head, Error)]) {
    let before = stretches();
    for (i, (h, error)) in cases.iter().enumerate() {
        assert_eq!(inspect(&file(h)).err(), Some(*error), "case {i}");
        assert_eq!(
            open(&compute(), &file(h), PASSPHRASE).err(),
            Some(*error),
            "case {i}"
        );
    }
    assert_eq!(stretches(), before);
}

/// Invariant: A version whose high bits are set, a header field of KDBX 3 and a salt shorter or longer than the limits are refused, before any key derivation.
/// Regression: The major version was read from one byte or masked, so a file of another version was opened as version 4.
/// Owner: domain
#[test]
fn a_version_or_field_this_reader_does_not_know_is_refused() {
    let newer = Error::Newer {
        major: 132,
        minor: 0,
    };
    assert_refused(&[
        // 4 with its high bit set, which the cross-check once found read as 4.
        (with(|h| h.version = 0x0084_0000), newer),
        // A KDBX 3 field in a version 4 file.
        (with(|h| h.extra = Some(5)), Error::UnknownField(5)),
        (with(|h| h.salt_len = 7), Error::Damaged),
        (with(|h| h.salt_len = 65), Error::Damaged),
    ]);
}

/// Invariant: A file cut anywhere in its header, or in the hash and HMAC after it, is refused.
/// Regression: A header cut short was read with the fields it had, so a truncated file asked for its passphrase.
/// Owner: domain
#[test]
fn a_file_cut_in_its_header_is_refused() {
    let f = file(&head());
    for cut in 0..f.len() {
        assert!(inspect(&f[..cut]).is_err(), "cut at {cut}");
    }
}

// --- Damage ------------------------------------------------------------------

/// Invariant: A file with a byte of its header, of a block's length or of its last block's HMAC changed, cut inside or after its blocks, or with a byte after the last, is refused as damaged.
/// Regression: The last, empty block's HMAC was not checked or what follows it was ignored, so a file cut or added to on a stick opened.
/// Owner: domain
#[test]
fn a_file_with_one_byte_changed_or_cut_is_not_opened() {
    let file = sealed(b"<KeePassFile>secrets</KeePassFile>", 4096);
    let header_len = 249;
    assert!(open(&compute(), &file, PASSPHRASE).is_ok());
    let seed_at = file
        .windows(32)
        .position(|w| w == &random()[..32])
        .expect("the master seed stands in the header");
    for (what, at) in [
        ("master seed", seed_at + 5),
        ("block length", header_len + 64 + 32),
        ("last block's HMAC", file.len() - 36),
    ] {
        let mut bad = file.clone();
        bad[at] ^= 0x01;
        assert_eq!(
            open(&compute(), &bad, PASSPHRASE).err(),
            Some(Error::Damaged),
            "{what} (byte {at})"
        );
    }
    // Cut after the last block, in the empty block, and in the middle of one.
    for cut in [file.len() - 36, file.len() - 1, file.len() - 36 - 100] {
        assert_eq!(
            open(&compute(), &file[..cut], PASSPHRASE).err(),
            Some(Error::Damaged),
            "cut at {cut}"
        );
    }
    // Something after the empty block.
    let mut more = file.clone();
    more.push(0);
    assert_eq!(
        open(&compute(), &more, PASSPHRASE).err(),
        Some(Error::Damaged)
    );
}

/// Invariant: A file longer than the largest vault is refused before any key derivation.
/// Regression: The length was checked only once the body was read, so a huge file took its memory and a derivation first.
/// Owner: domain
#[test]
fn a_file_too_long_for_the_largest_vault_is_refused_before_any_work() {
    let before = stretches();
    let head = file(&head());
    let mut f = vec![0u8; head.len() + MAX_STORED + 1];
    f[..head.len()].copy_from_slice(&head);
    assert_eq!(inspect(&f).err(), Some(Error::TooLarge));
    assert_eq!(
        open(&compute(), &f, PASSPHRASE).err(),
        Some(Error::TooLarge)
    );
    assert_eq!(stretches(), before);
}

/// Invariant: Opening a file runs one key derivation, and a file whose stated cost was changed is refused without any.
/// Regression: The header's hash was checked after the derivation, so a changed file made the device work for minutes before it was refused.
/// Owner: domain
#[test]
fn the_derivation_runs_once_for_a_file_and_not_for_a_refusal() {
    let file = sealed(b"<x/>", 4096);
    let before = stretches();
    open(&compute(), &file, PASSPHRASE).expect("opens");
    assert_eq!(stretches(), before + 1);
    // A refusal the header's hash gives, a changed cost within the limits
    // among them, runs no derivation.
    let before = stretches();
    for bad in [with_passes(&file, 2), with_memory(&file, 16 * 1024)] {
        assert_eq!(
            open(&compute(), &bad, PASSPHRASE).err(),
            Some(Error::Damaged)
        );
    }
    assert_eq!(stretches(), before);
}

/// The Argon2 parameter dictionary's entry `key` (a one-letter name, its type
/// byte before it), the offset of its value in `file`.
fn kdf_value_at(file: &[u8], key: u8, kind: u8, len: u8) -> usize {
    let head = [kind, 1, 0, 0, 0, key, len, 0, 0, 0];
    file.windows(head.len())
        .position(|w| w == head)
        .expect("the parameter stands in the header")
        + head.len()
}

/// `file` with the Argon2 passes written as `passes`, the header's hash left as it was.
fn with_passes(file: &[u8], passes: u64) -> Vec<u8> {
    let at = kdf_value_at(file, b'I', 5, 8);
    let mut f = file.to_vec();
    f[at..at + 8].copy_from_slice(&passes.to_le_bytes());
    f
}

/// `file` with the Argon2 memory written as `kib`, the header's hash left as it was.
fn with_memory(file: &[u8], kib: u64) -> Vec<u8> {
    let at = kdf_value_at(file, b'M', 5, 8);
    let mut f = file.to_vec();
    f[at..at + 8].copy_from_slice(&(kib * 1024).to_le_bytes());
    f
}

/// Invariant: A file that fills its last block exactly, and one that begins another, is sealed in the one buffer reserved for it and opens with every byte.
/// Regression: The room for the file was worked out a block short, so the buffer grew and a large vault took twice its memory.
/// Owner: domain
#[test]
fn a_vault_of_several_blocks_is_sealed_and_opened() {
    // About a second in a debug build: a block is a megabyte, and each file is encrypted,
    // authenticated and read back.
    const MIB: usize = 1024 * 1024;
    let document = b"<KeePassFile>secrets</KeePassFile>";
    for (plain_len, blocks) in [(MIB, 1), (MIB + 32_768, 2)] {
        let file = sealed(document, plain_len);
        // The header with its hash and HMAC, and 36 bytes for each block and the empty one after.
        assert_eq!(file.len(), 313 + plain_len + 36 * (blocks + 1));
        assert_eq!(file.capacity(), file.len(), "{plain_len}");
        let opened = open(&compute(), &file, PASSPHRASE).expect("opened");
        // The inner header (stream id, key, end) comes off the front.
        let inner = (5 + 4) + (5 + 64) + 5;
        assert_eq!(opened.document.len(), plain_len - inner);
        let (start, rest) = opened.document.split_at(document.len());
        assert!(start == document && rest.iter().all(|&b| b == b'\n'));
    }
}

/// Invariant: A file of more than one block that pykeepass wrote opens with its attachment whole.
/// Regression: The blocks were joined or numbered another way than KeePass numbers them, which a file of one block does not show.
/// Owner: domain
#[test]
fn a_file_pykeepass_wrote_with_a_megabyte_attachment_opens() {
    // The stream is more than one block: the attachment is 1.2 MiB.
    let file = vector("kdbx", "pykeepass-chacha20-argon2id-plain-large.kdbx");
    assert!(file.len() > 1024 * 1024);
    let opened = open(&compute(), &file, PASSPHRASE).expect("opened");
    assert!(has(&opened.document, b"<Value>Example</Value>"));
    assert_eq!(opened.binaries.len(), 1);
    let data = &opened.binaries[0].data;
    assert_eq!(data.len(), 1200 * 1024);
    let digest: String = sha256(data).iter().map(|b| format!("{b:02x}")).collect();
    assert_eq!(
        digest,
        "7e36854b87ab32660282cf3a40f7c4f2f555c5102facb9120d880dcc82d2bef5"
    );
}
