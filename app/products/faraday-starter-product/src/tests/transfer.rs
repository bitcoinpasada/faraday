//! The Starter's Transfer, from the Tools card: what a person does there and what they then see.

use std::path::Path;

use faraday_fixture_adapters::{Fixtures, Scripted};
use faraday_port::Text;
use faraday_port::event::Key;
use faraday_starter::Page;
use faraday_strings::EN;

use super::Run;
use crate::Press;

/// A seed of twelve words.
const SEED: &str =
    "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";

fn outside(p: faraday_starter::Press) -> impl Fn(&Press) -> bool {
    move |q| *q == Press::Outside(p.clone())
}

fn tools() -> impl Fn(&Press) -> bool {
    outside(faraday_starter::Press::Open(Page::Tools))
}

fn card() -> impl Fn(&Press) -> bool {
    outside(faraday_starter::Press::Tool(
        faraday_starter::Tool::Transfer,
    ))
}

fn transfer(p: faraday_transfer::Press) -> impl Fn(&Press) -> bool {
    outside(faraday_starter::Press::Transfer(p))
}

fn back_arrow() -> impl Fn(&Press) -> bool {
    outside(faraday_starter::Press::Back)
}

/// A run at Transfer, opened from the Tools destination's card.
fn at_transfer() -> Run {
    let mut run = Run::start();
    run.record_ink();
    run.touch_where(tools());
    run.touch_where(card());
    run
}

/// Invariant: Tools offers Transfer, whose Send text takes typed text and Paste's and shows it as codes, put away by Done, and Back and the Escape key each return to Tools.
/// Regression: The Starter's Tools drew only Blank templates, so a person could not send a text to Faraday from it.
/// Owner: app
#[test]
fn a_typed_text_is_shown_as_a_code_and_back_returns_to_tools() {
    let mut run = at_transfer();
    assert!(!run.on_screen_where(card()));
    run.fixtures.input(&[Scripted::Text(Text::of("hello"))]);
    run.settle();
    run.touch_where(transfer(faraday_transfer::Press::Show));
    run.touch_where(scan(faraday_scan::Press::QrDone));
    run.fixtures.clipboard("see you at the bakery");
    run.touch_where(transfer(faraday_transfer::Press::Paste));
    assert!(run.says("{}", "see you at the bakery"), "{:?}", run.texts());
    run.touch_where(back_arrow());
    assert!(run.on_screen_where(card()));
    run.touch_where(card());
    // Escape first leaves the text field the page opens in, then goes back (04 §12.6.7).
    run.key(Key::Escape);
    assert!(!run.on_screen_where(card()));
    run.key(Key::Escape);
    assert!(run.on_screen_where(card()));
}

/// A run at Transfer on a computer with a camera, whose Downloads folder holds `files`.
fn with_downloads(files: &[(&str, &[u8])]) -> Run {
    let mut fixtures = Fixtures::starter(Path::new(""));
    fixtures.camera(&["Camera"]);
    fixtures.downloads(files);
    let mut run = Run::start_with(fixtures);
    run.record_ink();
    run.touch_where(tools());
    run.touch_where(card());
    run
}

fn scan(p: faraday_scan::Press) -> impl Fn(&Press) -> bool {
    outside(faraday_starter::Press::Scan(p))
}

fn secrets(p: faraday_secrets::Press) -> impl Fn(&Press) -> bool {
    outside(faraday_starter::Press::Secrets(p))
}

/// The camera reads one code of `bytes`.
fn reads(run: &mut Run, bytes: &[u8]) {
    run.fixtures.camera_code(bytes);
    run.settle();
}

/// Invariant: A file of the Downloads folder pressed on Send is shown as codes, put away by Done and by Escape with Transfer still under it, and so is a file dropped on the window; an empty file shows none and its line names it.
/// Regression: Send listed the folder's files and a press on one did nothing.
/// Owner: app
#[test]
fn a_file_pressed_or_dropped_is_shown_as_codes() {
    let mut run = with_downloads(&[("notes.txt", b"lunch at noon"), ("empty.txt", b"")]);
    let done = scan(faraday_scan::Press::QrDone);
    run.touch_where(transfer(faraday_transfer::Press::Send(0)));
    assert!(run.on_screen_where(&done), "the file's codes");
    run.touch_where(&done);
    assert!(run.on_screen_where(transfer(faraday_transfer::Press::Receive)));
    run.fixtures.drop_file("notes.txt");
    run.settle();
    assert!(run.on_screen_where(&done), "the dropped file's codes");
    run.key(Key::Escape);
    assert!(!run.on_screen_where(&done));
    assert!(run.on_screen_where(transfer(faraday_transfer::Press::Receive)));
    run.touch_where(transfer(faraday_transfer::Press::Send(1)));
    assert!(!run.on_screen_where(&done));
    assert!(
        run.says(EN.transfer_is_empty, "empty.txt"),
        "{:?}",
        run.texts()
    );
}

