//! A stick file's menu past Delete from the stick, its Rename popup typed on the keyboard and its
//! Details, and the boot import's list in On the stick's place, run whole by drawn presses (F54,
//! F328).

use faraday_fixture_adapters::Scripted;
use faraday_port::event::Key;
use faraday_port::storage::StickId;
use faraday_present::Pressed as _;
use faraday_stick_visit::Press as Visit;
use faraday_text::Text;

use super::{Kit, Press, Run, files_press_visit, go_to, key};

/// A kit of one stick, named `stick`, holding `files`; `tag` keeps each test's folder its own.
#[expect(
    clippy::disallowed_methods,
    reason = "the fixture stick is a folder the test makes and takes away"
)]
fn kit(tag: &str, stick: &str, files: &[(&str, &[u8])]) -> Kit {
    let dir = std::env::temp_dir().join(format!(
        "device-product-stick-menu-{tag}-{}",
        std::process::id()
    ));
    let at = dir.join(stick);
    std::fs::create_dir_all(&at).expect("the kit folder");
    for (name, body) in files {
        std::fs::write(at.join(name), body).expect("the file");
    }
    Kit(dir)
}

/// The product with the kit's stick in, on the Files page, on the small panel.
fn on_files(kit: &Kit) -> Run {
    let mut run = Run::start_kit(&kit.0, 480, 640, 286);
    run.watch_text();
    open_files(&mut run);
    run
}

fn open_files(run: &mut Run) {
    go_to(run, faraday_device::Page::FILES, faraday_home::Place::Files);
    run.rest();
}

fn visit(is: impl Fn(&Visit) -> bool) -> impl Fn(&Press) -> bool {
    files_press_visit(is)
}

fn drawn(run: &Run, text: &str) -> bool {
    run.texts().iter().any(|t| t == text)
}

/// The menu of the stick's file `name`, then its line `then`.
fn from_menu(run: &mut Run, name: &str, then: impl Fn(&Visit) -> bool) {
    run.touch_where(visit(
        |p| matches!(p, Visit::Menu(_, _, n) if n.as_str() == name),
    ));
    assert_eq!(run.sheets(), 1, "the menu is up: {:?}", run.texts());
    run.touch_where(visit(then));
    run.rest();
}

/// `text` typed in place of the name before the extension, which holds `was` characters.
fn retype(run: &mut Run, was: usize, text: &str) {
    for _ in 0..was {
        key(run, Key::Backspace);
    }
    for c in text.chars() {
        key(run, Key::Char(c));
    }
}

/// The stick out and in again: its listing as it now stands.
fn again(run: &mut Run) {
    let id = StickId(Text::of("stick"));
    for inn in [false, true] {
        run.fixtures.input(&[Scripted::Stick(id.clone(), inn)]);
        run.settle();
        run.rest();
    }
    open_files(run);
}

/// Invariant: A stick file's menu offers Rename; the name typed on the keyboard goes into the popup's field, and Enter or the popup's Rename renames the file on the stick, the extension kept.
/// Regression: A key typed on the Files page was dropped, and a stick file's menu had no Rename, so a file on a stick could not be renamed on the device.
/// Owner: app
#[test]
fn a_stick_file_is_renamed_by_typing_with_enter_or_the_button() {
    let kit = kit("rename", "stick", &[("note.txt", b"note")]);
    let mut run = on_files(&kit);
    from_menu(&mut run, "note.txt", |p| matches!(p, Visit::Rename));
    assert_eq!(run.sheets(), 1, "the popup is up");
    retype(&mut run, 4, "memo");
    assert!(
        run.texts().iter().any(|t| t.contains("memo")),
        "the typed name: {:?}",
        run.texts()
    );
    key(&mut run, Key::Enter);
    assert_eq!(run.sheets(), 0, "Enter renames and closes the popup");
    again(&mut run);
    assert!(drawn(&run, "memo.txt") && !drawn(&run, "note.txt"));
    from_menu(&mut run, "memo.txt", |p| matches!(p, Visit::Rename));
    retype(&mut run, 4, "last");
    run.touch_where(visit(|p| matches!(p, Visit::RenameGo)));
    run.rest();
    again(&mut run);
    assert!(
        drawn(&run, "last.txt") && !drawn(&run, "memo.txt"),
        "{:?}",
        run.texts()
    );
}

