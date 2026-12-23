//! Check a timestamp's rules: what a proof, a file and a header must be to count, what each
//! card refuses, and which answers are taken.

use faraday_app_test::{TestView, test_compute};
use faraday_kernel::session::{self, FileKind, FileView, HeldDigest, ProofFile, TimestampFile};
use faraday_kernel::{Ctx, FileId, StepFlow, Ticket};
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
        // As the session holds them: a proof is binary, so it is marked secret.
        .with_secret_file("a.ots")
        .with_timestamp_file("a.ots", whole_proof())
        .with_timestamp_file("h.hex", a_header())
}

fn whole_proof() -> TimestampFile {
    TimestampFile {
        proof: Some(ProofFile::Whole),
        ..TimestampFile::default()
    }
}

fn a_header() -> TimestampFile {
    TimestampFile {
        header: true,
        ..TimestampFile::default()
    }
}

fn to_compare() -> TimestampFile {
    TimestampFile {
        compared: true,
        ..TimestampFile::default()
    }
}

/// The handles of the files the open card offers, in its order.
fn offered(f: &OtsCheck, view: &faraday_kernel::View<'_>) -> Vec<FileId> {
    faraday_app_test::with_show(|show| {
        f.card(view, show)
            .0
            .into_iter()
            .flat_map(|b| match b {
                Block::Rows(r) | Block::List { rows: r, .. } => r,
                _ => Vec::new(),
            })
            .filter_map(|r| match r.offered {
                faraday_organisms::Offered::Yes(faraday_present::FlowPress::Own(Press::Pick(
                    _,
                    id,
                ))) => Some(id),
                _ => None,
            })
            .collect()
    })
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
    assert_eq!(f.refused[0], Some(Why::Proof(faraday_ots::Error::BadMagic)));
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

/// Invariant: A SHA-256 the scanner reads is taken as the file's digest, named Scanned, only when the scan was opened for it and it is exactly 64 hex digits; a seed's words, text that is no hash, and a code nothing asked for are refused or ignored, and a refused scan leaves no older digest.
/// Regression: The hash had no scanner, or a scanned seed was taken into the card as text.
/// Owner: app
#[test]
fn a_scanned_hash_is_taken_only_when_it_is_one_and_asked_for() {
    use faraday_text::secret::SecretText;
    let v = view();
    let cx = v.ctx();
    let digest: String = HashOp::Sha256
        .digest(FILE)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    let scan = |f: &mut OtsCheck, text: &str| {
        let _ = f.own(Own::ScanHash, &cx);
        let _ = f.own(Own::Scanned(SecretText::of(text)), &cx);
    };
    let mut f = OtsCheck::new();
    let _ = f.own(Own::Scanned(SecretText::of(&digest)), &cx);
    assert!(f.file.is_none(), "nothing asked for a scan");
    scan(&mut f, &format!("  {digest}\n"));
    assert!(f.file.as_ref().is_some_and(|g| g.name == Named::Scanned));
    let seed = "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";
    for bad in [seed, &digest[1..], "not a hash"] {
        scan(&mut f, bad);
        assert_eq!(f.refused[1], Some(Why::NotAHash), "{bad}");
        assert!(f.file.is_none());
    }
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
}

/// Invariant: The file's step draws the hash's field, and the header's step the header's, on the route its keys take, with no secret declared: the on-screen keyboard comes up for it and its keys are the field's.
/// Regression: The fields declared no route, so no keyboard rose and neither could be typed on a panel with no other keyboard.
/// Owner: app
#[test]
fn each_steps_field_is_on_the_key_route() {
    use faraday_port::event::{Key, KeyBy, Typed};
    let v = view();
    let cx = v.ctx();
    for (step, field) in [(Step::File, Field::Hash), (Step::Header, Field::Header)] {
        let mut f = OtsCheck::new();
        f.at = step;
        let _ = f.own(Own::Focus(field), &cx);
        let typed = Typed {
            key: Key::Char('a'),
            by: KeyBy::Screen,
        };
        let press = faraday_app_test::with_show(|show| {
            f.card(&cx.view, show).0.into_iter().find_map(|b| match b {
                Block::Field(m) => {
                    let keys = m.keys;
                    assert!(keys.routed() && keys.kind().rises_by_itself() && !keys.secret());
                    keys.press(typed)
                }
                _ => None,
            })
        });
        let Some(faraday_present::FlowPress::Own(press)) = press else {
            panic!("the step draws its field, and a key is a press of the flow")
        };
        let _ = f.own(press.into(), &cx);
        assert_eq!(f.typed_in(field), "a");
    }
}

/// Invariant: Editing a field drops the value it gave and the Result; text typed into a field that has no focus is not taken.
/// Regression: A Result stayed on the card after the hash it came from was edited.
/// Owner: app
#[test]
fn editing_a_field_drops_its_value_and_the_result() {
    let v = view();
    let cx = v.ctx();
    for (field, step) in [(Field::Hash, Step::File), (Field::Header, Step::Header)] {
        let mut f = OtsCheck::new();
        all_three(&mut f, &cx, FILE);
        let _ = f.own(edit(field, "ab"), &cx);
        assert!(f.result().is_some());
        let _ = f.own(Own::Focus(field), &cx);
        let _ = f.own(edit(field, "ab"), &cx);
        assert!(!f.filled(step));
        assert!(f.result().is_none());
    }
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

/// Invariant: An answer to a file asked for that comes after Back or Another, with nothing asked since, changes nothing.
/// Regression: A late answer put a file into a tool that had been started again.
/// Owner: app
#[test]
fn a_late_answer_is_dropped() {
    let v = view();
    let cx = v.ctx();
    let mut f = OtsCheck::new();
    let ticket = f.waiting.begin();
    let _ = f.back();
    taken(&mut f, &cx, ticket, Which::Proof, PROOF_ID, PROOF);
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

/// Invariant: Leaving the tool keeps what was checked for the tool shown again; Cancel ends it, and Another starts empty at the proof.
/// Regression: A proof was gone when the person came back to the tool, or stayed held after Cancel.
/// Owner: app
#[test]
fn leaving_the_tool_keeps_it_and_cancel_ends_it() {
    let v = view();
    let cx = v.ctx();
    let mut f = OtsCheck::new();
    all_three(&mut f, &cx, FILE);
    let at = f.at();
    let _ = faraday_app_test::left(&mut f, &cx);
    assert!(f.begun() && f.at() == at);
    let _ = faraday_app_test::discarded(&mut f);
    assert!(!f.begun() && f.at() == Step::Proof);
    all_three(&mut f, &cx, FILE);
    let _ = f.own(Own::Another, &cx);
    assert!(!f.begun());
}

/// Invariant: Each card offers what fits it and nothing else: Proof the file that is a proof, though it is held as a secret, File each that is no proof, Header the header.
/// Regression: A real proof was held as a secret, so the Proof card said no file was in Files and the check could not begin.
/// Owner: app
#[test]
fn each_card_offers_the_files_that_fit_it() {
    let v = view();
    let cx = v.ctx();
    let mut f = OtsCheck::new();
    let at = |n: &[u32]| n.iter().map(|n| FileId::minted(*n)).collect::<Vec<_>>();
    for (step, ids) in [
        (Step::Proof, at(&[PROOF_ID])),
        (Step::File, at(&[FILE_ID, HEADER_ID])),
        (Step::Header, at(&[HEADER_ID])),
    ] {
        assert!(f.open(step));
        assert_eq!(offered(&f, &cx.view), ids);
    }
}

/// Invariant: A proof and a header are asked of the session by the read that gives no other file's bytes; a file that only starts as a proof is refused with its reason, takes the older proof and the Result with it, and is not asked for.
/// Regression: The two were asked for by a read that gives any held file, a seed's words among them; or a damaged proof was not offered and the card never said what was wrong with it.
/// Owner: app
#[test]
fn a_proof_and_a_header_are_read_and_a_damaged_proof_says_why() {
    let v = view()
        .with_inbox_file("cut.ots", FileKind::Other)
        .with_secret_file("cut.ots")
        .with_timestamp_file(
            "cut.ots",
            TimestampFile {
                proof: Some(ProofFile::Broken(faraday_ots::Error::Truncated)),
                ..TimestampFile::default()
            },
        );
    let cx = v.ctx();
    for (which, id) in [(Which::Proof, PROOF_ID), (Which::Header, HEADER_ID)] {
        let mut f = OtsCheck::new();
        let mut fx = faraday_app_test::seen(f.own(Own::Pick(which, FileId::minted(id)), &cx));
        let (request, _) = faraday_app_test::changed(fx.changes.remove(0));
        assert!(matches!(
            request,
            faraday_kernel::shared::AnyChange::Session(session::Change::ReadTimestamp(read))
                if read.0 == FileId::minted(id)
        ));
    }
    let mut f = OtsCheck::new();
    all_three(&mut f, &cx, FILE);
    let cut = Own::Pick(Which::Proof, FileId::minted(103));
    assert!(f.refuses(&cut, &cx.view).is_none());
    let fx = faraday_app_test::seen(f.own(cut, &cx));
    assert!(fx.changes.is_empty() && !f.waiting.live());
    assert!(f.proof.is_none() && f.result().is_none());
    assert_eq!(
        f.refused[0],
        Some(Why::Proof(faraday_ots::Error::Truncated))
    );
}

const PDF_PROOF: &[u8] =
    include_bytes!("../../../../tools/vectors/opentimestamps/examples/bitcoin.pdf.ots");

/// The session of `TestView` with the files it holds replaced: the test view marks no file secret.
struct Held<'a> {
    inner: &'a dyn session::Read,
    inbox: Vec<FileView>,
    told: Vec<(u32, TimestampFile)>,
}

impl session::Read for Held<'_> {
    fn keys(&self) -> &faraday_keys::Keys {
        self.inner.keys()
    }
    fn key(&self, id: faraday_kernel::KeyId) -> Option<session::KeyView<'_>> {
        self.inner.key(id)
    }
    fn wallets(&self) -> &[session::WalletView] {
        self.inner.wallets()
    }
    fn wallet(&self, id: faraday_kernel::WalletId) -> Option<&session::WalletView> {
        self.inner.wallet(id)
    }
    fn waiting(&self) -> &[session::WaitingItem] {
        self.inner.waiting()
    }
    fn inbox(&self) -> &[FileView] {
        &self.inbox
    }
    fn timestamp_file(&self, id: FileId) -> TimestampFile {
        self.told
            .iter()
            .find(|(n, _)| FileId::minted(*n) == id)
            .map(|(_, told)| *told)
            .unwrap_or_default()
    }
    fn outbox(&self) -> &[FileView] {
        self.inner.outbox()
    }
    fn seeded(&self) -> bool {
        self.inner.seeded()
    }
    fn edits(&self) -> faraday_kernel::Edits {
        self.inner.edits()
    }
}

