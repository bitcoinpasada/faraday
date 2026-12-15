//! Write: a stick that cannot be written counts nothing.

use super::stick_fixture::{BYTES, Fixture, at_write, desk, view_with};
use crate::sticks::Problem;

/// Invariant: At Write a stick that refuses the write as read-only stops the write with "Cannot be written. Use another stick"; the place does not count as written.
/// Regression: A refused write was taken as any failure, so the person was not told to use another stick.
/// Owner: app
#[test]
fn a_read_only_stick_is_refused() {
    let mut stick = Fixture::fat("s1", "PLACE1", &[]);
    stick.read_only = true;
    let v = view_with(&mut stick);
    let cx = v.ctx();
    let mut f = at_write(1, BYTES, &[Some("PLACE1")]);
    let mut d = desk(stick);
    d.notice(&mut f, &cx);
    assert_eq!(f.live.problem, Some(Problem::ReadOnly));
    assert!(f.live.writing.is_none());
    assert!(f.slots[0].written.is_none());
}
