//! The reference's example proofs (`tools/vectors/opentimestamps/`) and
//! proofs built here, read and checked against block headers.

use faraday_crypto::work::Compute;
use faraday_ots::{Error, HashOp, Header, Network, Outcome, Proof};
use sha2::{Digest, Sha256};
use std::fs;
use std::path::PathBuf;

fn compute() -> Compute {
    Compute::new(faraday_crypto::work::Hooks {
        count: |_| {},
        stop: || false,
        progress: |_, _| {},
    })
}

fn vectors() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tools/vectors/opentimestamps")
}

fn example(name: &str) -> Vec<u8> {
    fs::read(vectors().join("examples").join(name)).unwrap()
}

fn header_at(height: u32) -> Header {
    let hex = fs::read_to_string(vectors().join(format!("headers/{height}.hex"))).unwrap();
    Header::parse(Network::Mainnet, &unhex(hex.trim())).unwrap()
}

fn unhex(s: &str) -> Vec<u8> {
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap())
        .collect()
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

const HEIGHTS: [u32; 6] = [129405, 358391, 455605, 465751, 466906, 912095];

/// Invariant: Each recorded block header hashes to the block hash the chain gives it.
/// Regression: The header is hashed once, or its hash is not reversed into the order block hashes are written in.
/// Owner: domain
#[test]
fn every_recorded_header_hashes_to_its_recorded_block_hash() {
    for h in HEIGHTS {
        let hash = fs::read_to_string(vectors().join(format!("headers/{h}.hash"))).unwrap();
        assert_eq!(hex(&header_at(h).block_hash()), hash.trim(), "height {h}");
    }
}

/// The report of `proof` for the file `data`, taken with the proof's own hash.
fn report_for(proof_name: &str, data: &[u8], height: u32) -> faraday_ots::Report {
    let proof = Proof::parse(&compute(), &example(proof_name)).unwrap();
    proof.verify(
        &compute(),
        &proof.file_op().digest(data),
        &header_at(height),
    )
}

fn matched(height: u32, report: &faraday_ots::Report, time: u32) {
    assert!(report.file_matches);
    assert!(report.committed());
    assert!(report.paths.iter().any(|o| matches!(
        o,
        Outcome::BitcoinMatched { height: h, time: t, .. } if *h == height && *t == time
    )));
}

/// Invariant: A real proof whose path is SHA-256 alone is committed by the block it names, with that block's time.
/// Regression: The merkle root or the time is read from the wrong bytes of the header.
/// Owner: domain
#[test]
fn a_gdp_proof_through_sha256_only_is_committed_by_its_block() {
    let proof = Proof::parse(&compute(), &example("gdp2q25-2nd.pdf.ots")).unwrap();
    let r = proof.verify(&compute(), proof.file_digest(), &header_at(912095));
    matched(912095, &r, 1756386670);
}

/// Invariant: A path through the calendar's RIPEMD-160 reaches its block and counts as committed.
/// Regression: RIPEMD-160 is left out of the hashes that count, so the reference's older proofs read as not committed.
/// Owner: domain
#[test]
fn a_path_through_ripemd160_reaches_its_block_and_is_counted() {
    // The reference's older proofs go through the calendar's RIPEMD-160.
    let r = report_for("hello-world.txt.ots", &example("hello-world.txt"), 358391);
    assert!(r.file_matches);
    assert!(r.committed());
    assert!(matches!(
        r.paths.as_slice(),
        [Outcome::BitcoinMatched { height: 358391, .. }]
    ));
}

/// Invariant: A file other than the one stamped does not match the proof, and no path of the proof is reported for it.
/// Regression: The paths are walked from the file's digest whether or not it is the proof's.
/// Owner: domain
#[test]
fn a_file_with_other_bytes_does_not_match_the_proof() {
    let r = report_for("hello-world.txt.ots", b"Hello World\n", 358391);
    assert!(!r.file_matches);
    assert!(r.paths.is_empty());
    assert!(!r.committed());
}