fn held(id: u32, name: &str, kind: FileKind, secret: bool) -> FileView {
    FileView {
        id: FileId::minted(id),
        name: Text::of(name),
        kind,
        secret,
    }
}

/// Invariant: Of the files the session marks secret that are no proof or header, only a key line and one the session tells as a file to compare are drawn and picked, on the File card, before a proof or with one naming a hash the session compares in; any other, and those on the Proof or Header card, is not drawn and its press is refused as a secret and asks for nothing.
/// Regression: A held file that may hold a secret (seed words, a key line on another card) was offered or its bytes were read once a proof was in.
/// Owner: app
#[test]
fn a_secret_file_is_not_drawn_and_not_read() {
    let v = view();
    let mut cx = v.ctx();
    let files = Held {
        inner: cx.view.session,
        inbox: vec![
            held(100, "seed.txt", FileKind::KeyLine, true),
            held(101, "plain.txt", FileKind::Other, false),
            held(102, "words.txt", FileKind::Words, true),
            held(103, "photo.png", FileKind::Other, true),
            held(104, "seedqr.png", FileKind::Other, true),
        ],
        told: vec![(103, to_compare())],
    };
    cx.view.session = &files;
    let mut f = OtsCheck::new();
    let drawn = |f: &mut OtsCheck, step: Step| {
        assert!(f.open(step));
        offered(f, &cx.view)
    };
    let on_file: Vec<FileId> = [100, 101, 103].map(FileId::minted).into();
    // No proof in: the key line and the binary file are offered as well as the plain file; words
    // and a picture that holds a secret are not.
    assert_eq!(drawn(&mut f, Step::File), on_file);
    let pick = Own::Pick(Which::File, FileId::minted(100));
    assert!(f.refuses(&pick, &cx.view).is_none());
    // The SHA-256 proof in: the same; words and other cards stay out.
    give(&mut f, &cx, Which::Proof, PROOF_ID, PROOF);
    assert_eq!(drawn(&mut f, Step::File), on_file);
    assert!(f.refuses(&pick, &cx.view).is_none());
    for id in [102, 104] {
        let secret = Own::Pick(Which::File, FileId::minted(id));
        assert!(matches!(
            f.refuses(&secret, &cx.view),
            Some(Refusal::Secret)
        ));
        assert!(
            faraday_app_test::seen(f.own(secret, &cx))
                .changes
                .is_empty()
        );
    }
    let on_header = Own::Pick(Which::Header, FileId::minted(100));
    assert!(matches!(
        f.refuses(&on_header, &cx.view),
        Some(Refusal::Secret)
    ));
    assert!(drawn(&mut f, Step::Header).is_empty());
    assert!(drawn(&mut f, Step::Proof).is_empty());
    let plain = Own::Pick(Which::File, FileId::minted(101));
    assert!(f.refuses(&plain, &cx.view).is_none());
}

