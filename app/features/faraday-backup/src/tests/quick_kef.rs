//! Krux code on Make a copy adds the seed's code to the quick paper backup, and its card follows
//! Check my copy (`docs/BACKUP-FLOW.md` §19.2; spec 03, the Krux code item's drawn copy with no
//! camera).

use faraday_app_test::TestView;
use faraday_kernel::StepFlow;
use faraday_kernel::session::{Change, Done};
use faraday_pass_field::Msg as PassMsg;
use faraday_plan::Item;
use faraday_strings::EN;
use faraday_text::secret::SecretText;

use super::quick_support::{begun_quick, quick, typed_back, written};
use super::{Pressing, drawn, held, on, press_drawn};
use crate::tests_kef::{asked, button, code, kef, route, sealing};
use crate::{From, KefMsg, Out, Press, QuickPress, Step};

/// Invariant: Krux code on Make a copy puts the seed's code on Paper in the plan; after the match Next opens its card, which offers no Not on Paper; with no camera listed the checked code ends its item with its drawn copy read Not scanned and no Scan my copy, and only then is the backup told complete.
/// Regression: The quick paper backup had no way to add a Krux code, or its card waited for a scan no camera could make, so the backup never completed on a device with no camera.
/// Owner: app
#[test]
fn krux_code_adds_its_card_after_check_my_copy() {
    let view = TestView::device();
    let held = held("Spending", true, 0).with_first_key();
    let cx = on(&view, &held);
    let (mut state, _) = begun_quick(&cx, From::Create);
    let _ = press_drawn(&mut state, &cx, false, quick(QuickPress::Kef));
    assert!(
        state
            .inner()
            .rows()
            .iter()
            .any(|r| r.item == Item::KefCode(0))
    );
    assert!(
        !drawn(&state, &cx, false)
            .1
            .contains(&quick(QuickPress::Kef))
    );
    written(&mut state, &cx);
    let outs = typed_back(&mut state, &cx);
    assert!(!outs.iter().any(|o| matches!(o, Out::Complete(_))));
    let (texts, _) = drawn(&state, &cx, false);
    assert!(texts.iter().any(|t| t == EN.quick_next), "{texts:?}");
    let _ = press_drawn(&mut state, &cx, false, Pressing::continue_hit());
    assert_eq!(state.inner().at(), Step::Item(Item::KefCode(0)));
    let (_, answer) = sealing(&mut state, &cx);
    let _ = route(&mut state, &cx, answer(Done::SealKef(Ok(code()))));
    let check = button(&state, &cx, EN.kef_check_my_code, Press::KefCheck);
    let _ = press_drawn(&mut state, &cx, false, check);
    let _ = kef(
        &mut state,
        &cx,
        KefMsg::CheckPass(PassMsg::FillFirst(SecretText::of("correct horse"))),
    );
    let (compare, answer) = asked(press_drawn(
        &mut state,
        &cx,
        false,
        Pressing::continue_hit(),
    ));
    assert!(matches!(compare, Change::CheckKef(_)));
    let fx = route(&mut state, &cx, answer(Done::CheckKef(Ok(true))));
    assert!(
        fx.outs
            .iter()
            .any(|o| matches!(o, Out::Complete(From::Create)))
    );
    assert!(state.inner().rows().iter().all(|r| r.done));
    let (texts, hits) = drawn(&state, &cx, false);
    assert!(
        texts.iter().any(|t| t.contains(EN.kef_not_scanned)),
        "{texts:?}"
    );
    assert!(!hits.contains(&Pressing::Own(Press::KefScan)));
    assert!(!hits.contains(&Pressing::Own(Press::KefNotOnPaper)));
    let _ = press_drawn(&mut state, &cx, false, Pressing::continue_hit());
    let (texts, _) = drawn(&state, &cx, false);
    assert!(texts.iter().any(|t| t == EN.backup_done_open_wallet));
}
