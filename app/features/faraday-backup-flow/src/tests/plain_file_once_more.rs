//! Write: a file that is no vault and does not read back.

use faraday_app_test::TestView;
use faraday_text::Text;

use super::stick_fixture::{BYTES, Desk, Fixture, at_write, forward};
use crate::sticks::{Problem, Written};

/// Invariant: A plain file that does not read back is written once more, beside the first, and where that one does not read back either the write stops naming the file, and the stick does not count as written.
/// Regression: The second failure is taken as the first, so the write goes on for ever, or a stick whose file cannot be read counts as written.
/// Owner: app
#[test]
fn a_plain_file_is_written_once_more_and_then_the_write_stops() {
    let mut stick = Fixture::fat("s2", "FILES", &[]);
    stick.flips = true;
    let v = TestView::device()
        .with_outbox_named("sheet.txt")
        .with_sticks(vec![stick.info()]);
    let cx = v.ctx();
    // Every vault's stick is written: the stick of files is next.
    let mut f = at_write(1, BYTES, &[Some("PLACE1")]);
    f.plan.files = true;
    f.sync_slots();
    f.slots[0].written = Some(Written {
        stick: Text::of("s1"),
        label: Text::of("PLACE1"),
        serial: Some(9),
        time: None,
        files: Vec::new(),
    });
    f.slots[1].files = vec![Text::of("sheet.txt")];
    let mut d = Desk {
        stick,
        outbox: vec![("sheet.txt", b"the wallet's sheet".to_vec())],
    };
    d.notice(&mut f, &cx);
    assert!(forward(&mut d, &mut f, &cx), "this is the stick of files");
    assert_eq!(d.stick.writes.len(), 2, "written once more");
    let sheet = Text::of("sheet.txt");
    assert_eq!(f.live.problem, Some(Problem::NoReadBack(sheet)));
    assert!(f.slots[1].written.is_none());
}
