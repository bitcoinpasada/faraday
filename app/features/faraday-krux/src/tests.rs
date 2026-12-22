//! The Krux read's rules: what Open asks, what a late answer does and what a lock leaves.

use faraday_app_test::test_compute;
use faraday_kernel::AtLock;
use faraday_port::bytes::Bytes;

use crate::read::{Go, Landing, OpenFailure, Read, Stage};
use crate::rules::{Code, Problem};
use crate::{Field, Krux, Out, Own, Press, Refusal, Slot, Source, Step};
use faraday_app_test::{TestView, done, seen};
use faraday_kernel::Waiting;
use faraday_kernel::session::{Done, FileKind};
use faraday_kernel::{Done as Answer, FlowMsg, Notice, Onward, StepFlow};
use faraday_pass_field::Msg as PassMsg;
use faraday_present::ShowFlow;
use faraday_text::secret::SecretText;

mod of_a_wallet;
mod on_the_pick;
mod with_dice;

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
    let mut work = Waiting::default();
    let Go::Open(t, _) = r.open(&SecretText::new(), &mut work) else {
        panic!("open asks")
    };
    let got = r.opened(
        t,
        Ok((Bytes::new(unhex(PLAIN_20)), false)),
        &mut work,
        test_compute(),
    );
    assert!(matches!(
        got,
        Some(Some(Landing::Seed(crate::Sealed::Entropy)))
    ));
    assert!(r.take_seed().is_some() && r.take_seed().is_none());
}

/// Invariant: A count above 550,000 needs a second Open, and nothing is asked before it.
/// Regression: One press starts a PBKDF2 of millions of rounds.
/// Owner: app
#[test]
fn a_count_above_what_krux_writes_needs_a_second_open() {
    let mut r = read(600_000);
    let mut work = Waiting::default();
    assert!(matches!(r.open(&SecretText::new(), &mut work), Go::Nothing));
    assert_eq!(r.stage(), Stage::Ask);
    assert!(matches!(
        r.open(&SecretText::new(), &mut work),
        Go::Open(..)
    ));
}

/// Invariant: A stopped open's late answer is never applied, an answer of an older open is dropped by its ticket, and a code no form opened asks again with its failure said.
/// Regression: An open stopped by Cancel still shows its contents, or an older open's answer lands on a newer one.
/// Owner: app
#[test]
fn a_stopped_opens_late_answer_is_dropped() {
    let mut r = read(10_000);
    let mut work = Waiting::default();
    let Go::Open(t, _) = r.open(&SecretText::new(), &mut work) else {
        panic!("open asks")
    };
    assert!(r.stop(&mut work));
    let late = r.opened(
        t,
        Ok((Bytes::new(b"a note".to_vec()), false)),
        &mut work,
        test_compute(),
    );
    assert!(late.is_none());
    assert_eq!(r.stage(), Stage::Ask);
    assert!(r.shown.is_none());
    let Go::Open(t2, _) = r.open(&SecretText::new(), &mut work) else {
        panic!("open asks")
    };
    let older = r.opened(
        t,
        Ok((Bytes::new(b"a note".to_vec()), false)),
        &mut work,
        test_compute(),
    );
    assert!(older.is_none() && r.working());
    let wrong = r.opened(t2, Err(OpenFailure::Wrong), &mut work, test_compute());
    assert!(matches!(wrong, Some(None)));
    assert!(r.failed);
}

