//! Write: a stick's write under way says so (`docs/BACKUP-FLOW.md` §4.6).

use faraday_app_test::{TestView, seen, with_show};
use faraday_kernel::{FactsChanged, Notice, StepFlow, View};
use faraday_organisms::content::Block;
use faraday_present::ShowFlow;

use super::stick_fixture::{BYTES, Fixture, VAULT, at_write, desk, view_with};
use crate::BackupFlow;

/// The lines of work under way the open card draws.
fn working(f: &BackupFlow, view: &View<'_>) -> Vec<String> {
    let mut lines = Vec::new();
    with_show(|show| {
        for block in f.card(view, show).0 {
            if let Block::Working(line) = block {
                lines.push(line.as_str().to_owned());
            }
        }
    });
    lines
}

/// Invariant: While a stick's files are written the card shows the file and that work is under way, and neither before the write nor once it has ended.
/// Regression: The file's name stood as a plain line, with nothing that showed work under way (main e00205b22).
/// Owner: app
#[test]
fn a_write_under_way_shows_its_file_and_the_progress_line() {
    let mut stick = Fixture::fat("s1", "PLACE1", &[]);
    let v = view_with(&mut stick);
    let cx = v.ctx();
    let mut f = at_write(1, BYTES, &[Some("PLACE1")]);
    let mut d = desk(stick);
    assert!(working(&f, &cx.view).is_empty());
    let asked = seen(f.notice(&Notice::Facts(FactsChanged::Sticks), &cx));
    let room = faraday_app_test::answer(
        asked.asks.into_iter().next().expect("the room is asked"),
        d.stick.answer(faraday_port::Ask::Storage(
            faraday_port::storage::StorageAsk::Space {
                stick: faraday_port::storage::StickId(faraday_text::Text::of("s1")),
            },
        )),
    );
    let faraday_kernel::FlowMsg::Own(room) = room else {
        panic!("the room is the flow's own answer");
    };
    let _ = seen(f.own(room, &cx));
    let lines = working(&f, &cx.view);
    assert_eq!(lines.len(), 1);
    assert!(lines[0].contains(VAULT), "{lines:?}");
    let gone = TestView::device().with_outbox_vault(VAULT);
    d.notice(&mut f, &gone.ctx());
    assert!(working(&f, &gone.ctx().view).is_empty());
}
