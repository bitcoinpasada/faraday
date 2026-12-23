//! Practice's sample on the Krux code item's Scan my copy (`docs/KEF.md` §15.1).

use faraday_app_test::TestView;
use faraday_kernel::PracticeSamples;
use faraday_kernel::session::Done;
use faraday_strings::EN;

use super::{drawn, held, on};
use crate::KefMsg;
use crate::tests_kef::{camera, code, kef, on_the_code, route, sealing};

static SET: PracticeSamples = PracticeSamples {
    handouts: &[],
    public: &[],
    nodes: &[],
    signer: None,
    texts: &[],
};

/// Invariant: In Practice the scanner's sample counts the code made as its drawn copy, so its passphrase is asked next; outside Practice it does nothing.
/// Regression: Practice could not go on past Scan my copy without a code drawn on paper.
/// Owner: app
#[test]
fn practices_sample_is_the_copy_of_the_code_made() {
    for practice in [true, false] {
        let mut view = TestView::device().with_cameras(vec![camera()]);
        if practice {
            view = view.with_samples(&SET);
        }
        let held = held("Spending", true, 0).with_first_key();
        let cx = on(&view, &held);
        let mut state = on_the_code(&cx);
        let (_, answer) = sealing(&mut state, &cx);
        let _ = route(&mut state, &cx, answer(Done::SealKef(Ok(code()))));
        let _ = kef(&mut state, &cx, KefMsg::OwnCode);
        let (texts, _) = drawn(&state, &cx, false);
        assert_eq!(texts.iter().any(|t| t == EN.kef_check_pass), practice);
    }
}
