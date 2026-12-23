//! Leaving the quick paper backup keeps it, and Begin again opens the screen left
//! (`docs/BACKUP-FLOW.md` §19.7).

use faraday_app_test::TestView;
use faraday_strings::EN;

use super::quick_support::{begin, begun_quick, title, written};
use super::{Pressing, drawn, held, on, press_bar};
use crate::{From, Out};

/// Invariant: Back on Check my copy leaves the backup; Begin again on the wallet, from any way in, opens Check my copy with its check open and nothing begun anew, and the seed typed back then completes it.
/// Regression: Leaving the quick paper backup began it again from Make a copy, so the seed was shown once more for a copy already written.
/// Owner: app
#[test]
fn begin_again_opens_the_screen_left() {
    let view = TestView::device();
    let held = held("Spending", true, 0);
    let cx = on(&view, &held);
    let (mut state, _) = begun_quick(&cx, From::Create);
    written(&mut state, &cx);
    let _ = press_bar(&mut state, &cx, Pressing::Back);
    assert!(
        state
            .inner()
            .copy()
            .check(crate::copy::Of::Words(0))
            .is_none()
    );
    let fx = begin(&mut state, &cx, From::Wallet);
    assert!(matches!(
        fx.outs.as_slice(),
        [Out::Open(crate::Page::Backup)]
    ));
    assert_eq!(title(&state), Some(EN.quick_check_title));
    assert!(
        state
            .inner()
            .copy()
            .check(crate::copy::Of::Words(0))
            .is_some()
    );
    let (texts, _) = drawn(&state, &cx, false);
    assert!(!texts.iter().any(|t| t == EN.quick_wrote_them));
    let outs = super::quick_support::typed_back(&mut state, &cx);
    assert!(
        outs.iter()
            .any(|o| matches!(o, Out::Complete(From::Create)))
    );
}

/// Invariant: Back up this key on a key whose words were typed back and matched opens the plan, not the quick paper backup, which has nothing left to ask.
/// Regression: The short path began again from its first screen and asked for the seed to be shown and written once more.
/// Owner: app
#[test]
fn a_checked_key_takes_no_quick_backup() {
    let view = TestView::device();
    let held = held("Spending", true, 0);
    let cx = on(&view, &held);
    let (mut state, _) = begun_quick(&cx, From::Create);
    written(&mut state, &cx);
    let _ = super::quick_support::typed_back(&mut state, &cx);
    let _ = super::press_drawn(&mut state, &cx, false, Pressing::continue_hit());
    let key = cx.view.session.keys().info(0).expect("a key").fingerprint;
    let _ = begin(&mut state, &cx, From::Key(key));
    assert!(state.inner().quick().is_none());
}
