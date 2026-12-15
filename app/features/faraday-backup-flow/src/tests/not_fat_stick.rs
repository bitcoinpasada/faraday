//! Write: a stick that is not FAT32 is refused before any write.

use super::stick_fixture::{BYTES, Fixture, at_write, desk, view_with};
use crate::sticks::Problem;

/// Invariant: At Write a stick whose partition is not FAT32 is refused with "Not a FAT32 stick", and no write is asked of it.
/// Regression: The write was asked of a stick the disk process could not open, and its failure read as a copy that did not check.
/// Owner: app
#[test]
fn a_stick_not_fat32_is_refused() {
    let mut stick = Fixture::not_fat("s1", "PLACE1");
    let v = view_with(&mut stick);
    let cx = v.ctx();
    let mut f = at_write(1, BYTES, &[Some("PLACE1")]);
    let mut d = desk(stick);
    d.notice(&mut f, &cx);
    let r = f.live.reading.as_ref().expect("the stick is read");
    assert_eq!(r.problem, Some(Problem::NotFat));
    assert!(d.stick.writes.is_empty());
}
