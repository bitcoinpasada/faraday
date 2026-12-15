//! Write: two sticks in wait for one.

use faraday_app_test::TestView;

use super::stick_fixture::{BYTES, Fixture, VAULT, at_write, desk};

/// Invariant: At Write with two sticks in, neither is read and the card says "One stick at a time".
/// Regression: The first stick listed was written though the person may have meant the other.
/// Owner: app
#[test]
fn two_sticks_wait_for_one() {
    let mut a = Fixture::fat("s1", "PLACE1", &[]);
    let mut b = Fixture::fat("s2", "PLACE2", &[]);
    let v = TestView::device()
        .with_outbox_vault(VAULT)
        .with_sticks(vec![a.info(), b.info()]);
    let cx = v.ctx();
    let mut f = at_write(1, BYTES, &[Some("PLACE1")]);
    let mut d = desk(a);
    d.notice(&mut f, &cx);
    assert!(f.live.crowd);
    assert!(f.live.reading.is_none());
    assert!(d.stick.writes.is_empty());
}
