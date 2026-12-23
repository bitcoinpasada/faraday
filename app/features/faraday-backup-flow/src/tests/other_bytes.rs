//! Write: only the vault's bytes as the lock sealed them go to a stick.

use super::stick_fixture::{BYTES, Fixture, VAULT, at_write, desk, view_with};
use crate::sticks::Problem;

/// Invariant: A vault's file in the Outbox that is not the file the lock sealed is not written to the stick, and the place does not count as written.
/// Regression: The write took whatever file had the vault's name, so an older or damaged vault became the backup.
/// Owner: app
#[test]
fn a_vault_file_that_is_not_the_one_sealed_is_not_written() {
    let mut stick = Fixture::fat("s1", "PLACE1", &[]);
    let v = view_with(&mut stick);
    let cx = v.ctx();
    let mut f = at_write(1, BYTES, &[Some("PLACE1")]);
    let mut d = desk(stick);
    d.outbox = vec![(VAULT, b"the vault as it was before the lock".to_vec())];
    d.notice(&mut f, &cx);
    assert_eq!(f.live.problem, Some(Problem::NotChecked));
    assert!(d.stick.writes.is_empty());
    assert!(f.slots[0].written.is_none());
}
