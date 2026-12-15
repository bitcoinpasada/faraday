//! Write: a stick without room for its files is refused before any write.

use super::stick_fixture::{Fixture, at_write, desk, view_with};
use crate::sticks::Problem;

/// Invariant: At Write a stick whose free room is less than its files need is refused with "Not enough room: {needed} needed, {free} free", and no write is asked of it.
/// Regression: A full stick was written until the disk ran out, leaving part of the backup on it.
/// Owner: app
#[test]
fn a_full_stick_is_refused() {
    let mut stick = Fixture::full("s1", "PLACE1");
    let v = view_with(&mut stick);
    let cx = v.ctx();
    let big = vec![5u8; 64 * 1024];
    let mut f = at_write(1, &big, &[Some("PLACE1")]);
    // The stick was read for its place as it is now: its serial and its files, the filler too.
    let read = stick.info();
    if let Some(b) = f.slots[0].bound.as_mut() {
        b.serial = read.serial;
        b.listing = read.files;
    }
    let mut d = desk(stick);
    d.notice(&mut f, &cx);
    let r = f.live.reading.as_ref().expect("the stick is read");
    assert!(
        matches!(r.problem, Some(Problem::NoRoom(need, free)) if need == 64 * 1024 && free < need),
        "{:?}",
        r.problem
    );
    assert!(d.stick.writes.is_empty());
}
