//! What the Check page draws and what a press on a tile or in the backup menu does.

use faraday_app_test::{TestView, hits_of, seen, with_show};
use faraday_forms::Form;
use faraday_kernel::session::FileKind;
use faraday_kernel::{AtLock, Carried, Ctx, Feature, ScanFor, Tool};
use faraday_text::secret::SecretText;
use faraday_ways_in as ways;

use crate::{Backup, Body, Checks, Msg, Out, Over, Page, Press, Refusal, State, body, over};

fn started(cx: &Ctx<'_>) -> State {
    Checks::start(&mut Carried::empty(), cx).0
}

/// Every press the Check page draws.
fn drawn(state: &State, cx: &Ctx<'_>) -> Vec<Press> {
    with_show(|show| {
        let model = body(state, Page::Check, &cx.view, show);
        hits_of((1000, 30000), |ui| {
            <Body<'_> as faraday_present::Drawn<Press>>::draw(&model, ui);
        })
        .into_iter()
        .map(|hit| hit.press)
        .collect()
    })
}

/// Every press the backup menu draws; empty while it is shut.
/// The backup menu's forms shown first, and those under Other forms, in `main`'s order.
const UP_FRONT: [Backup; 2] = [Backup::SeedQr, Backup::Codex32];
const OTHER: [Backup; 3] = [Backup::Slip39, Backup::Xor, Backup::Krux];
const OTHER_FORMS: Press = Press::Ways(ways::Press::OtherForms);

/// The press of a form of the backup menu.
fn way(form: Backup) -> Press {
    Press::Ways(match form {
        Backup::SeedQr => ways::Press::SeedQr,
        Backup::Codex32 => ways::Press::Form(Form::Codex32.code()),
        Backup::Slip39 => ways::Press::Form(Form::Slip39.code()),
        Backup::Xor => ways::Press::Form(Form::Xor.code()),
        Backup::Krux => ways::Press::Form(Form::Krux.code()),
    })
}

fn menu_drawn(state: &State, cx: &Ctx<'_>) -> Vec<Press> {
    with_show(|show| {
        let sheets = over(state, &cx.view, show);
        let mut all = Vec::new();
        for (_, sheet) in &sheets {
            all.extend(
                hits_of((1000, 30000), |ui| {
                    <Over<'_> as faraday_present::Drawn<Press>>::draw(sheet, ui);
                })
                .into_iter()
                .map(|hit| hit.press),
            );
        }
        all
    })
}

fn send(state: &mut State, cx: &Ctx<'_>, press: Press) -> Vec<Out> {
    seen(Checks::update(state, Msg::from(press), cx)).outs
}

/// Invariant: The Check page draws a tile for each row whose tool is built and for no other, and each opens the tool it names.
/// Regression: A row of a tool that is not built drew a tile that opened nothing, or a built row was left out.
/// Owner: app
#[test]
fn only_the_rows_of_built_tools_are_drawn_and_each_opens_its_tool() {
    let view = TestView::device().with_inbox_file("hello.txt", FileKind::Message);
    let cx = view.ctx();
    let mut state = started(&cx);
    let presses = drawn(&state, &cx);
    for tool in [
        Tool::Decode,
        Tool::SignerCheck,
        Tool::NonceCheck,
        Tool::NewKey,
        Tool::CheckMessage,
        Tool::Bip85,
        Tool::ConvertXpub,
        Tool::CheckAddress,
    ] {
        assert!(presses.contains(&Press::Check(tool)));
        assert!(matches!(
            send(&mut state, &cx, Press::Check(tool)).as_slice(),
            [Out::Go(t)] if *t == tool
        ));
    }
    assert!(presses.contains(&Press::Backup));
    // The seed checks begin their flow, which opens its page.
    for (tool, page) in [
        (Tool::SeedCheck, Page::SeedCheck),
        (Tool::MultisigCheck, Page::MultisigCheck),
    ] {
        assert!(presses.contains(&Press::Check(tool)));
        let fx = seen(Checks::update(
            &mut state,
            Msg::from(Press::Check(tool)),
            &cx,
        ));
        assert!(fx.outs.is_empty());
        let mut outs = Vec::new();
        for then in fx.thens {
            outs.extend(seen(Checks::update(&mut state, then, &cx)).outs);
        }
        assert!(matches!(outs.as_slice(), [Out::Open(p)] if *p == page));
    }
}

