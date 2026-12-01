//! The Krux read's rules: what Open asks, what a late answer does and what a lock leaves.

use faraday_app_test::test_compute;
use faraday_kernel::AtLock;
use faraday_port::bytes::Bytes;

use crate::read::{Go, Landing, OpenFailure, Read, Stage};
use crate::rules::Code;
use crate::{Krux, Out, Own, Press, Refusal, Slot, Step};
use faraday_app_test::{TestView, done, seen};
use faraday_kernel::session::{Done, FileKind};
use faraday_kernel::{Done as Answer, FlowMsg, Notice, StepFlow};
use faraday_pass_field::Msg as PassMsg;
use faraday_text::secret::SecretText;

fn unhex(s: &str) -> Vec<u8> {
    (0..s.len() / 2)
        .map(|i| u8::from_str_radix(&s[2 * i..2 * i + 2], 16).unwrap_or(0))
        .collect()
}

/// Krux's own version 20 code of entropy 0x01..0x10 (`tools/vectors/kef/krux_codes.json`,
/// id "an id", count 10,000), and what it holds.
const CODE_20: &str =
    "05616e206964140000010b30557a9fc4e90e33587da2bce1cde64028e617b2d23a29538b47e56b2f7415";
const PLAIN_20: &str = "0102030405060708090a0b0c0d0e0f10";

fn read(count: u32) -> Read {
    Read::new(
        Code {
            version: 20,
            id: b"an id".to_vec(),
            count,
            wire: Vec::new(),
        },
        0,
    )
}

/// Invariant: A code made by Krux is read as one with its version, id and count from the header, and what it opens to, 16 bytes that are not text, goes the seed's way.
/// Regression: A Krux vector is read with another header or its entropy shown as a note.
/// Owner: app
#[test]
fn krux_s_own_code_is_read_and_its_entropy_is_a_seed() {
    let code = Code::of(&unhex(CODE_20)).expect("a Krux code");
    assert_eq!(
        (code.version, code.count, code.id.as_slice()),
        (20, 10_000, &b"an id"[..])
    );
    let mut r = Read::new(code, 0);
    let Go::Open(t) = r.open(&faraday_text::secret::SecretText::new()) else {
        panic!("open asks")
    };
    let got = r.opened(t, Ok(Bytes::new(unhex(PLAIN_20))), test_compute());
    assert!(matches!(got, Some((_, Some(Landing::Seed)))));
}

/// Invariant: A count above 550,000 needs a second Open, and nothing is asked before it.
/// Regression: One press starts a PBKDF2 of millions of rounds.
/// Owner: app
#[test]
fn a_count_above_what_krux_writes_needs_a_second_open() {
    let mut r = read(600_000);
    assert_eq!(
        r.open(&faraday_text::secret::SecretText::new()),
        Go::Nothing
    );
    assert_eq!(r.stage(), Stage::Ask);
    assert!(matches!(
        r.open(&faraday_text::secret::SecretText::new()),
        Go::Open(_)
    ));
}

/// Invariant: A stopped job's late answer is never applied, and a wrong passphrase form tries the next one.
/// Regression: A seal or open stopped by Cancel still shows its contents.
/// Owner: app
#[test]
fn a_stopped_opens_late_answer_is_dropped() {
    let mut r = read(10_000);
    let Go::Open(t) = r.open(&faraday_text::secret::SecretText::new()) else {
        panic!("open asks")
    };
    assert!(r.stop());
    let late = r.opened(t, Ok(Bytes::new(b"a note".to_vec())), test_compute());
    assert!(late.is_none());
    assert_eq!(r.stage(), Stage::Ask);
    assert!(r.shown.is_none());
    let Go::Open(t) = r.open(&faraday_text::secret::SecretText::new()) else {
        panic!("open asks")
    };
    let wrong = r.opened(t, Err(OpenFailure::Wrong), test_compute());
    assert!(matches!(wrong, Some((Go::Nothing, None))));
    assert!(r.failed);
}

/// Invariant: A lock leaves nothing of the read: the passphrase typed and the contents shown are gone.
/// Regression: A lock leaves the opened note or the typed passphrase in the state.
/// Owner: app
#[test]
fn a_lock_empties_the_passphrase_and_the_contents() {
    let mut r = read(10_000);
    let Go::Open(t) = r.open(&faraday_text::secret::SecretText::new()) else {
        panic!("open asks")
    };
    let _ = r.opened(t, Ok(Bytes::new(b"a plain note".to_vec())), test_compute());
    assert!(r.holds().typed);
    r.at_lock();
    assert!(!r.holds().typed);
    assert!(r.shown.is_none());
}

