//! A copy the backup flow wrote that is then deleted by Delete files, or whose stick's partition
//! is emptied by zeroing, is no longer counted as written: the backup leaves Done for its Write
//! card (`main`'s `flow_copy_gone`; BACKUP-FLOW §9, "A stick's first copy deleted").
//!
//! The written backup comes from the carry, as the lock after its writes leaves it, so that the
//! stick can hold one plain file of it; the flow's own writes are `backup_key_sticks`'.
//!
//! Each test starts the whole app, so each takes over a second.

use std::path::{Path, PathBuf};

use faraday_fixture_adapters::Fixtures;
use faraday_port::event::Input;
use faraday_port::storage::Carry;
use faraday_strings::EN;

use super::backup_flow_way_in::backup_flow_page;
use super::{Run, files_press_visit};
use crate::{AppPress, Page, Press};

/// The file the backup wrote to the stick.
const COPY: &str = "copy.asc";

/// A kit of one stick, named `stick`, holding the backup's copy.
struct StickKit(PathBuf);

#[expect(
    clippy::disallowed_methods,
    reason = "the fixture stick is a folder the test makes"
)]
impl StickKit {
    fn new(test: &str) -> StickKit {
        let dir = std::env::temp_dir().join(format!(
            "device-product-copy-gone-{test}-{}",
            std::process::id()
        ));
        let stick = dir.join("stick");
        std::fs::create_dir_all(&stick).expect("the kit folder");
        std::fs::write(stick.join(COPY), b"a copy").expect("the copy");
        StickKit(dir)
    }
}

#[expect(
    clippy::disallowed_methods,
    reason = "the fixture stick is a folder the test makes and takes away"
)]
impl Drop for StickKit {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A process on the small panel, the kit's stick in, started from the carry a lock left after a
/// Secure Boot keys backup wrote both its sticks to that stick.
fn done_backup(kit: &Path) -> Run {
    let (name, body) =
        faraday_backup_flow::test_support::kept_secure_boot_done_on("stick", &[COPY]);
    let mut fixtures = Fixtures::device(kit);
    fixtures.display_of(480, 640, 286);
    fixtures.carrying(Carry {
        inbox: Vec::new(),
        outbox: Vec::new(),
        kept: vec![(name, body)],
    });
    let mut run = Run::start_with(fixtures, 480, 640);
    run.watch_text();
    run
}

fn drawn(run: &Run, line: &str) -> bool {
    run.texts().iter().any(|t| t.contains(line))
}

/// Whether the backup's file is on the stick now.
fn copy_there(run: &Run) -> bool {
    let stick = faraday_port::storage::StickId(faraday_text::Text::of("stick"));
    run.fixtures.on_stick(&stick, COPY).is_some()
}

fn zeroing(p: faraday_zeroing::Press) -> Press {
    Press::App(AppPress::Device(faraday_device::Press::Files(
        faraday_files_area::Press::Zeroing(p),
    )))
}

/// The backup shown, the page the kept flow opened on, by Back from Files: at Done its button
/// reads Done.
fn backup_is_done(run: &mut Run) -> bool {
    for _ in 0..3 {
        if run.page() != backup_flow_page() {
            run.input(Input::Back);
            run.rest();
        }
    }
    assert_eq!(run.page(), backup_flow_page());
    drawn(run, EN.backup_flow_done_button)
}

/// Files opened and its Delete files sheet brought up over the stick visit.
fn delete_sheet(run: &mut Run) {
    run.touch(&Press::App(AppPress::Open(Page::Device(
        faraday_device::Page::FILES,
    ))));
    run.rest();
    run.touch_where(files_press_visit(|p| {
        matches!(p, faraday_stick_visit::Press::DeleteFiles(_))
    }));
    run.rest();
}

/// Invariant: A file a written backup holds, deleted from its stick by Delete files, takes the backup off Done back to its Write card, with a note; Cancel on the sheet deletes nothing and leaves it Done.
/// Regression: Zeroing's Deleted reached no backup flow, so a backup read Done after the file it wrote was gone (where `main` opened its card again).
/// Owner: app
#[test]
fn deleting_a_copy_takes_the_backup_off_done() {
    let kit = StickKit::new("delete");
    let mut run = done_backup(&kit.0);
    assert!(backup_is_done(&mut run), "the kept backup is done");

    // Cancel deletes nothing.
    delete_sheet(&mut run);
    run.touch(&zeroing(faraday_zeroing::Press::Pick(0)));
    run.touch(&zeroing(faraday_zeroing::Press::Cancel));
    run.rest();
    assert!(backup_is_done(&mut run), "Cancel leaves it done");
    assert!(copy_there(&run), "Cancel deletes nothing");

    delete_sheet(&mut run);
    run.touch(&zeroing(faraday_zeroing::Press::Pick(0)));
    run.touch(&zeroing(faraday_zeroing::Press::Go));
    run.rest();
    assert!(
        drawn(&run, EN.backup_flow_first_gone_toast),
        "the note says a copy went: {:?}",
        run.texts()
    );
    assert!(!copy_there(&run), "the file is off the stick");
    assert!(!backup_is_done(&mut run), "no longer done");
    assert!(drawn(&run, EN.medium_write_the_sticks), "on its Write card");
}

/// Invariant: Zeroing a stick's whole partition takes off Done every backup copy written to that stick.
/// Regression: Zeroing's Emptied was dropped by the Files area, so a backup whose stick was emptied still read Done.
/// Owner: app
#[test]
fn emptying_the_stick_takes_the_backup_off_done() {
    let kit = StickKit::new("empty");
    let mut run = done_backup(&kit.0);
    assert!(backup_is_done(&mut run), "the kept backup is done");
    delete_sheet(&mut run);
    run.touch(&zeroing(faraday_zeroing::Press::Whole));
    run.hold(&zeroing(faraday_zeroing::Press::Held));
    run.rest();
    assert!(!copy_there(&run), "the stick is empty");
    assert!(!backup_is_done(&mut run), "no longer done");
    assert!(drawn(&run, EN.medium_write_the_sticks), "on its Write card");
}
