//! Write: a vault's name taken by a file nothing proves, answered with the Overwrite hold (F203).

use faraday_app_test::with_show;
use faraday_port::storage::{OnTaken, Sha256};
use faraday_present::ShowFlow;
use faraday_text::Text;

use super::stick_fixture::{BYTES, Fixture, VAULT, at_write, desk, forward, sha, view_with};
use crate::kind::Step;

/// Invariant: The Overwrite of a vault's taken name is the step's hold, whose words name the file, and it replaces only the file the stick showed, by its SHA-256.
/// Regression: Overwrite was a tap, or replaced whatever file had the name by then.
/// Owner: app
#[test]
fn overwrite_is_held_and_names_the_file_it_replaces() {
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
    with_show(|show| {
        assert!(f.onward_held(Step::Write, &cx.view, show));
        let label = f.onward_text(Step::Write, &cx.view, show).expect("worded");
        assert!(label.as_str().contains(VAULT), "it names the file");
    });
    assert!(forward(&mut d, &mut f, &cx));
    assert_eq!(
        d.stick.writes.last(),
        Some(&(VAULT.to_string(), OnTaken::Over(Sha256(sha(other)))))
    );
    assert_eq!(d.stick.file(VAULT).as_deref(), Some(BYTES));
    assert!(f.slots[0].written.is_some());
}