/// Invariant: The reference's bad stamp, whose path does not reach the merkle root of the block it names, is reported as a mismatch at that height.
/// Regression: A Bitcoin attestation is reported as matched without comparing the path's value with the header's merkle root.
/// Owner: domain
#[test]
fn the_bad_stamp_does_not_reach_the_block_it_names() {
    let r = report_for("bad-stamp.txt.ots", &example("bad-stamp.txt"), 358391);
    assert!(r.file_matches);
    assert!(!r.committed());
    assert_eq!(r.paths, vec![Outcome::BitcoinMismatch { height: 358391 }]);
}

/// Invariant: A proof whose file hash is SHA-1 is named and not counted as committed, even where its path reaches the block.
/// Regression: The file's own hash is not checked as a hash that counts, so a SHA-1 collision's file reads as committed.
/// Owner: domain
#[test]
fn a_proof_taken_with_sha1_is_named_and_not_counted() {
    let proof = Proof::parse(&compute(), &example("bitcoin.pdf.ots")).unwrap();
    assert_eq!(proof.file_op(), HashOp::Sha1);
    let r = proof.verify(&compute(), proof.file_digest(), &header_at(465751));
    assert!(!r.committed());
    assert_eq!(
        r.paths,
        vec![Outcome::BitcoinNotCounted {
            height: 465751,
            op: HashOp::Sha1,
            reaches_header: true
        }]
    );
}

/// Invariant: Every attestation on a proof's tree is listed: its block, its pending calendars and another chain's.
/// Regression: The walk stops at the first attestation it meets.
/// Owner: domain
#[test]
fn several_attestations_are_each_listed() {
    let r = report_for(
        "different-blockchains.txt.ots",
        &example("different-blockchains.txt"),
        455605,
    );
    matched(455605, &r, 1488561937);
    let pending = r
        .paths
        .iter()
        .filter(|o| matches!(o, Outcome::Pending { .. }))
        .count();
    assert_eq!(pending, 2);
    assert!(r.paths.contains(&Outcome::Pending {
        uri: "https://eth.ots.eternitywall.com".into()
    }));
    assert!(r.paths.contains(&Outcome::Ethereum { height: 3_283_713 }));
    assert_eq!(r.paths.len(), 4);
}

/// Invariant: A pending proof lists each calendar it waits on, in the order of its tree.
/// Regression: Pending attestations below a merkle step are dropped, or listed out of order.
/// Owner: domain
#[test]
fn pending_proofs_list_their_calendars() {
    let h = header_at(358391);
    let cases: [(&str, &str, &[&str]); 3] = [
        (
            "incomplete.txt",
            "incomplete.txt.ots",
            &["https://alice.btc.calendar.opentimestamps.org"],
        ),
        (
            "two-calendars.txt",
            "two-calendars.txt.ots",
            &[
                "https://alice.btc.calendar.opentimestamps.org",
                "https://bob.btc.calendar.opentimestamps.org",
            ],
        ),
        (
            "merkle1.txt",
            "merkle1.txt.ots",
            &[
                "https://alice.btc.calendar.opentimestamps.org",
                "https://bob.btc.calendar.opentimestamps.org",
            ],
        ),
    ];
    for (file, ots, uris) in cases {
        let proof = Proof::parse(&compute(), &example(ots)).unwrap();
        let r = proof.verify(&compute(), &Sha256::digest(example(file)), &h);
        assert!(r.file_matches, "{ots}");
        assert!(!r.committed());
        let got: Vec<&str> = r
            .paths
            .iter()
            .map(|o| match o {
                Outcome::Pending { uri } => uri.as_str(),
                other => panic!("{ots}: {other:?}"),
            })
            .collect();
        assert_eq!(got, uris, "{ots}");
    }
}

