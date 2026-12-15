//! Write: a written stick's time comes only from a checked clock.

use super::stick_fixture::{BYTES, Fixture, VAULT, at_write, desk};
use faraday_app_test::TestView;

/// Invariant: A stick written while the computer's clock is not checked records no time; one written with the clock checked records that time.
/// Regression: Back up's flow recorded a time for a place from an unchecked clock, and written files carried such a time (main bec2ba6f0).
/// Owner: app
#[test]
fn a_written_time_comes_only_from_a_checked_clock() {
    for (checked, want) in [(false, None), (true, Some(1_800_000_000))] {
        let mut stick = Fixture::fat("s1", "PLACE1", &[]);
        let v = TestView::device()
            .with_outbox_vault(VAULT)
            .with_sticks(vec![stick.info()]);
        let v = if checked {
            v.with_checked_clock(1_800_000_000)
        } else {
            v.with_unix_secs(1_800_000_000)
        };
        let cx = v.ctx();
        let mut f = at_write(1, BYTES, &[Some("PLACE1")]);
        let mut d = desk(stick);
        d.notice(&mut f, &cx);
        let w = f.slots[0].written.as_ref().expect("written");
        assert_eq!(w.time, want);
    }
}