/// Invariant: Receive saves each whole file the camera reads once, under a name of its own where its name is taken, says where, and goes on reading until Escape, which turns the camera off; a received seed is saved only past the hold, and Cancel there saves nothing.
/// Regression: The Starter had no Receive, so a file shown by Faraday could not be taken in; a seed's file saved without the hold (main 620d45068).
/// Owner: app
#[test]
fn receive_saves_each_file_once_and_a_secret_only_past_its_hold() {
    let mut run = with_downloads(&[("received-1.txt", b"another")]);
    run.touch_where(transfer(faraday_transfer::Press::Receive));
    assert!(run.fixtures.camera_running());
    for _ in 0..3 {
        reads(&mut run, b"lunch at noon");
    }
    assert_eq!(run.fixtures.saved(), ["received-1 (2).txt"]);
    assert_eq!(
        run.fixtures.download("received-1 (2).txt"),
        Some(&b"lunch at noon"[..])
    );
    assert!(
        run.says(EN.transfer_saved, "/downloads/received-1 (2).txt"),
        "{:?}",
        run.texts()
    );
    let seed = SEED.as_bytes();
    reads(&mut run, seed);
    assert!(run.on_screen_where(secrets(faraday_secrets::Press::Cancel)));
    reads(&mut run, b"read under the question");
    run.touch_where(secrets(faraday_secrets::Press::Cancel));
    assert_eq!(run.fixtures.saved().len(), 1, "a seed saved unasked");
    assert!(
        run.fixtures.camera_running(),
        "the scan ended with the question"
    );
    run.key(Key::Escape);
    assert!(!run.fixtures.camera_running());
    assert!(run.on_screen_where(transfer(faraday_transfer::Press::Receive)));

    run.touch_where(transfer(faraday_transfer::Press::Receive));
    reads(&mut run, seed);
    run.hold_where(secrets(faraday_secrets::Press::Hold));
    assert_eq!(
        run.fixtures.saved(),
        ["received-1 (2).txt", "received-3.txt"]
    );
    run.touch_where(scan(faraday_scan::Press::Cancel));
    assert!(!run.fixtures.camera_running());
    assert!(
        run.says(EN.transfer_saved_secret, "/downloads/received-3.txt"),
        "{:?}",
        run.texts()
    );
}

/// Invariant: A received file the computer refuses to save is said as Not saved with the reason, and the scan goes on for the next file.
/// Regression: A refused save was shown as Saving for ever, or as saved under a path that was never written.
/// Owner: app
#[test]
fn receive_says_a_save_the_computer_refuses() {
    let mut run = with_downloads(&[]);
    run.fixtures
        .saves_refused(Some(faraday_port::Failure::Unavailable));
    run.touch_where(transfer(faraday_transfer::Press::Receive));
    reads(&mut run, b"lunch at noon");
    assert!(run.fixtures.saved().is_empty());
    assert!(
        run.says(EN.transfer_not_saved, EN.fat_io),
        "{:?}",
        run.texts()
    );
    assert!(run.fixtures.camera_running());
    // Put right, the next file saves.
    run.fixtures.saves_refused(None);
    reads(&mut run, b"see you at the bakery");
    assert_eq!(run.fixtures.saved().len(), 1);
}

/// Invariant: Send refuses a file over what the envelope carries, unread, and says so with the size and the medium to carry it on; and says a file the computer could not read by its name and the reason.
/// Regression: A file too large or not readable was pressed and nothing was said.
/// Owner: app
#[test]
fn send_says_a_file_too_large_and_one_that_could_not_be_read() {
    let big = vec![7u8; 256 * 1024 + 1];
    let mut run = with_downloads(&[("big.bin", &big), ("notes.txt", b"lunch at noon")]);
    let done = scan(faraday_scan::Press::QrDone);
    run.touch_where(transfer(faraday_transfer::Press::Send(0)));
    assert!(
        !run.on_screen_where(&done),
        "a file over the most is not shown"
    );
    let larger = EN
        .transfer_larger_than
        .split("{}")
        .next()
        .unwrap_or_default();
    assert!(
        run.texts().iter().any(|t| t.starts_with(larger)),
        "{:?}",
        run.texts()
    );
    run.fixtures
        .reads_refused(Some(faraday_port::Failure::Unavailable));
    run.touch_where(transfer(faraday_transfer::Press::Send(1)));
    assert!(!run.on_screen_where(&done));
    let unread = Text::fill(EN.transfer_not_read, &["notes.txt", EN.fat_io]);
    assert!(
        run.texts().iter().any(|t| t == unread.as_str()),
        "{:?}",
        run.texts()
    );
}