/// Invariant: An attestation of a notary Faraday does not know is listed by its tag, beside the known ones in the tree's order.
/// Regression: An unknown attestation is dropped, or ends the reading of its node.
/// Owner: domain
#[test]
fn an_unknown_notary_is_listed_by_its_tag() {
    let proof = Proof::parse(&compute(), &example("known-and-unknown-notary.txt.ots")).unwrap();
    let r = proof.verify(
        &compute(),
        &Sha256::digest(example("known-and-unknown-notary.txt")),
        &header_at(358391),
    );
    assert_eq!(r.paths.len(), 2);
    assert!(matches!(r.paths[0], Outcome::Pending { .. }));
    assert_eq!(
        r.paths[1],
        Outcome::Unknown {
            tag: [1, 2, 3, 4, 5, 6, 7, 8]
        }
    );
}

/// Invariant: The reference's invalid examples are refused, each for its own reason.
/// Regression: A version other than 1, a value over the length limit or a file hash the format does not name is read.
/// Owner: domain
#[test]
fn the_references_invalid_examples_are_refused() {
    let read = |n: &str| fs::read(vectors().join("examples/invalid").join(n)).unwrap();
    assert_eq!(
        Proof::parse(&compute(), &read("bad-major-version.ots")).unwrap_err(),
        Error::NotVersion1(0xff)
    );
    assert_eq!(
        Proof::parse(&compute(), &read("exceeds-max-msg-length.ots")).unwrap_err(),
        Error::ResultTooLong
    );
    assert_eq!(
        Proof::parse(&compute(), &read("invalid-file-digest-type.ots")).unwrap_err(),
        Error::BadFileHashOp
    );
}

/// Invariant: A proof cut short anywhere is refused, never read as a shorter proof.
/// Regression: The end of the bytes is taken as the end of a node, so a cut proof reads with its last attestations missing.
/// Owner: domain
#[test]
fn every_shortened_example_is_refused() {
    for name in ["hello-world.txt.ots", "different-blockchains.txt.ots"] {
        let bytes = example(name);
        for n in 0..bytes.len() {
            assert!(
                Proof::parse(&compute(), &bytes[..n]).is_err(),
                "{name} cut to {n}"
            );
        }
    }
}

/// Invariant: A proof with a byte after its tree, a changed magic or no bytes is refused, the last as cut short.
/// Regression: Bytes after the tree are ignored, or the magic is compared only as far as the input goes.
/// Owner: domain
#[test]
fn a_changed_magic_or_trailing_byte_is_refused() {
    let mut b = example("hello-world.txt.ots");
    b.push(0);
    assert_eq!(
        Proof::parse(&compute(), &b).unwrap_err(),
        Error::TrailingBytes
    );
    let mut b = example("hello-world.txt.ots");
    b[3] ^= 1;
    assert_eq!(Proof::parse(&compute(), &b).unwrap_err(), Error::BadMagic);
    assert_eq!(Proof::parse(&compute(), b"").unwrap_err(), Error::Truncated);
}

// Proofs built here.

const MAGIC: &[u8] = b"\x00OpenTimestamps\x00\x00Proof\x00\xbf\x89\xe2\xe8\x84\xe8\x92\x94";

fn varuint(mut n: u64) -> Vec<u8> {
    let mut v = Vec::new();
    loop {
        let b = (n & 0x7f) as u8;
        n >>= 7;
        if n == 0 {
            v.push(b);
            return v;
        }
        v.push(b | 0x80);
    }
}

fn varbytes(b: &[u8]) -> Vec<u8> {
    [varuint(b.len() as u64), b.to_vec()].concat()
}

fn proof_of(file_op: u8, digest: &[u8], tree: &[u8]) -> Vec<u8> {
    [MAGIC, &[1], &[file_op], digest, tree].concat()
}

fn attestation(tag: [u8; 8], payload: &[u8]) -> Vec<u8> {
    [&[0x00][..], &tag, &varbytes(payload)].concat()
}

