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
