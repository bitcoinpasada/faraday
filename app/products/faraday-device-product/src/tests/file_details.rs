//! A held file's and a vault file's details in the session pane, as a person opens them: the row
//! pressed, an offer of the file's menu in Files pressed from the details.

use faraday_present::SessionPress as S;

use super::decode_ways::{FINISHED, with_inbox_bytes};
use super::restore_load_wallet::on_files_with;
use super::{Run, go_to, session_press};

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

/// Invariant: A locked vault file's row on Home opens the file's details, whose offers are the file's menu: the first is Unlock, which opens the vault owner's Unlock on that file.
/// Regression: A vault file had no details, so only Unlock was offered and nothing else a vault file's menu holds.
/// Owner: app
#[test]
fn a_locked_vault_files_details_offer_its_menu() {
    let vault = faraday_testkit::test_vault().unwrap_or_default();
    let mut run: Run = with_inbox_bytes(WIDE, &[("test.kdbx", vault)]);
    run.watch_text();
    run.rest();
    run.touch_where(is(|s| matches!(s, S::File(_))));
    run.rest();
    assert!(
        run.draws_where(is(|s| matches!(s, S::FileOffer(..)))),
        "the vault file's menu is listed"
    );
    run.touch_where(is(|s| matches!(s, S::FileOffer(_, 0))));
    run.rest();
    let unlock = faraday_vaults::ANCHORS[1];
    assert_eq!(run.page(), (unlock.scope, unlock.n));
}
