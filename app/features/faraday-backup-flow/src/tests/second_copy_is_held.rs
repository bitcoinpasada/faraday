//! Write: a vault's second copy is written only after its hold.

use faraday_app_test::with_show;
use faraday_present::ShowFlow;
use faraday_text::Text;

use super::stick_fixture::{BYTES, Fixture, VAULT, at_write, desk, forward, sha, view_with};
use crate::kind::Step;
use crate::sticks::Written;

/// Invariant: At Write the stick for a vault's second copy is checked and then waits for "Hold: this is a second stick", drawn as the step's hold; only the hold writes it.
/// Regression: A second copy was written on the first stick put in, so a person who put the same stick in twice could not tell.
/// Owner: app
#[test]
fn a_second_copy_waits_for_its_hold() {
    let mut stick = Fixture::fat("s2", "PLACE2", &[]);
    let v = view_with(&mut stick);
    let cx = v.ctx();
    let mut f = at_write(2, BYTES, &[Some("PLACE1"), Some("PLACE2")]);
    f.slots[0].written = Some(Written {
        stick: Text::of("s1"),
        label: Text::of("PLACE1"),
        serial: Some(9),
        time: None,
        files: vec![(Text::of(VAULT), sha(BYTES))],
    });
    let mut d = desk(stick);
    d.notice(&mut f, &cx);
    assert_eq!(f.awaiting(), Some(true));
    assert!(
        d.stick.writes.is_empty(),
        "nothing is written before the hold"
    );
    with_show(|show| {
        assert!(f.onward_held(Step::Write, &cx.view, show));
        let label = f.onward_text(Step::Write, &cx.view, show).expect("worded");
        assert!(label.as_str().starts_with("Hold: this is a second"));
    });
    assert!(forward(&mut d, &mut f, &cx));
    assert!(f.slots[1].written.is_some());
    assert_eq!(d.stick.file(VAULT).as_deref(), Some(BYTES));
}
