//! The plain typed fields (a name, a find, a note) are one component, the text-field part: a key
//! moves the caret, Delete and Backspace take a character at it, a press places it. Two of them,
//! run whole by drawn presses and keys.

use std::path::Path;

use faraday_files_area::FilesPress;
use faraday_fixture_adapters::Fixtures;
use faraday_port::bytes::Bytes;
use faraday_port::event::Key;
use faraday_port::storage::Carry;
use faraday_stick_visit::Press as Visit;
use faraday_text::Text;

use super::{Kit, Run, along, files_press, files_press_visit, go_to, key, press_at, shows};

fn typed(run: &mut Run, text: &str) {
    for c in text.chars() {
        key(run, Key::Char(c));
    }
}

/// The name before the extension, cleared: `text` typed in its place.
fn retyped(run: &mut Run, was: usize, text: &str) {
    for _ in 0..was {
        key(run, Key::Backspace);
    }
    typed(run, text);
}

/// The product with a file in the Outbox (waiting for the stick), on Files.
fn on_files_with_outbox(name: &str) -> Run {
    let mut fixtures = Fixtures::device(Path::new(""));
    fixtures.display_of(1400, 900, 96);
    fixtures.carrying(Carry {
        inbox: Vec::new(),
        outbox: vec![(Text::of(name), Bytes::new(b"note".to_vec()))],
        kept: Vec::new(),
    });
    let mut run = Run::start_with(fixtures, 1400, 900);
    run.watch_text();
    go_to(
        &mut run,
        faraday_device::Page::FILES,
        faraday_home::Place::Files,
    );
    run.rest();
    run
}

/// Invariant: A file waiting for the stick is renamed in its popup like any plain field: Left moves the caret, a character goes in at it, Backspace and Delete take the one before and after it, and Enter renames the file to what the field shows, the extension kept.
/// Regression: The popup pushed every character onto the end of the name and popped from it, so a caret move did nothing and a name could only be fixed from its end.
/// Owner: app
#[test]
fn a_file_waiting_for_the_stick_is_renamed_with_a_caret() {
    let mut run = on_files_with_outbox("note.txt");
    run.touch_where(files_press(|f| matches!(f, FilesPress::Menu(_))));
    run.touch_where(files_press(|f| matches!(f, FilesPress::Rename(_))));
    run.rest();
    retyped(&mut run, 4, "abcd");
    key(&mut run, Key::Left);
    key(&mut run, Key::Left);
    typed(&mut run, "X");
    assert!(shows(&run, "abXcd"), "{:?}", run.texts());
    key(&mut run, Key::Backspace);
    key(&mut run, Key::Delete);
    assert!(shows(&run, "abd"), "{:?}", run.texts());
    key(&mut run, Key::Enter);
    run.rest();
    assert!(
        run.texts().iter().any(|t| t == "abd.txt") && !run.texts().iter().any(|t| t == "note.txt"),
        "the file is renamed at the caret's edits: {:?}",
        run.texts()
    );
}

/// A kit of one stick, named `stick`, holding `note.txt`; `tag` keeps each test's folder its own.
#[expect(
    clippy::disallowed_methods,
    reason = "the fixture stick is a folder the test makes and takes away"
)]
fn stick_kit(tag: &str) -> Kit {
    let dir = std::env::temp_dir().join(format!(
        "device-product-plain-fields-{tag}-{}",
        std::process::id()
    ));
    let at = dir.join("stick");
    std::fs::create_dir_all(&at).expect("the kit folder");
    std::fs::write(at.join("note.txt"), b"note").expect("the file");
    Kit(dir)
}

/// Invariant: A stick file's Rename popup takes the caret too: a press on the name places it between the two characters nearest where it landed, and the next character goes in there.
/// Regression: The stick visit's popup pushed onto the end of the name, so a press on the field only focused it and Left, Right and Delete did nothing.
/// Owner: app
#[test]
fn a_press_on_a_stick_files_name_places_the_caret() {
    let kit = stick_kit("rename-press");
    let mut run = Run::start_kit(&kit.0, 1400, 900, 96);
    run.watch_text();
    go_to(
        &mut run,
        faraday_device::Page::FILES,
        faraday_home::Place::Files,
    );
    run.rest();
    run.touch_where(files_press_visit(
        |p| matches!(p, Visit::Menu(_, _, n) if n.as_str() == "note.txt"),
    ));
    run.touch_where(files_press_visit(|p| matches!(p, Visit::Rename)));
    run.rest();
    retyped(&mut run, 4, "abcd");
    let at = along(&run, "abcd", 2, 4);
    press_at(&mut run, at);
    typed(&mut run, "X");
    assert!(shows(&run, "abXcd"), "{:?}", run.texts());
    key(&mut run, Key::Left);
    key(&mut run, Key::Delete);
    assert!(shows(&run, "abcd"), "{:?}", run.texts());
    key(&mut run, Key::Backspace);
    assert!(shows(&run, "acd"), "{:?}", run.texts());
}
