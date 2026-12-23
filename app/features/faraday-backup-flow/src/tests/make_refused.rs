//! Make refused alike by its button and by Enter in the Make card's field (`main`'s
//! `flow_make_ask` and `flow_make_work`): in Practice, before the self-test has passed, and while a
//! key is being made, which a lock that stops ends.

use faraday_app_test::TestView;
use faraday_kernel::{Notice, Onward, StepFlow, View};
use faraday_port::event::{Key, KeyBy, Typed};

use crate::kind::{Kind, Step};
use crate::make::Entry;
use crate::{BackupFlow, Own, Refusal};

/// A flow of `kind` at its Make card with its vault unlocked, typing going to the name.
pub(super) fn at_make(kind: Kind) -> BackupFlow {
    let mut f = BackupFlow::new(kind);
    let (_, id) = faraday_testkit::open_vault_of(Vec::new()).expect("a vault");
    f.plan.vaults[0].salt = Some([1; 32]);
    f.live.opened = vec![([1; 32], id)];
    f.step = Step::Make;
    f.live.entry = Some(Entry::Name);
    f
}

fn enter(f: &BackupFlow, view: &View<'_>) -> Option<Refusal> {
    let typed = Typed {
        key: Key::Enter,
        by: KeyBy::Hardware,
    };
    f.refuses(&Own::EntryKey(typed), view)
}

/// Invariant: In Practice neither Make's button nor Enter in the owner's field makes a GPG key or Secure Boot keys; both are refused for Practice, the button as it is drawn too.
/// Regression: Only the button was refused: Enter made a GPG key in Practice, and left Secure Boot keys being made for ever.
/// Owner: app
#[test]
fn practice_refuses_enter_as_it_refuses_make() {
    let v = TestView::demo();
    let cx = v.ctx();
    for kind in [Kind::Gpg, Kind::SecureBoot] {
        let mut f = at_make(kind);
        assert!(matches!(enter(&f, &cx.view), Some(Refusal::Practice)));
        assert!(matches!(
            f.onward(&cx.view),
            Onward::Refused(Refusal::Practice)
        ));
        assert!(matches!(f.forward(&cx), Err(Refusal::Practice)));
        assert!(!f.live.wait.live(), "nothing is being made");
    }
}

/// Invariant: Before the self-test has passed no key is made, by Make's button or by Enter, and both say so.
/// Regression: Make drew and made private keys on a machine whose self-test had not passed.
/// Owner: app
#[test]
fn make_waits_for_the_self_test() {
    let v = TestView::device();
    let cx = v.ctx();
    let mut f = at_make(Kind::SecureBoot);
    assert!(matches!(enter(&f, &cx.view), Some(Refusal::SelfTest)));
    assert!(matches!(f.forward(&cx), Err(Refusal::SelfTest)));
    let passed = TestView::device().with_selftest_passed();
    assert!(enter(&f, &passed.ctx().view).is_none());
}

/// Invariant: A lock that stops while the key is being made ends the making: Make is refused until then, and after it can be pressed again, for a GPG key and for Secure Boot keys.
/// Regression: The lock dropped the job and its answer with it, so a GPG key's Make said Making the key until the flow was cancelled.
/// Owner: app
#[test]
fn a_lock_that_stops_lets_make_be_pressed_again() {
    let v = TestView::device()
        .with_selftest_passed()
        .with_seeded()
        .with_checked_clock(1_700_000_000);
    let cx = v.ctx();
    for kind in [Kind::Gpg, Kind::SecureBoot] {
        let mut f = at_make(kind);
        let _ = f.own(
            Own::EntryKey(Typed {
                key: Key::Char('T'),
                by: KeyBy::Hardware,
            }),
            &cx,
        );
        assert!(f.forward(&cx).is_ok(), "Make makes the key");
        assert!(matches!(f.forward(&cx), Err(Refusal::Making)));
        let _ = f.notice(&Notice::LockStopped, &cx);
        assert!(f.forward(&cx).is_ok(), "Make makes the key again");
    }
}
