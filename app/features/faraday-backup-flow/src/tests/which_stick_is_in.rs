//! Write: on a device, whose sticks have numbers, the card says which of the backup's sticks it asks
//! for and which one is in (`docs/BACKUP-FLOW.md` §4.6, §18).

use faraday_app_test::{TestView, with_show};
use faraday_kernel::Ctx;
use faraday_organisms::content::Block;
use faraday_present::ShowFlow as _;
use faraday_text::Text;

use super::stick_fixture::{BYTES, Fixture, VAULT, at_write, desk};
use crate::BackupFlow;
use crate::flow_tests::reading;

/// The lines of the Write card that say something: its headings and its refusals.
fn says(f: &BackupFlow, cx: &Ctx<'_>) -> Vec<String> {
    let mut all = Vec::new();
    with_show(|show| {
        for block in f.card(&cx.view, show).0 {
            match block {
                Block::Heading(text) => all.push(text.as_str().to_owned()),
                Block::Lost(c) => all.push(c.text.as_str().to_owned()),
                _ => {}
            }
        }
    });
    all
}

/// Invariant: On a device the Write card asks for a stick by its number and what it is for; a stick refused for which one it is reads as the stick of the backup it is, by its number, or as none of the backup's; and in Faraday Demo, whose sticks are named folders, no number is said.
/// Regression: The card said only that the stick was not the one read for its place, so a person with several alike could not tell which one they held.
/// Owner: app
#[test]
fn a_refused_stick_is_named_by_its_number() {
    let places = [Some("PLACE1"), Some("PLACE2")];
    for (demo, label, asks, which) in [
        (
            false,
            "PLACE2",
            "Insert Stick 2: Vault 1 (Place 1)",
            Some("This is Stick 3"),
        ),
        (
            false,
            "OTHER",
            "Insert Stick 2: Vault 1 (Place 1)",
            Some("Not one of this backup's sticks"),
        ),
        (
            true,
            "PLACE2",
            "Insert the stick for Vault 1 (Place 1)",
            None,
        ),
    ] {
        let mut stick = Fixture::fat("s1", label, &[]);
        let view = if demo {
            TestView::demo()
        } else {
            TestView::device()
        };
        let view = view
            .with_outbox_vault(VAULT)
            .with_sticks(vec![stick.info()]);
        let cx = view.ctx();
        let mut f = at_write(2, BYTES, &places);
        assert_eq!(says(&f, &cx).first().map(String::as_str), Some(asks));
        let mut d = desk(stick);
        d.notice(&mut f, &cx);
        let read = f.live.reading.as_ref().expect("the stick is read");
        assert!(read.problem.is_some());
        let lines = says(&f, &cx);
        let numbered = |l: &&String| l.starts_with("This is") || l.starts_with("Not one of");
        let found = lines.iter().find(numbered).map(String::as_str);
        assert_eq!(found, which, "{lines:?}");
    }
}

/// Invariant: A stick not read before that reads like another place's stick is said to be that one, by its number, above its hold; one that reads like none is not.
/// Regression: A blank stick alike was taken for its place with no word that it reads as the other place's.
/// Owner: app
#[test]
fn a_stick_alike_reads_as_the_other() {
    for (label, line) in [("PLACE2", Some("This reads as Stick 3")), ("NEW", None)] {
        let mut stick = Fixture::fat("s1", label, &[]);
        let view = TestView::device()
            .with_outbox_vault(VAULT)
            .with_sticks(vec![stick.info()]);
        let mut f = at_write(2, BYTES, &[None, Some("PLACE2")]);
        let mut read = reading(0, label, &[], None);
        read.id = Text::of("s1");
        read.checked = true;
        f.live.reading = Some(read);
        let lines = says(&f, &view.ctx());
        let found = lines.iter().find(|l| l.starts_with("This reads"));
        assert_eq!(found.map(String::as_str), line, "{lines:?}");
    }
}
