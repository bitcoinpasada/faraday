//! Add a key opened from Tools, as a person types on it: words typed there are kept, off the
//! screen, while the page is left, until a lock.

use faraday_port::event::{Input, Key};

use super::{Run, drawn_after_leaving_and_back, go_to};
use crate::{AppPress, Press};

/// Add a key opened from Tools with `words` typed on it.
fn typed_on_add_key(words: &str) -> Run {
    let mut run = Run::start();
    run.watch_text();
    go_to(
        &mut run,
        faraday_device::Page::Tools(faraday_tools_area::Page::Catalog),
        faraday_home::Place::Tools,
    );
    let tile = Press::App(AppPress::Device(faraday_device::Press::Tools(
        faraday_tools_area::Press::Catalog(faraday_kernel::Tool::AddKey),
    )));
    run.scroll_to(&tile);
    run.touch(&tile);
    run.rest();
    for c in words.chars() {
        run.input(Input::Key(Key::Char(c)));
    }
    run.rest();
    run
}

/// Invariant: Words typed on Add a key are not drawn while the person is away on Home, and are there again when they come back (kept until a lock).
/// Regression: Leaving Add a key emptied the words typed there, so the person coming back typed them again; or the page away drew them.
/// Owner: app
#[test]
fn leaving_add_a_key_keeps_the_words_typed_there() {
    let mut run = typed_on_add_key("leader kingd");
    let typed = run.texts();
    let (before, away, after) = drawn_after_leaving_and_back(&mut run, "kingd");
    assert!(before, "the words typed are drawn on the page: {typed:?}");
    assert!(!away, "the page away draws none of them");
    assert!(after, "the words are there when the page is shown again");
}

/// Whether a control of Add a key whose press `is` is drawn on the page.
fn add_key_draws(run: &Run, is: impl Fn(&faraday_add_key::Press) -> bool) -> bool {
    run.draws_where(|p| {
        matches!(
            p,
            Press::App(AppPress::Device(faraday_device::Press::Keys(
                faraday_keys_area::Press::AddKey(a)
            ))) if is(a)
        )
    })
}

/// Invariant: The device app offers none of Practice's aids on Add a key (Use a sample, Paste words, Use faraday), and a Ctrl+V on its words takes nothing from a clipboard: it has none.
/// Regression: Practice's aids reached the device app, so a sample or a pasted seed could be put in a screen that handles real keys.
/// Owner: app
#[test]
fn the_device_offers_no_sample_and_takes_no_paste_on_add_a_key() {
    let mut run = typed_on_add_key("");
    run.fixtures.clipboard(
        "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about",
    );
    run.input(Input::Key(Key::Paste));
    run.rest();
    for aid in [
        faraday_add_key::Press::Sample,
        faraday_add_key::Press::Paste,
        faraday_add_key::Press::UseFaraday,
    ] {
        assert!(
            !add_key_draws(&run, |a| *a == aid),
            "the device draws an aid of Practice's"
        );
    }
    assert!(
        !run.texts().iter().any(|t| t.contains("abandon")),
        "Ctrl+V put words in the grid of the device"
    );
}