const BTC: [u8; 8] = [0x05, 0x88, 0x96, 0x0d, 0x73, 0xd7, 0x19, 0x01];
const PENDING: [u8; 8] = [0x83, 0xdf, 0xe3, 0x0d, 0x2e, 0xf9, 0x0c, 0x8e];

fn parse(tree: &[u8]) -> Result<Proof, Error> {
    Proof::parse(&compute(), &proof_of(0x08, &[7; 32], tree))
}

/// Invariant: An unknown operation, an empty or long argument, a result over 4,096 bytes, a height over 32 bits, a long or overfull payload and a bad calendar address are each refused.
/// Regression: One of the reader's bounds or checks is dropped, so a hostile proof builds what the format does not allow.
/// Owner: domain
#[test]
fn what_a_proof_may_not_hold_is_refused() {
    let btc = attestation(BTC, &varuint(1));
    // An unknown operation.
    assert_eq!(parse(&[0x09]).unwrap_err(), Error::UnknownOp);
    // An append of nothing, and one over 4,096 bytes.
    assert_eq!(parse(&[0xf0, 0x00]).unwrap_err(), Error::EmptyArgument);
    let long = [vec![0xf0], varbytes(&[1; 4097])].concat();
    assert_eq!(parse(&long).unwrap_err(), Error::ArgumentTooLong);
    // A result over 4,096 bytes from arguments each within the limit.
    let big = [
        vec![0xf0],
        varbytes(&[1; 4096]),
        vec![0xf1],
        varbytes(&[2; 1]),
        btc.clone(),
    ]
    .concat();
    assert_eq!(parse(&big).unwrap_err(), Error::ResultTooLong);
    // A height over 32 bits.
    assert_eq!(
        parse(&attestation(BTC, &varuint(1 << 32))).unwrap_err(),
        Error::HeightTooLarge
    );
    // A payload over 8,192 bytes, and one with bytes after its height.
    assert_eq!(
        parse(&attestation([9; 8], &[0; 8193])).unwrap_err(),
        Error::PayloadTooLong
    );
    assert_eq!(
        parse(&attestation(BTC, &[1, 0])).unwrap_err(),
        Error::PayloadTrailingBytes
    );
    // A calendar address with a space, and one over 1,000 bytes.
    assert_eq!(
        parse(&attestation(PENDING, &varbytes(b"http://a b"))).unwrap_err(),
        Error::UriInvalid
    );
    assert_eq!(
        parse(&attestation(PENDING, &varbytes(&[b'a'; 1001]))).unwrap_err(),
        Error::UriTooLong
    );
}

/// Invariant: A tree is read to 256 levels and refused one deeper.
/// Regression: The depth is counted per node rather than down the path, or off by one.
/// Owner: domain
#[test]
fn a_tree_is_read_to_its_depth_limit_and_no_deeper() {
    let btc = attestation(BTC, &varuint(1));
    // The root is one level: 255 operations below it are the most.
    let chain = |n: usize| [vec![0x08; n], btc.clone()].concat();
    assert!(parse(&chain(255)).is_ok());
    assert_eq!(parse(&chain(256)).unwrap_err(), Error::TooDeep);
}

/// A header at the easiest target (regtest's) with the given merkle root,
/// its nonce found by trial.
fn mined(root: &[u8]) -> Header {
    Header::parse(Network::Regtest, &mined_bytes(root)).unwrap()
}

/// The 80 bytes of [`mined`]'s header.
fn mined_bytes(root: &[u8]) -> [u8; 80] {
    let mut raw = [0u8; 80];
    raw[0] = 4;
    raw[36..68].copy_from_slice(root);
    raw[68..72].copy_from_slice(&1_700_000_000u32.to_le_bytes());
    raw[72..76].copy_from_slice(&0x207f_ffffu32.to_le_bytes());
    for nonce in 0u32.. {
        raw[76..80].copy_from_slice(&nonce.to_le_bytes());
        if Header::parse(Network::Regtest, &raw).is_ok() {
            return raw;
        }
    }
    unreachable!()
}