fn view() -> TestView {
    TestView::device()
        .with_selftest_passed()
        .with_inbox_file("code.kef", FileKind::KruxCode)
}

type Seen = faraday_app_test::Seen<FlowMsg<Step, Own>, Out>;

fn press(k: &mut Krux, v: &TestView, p: Press) -> Seen {
    seen(StepFlow::own(k, Own::from(p), &v.ctx()))
}

fn fill(k: &mut Krux, v: &TestView, slot: Slot, text: &str) {
    let _ = seen(StepFlow::own(
        k,
        Own::Pass(slot, PassMsg::FillFirst(SecretText::of(text))),
        &v.ctx(),
    ));
}

/// The answer of Files to the one ask `fx` holds.
fn answered(fx: Seen, bytes: Vec<u8>) -> Own {
    let change = fx.changes.into_iter().next().expect("a file is asked for");
    match done(
        change,
        Answer::Session(Done::TakeFile(Ok(Bytes::new(bytes)))),
    ) {
        FlowMsg::Own(own) => own,
        _ => panic!("an answer is the flow's own message"),
    }
}

/// Invariant: A Krux code taken from Files opens its read, bytes that are not a code say so, and an answer to an ask that a newer one replaced is dropped.
/// Regression: A late answer of an older press opens a read the person did not choose, or a file that is not a code opens one.
/// Owner: app
#[test]
fn a_file_is_read_under_its_ticket_and_a_late_answer_is_dropped() {
    let v = view();
    let mut k = Krux::new();
    let first = press(&mut k, &v, Press::File(0));
    let stale = answered(first, unhex(CODE_20));
    // A Back and a new ask: the first ticket is no longer the live one.
    k.file.forget();
    let second = press(&mut k, &v, Press::File(0));
    let _ = StepFlow::own(&mut k, stale, &v.ctx());
    assert!(k.read().is_none() && !k.not_code);
    let _ = StepFlow::own(&mut k, answered(second, b"not a code".to_vec()), &v.ctx());
    assert!(k.read().is_none() && k.not_code);
    let third = press(&mut k, &v, Press::File(0));
    let _ = StepFlow::own(&mut k, answered(third, unhex(CODE_20)), &v.ctx());
    assert!(k.read().is_some() && !k.not_code);
}

/// Invariant: Files is not read while a stick is in the way or the self-test has not passed, and Open is refused then.
/// Regression: A Krux file is read, or a passphrase tried, with a stick in the way.
/// Owner: app
#[test]
fn files_and_open_wait_for_the_stick_to_be_out() {
    let v = view().with_stick_attached();
    let mut k = Krux::new();
    let fx = press(&mut k, &v, Press::File(0));
    assert!(fx.changes.is_empty() && !k.running());
    assert!(matches!(
        StepFlow::refuses(&k, &Own::from(Press::Open), &v.ctx().view),
        Some(Refusal::Stick)
    ));
}

/// Invariant: A stick arriving closes the read and empties the passphrase, the text and the code's passphrase.
/// Regression: A typed secret or an opened code stays in the flow after a stick is plugged in.
/// Owner: app
#[test]
fn a_stick_arriving_empties_what_was_typed_and_closes_the_read() {
    let v = view();
    let mut k = Krux::new();
    let first = press(&mut k, &v, Press::File(0));
    let _ = StepFlow::own(&mut k, answered(first, unhex(CODE_20)), &v.ctx());
    fill(&mut k, &v, Slot::Read, "a passphrase");
    k.at = Step::Contents;
    fill(&mut k, &v, Slot::Text, "a text");
    k.at = Step::Make;
    fill(&mut k, &v, Slot::Make, "another");
    assert!(k.read_pass.holds_any() && k.text.holds_any() && k.make_pass.holds_any());
    let stuck = view().with_stick_attached();
    let _ = StepFlow::notice(
        &mut k,
        &Notice::Facts(faraday_kernel::FactsChanged::Sticks),
        &stuck.ctx(),
    );
    assert!(!k.read_pass.holds_any() && !k.text.holds_any() && !k.make_pass.holds_any());
    assert!(k.read().is_none());
}

