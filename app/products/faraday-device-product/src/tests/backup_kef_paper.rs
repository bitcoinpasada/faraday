//! Back up's Krux code item with the code on Paper, run whole by the presses the product draws
//! and the fixture's stick and camera: with no camera listed Check my code ends the item; with
//! one, Scan my copy stands where Check my code would, and pressed with a stick in it waits under
//! the Pull sheet (`docs/KEF.md` §15.1).
//!
//! Each test makes a wallet and its code by its presses, so each takes over a second.

use faraday_backup::Press as B;
use faraday_backup::board::{BoardPress, Chip, Ready, Thing, Verb, Zone};
use faraday_fixture_adapters::Scripted;
use faraday_pass_field::{Press as PassPress, Which};
use faraday_plan::Item;
use faraday_port::event::Input;
use faraday_present::FlowPress;
use faraday_strings::EN;

use super::{Kit, ORDINARY, Run, back_up, back_up_continue, back_ups_plan_on, has};
use crate::{AppPress, Press};

/// The passphrase the code is made under.
const PASS: &str = "correct horse";

/// A press of Back up's own.
pub(super) fn own(p: B) -> Press {
    back_up(FlowPress::Own(p))
}

/// A press of Back up's plan board.
pub(super) fn board(p: BoardPress) -> Press {
    own(B::Board(Box::new(p)))
}

/// Presses `p`, scrolled to where the screen draws it.
pub(super) fn press(run: &mut Run, p: &Press) {
    run.scroll_to(p);
    run.touch(p);
    run.rest();
}

/// How many lines read Done.
fn dones(run: &Run) -> usize {
    run.texts().iter().filter(|t| *t == EN.backup_done).count()
}

/// The stick put in, or pulled; the Lock sheet a stick put in over a secret raises is put away.
pub(super) fn plug(run: &mut Run, put_in: bool) {
    let stick = faraday_port::storage::StickId(faraday_text::Text::of("stick"));
    run.fixtures.input(&[Scripted::Stick(stick, put_in)]);
    run.settle();
    run.rest();
    let away = Press::App(AppPress::Device(faraday_device::Press::Power(
        faraday_power::Press::Away,
    )));
    if put_in && has(run, &away) {
        run.touch(&away);
        run.rest();
    }
}

/// The Pull sheet's head is drawn.
pub(super) fn pull_sheet(run: &Run) -> bool {
    let head = faraday_text::Text::fill(
        EN.pull_medium_to_reason,
        &[EN.medium_stick_inline, EN.pull_default_reason],
    );
    run.texts().join(" ").contains(head.as_str())
}

/// The passphrase typed twice and Make the code pressed, on the Krux code item; the code is made.
pub(super) fn make_the_code(run: &mut Run) {
    press(run, &own(B::KefPass(PassPress::Box(Which::First))));
    run.typed(PASS);
    press(run, &own(B::KefPass(PassPress::Box(Which::Again))));
    run.typed(PASS);
    // The IV is drawn from the machine's randomness.
    run.fixtures.randomness([7; 32]);
    press(run, &back_up_continue());
    // The code is sealed by the key store's worker, then put in the Outbox.
    let made = |run: &Run| has(run, &own(B::KefCheck)) || has(run, &own(B::KefScan));
    for _ in 0..40 {
        if made(run) {
            break;
        }
        run.settle();
        run.rest();
    }
    assert!(made(run), "the code is made: {:?}", run.texts());
}

/// Check my code pressed, and the passphrase the code was made under typed.
pub(super) fn check_the_code(run: &mut Run) {
    press(run, &own(B::KefCheck));
    press(run, &own(B::KefCheckPass(PassPress::Box(Which::First))));
    run.typed(PASS);
    press(run, &back_up_continue());
}

/// A new wallet made by presses on `run` and its Back up's plan made the standard way with seed
/// 0's Krux code on Paper too; the checklist walked by its presses (the templates printed, the
/// words typed back) to the Krux code item. Returns the lines reading Done (Your
/// choices' rows beside the item) as the item opened.
fn at_the_passphrase(run: Run) -> (Run, usize) {
    let mut run = back_ups_plan_on(run);
    for p in [
        BoardPress::Plan(Ready::PaperOnly),
        BoardPress::Customize,
        BoardPress::Menu(Chip::List(Thing::Seed(0))),
        BoardPress::MenuVerb(Verb::Kef),
        BoardPress::MenuTo(Zone::Paper(0)),
    ] {
        press(&mut run, &board(p));
    }
    press(&mut run, &back_up_continue());
    // The templates printed, and the seed's words typed back on Check my copy.
    press(&mut run, &own(B::Open(Item::Templates)));
    press(&mut run, &back_up_continue());
    press(&mut run, &back_up_continue());
    run.typed(ORDINARY);
    run.rest();
    let first = own(B::KefPass(PassPress::Box(Which::First)));
    let open = own(B::Open(Item::KefCode(0)));
    for _ in 0..4 {
        if has(&run, &first) {
            break;
        }
        if has(&run, &open) {
            press(&mut run, &open);
        } else {
            press(&mut run, &back_up_continue());
        }
    }
    assert!(has(&run, &first), "the Krux code item: {:?}", run.texts());
    let before = dones(&run);
    assert!(
        before > 0,
        "Your choices reads the items done: {:?}",
        run.texts()
    );
    (run, before)
}

