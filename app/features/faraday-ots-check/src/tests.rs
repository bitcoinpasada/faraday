//! Check a timestamp's rules: what a proof, a file and a header must be to count, what each
//! card refuses, and which answers are taken.

use faraday_app_test::{TestView, test_compute};
use faraday_kernel::session::FileKind;
use faraday_kernel::{AtLock, Ctx, FileId, Notice, StepFlow, Ticket};
use faraday_organisms::content::Block;
use faraday_ots::HashOp;
use faraday_port::Text;
use faraday_port::bytes::Bytes;
use faraday_present::ShowFlow;

use crate::read::unhex;
use crate::state::{Named, Verdict};
use crate::{Field, OtsCheck, Own, Press, Refusal, Step, Which, Why};

const PROOF: &[u8] = include_bytes!(
    "../../../../tools/vectors/opentimestamps/examples/different-blockchains.txt.ots"
);
const FILE: &[u8] =
    include_bytes!("../../../../tools/vectors/opentimestamps/examples/different-blockchains.txt");
const HEADER: &[u8] = include_bytes!("../../../../tools/vectors/opentimestamps/headers/455605.hex");

/// The text of a field put in whole, as the field's fill does.
fn edit(_field: Field, text: &str) -> Own {
    Own::Field(faraday_text_field::Msg::Fill(
        faraday_text::secret::SecretText::of(text),
    ))
}

fn view() -> TestView {
    TestView::device()
        .with_inbox_file("a.ots", FileKind::Other)
        .with_inbox_file("a.txt", FileKind::Other)
        .with_inbox_file("h.hex", FileKind::Text)
}

const PROOF_ID: u32 = 100;
const FILE_ID: u32 = 101;
const HEADER_ID: u32 = 102;

/// A card is given a file's bytes under the ticket of the ask that was made.
fn give(f: &mut OtsCheck, cx: &Ctx<'_>, which: Which, id: u32, bytes: &[u8]) {
    let ticket = f.waiting.begin();
    taken(f, cx, ticket, which, id, bytes);
}

fn taken(f: &mut OtsCheck, cx: &Ctx<'_>, ticket: Ticket, which: Which, id: u32, bytes: &[u8]) {
    let _ = f.own(
        Own::Taken {
            ticket,
            which,
            id: FileId::minted(id),
            name: Text::of("name"),
            again: false,
            bytes: Ok(Bytes::new(bytes.to_vec())),
        },
        cx,
    );
}

fn all_three(f: &mut OtsCheck, cx: &Ctx<'_>, file: &[u8]) {
    give(f, cx, Which::Proof, PROOF_ID, PROOF);
    give(f, cx, Which::File, FILE_ID, file);
    give(f, cx, Which::Header, HEADER_ID, HEADER);
}

fn verdict(f: &OtsCheck) -> Option<Verdict> {
    f.result().map(|r| r.verdict)
}

/// Invariant: A proof, the file it stamps and the block header it names together say the header commits to the file, and the Result shows the block's height.
/// Regression: The Result was not made once the last of the three came in, or a counted path was listed as an attestation not counted.
/// Owner: app
#[test]
fn the_three_together_make_the_result() {
    let v = view();
    let cx = v.ctx();
    let mut f = OtsCheck::new();
    all_three(&mut f, &cx, FILE);
    assert_eq!(verdict(&f), Some(Verdict::Committed));
    assert_eq!(f.at(), Step::Result);
    let block = f.result().and_then(|r| r.block);
    assert!(block.is_some_and(|b| b.height > 0));
}

/// Invariant: A file that is not the one the proof states is never reported as committed to.
/// Regression: The file's digest was not compared with the proof's before the walk.
/// Owner: app
#[test]
fn another_file_is_not_the_one_stamped() {
    let v = view();
    let cx = v.ctx();
    let mut f = OtsCheck::new();
    all_three(&mut f, &cx, b"some other file");
    assert_eq!(verdict(&f), Some(Verdict::FileDiffers));
}

