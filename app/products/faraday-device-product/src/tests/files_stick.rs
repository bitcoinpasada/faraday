//! Files with a stick in, run whole by drawn presses: one page, In Faraday's files with their
//! menus beside the stick's card (F328), each file on the stick with its own menu (F54).

use faraday_files_area::{FilesPress, Offer};
use faraday_fixture_adapters::Scripted;
use faraday_port::event::Key;
use faraday_port::storage::StickId;
use faraday_present::Pressed as _;
use faraday_stick_visit::Press as Visit;
use faraday_text::Text;

use super::{Kit, Press, Run, files_press, files_press_visit, go_to, key};

/// A kit of one stick, named `stick`, holding `files`; `tag` keeps each test's folder its own.
#[expect(
    clippy::disallowed_methods,
    reason = "the fixture stick is a folder the test makes and takes away"
)]
fn kit(tag: &str, files: &[(&str, Vec<u8>)]) -> Kit {
    let dir = std::env::temp_dir().join(format!(
        "device-product-files-stick-{tag}-{}",
        std::process::id()
    ));
    let stick = dir.join("stick");
    std::fs::create_dir_all(&stick).expect("the kit folder");
    for (name, body) in files {
        std::fs::write(stick.join(name), body).expect("the file");
    }
    Kit(dir)
}

/// The product with the kit's stick in, on the Files page.
fn on_files(kit: &Kit) -> Run {
    let mut run = Run::start_kit(&kit.0, 480, 640, 286);
    run.watch_text();
    open_files(&mut run);
    run
}

/// Files, from wherever the run stands: its destination, or Home's Files place.
fn open_files(run: &mut Run) {
    go_to(run, faraday_device::Page::FILES, faraday_home::Place::Files);
    run.rest();
}

fn visit(is: impl Fn(&Visit) -> bool) -> impl Fn(&Press) -> bool {
    files_press_visit(is)
}

/// One column's tab: On the stick, else In Faraday.
fn tab(run: &mut Run, stick: bool) {
    run.touch_where(files_press(|f| *f == FilesPress::Tab(stick)));
    run.rest();
}

/// Whether a control of `is` is drawn.
fn drawn_where(run: &Run, is: impl Fn(&Press) -> bool) -> bool {
    run.runtime.hits().iter().any(|h| is(&h.press))
}

/// The drawn rects of the controls of `is`, by their left and right edges.
fn spans(run: &Run, is: impl Fn(&Press) -> bool) -> Vec<(i32, i32)> {
    run.runtime
        .hits()
        .iter()
        .filter(|h| is(&h.press))
        .map(|h| (h.rect.x, h.rect.x + h.rect.w))
        .collect()
}

/// Whether the drawn text holds every fixed part of `line`, whatever fills its `{}`.
fn says(run: &Run, line: &str) -> bool {
    run.texts()
        .iter()
        .any(|t| line.split("{}").all(|part| t.contains(part)))
}

/// Invariant: With the stick still in, a file just brought in from it stands In Faraday with its ⋮, and the ⋮ opens the file's menu, whose Decode opens the Decode page on it.
/// Regression: While a stick was in, Files showed only the stick visit, so Decode, Check a signer and the rest of a file's menu could not be reached until the stick was pulled.
/// Owner: app
#[test]
fn with_the_stick_in_a_files_menu_reaches_decode() {
    let testkit = faraday_testkit::kits().remove(1);
    let psbt = faraday_testkit::unsigned(&testkit).expect("the unsigned spend");
    let kit = kit("decode", &[("spend.psbt", psbt)]);
    let mut run = on_files(&kit);
    run.touch_where(visit(|p| matches!(p, Visit::Copy(_))));
    run.rest();
    tab(&mut run, false);
    run.touch_where(visit(|p| matches!(p, Visit::FileMenu(_))));
    run.touch_where(files_press(|f| {
        matches!(f, FilesPress::Offer(Offer::Decode(_)))
    }));
    run.rest();
    let decode = faraday_device::anchor(faraday_device::Page::Signing(
        faraday_signing_area::Page::Decode,
    ));
    assert_eq!(run.page(), (decode.scope, decode.n), "Decode is open");
    assert!(
        run.texts().iter().any(|t| t.contains("spend.psbt")),
        "Decode took the file: {:?}",
        run.texts()
    );
}