/// [`at_the_passphrase`], the code made.
fn at_the_code_made(run: Run) -> (Run, usize) {
    let (mut run, before) = at_the_passphrase(run);
    make_the_code(&mut run);
    (run, before)
}

/// Invariant: With no camera listed, a seed's Krux code on Paper offers Check my code and no Scan my copy, and its passphrase checked ends the item: the checklist reads one more Done, the card says the drawn copy is not scanned, and a camera listed afterwards takes nothing back.
/// Regression: A Krux code on Paper was done only once its drawn copy was scanned, whatever cameras were listed, so with no camera Back up could never finish; and a code checked with no camera read Not checked once a camera was plugged in (main 7f0c748b6).
/// Owner: app
#[test]
fn with_no_camera_a_krux_code_on_paper_is_done_once_checked() {
    let (mut run, before) = at_the_code_made(Run::start_at(1366, 768, 96));
    assert!(!has(&run, &own(B::KefScan)), "no Scan my copy");
    check_the_code(&mut run);
    let texts = run.texts();
    assert!(
        texts.iter().any(|t| t == EN.kef_checked),
        "checked: {texts:?}"
    );
    assert!(
        texts.iter().any(|t| t.contains(EN.kef_not_scanned)),
        "the drawn copy is not scanned: {texts:?}"
    );
    let after = dones(&run);
    assert!(after > before, "the item is done: {before} then {after}");
    run.fixtures.camera(&["Camera"]);
    run.settle();
    run.rest();
    assert_eq!(dones(&run), after, "a camera listed later undoes nothing");
}

/// Invariant: With a camera listed, a seed's Krux code on Paper offers Scan my copy and not Check my code; Scan my copy pressed with a stick in opens the Pull sheet with the camera off, and the camera comes on once the stick is pulled.
/// Regression: Back up's Krux Scan my copy did not wait for the stick to be out, as every other scanner did (main 9eabb721a).
/// Owner: app
#[test]
fn with_a_camera_scan_my_copy_waits_for_the_stick_to_be_out() {
    let kit = Kit::with_an_empty_stick();
    let mut run = Run::start_kit(&kit.0, 1366, 768, 96);
    plug(&mut run, false);
    run.fixtures.camera(&["Camera"]);
    run.settle();
    let (mut run, _) = at_the_code_made(run);
    let scan = own(B::KefScan);
    assert!(has(&run, &scan), "Scan my copy: {:?}", run.texts());
    assert!(!has(&run, &own(B::KefCheck)), "no Check my code");
    plug(&mut run, true);
    if !has(&run, &scan) {
        run.input(Input::Back);
        run.rest();
    }
    press(&mut run, &scan);
    let head = faraday_text::Text::fill(
        EN.pull_medium_to_reason,
        &[EN.medium_stick_inline, EN.pull_default_reason],
    );
    assert!(
        run.texts().join(" ").contains(head.as_str()),
        "the Pull sheet: {:?}",
        run.texts()
    );
    assert!(!run.fixtures.camera_running(), "the camera stays off");
    plug(&mut run, false);
    assert!(
        run.fixtures.camera_running(),
        "the camera is on once the stick is out: {:?}",
        run.texts()
    );
}

/// Invariant: Make the code on a seed's Krux code item, and Check my code's Check, pressed with a stick in open the Pull sheet; once the stick is out the sheet is gone, the press is made again, and the code is made and checked as with no stick.
/// Regression: With a stick in they were refused by a line at the foot, where every other press that needs the stick out asks for it by the Pull sheet (F357 point 2).
/// Owner: app
#[test]
fn the_krux_codes_make_and_check_wait_for_the_stick_to_be_out() {
    let kit = Kit::with_an_empty_stick();
    let mut run = Run::start_kit(&kit.0, 1366, 768, 96);
    plug(&mut run, false);
    let (mut run, _) = at_the_passphrase(run);
    let waits = |run: &mut Run, open: Option<B>| {
        plug(run, true);
        if let Some(open) = open {
            press(run, &own(open));
        }
        press(run, &back_up_continue());
        assert!(pull_sheet(run), "the Pull sheet: {:?}", run.texts());
        plug(run, false);
        assert!(!pull_sheet(run), "it goes with the stick");
    };
    waits(&mut run, None);
    assert!(
        run.texts().iter().any(|t| t == EN.kef_refuse_passphrase),
        "Make, made again, asks for the passphrase the stick emptied: {:?}",
        run.texts()
    );
    make_the_code(&mut run);
    waits(&mut run, Some(B::KefCheck));
    assert!(
        run.texts()
            .iter()
            .any(|t| t == EN.seed_read_type_passphrase),
        "Check, made again, asks for the passphrase: {:?}",
        run.texts()
    );
}
