//! Write: a boot partition is never written.

use super::stick_fixture::{BYTES, Fixture, at_write, desk, view_with};
use crate::sticks::Problem;

/// Invariant: At Write a stick whose label is a boot partition's is refused with "This is a boot partition", and nothing is asked of it.
/// Regression: The boot partition could take a backup's files, which the next update of the system would overwrite.
/// Owner: app
#[test]
fn a_boot_partition_is_refused() {
    let mut stick = Fixture::fat("s1", "FARADAYBOOT", &[]);
    let v = view_with(&mut stick);
    let cx = v.ctx();
    let mut f = at_write(1, BYTES, &[None]);
    let mut d = desk(stick);
    d.notice(&mut f, &cx);
    let r = f.live.reading.as_ref().expect("the stick is read");
    assert_eq!(r.problem, Some(Problem::Boot));
    assert!(d.stick.writes.is_empty());
}