/// Invariant: A file that is not an OpenTimestamps proof is refused with its reason and no proof is held.
/// Regression: A refused proof left the older one, so a Result was made from a proof that was not chosen.
/// Owner: app
#[test]
fn a_file_that_is_no_proof_is_refused_and_the_old_proof_goes() {
    let v = view();
    let cx = v.ctx();
    let mut f = OtsCheck::new();
    all_three(&mut f, &cx, FILE);
    give(&mut f, &cx, Which::Proof, PROOF_ID, b"not a proof");
    assert_eq!(f.refused[0], Some(Why::BadMagic));
    assert!(f.proof.is_none());
    assert!(f.result().is_none());
}

/// Invariant: A header is 80 bytes or their hex; anything else is refused, and an 80-character typed text is text, not 80 bytes.
/// Regression: Typed text of 80 characters was taken as a raw header.
/// Owner: app
#[test]
fn a_header_is_80_bytes_or_hex_and_typed_text_is_always_hex() {
    let v = view();
    let cx = v.ctx();
    let mut f = OtsCheck::new();
    give(&mut f, &cx, Which::Header, HEADER_ID, b"too short");
    assert_eq!(f.refused[2], Some(Why::NotAHeader));
    let _ = f.own(Own::Focus(Field::Header), &cx);
    let _ = f.own(edit(Field::Header, &"a".repeat(80)), &cx);
    let _ = f.own(Own::Use(Field::Header), &cx);
    assert_eq!(f.refused[2], Some(Why::NotAHeader));
    let _ = f.own(
        edit(Field::Header, std::str::from_utf8(HEADER).unwrap_or("")),
        &cx,
    );
    let _ = f.own(Own::Use(Field::Header), &cx);
    assert!(f.header.as_ref().is_some_and(|h| h.name == Named::Typed));
}

/// Invariant: A typed SHA-256 is exactly 64 hex digits, with spaces only between pairs, and is taken as the file's digest.
/// Regression: A digest with a space inside a pair, or one of 63 digits, was taken.
/// Owner: app
#[test]
fn a_typed_hash_is_exactly_32_bytes_of_hex() {
    let v = view();
    let cx = v.ctx();
    let mut f = OtsCheck::new();
    let digest: String = HashOp::Sha256
        .digest(FILE)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    let _ = f.own(Own::Focus(Field::Hash), &cx);
    for bad in [&digest[1..], &format!("{} {}", &digest[..1], &digest[1..])] {
        let _ = f.own(edit(Field::Hash, bad), &cx);
        let _ = f.own(Own::Use(Field::Hash), &cx);
        assert_eq!(f.refused[1], Some(Why::NotAHash));
        assert!(f.file.is_none());
    }
    let _ = f.own(edit(Field::Hash, &digest), &cx);
    let _ = f.own(Own::Use(Field::Hash), &cx);
    assert!(f.file.as_ref().is_some_and(|g| g.name == Named::Typed));
    give(&mut f, &cx, Which::Proof, PROOF_ID, PROOF);
    give(&mut f, &cx, Which::Header, HEADER_ID, HEADER);
    assert_eq!(verdict(&f), Some(Verdict::Committed));
    assert!(unhex(&digest, 32).is_some());
}

/// Invariant: Editing a field drops the value it gave and the Result; text typed into a field that has no focus is not taken.
/// Regression: A Result stayed on the card after the hash it came from was edited.
/// Owner: app
#[test]
fn editing_a_field_drops_its_value_and_the_result() {
    let v = view();
    let cx = v.ctx();
    let mut f = OtsCheck::new();
    all_three(&mut f, &cx, FILE);
    let _ = f.own(edit(Field::Hash, "ab"), &cx);
    assert!(f.result().is_some());
    let _ = f.own(Own::Focus(Field::Hash), &cx);
    let _ = f.own(edit(Field::Hash, "ab"), &cx);
    assert!(f.file.is_none());
    assert!(f.result().is_none());
}

/// Invariant: A text file holding the proof's SHA-256 stands for that digest and the result says only that the header commits to that SHA-256.
/// Regression: A digest read from a text file was reported as the file itself being committed to.
/// Owner: app
#[test]
fn a_text_file_of_the_digest_is_a_digest_not_the_file() {
    let v = view();
    let cx = v.ctx();
    let mut f = OtsCheck::new();
    give(&mut f, &cx, Which::Proof, PROOF_ID, PROOF);
    let digest: String = HashOp::Sha256
        .digest(FILE)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    give(
        &mut f,
        &cx,
        Which::File,
        FILE_ID,
        format!("{digest}\n").as_bytes(),
    );
    give(&mut f, &cx, Which::Header, HEADER_ID, HEADER);
    assert_eq!(verdict(&f), Some(Verdict::CommittedDigest));
}