/// Invariant: Check a signed message with no message file and no sample is refused with the line that says to copy one, and opens once a message file is held.
/// Regression: The tile opened Check a signed message with nothing to check.
/// Owner: app
#[test]
fn check_a_signed_message_needs_a_message_to_check() {
    let view = TestView::device();
    let cx = view.ctx();
    let state = started(&cx);
    let msg = Msg::from(Press::Check(Tool::CheckMessage));
    assert!(matches!(
        Checks::refuses(&state, &msg, &cx.view),
        Some(Refusal::CopySigned)
    ));
    let view = TestView::device().with_inbox_file("hello.txt", FileKind::Message);
    let cx = view.ctx();
    assert!(Checks::refuses(&state, &msg, &cx.view).is_none());
}

/// Invariant: Check a backup opens a menu of the forms read back here: SeedQR and codex32 first and SLIP-39, Seed XOR and Krux under Other forms, and nothing else; with no form first wired, the other forms are the menu's rows with no Other forms above them; a form closes the menu and opens Add a key on that form.
/// Regression: The menu offered Words, an xprv or a hex seed, a form's press left the menu open, or Krux code opened the Krux tool instead of Add a key on that form.
/// Owner: app
#[test]
fn the_backup_menu_offers_only_the_forms_main_lists() {
    let view = TestView::device();
    let cx = view.ctx();
    let mut state = started(&cx);
    assert!(menu_drawn(&state, &cx).is_empty());
    assert!(send(&mut state, &cx, Press::Backup).is_empty());
    let shown = menu_drawn(&state, &cx);
    for form in UP_FRONT {
        assert_eq!(shown.contains(&way(form)), form.tool().wired());
    }
    for other in [Form::Words, Form::Xprv, Form::HexSeed] {
        assert!(!shown.contains(&Press::Ways(ways::Press::Form(other.code()))));
    }
    assert!(!shown.contains(&Press::Ways(ways::Press::Scan)));
    let shown = if UP_FRONT.iter().any(|form| form.tool().wired()) {
        for form in OTHER {
            assert!(!shown.contains(&way(form)));
        }
        assert!(shown.contains(&OTHER_FORMS));
        assert!(send(&mut state, &cx, OTHER_FORMS).is_empty());
        menu_drawn(&state, &cx)
    } else {
        assert!(!shown.contains(&OTHER_FORMS));
        shown
    };
    for form in OTHER {
        assert_eq!(shown.contains(&way(form)), form.tool().wired());
    }
    assert!(shown.contains(&way(Backup::Krux)));
    let outs = send(&mut state, &cx, way(Backup::Krux));
    assert!(matches!(outs.as_slice(), [Out::AddKey(code)] if *code == Form::Krux.code()));
    assert!(menu_drawn(&state, &cx).is_empty());
}

/// Invariant: Cancel puts the menu away, Other forms opens and closes its rows, and a press of the menu that comes after it was put away does nothing.
/// Regression: A form pressed from a menu already shut opened its tool.
/// Owner: app
#[test]
fn a_late_press_of_a_shut_menu_does_nothing() {
    let view = TestView::device();
    let cx = view.ctx();
    let mut state = started(&cx);
    let _ = send(&mut state, &cx, Press::Backup);
    let _ = send(&mut state, &cx, OTHER_FORMS);
    let _ = send(&mut state, &cx, OTHER_FORMS);
    assert!(!menu_drawn(&state, &cx).contains(&way(Backup::Slip39)));
    let _ = send(&mut state, &cx, Press::Cancel);
    assert!(menu_drawn(&state, &cx).is_empty());
    assert!(send(&mut state, &cx, way(Backup::SeedQr)).is_empty());
    assert!(send(&mut state, &cx, OTHER_FORMS).is_empty());
    assert!(menu_drawn(&state, &cx).is_empty());
}

/// Invariant: Leaving the page puts the menu away, and a lock holds nothing of the page.
/// Regression: The menu was still up when the page was opened again.
/// Owner: app
#[test]
fn leaving_the_page_puts_the_menu_away() {
    let view = TestView::device();
    let cx = view.ctx();
    let mut state = started(&cx);
    let _ = send(&mut state, &cx, Press::Backup);
    let _ = Checks::notice(&mut state, &faraday_kernel::Notice::Left, &cx);
    assert!(menu_drawn(&state, &cx).is_empty());
    assert!(!state.holds().typed);
}

