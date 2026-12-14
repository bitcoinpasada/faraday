//! The ? and the F1 key open the Guide at the step's own section, scrolled to it, in every flow
//! that names its steps (`docs/GUIDE-IN-APP.md` section 1.2).

use faraday_guide_sheet::Press as G;
use faraday_port::event::Key;
use faraday_present::FlowPress as F;
use faraday_seed_checks::Account;

use super::seed_compare::comparing;
use super::{Input, Run, codes, spend_press};
use crate::{AppPress, Page, Press};

fn guide(is: impl Fn(&G) -> bool) -> impl Fn(&Press) -> bool {
    move |p| {
        matches!(
            p,
            Press::App(AppPress::Device(faraday_device::Press::Guide(g))) if is(g)
        )
    }
}

/// Whether the guide stands: its sheet or pane (Close), or the strip at the foot (Expand).
fn guide_is_up(run: &Run) -> bool {
    run.draws_where(guide(|g| matches!(g, G::Close | G::Expand)))
}

/// F1 puts the sheet back to the strip it came from (as Done does) and a second F1 puts the strip
/// away.
fn put_away(run: &mut Run) {
    for _ in 0..2 {
        if guide_is_up(run) {
            run.input(Input::Key(Key::Help));
            run.rest();
        }
    }
}

/// Opens a guide that stands as the strip at the foot (a window too narrow for the pane) whole;
/// where it is already the pane or the sheet, nothing.
fn expand(run: &mut Run) {
    run.rest();
    if run.draws_where(guide(|g| matches!(g, G::Expand))) {
        run.touch_where(guide(|g| matches!(g, G::Expand)));
        run.rest();
    }
    run.rest();
}

/// Opens the Guide with the bar's ?, whole.
fn open_guide(run: &mut Run) {
    run.touch_where(guide(|g| matches!(g, G::Open(_))));
    expand(run);
}

/// Opens the Guide with the F1 key, whole.
fn help_key(run: &mut Run) {
    run.input(Input::Key(Key::Help));
    expand(run);
}

/// Puts the guide away with its Close.
fn close_guide(run: &mut Run) {
    run.touch_where(guide(|g| matches!(g, G::Close)));
    run.rest();
}

/// Home's Sign on the PSBT the device holds a key of: Spend, on its first card.
fn spend_opened() -> Run {
    let mut run = super::with_a_wallet_and_its_psbt_in_the_inbox();
    run.watch_text();
    run.touch(&Press::App(AppPress::Open(Page::Device(
        faraday_device::Page::Home,
    ))));
    run.touch_where(|p| {
        matches!(
            p,
            Press::App(AppPress::Device(faraday_device::Press::Home(
                faraday_home::Press::Sign(_)
            )))
        )
    });
    run.rest();
    run
}

/// Spend's Continue: the next card.
fn forward(run: &mut Run) {
    let forward = spend_press(|s| matches!(s, F::Forward(_)));
    run.bring_where(&forward);
    run.rest();
}

/// The first words of the Sign a transaction page's lead, which a section's opening scrolls past.
const SPEND_LEAD: &str = "Signing is one card per step";

/// Invariant: The ? on a seed check's Result card opens the Guide at the Result section, which is the first of the page's sections drawn when the window holds only part of the page.
/// Regression: The ? on a seed check's step opened the page from its top (a step with no declared section fell to the page's lead).
/// Owner: app
#[test]
fn the_guide_from_a_seed_checks_result_opens_at_its_result() {
    for size in [(480, 640, 286), (1280, 800, 160), (1920, 1080, 160)] {
        let mut run = comparing(size, Account::NativeSegwit);
        run.watch_text();
        open_guide(&mut run);
        assert!(guide_is_up(&run), "{size:?}: the guide is up");
        let seen = run.texts();
        assert!(
            seen.iter().any(|t| t == "Result"),
            "{size:?}: Result is drawn: {seen:?}"
        );
        if size.0 == 480 {
            // The Pi's sheet draws a part of the page, and the part begins at Result: the sections
            // above it are scrolled past.
            assert!(
                !seen.iter().any(|t| t == "Seed" || t == "Passphrase"),
                "{size:?}: opened at Result, not at the top: {seen:?}"
            );
        }
    }
}

/// Invariant: The ? on a Spend card opens the Guide at that card's section, and on a later card at that one's: the card's own section is in view, the page's lead text is not.
/// Regression: Spend named no section for its steps, so the ? opened the Sign a transaction page from its top whatever card the person was on.
/// Owner: app
#[test]
fn the_guide_from_a_spend_card_opens_at_that_cards_section() {
    let mut run = spend_opened();
    open_guide(&mut run);
    let seen = run.texts();
    assert!(
        seen.iter().any(|t| t == "Transaction") && !seen.iter().any(|t| t.starts_with(SPEND_LEAD)),
        "the first card is the transaction's: {seen:?}"
    );
    close_guide(&mut run);
    forward(&mut run);
    forward(&mut run);
    open_guide(&mut run);
    let later = run.texts();
    assert!(
        !later.iter().any(|t| t == "Transaction")
            && !later.iter().any(|t| t.starts_with(SPEND_LEAD)),
        "a later card opens at its own section, not the first card's: {later:?}"
    );
}

