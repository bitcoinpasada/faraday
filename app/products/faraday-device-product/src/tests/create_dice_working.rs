//! Make a new wallet's key making from dice: the bar's ? opens the Guide at "How dice make your
//! words", and a word pressed opens the word list. What the working shows is `dice_working`'s, New
//! key's: both draw the same part.

use faraday_create::{NewKind, Press as C};
use faraday_key_making::{Press as M, Way};

use super::{Run, create_press};
use crate::{AppPress, Press};

/// A press on Make a new wallet's key making.
fn making(m: M) -> Press {
    create_press(C::Making(m))
}

/// Make a new wallet opened on a display of `size`, a single key backed up as words, twelve words
/// and `way` chosen under Other ways: the pad is up.
pub(super) fn card_way(size: (u16, u16, u16), way: Way) -> Run {
    let mut run = Run::start_at(size.0, size.1, size.2);
    run.touch(&Press::App(AppPress::Device(faraday_device::Press::Home(
        faraday_home::Press::Make,
    ))));
    for press in [
        C::Vault(faraday_present::vault_first::VaultPress::No),
        C::Kind(NewKind::NativeSegwit.index()),
        C::Backup(faraday_forms::Form::Words.code()),
        C::Making(M::Words(12)),
        C::OtherWays,
        C::Making(M::Way(way.index())),
    ] {
        run.rest();
        run.touch(&create_press(press));
    }
    run.rest();
    run.watch_text();
    run
}

/// Invariant: The bar's ? on Make a new wallet's dice step opens the Guide at "How dice make your words", in view as it opens, on the Pi's panel.
/// Regression: The bar's ? opens "Make a new wallet"'s Keys section, where the dice's rules are not.
/// Owner: app
#[test]
fn the_bars_guide_on_the_wallets_dice_opens_how_dice_make_your_words() {
    const SECTION: &str = "How dice make your words";
    let mut run = card_way((480, 640, 286), Way::DiceWords);
    run.typed("3");
    run.rest();
    assert!(!run.page_lines().iter().any(|t| t == SECTION), "not before");
    run.touch_where(|p| {
        matches!(
            p,
            Press::App(AppPress::Device(faraday_device::Press::Guide(
                faraday_guide_sheet::Press::Open(_)
            )))
        )
    });
    run.rest();
    let seen = run.texts();
    assert!(
        seen.iter().any(|t| t == SECTION),
        "the Guide opens at its dice section: {seen:?}"
    );
}

/// Invariant: A word of Words so far on Make a new wallet's card, touched, opens the BIP-39 list at that word on the Pi's panel; Close puts the list away and Words so far stand as they were.
/// Regression: The list's sheet closes Words so far as it rises, so nothing shows when a word is pressed on Make a new wallet's card, or closing the list leaves Words so far gone.
/// Owner: app
#[test]
fn a_word_pressed_on_the_wallets_card_opens_the_word_list() {
    let mut run = card_way((480, 640, 286), Way::DiceWords);
    run.typed("444444");
    run.rest();
    let page = making(M::WordsPage(true));
    run.scroll_to(&page);
    run.touch(&page);
    run.rest();
    run.touch(&making(M::List(Some(2047))));
    // The sheet rises and the list glides to the word: a second's rest.
    run.rest();
    run.rest();
    let listed = |run: &Run| run.texts().iter().any(|t| t == "11111111111");
    assert!(listed(&run), "zoo at its place: {:?}", run.texts());
    run.touch(&making(M::List(None)));
    run.rest();
    assert!(!listed(&run), "closed");
    assert!(
        run.page_lines()
            .iter()
            .any(|t| t == "= 2047 \u{b7} word 2048 of the list"),
        "Words so far as they were: {:?}",
        run.texts()
    );
}
