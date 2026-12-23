//! The stick's own name, Rename stick on the Files page's stick card: its popup typed on the
//! keyboard, the label as FAT keeps it, the refusals and the visit's line, run whole by drawn
//! presses (`docs/STICK-IDENTITY.md` §6).

use faraday_fixture_adapters::Scripted;
use faraday_port::event::Key;
use faraday_port::storage::StickId;
use faraday_stick_visit::Press as Visit;
use faraday_strings::EN;
use faraday_text::Text;

use super::{Kit, Press, Run, files_press_visit, go_to, key};

#[expect(
    clippy::disallowed_methods,
    reason = "the fixture stick is a folder the test makes and takes away"
)]
fn kit(tag: &str) -> Kit {
    let dir = std::env::temp_dir().join(format!(
        "device-product-stick-name-{tag}-{}",
        std::process::id()
    ));
    let at = dir.join("stick");
    std::fs::create_dir_all(&at).expect("the kit folder");
    std::fs::write(at.join("note.txt"), b"note").expect("the file");
    Kit(dir)
}

/// The product with the kit's stick in, on the Files page, on the small panel.
fn on_files(kit: &Kit) -> Run {
    on_panel(kit, 480, 640, 286)
}

/// The same on a panel of this size: the visit's line is drawn below the buttons, which the small
/// panel's scroll leaves out.
fn on_panel(kit: &Kit, width: u16, height: u16, dpi: u16) -> Run {
    let mut run = Run::start_kit(&kit.0, width, height, dpi);
    run.watch_text();
    go_to(
        &mut run,
        faraday_device::Page::FILES,
        faraday_home::Place::Files,
    );
    run.rest();
    run
}

fn visit(is: impl Fn(&Visit) -> bool) -> impl Fn(&Press) -> bool {
    files_press_visit(is)
}

/// Whether `text` is drawn, a line that wraps counted as one.
fn drawn(run: &Run, text: &str) -> bool {
    run.texts().join(" ").contains(text)
}

/// The disk process's answer comes in: the clock runs on.
fn answered(run: &mut Run) {
    for _ in 0..5 {
        run.fixtures.advance(100);
        run.settle();
        run.rest();
    }
}

/// The popup, opened by its button, holding the label `stick` and emptied.
fn opened_empty(run: &mut Run) {
    run.touch_where(visit(|p| matches!(p, Visit::StickName(_))));
    run.rest();
    assert_eq!(run.sheets(), 1, "the popup is up: {:?}", run.texts());
    for _ in 0.."stick".len() {
        key(run, Key::Backspace);
    }
}

fn typed(run: &mut Run, text: &str) {
    for c in text.chars() {
        key(run, Key::Char(c));
    }
}

/// The stick out and in again, on Files: its listing as it now stands.
fn listed_again(run: &mut Run) {
    let id = StickId(Text::of("stick"));
    for inn in [false, true] {
        run.fixtures.input(&[Scripted::Stick(id.clone(), inn)]);
        run.settle();
        run.rest();
    }
    go_to(run, faraday_device::Page::FILES, faraday_home::Place::Files);
    run.rest();
}

/// Invariant: Rename stick names the stick shown, by Enter or by the popup's Rename: the line under the field says how the label is written (in capitals), and the visit says the stick is named so.
/// Regression: The stick's name could not be written from the device: the strings of its popup and its line were never used.
/// Owner: app
#[test]
fn a_stick_is_named_by_typing_with_enter_or_the_button() {
    let kit = kit("named");
    let mut run = on_panel(&kit, 1400, 900, 96);
    opened_empty(&mut run);
    typed(&mut run, "my disk");
    assert!(
        drawn(&run, &Text::fill(EN.stick_name_written_as, &["MY DISK"])),
        "{:?}",
        run.texts()
    );
    key(&mut run, Key::Enter);
    answered(&mut run);
    assert_eq!(run.sheets(), 0, "Enter closes the popup");
    let done = Text::fill(EN.stick_name_done, &[EN.medium_stick_inline, "MY DISK"]);
    assert!(drawn(&run, done.as_str()), "{:?}", run.texts());
    opened_empty(&mut run);
    typed(&mut run, "two");
    run.touch_where(visit(|p| matches!(p, Visit::StickNameGo)));
    answered(&mut run);
    let done = Text::fill(EN.stick_name_done, &[EN.medium_stick_inline, "TWO"]);
    assert!(drawn(&run, done.as_str()), "{:?}", run.texts());
}