/// Invariant: F1 opens the Guide at the step's own section as the ? does, in the Guide's room as the window has it, and F1 again puts it away (a sheet back to its strip, the strip away).
/// Regression: The ? had no key, so a person with their hands on the keyboard had to find the bar's button.
/// Owner: app
#[test]
fn f1_opens_and_puts_away_the_guide_at_the_steps_section() {
    for size in [(480, 640, 286), (1280, 800, 160), (1920, 1080, 160)] {
        let mut run = comparing(size, Account::NativeSegwit);
        run.watch_text();
        assert!(!guide_is_up(&run), "{size:?}: not before");
        help_key(&mut run);
        assert!(guide_is_up(&run), "{size:?}: F1 opens the guide");
        let seen = run.texts();
        assert!(
            seen.iter().any(|t| t == "Result"),
            "{size:?}: at the step's section: {seen:?}"
        );
        if size.0 == 480 {
            assert!(
                !seen.iter().any(|t| t == "Seed" || t == "Passphrase"),
                "{size:?}: scrolled to it: {seen:?}"
            );
        }
        put_away(&mut run);
        assert!(!guide_is_up(&run), "{size:?}: F1 puts it away");
    }
}

/// Invariant: F1 opens the Guide at the step's section on Spend too, and with the cursor in a text field it still opens and types nothing.
/// Regression: F1 reached no screen, so no key opened the Guide.
/// Owner: app
#[test]
fn f1_opens_the_guide_from_spend_and_from_a_field() {
    let mut run = spend_opened();
    help_key(&mut run);
    assert!(guide_is_up(&run), "F1 on Spend");
    let seen = run.texts();
    assert!(
        seen.iter().any(|t| t == "Transaction"),
        "at Spend's card: {seen:?}"
    );

    // Add a key's words field has the cursor.
    let mut run = Run::start_at(1920, 1080, 160);
    run.watch_text();
    super::go_to(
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
    run.typed("aban");
    run.rest();
    help_key(&mut run);
    assert!(guide_is_up(&run), "F1 with a field focused");
}

/// Invariant: The ? on the TOTP codes page opens the Guide at that page, and the page's own title is drawn.
/// Regression: The codes page had no section of its own named, so the ? opened the contents.
/// Owner: app
#[test]
fn the_guide_from_the_codes_opens_the_codes_page() {
    let mut run = codes::at_the_codes(480, 640, 286);
    run.watch_text();
    open_guide(&mut run);
    assert!(guide_is_up(&run));
    let seen = run.texts();
    assert!(
        seen.iter().any(|t| t == "TOTP codes"),
        "the codes page: {seen:?}"
    );
}

/// Invariant: A word found in the bar's search opens the Guide in the room the window has for it: the strip at the foot where the window is too narrow for the pane (no sheet over the page until the strip is expanded), the pane beside the page where it holds one, and the word's definition is what shows, and stays after the next frames.
/// Regression: A word from the bar's search opened the guide as a modal sheet over a window that holds it as the strip, and the page's own section replaced the word on the pane's first frame.
/// Owner: app
#[test]
fn a_word_from_the_search_opens_in_the_windows_room_and_keeps_the_word() {
    use faraday_present::SearchPress as S;
    // The first words of the glossary entry for "Lock".
    let defines = |run: &Run| {
        run.texts()
            .iter()
            .any(|t| t.starts_with("Ends the session"))
    };
    for (size, strip) in [((1280, 800, 160), true), ((1920, 1080, 160), false)] {
        let mut run = Run::start_at(size.0, size.1, size.2);
        run.watch_text();
        super::open_tools(&mut run);
        super::type_words(&mut run, "lock");
        let word = super::results(&run)
            .into_iter()
            .find(|p| matches!(super::search_of(p), Some(S::Word(_))))
            .expect("a word result");
        run.touch(&word);
        run.rest();
        assert_eq!(run.sheets(), 0, "{size:?}: no sheet stands over the page");
        if strip {
            assert!(
                run.draws_where(guide(|g| matches!(g, G::Expand))),
                "{size:?}: the guide is the strip at the foot"
            );
            expand(&mut run);
        } else {
            assert!(guide_is_up(&run), "{size:?}: the pane stands");
        }
        assert!(defines(&run), "{size:?}: the word's definition shows");
        run.rest();
        run.rest();
        assert!(defines(&run), "{size:?}: the word stays on the next frames");
    }
}

/// Invariant: Home's Guide row on the Pi's small panel opens the Guide as the sheet over Home, at First start while nothing is loaded, and Done puts it away.
/// Regression: The row pressed nothing, or opened the guide as a pane or a strip the small panel has no room for.
/// Owner: app
#[test]
fn home_guide_row_on_the_small_panel_opens_the_sheet() {
    let mut run = Run::start();
    run.watch_text();
    run.touch_where(|p| {
        matches!(
            p,
            Press::App(AppPress::Device(faraday_device::Press::Home(
                faraday_home::Press::Guide
            )))
        )
    });
    run.rest();
    assert_eq!(run.sheets(), 1, "a sheet over Home, no pane or strip");
    assert!(
        run.texts().iter().any(|t| t == "First start"),
        "at First start: {:?}",
        run.texts()
    );
    close_guide(&mut run);
    assert_eq!(run.sheets(), 0, "Done puts it away");
}
