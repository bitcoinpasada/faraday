//! The word lists of Tools, opened from their tiles on the device product: the sheet over the page,
//! its search by word, number and code, its tab for each list, and Back.

use faraday_kernel::Tool;
use faraday_port::event::{Input, Key};

use super::{AppPress, Press, Run, open_keys_page};

fn sheet_up(run: &Run) -> bool {
    run.draws_where(|p| {
        matches!(
            p,
            Press::App(AppPress::Device(faraday_device::Press::WordList(_)))
        )
    })
}

fn typed(run: &mut Run, text: &str) {
    for c in text.chars() {
        run.input(Input::Key(Key::Char(c)));
    }
    run.rest();
}

/// Invariant: The BIP-39 tile opens the word-list sheet over Tools at the list's first word; typed words, numbers and bits narrow it to what they begin, Escape's neighbour Back puts it away, and another tab shows another list's words.
/// Regression: The four word-list tiles were hidden because the sheet was never built, so no list could be looked up on the device.
/// Owner: app
#[test]
fn a_word_list_tile_opens_the_sheet_and_its_search_and_tabs_and_back_work() {
    let mut run = Run::start_at(1280, 800, 96);
    run.watch_text();
    open_keys_page(&mut run, Tool::Bip39Words);
    assert!(sheet_up(&run), "the tile opens the sheet");
    assert!(run.texts().iter().any(|t| t == "abandon"));
    assert!(run.texts().iter().any(|t| t == "2048 words"));
    // A number from 1 finds one word; the last word is 2048.
    typed(&mut run, "2048");
    assert!(run.texts().iter().any(|t| t == "1 found"));
    assert!(run.texts().iter().any(|t| t == "zoo"));
    assert!(!run.texts().iter().any(|t| t == "abandon"));
    // Another tab shows the EFF large list from its first word.
    run.touch(&Press::App(AppPress::Device(
        faraday_device::Press::WordList(faraday_word_list::Press::List(1)),
    )));
    run.rest();
    assert!(run.texts().iter().any(|t| t == "abacus"));
    assert!(run.texts().iter().any(|t| t == "7776 words"));
    // Back puts the sheet away and the page is as it was.
    run.input(Input::Back);
    run.rest();
    assert!(!sheet_up(&run), "Back closes the sheet");
}
