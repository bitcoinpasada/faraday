//! Write: the stick read at Bring in the sticks, put in again, is checked and written.

use faraday_app_test::TestView;
use faraday_kernel::{Onward, StepFlow};
use faraday_port::storage::OnTaken;
use faraday_text::Text;

use super::stick_fixture::{BYTES, Fixture, VAULT, at_write, desk, forward, sha, view_with};
use crate::kind::Step;

/// Invariant: At Write the stick bound to a place, put in again as it was read, is written with the vault as sealed, read back and compared; the place counts as written, the stick waits to be pulled, and once every stick is written Continue moves the flow to Done.
/// Regression: No stick read or write existed at Write: Continue was refused there for good and a made key could never be written to its sticks.
/// Owner: app
#[test]
fn the_bound_stick_is_written_and_checked() {
    let mut stick = Fixture::fat("s1", "PLACE1", &[]);
    let v = view_with(&mut stick);
    let cx = v.ctx();
    let mut f = at_write(1, BYTES, &[Some("PLACE1")]);
    let mut d = desk(stick);
    d.notice(&mut f, &cx);
    let w = f.slots[0].written.as_ref().expect("the place is written");
    assert_eq!(w.files, vec![(Text::of(VAULT), sha(BYTES))]);
    assert_eq!(d.stick.file(VAULT).as_deref(), Some(BYTES));
    assert_eq!(d.stick.writes, vec![(VAULT.to_string(), OnTaken::Ask)]);
    assert!(f.live.reading.as_ref().is_some_and(|r| r.bound));
    let gone = TestView::device().with_outbox_vault(VAULT);
    d.notice(&mut f, &gone.ctx());
    assert!(f.live.reading.is_none(), "the stick pulled");
    assert!(matches!(f.onward(&gone.ctx().view), Onward::Ready));
    assert!(forward(&mut d, &mut f, &gone.ctx()));
    assert_eq!(f.step, Step::Done);
}
