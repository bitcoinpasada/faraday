//! Write: a stick that does not read as the one bound at Bring in the sticks is refused.

use faraday_app_test::TestView;
use faraday_text::Text;

use super::stick_fixture::{BYTES, Fixture, at_write, desk, sha, view_with};
use crate::plan::Target;
use crate::sticks::{Problem, Sealed};

/// Invariant: At Write a stick whose label does not match the stick read for that place at Bring in the sticks is refused as "Not the stick read for" that place, and nothing is written to it.
/// Regression: The write took any stick put in, so a vault's copy could land on a stick the person never bound to its place.
/// Owner: app
#[test]
fn a_stick_not_read_for_the_place_is_refused() {
    let mut stick = Fixture::fat("s1", "OTHER", &[]);
    let v = view_with(&mut stick);
    let cx = v.ctx();
    let mut f = at_write(1, BYTES, &[Some("PLACE1")]);
    let mut d = desk(stick);
    d.notice(&mut f, &cx);
    let r = f.live.reading.as_ref().expect("the stick is read");
    assert_eq!(r.problem, Some(Problem::NotRead(Target::Place(0))));
    assert!(d.stick.writes.is_empty());
    assert!(f.slots[0].written.is_none());
}

/// Invariant: A stick this backup wrote is written again when its vault was locked anew under another file name: the file written before does not make it another stick.
/// Regression: The stick was compared with what it held before the first write, so its own vault file made it "Not the stick read for" its place, as any other stick was, and the backup could not be finished.
/// Owner: app
#[test]
fn a_stick_written_once_is_known_for_the_vaults_next_file() {
    const AGAIN: &[u8] = b"the vault as sealed after an older copy was opened";
    let mut stick = Fixture::fat("s1", "PLACE1", &[]);
    let v = view_with(&mut stick);
    let mut f = at_write(1, BYTES, &[Some("PLACE1")]);
    let mut d = desk(stick);
    d.notice(&mut f, &v.ctx());
    assert!(f.slots[0].written.is_some());
    let out = TestView::device().with_sticks(Vec::new());
    d.notice(&mut f, &out.ctx());

    f.slots[0].written = None;
    f.sealing = vec![Sealed {
        vault: 0,
        name: Text::of("older.kdbx"),
        len: AGAIN.len(),
        sha: sha(AGAIN),
    }];
    d.outbox = vec![("older.kdbx", AGAIN.to_vec())];
    let v = TestView::device()
        .with_outbox_vault("older.kdbx")
        .with_sticks(vec![d.stick.info()]);
    d.notice(&mut f, &v.ctx());
    assert!(f.slots[0].written.is_some(), "its own stick");
    assert_eq!(d.stick.file("older.kdbx").as_deref(), Some(AGAIN));
}