/// Invariant: An answer to an ask made before a Back, a Left or Another is dropped even when a later ask has been given the same number as a count that starts again.
/// Regression: A reset started the ticket count again, so a hash job's late answer took a newer ask's ticket and put its file in.
/// Owner: app
#[test]
fn an_answer_from_before_a_reset_is_dropped_by_a_newer_ask() {
    let v = view();
    let cx = v.ctx();
    for reset in 0..3 {
        let mut f = OtsCheck::new();
        let old = f.waiting.begin();
        match reset {
            0 => drop(f.back()),
            1 => drop(faraday_app_test::left(&mut f, &cx)),
            _ => drop(f.own(Own::Another, &cx)),
        }
        let newer = f.waiting.begin();
        assert_ne!(old, newer);
        taken(&mut f, &cx, old, Which::File, FILE_ID, FILE);
        assert!(f.file.is_none(), "the old answer is not the new ask's");
        assert!(f.waiting.live(), "the newer ask is still waited for");
        taken(&mut f, &cx, newer, Which::Proof, PROOF_ID, PROOF);
        assert!(f.proof.is_some());
    }
}

/// Invariant: A header that arrives while the file is asked for again under another hash does not drop the ask: the effect of judging it is returned.
/// Regression: A scanned header judged the card, began an ask for the file and threw its effect away, so the check stayed busy and no Result came.
/// Owner: app
#[test]
fn a_scanned_header_keeps_the_ask_for_the_file() {
    let v = view();
    let cx = v.ctx();
    let mut f = OtsCheck::new();
    give(&mut f, &cx, Which::Proof, PROOF_ID, PROOF);
    give(&mut f, &cx, Which::File, FILE_ID, FILE);
    // A proof that names SHA-1: the file is asked for again under that hash.
    give(&mut f, &cx, Which::Proof, PROOF_ID, PDF_PROOF);
    let _ = f.own(Own::Scan, &cx);
    let text = Text::of(std::str::from_utf8(HEADER).unwrap_or(""));
    let fx = faraday_app_test::seen(f.own(
        Own::Scanned(faraday_text::secret::SecretText::of(text.as_str())),
        &cx,
    ));
    assert_eq!(fx.changes.len(), 1);
    assert!(f.waiting.live());
}

