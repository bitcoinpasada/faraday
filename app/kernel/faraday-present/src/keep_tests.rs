//! A flow's answers to what a seed's vault record keeps stand for the whole flow.

use faraday_app_test::TestView;
use faraday_vault::records::field;

use crate::keep::KeepLeft;

/// A codex32 set of two shares.
const SET: [&str; 2] = [
    "MS12NAMEA320ZYXWVUTSRQPNMLKJHGFEDCAXRPP870HKKQRM",
    "MS12NAMECACDEFGHJKLMNPQRSTUVWXYZ023FTR2GDZMPY6PN",
];

/// Invariant: Once a flow's sheet is answered with a seed's codex32 set unticked, that seed is not asked about again in the flow, and every later save of it leaves the set out.
/// Regression: The plan's second vault asked the same question again, or saved the set the person had left out of the first.
/// Owner: app
#[test]
fn a_seed_answered_once_is_not_asked_again_and_stays_left_out() {
    let view = TestView::device().with_codex32_key(&SET);
    view.showing(|v, _| {
        let fp = v.session.keys().all().next().expect("one key").fingerprint;
        let mut left = KeepLeft::default();
        let mut asks = left.asks(v, &[fp]);
        assert_eq!(asks.len(), 1, "asked the first time");
        asks[0].keeps[0].1 = false;
        left.answered(&asks);
        assert!(left.asks(v, &[fp]).is_empty(), "not asked again");
        assert_eq!(left.left_out(fp), vec![field::KEY_CODEX32]);
    });
}
