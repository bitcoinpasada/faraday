//! The ways in from a stick the pages draw, run whole by drawn presses: Add a key's Import a key
//! file, and a tool's Bring in from.

use faraday_bip85::Press as ChildKeys;
use faraday_keygen::Start;
use faraday_port::event::Input;
use faraday_present::FlowPress;
use faraday_stick_visit::Press as Visit;

use super::create_codex32::on_keys_from;
use super::decode_ways::open_decode;
use super::stick_return::{on_add_a_key, to_home};
use super::stick_visit_routes::{kit, plug};
use super::{
    AppPress, ORDINARY, Press, Run, create_press, drawn_at, files_press_visit, has, keys_press,
    open_keys_page, press_at,
};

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
    run.touch_where(files_press_visit(|p| matches!(p, Visit::In(..))));
    run.touch_where(files_press_visit(|p| matches!(p, Visit::Copy(_))));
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

/// Make a new wallet's Keys card for a single key backed up as codex32, New key's Start for its
/// slot and Type the words pressed: Add a key stands for the slot. The stick is out: one in holds
/// New key back.
fn add_a_key_for_the_slot(tag: &str, words: &str) -> (super::Kit, Run) {
    let kit = kit(tag, &[("key-words.txt", words.as_bytes().to_vec())]);
    let mut run = Run::start_kit(&kit.0, 480, 640, 286);
    run.watch_text();
    run.rest();
    plug(&mut run, false);
    to_home(&mut run);
    run.rest();
    let mut run = on_keys_from(run);
    let new_key = create_press(faraday_create::Press::KeyOnCard(0));
    run.scroll_to(&new_key);
    run.touch(&new_key);
    run.rest();
    run.input(Input::Back);
    run.rest();
    let words = Press::App(AppPress::Device(faraday_device::Press::Keys(
        faraday_keys_area::Press::KeyGen(faraday_present::FlowPress::Own(
            faraday_keygen::Press::Start(Start::Type(faraday_forms::Form::Words).index()),
        )),
    )));
    run.scroll_to(&words);
    run.touch(&words);
    run.rest();
    (kit, run)
}

/// The stick put in on Add a key, its key file ticked and imported, and the stick pulled.
fn import_and_pull(run: &mut Run) {
    plug(run, true);
    let files = faraday_device::anchor(faraday_device::Page::FILES);
    assert_eq!(
        run.page(),
        (files.scope, files.n),
        "Files is up on the stick"
    );
    run.touch_where(files_press_visit(|p| matches!(p, Visit::In(..))));
    run.touch_where(files_press_visit(|p| matches!(p, Visit::Copy(_))));
    run.rest();
    plug(run, false);
    run.rest();
}

/// Invariant: A key file imported from Make a new wallet's Add a key fills the slot it was opened for once the stick is pulled, and the wallet is made.
/// Regression: The key file's key was loaded into the session and the slot that asked for it stayed empty (main cd2e42596).
/// Owner: app
#[test]
fn a_key_file_imported_for_a_new_wallets_slot_fills_it_at_the_pull() {
    let (_kit, mut run) = add_a_key_for_the_slot("slot-filled", ORDINARY);
    import_and_pull(&mut run);
    let create = faraday_create::ANCHORS[0];
    assert_eq!(
        run.page(),
        (create.scope, create.n),
        "Make a new wallet is up again: {:?}",
        run.texts()
    );
    let descriptor = create_press(faraday_create::Press::Descriptor);
    run.scroll_to(&descriptor);
    assert!(
        has(&run, &descriptor),
        "the wallet is made of the file's key: {:?}",
        run.texts()
    );
}

/// Invariant: A slot whose Add a key was left for another page is no longer asked for: a key file imported later from Tools' Add a key loads the key and does not go to Make a new wallet.
/// Regression: The slot stayed asked for, so a later key file filled a slot the person had left (main cd2e42596).
/// Owner: app
#[test]
fn a_slot_left_for_another_page_takes_no_later_key_file() {
    let (_kit, mut run) = add_a_key_for_the_slot("slot-left", WORDS);
    to_home(&mut run);
    run.rest();
    on_add_a_key(&mut run);
    import_and_pull(&mut run);
    let wallets = faraday_device::anchor(faraday_device::Page::WALLETS);
    assert_eq!(run.page(), (wallets.scope, wallets.n), "{:?}", run.texts());
    assert!(run.texts().iter().any(|t| t.contains("73c5da0a")));
}

