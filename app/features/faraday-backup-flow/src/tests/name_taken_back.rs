//! Write: going back from a vault's taken name writes nothing more on that stick (F203).

use faraday_kernel::{Back, StepFlow};
use faraday_text::Text;

use super::stick_fixture::{BYTES, Fixture, VAULT, at_write, desk, view_with};
use crate::kind::Step;
use crate::sticks::Problem;

/// Invariant: Back from the question a vault's taken name asks writes no more of the stick's files, the stick does not count, the card stays at Write and says the vault was not written.
/// Regression: Going back left the write waiting with no way on but pulling the stick, or wrote the files after the vault.
/// Owner: app
#[test]
fn back_from_a_taken_name_writes_nothing_more() {
    let other = b"another vault the stick had";
    let mut stick = Fixture::fat("s1", "PLACE1", &[(VAULT, other.as_slice())]);
    let v = view_with(&mut stick);
    let cx = v.ctx();
    let mut f = at_write(1, BYTES, &[Some("PLACE1")]);
    if let Some(b) = f.slots[0].bound.as_mut() {
        b.listing = vec![(Text::of(VAULT), other.len() as u64)];
    }
    let mut d = desk(stick);
    d.notice(&mut f, &cx);
    assert!(matches!(f.back(), Back::Stepped));
    assert_eq!(f.shown(), Step::Write);
    assert!(f.live.writing.is_none());
    assert_eq!(f.live.problem, Some(Problem::NameTaken(Text::of(VAULT))));
    assert_eq!(d.stick.writes.len(), 1);
    assert!(f.slots[0].written.is_none());
}