/// Invariant: On the small panel the stick's new name shows once the stick is listed again, as the name of its tab.
/// Regression: The name was asked of the disk process but the card went on showing the old label.
/// Owner: app
#[test]
fn the_new_name_is_the_tab_of_the_stick_on_the_small_panel() {
    let kit = kit("small");
    let mut run = on_files(&kit);
    opened_empty(&mut run);
    typed(&mut run, "box");
    key(&mut run, Key::Enter);
    answered(&mut run);
    listed_again(&mut run);
    assert!(
        drawn(&run, &Text::fill(EN.backups_on_stick, &["BOX"])),
        "{:?}",
        run.texts()
    );
}

/// Invariant: An empty name takes the stick's name away, and says so.
/// Regression: An empty label was refused or written as spaces.
/// Owner: app
#[test]
fn an_empty_name_takes_the_stick_name_away() {
    let kit = kit("removed");
    let mut run = on_panel(&kit, 1400, 900, 96);
    opened_empty(&mut run);
    assert!(drawn(&run, EN.stick_name_none), "{:?}", run.texts());
    key(&mut run, Key::Enter);
    answered(&mut run);
    let said = Text::fill(EN.stick_name_removed, &[EN.medium_stick_inline]);
    assert!(drawn(&run, said.as_str()), "{:?}", run.texts());
}

/// Invariant: A boot partition's name, a name over 11 characters and one with a character FAT cannot hold are refused in the popup with their line, and neither Enter nor Rename writes them.
/// Regression: The popup took any text and the disk process was asked for a label it must refuse.
/// Owner: app
#[test]
fn a_name_fat_or_the_boot_partition_cannot_have_is_refused_in_the_popup() {
    let kit = kit("refused");
    let mut run = on_files(&kit);
    for (name, line) in [
        ("efi", EN.stick_name_boot),
        ("twelve chars", EN.stick_name_long),
        ("a*b", EN.stick_name_character),
    ] {
        opened_empty(&mut run);
        typed(&mut run, name);
        assert!(drawn(&run, line), "{name}: {:?}", run.texts());
        key(&mut run, Key::Enter);
        run.touch_where(visit(|p| matches!(p, Visit::StickNameGo)));
        assert_eq!(run.sheets(), 1, "{name}: the popup stays");
        key(&mut run, Key::Escape);
        assert_eq!(run.sheets(), 0, "Escape closes it");
    }
    answered(&mut run);
    assert!(!drawn(&run, " is named "), "{:?}", run.texts());
}

/// Invariant: Cancel closes the stick's popup and writes nothing, whatever was typed.
/// Regression: The popup's way out was not tried; a typed label could have been sent on a close.
/// Owner: app
#[test]
fn the_stick_name_popup_closed_by_cancel_names_nothing() {
    let kit = kit("cancel");
    let mut run = on_files(&kit);
    opened_empty(&mut run);
    typed(&mut run, "gone");
    run.touch_where(visit(|p| matches!(p, Visit::Cancel)));
    assert_eq!(run.sheets(), 0, "Cancel closes it");
    answered(&mut run);
    listed_again(&mut run);
    assert!(
        drawn(&run, &Text::fill(EN.backups_on_stick, &["stick"])),
        "{:?}",
        run.texts()
    );
    assert!(
        !drawn(&run, &Text::fill(EN.backups_on_stick, &["GONE"])),
        "{:?}",
        run.texts()
    );
}
