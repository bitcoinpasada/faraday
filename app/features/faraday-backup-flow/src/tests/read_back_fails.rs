//! Write: a vault that does not read back as written counts nothing.

use super::stick_fixture::{BYTES, Fixture, at_write, desk, view_with};
use crate::sticks::Problem;

/// Invariant: A vault written to a stick and read back with other bytes stops the write with "The copy on {stick} failed its check. Nothing was counted"; the place is not written.
/// Regression: A write the stick answered as done was counted without reading it back, so a stick that corrupts what it stores held the only copy.
/// Owner: app
#[test]
fn a_copy_that_does_not_read_back_counts_nothing() {
    let mut stick = Fixture::fat("s1", "PLACE1", &[]);
    stick.flips = true;
    let v = view_with(&mut stick);
    let cx = v.ctx();
    let mut f = at_write(1, BYTES, &[Some("PLACE1")]);
    let mut d = desk(stick);
    d.notice(&mut f, &cx);
    assert_eq!(f.live.problem, Some(Problem::NotChecked));
    assert!(f.live.writing.is_none());
    assert!(f.slots[0].written.is_none());
}