/// The File card with a proof in and a held key line file of 64 hex digits, as the session lists
/// it (secret), run through the session's yes or no: `said` is what the session says.
fn digest_from_key_line(said: HeldDigest) -> OtsCheck {
    let v = view();
    let mut cx = v.ctx();
    let files = Held {
        inner: cx.view.session,
        inbox: vec![held(100, "digest.txt", FileKind::KeyLine, true)],
        told: Vec::new(),
    };
    cx.view.session = &files;
    let mut f = OtsCheck::new();
    give(&mut f, &cx, Which::Proof, PROOF_ID, PROOF);
    give(&mut f, &cx, Which::Header, HEADER_ID, HEADER);
    assert!(f.open(Step::File));
    let rows = faraday_app_test::with_show(|show| {
        f.card(&cx.view, show)
            .0
            .into_iter()
            .map(|b| match b {
                Block::Rows(r) | Block::List { rows: r, .. } => r.len(),
                _ => 0,
            })
            .sum::<usize>()
    });
    assert_eq!(
        rows, 1,
        "the key line is offered once a SHA-256 proof is in"
    );
    let pick = Own::Pick(Which::File, FileId::minted(100));
    assert!(f.refuses(&pick, &cx.view).is_none());
    let old = f.waiting.begin();
    assert!(f.waiting.take(old));
    let mut fx = faraday_app_test::seen(f.own(pick, &cx));
    assert!(fx.changes.len() == 1 && f.waiting.live());
    let (request, reply) = faraday_app_test::changed(fx.changes.remove(0));
    let faraday_kernel::shared::AnyChange::Session(session::Change::HeldIsDigest(ask)) = request
    else {
        panic!("the pick did not ask the session for a compare");
    };
    assert_eq!(ask.file, FileId::minted(100));
    assert_eq!(
        ask.digest.as_slice(),
        HashOp::Sha256.digest(FILE).as_slice()
    );
    let (answer, _) = reply(faraday_kernel::shared::Done::Session(
        session::Done::HeldIsDigest(said),
    ));
    let crate::Msg::Own(answer) = answer else {
        panic!("the answer is not the flow's own");
    };
    let _ = f.own(answer, &cx);
    // The answer to an ask made before the pick is late: it changes nothing.
    let _ = f.own(
        Own::Matched {
            ticket: old,
            id: FileId::minted(100),
            name: Text::of("digest.txt"),
            held: if said == HeldDigest::Gone {
                HeldDigest::Text
            } else {
                HeldDigest::Gone
            },
        },
        &cx,
    );
    f
}