const ABOUT: &str =
    "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";

fn seed(msg: faraday_seed_checks::Msg) -> Msg {
    Msg::SeedChecks(msg)
}

fn begin(for_check: bool) -> Msg {
    seed(faraday_seed_checks::Msg::Own(
        faraday_seed_checks::Own::Begin {
            for_check,
            on_keys: false,
        },
    ))
}

/// A flow open, with Scan a SeedQR pressed and its ask passed up.
fn asked(view: &TestView) -> State {
    let cx = view.ctx();
    let mut state = Checks::start(&mut Carried::empty(), &cx).0;
    let _ = Checks::update(&mut state, begin(false), &cx);
    let fx = seen(Checks::update(
        &mut state,
        seed(faraday_seed_checks::Msg::Own(
            faraday_seed_checks::Own::Press(faraday_seed_checks::Press::Ways(ways::Press::Scan)),
        )),
        &cx,
    ));
    // The composite routes the ask to itself, which passes it up.
    for then in fx.thens {
        let up = seen(Checks::update(&mut state, then, &cx));
        assert!(matches!(up.outs.as_slice(), [Out::Scan(ScanFor::Key)]));
    }
    state
}

fn no_passphrase() -> Msg {
    seed(faraday_seed_checks::Msg::Own(
        faraday_seed_checks::Own::Press(faraday_seed_checks::Press::NoPass),
    ))
}

fn scanned() -> Msg {
    Msg::Scanned(SecretText::of(ABOUT))
}

/// Invariant: A message for the seed checks reaches them and what they ask comes out of the composite: Begin opens the page of its flow, My seed makes my wallet's or Check a multisig setup's.
/// Regression: The composite left the seed checks marked as not built, so a press to start them was dropped and no page opened.
/// Owner: app
#[test]
fn a_message_reaches_the_seed_checks() {
    let view = TestView::device();
    let cx = view.ctx();
    let mut state = Checks::start(&mut Carried::empty(), &cx).0;
    let fx = seen(Checks::update(&mut state, begin(false), &cx));
    assert!(matches!(fx.outs.as_slice(), [Out::Open(Page::SeedCheck)]));
    let fx = seen(Checks::update(&mut state, begin(true), &cx));
    assert!(matches!(
        fx.outs.as_slice(),
        [Out::Open(Page::MultisigCheck)]
    ));
}

/// Invariant: The seed checks' scan is asked up through the composite and its answer comes back to them once: the key is read from it, and an answer with no scan asked, or a second one, is dropped.
/// Regression: The composite carried the ask up but nothing back, or kept the ask after the answer, so a late scan opened a key nobody asked for.
/// Owner: app
#[test]
fn a_scan_answer_comes_back_once() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = Checks::start(&mut Carried::empty(), &cx).0;
    let _ = Checks::update(&mut state, begin(false), &cx);
    // No scan asked: dropped.
    let _ = Checks::update(&mut state, scanned(), &cx);
    assert!(!state.holds().kept);
    let mut state = asked(&view);
    let _ = Checks::update(&mut state, scanned(), &cx);
    assert!(state.holds().typed, "the words wait for their passphrase");
    let _ = Checks::update(&mut state, no_passphrase(), &cx);
    assert!(state.holds().kept);
    // The answer was taken: another, after the key is dropped, is dropped.
    let _ = Checks::update(
        &mut state,
        seed(faraday_seed_checks::Msg::Own(
            faraday_seed_checks::Own::Press(faraday_seed_checks::Press::AnotherSeed),
        )),
        &cx,
    );
    assert!(!state.holds().kept);
    let _ = Checks::update(&mut state, scanned(), &cx);
    assert!(!state.holds().typed);
}

/// Invariant: A lock wipes the key the seed checks hold: nothing of it is held after.
/// Regression: The composite's lock did not reach the seed checks, so a key read for a check stayed for the next person.
/// Owner: app
#[test]
fn a_lock_wipes_what_the_seed_checks_hold() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = asked(&view);
    let _ = Checks::update(&mut state, scanned(), &cx);
    assert!(state.holds().typed, "the words wait for their passphrase");
    let _ = Checks::update(&mut state, no_passphrase(), &cx);
    assert!(state.holds().kept);
    state.at_lock();
    assert!(!state.holds().kept);
}
