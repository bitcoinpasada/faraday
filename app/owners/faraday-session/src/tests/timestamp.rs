//! What the session says a file is to Check a timestamp, and which bytes it gives for it.

use faraday_app_test::TestView;
use faraday_bip::keys::Network;
use faraday_kernel::FileId;
use faraday_kernel::session::{self, Change, ProofFile, Read, TimestampFile};
use faraday_ots::Error;
use faraday_port::bytes::Bytes;
use faraday_text::Text;

use super::{NODE_ID, PHRASE, State, give, only_done, small_picture, started, with_a_text_chunk};

const PROOF: &[u8] =
    include_bytes!("../../../../../tools/vectors/opentimestamps/examples/hello-world.txt.ots");
const BAD_VERSION: &[u8] = include_bytes!(
    "../../../../../tools/vectors/opentimestamps/examples/invalid/bad-major-version.ots"
);
const HEADER_HEX: &str =
    include_str!("../../../../../tools/vectors/opentimestamps/headers/358391.hex");

/// Regtest's first block's header.
const REGTEST_HEADER: &str = "0100000000000000000000000000000000000000000000000000000000000000000000003ba3edfd7a7b12b27ac72c3e67768f617fc81bc3888a51323a9fb8aa4b1e5e4adae5494dffff7f2002000000";

/// `bytes` brought into the Inbox as `name`: its handle, what it is to the check, and whether the
/// session holds it as a secret.
fn put(
    state: &mut State,
    view: &TestView,
    name: &str,
    bytes: &[u8],
) -> (FileId, TimestampFile, bool) {
    let n = 100 + state.inbox().len() as u32;
    let change = Change::PutInbox(session::PutInbox {
        name: Text::of(name),
        bytes: Bytes::new(bytes.to_vec()),
        scanned: false,
    });
    let session::Done::PutInbox(Ok(came)) = only_done(give(state, &view.ctx(), n, change)) else {
        panic!("{name} was not taken");
    };
    let secret = state.inbox().iter().any(|f| f.id == came.file && f.secret);
    (came.file, state.timestamp_file(came.file), secret)
}

/// The bytes the session gives of a file for the check, if any.
fn given(state: &mut State, view: &TestView, file: FileId) -> Option<Vec<u8>> {
    let change = Change::ReadTimestamp(session::ReadTimestamp(file));
    match only_done(give(state, &view.ctx(), 900, change)) {
        session::Done::ReadTimestamp(read) => read.ok().map(|b| b.expose().to_vec()),
        _ => panic!("another change was answered"),
    }
}

fn on_mainnet() -> TestView {
    TestView::device_on(Network::Mainnet).with_selftest_passed()
}

/// Invariant: A whole proof and a raw block header, held as secrets because they are binary, are told as what they are and their bytes are given; a file that only starts as a proof is told with its reason, and 80 bytes whose hash misses their target are no header, and neither gives a byte.
/// Regression: A real proof and a raw header were secrets like any binary file, so Check a timestamp could never be given one.
/// Owner: app
#[test]
fn a_held_proof_and_a_raw_header_are_told_and_given_and_a_damaged_one_is_not() {
    let view = on_mainnet();
    let mut state = started(&view);
    let raw = faraday_crypto::hex::decode_vec(HEADER_HEX.trim()).expect("the header");
    let mut missed = raw.clone();
    missed[79] ^= 1;

    let (proof, told, secret) = put(&mut state, &view, "a.ots", PROOF);
    assert!(secret, "a proof is still held as a secret");
    assert_eq!(told.proof, Some(ProofFile::Whole));
    assert!(!told.header);
    assert_eq!(given(&mut state, &view, proof).as_deref(), Some(PROOF));

    let (header, told, secret) = put(&mut state, &view, "h.bin", &raw);
    assert!(secret && told.header && told.proof.is_none());
    assert_eq!(given(&mut state, &view, header), Some(raw));

    let (hex, told, secret) = put(&mut state, &view, "h.hex", HEADER_HEX.as_bytes());
    assert!(!secret && told.header);
    assert!(given(&mut state, &view, hex).is_some());

    for (name, bytes, why) in [
        ("cut.ots", &PROOF[..PROOF.len() - 1], Error::Truncated),
        ("v.ots", BAD_VERSION, Error::NotVersion1(BAD_VERSION[31])),
    ] {
        let (file, told, _) = put(&mut state, &view, name, bytes);
        assert_eq!(told.proof, Some(ProofFile::Broken(why)), "{name}");
        assert_eq!(given(&mut state, &view, file), None, "{name}");
    }
    let (file, told, secret) = put(&mut state, &view, "missed.bin", &missed);
    assert!(secret && !told.header);
    assert_eq!(given(&mut state, &view, file), None);
}