fn sha256(b: &[u8]) -> Vec<u8> {
    Sha256::digest(b).to_vec()
}

/// Invariant: Append, prepend, hexlify, reverse and SHA-256 are applied in the order the path gives, and the result is compared with the header's merkle root.
/// Regression: An operation's arguments are put on the wrong side, hexlify writes upper case, or the steps are applied in another order.
/// Owner: domain
#[test]
fn each_operation_is_applied_in_order() {
    let digest = [5u8; 32];
    // append, prepend, hexlify, reverse, sha256.
    let mut v = digest.to_vec();
    v.extend_from_slice(b"ab");
    let mut w = b"cd".to_vec();
    w.extend_from_slice(&v);
    let hx: Vec<u8> = hex(&w).into_bytes();
    let rev: Vec<u8> = hx.iter().rev().copied().collect();
    let root = sha256(&rev);
    let tree = [
        vec![0xf0],
        varbytes(b"ab"),
        vec![0xf1],
        varbytes(b"cd"),
        vec![0xf3, 0xf2, 0x08],
        attestation(BTC, &varuint(7)),
    ]
    .concat();
    let proof = Proof::parse(&compute(), &proof_of(0x08, &digest, &tree)).unwrap();
    let r = proof.verify(&compute(), &digest, &mined(&root));
    assert!(r.committed());
    let r = proof.verify(&compute(), &digest, &mined(&[0; 32]));
    assert_eq!(r.paths, vec![Outcome::BitcoinMismatch { height: 7 }]);
}

/// Invariant: A path with a SHA-1 step stays uncounted through the SHA-256 steps after it.
/// Regression: A later hash that counts clears what an earlier uncounted one set.
/// Owner: domain
#[test]
fn a_sha1_step_before_sha256_steps_is_named_and_not_counted() {
    let digest = [5u8; 32];
    let mut v = HashOp::Sha1.digest(&digest);
    v.extend_from_slice(&[9; 12]);
    let root = sha256(&sha256(&v));
    let tree = [
        vec![0x02, 0xf0],
        varbytes(&[9; 12]),
        vec![0x08, 0x08],
        attestation(BTC, &varuint(7)),
    ]
    .concat();
    let proof = Proof::parse(&compute(), &proof_of(0x08, &digest, &tree)).unwrap();
    let r = proof.verify(&compute(), &digest, &mined(&root));
    assert_eq!(
        r.paths,
        vec![Outcome::BitcoinNotCounted {
            height: 7,
            op: HashOp::Sha1,
            reaches_header: true
        }]
    );
    assert!(!r.committed());
}

/// Invariant: Of several uncounted hashes on a path, the first is the one named.
/// Regression: Each uncounted hash replaces the one named before it.
/// Owner: domain
#[test]
fn the_first_uncounted_hash_on_a_path_is_the_one_named() {
    let digest = [5u8; 32];
    let root = HashOp::Keccak256.digest(
        &HashOp::Sha1
            .digest(&digest)
            .iter()
            .chain(&[9u8; 12])
            .copied()
            .collect::<Vec<u8>>(),
    );
    let tree = [
        vec![0x02, 0xf0],
        varbytes(&[9; 12]),
        vec![0x67],
        attestation(BTC, &varuint(7)),
    ]
    .concat();
    let proof = Proof::parse(&compute(), &proof_of(0x08, &digest, &tree)).unwrap();
    let r = proof.verify(&compute(), &digest, &mined(&root));
    assert_eq!(
        r.paths,
        vec![Outcome::BitcoinNotCounted {
            height: 7,
            op: HashOp::Sha1,
            reaches_header: true
        }]
    );
}

