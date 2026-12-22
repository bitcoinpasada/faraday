//! What a person presses in Home's session pane goes where it says, and what Files offers for a
//! transaction follows the wallets loaded.

use faraday_files_area::{FilesPress, Offer};
use faraday_present::SessionPress as S;

use super::restore_load_wallet::{on_files_with, on_the_descriptions_slots, restore};
use super::restore_slot::onward;
use super::{files_press, home, session_press};

/// A window wide enough for Home's session pane.
const WIDE: (u16, u16, u16) = (1366, 768, 96);

/// Savings' description: three keys, none of them here.
const DESCRIPTION: &str = super::restore_load_wallet::DESCRIPTION;

/// Invariant: On Home, the session pane's Add a key, on the row of a wallet none of whose keys is here, opens Add a key, and the row of the files brought in opens Files.
/// Regression: Both were drawn as buttons and answered nothing from Home, Tools, Check and Wallets: the composite took only the presses it listed, and neither was listed.
/// Owner: app
#[test]
fn homes_pane_opens_add_a_key_and_files() {
    let mut run = on_files_with(WIDE, "savings.txt", DESCRIPTION);
    run.touch_where(files_press(|f| matches!(f, FilesPress::Menu(_))));
    run.touch_where(files_press(|f| {
        matches!(f, FilesPress::Offer(Offer::LoadWallet(_)))
    }));
    on_the_descriptions_slots(&mut run);
    onward(&mut run);
    run.hold(&restore(faraday_restore::Press::Confirm));
    type Is = fn(&S) -> bool;
    let pages: [(Is, faraday_device::Page); 2] = [
        (
            |s| matches!(s, S::AddKey(_)),
            faraday_device::Page::Keys(faraday_keys_area::Page::Entry),
        ),
        (|s| *s == S::Files, faraday_device::Page::FILES),
    ];
    for (press, page) in pages {
        home(&mut run);
        run.rest();
        run.touch_where(|p| session_press(p).is_some_and(press));
        run.rest();
        let at = faraday_device::anchor(page);
        assert_eq!(run.page(), (at.scope, at.n), "{:?}", run.texts());
    }
}

/// Invariant: With no wallet loaded that can sign it, a PSBT's menu in Files offers Check a signer and no Sign.
/// Regression: Files offered Sign for every PSBT, and the review it opened could sign nothing. (main 0ff5ce3f8)
/// Owner: app
#[test]
fn files_offers_no_sign_for_a_psbt_no_loaded_wallet_can_sign() {
    const PSBT: &str = include_str!("../../../../../tools/vectors/psbt/wallet-2of3.psbt");
    let mut run = on_files_with(WIDE, "spend.psbt", PSBT);
    run.touch_where(files_press(|f| matches!(f, FilesPress::Menu(_))));
    run.rest();
    let offers = |is: fn(&Offer) -> bool| {
        run.draws_where(files_press(
            move |f| matches!(f, FilesPress::Offer(o) if is(o)),
        ))
    };
    assert!(offers(|o| matches!(o, Offer::CheckSigner(_))));
    assert!(
        !offers(|o| matches!(o, Offer::Sign(_))),
        "{:?}",
        run.texts()
    );
}
