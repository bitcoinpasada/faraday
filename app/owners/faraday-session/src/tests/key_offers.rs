//! What a key's details offer, by the key: which tools a key is offered, and which it is not.

use faraday_app_test::TestView;
use faraday_kernel::Tool;
use faraday_kernel::session::{self, Change, Jobs};

use super::{add_words, give, started};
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

/// Invariant: A key's details offer Explore, Child seeds, Convert, Vanity, Silent payments, the Krux code and the node key, then a wallet, a multisig and Restore with it; none of those the key cannot be used for is left out wrongly.
/// Regression: A key's details offered only Back up this key and Electrum's wallet, twelve of main's tools short.
/// Owner: app
#[test]
fn a_key_of_twelve_words_is_offered_every_tool_and_the_wallets() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = started(&view);
    let key = add_words(&mut state, &cx, 1);
    let offers = offered(&state, &view, key);
    for tool in [
        Tool::Explore,
        Tool::Bip85,
        Tool::Convert,
        Tool::KruxCode,
        Tool::Vanity,
        Tool::Silent,
        Tool::LightningNode,
    ] {
        assert!(has_tool(&offers, tool), "{tool:?} is offered");
    }
    assert!(offers.iter().any(|p| matches!(p, Press::MakeWallet(_))));
    assert!(offers.iter().any(|p| matches!(p, Press::MultisigWith(_))));
    assert!(offers.iter().any(|p| matches!(p, Press::RestoreWith(_))));
    assert!(
        !has_tool(&offers, Tool::SignMessage),
        "no wallet of the key yet"
    );
}

/// Invariant: A key held until its backup is written is not offered Silent payments, which would hold its address.
/// Regression: Silent payments was offered for a key waiting for its backup, and its page made an address of it.
/// Owner: app
#[test]
fn a_key_held_for_its_backup_is_not_offered_silent_payments() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = started(&view);
    let key = add_words(&mut state, &cx, 1);
    let _ = give(&mut state, &cx, 2, Change::Hold(session::Hold(key)));
    let offers = offered(&state, &view, key);
    assert!(!has_tool(&offers, Tool::Silent));
    assert!(has_tool(&offers, Tool::Explore), "the other tools stand");
}