/// Invariant: A stick the kernel shows attached that the disk process cannot list is said on Files' On the stick card as attached and not readable, and the line goes when it is pulled.
/// Regression: The line that an attached stick cannot be read had never been drawn by a test, so it could go unseen.
/// Owner: app
#[test]
fn a_stick_attached_and_not_readable_is_said_on_files() {
    let mut run = Run::start();
    run.watch_text();
    open_files(&mut run);
    let unreadable = faraday_strings::EN.files_attached_unreadable;
    assert!(!says(&run, unreadable));
    run.fixtures.input(&[Scripted::Unreadable(true)]);
    run.settle();
    run.rest();
    open_files(&mut run);
    assert!(says(&run, unreadable), "{:?}", run.texts());
    run.fixtures.input(&[Scripted::Unreadable(false)]);
    run.settle();
    run.rest();
    assert!(!says(&run, unreadable), "{:?}", run.texts());
}

/// Invariant: A file's ⋮ on the stick opens that file's menu as a sheet over Files; Delete from the stick opens Delete files with that file alone ticked, and its Delete removes the pressed file and leaves the other.
/// Regression: The stick's files had no menu, so deleting one file took the Delete files sheet's ticks by hand.
/// Owner: app
#[test]
fn delete_from_the_stick_deletes_that_file_alone() {
    let kit = kit(
        "delete",
        &[
            ("first.txt", b"one".to_vec()),
            ("second.txt", b"two".to_vec()),
        ],
    );
    let mut run = on_files(&kit);
    let drawn = |run: &Run, name: &str| run.texts().iter().any(|t| t == name);
    assert!(drawn(&run, "first.txt") && drawn(&run, "second.txt"));
    run.touch_where(visit(
        |p| matches!(p, Visit::Menu(_, _, n) if n.as_str() == "first.txt"),
    ));
    assert_eq!(run.sheets(), 1, "the file's menu is a sheet over Files");
    run.touch_where(visit(|p| matches!(p, Visit::DeleteOne)));
    run.rest();
    // Delete files' own button, Delete with zeros.
    run.touch_where(|p| p.kind() == "faraday-zeroing.Go");
    run.rest();
    assert_eq!(run.sheets(), 0, "{:?}", run.texts());
    // The stick out and in again: its listing as it now stands.
    let id = StickId(Text::of("stick"));
    for inn in [false, true] {
        run.fixtures.input(&[Scripted::Stick(id.clone(), inn)]);
        run.settle();
        run.rest();
    }
    open_files(&mut run);
    assert!(!drawn(&run, "first.txt"), "{:?}", run.texts());
    assert!(drawn(&run, "second.txt"), "{:?}", run.texts());
}

/// Invariant: A stick file's menu, a sheet of the visit's, takes its Cancel press through the sheets over the page and closes; Escape closes it as well, and so does pulling the stick.
/// Regression: The visit's sheets drew inside its page and were not reported over it, so their presses were not routed as a sheet's.
/// Owner: app
#[test]
fn a_stick_files_menu_closes_by_cancel_escape_and_the_pull() {
    let kit = kit("menu", &[("note.txt", b"note".to_vec())]);
    let mut run = on_files(&kit);
    let open = |run: &mut Run| {
        run.touch_where(visit(|p| matches!(p, Visit::Menu(..))));
        assert_eq!(run.sheets(), 1, "the menu is up");
    };
    open(&mut run);
    run.touch_where(visit(|p| matches!(p, Visit::Cancel)));
    assert_eq!(run.sheets(), 0, "Cancel closes it");
    open(&mut run);
    key(&mut run, Key::Escape);
    assert_eq!(run.sheets(), 0, "Escape closes it");
    open(&mut run);
    run.fixtures
        .input(&[Scripted::Stick(StickId(Text::of("stick")), false)]);
    run.settle();
    run.rest();
    assert_eq!(run.sheets(), 0, "the pull takes it down");
}