/// Invariant: A held file of 64 hex digits, which the session marks secret, is asked of the session by its text and its whole hash and never read here; each answer gives main's outcome: its text the digest or the whole file the digest is Committed, neither is "this is not the file the proof states", and a file no longer held is the card's file-gone line.
/// Regression: A text file of the proof's digest was refused as a secret, and a key line that was not the digest, or was itself the stamped file, was shown "Not a SHA-256" where main gave a Result.
/// Owner: app
#[test]
fn a_secret_key_line_file_gives_the_result_main_gave() {
    let f = digest_from_key_line(HeldDigest::Text);
    assert_eq!(verdict(&f), Some(Verdict::CommittedDigest));
    assert!(matches!(
        f.file.as_ref().map(|g| &g.name),
        Some(Named::DigestFrom(_))
    ));
    let f = digest_from_key_line(HeldDigest::Whole);
    assert_eq!(verdict(&f), Some(Verdict::Committed));
    let f = digest_from_key_line(HeldDigest::Neither);
    assert_eq!(verdict(&f), Some(Verdict::FileDiffers));
    assert_eq!(f.refused[1], None);
    assert!(f.typed_in(Field::Hash).is_empty(), "no digest is shown");
    let f = digest_from_key_line(HeldDigest::Gone);
    assert!(f.file.is_none() && f.result().is_none());
    assert_eq!(f.refused[1], Some(Why::FileGone));
}

