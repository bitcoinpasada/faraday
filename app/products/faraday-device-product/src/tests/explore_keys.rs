//! Explore's keys, at the left of its card where the room holds both and over it where it does
//! not: the session pane's rows, filtered to the keys. Driven by drawn presses and read from the
//! text the page drew.
//!
//! A test here can take over a second in a debug build: it starts the whole app, some for each
//! window or case, and walks it press by press.

use faraday_addresses::ExplorePress;
use faraday_kernel::CodeOf;
use faraday_present::SessionPress;

use super::{ORDINARY, ORDINARY_TOO, Run, key_typed_on, open_keys_page, with_typed_at};
use crate::{AppPress, Press};

fn explore(p: ExplorePress) -> Press {
    Press::App(AppPress::Device(faraday_device::Press::Wallets(
        faraday_wallets_area::Press::Addresses(faraday_addresses::Press::Explore(p)),
    )))
}

fn explore_press(p: &Press) -> Option<&ExplorePress> {
    match p {
        Press::App(AppPress::Device(faraday_device::Press::Wallets(
            faraday_wallets_area::Press::Addresses(faraday_addresses::Press::Explore(e)),
        ))) => Some(e),
        _ => None,
    }
}

/// The presses of the key rows Explore's pane draws.
fn key_rows(run: &Run) -> Vec<Press> {
    run.runtime
        .hits()
        .iter()
        .filter(|h| {
            matches!(
                explore_press(&h.press),
                Some(ExplorePress::Row(SessionPress::Key(_)))
            )
        })
        .map(|h| h.press.clone())
        .collect()
}

/// Explore open over two keys, its text watched.
fn over_two_keys(size: (u16, u16, u16)) -> Run {
    let mut run = key_typed_on(with_typed_at(size, ORDINARY), ORDINARY_TOO);
    open_keys_page(&mut run, faraday_kernel::Tool::Explore);
    run.watch_text();
    run
}

/// What Explore reads out for the key it works on: the text of the page with its address row
/// brought into view.
fn reading(run: &mut Run) -> Vec<String> {
    let code = explore(ExplorePress::Code(CodeOf::Address));
    run.scroll_to(&code);
    run.rest();
    run.texts()
        .into_iter()
        .filter(|t| t.starts_with("bc1"))
        .collect()
}

/// Brings the pane's row `row` back into view, as a person scrolls up to it.
fn up_to(run: &mut Run, row: &Press) {
    run.wheel_until(&|p| p == row, -40);
}

/// Invariant: On a wide window Explore draws the session's keys as rows at the left of its card, one press each and none of the old key buttons in the card; a press on the other key's row makes Explore read out that key's address, and a press on the first row brings the first back.
/// Regression: Explore listed the keys itself as buttons in its card and stood alone with no pane beside it, or the pane's rows were drawn and a press on one did nothing to Explore.
/// Owner: app
#[test]
fn explore_beside_its_keys_works_on_the_key_pressed_on_a_wide_window() {
    let mut run = over_two_keys((1366, 768, 96));
    let rows = key_rows(&run);
    assert_eq!(rows.len(), 2, "both keys stand as rows in the pane");
    assert!(
        !run.runtime
            .hits()
            .iter()
            .any(|h| matches!(explore_press(&h.press), Some(ExplorePress::Key(_)))),
        "the card lists no key of its own"
    );
    let first = reading(&mut run);
    assert!(!first.is_empty(), "the address is read out");
    run.touch(&rows[1]);
    run.rest();
    let second = reading(&mut run);
    assert_ne!(first, second, "the other key reads out another address");
    run.touch(&rows[0]);
    run.rest();
    assert_eq!(
        reading(&mut run),
        first,
        "the first row brings the first key back"
    );
}

/// Invariant: Where Explore has one column the keys stand over its card as rows, only while the session holds more than one key; a press on the other key's row makes Explore read out that key.
/// Regression: The key buttons went from the card with no pane in their place on the small panel, so a session of two keys could not choose the one Explore reads, or a lone key drew a list with nothing to choose.
/// Owner: app
#[test]
fn explore_on_one_column_draws_its_keys_over_the_card_where_there_is_a_choice() {
    let mut run = over_two_keys((480, 640, 286));
    let rows = key_rows(&run);
    assert_eq!(rows.len(), 2, "both keys stand over the card");
    let first = reading(&mut run);
    up_to(&mut run, &rows[1]);
    run.touch(&rows[1]);
    run.rest();
    assert_ne!(
        reading(&mut run),
        first,
        "the other key reads out another address"
    );

    let mut alone = with_typed_at((480, 640, 286), ORDINARY);
    open_keys_page(&mut alone, faraday_kernel::Tool::Explore);
    assert!(key_rows(&alone).is_empty(), "one key offers no choice");
}