/// Invariant: An answer to a file asked for is taken only under the ticket of the latest ask; one that comes after Another, after Back or a newer ask changes nothing.
/// Regression: A late answer put a file into a tool that had been started again.
/// Owner: app
#[test]
fn a_late_answer_is_dropped() {
    let v = view();
    let cx = v.ctx();
    let mut f = OtsCheck::new();
    let old = f.waiting.begin();
    let newer = f.waiting.begin();
    taken(&mut f, &cx, old, Which::Proof, PROOF_ID, PROOF);
    assert!(f.proof.is_none());
    assert!(f.waiting.live());
    let _ = f.back();
    taken(&mut f, &cx, newer, Which::Proof, PROOF_ID, PROOF);
    assert!(f.proof.is_none());
    let ticket = f.waiting.begin();
    let _ = f.own(Own::Another, &cx);
    taken(&mut f, &cx, ticket, Which::Proof, PROOF_ID, PROOF);
    assert!(f.proof.is_none());
}

/// Invariant: While a file is read, the card's presses are refused and a file that is gone or may hold a secret is not taken.
/// Regression: A second pick while the first was read left two asks in flight.
/// Owner: app
#[test]
fn presses_wait_for_the_file_and_a_gone_file_is_refused() {
    let v = view();
    let cx = v.ctx();
    let mut f = OtsCheck::new();
    let pick = Own::Pick(Which::Proof, FileId::minted(PROOF_ID));
    assert!(f.refuses(&pick, &cx.view).is_none());
    let gone = Own::Pick(Which::Proof, FileId::minted(999));
    assert!(matches!(
        f.refuses(&gone, &cx.view),
        Some(Refusal::FileGone)
    ));
    let _ = f.own(pick, &cx);
    assert!(matches!(
        f.refuses(&Own::Another, &cx.view),
        Some(Refusal::Busy)
    ));
}

/// Invariant: A file whose bytes are gone from Files is said so on its card and leaves no value.
/// Regression: A refused read left the older file and its Result.
/// Owner: app
#[test]
fn a_file_that_cannot_be_read_leaves_nothing() {
    let v = view();
    let cx = v.ctx();
    let mut f = OtsCheck::new();
    all_three(&mut f, &cx, FILE);
    let ticket = f.waiting.begin();
    let _ = f.own(
        Own::Taken {
            ticket,
            which: Which::File,
            id: FileId::minted(FILE_ID),
            name: Text::of("x"),
            again: false,
            bytes: Err(()),
        },
        &cx,
    );
    assert_eq!(f.refused[1], Some(Why::FileGone));
    assert!(f.file.is_none() && f.result().is_none());
}

/// Invariant: Leaving the tool ends what was checked, and Another starts empty at the proof.
/// Regression: A proof stayed held after the tool was left and opened again.
/// Owner: app
#[test]
fn leaving_the_tool_ends_it() {
    let v = view();
    let cx = v.ctx();
    let mut f = OtsCheck::new();
    all_three(&mut f, &cx, FILE);
    let _ = f.notice(&Notice::Left, &cx);
    assert!(!f.begun() && f.at() == Step::Proof);
    all_three(&mut f, &cx, FILE);
    let _ = f.own(Own::Another, &cx);
    assert!(!f.begun());
    f.at_lock();
    assert!(!f.holds().any());
}

/// Invariant: The Proof card offers the held files that may be a proof, each as a press that picks it.
/// Regression: The card drew no rows, so no file could be chosen.
/// Owner: app
#[test]
fn the_proof_card_draws_a_row_for_each_held_file() {
    let v = view();
    let f = OtsCheck::new();
    let rows = v.showing(|view, show| {
        let content = f.card(view, show);
        content
            .0
            .into_iter()
            .map(|b| match b {
                Block::Rows(r) => r.len(),
                _ => 0,
            })
            .sum::<usize>()
    });
    assert_eq!(rows, 2);
    let _ = (Press::Another, test_compute());
}