/// Invariant: A key line file the session said was neither the proof's text nor its whole hash is asked of the session again, never read, when another proof is picked, and the old answer is not the new proof's Result.
/// Regression: The Neither answer stayed on the file, so every later proof, even the one that stamps that file, gave "This is not the file the proof states".
/// Owner: app
#[test]
fn another_proof_asks_the_session_about_a_key_line_file_again() {
    let take = |f: &mut OtsCheck, cx: &Ctx<'_>, proof: &[u8]| {
        let ticket = f.waiting.begin();
        faraday_app_test::seen(f.own(
            Own::Taken {
                ticket,
                which: Which::Proof,
                id: FileId::minted(PROOF_ID),
                name: Text::of("h.txt.ots"),
                again: false,
                bytes: Ok(Bytes::new(proof.to_vec())),
            },
            cx,
        ))
    };
    let v = view();
    let cx = v.ctx();
    let mut f = digest_from_key_line(HeldDigest::Neither);
    assert_eq!(verdict(&f), Some(Verdict::FileDiffers));
    let mut fx = take(&mut f, &cx, PROOF);
    assert_eq!(fx.changes.len(), 1, "the session is asked again");
    let (request, _) = faraday_app_test::changed(fx.changes.remove(0));
    let faraday_kernel::shared::AnyChange::Session(session::Change::HeldIsDigest(ask)) = request
    else {
        panic!("the key line was not asked of the session by its digest");
    };
    assert_eq!(ask.file, FileId::minted(100));
    assert_eq!(
        ask.digest.as_slice(),
        HashOp::Sha256.digest(FILE).as_slice()
    );
    assert!(
        f.file.is_none() && f.result().is_none(),
        "the old answer is dropped"
    );
    // A proof that names another hash: the session is asked again with that hash and its digest.
    let mut f = digest_from_key_line(HeldDigest::Neither);
    let mut fx = take(&mut f, &cx, PDF_PROOF);
    assert_eq!(fx.changes.len(), 1, "the session is asked under SHA-1");
    let (request, reply) = faraday_app_test::changed(fx.changes.remove(0));
    let faraday_kernel::shared::AnyChange::Session(session::Change::HeldIsDigest(ask)) = request
    else {
        panic!("the key line was not asked of the session by its digest");
    };
    let proof = faraday_ots::Proof::parse(test_compute(), PDF_PROOF).expect("the proof");
    assert_eq!(ask.kind, session::HeldHash::Sha1);
    assert_eq!(ask.digest.as_slice(), proof.file_digest());
    assert!(f.file.is_none() && f.result().is_none());
    // Its whole-file answer is the file the proof stamps, held under SHA-1.
    let (answer, _) = reply(faraday_kernel::shared::Done::Session(
        session::Done::HeldIsDigest(HeldDigest::Whole),
    ));
    let crate::Msg::Own(answer) = answer else {
        panic!("the answer is not the flow's own");
    };
    let _ = f.own(answer, &cx);
    let given = f.file.as_ref().expect("the file");
    assert!(!given.differs && given.digest(HashOp::Sha1) == Some(proof.file_digest()));
}