/// Invariant: A lock leaves nothing of the read: the passphrase typed and the contents shown are gone.
/// Regression: A lock leaves the opened note or the typed passphrase in the state.
/// Owner: app
#[test]
fn a_lock_empties_the_passphrase_and_the_contents() {
    let mut r = read(10_000);
    let mut work = Waiting::default();
    let Go::Open(t, _) = r.open(&SecretText::new(), &mut work) else {
        panic!("open asks")
    };
    let _ = r.opened(
        t,
        Ok((Bytes::new(b"a plain note".to_vec()), false)),
        &mut work,
        test_compute(),
    );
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

/// The id of the code `view` holds in Files: its first file.
fn code_file() -> faraday_kernel::FileId {
    faraday_kernel::FileId::minted(100)
}

type Seen = faraday_app_test::Seen<FlowMsg<Step, Own>, Out>;

fn press(k: &mut Krux, v: &TestView, p: Press) -> Seen {
    seen(StepFlow::own(k, Own::from(p), &v.ctx()))
}

/// The Continue of the open step, pressed through the container's `forward`.
fn forward(k: &mut Krux, v: &TestView) -> Seen {
    match StepFlow::forward(k, &v.ctx()) {
        Ok(fx) => seen(fx),
        Err(_) => seen(faraday_kernel::FlowFx::<Krux>::none()),
    }
}

/// What the open step's Continue is drawn refused with.
fn refused_at(k: &Krux, view: &faraday_kernel::View<'_>) -> Option<Refusal> {
    match StepFlow::onward(k, view) {
        faraday_kernel::Onward::Refused(why) => Some(why),
        _ => None,
    }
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
    let first = press(&mut k, &v, Press::File(code_file()));
    let stale = answered(first, unhex(CODE_20));
    // A Back and a new ask: the first ticket is no longer the live one.
    k.file.forget();
    let second = press(&mut k, &v, Press::File(code_file()));
    let _ = StepFlow::own(&mut k, stale, &v.ctx());
    assert!(k.read().is_none() && !k.not_code);
    let _ = StepFlow::own(&mut k, answered(second, b"not a code".to_vec()), &v.ctx());
    assert!(k.read().is_none() && k.not_code);
    let third = press(&mut k, &v, Press::File(code_file()));
    let _ = StepFlow::own(&mut k, answered(third, unhex(CODE_20)), &v.ctx());
    assert!(k.read().is_some() && !k.not_code);
}

/// Invariant: Files is not read while a stick is in the way or the self-test has not passed, and Open is refused then.
/// Regression: A Krux file is read, or a passphrase tried, with a stick in the way (main 1450b6c00, d4d584a61).
/// Owner: app
#[test]
fn files_and_open_wait_for_the_stick_to_be_out() {
    let v = view().with_stick_attached();
    let mut k = Krux::new();
    let fx = press(&mut k, &v, Press::File(code_file()));
    assert!(fx.changes.is_empty() && !k.running());
    assert!(matches!(
        StepFlow::refuses(&k, &Own::from(Press::Open), &v.ctx().view),
        Some(Refusal::Stick)
    ));
}

/// Invariant: A stick arriving closes the read and empties the passphrase, the text and the code's passphrase.
/// Regression: A typed secret or an opened code stays in the flow after a stick is plugged in (main d4d584a61).
/// Owner: app
#[test]
fn a_stick_arriving_empties_what_was_typed_and_closes_the_read() {
    let v = view();
    let mut k = Krux::new();
    let first = press(&mut k, &v, Press::File(code_file()));
    let _ = StepFlow::own(&mut k, answered(first, unhex(CODE_20)), &v.ctx());
    fill(&mut k, &v, Slot::Read, "a passphrase");
    k.at = Step::Contents;
    fill(&mut k, &v, Slot::Text, "a text");
    k.at = Step::Make;
    fill(&mut k, &v, Slot::Make, "another");
    assert!(k.read_pass.holds_any() && k.text.holds_any() && k.make_pass.holds_any());
    let stuck = view().with_stick_attached();
    faraday_kernel::AtLock::stick_arrived(&mut k);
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
    let first = press(&mut k, &v, Press::File(code_file()));
    let _ = StepFlow::own(&mut k, answered(first, unhex(CODE_20)), &v.ctx());
    fill(&mut k, &v, Slot::Read, "a passphrase");
    if let Some(r) = k.read.as_mut() {
        let Go::Open(t, _) = r.open(k.read_pass.secret(), &mut k.open) else {
            panic!("open asks")
        };
        let _ = r.opened(
            t,
            Ok((Bytes::new(b"a plain note".to_vec()), false)),
            &mut k.open,
            test_compute(),
        );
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

/// What one block of a card draws, as a person would read it.
#[derive(Debug, PartialEq)]
enum Drawn {
    Heading(String),
    Lost(String),
    Pass,
    Fact(String, String),
    Code,
    Row(String, bool),
    Button(String, bool, bool),
    /// A switch row: its label, whether its press is offered, whether it is on.
    Switch(String, bool, bool),
    /// A line said in the good tone.
    Good(String),
    /// The copy grid.
    Grid,
    /// A typed public field, by its label.
    Field(String),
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
                Block::Fact { label, value, .. } => out.push(Drawn::Fact(
                    label.as_str().to_string(),
                    value.as_str().to_string(),
                )),
                Block::Code(_) => out.push(Drawn::Code),
                Block::Good(c) => out.push(Drawn::Good(c.text.as_str().to_string())),
                Block::Part(_) => out.push(Drawn::Grid),
                Block::Field(f) => out.push(Drawn::Field(
                    f.label
                        .as_ref()
                        .map_or_else(String::new, |l| l.as_str().to_string()),
                )),
                Block::Rows(rows) | Block::List { rows, .. } => {
                    for r in &rows {
                        let label = r.headline.as_str().to_string();
                        let p = own(&r.offered);
                        out.push(Drawn::Row(label.clone(), p.is_some()));
                        presses.extend(p.map(|p| (label, p)));
                    }
                }
                Block::Switch(m) => {
                    let label = m.label.as_str().to_string();
                    let p = own(&m.offered);
                    out.push(Drawn::Switch(label.clone(), p.is_some(), m.on));
                    presses.extend(p.map(|p| (label, p)));
                }
                Block::Reveal(m) => {
                    for (label, value) in m.rows() {
                        out.push(Drawn::Fact(label.as_str().to_string(), value.to_string()));
                    }
                    if let faraday_organisms::RevealForm::Button {
                        offered,
                        show,
                        hide,
                        ..
                    } = m.form()
                    {
                        let label = if m.open() { hide } else { show }.as_str().to_string();
                        let p = own(offered);
                        out.push(Drawn::Button(label.clone(), p.is_some(), false));
                        presses.extend(p.map(|p| (label, p)));
                    }
                }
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

/// The text the drawn public field named `label` shows.
fn field_text(k: &Krux, v: &TestView, label: &str) -> Option<String> {
    use faraday_organisms::content::Block;
    v.showing(|view, show| {
        faraday_present::ShowFlow::card(k, view, show)
            .0
            .into_iter()
            .find_map(|b| match b {
                Block::Field(f) if f.label.as_ref().is_some_and(|l| l.as_str() == label) => {
                    Some(f.text.as_str().to_string())
                }
                _ => None,
            })
    })
}

/// Whether a drawn passphrase field is the one typing goes to, so the keys reach it.
fn pass_focused(k: &Krux, v: &TestView) -> bool {
    use faraday_organisms::content::Block;
    v.showing(|view, show| {
        faraday_present::ShowFlow::card(k, view, show)
            .0
            .iter()
            .any(|b| matches!(b, Block::Pass(m) if m.focused))
    })
}

fn on_a_read(v: &TestView) -> Krux {
    let mut k = Krux::new();
    let first = press(&mut k, v, Press::File(code_file()));
    let _ = StepFlow::own(&mut k, answered(first, unhex(CODE_20)), &v.ctx());
    k
}

/// Invariant: Files draws one row per Krux code held, pressable while keys may be loaded and dimmed with a stick in the way, and says a file that is no code is not one.
/// Regression: A code in Files has no row, or a row takes a press with a stick plugged in, or a file that is not a code reads as nothing.
/// Owner: app
#[test]
fn the_files_card_lists_the_codes_and_waits_for_the_stick() {
    let strings = &faraday_strings::EN;
    let v = view();
    let mut k = Krux::new();
    let rows = picked(&k, &v);
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].0, "code.kef");
    assert_eq!(rows[0].1, strings.kef_open_as);
    assert!(matches!(rows[0].2, Some(Press::File(id)) if id == code_file()));
    let stuck = view().with_stick_attached();
    let rows = picked(&k, &stuck);
    assert_eq!(rows[0].0, "code.kef");
    assert_eq!(rows[0].1, strings.read_need_no_stick, "the row says why");
    assert!(
        rows[0].2.is_none(),
        "with a stick in the way it takes no press"
    );
    let first = press(&mut k, &v, Press::File(code_file()));
    let _ = StepFlow::own(&mut k, answered(first, b"not a code".to_vec()), &v.ctx());
    assert!(drawn(&k, &v).contains(&Drawn::Lost(strings.kef_read_not_code.to_string())));
}

/// Invariant: A code held draws its count, its id and the passphrase asked, with Enter as hex, Cancel and Open pressable; Enter as hex swaps the heading and Cancel closes the read.
/// Regression: Open is not drawn, or the count and id of the header are missing, or a drawn button takes no press.
/// Owner: app
#[test]
fn the_read_card_draws_the_header_the_passphrase_and_open() {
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
    assert_eq!(
        labels,
        [strings.kef_enter_hex, strings.kef_cancel, strings.kef_open]
    );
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
    let open = button_press(&k, &v, strings.kef_open);
    let _ = press(&mut k, &v, open);
    assert!(drawn(&k, &v).contains(&Drawn::Lost(strings.kef_hex_bad.to_string())));
    let mut r = read(10_000);
    let Go::Open(t, _) = r.open(&SecretText::new(), &mut k.open) else {
        panic!("open asks")
    };
    let _ = r.opened(t, Err(OpenFailure::Wrong), &mut k.open, test_compute());
    k.read = Some(r);
    assert!(drawn(&k, &v).contains(&Drawn::Lost(strings.kef_failed.to_string())));
}

/// Invariant: Make draws the passphrase twice, the version and id choices with the one chosen marked, a press on a drawn choice moves the mark, and Make the code is dimmed until the passphrase is typed twice and the same.
/// Regression: A choice is pressed and the mark stays, or Make the code takes a press with no passphrase.
/// Owner: app
#[test]
fn the_make_card_marks_the_choice_pressed_and_draws_make_the_code() {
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
    // Make is the container's Continue: refused while the passphrase is missing.
    assert!(matches!(
        StepFlow::onward(&k, &v.ctx().view),
        Onward::Refused(_)
    ));
    for msg in [
        PassMsg::Fill(SecretText::of("one")),
        PassMsg::FillAgain(SecretText::of("one")),
    ] {
        let _ = seen(StepFlow::own(&mut k, Own::Pass(Slot::Make, msg), &v.ctx()));
    }
    assert!(matches!(StepFlow::onward(&k, &v.ctx().view), Onward::Ready));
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
    let mut work = Waiting::default();
    let Go::Open(t, _) = r.open(&SecretText::new(), &mut work) else {
        panic!("open asks")
    };
    r.opened(
        t,
        Ok((Bytes::new(plain.to_vec()), false)),
        &mut work,
        test_compute(),
    )
    .flatten()
}

/// Invariant: Every secret form `main`'s scanner named other than a seed's words and SeedQR digits (a words list's bad checksum, an aezeed, a codex32 secret and share, a SLIP-39 share, a WIF, an extended private key with and without its origin, a Nostr key, a UR seed, a TOTP setup code, vault entries, a paperkey) that a code opens to goes to the scanner and is never shown as a note.
/// Regression: The read judges a secret by the seed and key readers alone, so a paperkey, a Nostr key, a share, a TOTP code or vault entries opened from a code are shown on the screen as a note.
/// Owner: app
#[test]
fn what_main_read_as_a_secret_goes_to_the_scanner_not_the_screen() {
    let bad_checksum = ["abandon"; 12].join(" ");
    let origin = format!("[00000000/84'/0'/0']{XPRV}");
    let entries = "title: Mail\nusername: me\npassword: hunter2";
    let forms: [(&str, &str); 14] = [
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

/// Invariant: A seed sealed as text, BIP-39 words or a SeedQR's digits, lands as a seed in that form, holding the words it reads as, never as a note or for the scanner.
/// Regression: A code that seals a seed's words or digits ends with "not taken here" and the seed is lost, or the digits are handed on as digits the seed sheet cannot read.
/// Owner: app
#[test]
fn a_seed_sealed_as_text_lands_as_its_words() {
    for (text, sealed) in [
        (SEED, crate::Sealed::Words),
        (SEEDQR, crate::Sealed::Digits),
    ] {
        let mut r = read(10_000);
        let mut work = Waiting::default();
        let Go::Open(t, _) = r.open(&SecretText::new(), &mut work) else {
            panic!("open asks")
        };
        let got = r.opened(
            t,
            Ok((Bytes::new(text.as_bytes().to_vec()), false)),
            &mut work,
            test_compute(),
        );
        assert_eq!(got, Some(Some(Landing::Seed(sealed))));
        let words = r.take_seed().expect("the words wait to be handed on");
        assert_eq!(words.as_str(), SEED);
    }
}

/// Invariant: Words with a zero-width space inside one of them are judged as the words they read as, and the seed sheet gets those words.
/// Regression: The words were split from the raw text the check had cleaned, so the sheet got a word that does not parse and the read ended with no line.
/// Owner: app
#[test]
fn words_with_a_zero_width_space_land_as_the_words_the_check_judged() {
    let mut text = String::from(SEED);
    text.insert(3, '\u{200B}');
    let mut r = read(10_000);
    let mut work = Waiting::default();
    let Go::Open(t, _) = r.open(&SecretText::new(), &mut work) else {
        panic!("open asks")
    };
    let got = r.opened(
        t,
        Ok((Bytes::new(text.into_bytes()), false)),
        &mut work,
        test_compute(),
    );
    assert_eq!(got, Some(Some(Landing::Seed(crate::Sealed::Words))));
    assert_eq!(r.take_seed().expect("the words wait").as_str(), SEED);
}

/// Invariant: A seed sealed as a numbered word list, one place number and word a line, lands as a seed holding only its words, in order.
/// Regression: The list was split as it stood, so the seed sheet got the place numbers as words, could not read them, and the read ended with no line.
/// Owner: app
#[test]
fn a_numbered_word_list_lands_as_its_words() {
    let text: String = SEED
        .split(' ')
        .enumerate()
        .map(|(n, w)| format!("{}. {w}\n", n + 1))
        .collect();
    let mut r = read(10_000);
    let mut work = Waiting::default();
    let Go::Open(t, _) = r.open(&SecretText::new(), &mut work) else {
        panic!("open asks")
    };
    let got = r.opened(
        t,
        Ok((Bytes::new(text.into_bytes()), false)),
        &mut work,
        test_compute(),
    );
    assert_eq!(got, Some(Some(Landing::Seed(crate::Sealed::Words))));
    assert_eq!(r.take_seed().expect("the words wait").as_str(), SEED);
}

/// Invariant: Text that names nothing and holds no secret is shown as a note, and a code opened to text of 16 bytes is still a note.
/// Regression: Everything an open gives goes to the scanner, so a person's own note is never shown, or a text of 16 or 32 bytes opens as a seed (main 1450b6c00).
/// Owner: app
#[test]
fn a_plain_note_is_shown_and_a_public_file_goes_to_the_scanner() {
    assert_eq!(landed(b"buy milk on friday"), Some(Landing::Note));
    assert_eq!(landed(b"sixteen bytes ok"), Some(Landing::Note));
    assert_eq!(
        landed(b"thirty-two bytes of plain text.."),
        Some(Landing::Note)
    );
    let address = "bc1qar0srrr7xfkvy5l643lydnw9re59gtzzwf5mdq";
    assert_eq!(landed(address.as_bytes()), Some(Landing::Scanner));
}

// ----- The open and the make through the session owner -----

use faraday_kernel::session::{
    Change, KefOpened, KefRefusal, NoRandomness, OpenFailure as Failed, SealFailure,
};
use faraday_kernel::shared::AnyChange;

/// The one session change `fx` holds, and what answers it.
fn asked(mut fx: Seen) -> (Change, impl FnOnce(Done) -> Own + use<>) {
    assert_eq!(fx.changes.len(), 1, "one change asked");
    let (any, reply) = faraday_app_test::changed(fx.changes.remove(0));
    let AnyChange::Session(change) = any else {
        panic!("a session change")
    };
    (change, move |d| match reply(Answer::Session(d)).0 {
        FlowMsg::Own(own) => own,
        _ => panic!("an answer is the flow's own message"),
    })
}

fn opened(plain: &[u8]) -> Done {
    Done::OpenKef(Ok(KefOpened {
        plaintext: Bytes::new(plain.to_vec()),
        retried: false,
    }))
}

fn give(k: &mut Krux, v: &TestView, own: Own) -> Seen {
    seen(StepFlow::own(k, own, &v.ctx()))
}

/// A read on a code, its passphrase typed, Open pressed: the change and its answer.
fn opening(k: &mut Krux, v: &TestView) -> (Change, impl FnOnce(Done) -> Own + use<>) {
    fill(k, v, Slot::Read, "a passphrase");
    asked(press(k, v, Press::Open))
}

/// Invariant: Open sends the code's envelope and every passphrase form in one change, the typed one first, and the card works with only Cancel until the answer; the note it gives is shown behind an eye that starts closed and the card says when the check passed only after putting NULs back.
/// Regression: Open sends nothing, sends one form, or shows the opened note without the eye.
/// Owner: app
#[test]
fn open_sends_the_forms_and_the_note_waits_behind_the_eye() {
    let strings = &faraday_strings::EN;
    let v = view();
    let mut k = on_a_read(&v);
    let (change, answer) = opening(&mut k, &v);
    let Change::OpenKef(open) = change else {
        panic!("an open")
    };
    assert_eq!(
        open.forms.first().map(|f| f.expose().as_slice()),
        Some(&b"a passphrase"[..])
    );
    assert_eq!(open.envelope.count, 10_000);
    assert!(k.running());
    let labels: Vec<_> = drawn(&k, &v)
        .into_iter()
        .filter_map(|d| match d {
            Drawn::Button(l, _, _) => Some(l),
            _ => None,
        })
        .collect();
    assert_eq!(labels, [strings.kef_cancel]);
    let done = Done::OpenKef(Ok(KefOpened {
        plaintext: Bytes::new(b"buy milk".to_vec()),
        retried: true,
    }));
    let _ = give(&mut k, &v, answer(done));
    assert!(k.read().is_some_and(|r| r.stage() == Stage::Note));
    let note = |k: &Krux| {
        drawn(k, &v).into_iter().find_map(|d| match d {
            Drawn::Fact(_, value) => Some(value),
            _ => None,
        })
    };
    assert_eq!(note(&k).as_deref(), Some("\u{2022}".repeat(8).as_str()));
    assert!(drawn(&k, &v).contains(&Drawn::Heading(strings.kef_retried.to_string())));
    let gate = match press(&mut k, &v, Press::Eye).outs.as_slice() {
        [Out::Reveal(g)] => *g,
        _ => panic!("the eye asks the device check"),
    };
    let _ = give(&mut k, &v, Own::Reveal(cleared(gate)));
    assert_eq!(note(&k).as_deref(), Some("buy milk"));
    let _ = StepFlow::notice(&mut k, &Notice::Hide, &v.ctx());
    assert_eq!(note(&k).as_deref(), Some("\u{2022}".repeat(8).as_str()));
}

/// Invariant: A step change hides the note: shown, then Next and Back, the note is bullets again and needs the device check again.
/// Regression: The eye stays open across a step change and the note is drawn in clear on the way back.
/// Owner: app
#[test]
fn a_step_change_closes_the_notes_eye() {
    let v = view();
    let mut k = on_a_read(&v);
    let (_, answer) = opening(&mut k, &v);
    let done = Done::OpenKef(Ok(KefOpened {
        plaintext: Bytes::new(b"buy milk".to_vec()),
        retried: false,
    }));
    let _ = give(&mut k, &v, answer(done));
    let gate = match press(&mut k, &v, Press::Eye).outs.as_slice() {
        [Out::Reveal(g)] => *g,
        _ => panic!("the eye asks the device check"),
    };
    let _ = give(&mut k, &v, Own::Reveal(cleared(gate)));
    let clear = |k: &Krux| {
        drawn(k, &v)
            .into_iter()
            .any(|d| matches!(d, Drawn::Fact(_, value) if value == "buy milk"))
    };
    assert!(clear(&k));
    // What the step runner does at every step change.
    AtLock::hide(&mut k);
    assert!(!clear(&k));
}

/// Invariant: Cancel on a working open stops the session's open and the answer that comes late is dropped, as is the answer of an older open when a newer one is out.
/// Regression: A cancelled open's contents appear later, or an older answer lands on the newer open.
/// Owner: app
#[test]
fn a_cancelled_or_older_open_answers_nothing() {
    let v = view();
    let mut k = on_a_read(&v);
    let (_, first) = opening(&mut k, &v);
    let stop = press(&mut k, &v, Press::CancelRead);
    let (change, _) = asked(stop);
    assert!(matches!(
        change,
        Change::StopKef(faraday_kernel::session::StopKef(
            faraday_kernel::session::KefJob::Open
        ))
    ));
    assert!(!k.running());
    let _ = give(&mut k, &v, first(opened(b"buy milk")));
    assert!(
        k.read()
            .is_some_and(|r| r.stage() == Stage::Ask && r.shown.is_none())
    );
    let (_, second) = asked(press(&mut k, &v, Press::Open));
    let (_, third) = asked({
        // A newer open under a newer ticket: the second's answer is now an older one.
        if let Some(r) = k.read.as_mut() {
            r.stage = Stage::Ask;
        }
        press(&mut k, &v, Press::Open)
    });
    let _ = give(&mut k, &v, second(opened(b"buy milk")));
    assert!(k.running(), "the older answer changed nothing");
    let _ = give(&mut k, &v, third(opened(b"buy milk")));
    assert!(k.read().is_some_and(|r| r.stage() == Stage::Note));
}

/// Invariant: An open's answer that comes after a stick arrived or after a lock finds nothing to land on and the next read is not touched by it; one that comes after the page was left lands on the read kept for the page shown again.
/// Regression: A late answer opens a note on a read the person began after a stick or a lock; or a page left stopped the open, so the person coming back found nothing opened.
/// Owner: app
#[test]
fn an_open_answered_after_a_stick_or_a_lock_is_dropped_and_after_a_leave_lands() {
    let v = view();
    let mut k = on_a_read(&v);
    let (_, answer) = opening(&mut k, &v);
    let fx = seen(faraday_app_test::left(&mut k, &v.ctx()));
    assert!(fx.changes.is_empty(), "a leave sends no stop");
    let _ = give(&mut k, &v, answer(opened(b"buy milk")));
    assert!(
        k.read().is_some_and(|r| !r.working() && r.shown.is_some()),
        "the open's answer lands on the read kept"
    );
    assert_eq!(contents(&k, &v).as_deref(), Some(MASK));
    let stuck = view().with_stick_attached();
    for how in 0..2 {
        let mut k = on_a_read(&v);
        let (_, answer) = opening(&mut k, &v);
        match how {
            0 => {
                let _ = StepFlow::notice(
                    &mut k,
                    &Notice::Facts(faraday_kernel::FactsChanged::Sticks),
                    &stuck.ctx(),
                );
            }
            _ => k.at_lock(),
        }
        let late = answer(opened(b"buy milk"));
        let first = press(&mut k, &v, Press::File(code_file()));
        let _ = give(&mut k, &v, answered(first, unhex(CODE_20)));
        let (_, _new) = asked(press(&mut k, &v, Press::Open));
        let _ = give(&mut k, &v, late);
        assert!(
            k.read().is_some_and(|r| r.working() && r.shown.is_none()),
            "case {how}: the late answer touches nothing of the read begun after"
        );
    }
}

/// Invariant: A code inside a code starts as a new read (not hex, no NUL retry carried over); a session refusal says the session is not ready, not a wrong passphrase; switching to hex empties what was typed.
/// Regression: The inner code says its bytes passed after putting NULs back, or a moving session reads as a wrong passphrase, or a text passphrase is sent as hex bytes.
/// Owner: app
#[test]
fn an_inner_code_starts_fresh_a_held_session_is_not_a_wrong_passphrase_and_hex_clears() {
    let strings = &faraday_strings::EN;
    let v = view();
    let mut k = on_a_read(&v);
    let (_, answer) = opening(&mut k, &v);
    let outer = Done::OpenKef(Ok(KefOpened {
        plaintext: Bytes::new(unhex(CODE_20)),
        retried: true,
    }));
    let _ = give(&mut k, &v, answer(outer));
    let plain = button_press(&k, &v, strings.kef_not_encrypted);
    let _ = press(&mut k, &v, plain);
    assert!(k.read().is_some_and(|r| r.stage() == Stage::Bytes));
    assert!(!drawn(&k, &v).contains(&Drawn::Heading(strings.kef_retried.to_string())));
    let mut k = on_a_read(&v);
    let (_, answer) = opening(&mut k, &v);
    let _ = give(
        &mut k,
        &v,
        answer(Done::OpenKef(Err(Failed::Refused(KefRefusal::Moving)))),
    );
    let card = drawn(&k, &v);
    assert!(card.contains(&Drawn::Lost(strings.krux_held.to_string())));
    assert!(!card.contains(&Drawn::Lost(strings.kef_failed.to_string())));
    fill(&mut k, &v, Slot::Read, "deadbeef");
    assert!(!k.read_pass.is_empty());
    let _ = press(&mut k, &v, Press::Hex);
    assert!(k.read_pass.is_empty());
}

/// Invariant: A code no passphrase form opened asks again and says it failed, a stick in the way says so, and a code inside a code is offered, then read as a code one level down, or as the bytes it is.
/// Regression: A wrong passphrase reads as a success, or a code inside a code is shown as bytes or offers no Open (main 1450b6c00, d4d584a61).
/// Owner: app
#[test]
fn a_failed_open_a_refused_open_and_a_code_inside_a_code() {
    let strings = &faraday_strings::EN;
    let v = view();
    let mut k = on_a_read(&v);
    let (_, answer) = opening(&mut k, &v);
    let _ = give(&mut k, &v, answer(Done::OpenKef(Err(Failed::Failed))));
    assert!(drawn(&k, &v).contains(&Drawn::Lost(strings.kef_failed.to_string())));
    let (_, answer) = asked(press(&mut k, &v, Press::Open));
    let _ = give(
        &mut k,
        &v,
        answer(Done::OpenKef(Err(Failed::Refused(KefRefusal::Stick)))),
    );
    assert!(drawn(&k, &v).contains(&Drawn::Lost(strings.read_need_no_stick.to_string())));
    let (_, answer) = asked(press(&mut k, &v, Press::Open));
    let _ = give(&mut k, &v, answer(opened(&unhex(CODE_20))));
    assert!(
        k.read()
            .is_some_and(|r| r.stage() == Stage::Offer && r.depth == 1)
    );
    assert!(k.read_pass.is_empty());
    let open = button_press(&k, &v, strings.kef_open);
    let _ = press(&mut k, &v, open);
    assert!(k.read().is_some_and(|r| r.stage() == Stage::Ask));
    // The same, said not to be encrypted: the bytes go on as they are, here as hex.
    let mut k = on_a_read(&v);
    let (_, answer) = opening(&mut k, &v);
    let _ = give(&mut k, &v, answer(opened(&unhex(CODE_20))));
    let plain = button_press(&k, &v, strings.kef_not_encrypted);
    let _ = press(&mut k, &v, plain);
    assert!(k.read().is_some_and(|r| r.stage() == Stage::Bytes));
}

/// Invariant: A seed's entropy an open gave is handed up for the seed sheet with the code's id and is not shown: the read ends holding nothing of it, and the card does not say it was not taken.
/// Regression: A seed's entropy opened from a code is drawn as a note or as hex, kept in the read, or dropped with "not taken here".
/// Owner: app
#[test]
fn a_seed_an_open_gave_is_handed_up_never_shown() {
    let v = view();
    let mut k = on_a_read(&v);
    let (_, answer) = opening(&mut k, &v);
    let fx = give(&mut k, &v, answer(opened(&unhex(PLAIN_20))));
    assert!(matches!(
        fx.outs.as_slice(),
        [Out::Seed(seed)] if seed.sealed == crate::Sealed::Entropy && seed.id == b"an id"
    ));
    assert!(k.read().is_none() && !k.read_pass.holds_any());
    let card = drawn(&k, &v);
    assert!(!card.iter().any(not_taken_line));
    assert!(!card.iter().any(|d| matches!(d, Drawn::Fact(..))));
}

/// Whether a drawn line is the read's "… is not taken here."
fn not_taken_line(d: &Drawn) -> bool {
    let (head, tail) = faraday_strings::EN
        .krux_handed
        .split_once("{}")
        .expect("it names a kind");
    matches!(d, Drawn::Lost(t)
        if t.starts_with(head) && t.ends_with(tail) && t.len() > head.len() + tail.len())
}

/// Invariant: What an open gave that the scanner reads is handed up whole to be taken where its kind goes and is not shown: the read ends holding nothing of it, a carried note is told to go, and the read names what it was as not taken only once the parent answers that it has no place for it.
/// Regression: A share, a description or a key a code held is dropped with "not taken here" (main's `kef_road_after_seed` handed it to its scanner), kept in the read, or drawn.
/// Owner: app
#[test]
fn what_the_scanner_reads_is_handed_up_never_shown() {
    let lost = Drawn::Lost(
        faraday_text::Text::fill(
            faraday_strings::EN.krux_handed,
            &[faraday_strings::EN.read_private_key],
        )
        .to_string(),
    );
    let v = view();
    let mut k = on_a_read(&v);
    let (_, answer) = opening(&mut k, &v);
    let fx = give(&mut k, &v, answer(opened(WIF.as_bytes())));
    assert!(matches!(
        fx.outs.as_slice(),
        [Out::Forget, Out::Contents(code)] if code.expose() == WIF.as_bytes()
    ));
    assert!(k.read().is_none() && !k.read_pass.holds_any());
    assert!(!drawn(&k, &v).iter().any(not_taken_line));
    let _ = give(
        &mut k,
        &v,
        Own::Handed(crate::Handed::NotTaken(faraday_scan_part::Kind::Wif)),
    );
    assert!(drawn(&k, &v).contains(&lost));
}

/// Invariant: Low error correction is a switch row drawn only while version 5 is chosen, off until pressed and on after, and its press is Low.
/// Regression: The switch is drawn for version 20, which Krux writes with no such option, or it shows off after Low was pressed.
/// Owner: app
#[test]
fn low_error_correction_is_a_switch_only_for_version_5() {
    let strings = &faraday_strings::EN;
    let v = view();
    let mut k = on_make(&v);
    let switches = |k: &Krux| {
        drawn(k, &v)
            .into_iter()
            .filter(|d| matches!(d, Drawn::Switch(..)))
            .collect::<Vec<_>>()
    };
    assert_eq!(k.options.version, 20);
    assert!(switches(&k).is_empty());
    let _ = press(&mut k, &v, Press::Version(5));
    let low = strings.kef_opt_low.to_string();
    assert_eq!(switches(&k), [Drawn::Switch(low.clone(), true, false)]);
    let p = button_press(&k, &v, strings.kef_opt_low);
    assert!(p == Press::Low);
    let _ = press(&mut k, &v, p);
    assert_eq!(switches(&k), [Drawn::Switch(low, true, true)]);
}

fn on_make(v: &TestView) -> Krux {
    let mut k = Krux::new();
    k.at = Step::Contents;
    fill(&mut k, v, Slot::Text, "a text");
    k.at = Step::Make;
    for msg in [
        PassMsg::Fill(SecretText::of("one")),
        PassMsg::FillAgain(SecretText::of("one")),
    ] {
        let _ = give(&mut k, v, Own::Pass(Slot::Make, msg));
    }
    k
}

/// Invariant: Make the code draws one set of bytes for the IV, the id and the count's number, then sends the seal with the passphrase and the text, and the code sealed opens the Code step with its picture.
/// Regression: Make the code sends nothing, seals with an IV or id that were not drawn, or never reaches the code.
/// Owner: app
#[test]
fn make_draws_then_seals_and_draws_the_code() {
    let strings = &faraday_strings::EN;
    let v = view();
    let mut k = on_make(&v);
    let (change, answer) = asked(forward(&mut k, &v));
    let Change::Draw(draw) = change else {
        panic!("a draw")
    };
    assert_eq!(draw.n, 12 + 8 + 4);
    let drawn_bytes: Vec<u8> = (1..=24).collect();
    let fx = give(&mut k, &v, answer(Done::Draw(Ok(Bytes::new(drawn_bytes)))));
    let (change, sealed) = asked(fx);
    let Change::SealKef(seal) = change else {
        panic!("a seal")
    };
    assert_eq!(seal.passphrase.as_str(), "one");
    assert_eq!((seal.version, seal.count), (20, 100_000));
    assert_eq!(seal.iv, (1..=12).collect::<Vec<u8>>());
    assert!(
        matches!(&seal.id, faraday_kernel::session::KefId::Bytes(b) if *b == (13..=20).collect::<Vec<u8>>())
    );
    assert!(
        matches!(&seal.from, faraday_kernel::session::SealFrom::Plaintext(t) if t.expose().as_slice() == b"a text")
    );
    let _ = give(&mut k, &v, sealed(Done::SealKef(Ok(unhex(CODE_20)))));
    assert_eq!(k.at, Step::Code);
    let card = drawn(&k, &v);
    assert!(card.contains(&Drawn::Code));
    let line = faraday_text::Text::fill(
        strings.kef_code_label_version,
        &[
            &faraday_text::Text::num(20),
            &faraday_text::Text::num(10_000),
        ],
    );
    assert!(card.contains(&Drawn::Heading(line.as_str().to_string())));
    k.at_lock();
    assert!(k.made.as_ref().is_none_or(|m| m.picture().is_none()));
}

/// Invariant: Make the code is refused with a stick in the way, a passphrase typed once or wrongly or one Faraday does not write, and says when no fresh bytes came or the seal refused; an answer of an older make, or after a Cancel, is dropped.
/// Regression: A code is made past a refusal, or a refusal reads as nothing, or an old seal lands on a newer step.
/// Owner: app
#[test]
fn make_is_refused_as_main_refused_and_a_late_seal_is_dropped() {
    let strings = &faraday_strings::EN;
    let v = view();
    let mut k = on_make(&v);
    let stuck = view().with_stick_attached();
    assert!(matches!(
        refused_at(&k, &stuck.ctx().view),
        Some(Refusal::Stick)
    ));
    let mut bare = Krux::new();
    bare.at = Step::Make;
    assert!(matches!(
        refused_at(&bare, &v.ctx().view),
        Some(Refusal::Passphrase)
    ));
    let mut odd = on_make(&v);
    for msg in [
        PassMsg::Fill(SecretText::of("a\u{0}b")),
        PassMsg::FillAgain(SecretText::of("a\u{0}b")),
    ] {
        let _ = give(&mut odd, &v, Own::Pass(Slot::Make, msg));
    }
    assert!(matches!(
        refused_at(&odd, &v.ctx().view),
        Some(Refusal::Passphrase)
    ));
    let (_, answer) = asked(forward(&mut k, &v));
    let _ = give(&mut k, &v, answer(Done::Draw(Err(NoRandomness::System))));
    assert!(drawn(&k, &v).contains(&Drawn::Lost(strings.kef_form_need_random.to_string())));
    let (_, answer) = asked(forward(&mut k, &v));
    let fx = give(&mut k, &v, answer(Done::Draw(Ok(Bytes::new(vec![7; 24])))));
    let (_, sealed) = asked(fx);
    let refusal = faraday_keys::kef::SealError::Duplicate { instead: 20 };
    let _ = give(
        &mut k,
        &v,
        sealed(Done::SealKef(Err(SealFailure::Sealing(refusal)))),
    );
    let said = faraday_text::Text::fill(
        strings.kef_refuse_duplicate,
        &[&faraday_text::Text::num(20)],
    );
    assert!(drawn(&k, &v).contains(&Drawn::Lost(said.as_str().to_string())));
    // A seal that is cancelled, and one that a lock comes before, is not taken.
    let (_, answer) = asked(forward(&mut k, &v));
    let fx = give(&mut k, &v, answer(Done::Draw(Ok(Bytes::new(vec![7; 24])))));
    let (_, cancelled) = asked(fx);
    let (stop, _) = asked(press(&mut k, &v, Press::CancelMake));
    assert!(matches!(
        stop,
        Change::StopKef(faraday_kernel::session::StopKef(
            faraday_kernel::session::KefJob::Seal
        ))
    ));
    let _ = give(&mut k, &v, cancelled(Done::SealKef(Ok(unhex(CODE_20)))));
    assert!(k.made.is_none() && k.at == Step::Make);
    let (_, answer) = asked(forward(&mut k, &v));
    let fx = give(&mut k, &v, answer(Done::Draw(Ok(Bytes::new(vec![7; 24])))));
    let (_, late) = asked(fx);
    k.at_lock();
    let _ = give(&mut k, &v, late(Done::SealKef(Ok(unhex(CODE_20)))));
    assert!(k.made.is_none() && k.at != Step::Code);
}

/// Invariant: While the bytes are drawn or the seal runs the flow is running: Back and the steps are refused, the passphrase, the text and the options do not change, the card offers only Cancel; a page left keeps the seal running and its code is on the Code step when the page is shown again; the passphrase is checked again when the draw answers.
/// Regression: A seal answers a Code step for text or options changed after Make was pressed, or a passphrase typed once is sealed, or a page left stopped the seal so the person coming back found nothing made.
/// Owner: app
#[test]
fn a_running_draw_or_seal_holds_the_text_and_options_and_can_be_stopped() {
    let strings = &faraday_strings::EN;
    let v = view();
    let mut k = on_make(&v);
    let (_, answer) = asked(forward(&mut k, &v));
    assert!(k.running());
    let labels: Vec<_> = drawn(&k, &v)
        .into_iter()
        .filter_map(|d| match d {
            Drawn::Button(l, _, _) => Some(l),
            _ => None,
        })
        .collect();
    assert_eq!(labels, [strings.kef_cancel]);
    let fx = give(&mut k, &v, answer(Done::Draw(Ok(Bytes::new(vec![7; 24])))));
    let (_, sealed) = asked(fx);
    assert!(k.running());
    assert!(!StepFlow::open(&mut k, Step::Contents));
    let _ = press(&mut k, &v, Press::Version(5));
    let _ = give(
        &mut k,
        &v,
        Own::Pass(Slot::Make, PassMsg::Fill(SecretText::of("x"))),
    );
    assert_eq!(k.options.version, 20);
    assert_eq!(k.make_pass.secret().as_str(), "one");
    let _ = give(&mut k, &v, sealed(Done::SealKef(Ok(unhex(CODE_20)))));
    assert_eq!(k.at, Step::Code);
    // Left while a seal runs: no stop is sent, and the seal's answer lands for the page shown
    // again (A13: what the flow was given is kept until a lock).
    let mut k = on_make(&v);
    let (_, answer) = asked(forward(&mut k, &v));
    let fx = give(&mut k, &v, answer(Done::Draw(Ok(Bytes::new(vec![7; 24])))));
    let (_, sealed) = asked(fx);
    let left = seen(faraday_app_test::left(&mut k, &v.ctx()));
    assert!(left.changes.is_empty(), "a leave sends no stop");
    let _ = give(&mut k, &v, sealed(Done::SealKef(Ok(unhex(CODE_20)))));
    assert_eq!(k.at, Step::Code);
    assert_eq!(k.make_pass.secret().as_str(), "one");
    // The passphrase changed before the draw answered is not sealed.
    let mut k = on_make(&v);
    let (_, answer) = asked(forward(&mut k, &v));
    let _ = faraday_pass_field::update(
        k.pass_mut(Slot::Make),
        PassMsg::FillFirst(SecretText::of("onex")),
        &v.ctx(),
    );
    let fx = give(&mut k, &v, answer(Done::Draw(Ok(Bytes::new(vec![7; 24])))));
    assert!(fx.changes.is_empty(), "changes");
    assert!(!k.running(), "running");
    assert!(drawn(&k, &v).contains(&Drawn::Lost(strings.kef_refuse_passphrase.to_string())));
}

/// Invariant: Scan a Krux code asks the scanner for a Krux code, and the text scanned opens a read when it is one and says it is not when it is not.
/// Regression: Scan asks for another kind, or a scanned code that is no Krux code opens a read.
/// Owner: app
#[test]
fn scan_a_krux_code_asks_for_one_and_takes_the_answer() {
    let strings = &faraday_strings::EN;
    let v = view();
    let mut k = Krux::new();
    let scan = button_press(&k, &v, strings.kef_read_scan);
    let fx = press(&mut k, &v, scan);
    assert!(matches!(
        fx.outs.as_slice(),
        [Out::Scan(faraday_kernel::ScanFor::Krux)]
    ));
    let _ = give(&mut k, &v, Own::Scanned(SecretText::of("not a code")));
    assert!(k.read().is_none() && k.not_code);
    let text = faraday_codec::kef::base43_encode(&unhex(CODE_20));
    let _ = give(&mut k, &v, Own::Scanned(SecretText::of(&text)));
    assert!(k.read().is_some() && !k.not_code);
}

/// A view that holds the first test seed (24 English words) as a loaded key.
fn with_a_key() -> TestView {
    view()
        .with_key(faraday_app_test::test_seeds()[0])
        .with_held_key()
}

/// The rows of the step's pick, as the fill builds them: each row's head, its line, and the
/// press it takes (none for a row the pick refuses).
fn picked(k: &Krux, v: &TestView) -> Vec<(String, String, Option<Press>)> {
    use faraday_organisms::Offered;
    use faraday_present::FlowPress;
    v.showing(|view, show| {
        faraday_present::pick_of(k, StepFlow::at(k), view, show).map_or_else(Vec::new, |pick| {
            pick.groups()
                .iter()
                .flat_map(|g| g.rows())
                .map(|r| {
                    let press = match r.offered() {
                        Offered::Yes(FlowPress::Own(p)) => Some(p.clone()),
                        _ => None,
                    };
                    (
                        r.head().as_str().to_string(),
                        r.line().as_str().to_string(),
                        press,
                    )
                })
                .collect()
        })
    })
}

/// The press of the key's row on the Contents pick.
fn key_button(k: &Krux, v: &TestView) -> Press {
    picked(k, v)
        .into_iter()
        .find_map(|(l, _, p)| l.ends_with(faraday_strings::EN.kef_tool_key).then_some(p)?)
        .expect("a pressable key")
}

/// The press of the row of the key named `name` on the Contents pick.
fn named_key_button(k: &Krux, v: &TestView, name: &str) -> Press {
    picked(k, v)
        .into_iter()
        .find_map(|(l, _, p)| {
            (l.ends_with(faraday_strings::EN.kef_tool_key) && l.contains(name)).then_some(p)?
        })
        .expect("a pressable key of that name")
}

/// What the Code card draws for the code of the key `pick` presses, sealed without a fault.
fn code_card_of_key(v: &TestView, pick: impl Fn(&Krux, &TestView) -> Press) -> Vec<Drawn> {
    drawn(&at_code_of_key(v, pick), v)
}

/// The flow on the Code step of the code of the key `pick` presses, sealed without a fault.
fn at_code_of_key(v: &TestView, pick: impl Fn(&Krux, &TestView) -> Press) -> Krux {
    let mut k = Krux::new();
    k.at = Step::Contents;
    let chosen = pick(&k, v);
    let _ = press(&mut k, v, chosen);
    assert!(StepFlow::forward(&mut k, &v.ctx()).is_ok());
    for msg in [
        PassMsg::Fill(SecretText::of("one")),
        PassMsg::FillAgain(SecretText::of("one")),
    ] {
        let _ = give(&mut k, v, Own::Pass(Slot::Make, msg));
    }
    let (change, answer) = asked(forward(&mut k, v));
    assert!(matches!(change, Change::Draw(_)));
    let fx = give(
        &mut k,
        v,
        answer(Done::Draw(Ok(Bytes::new((1..=16).collect())))),
    );
    let (change, sealed) = asked(fx);
    assert!(matches!(change, Change::SealKef(_)));
    let _ = give(&mut k, v, sealed(Done::SealKef(Ok(unhex(CODE_20)))));
    assert_eq!(k.at, Step::Code);
    k
}

/// Invariant: The Code card of a key with no passphrase draws no line saying the code leaves the passphrase out, as the code holds all that key is.
/// Regression: The words-only line is drawn for every key, so a key with no passphrase is told of one it does not have.
/// Owner: app
#[test]
fn a_key_without_a_passphrase_has_no_words_only_line_on_the_code_card() {
    let card = code_card_of_key(&with_a_key(), key_button);
    assert!(card.contains(&Drawn::Code));
    assert!(!card.contains(&Drawn::Heading(
        faraday_strings::EN.kef_tool_words_only.to_string()
    )));
}

/// Invariant: The Code card of a key that has a passphrase says the code holds the words only, not the passphrase.
/// Regression: The words-only line is never drawn, so a person who made a code of a passphrase key thinks the passphrase is in it.
/// Owner: app
#[test]
fn a_key_with_a_passphrase_says_on_the_code_card_that_the_code_holds_the_words_only() {
    let v = with_a_key()
        .with_passphrase_key(0, "a passphrase")
        .with_held_key();
    let card = code_card_of_key(&v, |k, v| named_key_button(k, v, "passphrased"));
    assert!(card.contains(&Drawn::Code));
    assert!(card.contains(&Drawn::Heading(
        faraday_strings::EN.kef_tool_words_only.to_string()
    )));
}

/// Invariant: With a loaded key picked on Contents (its closed line names the key, and no words-only line is drawn there) and Make pressed, the session is asked to seal the key itself (never its words or entropy) under the fingerprint id, after one draw that holds the IV and the count's number only; and a key the session cannot give is said as 12 or 24 English words.
/// Regression: The key's button seals typed text, sends the key's words, takes a random id, or draws bytes for an id the key's fingerprint makes.
/// Owner: app
#[test]
fn a_code_is_sealed_from_the_loaded_key_under_its_fingerprint() {
    let strings = &faraday_strings::EN;
    let v = with_a_key();
    let mut k = Krux::new();
    k.at = Step::Contents;
    let pick = key_button(&k, &v);
    let Press::Source(source @ Source::Key(id, _)) = pick.clone() else {
        panic!("the key's press names the key")
    };
    let _ = press(&mut k, &v, pick);
    assert!(!drawn(&k, &v).contains(&Drawn::Heading(strings.kef_tool_words_only.to_string())));
    let name = v.showing(|view, _| {
        view.session
            .key(id)
            .expect("held")
            .name
            .as_str()
            .to_string()
    });
    let closed = StepFlow::answer(&k, Step::Contents).expect("answered");
    let line = faraday_app_test::with_show(|show| match ShowFlow::choice(&k, &closed, show).line {
        faraday_kernel::Line::Filled(t) => t.as_str().to_string(),
        faraday_kernel::Line::Fixed(_) => panic!("filled with the key"),
    });
    assert!(line.starts_with("Words of ") && line.contains(&format!("Words of {name} · ")));
    assert!(
        picked(&k, &v)
            .iter()
            .any(|(l, _, _)| l.ends_with(strings.kef_tool_key) && l.contains(&name))
    );
    assert!(StepFlow::forward(&mut k, &v.ctx()).is_ok());
    assert_eq!(k.at, Step::Make);
    assert_eq!(k.source, source);
    for msg in [
        PassMsg::Fill(SecretText::of("one")),
        PassMsg::FillAgain(SecretText::of("one")),
    ] {
        let _ = give(&mut k, &v, Own::Pass(Slot::Make, msg));
    }
    let (change, answer) = asked(forward(&mut k, &v));
    let Change::Draw(draw) = change else {
        panic!("a draw")
    };
    assert_eq!(draw.n, 12 + 4);
    let fx = give(
        &mut k,
        &v,
        answer(Done::Draw(Ok(Bytes::new((1..=16).collect())))),
    );
    let (change, sealed) = asked(fx);
    let Change::SealKef(seal) = change else {
        panic!("a seal")
    };
    assert!(matches!(seal.from, faraday_kernel::session::SealFrom::Key(i) if i == id));
    assert!(matches!(
        seal.id,
        faraday_kernel::session::KefId::WordsFingerprint
    ));
    assert_eq!(seal.iv, (1..=12).collect::<Vec<u8>>());
    // The session has no entropy to give for the key: said, and nothing is made.
    let _ = give(
        &mut k,
        &v,
        sealed(Done::SealKef(Err(SealFailure::Refused(
            KefRefusal::NotOffered,
        )))),
    );
    assert_eq!(k.at, Step::Make);
    assert!(drawn(&k, &v).contains(&Drawn::Lost(strings.kef_not_offered.to_string())));
}

/// Invariant: A key that is not loaded is not picked: its press is refused with the 12 or 24 words refusal and the contents stay the typed text; Next with it is refused.
/// Regression: A press naming a key the session does not hold is taken and the seal is asked of a key that is gone.
/// Owner: app
#[test]
fn a_key_that_is_not_loaded_is_not_picked() {
    let v = with_a_key();
    let mut k = Krux::new();
    k.at = Step::Contents;
    let gone = Press::Source(Source::Key(faraday_kernel::KeyId::minted(99), [1, 2, 3, 4]));
    assert!(matches!(
        StepFlow::refuses(&k, &Own::from(gone.clone()), &v.ctx().view),
        Some(Refusal::NoKey)
    ));
    let _ = press(&mut k, &v, gone.clone());
    assert_eq!(k.source, Source::Typed);
    if let Press::Source(source) = gone {
        k.source = source;
    }
    assert!(matches!(
        StepFlow::forward(&mut k, &v.ctx()),
        Err(Refusal::NoKey)
    ));
}

/// Invariant: The first code read in a session asks the session for the short timed run once, and its answer puts the time the count takes on the read card ("about 4 s" for 10,000 rounds at 20 s per 50,000); a second read asks nothing.
/// Regression: The estimate is never asked, is asked on every read, or the card keeps the rounds alone (main 81674fbc6).
/// Owner: app
#[test]
fn the_read_card_gives_the_time_the_count_takes() {
    let strings = &faraday_strings::EN;
    let v = view();
    let mut k = Krux::new();
    let first = press(&mut k, &v, Press::File(code_file()));
    let (_, taken) = asked(first);
    let fx = give(
        &mut k,
        &v,
        taken(Done::TakeFile(Ok(Bytes::new(unhex(CODE_20))))),
    );
    let (change, timed) = asked(fx);
    assert!(matches!(change, Change::KefTime(_)));
    let rounds =
        faraday_text::Text::fill(strings.kef_count_only, &[&faraday_text::Text::num(10_000)]);
    assert!(drawn(&k, &v).contains(&Drawn::Heading(rounds.as_str().to_string())));
    let _ = give(&mut k, &v, timed(Done::KefTime(Some(20_000))));
    let seconds = faraday_text::Text::fill(strings.kef_seconds, &[&faraday_text::Text::num(4)]);
    let line = faraday_text::Text::fill(
        strings.kef_count_fact,
        &[&faraday_text::Text::num(10_000), &seconds],
    );
    assert!(drawn(&k, &v).contains(&Drawn::Heading(line.as_str().to_string())));
    // A second read does not ask again.
    let _ = press(&mut k, &v, Press::CancelRead);
    let (_, taken) = asked(press(&mut k, &v, Press::File(code_file())));
    let fx = give(
        &mut k,
        &v,
        taken(Done::TakeFile(Ok(Bytes::new(unhex(CODE_20))))),
    );
    assert!(fx.changes.is_empty());
}

/// A Krux flow as the runner holds it, on a read with its passphrase typed and Open pressed.
fn flow_working(v: &TestView) -> faraday_kernel::Flow<Krux> {
    use faraday_kernel::Feature;
    let ctx = v.ctx();
    let mut carried = faraday_kernel::Carried::empty();
    let (mut flow, _) = <Krux as Feature>::start(&mut carried, &ctx);
    let first = seen(<Krux as Feature>::update(
        &mut flow,
        FlowMsg::Own(Own::from(Press::File(code_file()))),
        &ctx,
    ));
    let own = answered(first, unhex(CODE_20));
    let _ = <Krux as Feature>::update(&mut flow, FlowMsg::Own(own), &ctx);
    for msg in [
        Own::Pass(
            Slot::Read,
            PassMsg::FillFirst(SecretText::of("a passphrase")),
        ),
        Own::from(Press::Open),
    ] {
        let _ = <Krux as Feature>::update(&mut flow, FlowMsg::Own(msg), &ctx);
    }
    flow
}

/// The busy line the fill draws for `flow` under `v`, as text.
fn busy_text(flow: &faraday_kernel::Flow<Krux>, v: &TestView) -> Option<String> {
    v.showing(|view, show| {
        faraday_present::fill(flow, view, show)
            .busy_line()
            .map(|b| b.line().as_str().to_string())
    })
}

/// Invariant: While an open runs, the flow's fill draws the open job's working line, and none once the job ends or while only a job the flow does not start runs.
/// Regression: Krux's working line is drawn by the card, or the fill draws none for Krux's job kinds.
/// Owner: app
#[test]
fn the_fill_draws_the_working_line_while_the_open_runs() {
    let strings = &faraday_strings::EN;
    let v = view().with_running(faraday_kernel::JobKind("session.kef_open"));
    let flow = flow_working(&v);
    assert_eq!(busy_text(&flow, &v).as_deref(), Some(strings.kef_working));
    assert_eq!(busy_text(&flow, &view()), None);
    let quiet = view().with_running(faraday_kernel::JobKind("session.kef_time"));
    assert_eq!(busy_text(&flow, &quiet), None);
}

/// Opens a read to a note (or, with bytes that are not text, to bytes) and returns the app.
fn opened_to(v: &TestView, plain: &[u8]) -> Krux {
    let mut k = on_a_read(v);
    let (_, answer) = opening(&mut k, v);
    let done = Done::OpenKef(Ok(KefOpened {
        plaintext: Bytes::new(plain.to_vec()),
        retried: false,
    }));
    let _ = give(&mut k, v, answer(done));
    k
}

/// The device check's answer to `gate`, as the keys area routes it.
fn cleared(gate: faraday_kernel::Gate) -> faraday_kernel::reveal::Answer {
    faraday_kernel::reveal::Answer::cleared(gate)
}

/// The value drawn under the note's or the bytes' label.
fn contents(k: &Krux, v: &TestView) -> Option<String> {
    let s = &faraday_strings::EN;
    drawn(k, v).into_iter().find_map(|d| match d {
        Drawn::Fact(l, value) if l == s.kef_note_title || l == s.kef_bytes_title => Some(value),
        _ => None,
    })
}

/// The drawn Show pressed: the gate it asks the device check under.
fn show(k: &mut Krux, v: &TestView) -> faraday_kernel::Gate {
    let p = button_press(k, v, faraday_strings::EN.krux_show);
    match press(k, v, p).outs.as_slice() {
        [Out::Reveal(g)] => *g,
        _ => panic!("Show asks the device check"),
    }
}

const MASK: &str = "\u{2022}\u{2022}\u{2022}\u{2022}\u{2022}\u{2022}\u{2022}\u{2022}";

/// Invariant: The note or bytes show only on the device check's answer to this page's latest own ask: an answer nobody here asked for, an earlier ask's answer, or one that comes after a lock or Left leaves them masked; the hide the Devices sheet brings keeps the ask, so its answer opens them; Left closes what showed.
/// Regression: Any cleared gate of the right number opened the eye (a reveal another feature asked for, an earlier ask's, or one answered after a lock or Left), or the Devices sheet's hide dropped the ask and I understand opened nothing.
/// Owner: app
#[test]
fn the_eye_opens_only_on_the_answer_to_its_own_ask() {
    let v = view();
    let s = &faraday_strings::EN;
    for (plain, clear) in [
        (&b"buy milk"[..], "buy milk"),
        (&[0xff, 0xfe, 0x01][..], "fffe01"),
    ] {
        // Not asked: shut.
        let mut k = opened_to(&v, plain);
        let _ = give(
            &mut k,
            &v,
            Own::Reveal(cleared(faraday_kernel::Gate::app(9))),
        );
        assert_eq!(contents(&k, &v).as_deref(), Some(MASK));
        // Asked twice: the first ask's answer opens nothing, the second's opens.
        let first = show(&mut k, &v);
        let second = show(&mut k, &v);
        let _ = give(&mut k, &v, Own::Reveal(cleared(first)));
        assert_eq!(contents(&k, &v).as_deref(), Some(MASK));
        let _ = give(&mut k, &v, Own::Reveal(cleared(second)));
        assert_eq!(contents(&k, &v).as_deref(), Some(clear));
        assert!(button_press(&k, &v, s.krux_hide) == Press::Eye);
        // A hide between the ask and the answer (the Devices sheet coming up over the page)
        // keeps the ask: the answer opens. A lock drops it: shut.
        let mut k = opened_to(&v, plain);
        let gate = show(&mut k, &v);
        let _ = StepFlow::notice(&mut k, &Notice::Hide, &v.ctx());
        assert_eq!(contents(&k, &v).as_deref(), Some(MASK));
        let _ = give(&mut k, &v, Own::Reveal(cleared(gate)));
        assert_eq!(contents(&k, &v).as_deref(), Some(clear));
        AtLock::hide(&mut k);
        assert_eq!(contents(&k, &v).as_deref(), Some(MASK));
        let gate = show(&mut k, &v);
        AtLock::at_lock(&mut k);
        let _ = give(&mut k, &v, Own::Reveal(cleared(gate)));
        // The lock closes the read itself; that it drops the ask is the kernel's reveal test.
        assert!(contents(&k, &v).is_none());
        // Asked, page left, a late answer: the note is kept and stays shut.
        let mut k = opened_to(&v, plain);
        let gate = show(&mut k, &v);
        let _ = faraday_app_test::left(&mut k, &v.ctx());
        let _ = give(&mut k, &v, Own::Reveal(cleared(gate)));
        assert_eq!(contents(&k, &v).as_deref(), Some(MASK));
        // Shown, then Left: the note kept is masked on return.
        let mut k = opened_to(&v, plain);
        let gate = show(&mut k, &v);
        let _ = give(&mut k, &v, Own::Reveal(cleared(gate)));
        assert_eq!(contents(&k, &v).as_deref(), Some(clear));
        let _ = faraday_app_test::left(&mut k, &v.ctx());
        assert_eq!(contents(&k, &v).as_deref(), Some(MASK));
    }
}

/// Invariant: A masked note is eight bullets whatever its length, so the mask says nothing of what it hides.
/// Regression: The mask drew one bullet per character and gave the note's length away.
/// Owner: app
#[test]
fn the_mask_is_eight_bullets_whatever_the_length() {
    let v = view();
    for plain in [&b"ok"[..], &b"a note far longer than eight characters"[..]] {
        let k = opened_to(&v, plain);
        assert_eq!(contents(&k, &v).as_deref(), Some(MASK));
    }
}

/// Invariant: A key typed in a Krux passphrase, from a hardware keyboard or the on-screen one, goes into that slot's box alone, and the repeat box takes the keys once it is pressed.
/// Regression: Krux's passphrase slots were moved onto the key route with no test that a key reaches them, or a key reached another slot.
/// Owner: app
#[test]
fn a_key_typed_reaches_its_passphrase_slot_alone() {
    use faraday_pass_field::{Press as PassPress, Which};
    use faraday_port::event::{Key, KeyBy, Typed};
    let v = view();
    let mut k = Krux::new();
    assert!(StepFlow::forward(&mut k, &v.ctx()).is_ok());
    fill(&mut k, &v, Slot::Text, "a text");
    assert!(StepFlow::forward(&mut k, &v.ctx()).is_ok());
    assert_eq!(k.at, Step::Make);
    let typed = |k: &mut Krux, c, by| {
        let _ = press(
            k,
            &v,
            Press::Key(
                Slot::Make,
                Typed {
                    key: Key::Char(c),
                    by,
                },
            ),
        );
    };
    typed(&mut k, 'p', KeyBy::Hardware);
    typed(&mut k, 'w', KeyBy::Screen);
    assert_eq!(k.pass(Slot::Make).secret().as_str(), "pw");
    assert_eq!(k.pass(Slot::Text).secret().as_str(), "a text");
    assert!(k.pass(Slot::Read).is_empty());
    let _ = press(
        &mut k,
        &v,
        Press::Pass(Slot::Make, PassPress::Box(Which::Again)),
    );
    assert!(k.pass(Slot::Make).differ(), "the repeat box is empty");
    typed(&mut k, 'p', KeyBy::Screen);
    typed(&mut k, 'w', KeyBy::Hardware);
    assert!(!k.pass(Slot::Make).differ(), "the repeat box took the keys");
    assert_eq!(k.pass(Slot::Make).secret().as_str(), "pw");
}

/// The Make step on typed text, drawn and sealed as `answer` says: the change the seal's answer
/// asks next (the Outbox put) and what answers it.
fn made_with(
    k: &mut Krux,
    v: &TestView,
    code: Vec<u8>,
) -> (Change, impl FnOnce(Done) -> Own + use<>) {
    let (_, answer) = asked(forward(k, v));
    let drawn_bytes: Vec<u8> = (1..=24).collect();
    let fx = give(k, v, answer(Done::Draw(Ok(Bytes::new(drawn_bytes)))));
    let (_, sealed) = asked(fx);
    let fx = give(k, v, sealed(Done::SealKef(Ok(code))));
    asked(fx)
}

/// The toast `fx` holds, as it is worded.
fn toast(v: &TestView, fx: &Seen) -> String {
    assert_eq!(fx.notes.len(), 1, "one toast");
    v.showing(|_, show| match fx.notes[0].words(show) {
        faraday_kernel::Line::Fixed(t) => t.to_owned(),
        faraday_kernel::Line::Filled(t) => t.as_str().to_owned(),
    })
}

fn placed(name: &str, n: u32) -> faraday_kernel::session::Placed {
    faraday_kernel::session::Placed {
        file: faraday_kernel::FileId::minted(n),
        name: faraday_text::Text::of(name),
    }
}

/// Invariant: A code made is put in the Outbox beside any file of its name, its picture and its `.kef` file under one stem and neither held as a secret, and the toast names the picture's placed name; a code too large for one picture goes as its file alone and the toast names the file.
/// Regression: The code is made and never saved, saved as a secret that the session refuses, saved without its picture, or the toast names a name the Outbox did not give.
/// Owner: app
#[test]
fn the_code_made_is_put_in_the_outbox_and_a_toast_names_it() {
    let v = view();
    let mut k = on_make(&v);
    let code = unhex(CODE_20);
    let (change, saved) = made_with(&mut k, &v, code.clone());
    let Change::PutOutboxPairBeside(put) = change else {
        panic!("a pair put in the Outbox")
    };
    let (png_name, _) = put.png.as_ref().expect("the picture goes too");
    assert!(png_name.as_str().starts_with("krux-v20-") && png_name.as_str().ends_with(".png"));
    assert!(put.file.0.as_str().starts_with("krux-v20-") && put.file.0.as_str().ends_with(".kef"));
    assert_eq!(put.file.1.expose().as_slice(), code.as_slice());
    assert!(
        put.admit
            == faraday_kernel::session::Admit::Public(faraday_kernel::session::PublicFile::Sealed),
        "an encrypted code is no secret file"
    );
    let fx = give(
        &mut k,
        &v,
        saved(Done::PutOutboxPairBeside(Ok(
            faraday_kernel::session::PlacedPair {
                png: Some(placed("krux-v20-3d-2.png", 1)),
                file: placed("krux-v20-3d-2.kef", 2),
            },
        ))),
    );
    assert_eq!(toast(&v, &fx), "krux-v20-3d-2.png is in the Outbox.");
    // An answer after a lock toasts nothing.
    let mut late = on_make(&v);
    let (_, saved) = made_with(&mut late, &v, code);
    late.at_lock();
    let stale = give(
        &mut late,
        &v,
        saved(Done::PutOutboxPairBeside(Ok(
            faraday_kernel::session::PlacedPair {
                png: None,
                file: placed("krux-v20-3d.kef", 5),
            },
        ))),
    );
    assert!(stale.notes.is_empty());

    // Too large for one picture: the file alone, named in the toast.
    let mut k = on_make(&v);
    let (change, saved) = made_with(&mut k, &v, vec![7u8; 1200]);
    let Change::PutOutboxPairBeside(put) = change else {
        panic!("a pair put in the Outbox")
    };
    assert!(put.png.is_none());
    let fx = give(
        &mut k,
        &v,
        saved(Done::PutOutboxPairBeside(Ok(
            faraday_kernel::session::PlacedPair {
                png: None,
                file: placed("krux-v20-.kef", 3),
            },
        ))),
    );
    assert_eq!(toast(&v, &fx), "krux-v20-.kef is in the Outbox.");
    assert!(drawn(&k, &v).contains(&Drawn::Lost(faraday_strings::EN.krux_too_big.to_string())));
}

/// A code made on typed text "a text" under "one", the Outbox's put answered, at the Code step.
fn at_code(v: &TestView) -> Krux {
    let mut k = on_make(v);
    let (_, saved) = made_with(&mut k, v, unhex(CODE_20));
    let _ = give(
        &mut k,
        v,
        saved(Done::PutOutboxPairBeside(Ok(
            faraday_kernel::session::PlacedPair {
                png: None,
                file: placed("krux-v20-3d.kef", 2),
            },
        ))),
    );
    k
}

/// Invariant: Check my code on the Code card asks the passphrase once more in one masked field, and Continue, which Enter also presses, opens the code made with it; a code that opens to what it was made from reads Checked and the field is wiped, a code that does not open or opens to something else says so and asks again, and Skip, Back, a stick and a lock wipe the field and stop the open.
/// Regression: Checked is said for a code that opened to something else, the passphrase typed again is kept after the check, or an open still running answers into a card that was closed.
/// Owner: app
#[test]
fn check_my_code_opens_the_code_made_and_compares_it() {
    let strings = &faraday_strings::EN;
    let v = view();
    let mut k = at_code(&v);
    assert_eq!(k.at, Step::Code);
    let check = button_press(&k, &v, strings.kef_check_my_code);
    let _ = press(&mut k, &v, check);
    assert!(
        drawn(&k, &v).contains(&Drawn::Pass),
        "the passphrase is asked"
    );
    // Continue with nothing typed is refused.
    assert!(matches!(
        refused_at(&k, &v.ctx().view),
        Some(Refusal::Check)
    ));
    fill(&mut k, &v, Slot::Check, "one");
    // Enter is the container's Continue: it sends the code and every form of the passphrase.
    let (change, answer) = asked(forward(&mut k, &v));
    let Change::OpenKef(open) = change else {
        panic!("an open")
    };
    assert_eq!(open.forms[0].expose().as_slice(), b"one");
    // While it opens, the container's busy line is the only working line: the card draws Cancel.
    let card = drawn(&k, &v);
    assert!(!card.contains(&Drawn::Heading(strings.kef_comparing.to_string())));
    assert!(card.contains(&Drawn::Button(strings.kef_cancel.to_string(), true, false)));
    // The code opens to something else: said, and the passphrase is asked again.
    let _ = give(&mut k, &v, answer(opened(b"not the text")));
    assert!(drawn(&k, &v).contains(&Drawn::Lost(strings.krux_check_other.to_string())));
    let (_, answer) = asked(forward(&mut k, &v));
    let _ = give(&mut k, &v, answer(Done::OpenKef(Err(Failed::Failed))));
    assert!(drawn(&k, &v).contains(&Drawn::Lost(strings.krux_check_failed.to_string())));
    // It opens to the text typed: Checked, and the field is gone.
    let (_, answer) = asked(forward(&mut k, &v));
    let _ = give(&mut k, &v, answer(opened(b"a text")));
    let card = drawn(&k, &v);
    assert!(card.contains(&Drawn::Good(strings.kef_checked.to_string())));
    assert!(!card.contains(&Drawn::Pass));
    assert!(k.check_pass.is_empty());
}

/// Invariant: Skip on Check my code closes it and stops the open it began, so its late answer is dropped; Back from the Code step, a stick arriving and a lock each wipe the passphrase typed again.
/// Regression: A passphrase typed for Check my code stays held after the person left the check, or a late open marks the code Checked.
/// Owner: app
#[test]
fn leaving_check_my_code_wipes_its_field_and_drops_its_answer() {
    let strings = &faraday_strings::EN;
    let v = view();
    let begin = |k: &mut Krux| {
        let check = button_press(k, &v, strings.kef_check_my_code);
        let _ = press(k, &v, check);
        fill(k, &v, Slot::Check, "one");
    };
    // Skip while the open runs: it is stopped, and its answer is dropped.
    let mut k = at_code(&v);
    begin(&mut k);
    let (_, answer) = asked(forward(&mut k, &v));
    let skip = button_press(&k, &v, strings.kef_cancel);
    let fx = press(&mut k, &v, skip);
    assert!(
        fx.changes.len() == 1 && k.check_pass.is_empty(),
        "the open is stopped and the field wiped"
    );
    let _ = give(&mut k, &v, answer(opened(b"a text")));
    assert!(!drawn(&k, &v).contains(&Drawn::Good(strings.kef_checked.to_string())));
    // Skip before any open.
    let mut k = at_code(&v);
    begin(&mut k);
    let skip = button_press(&k, &v, strings.krux_check_skip);
    let _ = press(&mut k, &v, skip);
    assert!(k.check_pass.is_empty());
    assert!(
        drawn(&k, &v)
            .iter()
            .any(|d| matches!(d, Drawn::Button(l, ..) if l == strings.kef_check_my_code))
    );
    // Back, a stick, a lock.
    let mut k = at_code(&v);
    begin(&mut k);
    assert!(matches!(
        StepFlow::back(&mut k),
        faraday_kernel::Back::Stepped
    ));
    assert!(k.check_pass.is_empty());
    let mut k = at_code(&v);
    begin(&mut k);
    let stuck = view().with_stick_attached();
    faraday_kernel::AtLock::stick_arrived(&mut k);
    let _ = StepFlow::notice(
        &mut k,
        &Notice::Facts(faraday_kernel::FactsChanged::Sticks),
        &stuck.ctx(),
    );
    assert!(k.check_pass.is_empty() && k.made.is_none());
    let mut k = at_code(&v);
    begin(&mut k);
    k.at_lock();
    assert!(k.check_pass.is_empty());
}

/// Invariant: The rounds are a field on Make that takes digits only (a letter typed is refused by the field and leaves it as it was): what it says is the count asked for, and an empty field or a count outside 10,000 to 500,000 is refused with the count's words; A label is a field under "A label" and is the id, public, refused when empty.
/// Regression: The rounds typed are ignored (the default is always used), a letter goes into the field, or a label is never the code's id.
/// Owner: app
#[test]
fn typed_rounds_and_a_typed_label_are_what_the_code_is_made_with() {
    let strings = &faraday_strings::EN;
    let v = view();
    let mut k = on_make(&v);
    assert!(drawn(&k, &v).contains(&Drawn::Field(strings.kef_opt_rounds.to_string())));
    let field = |k: &mut Krux, which: Field, text: &str| {
        let _ = give(
            k,
            &v,
            Own::Field(which, faraday_text_field::Msg::Fill(SecretText::of(text))),
        );
    };
    let letter = Press::Typed(
        Field::Rounds,
        faraday_port::event::Typed {
            key: faraday_port::event::Key::Char('a'),
            by: faraday_port::event::KeyBy::Hardware,
        },
    );
    let _ = press(&mut k, &v, letter);
    assert_eq!(
        field_text(&k, &v, strings.kef_opt_rounds).as_deref(),
        Some("100000")
    );
    for bad in ["9999", "500001", ""] {
        field(&mut k, Field::Rounds, bad);
        assert!(
            matches!(
                refused_at(&k, &v.ctx().view),
                Some(Refusal::Options(Problem::Count))
            ),
            "{bad:?} is no count"
        );
    }
    field(&mut k, Field::Rounds, "20000");
    // The label: chosen by its button, typed in its field, empty refused.
    let label = button_press(&k, &v, strings.kef_opt_id_label);
    let _ = press(&mut k, &v, label);
    assert!(drawn(&k, &v).contains(&Drawn::Field(strings.kef_opt_label.to_string())));
    assert!(matches!(
        refused_at(&k, &v.ctx().view),
        Some(Refusal::Options(Problem::Id))
    ));
    field(&mut k, Field::Label, "my backup");
    assert!(refused_at(&k, &v.ctx().view).is_none());
    // The label field is not there once another id is chosen, and is again, as typed, with the label.
    let random = button_press(&k, &v, strings.kef_opt_id_random8);
    let _ = press(&mut k, &v, random);
    assert!(!drawn(&k, &v).contains(&Drawn::Field(strings.kef_opt_label.to_string())));
    let label = button_press(&k, &v, strings.kef_opt_id_label);
    let _ = press(&mut k, &v, label);
    assert!(drawn(&k, &v).contains(&Drawn::Field(strings.kef_opt_label.to_string())));
    let (draw, answer) = asked(forward(&mut k, &v));
    let Change::Draw(draw) = draw else {
        panic!("a draw")
    };
    // A public id draws no id bytes: the IV and the count's number only.
    assert_eq!(draw.n, 12 + 4);
    let fx = give(
        &mut k,
        &v,
        answer(Done::Draw(Ok(Bytes::new((1..=16).collect())))),
    );
    let (change, _) = asked(fx);
    let Change::SealKef(seal) = change else {
        panic!("a seal")
    };
    assert!(
        matches!(&seal.id, faraday_kernel::session::KefId::Bytes(b) if b.as_slice() == b"my backup")
    );
    // Krux's own change keeps the count within a few percent of the asked one.
    assert!(seal.count.abs_diff(20_000) <= 20_000 / 10);
}

/// Invariant: The Rounds field shows the count Make seals with: it opens showing 100000, and after the tool is left with another count typed and opened again it shows that count, kept, and Make seals that count; the rounds, public, never count as typed text held.
/// Regression: Leaving and coming back emptied the field while the code was still sealed with another count, or the rounds were held as typed text so a stick arriving after boot raised the Lock sheet in place of its visit.
/// Owner: app
#[test]
fn the_rounds_field_shows_the_count_make_seals_after_leaving_and_coming_back() {
    let strings = &faraday_strings::EN;
    let v = view();
    let to_make = |k: &mut Krux| {
        assert!(StepFlow::forward(k, &v.ctx()).is_ok());
        fill(k, &v, Slot::Text, "a text");
        assert!(StepFlow::forward(k, &v.ctx()).is_ok());
        for msg in [
            PassMsg::Fill(SecretText::of("one")),
            PassMsg::FillAgain(SecretText::of("one")),
        ] {
            let _ = give(k, &v, Own::Pass(Slot::Make, msg));
        }
        assert_eq!(k.at, Step::Make);
    };
    let (mut k, _) = <Krux as StepFlow>::start(&mut faraday_kernel::Carried::empty(), &v.ctx());
    assert!(!k.holds().typed, "the rounds alone hold nothing typed");
    to_make(&mut k);
    assert_eq!(
        field_text(&k, &v, strings.kef_opt_rounds).as_deref(),
        Some("100000")
    );
    let _ = give(
        &mut k,
        &v,
        Own::Field(
            Field::Rounds,
            faraday_text_field::Msg::Fill(SecretText::of("20000")),
        ),
    );
    let _ = faraday_app_test::left(&mut k, &v.ctx());
    assert_eq!(k.at, Step::Make, "the tool is resumed where it was left");
    assert_eq!(
        field_text(&k, &v, strings.kef_opt_rounds).as_deref(),
        Some("20000")
    );
    let (_, answer) = asked(forward(&mut k, &v));
    let fx = give(
        &mut k,
        &v,
        answer(Done::Draw(Ok(Bytes::new((1..=24).collect())))),
    );
    let (change, _) = asked(fx);
    let Change::SealKef(seal) = change else {
        panic!("a seal")
    };
    // A random id: the count is the field's as it is.
    assert_eq!(seal.count, 20_000);
}

/// Invariant: Check my code takes the keys at once: after the Label field had them on Make, the Code card's passphrase field is the one typing goes to as soon as Check my code is pressed.
/// Regression: The Label or Rounds field kept the typing after Make, so the passphrase typed for the check went nowhere until its box was tapped.
/// Owner: app
#[test]
fn check_my_code_takes_the_keys_after_a_label_was_typed() {
    use faraday_port::event::{Key, KeyBy, Typed};
    let strings = &faraday_strings::EN;
    let v = view();
    let mut k = on_make(&v);
    let label = button_press(&k, &v, strings.kef_opt_id_label);
    let _ = press(&mut k, &v, label);
    let typed = |c| {
        Press::Typed(
            Field::Label,
            Typed {
                key: Key::Char(c),
                by: KeyBy::Hardware,
            },
        )
    };
    for c in ['m', 'y'] {
        let _ = press(&mut k, &v, typed(c));
    }
    let (_, answer) = asked(forward(&mut k, &v));
    let fx = give(
        &mut k,
        &v,
        answer(Done::Draw(Ok(Bytes::new((1..=16).collect())))),
    );
    let (_, sealed) = asked(fx);
    let _ = give(&mut k, &v, sealed(Done::SealKef(Ok(unhex(CODE_20)))));
    assert_eq!(k.at, Step::Code);
    let check = button_press(&k, &v, strings.kef_check_my_code);
    let _ = press(&mut k, &v, check);
    assert!(pass_focused(&k, &v), "the check's field takes the keys");
    let _ = press(
        &mut k,
        &v,
        Press::Key(
            Slot::Check,
            Typed {
                key: Key::Char('o'),
                by: KeyBy::Hardware,
            },
        ),
    );
    assert_eq!(k.pass(Slot::Check).secret().as_str(), "o");
}

/// Invariant: Check my code on a code made from a loaded key asks the key store to open it and compare it with that key's seed, and draws its yes or no: Checked for its own seed, the line for another seed when it opened to anything else, and the passphrase asked again.
/// Regression: The check of a key's code was decided in the feature by the length of what opened, so the code of another seed of the same length read Checked.
/// Owner: app
#[test]
fn check_my_code_of_a_key_is_answered_by_the_key_store() {
    let strings = &faraday_strings::EN;
    let v = with_a_key();
    let mut k = at_code_of_key(&v, key_button);
    let Source::Key(key, _) = k.source else {
        panic!("a key's code")
    };
    let check = button_press(&k, &v, strings.kef_check_my_code);
    let _ = press(&mut k, &v, check);
    fill(&mut k, &v, Slot::Check, "one");
    let (change, answer) = asked(forward(&mut k, &v));
    let Change::CheckKef(asked_for) = change else {
        panic!("a check inside the key store")
    };
    assert_eq!(asked_for.key, key);
    assert_eq!(asked_for.forms[0].expose().as_slice(), b"one");
    let _ = give(&mut k, &v, answer(Done::CheckKef(Ok(false))));
    assert!(drawn(&k, &v).contains(&Drawn::Lost(strings.check_made_other_seed.to_string())));
    assert!(drawn(&k, &v).contains(&Drawn::Pass));
    let (_, answer) = asked(forward(&mut k, &v));
    let _ = give(&mut k, &v, answer(Done::CheckKef(Ok(true))));
    let card = drawn(&k, &v);
    assert!(card.contains(&Drawn::Good(strings.kef_checked.to_string())));
    assert!(k.check_pass.is_empty());
}

/// Invariant: The Code card says the code's size and whether a blank template takes it, offers Copy by hand for a code that fits the largest template and swaps the picture for the copy grid, which Show the code swaps back, and for a larger code says By hand: No with the largest side and offers no button.
/// Regression: The grid is offered for a code too large for any sheet, the picture stays after Copy by hand, or the size lines are missing.
/// Owner: app
#[test]
fn copy_by_hand_swaps_the_picture_for_the_grid_and_a_large_code_has_none() {
    let strings = &faraday_strings::EN;
    let v = view();
    let mut k = at_code(&v);
    let side = k.code_side().expect("a picture");
    assert!(side <= crate::rules::BY_HAND_MAX_SIDE);
    let n = faraday_text::Text::num(side as u64);
    let size = faraday_text::Text::fill(strings.kef_opt_side, &[&n, &n]);
    let line = faraday_text::Text::fill(
        strings.krux_pair,
        &[&faraday_text::Text::of(strings.kef_opt_size), &size],
    );
    let card = drawn(&k, &v);
    assert!(card.contains(&Drawn::Heading(line.as_str().to_string())));
    assert!(card.contains(&Drawn::Code) && !card.contains(&Drawn::Grid));
    let copy = button_press(&k, &v, strings.kef_copy_by_hand);
    let _ = press(&mut k, &v, copy);
    let card = drawn(&k, &v);
    assert!(card.contains(&Drawn::Grid) && !card.contains(&Drawn::Code));
    let show = button_press(&k, &v, strings.kef_show_code);
    let _ = press(&mut k, &v, show);
    assert!(drawn(&k, &v).contains(&Drawn::Code));
    // Back to Make and a new code starts again at the picture, the mark at its first block.
    let copy = button_press(&k, &v, strings.kef_copy_by_hand);
    let _ = press(&mut k, &v, copy);
    assert!(matches!(
        StepFlow::back(&mut k),
        faraday_kernel::Back::Stepped
    ));
    assert!(!k.copying);

    // A code over the largest template: no button, and the lines say so.
    let mut k = on_make(&v);
    let _ = made_with(&mut k, &v, vec![7u8; 300]);
    let side = k.code_side().expect("a picture");
    assert!(side > crate::rules::BY_HAND_MAX_SIDE);
    let card = drawn(&k, &v);
    assert!(
        !card
            .iter()
            .any(|d| matches!(d, Drawn::Button(l, ..) if l == strings.kef_copy_by_hand))
    );
    let big = faraday_text::Text::num(crate::rules::BY_HAND_MAX_SIDE as u64);
    let largest = faraday_text::Text::fill(
        strings.krux_pair,
        &[
            &faraday_text::Text::of(strings.kef_largest),
            &faraday_text::Text::fill(strings.kef_opt_side, &[&big, &big]),
        ],
    );
    assert!(card.contains(&Drawn::Heading(largest.as_str().to_string())));
}

/// Invariant: A lock puts the Rounds field back to 100000 and Make then seals 100000 rounds, whatever count was typed before it, one the count's refusal names included; after the lock the flow holds nothing.
/// Regression: A lock left the typed count in the field, or put the field back while Make still sealed or refused the count typed before the lock, so a code is made with rounds the screen does not show.
/// Owner: app
#[test]
fn a_lock_puts_the_rounds_back_to_100000_and_make_seals_them() {
    let strings = &faraday_strings::EN;
    let v = view();
    for typed in ["20000", "9"] {
        let mut k = on_make(&v);
        let _ = give(
            &mut k,
            &v,
            Own::Field(
                Field::Rounds,
                faraday_text_field::Msg::Fill(SecretText::of(typed)),
            ),
        );
        assert_eq!(
            field_text(&k, &v, strings.kef_opt_rounds).as_deref(),
            Some(typed)
        );
        k.at_lock();
        let held = k.holds();
        assert!(!held.kept && !held.typed && !held.session, "{typed}");
        k.at = Step::Contents;
        fill(&mut k, &v, Slot::Text, "a text");
        k.at = Step::Make;
        for msg in [
            PassMsg::Fill(SecretText::of("one")),
            PassMsg::FillAgain(SecretText::of("one")),
        ] {
            let _ = give(&mut k, &v, Own::Pass(Slot::Make, msg));
        }
        assert_eq!(
            field_text(&k, &v, strings.kef_opt_rounds).as_deref(),
            Some("100000"),
            "{typed}"
        );
        assert!(refused_at(&k, &v.ctx().view).is_none(), "{typed}");
        let (_, answer) = asked(forward(&mut k, &v));
        let fx = give(
            &mut k,
            &v,
            answer(Done::Draw(Ok(Bytes::new((1..=24).collect())))),
        );
        let (change, _) = asked(fx);
        let Change::SealKef(seal) = change else {
            panic!("a seal")
        };
        assert_eq!(seal.count, 100_000, "{typed}");
    }
}

/// Invariant: Showing the opened note or bytes works nothing out: the press that asks the device check, its answer and a note of the time count no costly work, the plaintext having been opened by the job before the press.
/// Regression: The plaintext was opened or turned to text again for the answer or for each message while it showed, a costly call on the path of a press that shows a secret.
/// Owner: app
#[test]
fn showing_the_opened_note_works_nothing_out() {
    let v = view();
    let mut k = opened_to(&v, b"buy milk");
    faraday_app_test::forget_counts();
    let gate = show(&mut k, &v);
    let _ = give(&mut k, &v, Own::Reveal(cleared(gate)));
    assert_eq!(
        contents(&k, &v).as_deref(),
        Some("buy milk"),
        "the note shows"
    );
    let _ = StepFlow::notice(
        &mut k,
        &Notice::Facts(faraday_kernel::FactsChanged::Time),
        &v.ctx(),
    );
    assert_eq!(
        contents(&k, &v).as_deref(),
        Some("buy milk"),
        "it still shows"
    );
    assert_eq!(faraday_app_test::counted(), [], "nothing worked out");
}

/// Invariant: The size the Make card marks for the options chosen is the size of the picture those options make, for every version Faraday writes, with low error correction or not, an id of 8 or 16 bytes and contents of 1 to 120 bytes.
/// Regression: The size shown did not match the code made for some versions and id lengths, so a person chose a sheet the code did not fit (main 2d753ce8b).
/// Owner: app
#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "the test seals each code itself, with no seed, to measure the picture it makes"
)]
fn the_size_shown_is_the_size_of_the_code_made() {
    use crate::rules::{IdChoice, Options, side};
    let v = view();
    let cx = v.ctx();
    let mut checked = 0;
    for version in faraday_kef::WRITTEN_VERSIONS {
        for low in [false, true] {
            for id in [8usize, 16] {
                for len in [1usize, 16, 32, 49, 120] {
                    let options = Options {
                        version,
                        low,
                        count: faraday_kef::COUNT_MIN,
                        id: IdChoice::Random(id),
                    };
                    let Some(shown) = side(&options, len) else {
                        continue;
                    };
                    // No two blocks alike, which the ECB versions refuse.
                    let counted: String = (0..len / 8 + 1).map(|i| format!("{i:08}")).collect();
                    let spec = faraday_codec::kef::spec_of(version).expect("a written version");
                    let how = faraday_kef::Sealing {
                        version,
                        id: &vec![b'a'; id],
                        count: faraday_kef::COUNT_MIN,
                        iv: &vec![9; spec.iv_len()],
                    };
                    let Ok(code) = faraday_kef::seal(
                        cx.compute,
                        b"one",
                        &counted.as_bytes()[..len],
                        &how,
                        &mut |_| true,
                    ) else {
                        continue;
                    };
                    let low = low && options.low_offered();
                    let picture =
                        faraday_present::kef_code::picture(cx.compute, &code, version, low)
                            .expect("the code has a picture");
                    assert_eq!(
                        picture.size(),
                        shown,
                        "version {version}, low {low}, id {id}, text {len}"
                    );
                    checked += 1;
                }
            }
        }
    }
    assert!(checked > 20, "the sizes were checked: {checked}");
}