/// Invariant: A stick file's Rename popup closed by Cancel or by Escape renames nothing, whatever was typed.
/// Regression: The popup's way out was not tried; a typed name could have been sent on a close.
/// Owner: app
#[test]
fn a_stick_files_rename_closed_by_cancel_or_escape_renames_nothing() {
    let kit = kit("cancel", "stick", &[("note.txt", b"note")]);
    let mut run = on_files(&kit);
    from_menu(&mut run, "note.txt", |p| matches!(p, Visit::Rename));
    retype(&mut run, 4, "gone");
    run.touch_where(visit(|p| matches!(p, Visit::Cancel)));
    assert_eq!(run.sheets(), 0, "Cancel closes it");
    from_menu(&mut run, "note.txt", |p| matches!(p, Visit::Rename));
    retype(&mut run, 4, "gone");
    key(&mut run, Key::Escape);
    assert_eq!(run.sheets(), 0, "Escape closes it");
    again(&mut run);
    assert!(drawn(&run, "note.txt") && !drawn(&run, "gone.txt"));
}

/// Invariant: A stick file's Details shows its name, its size and the SHA-256 of its bytes as the disk process hashed them, grouped in eights.
/// Regression: A stick file's menu had no Details, so its size and hash could not be seen on the device.
/// Owner: app
#[test]
fn a_stick_files_details_shows_its_size_and_sha256() {
    let kit = kit("details", "stick", &[("note.txt", b"note")]);
    let mut run = on_files(&kit);
    from_menu(&mut run, "note.txt", |p| matches!(p, Visit::Details));
    assert_eq!(run.sheets(), 1, "Details is up");
    let size = Text::fill(faraday_strings::EN.details_bytes, &["4"]);
    assert!(drawn(&run, size.as_str()), "{:?}", run.texts());
    // SHA-256 of the four bytes `note`.
    let sha = "edb46562 4291e405 3c6c5ea4 b7eb320d ec773e10 a57d26b9 5dcf0564 f8e310f8";
    assert!(run.texts().join(" ").contains(sha), "{:?}", run.texts());
    run.touch_where(visit(|p| matches!(p, Visit::Cancel)));
    assert_eq!(run.sheets(), 0, "Close closes it");
}

/// Invariant: The boot stick's import list stands on Files in On the stick's place, In Faraday's tab reading "This session"; its presses reach the import, and Later takes it down for the stick's own card.
/// Regression: The boot import's list was not drawn anywhere, so a boot stick's files could not be imported.
/// Owner: app
#[test]
fn the_boot_import_list_stands_in_on_the_sticks_place() {
    let kit = kit(
        "boot",
        "boot",
        &[("wallet.txt", b"wpkh([00000000/84h/0h/0h]xpub)")],
    );
    let mut run = on_files(&kit);
    let import = |kind: &'static str| move |p: &Press| p.kind() == kind;
    assert!(
        run.runtime
            .hits()
            .iter()
            .any(|h| import("faraday-boot-import.Tick")(&h.press)),
        "the list's rows: {:?}",
        run.texts()
    );
    assert!(drawn(&run, faraday_strings::EN.home_box_heading));
    let stick_menu = visit(|p| matches!(p, Visit::Menu(..)));
    assert!(!run.runtime.hits().iter().any(|h| stick_menu(&h.press)));
    run.touch_where(import("faraday-boot-import.Later"));
    run.rest();
    open_files(&mut run);
    assert!(
        run.runtime.hits().iter().any(|h| stick_menu(&h.press)),
        "the stick's own card: {:?}",
        run.texts()
    );
    assert!(!drawn(&run, faraday_strings::EN.home_box_heading));
}

/// Invariant: A settings file written to the boot stick from Files with the settings row ticked is on the stick as the person chose, and the row stops standing: no choice then differs from the boot stick's file, until another is made.
/// Regression: The settings owner was never told the boot stick held its file once written, so the row stood after the write and offered to write the same file again (main's `settings_on_stick_known`).
/// Owner: app
#[test]
fn the_settings_row_ends_once_written_to_the_boot_stick() {
    let kit = kit("settings-written", "boot", &[("note.txt", b"words")]);
    let mut run = Run::start_kit(&kit.0, 1280, 800, 160);
    run.watch_text();
    open_files(&mut run);
    run.touch_where(|p: &Press| p.kind() == "faraday-boot-import.Later");
    run.rest();
    let row = visit(|p| matches!(p, Visit::Settings));
    open_files(&mut run);
    assert!(!run.runtime.hits().iter().any(|h| row(&h.press)));

    super::files_in_faraday_rows::to_settings(&mut run);
    let mut chosen = super::first_appearance();
    chosen.motion = faraday_kernel::settings::Motion::Off;
    super::chose_appearance(&mut run, chosen);
    run.rest();
    open_files(&mut run);
    assert!(
        run.runtime.hits().iter().any(|h| row(&h.press)),
        "a choice differs: the row, ticked of itself on the boot stick: {:?}",
        run.texts()
    );
    run.touch_where(visit(|p| matches!(p, Visit::Write(_))));
    run.rest();
    assert!(
        !run.runtime.hits().iter().any(|h| row(&h.press)),
        "written: the row stands no longer: {:?}",
        run.texts()
    );
}
