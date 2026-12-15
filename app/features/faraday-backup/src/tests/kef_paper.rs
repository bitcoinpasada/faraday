//! A seed's Krux code on Paper, by the camera listed: with none it is checked by its passphrase
//! alone; with one its drawn copy is scanned first (`docs/BACKUP-FLOW.md`, the Krux code item).
//! A code checked while it was off Paper and put on Paper with a camera listed is to check again,
//! and a scan that asks the passphrase leaves its field wiped with the eye closed.

use faraday_app_test::TestView;
use faraday_kernel::session::Done;
use faraday_kernel::{Ctx, FlowMsg};
use faraday_pass_field::{Msg as PassMsg, Press as PassPress};
use faraday_plan::Item;
use faraday_strings::EN;
use faraday_text::secret::SecretText;

use crate::board::menu::Verb;
use crate::board::{BoardPress, Chip, Thing, Zone};
use crate::tests::{Pressing, Run, drawn, held, on, press_bar, press_drawn};
use crate::tests_kef::{
    asked, button, camera, checking, code, kef, on_the_code, on_the_code_at, open_check, route,
    sealing,
};
use crate::{KefMsg, Own, Press};

const PASS: &str = "correct horse";

fn done(state: &Run) -> bool {
    state
        .inner()
        .rows()
        .iter()
        .any(|r| r.item == Item::KefCode(0) && r.done)
}

/// The code made and sealed on the open item.
fn made(state: &mut Run, cx: &Ctx<'_>) {
    let (_, answer) = sealing(state, cx);
    let _ = route(state, cx, answer(Done::SealKef(Ok(code()))));
}

/// The Continue on Check my code's passphrase, answered as the key store opens it: it is this seed.
fn checked(state: &mut Run, cx: &Ctx<'_>) {
    let (_, answer) = asked(press_drawn(state, cx, false, Pressing::continue_hit()));
    let _ = route(state, cx, answer(Done::CheckKef(Ok(true))));
}

/// Invariant: With no camera listed, a seed's Krux code on Paper is checked by its passphrase alone: Check my code is offered, no Scan my copy is, and the code checked ends the item while its drawn copy reads Not scanned.
/// Regression: A Krux code on Paper was done only once its drawn copy was scanned, whatever cameras were listed, so with no camera it was never done (main 7f0c748b6).
/// Owner: app
#[test]
fn with_no_camera_a_code_on_paper_is_done_once_checked() {
    let view = TestView::device();
    let held = held("Spending", true, 0).with_first_key();
    let cx = on(&view, &held);
    let mut state = on_the_code(&cx);
    made(&mut state, &cx);
    let (texts, hits) = drawn(&state, &cx, false);
    assert!(!hits.contains(&Pressing::Own(Press::KefScan)));
    assert!(texts.iter().any(|t| t == EN.kef_check_my_code));
    checking(&mut state, &cx, PASS);
    assert!(!done(&state));
    checked(&mut state, &cx);
    assert!(done(&state), "checked, with no camera to scan the copy");
    let (texts, _) = drawn(&state, &cx, false);
    assert!(texts.iter().any(|t| t.contains(EN.kef_not_scanned)));
}

/// Invariant: With a camera listed, a code on Paper offers Scan my copy and not Check my code; the copy scanned asks the passphrase, and the code checked then ends the item.
/// Regression: With a camera the card offered Check my code, which ended nothing until a scan, and the item read Checked over a copy not scanned (main 7f0c748b6).
/// Owner: app
#[test]
fn with_a_camera_the_copy_is_scanned_before_the_passphrase() {
    let view = TestView::device().with_cameras(vec![camera()]);
    let held = held("Spending", true, 0).with_first_key();
    let cx = on(&view, &held);
    let mut state = on_the_code(&cx);
    made(&mut state, &cx);
    let (texts, hits) = drawn(&state, &cx, false);
    assert!(!texts.iter().any(|t| t == EN.kef_check_my_code));
    assert!(!hits.contains(&Pressing::Own(Press::KefCheck)));
    let _ = button(&state, &cx, EN.kef_scan_my_copy, Press::KefScan);
    let text = faraday_codec::kef::base43_encode(&code());
    let _ = route(
        &mut state,
        &cx,
        FlowMsg::Own(Own::StringScanned(SecretText::of(&text))),
    );
    let (texts, hits) = drawn(&state, &cx, false);
    assert!(texts.iter().any(|t| t == EN.kef_check_pass));
    assert!(!hits.contains(&Pressing::Own(Press::KefScan)));
    let _ = kef(
        &mut state,
        &cx,
        KefMsg::CheckPass(PassMsg::FillFirst(SecretText::of(PASS))),
    );
    checked(&mut state, &cx);
    assert!(done(&state));
}