/// Invariant: A lock leaves nothing the person typed or opened: the code's passphrase, the text to put in a code, the passphrase to make one under and the contents of a read.
/// Regression: A passphrase, the text or an opened note is still in the flow after a lock.
/// Owner: app
#[test]
fn a_lock_empties_every_secret_the_flow_holds() {
    let v = view();
    let mut k = Krux::new();
    let first = press(&mut k, &v, Press::File(0));
    let _ = StepFlow::own(&mut k, answered(first, unhex(CODE_20)), &v.ctx());
    fill(&mut k, &v, Slot::Read, "a passphrase");
    if let Some(r) = k.read.as_mut() {
        let Go::Open(t) = r.open(k.read_pass.secret()) else {
            panic!("open asks")
        };
        let _ = r.opened(t, Ok(Bytes::new(b"a plain note".to_vec())), test_compute());
    }
    k.at = Step::Contents;
    fill(&mut k, &v, Slot::Text, "a text");
    k.at = Step::Make;
    fill(&mut k, &v, Slot::Make, "another");
    assert!(k.holds().typed);
    k.at_lock();
    assert!(!k.holds().typed);
    assert!(k.read_pass.is_empty() && k.text.is_empty() && k.make_pass.is_empty());
    assert!(k.read().is_none_or(|r| r.shown.is_none()));
}

/// Invariant: Next on Contents is refused with nothing typed or more than a code holds, Next on Make with no passphrase or two that differ, and the version and id a press names must be ones the format has.
/// Regression: A code is made from nothing, from a passphrase typed once wrong, or under options the format refuses.
/// Owner: app
#[test]
fn next_is_refused_until_the_contents_and_the_passphrase_are_in_order() {
    let v = view();
    let mut k = Krux::new();
    assert!(StepFlow::forward(&mut k, &v.ctx()).is_ok());
    assert_eq!(k.at, Step::Contents);
    assert!(matches!(
        StepFlow::forward(&mut k, &v.ctx()),
        Err(Refusal::Empty)
    ));
    fill(
        &mut k,
        &v,
        Slot::Text,
        &"a".repeat(crate::update::TEXT_MAX + 1),
    );
    assert!(matches!(
        StepFlow::forward(&mut k, &v.ctx()),
        Err(Refusal::TooLong)
    ));
    fill(&mut k, &v, Slot::Text, "a text");
    assert!(StepFlow::forward(&mut k, &v.ctx()).is_ok());
    assert_eq!(k.at, Step::Make);
    assert!(matches!(
        StepFlow::forward(&mut k, &v.ctx()),
        Err(Refusal::Passphrase)
    ));
    let _ = seen(StepFlow::own(
        &mut k,
        Own::Pass(Slot::Make, PassMsg::Fill(SecretText::of("one"))),
        &v.ctx(),
    ));
    let _ = seen(StepFlow::own(
        &mut k,
        Own::Pass(Slot::Make, PassMsg::FillAgain(SecretText::of("two"))),
        &v.ctx(),
    ));
    assert!(matches!(
        StepFlow::forward(&mut k, &v.ctx()),
        Err(Refusal::Passphrase)
    ));
    for bad in [Press::Version(3), Press::Id(5)] {
        assert!(matches!(
            StepFlow::refuses(&k, &Own::from(bad), &v.ctx().view),
            Some(Refusal::Options(_))
        ));
    }
    assert!(!StepFlow::open(&mut k, Step::Code));
}

/// Invariant: An Open press that nothing can answer leaves the read asking for the passphrase, never working, and Cancel closes the read.
/// Regression: Open leaves the read on Working with no answer coming and only Cancel on the card.
/// Owner: app
#[test]
fn an_open_nothing_can_answer_does_not_leave_the_read_working() {
    let v = view();
    let mut k = Krux::new();
    let first = press(&mut k, &v, Press::File(0));
    let _ = StepFlow::own(&mut k, answered(first, unhex(CODE_20)), &v.ctx());
    let fx = press(&mut k, &v, Press::Open);
    assert!(fx.changes.is_empty() && !k.running());
    assert!(k.read().is_some_and(|r| r.stage() == Stage::Ask));
    let _ = press(&mut k, &v, Press::CancelRead);
    assert!(k.read().is_none());
}