/// Invariant: A held key line file picked on the File card before any proof is in is kept by its handle, asks the session nothing and reads no byte; the proof that comes asks the session with the proof's hash and digest, and the answer makes the Result.
/// Regression: The key line was offered only once a proof was in, where main listed it first and hashed it under SHA-256, so a person who chose the file first found it absent.
/// Owner: app
#[test]
fn a_key_line_file_chosen_before_the_proof_waits_for_it() {
    let v = view();
    let mut cx = v.ctx();
    let files = Held {
        inner: cx.view.session,
        inbox: vec![held(100, "digest.txt", FileKind::KeyLine, true)],
        told: Vec::new(),
    };
    cx.view.session = &files;
    let mut f = OtsCheck::new();
    give(&mut f, &cx, Which::Header, HEADER_ID, HEADER);
    let pick = Own::Pick(Which::File, FileId::minted(100));
    assert!(f.refuses(&pick, &cx.view).is_none());
    let fx = faraday_app_test::seen(f.own(pick, &cx));
    assert!(
        fx.changes.is_empty() && !f.waiting.live(),
        "nothing is asked yet"
    );
    assert!(f.result().is_none());
    assert_eq!(f.at(), Step::Proof, "the card that is still empty opens");
    let ticket = f.waiting.begin();
    let mut fx = faraday_app_test::seen(f.own(
        Own::Taken {
            ticket,
            which: Which::Proof,
            id: FileId::minted(PROOF_ID),
            name: Text::of("h.txt.ots"),
            again: false,
            bytes: Ok(Bytes::new(PROOF.to_vec())),
        },
        &cx,
    ));
    assert_eq!(
        fx.changes.len(),
        1,
        "the proof asks the session about the file"
    );
    let (request, reply) = faraday_app_test::changed(fx.changes.remove(0));
    let faraday_kernel::shared::AnyChange::Session(session::Change::HeldIsDigest(ask)) = request
    else {
        panic!("the key line was not asked of the session by its digest");
    };
    assert_eq!(ask.file, FileId::minted(100));
    assert_eq!(ask.kind, session::HeldHash::Sha256);
    let (answer, _) = reply(faraday_kernel::shared::Done::Session(
        session::Done::HeldIsDigest(HeldDigest::Whole),
    ));
    let crate::Msg::Own(answer) = answer else {
        panic!("the answer is not the flow's own");
    };
    let _ = f.own(answer, &cx);
    assert_eq!(verdict(&f), Some(Verdict::Committed));
}

/// Invariant: A block header the camera read as its 80 bytes, no text, is taken as the header; bytes read for the file's hash are refused as no hash, and nothing is taken.
/// Regression: The header's scan turned its 80 bytes into lossy text, which was never a header.
/// Owner: app
#[test]
fn a_header_scanned_as_its_80_bytes_is_taken() {
    let v = view();
    let cx = v.ctx();
    let text = std::str::from_utf8(HEADER).unwrap_or("").trim();
    let raw = unhex(text, 80).expect("the vector is hex");
    assert_eq!(raw.len(), 80);
    let mut f = OtsCheck::new();
    give(&mut f, &cx, Which::Proof, PROOF_ID, PROOF);
    let _ = f.own(Own::ScanHash, &cx);
    let _ = f.own(Own::ScannedCode(Bytes::new(raw.clone())), &cx);
    assert!(!f.filled(Step::File), "bytes are no file hash");
    let _ = f.own(Own::Scan, &cx);
    let _ = f.own(Own::ScannedCode(Bytes::new(raw)), &cx);
    assert!(f.filled(Step::Header), "the 80 bytes are the header");
}

/// A proof of `file` under `op` that holds `n` attestations of a kind nobody knows.
fn unknown_proof(op: HashOp, file: &[u8], n: usize) -> Vec<u8> {
    // The magic and the version, as every proof begins.
    let mut proof = PROOF[..32].to_vec();
    proof.push(if op == HashOp::Sha1 { 0x02 } else { 0x08 });
    proof.extend(op.digest(file));
    for i in 0..n {
        if i + 1 < n {
            proof.push(0xff);
        }
        // An attestation: its tag, and no payload.
        proof.push(0x00);
        proof.extend([9; 8]);
        proof.push(0);
    }
    proof
}