/// Change the plan from the open item: the code on a new stick moves onto the first place's Paper.
fn onto_paper(state: &mut Run, cx: &Ctx<'_>) {
    let _ = press_bar(state, cx, Pressing::Back);
    let _ = press_drawn(state, cx, false, Pressing::Own(Press::ChangePlan));
    for p in [
        BoardPress::Menu(Chip::Placed(Zone::NewStick(0), Thing::Kef(0))),
        BoardPress::MenuVerb(Verb::Move),
        BoardPress::MenuTo(Zone::Paper(0)),
    ] {
        let _ = press_bar(state, cx, Pressing::Own(Press::Board(Box::new(p))));
    }
    let _ = press_drawn(state, cx, false, Pressing::continue_hit());
    assert!(state.inner().kef_on_paper(0), "the code is on Paper now");
}

/// Invariant: A code checked while it was kept on a stick alone, then put on Paper by Change the plan, is to check again where a camera is listed (its drawn copy is yet to be scanned), and stays done where none is.
/// Regression: A code checked by passphrase while kept only on a stick stayed Checked once put on Paper with a camera listed, although its drawn copy was never scanned (main 8e4ad5d5a).
/// Owner: app
#[test]
fn a_code_put_on_paper_after_its_check_waits_for_its_scan_where_a_camera_is_listed() {
    for with_camera in [true, false] {
        let view = if with_camera {
            TestView::device().with_cameras(vec![camera()])
        } else {
            TestView::device()
        };
        let held = held("Spending", true, 0).with_first_key();
        let cx = on(&view, &held);
        let mut state = on_the_code_at(&cx, Zone::NewStick(0));
        made(&mut state, &cx);
        checking(&mut state, &cx, PASS);
        checked(&mut state, &cx);
        assert!(done(&state), "checked on a stick alone");
        onto_paper(&mut state, &cx);
        assert_eq!(
            done(&state),
            !with_camera,
            "with a camera the drawn copy is to scan; with none the code stays checked"
        );
    }
}

/// Invariant: A scan of the drawn copy that asks the passphrase wipes what Check my code held typed and closes its eye, as the check's own answer does.
/// Regression: The passphrase eye stayed open after a Krux check reached by a scan (main 2503d28d5).
/// Owner: app
#[test]
fn a_scan_that_asks_the_passphrase_closes_the_eye() {
    let bare = TestView::device();
    let with = TestView::device().with_cameras(vec![camera()]);
    let held = held("Spending", true, 0).with_first_key();
    let cx = on(&bare, &held);
    let mut state = on_the_code(&cx);
    made(&mut state, &cx);
    // Check my code opened with no camera, the passphrase typed and shown.
    open_check(&mut state, &cx);
    let _ = kef(
        &mut state,
        &cx,
        KefMsg::CheckPass(PassMsg::FillFirst(SecretText::of(PASS))),
    );
    let eye = Pressing::Own(Press::KefCheckPass(PassPress::Eye));
    let _ = press_drawn(&mut state, &cx, false, eye);
    let (texts, _) = drawn(&state, &cx, false);
    assert!(texts.iter().any(|t| t.contains(PASS)), "the eye shows it");
    // A camera plugged in: the drawn copy is scanned.
    let cx = on(&with, &held);
    let _ = button(&state, &cx, EN.kef_scan_my_copy, Press::KefScan);
    let text = faraday_codec::kef::base43_encode(&code());
    let _ = route(
        &mut state,
        &cx,
        FlowMsg::Own(Own::StringScanned(SecretText::of(&text))),
    );
    let (texts, _) = drawn(&state, &cx, false);
    assert!(texts.iter().any(|t| t == EN.kef_check_pass), "asked again");
    assert!(!texts.iter().any(|t| t.contains(PASS)), "nothing shown");
    assert!(!done(&state));
}