/// What one block of a card draws, as a person would read it.
#[derive(Debug, PartialEq)]
enum Drawn {
    Heading(String),
    Lost(String),
    Pass,
    Row(String, bool),
    Button(String, bool, bool),
}

fn drawn(k: &Krux, v: &TestView) -> Vec<Drawn> {
    cards(k, v).0
}

/// The card, and the press of each drawn button that takes one, by label.
fn cards(k: &Krux, v: &TestView) -> (Vec<Drawn>, Vec<(String, Press)>) {
    use faraday_organisms::Offered;
    use faraday_organisms::content::Block;
    use faraday_present::{FlowPress, ShowFlow};
    let own = |o: &Offered<FlowPress<Step, Press>>| match o {
        Offered::Yes(FlowPress::Own(p)) => Some(p.clone()),
        Offered::Yes(_) | Offered::Refused(..) | Offered::No => None,
    };
    v.showing(|view, show| {
        let mut out = Vec::new();
        let mut presses = Vec::new();
        for b in ShowFlow::card(k, view, show).0 {
            match b {
                Block::Heading(t) => out.push(Drawn::Heading(t.as_str().to_string())),
                Block::Lost(c) => out.push(Drawn::Lost(c.text.as_str().to_string())),
                Block::Pass(_) => out.push(Drawn::Pass),
                Block::Rows(rows) => out.extend(rows.iter().map(|r| {
                    Drawn::Row(r.headline.as_str().to_string(), own(&r.offered).is_some())
                })),
                Block::Buttons(bs) => {
                    for b in &bs {
                        let label = b.label.as_str().to_string();
                        let p = own(&b.offered);
                        out.push(Drawn::Button(label.clone(), p.is_some(), b.chosen));
                        presses.extend(p.map(|p| (label, p)));
                    }
                }
                _ => {}
            }
        }
        (out, presses)
    })
}

/// The press of the drawn button named `label`.
fn button_press(k: &Krux, v: &TestView, label: &str) -> Press {
    cards(k, v)
        .1
        .into_iter()
        .find_map(|(l, p)| (l == label).then_some(p))
        .unwrap_or_else(|| panic!("no pressable button {label} is drawn"))
}

fn on_a_read(v: &TestView) -> Krux {
    let mut k = Krux::new();
    let first = press(&mut k, v, Press::File(0));
    let _ = StepFlow::own(&mut k, answered(first, unhex(CODE_20)), &v.ctx());
    k
}

/// Invariant: Files draws one row per Krux code held, pressable while keys may be loaded and dimmed with a stick in the way, and says a file that is no code is not one.
/// Regression: A code in Files has no row, or a row takes a press with a stick plugged in, or a file that is not a code reads as nothing.
/// Owner: app
#[test]
fn the_files_card_lists_the_codes_and_waits_for_the_stick() {
    let strings = &faraday_strings::EN;
    let file = faraday_text::Text::fill(strings.kef_read_file, &["code.kef"]);
    let v = view();
    let mut k = Krux::new();
    let card = drawn(&k, &v);
    assert_eq!(card[0], Drawn::Heading(strings.kef_read_files.to_string()));
    assert_eq!(card[1], Drawn::Row(file.as_str().to_string(), true));
    let stuck = view().with_stick_attached();
    assert_eq!(
        drawn(&k, &stuck)[1],
        Drawn::Row(file.as_str().to_string(), false)
    );
    let first = press(&mut k, &v, Press::File(0));
    let _ = StepFlow::own(&mut k, answered(first, b"not a code".to_vec()), &v.ctx());
    assert!(drawn(&k, &v).contains(&Drawn::Lost(strings.kef_read_not_code.to_string())));
}

