//! Copy files in, on Restore's Kind and Description cards: live only with a stick in and nothing
//! secret held, with Lock beside it where a lock is what it waits for.

use faraday_app_test::TestView;
use faraday_kernel::Holds;
use faraday_port::storage::{StickId, StickInfo, StickMake};
use faraday_testkit::test_seeds;
use faraday_text::Text;

use super::{SINGLE, drawn, press, started};
use crate::{Out, State, Step};

const COPY: &str = "Copy files in";
const LOCK: &str = "Lock";

/// `tv` with an empty stick in.
fn plugged(tv: TestView) -> TestView {
    tv.with_sticks(vec![StickInfo {
        id: StickId(Text::of("a")),
        label: Text::of("a"),
        boot: false,
        serial: None,
        files: Vec::new(),
        vaults: Vec::new(),
        make: StickMake::default(),
    }])
}

/// A device that holds the key of a seed.
fn holding() -> TestView {
    let [seed, _, _] = test_seeds();
    TestView::device().with_key(seed).with_holds(Holds {
        kept: true,
        ..Holds::NONE
    })
}

/// Restore on the Kind card, and on the Description card.
fn cards() -> [State; 2] {
    let tv = TestView::device();
    let mut described = started(&tv);
    let _ = press(&mut described, &tv, SINGLE, 0);
    assert_eq!(described.inner().at, Step::Description);
    [started(&tv), described]
}

/// Invariant: Restore's Copy files in begins a stick's visit while one is in and nothing secret is held; with a key held it takes no press and Lock beside it asks the lock; with no stick in it takes no press and no Lock is drawn.
/// Regression: Restore drew no way in from a stick, so a person who held a key was not told that a lock was what the files waited for.
/// Owner: app
#[test]
fn copy_files_in_waits_for_a_lock_while_a_key_is_held() {
    let offers =
        |flow: &State, tv: &TestView, label: &str| drawn(flow, tv).iter().any(|(l, _)| l == label);
    for mut flow in cards() {
        let free = plugged(TestView::device());
        assert!(!offers(&flow, &free, LOCK));
        let fx = press(&mut flow, &free, COPY, 0);
        assert!(matches!(fx.outs.as_slice(), [Out::Stick]));

        let held = plugged(holding());
        assert!(!offers(&flow, &held, COPY), "no press while a key is held");
        let fx = press(&mut flow, &held, LOCK, 0);
        assert!(matches!(fx.outs.as_slice(), [Out::Lock]));

        for none_in in [TestView::device(), holding()] {
            assert!(!offers(&flow, &none_in, COPY));
            assert!(!offers(&flow, &none_in, LOCK));
        }
    }
}
