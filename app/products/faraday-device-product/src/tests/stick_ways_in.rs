//! The ways in from a stick the pages draw, run whole by drawn presses: Add a key's Import a key
//! file, and a tool's Bring in from.

use faraday_stick_visit::Press as Visit;

use super::decode_ways::open_decode;
use super::stick_return::{on_add_a_key, to_home};
use super::stick_visit_routes::{kit, plug};
use super::{AppPress, Press, Run, files_press_visit};

/// Twelve words that read as a seed, as a key file holds them.
const WORDS: &str =
    "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";

/// Whether `press` is Add a key's Import a key file.
fn import_a_key_file(press: &Press) -> bool {
    matches!(
        press,
        Press::App(AppPress::Device(faraday_device::Press::Keys(
            faraday_keys_area::Press::AddKey(faraday_add_key::Press::Stick)
        )))
    )
}

/// Invariant: Add a key's Import a key file opens Files on the stick that is in, its Import brings the key file ticked, and once the stick is pulled the key is loaded and Wallets shows it; with no stick in, Add a key says to plug one in and draws no such button.
/// Regression: Add a key drew no way in from a stick, and a key file imported over it stayed in Files unloaded (main cd2e42596).
/// Owner: app
#[test]
fn add_a_keys_import_loads_the_key_file_at_the_pull() {
    let kit = kit("key-file", &[("key-words.txt", WORDS.as_bytes().to_vec())]);
    let mut run = Run::start_kit(&kit.0, 480, 640, 286);
    run.watch_text();
    run.rest();
    on_add_a_key(&mut run);
    run.touch_where(import_a_key_file);
    run.rest();
    let files = faraday_device::anchor(faraday_device::Page::FILES);
    assert_eq!(run.page(), (files.scope, files.n));
    // A seed's file is ticked by the person alone.
    run.touch_where(files_press_visit(|p| matches!(p, Visit::In(0))));
    run.touch_where(files_press_visit(|p| matches!(p, Visit::Copy)));
    run.rest();
    plug(&mut run, false);
    run.rest();
    let wallets = faraday_device::anchor(faraday_device::Page::WALLETS);
    assert_eq!(run.page(), (wallets.scope, wallets.n), "{:?}", run.texts());
    assert!(
        run.texts().iter().any(|t| t.contains("73c5da0a")),
        "the key of the file is loaded: {:?}",
        run.texts()
    );
}

/// Whether `press` is Decode's Bring in from.
fn decode_brings_in(press: &Press) -> bool {
    matches!(
        press,
        Press::App(AppPress::Device(faraday_device::Press::Signing(
            faraday_signing_area::Press::Decode(faraday_present::FlowPress::Own(
                faraday_decode::DecodePress::Stick
            ))
        )))
    )
}

/// Invariant: A tool's Bring in from names the stick that is in, opens Files on it, and the tool is shown again once the stick is pulled; with no stick in, no such button is drawn.
/// Regression: No page but Spend from a backup began a stick's visit, so a person left the tool for Files and the pull did not bring them back.
/// Owner: app
#[test]
fn decodes_bring_in_from_returns_to_decode_at_the_pull() {
    let kit = kit("bring-in", &[("note.txt", b"a note".to_vec())]);
    let mut run = Run::start_kit(&kit.0, 480, 640, 286);
    run.watch_text();
    run.rest();
    to_home(&mut run);
    open_decode(&mut run);
    let decode = run.page();
    run.touch_where(decode_brings_in);
    run.rest();
    let files = faraday_device::anchor(faraday_device::Page::FILES);
    assert_eq!(run.page(), (files.scope, files.n));
    plug(&mut run, false);
    assert_eq!(run.page(), decode, "back on Decode");
    assert!(
        !run.texts().iter().any(|t| t.starts_with("Bring in from")),
        "{:?}",
        run.texts()
    );
}