/// Invariant: A key file imported from the Add a key that Child keys' Key card opened brings the person back to that card once the stick is pulled, gone on with the file's key.
/// Regression: The key loaded and the person stood on Wallets, or on Child keys with the key unpicked.
/// Owner: app
#[test]
fn a_key_file_imported_for_child_keys_goes_back_there_at_the_pull() {
    let kit = kit(
        "child-keys",
        &[("key-words.txt", ORDINARY.as_bytes().to_vec())],
    );
    let mut run = Run::start_kit(&kit.0, 480, 640, 286);
    run.watch_text();
    run.rest();
    plug(&mut run, false);
    open_keys_page(&mut run, faraday_kernel::Tool::Bip85);
    let card = run.page();
    let own = |is: fn(&ChildKeys) -> bool| {
        keys_press(
            move |k| matches!(k, faraday_keys_area::Press::Bip85(FlowPress::Own(p)) if is(p)),
        )
    };
    assert!(!run.draws_where(own(|p| matches!(p, ChildKeys::Pick(_)))));
    run.touch_where(own(|p| *p == ChildKeys::AddKey));
    run.rest();
    import_and_pull(&mut run);
    assert_eq!(
        run.page(),
        card,
        "Child keys is up again: {:?}",
        run.texts()
    );
    assert!(
        run.draws_where(own(|p| matches!(p, ChildKeys::App(_)))),
        "gone on to Application with the file's key, the only one: {:?}",
        run.texts()
    );
}

/// The button whose words start with `words`, pressed where they are drawn, the page turned to
/// it; false where none is drawn.
fn presses_words(run: &mut Run, words: &str) -> bool {
    for _ in 0..40 {
        if let Some(line) = run.texts().into_iter().find(|t| t.starts_with(words)) {
            let (x, y, w, h) = drawn_at(run, &line).expect("the line was just drawn");
            let at = faraday_port::values::Point {
                x: x + w / 2,
                y: y + h / 2,
            };
            press_at(run, at);
            run.rest();
            return true;
        }
        run.wheel(40);
    }
    false
}

/// Invariant: A tool with nothing to work on offers Open Files, which opens Files with or without a stick in, and with one in Bring in from it, which opens Files on the stick and shows the tool again at the pull: Check an address, the Bitcoin Core import, the timestamp check, Check a multisig setup and Sign a transaction.
/// Regression: The tools said nothing of theirs was in Files and had no way there, and Sign a transaction refused its own Bring in from.
/// Owner: app
#[test]
fn a_tool_with_nothing_to_work_on_opens_files_and_brings_in_from_the_stick() {
    use faraday_kernel::Tool;
    let kit = kit("open-files", &[("note.txt", b"a note".to_vec())]);
    let files = faraday_device::anchor(faraday_device::Page::FILES);
    // Every tool is walked to its end, so a run names each one that fails.
    let mut wrong = Vec::new();
    for tool in [
        Tool::CheckAddress,
        Tool::ReadCoreWallet,
        Tool::CheckTimestamp,
        Tool::MultisigCheck,
        Tool::Sign,
    ] {
        let mut run = Run::start_kit(&kit.0, 480, 640, 286);
        run.watch_text();
        run.rest();
        to_home(&mut run);
        open_keys_page(&mut run, tool);
        let page = run.page();
        if !presses_words(&mut run, "Bring in from") || run.page() != (files.scope, files.n) {
            wrong.push((page, "Bring in from"));
            open_keys_page(&mut run, tool);
        }
        plug(&mut run, false);
        if run.page() != page || run.texts().iter().any(|t| t.starts_with("Bring in from")) {
            wrong.push((page, "back on the tool at the pull"));
        }
        if !presses_words(&mut run, "Open Files") || run.page() != (files.scope, files.n) {
            wrong.push((page, "Open Files"));
        }
    }
    assert!(wrong.is_empty(), "{wrong:?}");
}
