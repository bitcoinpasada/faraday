//! Write: the stick's own numbered copy does not make it read as another stick.

use super::stick_fixture::{BYTES, Fixture, at_write, desk, view_with};

/// Invariant: At Write a stick bound at Bring in the sticks still reads as itself when it holds a numbered copy of a file its write puts there ("a-2.kdbx" beside "a.kdbx", from an earlier try), so it is written; a file of another stem or extension would not be taken as its own.
/// Regression: A file on a stick was taken as the flow's own by name alone (main 1cd960e95).
/// Owner: app
#[test]
fn a_numbered_copy_of_its_own_file_keeps_the_stick_bound() {
    let mut stick = Fixture::fat(
        "s1",
        "PLACE1",
        &[("a-2.kdbx", b"an earlier try".as_slice())],
    );
    let v = view_with(&mut stick);
    let cx = v.ctx();
    let mut f = at_write(1, BYTES, &[Some("PLACE1")]);
    let mut d = desk(stick);
    d.notice(&mut f, &cx);
    assert!(f.slots[0].written.is_some(), "the stick reads as bound");
    let mut other = Fixture::fat(
        "s1",
        "PLACE1",
        &[("a-2.txt", b"not the vault's".as_slice())],
    );
    let v = view_with(&mut other);
    let cx = v.ctx();
    let mut g = at_write(1, BYTES, &[Some("PLACE1")]);
    let mut d = desk(other);
    d.notice(&mut g, &cx);
    assert!(
        g.slots[0].written.is_none(),
        "another file changes the stick"
    );
}
