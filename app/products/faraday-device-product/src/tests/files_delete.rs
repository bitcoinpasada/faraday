//! Delete of a file waiting for the stick, run whole by drawn presses: what it loses is told by the
//! file's bytes, against what the last write wrote under its name and what a stick is known to hold
//! (`main`'s `vault/more.rs` `outbox_loss`).

use faraday_files_area::FilesPress;
use faraday_fixture_adapters::Fixtures;
use faraday_port::bytes::Bytes;
use faraday_port::event::{Input, Key};
use faraday_port::storage::{Carry, Files};
use faraday_stick_visit::Press as Visit;
use faraday_strings::EN;
use faraday_text::Text;

use super::stick_visit_routes::{kit, open_files, plug};
use super::vault_rekey::{changed, contents_page, lead, unlock};
use super::{Kit, Press, Run, contents, files_press, files_press_visit};

/// Files with the kit's stick in, in a process that starts with the test vault in `inbox` copies
/// of Files and one waiting for the stick, as a lock leaves them.
fn on_files(kit: &Kit, inbox: usize) -> Run {
    let vault = || -> (Text, Bytes) {
        let bytes = faraday_testkit::test_vault().expect("the test vault");
        (Text::of("test.kdbx"), Bytes::new(bytes))
    };
    let mut fixtures = Fixtures::device(&kit.0);
    fixtures.display_of(1400, 1600, 96);
    fixtures.randomness([7; 32]);
    fixtures.carrying(Carry {
        inbox: (0..inbox).map(|_| vault()).collect::<Files>(),
        outbox: vec![vault()],
        kept: Vec::new(),
    });
    let mut run = Run::start_with(fixtures, 1400, 1600);
    run.watch_text();
    open_files(&mut run);
    run
}

/// The ⋮ of each file drawn.
pub(super) fn menus(run: &Run) -> Vec<Press> {
    // With a stick in, the visit's rows; with none, Files' own.
    let files = files_press(|f| matches!(f, FilesPress::Menu(_)));
    let visit = files_press_visit(|v| matches!(v, Visit::FileMenu(_)));
    let hits = run.runtime.hits().iter().map(|h| h.press.clone());
    hits.filter(|p| files(p) || visit(p)).collect()
}

/// The ⋮ of the file waiting for the stick pressed: the one whose menu has Rename.
fn menu_of_the_waiting(run: &mut Run) {
    for menu in menus(run) {
        run.touch(&menu);
        run.rest();
        if run.draws_where(files_press(|f| matches!(f, FilesPress::Rename(_)))) {
            return;
        }
        run.touch_where(files_press(|f| matches!(f, FilesPress::Close)));
        run.rest();
    }
    panic!("no file waits for the stick: {:?}", run.texts());
}

/// That menu's last choice pressed, Delete or Remove.
fn delete_the_waiting(run: &mut Run) {
    menu_of_the_waiting(run);
    run.touch_where(files_press(|f| matches!(f, FilesPress::Remove(_))));
    run.rest();
}

/// The vault just written, which the pull asks to unlock, unlocked, its Load sheet declined.
fn unlock_the_vault(run: &mut Run) {
    run.typed("test vault");
    run.touch_where(unlock());
    run.touch_where(contents(|c| matches!(c, super::Contents::LoadNotNow)));
    assert_eq!(run.page(), contents_page());
}

fn asks(run: &Run) -> bool {
    run.draws_where(files_press(|f| matches!(f, FilesPress::DeleteHold)))
}

/// Invariant: Delete of a vault waiting for the stick, sealed again since the stick was written it, says that its changes since that stick are lost, and not that everything is.
/// Regression: Files did not compare a file with the last write, so a vault with a copy on the stick was said to be on no stick.
/// Owner: app
#[test]
fn deleting_a_vault_changed_since_the_write_names_the_stick() {
    let kit = kit("files-delete-since", &[]);
    let mut run = on_files(&kit, 1);
    run.touch_where(files_press_visit(|p| matches!(p, Visit::Write(_))));
    run.settle();
    run.rest();
    assert!(
        run.fixtures
            .written()
            .iter()
            .any(|(_, name, _)| name.as_str() == "test.kdbx"),
        "{:?}",
        run.texts()
    );
    plug(&mut run, false);
    unlock_the_vault(&mut run);
    changed(&mut run, false);
    open_files(&mut run);
    // The seal went beside the copy in Files as `test-2.kdbx`: the person gives it the old name.
    menu_of_the_waiting(&mut run);
    run.touch_where(files_press(|f| matches!(f, FilesPress::Rename(_))));
    run.rest();
    for _ in "-2".chars() {
        run.input(Input::Key(Key::Backspace));
    }
    run.touch_where(files_press(|f| matches!(f, FilesPress::RenameGo)));
    run.rest();
    delete_the_waiting(&mut run);
    assert!(asks(&run), "{:?}", run.texts());
    assert!(
        run.shows_text(lead(EN.outbox_delete_vault_since)),
        "{:?}",
        run.texts()
    );
    assert!(!run.shows_text(lead(EN.outbox_delete_vault_none)));
}

/// Invariant: A vault waiting for the stick that a stick already holds byte for byte goes with no question; one no stick holds asks first and says it is on no stick.
/// Regression: Every vault waiting for the stick was said to be on no stick, though it had just been read from the one that is in.
/// Owner: app
#[test]
fn a_vault_a_stick_holds_goes_with_no_question() {
    let vault = faraday_testkit::test_vault().expect("the test vault");
    for held in [false, true] {
        let on_it: &[(&str, Vec<u8>)] = &[("test.kdbx", vault.clone())];
        let kit = kit(
            &format!("files-delete-held-{held}"),
            if held { on_it } else { &[] },
        );
        let mut run = on_files(&kit, 0);
        if held {
            run.touch_where(files_press_visit(|p| matches!(p, Visit::Copy(_))));
            run.settle();
            run.rest();
        }
        let before = menus(&run).len();
        delete_the_waiting(&mut run);
        assert_eq!(asks(&run), !held, "held {held}: {:?}", run.texts());
        assert_eq!(
            run.shows_text(lead(EN.outbox_delete_vault_none)),
            !held,
            "held {held}: {:?}",
            run.texts()
        );
        if held {
            assert_eq!(menus(&run).len(), before - 1, "the file is gone");
        }
    }
}