/// Invariant: A proof that names another hash than the file was given under is judged by the file hashed again under that hash, with the header kept.
/// Regression: The second hash was kept under the first one's name or not judged, so the very file the proof states was said to be another, or no Result came.
/// Owner: app
#[test]
fn the_file_hashed_again_for_another_proof_is_judged_by_that_hash() {
    let v = view();
    let cx = v.ctx();
    let mut f = OtsCheck::new();
    all_three(&mut f, &cx, FILE);
    for (file, says) in [
        (FILE, Verdict::NotCommitted),
        (&b"some other file"[..], Verdict::FileDiffers),
    ] {
        all_three(&mut f, &cx, FILE);
        let proof = unknown_proof(HashOp::Sha1, file, 1);
        give(&mut f, &cx, Which::Proof, PROOF_ID, &proof);
        assert!(f.waiting.live() && f.result().is_none());
        let ticket = f.waiting.begin();
        let _ = f.own(
            Own::Taken {
                ticket,
                which: Which::File,
                id: FileId::minted(FILE_ID),
                name: Text::of("name"),
                again: true,
                bytes: Ok(Bytes::new(FILE.to_vec())),
            },
            &cx,
        );
        assert_eq!(verdict(&f), Some(says));
    }
}

/// Invariant: A file of several MiB is hashed as a job, whose answer makes the Result; one that comes after Another puts nothing in.
/// Regression: The hash of a large file started before the tool was started again came back as the file of the new check.
/// Owner: app
#[test]
fn a_large_files_hash_is_taken_only_by_the_check_that_asked() {
    let v = view();
    let cx = v.ctx();
    let large = vec![7; crate::read::JOB_BYTES + 1];
    for another in [false, true] {
        let mut f = OtsCheck::new();
        let proof = unknown_proof(HashOp::Sha256, &large, 1);
        give(&mut f, &cx, Which::Proof, PROOF_ID, &proof);
        give(&mut f, &cx, Which::Header, HEADER_ID, HEADER);
        let ticket = f.waiting.begin();
        let mut fx = faraday_app_test::seen(f.own(
            Own::Taken {
                ticket,
                which: Which::File,
                id: FileId::minted(FILE_ID),
                name: Text::of("name"),
                again: false,
                bytes: Ok(Bytes::new(large.clone())),
            },
            &cx,
        ));
        let (_, answer) = faraday_app_test::work(fx.jobs.remove(0));
        let crate::Msg::Own(answer) = answer else {
            panic!("the answer is the flow's own");
        };
        if another {
            let _ = f.own(Own::Another, &cx);
        }
        let _ = f.own(answer, &cx);
        assert_eq!(f.file.is_none(), another);
        let says = (!another).then_some(Verdict::NotCommitted);
        assert_eq!(verdict(&f), says);
    }
}

/// Invariant: The Result lists at most twelve attestations and says how many more the proof holds, none left out unsaid.
/// Regression: A proof with many attestations showed the first ones as if they were all.
/// Owner: app
#[test]
fn attestations_past_the_list_are_counted() {
    let v = view();
    let cx = v.ctx();
    let mut f = OtsCheck::new();
    all_three(&mut f, &cx, FILE);
    let proof = unknown_proof(HashOp::Sha256, FILE, 15);
    give(&mut f, &cx, Which::Proof, PROOF_ID, &proof);
    let items = f.result().map_or(&[][..], |r| r.items.as_slice());
    let more = items.iter().find_map(|i| match i {
        crate::state::Item::More(n) => Some(*n),
        _ => None,
    });
    assert_eq!((items.len() - 1, more), (12, Some(3)));
}