/// Invariant: A header is 80 bytes and its hash meets its own target, which must be positive and within 256 bits.
/// Regression: A header of another length is cut or padded, the proof of work is not checked, or a zero, negative or oversized target is read.
/// Owner: domain
#[test]
fn a_header_is_80_bytes_and_meets_its_own_target() {
    let raw = unhex(
        fs::read_to_string(vectors().join("headers/358391.hex"))
            .unwrap()
            .trim(),
    );
    assert_eq!(
        Header::parse(Network::Mainnet, &raw[..79]).unwrap_err(),
        Error::HeaderLength
    );

    // A changed nonce no longer meets the real network's target.
    let mut bad = raw.clone();
    bad[76] ^= 1;
    assert_eq!(
        Header::parse(Network::Mainnet, &bad).unwrap_err(),
        Error::HeaderWork
    );
    // A zero, a negative and an oversized target.
    for bits in [0u32, 0x0480_0001, 0xff12_3456, 0x2200_0100] {
        let mut b = raw.clone();
        b[72..76].copy_from_slice(&bits.to_le_bytes());
        assert_eq!(
            Header::parse(Network::Mainnet, &b).unwrap_err(),
            Error::HeaderTarget,
            "{bits:#x}"
        );
    }
}

/// Invariant: The Keccak-256 operation is the original Keccak's, whose hash of nothing is the published value.
/// Regression: The operation is written over SHA3-256, whose padding differs.
/// Owner: domain
#[test]
fn keccak256_of_nothing_is_the_published_value() {
    // The empty string's Keccak-256 (the original padding, not SHA3-256).
    assert_eq!(
        hex(&HashOp::Keccak256.digest(b"")),
        "c5d2460186f7233c927e7db2dcc703c0e500b653ca82273b7bfad8045d85a470"
    );
}

/// Invariant: A tree whose operations together make over 16 MiB of values is refused, though each value is within its limit.
/// Regression: The work is counted per value or per node, so a proof of 64 KiB makes gigabytes.
/// Owner: domain
#[test]
fn a_tree_whose_operations_make_over_16_mib_is_refused() {
    // A prepend that makes a value of 4,095 bytes, then distinct one-byte
    // appends at that node, each making 4,096 bytes and followed by 250
    // reversals of it, each at a node of its own.
    let end = attestation([9; 8], &[]);
    let build = |n: usize| {
        let mut tree = vec![0xf1];
        tree.extend(varbytes(&[1; 4063]));
        for i in 0..n {
            if i + 1 < n {
                tree.push(0xff);
            }
            tree.push(0xf0);
            tree.extend(varbytes(&[i as u8]));
            tree.extend(vec![0xf2; 250]);
            tree.extend(&end);
        }
        proof_of(0x08, &[7; 32], &tree)
    };
    // 16 of them make 15.7 MiB, 17 make 16.7.
    assert!(Proof::parse(&compute(), &build(16)).is_ok());
    let big = build(17);
    assert!(big.len() < 65536);
    assert_eq!(
        Proof::parse(&compute(), &big).unwrap_err(),
        Error::TooMuchWork
    );
}

/// Invariant: A tree of more than 16,384 entries is refused.
/// Regression: The entries are counted per node, so side-by-side branches pass the bound.
/// Owner: domain
#[test]
fn a_tree_of_over_16384_entries_is_refused() {
    // Distinct appends, each followed by a chain of reversals and an
    // attestation, side by side: the values are a few bytes.
    let end = attestation([9; 8], &[]);
    let build = |entries: usize| {
        let mut tree = Vec::new();
        let mut left = entries;
        let mut i = 0u16;
        while left > 0 {
            let chain = (left - 2).min(252);
            left -= chain + 2;
            if left > 0 {
                tree.push(0xff);
            }
            tree.push(0xf0);
            tree.extend(varbytes(&i.to_be_bytes()));
            tree.extend(vec![0xf2; chain]);
            tree.extend(&end);
            i += 1;
        }
        proof_of(0x08, &[7; 32], &tree)
    };
    assert!(Proof::parse(&compute(), &build(16384)).is_ok());
    let big = build(16385);
    assert!(big.len() < 65536);
    assert_eq!(
        Proof::parse(&compute(), &big).unwrap_err(),
        Error::TooManyEntries
    );
}