/// Invariant: On the small panel In Faraday and On the stick stand under their tabs, one shown: with a stick in, On the stick is shown and In Faraday is one press away; a tab's press shows its card alone; the tab shown is kept while Files is left and come back to; the last stick going brings In Faraday and a stick arriving brings On the stick forward.
/// Regression: The stick's card stood under In Faraday on the small panel with no tabs, so a stick put in showed In Faraday's files and the stick's were a scroll away.
/// Owner: app
#[test]
fn the_small_panel_shows_one_card_under_its_tabs() {
    let kit = kit("tabs", &[("note.txt", b"note".to_vec())]);
    let mut run = on_files(&kit);
    let on_stick = visit(|p| matches!(p, Visit::Menu(..)));
    let in_faraday = visit(|p| matches!(p, Visit::FileMenu(_)));
    run.touch_where(visit(|p| matches!(p, Visit::Copy(_))));
    run.rest();
    assert!(drawn_where(&run, &on_stick) && !drawn_where(&run, &in_faraday));
    tab(&mut run, false);
    assert!(drawn_where(&run, &in_faraday) && !drawn_where(&run, &on_stick));
    go_to(
        &mut run,
        faraday_device::Page::Tools(faraday_tools_area::Page::Catalog),
        faraday_home::Place::Tools,
    );
    run.rest();
    open_files(&mut run);
    assert!(drawn_where(&run, &in_faraday), "In Faraday is kept");
    tab(&mut run, true);
    assert!(drawn_where(&run, &on_stick) && !drawn_where(&run, &in_faraday));
    let id = StickId(Text::of("stick"));
    run.fixtures.input(&[Scripted::Stick(id.clone(), false)]);
    run.settle();
    run.rest();
    open_files(&mut run);
    let files_rows = files_press(|f| matches!(f, FilesPress::Menu(_)));
    assert!(drawn_where(&run, &files_rows), "no stick: In Faraday");
    run.fixtures.input(&[Scripted::Stick(id, true)]);
    run.settle();
    run.rest();
    open_files(&mut run);
    assert!(
        drawn_where(&run, &on_stick),
        "a stick arriving: On the stick"
    );
}

/// Invariant: On the small panel with no stick in, the On the stick tab the person pressed stays shown while the clock runs on: only a change of the sticks moves the tab.
/// Regression: Files set the tab again on every fact the runtime sent, the clock's tick each second included, so On the stick pressed with no stick in turned back to In Faraday within a second.
/// Owner: app
#[test]
fn the_stick_tab_chosen_with_no_stick_in_stays_as_the_clock_runs() {
    let kit = kit("tick", &[("note.txt", b"note".to_vec())]);
    let mut run = on_files(&kit);
    run.touch_where(visit(|p| matches!(p, Visit::Copy(_))));
    run.rest();
    run.fixtures
        .input(&[Scripted::Stick(StickId(Text::of("stick")), false)]);
    run.settle();
    run.rest();
    open_files(&mut run);
    let files_rows = files_press(|f| matches!(f, FilesPress::Menu(_)));
    assert!(drawn_where(&run, &files_rows), "no stick: In Faraday");
    tab(&mut run, true);
    assert!(!drawn_where(&run, &files_rows), "On the stick is shown");
    for _ in 0..3 {
        run.fixtures.advance(1_000);
        run.settle();
    }
    run.rest();
    assert!(
        drawn_where(&run, files_press(|f| *f == FilesPress::Tab(false))),
        "the tabs stand"
    );
    assert!(
        !drawn_where(&run, &files_rows),
        "three seconds on, On the stick is still the card shown"
    );
}

/// Invariant: On a wide window with a stick in, In Faraday stands in the pair's left pane and On the stick at its right, both drawn with no tabs, and a press on each reaches its own: In Faraday's ⋮ opens Files' file menu, the stick file's ⋮ the visit's.
/// Regression: Both cards stood one under the other in the right column with the left pane empty.
/// Owner: app
#[test]
fn a_wide_window_holds_in_faraday_left_of_the_stick() {
    let kit = kit("wide", &[("note.txt", b"note".to_vec())]);
    let mut run = Run::start_kit(&kit.0, 1400, 900, 96);
    run.watch_text();
    open_files(&mut run);
    run.touch_where(visit(|p| matches!(p, Visit::Copy(_))));
    run.rest();
    let in_faraday = visit(|p| matches!(p, Visit::FileMenu(_)));
    let on_stick = visit(|p| matches!(p, Visit::Menu(..)));
    let left = spans(&run, &in_faraday);
    let right = spans(&run, &on_stick);
    assert!(!left.is_empty() && !right.is_empty());
    let left_end = left.iter().map(|s| s.1).max().unwrap_or(i32::MAX);
    let right_start = right.iter().map(|s| s.0).min().unwrap_or(0);
    assert!(left_end <= right_start, "{left:?} left of {right:?}");
    assert!(!drawn_where(
        &run,
        files_press(|f| matches!(f, FilesPress::Tab(_)))
    ));
    run.touch_where(&in_faraday);
    assert!(drawn_where(
        &run,
        files_press(|f| matches!(f, FilesPress::Details(_)))
    ));
    key(&mut run, Key::Escape);
    assert_eq!(run.sheets(), 0);
    run.touch_where(&on_stick);
    assert!(drawn_where(&run, visit(|p| matches!(p, Visit::DeleteOne))));
}
