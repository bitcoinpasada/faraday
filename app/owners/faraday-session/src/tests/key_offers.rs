//! What a key's details offer, by the key: which tools a key is offered, and which it is not.

use faraday_app_test::TestView;
use faraday_kernel::Tool;
use faraday_kernel::session::{self, Change, Jobs};

use super::{add_seed, add_wallet, add_words, give, own_wallet, started, wallet_answer};
use crate::{Press, State, present};

/// The presses the details of the key offer, in order.
fn offered(state: &State, view: &TestView, key: faraday_kernel::KeyId) -> Vec<Press> {
    view.showing(|v, show| {
        present::details(state, &Press::Key(key), v, show, &Jobs::default())
            .expect("the key is held, so its details open")
            .offers
            .into_iter()
            .map(|o| o.press)
            .collect()
    })
}

fn has_tool(offers: &[Press], tool: Tool) -> bool {
    offers
        .iter()
        .any(|p| matches!(p, Press::Use(t, _) if *t == tool))
}

/// Invariant: A key held until its backup is written is offered neither Silent payments nor Sign a message, which would give out its address; a key that is not is offered both, Sign a message only once a single-key wallet of it is loaded.
/// Regression: Silent payments was offered for a key waiting for its backup, and its page made an address of it.
/// Owner: app
#[test]
fn a_key_held_for_its_backup_is_offered_no_address_of_its_own() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = started(&view);
    let key = add_words(&mut state, &cx, 1);
    let both = |state: &State| {
        let offers = offered(state, &view, key);
        (
            has_tool(&offers, Tool::Silent),
            has_tool(&offers, Tool::SignMessage),
        )
    };
    assert_eq!(both(&state), (true, false), "no wallet of the key yet");
    let policy = own_wallet(&state);
    assert!(wallet_answer(add_wallet(&mut state, &cx, 2, policy)).is_ok());
    assert_eq!(both(&state), (true, true));
    let _ = give(&mut state, &cx, 3, Change::Hold(session::Hold(key)));
    assert_eq!(both(&state), (false, false));
}

/// Invariant: A key is offered what it has: Scan my copy and the node key only with words, and its account key, as a code and as a file, only once a wallet writes one of it.
/// Regression: A key with no words was offered a copy to scan, or an account key was offered with no wallet to take it from.
/// Owner: app
#[test]
fn a_key_is_offered_its_words_and_its_account_key_only_where_it_has_them() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = started(&view);
    let words = add_words(&mut state, &cx, 1);
    let seed = add_seed(&mut state, &cx, 2, 7);
    let of = |state: &State, key| {
        let offers = offered(state, &view, key);
        let copy = offers.iter().any(|p| matches!(p, Press::ScanCopy(_)));
        let xpub = offers.iter().any(|p| matches!(p, Press::ShowXpub(_)));
        let file = offers.iter().any(|p| matches!(p, Press::XpubFile(_)));
        (copy, has_tool(&offers, Tool::LightningNode), xpub, file)
    };
    assert_eq!(of(&state, words), (true, true, false, false));
    assert_eq!(of(&state, seed), (false, false, false, false));
    let policy = own_wallet(&state);
    assert!(wallet_answer(add_wallet(&mut state, &cx, 3, policy)).is_ok());
    assert_eq!(of(&state, words), (true, true, true, true));
    assert_eq!(of(&state, seed), (false, false, false, false));
}