/// Invariant: What the reference refuses is refused here: a version byte other than 1, a number in ten bytes, the same operation twice at a node before its subtree is read, and Keccak-256 as the file's hash.
/// Regression: The version is read as a whole number, a long number is cut, a repeated operation is read, or Keccak is taken as a file hash.
/// Owner: domain
#[test]
fn what_the_reference_refuses_is_refused_here() {
    let btc = attestation(BTC, &varuint(1));
    // A first version byte other than 1, even the start of a longer number.
    let v = |version: &[u8]| [MAGIC, version, &[0x08], &[0; 32], &btc].concat();
    assert_eq!(
        Proof::parse(&compute(), &v(&[0x81, 0x00])).unwrap_err(),
        Error::NotVersion1(0x81)
    );
    // A number in ten bytes, and in nine.
    let mut ten = vec![0x85];
    ten.extend([0x80; 8]);
    ten.push(0x00);
    assert_eq!(
        parse(&attestation(BTC, &ten)).unwrap_err(),
        Error::VaruintTooLong
    );
    let mut nine = vec![0x85];
    nine.extend([0x80; 7]);
    nine.push(0x00);
    assert!(parse(&attestation(BTC, &nine)).is_ok());
    // The same operation twice at one node: an append of the same bytes, a
    // hash, a reversal; two appends of different bytes are read.
    let twice = |op: &[u8]| {
        [
            vec![0xff],
            op.to_vec(),
            btc.clone(),
            op.to_vec(),
            btc.clone(),
        ]
        .concat()
    };
    for op in [&[0x08][..], &[0xf0, 1, 5]] {
        assert_eq!(
            parse(&twice(op)).unwrap_err(),
            Error::RepeatedOperation,
            "{op:?}"
        );
    }
    let two = [
        vec![0xff, 0xf0, 1, 5],
        btc.clone(),
        vec![0xf0, 1, 6],
        btc.clone(),
    ]
    .concat();
    assert!(parse(&two).is_ok());
    // A repeated operation is refused as repeated, whatever is below it:
    // here its subtree is cut short.
    let cut = [vec![0xff, 0xf2], btc.clone(), vec![0xf2, 0x00]].concat();
    assert_eq!(parse(&cut).unwrap_err(), Error::RepeatedOperation);
    // Keccak-256 as the file's hash.
    assert_eq!(
        Proof::parse(&compute(), &proof_of(0x67, &[0; 32], &btc)).unwrap_err(),
        Error::FileHashKeccak256
    );
}

/// Invariant: A header's target above its network's limit is refused, and a real mainnet header is within every network's limit.
/// Regression: A network's limit is read from another network's row, or the comparison of targets is turned round.
/// Owner: domain
#[test]
fn a_header_target_above_its_networks_limit_is_refused() {
    let raw = unhex(
        fs::read_to_string(vectors().join("headers/358391.hex"))
            .unwrap()
            .trim(),
    );
    // The real mainnet header's target is within every network's limit.
    for n in [
        Network::Mainnet,
        Network::Testnet3,
        Network::Testnet4,
        Network::Signet,
        Network::Regtest,
    ] {
        assert!(Header::parse(n, &raw).is_ok(), "{n:?}");
    }
    // A header made at regtest's target meets regtest's limit only.
    let bytes = mined_bytes(&[3; 32]);
    assert!(Header::parse(Network::Regtest, &bytes).is_ok());
    for n in [
        Network::Mainnet,
        Network::Testnet3,
        Network::Testnet4,
        Network::Signet,
    ] {
        assert_eq!(
            Header::parse(n, &bytes).unwrap_err(),
            Error::HeaderTargetTooEasy,
            "{n:?}"
        );
    }
}
