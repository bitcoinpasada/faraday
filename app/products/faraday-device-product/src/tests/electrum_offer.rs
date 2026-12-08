//! The offer in a loaded key's details, as a person opens it: the key's row in the session pane,
//! its details, and an Electrum key's Load its Electrum wallet (`docs/INTEROP.md` §5).

use faraday_present::SessionPress;
use faraday_strings::EN;

use super::electrum_words::{SEGWIT, add, on_the_electrum_form};
use super::{ORDINARY, Run, session_press, with_typed_at};

fn is(want: fn(&SessionPress) -> bool) -> impl Fn(&crate::Press) -> bool {
    move |p| session_press(p).is_some_and(want)
}

fn key_row(s: &SessionPress) -> bool {
    matches!(s, SessionPress::Key(_))
}

fn offer(s: &SessionPress) -> bool {
    matches!(s, SessionPress::ElectrumWallet(_))
}

/// Invariant: An Electrum key's details, opened from its row in the session pane, offer Load its Electrum wallet, and pressing it adds Electrum's own wallet for the key ; a BIP-39 key's details do not offer it.
/// Regression: The offer is drawn for every key or for none, or its press is dropped on the way to Wallets, so a person who typed Electrum's words cannot reach the wallet Electrum makes for them.
/// Owner: app
#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "the product test reads the text the page drew"
)]
fn an_electrum_keys_details_offer_its_wallet_and_a_bip39_keys_do_not() {
    let mut run = on_the_electrum_form(Run::start_at(1280, 800, 96));
    add(&mut run, SEGWIT, "");
    run.touch_where(is(key_row));
    run.rest();
    assert!(
        run.texts()
            .iter()
            .any(|t| t == EN.forms_electrum_load_wallet),
        "the details offer Electrum's wallet: {:?}",
        run.texts()
    );
    let used = |run: &Run| run.texts().iter().any(|t| t == EN.sidebar_single_key);
    assert!(!used(&run), "no wallet is built on the key before");
    run.touch_where(is(offer));
    run.rest();
    assert!(
        used(&run),
        "Electrum's wallet for the words is added, and the key's details say it is used by it: {:?}",
        run.texts()
    );

    let mut bip39 = with_typed_at((1280, 800, 96), ORDINARY);
    bip39.watch_text();
    bip39.touch_where(is(key_row));
    bip39.rest();
    assert!(
        bip39.texts().iter().any(|t| t == EN.catalog_child_seeds),
        "a key's details are open: {:?}",
        bip39.texts()
    );
    assert!(
        !bip39
            .texts()
            .iter()
            .any(|t| t == EN.forms_electrum_load_wallet),
        "a BIP-39 key is not offered Electrum's wallet"
    );
}