/// Invariant: A code held draws its count, its id and the passphrase asked, with Enter as hex and Cancel pressable and no Open while nothing answers it; Enter as hex swaps the heading and Cancel closes the read.
/// Regression: Open is drawn and does nothing, or the count and id of the header are missing, or a drawn button takes no press.
/// Owner: app
#[test]
fn the_read_card_draws_the_header_and_the_passphrase_and_no_open() {
    let strings = &faraday_strings::EN;
    let v = view();
    let mut k = on_a_read(&v);
    let card = drawn(&k, &v);
    let count =
        faraday_text::Text::fill(strings.kef_count_only, &[&faraday_text::Text::num(10_000)]);
    let id = faraday_text::Text::fill(strings.kef_id_line, &[&faraday_text::Text::of("an id")]);
    assert_eq!(card[0], Drawn::Heading(count.as_str().to_string()));
    assert_eq!(card[1], Drawn::Heading(id.as_str().to_string()));
    assert_eq!(card[2], Drawn::Heading(strings.kef_passphrase.to_string()));
    assert_eq!(card[3], Drawn::Pass);
    let labels: Vec<_> = card
        .iter()
        .filter_map(|d| match d {
            Drawn::Button(l, _, _) => Some(l.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(labels, [strings.kef_enter_hex, strings.kef_cancel]);
    let hex = button_press(&k, &v, strings.kef_enter_hex);
    let _ = press(&mut k, &v, hex);
    let card = drawn(&k, &v);
    assert!(card.contains(&Drawn::Heading(strings.kef_hex.to_string())));
    let cancel = button_press(&k, &v, strings.kef_cancel);
    let _ = press(&mut k, &v, cancel);
    assert!(k.read().is_none());
}

/// Invariant: Hex that is not whole bytes is drawn as said, and a read that failed every form says so.
/// Regression: A refused hex or a failed read draws nothing, so the person sees no reason.
/// Owner: app
#[test]
fn the_read_card_says_why_an_open_gave_nothing() {
    let strings = &faraday_strings::EN;
    let v = view();
    let mut k = on_a_read(&v);
    let hex = button_press(&k, &v, strings.kef_enter_hex);
    let _ = press(&mut k, &v, hex);
    fill(&mut k, &v, Slot::Read, "zz");
    if let Some(r) = k.read.as_mut() {
        let _ = r.open(k.read_pass.secret());
    }
    assert!(drawn(&k, &v).contains(&Drawn::Lost(strings.kef_hex_bad.to_string())));
    let mut r = read(10_000);
    let Go::Open(t) = r.open(&SecretText::new()) else {
        panic!("open asks")
    };
    let _ = r.opened(t, Err(OpenFailure::Wrong), test_compute());
    k.read = Some(r);
    assert!(drawn(&k, &v).contains(&Drawn::Lost(strings.kef_failed.to_string())));
}

/// Invariant: Make draws the passphrase twice, the version and id choices with the one chosen marked, a press on a drawn choice moves the mark, and Make the code is drawn and takes no press.
/// Regression: A choice is pressed and the mark stays, or Make the code takes a press with no code to make.
/// Owner: app
#[test]
fn the_make_card_marks_the_choice_pressed_and_holds_make_the_code() {
    let strings = &faraday_strings::EN;
    let v = view();
    let mut k = Krux::new();
    k.at = Step::Make;
    let card = drawn(&k, &v);
    assert_eq!(card.iter().filter(|d| **d == Drawn::Pass).count(), 2);
    let chosen = |card: &[Drawn], label: &str| {
        card.iter()
            .any(|d| matches!(d, Drawn::Button(l, _, true) if l == label))
    };
    assert!(chosen(&card, strings.kef_mode_gcm) && !chosen(&card, strings.kef_mode_ecb));
    let ecb = button_press(&k, &v, strings.kef_mode_ecb);
    let _ = press(&mut k, &v, ecb);
    let card = drawn(&k, &v);
    assert!(chosen(&card, strings.kef_mode_ecb) && !chosen(&card, strings.kef_mode_gcm));
    assert!(card.contains(&Drawn::Button(
        strings.kef_form_make.to_string(),
        false,
        false
    )));
}

/// Invariant: Contents draws the text's field under its heading.
/// Regression: The step draws no field, so nothing can be typed to put in a code.
/// Owner: app
#[test]
fn the_contents_card_draws_the_text_field() {
    let v = view();
    let mut k = Krux::new();
    k.at = Step::Contents;
    assert_eq!(
        drawn(&k, &v),
        [
            Drawn::Heading(faraday_strings::EN.kef_tool_text.to_string()),
            Drawn::Pass
        ]
    );
}

const SEED: &str =
    "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";
const SEEDQR: &str = "000000000000000000000000000000000000000000000003";
const XPRV: &str = "xprv9s21ZrQH143K3QTDL4LXw2F7HEK3wJUD2nW2nRk4stbPy6cq3jPPqjiChkVvvNKmPGJxWUtg6LnF5kejMRNNU3TGtRBeJgk33yuGBxrMPHi";
const WIF: &str = "KwDiBf89QgGbjEhKnhXJuH7LrciVrZi3qYjgd9M7rFU73sVHnoWn";
const NSEC: &str = "nsec1vl029mgpspedva04g90vltkh6fvh240zqtv9k0t9af8935ke9laqsnlfe5";
const CODEX32_SECRET: &str = "ms10testsxxxxxxxxxxxxxxxxxxxxxxxxxx4nzvca9cmczlw";
const CODEX32_SHARE: &str = "ms12namea320zyxwvutsrqpnmlkjhgfedcaxrpp870hkkqrm";
const SLIP39: &str = "shadow pistol academic always adequate wildlife fancy gross oasis cylinder mustang wrist rescue view short owner flip making coding armed";
const OTPAUTH: &str = "otpauth://totp/Mail:me?secret=JBSWY3DPEHPK3PXP&issuer=Mail";
const UR_SEED: &str = "ur:crypto-seed/oeadgdhkwzdtfthptokigtvwnnjsqzcxknsktdsfecsbbk";
/// LND's published cipher seed (`tools/vectors/aezeed`), 24 words whose BIP-39 checksum fails.
const AEZEED: &str = "ability liquid travel stem barely drastic pact cupboard apple thrive morning oak feature tissue couch old math inform success suggest drink motion know royal";
const PAPERKEY: &str = include_str!("../../../../tools/vectors/paperkey/faraday-key.txt");

fn landed(plain: &[u8]) -> Option<Landing> {
    let mut r = read(10_000);
    let Go::Open(t) = r.open(&SecretText::new()) else {
        panic!("open asks")
    };
    r.opened(t, Ok(Bytes::new(plain.to_vec())), test_compute())
        .and_then(|(_, landed)| landed)
}

/// Invariant: Every secret form `main`'s scanner named (a seed's words, SeedQR digits, a words list's bad checksum, an aezeed, a codex32 secret and share, a SLIP-39 share, a WIF, an extended private key with and without its origin, a Nostr key, a UR seed, a TOTP setup code, vault entries, a paperkey) that a code opens to goes to the scanner and is never shown as a note.
/// Regression: The read judges a secret by the seed and key readers alone, so a paperkey, a Nostr key, a share, a TOTP code or vault entries opened from a code are shown on the screen as a note.
/// Owner: app
#[test]
fn what_main_read_as_a_secret_goes_to_the_scanner_not_the_screen() {
    let bad_checksum = ["abandon"; 12].join(" ");
    let origin = format!("[00000000/84'/0'/0']{XPRV}");
    let entries = "title: Mail\nusername: me\npassword: hunter2";
    let forms: [(&str, &str); 16] = [
        ("words", SEED),
        ("SeedQR digits", SEEDQR),
        ("words, bad checksum", &bad_checksum),
        ("aezeed", AEZEED),
        ("codex32 secret", CODEX32_SECRET),
        ("codex32 share", CODEX32_SHARE),
        ("SLIP-39 share", SLIP39),
        ("WIF", WIF),
        ("xprv", XPRV),
        ("xprv with origin", &origin),
        ("Nostr key", NSEC),
        ("UR seed", UR_SEED),
        ("TOTP setup code", OTPAUTH),
        ("vault entries", entries),
        ("paperkey", PAPERKEY),
        ("text around a WIF", &format!("my key\n{WIF}")),
    ];
    for (kind, text) in forms {
        assert_eq!(
            landed(text.as_bytes()),
            Some(Landing::Scanner),
            "{kind} is not read as a secret"
        );
    }
}

/// Invariant: Text that names nothing and holds no secret is shown as a note, and a code opened to text of 16 bytes is still a note.
/// Regression: Everything an open gives goes to the scanner, so a person's own note is never shown.
/// Owner: app
#[test]
fn a_plain_note_is_shown_and_a_public_file_goes_to_the_scanner() {
    assert_eq!(landed(b"buy milk on friday"), Some(Landing::Note));
    assert_eq!(landed(b"sixteen bytes ok"), Some(Landing::Note));
    let address = "bc1qar0srrr7xfkvy5l643lydnw9re59gtzzwf5mdq";
    assert_eq!(landed(address.as_bytes()), Some(Landing::Scanner));
}
