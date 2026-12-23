//! A held file's details in the session pane, as a person opens them: the row
//! pressed, an offer of the file's menu in Files pressed from the details.

use faraday_present::SessionPress as S;

use super::decode_ways::FINISHED;
use super::restore_load_wallet::on_files_with;
use super::{go_to, session_press};

const WIDE: (u16, u16, u16) = (1366, 768, 96);

fn is(want: fn(&S) -> bool) -> impl Fn(&crate::Press) -> bool {
    move |p| session_press(p).is_some_and(want)
}

fn at(page: faraday_device::Page) -> (&'static str, u32) {
    let a = faraday_device::anchor(page);
    (a.scope, a.n)
}

/// Invariant: A held file's row on Tools opens its details, which offer what the file's menu in Files offers, and the first offer takes the file to the same page as the row's own button: a finished transaction to Decode.
/// Regression: A held file's row opened nothing, so what Faraday does with the file was found only by way of Files.
/// Owner: app
#[test]
fn a_held_files_details_offer_its_menu_and_an_offer_opens_the_tool() {
    let mut run = on_files_with(WIDE, "paid.tx", FINISHED);
    run.watch_text();
    go_to(
        &mut run,
        faraday_device::Page::TOOLS,
        faraday_home::Place::Tools,
    );
    run.rest();
    assert!(!run.draws_where(is(|s| matches!(s, S::FileOffer(..)))));
    run.touch_where(is(|s| matches!(s, S::File(_))));
    run.rest();
    assert!(
        run.draws_where(is(|s| matches!(s, S::FileOffer(_, 0)))),
        "the details list the menu"
    );
    run.touch_where(is(|s| matches!(s, S::FileOffer(_, 0))));
    run.rest();
    let decode = faraday_device::Page::Signing(faraday_signing_area::Page::Decode);
    assert_eq!(run.page(), at(decode));
}
