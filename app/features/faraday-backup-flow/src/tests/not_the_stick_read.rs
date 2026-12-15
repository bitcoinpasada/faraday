//! Write: a stick that does not read as the one bound at Bring in the sticks is refused.

use super::stick_fixture::{BYTES, Fixture, at_write, desk, view_with};
use crate::plan::Target;
use crate::sticks::Problem;

/// Invariant: At Write a stick whose label does not match the stick read for that place at Bring in the sticks is refused as "Not the stick read for" that place, and nothing is written to it.
/// Regression: The write took any stick put in, so a vault's copy could land on a stick the person never bound to its place.
/// Owner: app
#[test]
fn a_stick_not_read_for_the_place_is_refused() {
    let mut stick = Fixture::fat("s1", "OTHER", &[]);
    let v = view_with(&mut stick);
    let cx = v.ctx();
    let mut f = at_write(1, BYTES, &[Some("PLACE1")]);
    let mut d = desk(stick);
    d.notice(&mut f, &cx);
    let r = f.live.reading.as_ref().expect("the stick is read");
    assert_eq!(r.problem, Some(Problem::NotRead(Target::Place(0))));
    assert!(d.stick.writes.is_empty());
    assert!(f.slots[0].written.is_none());
}
