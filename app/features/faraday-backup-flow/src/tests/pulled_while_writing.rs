//! Write: a stick pulled under its write counts nothing.

use faraday_app_test::{TestView, seen};
use faraday_kernel::{FactsChanged, Notice, StepFlow};

use super::stick_fixture::{BYTES, Fixture, VAULT, at_write, desk, view_with};
use crate::sticks::Problem;

/// Invariant: A stick pulled while its files are being written stops the write: "Pulled before the copy was checked. Nothing counted", and the place is not written.
/// Regression: A stick pulled mid-write left the write waiting for answers that never came, with Back and Cancel refused.
/// Owner: app
#[test]
fn a_stick_pulled_under_its_write_counts_nothing() {
    let mut stick = Fixture::fat("s1", "PLACE1", &[]);
    let v = view_with(&mut stick);
    let cx = v.ctx();
    let mut f = at_write(1, BYTES, &[Some("PLACE1")]);
    let mut d = desk(stick);
    let asked = seen(f.notice(&Notice::Facts(FactsChanged::Sticks), &cx));
    assert_eq!(asked.asks.len(), 1, "the room is asked");
    let room = faraday_app_test::answer(
        asked.asks.into_iter().next().expect("asked"),
        d.stick.answer(faraday_port::Ask::Storage(
            faraday_port::storage::StorageAsk::Space {
                stick: faraday_port::storage::StickId(faraday_text::Text::of("s1")),
            },
        )),
    );
    let faraday_kernel::FlowMsg::Own(room) = room else {
        panic!("the room is the flow's own answer");
    };
    let took = seen(f.own(room, &cx));
    assert_eq!(took.changes.len(), 1, "the vault is taken from the Outbox");
    assert!(f.running());
    let gone = TestView::device().with_outbox_vault(VAULT);
    d.notice(&mut f, &gone.ctx());
    assert_eq!(f.live.problem, Some(Problem::Pulled));
    assert!(!f.running());
    assert!(f.slots[0].written.is_none());
}
