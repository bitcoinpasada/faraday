//! Write: a vault's name taken by a file nothing proves, answered with Save beside (F203).

use faraday_kernel::StepFlow;
use faraday_port::storage::OnTaken;
use faraday_text::Text;

use super::stick_fixture::{BYTES, Fixture, VAULT, at_write, desk, press, sha, view_with};
use crate::Own;

/// Invariant: A vault's write to a stick that holds another file under its name is asked with the vault's proved copies only, and the stick answers that the name is taken: nothing is replaced, the write waits for the person, and Save beside writes the vault under a free name, leaving the file as it was.
/// Regression: The backup flow could replace a stick's file that nothing proved was the vault's (main 95e9a0a40).
/// Owner: app
#[test]
fn a_taken_name_is_never_replaced_unasked() {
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
    assert_eq!(d.stick.writes, vec![(VAULT.to_string(), OnTaken::Ask)]);
    assert_eq!(d.stick.file(VAULT).as_deref(), Some(&other[..]));
    assert!(f.live.writing.as_ref().is_some_and(|w| w.taken.is_some()));
    assert!(
        !f.running(),
        "the question is the step's, not a write running"
    );
    assert!(f.slots[0].written.is_none());
    press(&mut d, &mut f, Own::SaveBeside, &cx);
    assert_eq!(d.stick.file(VAULT).as_deref(), Some(&other[..]));
    assert_eq!(d.stick.file("a-2.kdbx").as_deref(), Some(BYTES));
    let w = f.slots[0].written.as_ref().expect("written beside");
    assert_eq!(w.files, vec![(Text::of("a-2.kdbx"), sha(BYTES))]);
}