/// Invariant: A binary file and a picture with no code, a seed's text among their bytes or not, may be compared by their digest and give no byte; a seed as UTF-16 text, a picture whose code was read (a SeedQR's, a public one's with a seed as its remark), a seed's words and a key line are not told as files to compare.
/// Regression: A stamped file that is binary could not be checked at all, or every file held as a secret was offered with it.
/// Owner: app
#[test]
fn only_a_binary_file_is_told_as_one_to_compare_and_no_byte_of_it_is_given() {
    let view = on_mainnet();
    let mut state = started(&view);
    let c = faraday_app_test::test_compute();
    let blank = faraday_codec::png::grey_png(16, 16, &[255; 256]);
    let blank_remark = with_a_text_chunk(&Bytes::new(blank.clone()), PHRASE);
    let binary: Vec<u8> = (0..=255).rev().collect();
    let stray = [b"\xff\x01 ".as_slice(), PHRASE.as_bytes(), b" \x02\xfe"].concat();
    for (name, bytes) in [
        ("a.zip", binary.as_slice()),
        ("photo.png", blank.as_slice()),
        ("seed.bin", stray.as_slice()),
        ("seed.png", blank_remark.expose()),
    ] {
        let (file, told, secret) = put(&mut state, &view, name, bytes);
        assert!(secret && told.compared, "{name}");
        assert_eq!(given(&mut state, &view, file), None, "{name}");
    }

    let utf16: Vec<u8> = PHRASE.encode_utf16().flat_map(u16::to_le_bytes).collect();
    let digits = "0000".repeat(11) + "0003";
    let seedqr = small_picture(faraday_codec::qr::Payload::Numeric(digits.as_bytes()), "x");
    let node = faraday_codec::qr::encode(
        c,
        faraday_codec::qr::Payload::Bytes(NODE_ID.as_bytes()),
        faraday_codec::qr::Ecc::Medium,
    )
    .expect("a code");
    let remark = with_a_text_chunk(&Bytes::new(faraday_codec::png::qr_png(&node, 4)), PHRASE);
    let key_line = "ab".repeat(32);
    for (name, bytes) in [
        ("utf16.txt", utf16.as_slice()),
        ("seedqr.png", seedqr.expose()),
        ("remark.png", remark.expose()),
        ("words.txt", PHRASE.as_bytes()),
        ("key.txt", key_line.as_bytes()),
    ] {
        let (file, told, secret) = put(&mut state, &view, name, bytes);
        assert!(secret, "{name}");
        assert_eq!(told, TimestampFile::default(), "{name}");
        assert_eq!(given(&mut state, &view, file), None, "{name}");
    }
}

/// Invariant: A words file of 80 bytes that would pass for a block header on Regtest is told as none and gives no byte, while a raw Regtest header is told and given there; on Mainnet that header is not, for a header is told for the mode's network alone.
/// Regression: Any 80 bytes held as a secret whose hash met Regtest's easy target were a header, so a seed's words left the session for the check.
/// Owner: app
#[test]
fn words_that_pass_for_a_regtest_header_are_none_and_a_header_is_its_networks() {
    const WORDS: &[u8] =
        b"depart angle today mixture immense humor salad gossip banner modify primary into";
    let regtest = faraday_ots::Network::Regtest;
    assert!(
        faraday_ots::Header::parse(regtest, WORDS).is_ok(),
        "the words pass for a header, so the parse alone would give them"
    );
    let raw = faraday_crypto::hex::decode_vec(REGTEST_HEADER).expect("the header");
    let view = TestView::device_on(Network::Regtest).with_selftest_passed();
    let mut state = started(&view);
    let (words, told, secret) = put(&mut state, &view, "words.txt", WORDS);
    assert!(secret);
    assert_eq!(told, TimestampFile::default());
    assert_eq!(given(&mut state, &view, words), None);
    let (header, told, secret) = put(&mut state, &view, "h.bin", &raw);
    assert!(secret && told.header);
    assert_eq!(given(&mut state, &view, header).as_ref(), Some(&raw));

    let view = on_mainnet();
    let mut state = started(&view);
    let (header, told, secret) = put(&mut state, &view, "h.bin", &raw);
    assert!(secret && !told.header);
    assert_eq!(given(&mut state, &view, header), None);
}
