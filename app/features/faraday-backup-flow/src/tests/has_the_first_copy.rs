//! Write: the stick that took a vault's first copy is refused for its second.

use faraday_text::Text;

use super::stick_fixture::{BYTES, Fixture, VAULT, at_write, desk, sha, view_with};
use crate::sticks::{Problem, Written};

/// Invariant: At Write the stick that holds the first copy of a vault (as written for another place: its label, serial and file) is refused for the vault's next copy with "This stick has the first copy", and nothing is written to it.
/// Regression: Both copies of a vault could go on one stick, so losing that stick lost every copy.
/// Owner: app
#[test]
fn the_stick_with_the_first_copy_is_refused() {
    let mut stick = Fixture::fat("s1", "PLACE1", &[(VAULT, BYTES)]);
    let v = view_with(&mut stick);
    let cx = v.ctx();
    let mut f = at_write(2, BYTES, &[Some("PLACE1"), None]);
    f.slots[0].written = Some(Written {
        stick: Text::of("s1"),
        label: Text::of("PLACE1"),
        serial: Some(7),
        time: None,
        files: vec![(Text::of(VAULT), sha(BYTES))],
    });
    let mut d = desk(stick);
    d.notice(&mut f, &cx);
    let r = f.live.reading.as_ref().expect("the stick is read");
    assert_eq!(r.slot, 1);
    assert_eq!(r.problem, Some(Problem::HasFirst));
    assert!(d.stick.writes.is_empty());
}
