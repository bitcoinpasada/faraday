//! The vanity search against the loaded keys: its refusals, its find, the passphrase it names and what a lock wipes.

use faraday_app_test::{TestView, changed, seen};
use faraday_kernel::session::{self, Change};
use faraday_kernel::shared::{AnyChange, Done};
use faraday_kernel::{AtLock, Carried, Ctx, Ending, FactsChanged, Feature, FlowMsg, Gate, Notice};
use faraday_testkit::test_seeds;

use crate::{Dial, Out, Own, Press, Refusal, State, Step, Vanity};

fn started(view: &TestView) -> State {
    Vanity::start(&mut Carried::empty(), &view.ctx()).0
}

fn press(state: &mut State, cx: &Ctx<'_>, p: Press) -> Vec<Out> {
    seen(Vanity::update(state, FlowMsg::Own(Own::Press(p)), cx)).outs
}

fn own(state: &mut State, cx: &Ctx<'_>, m: Own) -> Vec<Out> {
    seen(Vanity::update(state, FlowMsg::Own(m), cx)).outs
}

/// Ticks until a search under way stops.
fn grind(state: &mut State, cx: &Ctx<'_>) {
    for _ in 0..4000 {
        if !state.inner().searching() {
            return;
        }
        let _ = Vanity::notice(state, &Notice::Facts(FactsChanged::Time), cx);
    }
}

/// The key loaded, the Account dial and Native SegWit chosen, one character typed after the fixed part.
fn ready(view: &TestView, c: char) -> State {
    let cx = view.ctx();
    let mut state = started(view);
    press(&mut state, &cx, Press::Dial(1));
    press(&mut state, &cx, Press::Script(2));
    own(&mut state, &cx, Own::Typed(c));
    state
}

/// Invariant: A character that cannot begin an address of the kind chosen is refused and not added, and Start with nothing after the fixed part is refused.
/// Regression: Any character was kept in the prefix, so a search for an address that cannot exist ran forever.
/// Owner: app
#[test]
fn the_prefix_takes_only_characters_an_address_can_have() {
    let view = TestView::device().with_key(test_seeds()[0]);
    let cx = view.ctx();
    let mut state = ready(&view, '1');
    let fixed = state.inner().prefix_text().len();
    assert_eq!(
        fixed, 4,
        "bech32 has no 1 after the separator, so none was added"
    );
    let refused = Vanity::refuses(&state, &FlowMsg::Forward, &cx.view);
    assert!(refused.is_none());
    let before = state.inner().at_step();
    let fx = seen(Vanity::update(&mut state, FlowMsg::Forward, &cx));
    assert!(fx.outs.is_empty());
    assert_eq!(before, Step::Prefix);
    assert!(!state.inner().searching());
}

/// Invariant: A search on the Account dial finds an address that begins with the characters typed, stops there, and a Stop before a find returns to the characters.
/// Regression: The search went on after a find, or Stop left the card on a search that was not running.
/// Owner: app
#[test]
fn a_search_finds_an_address_with_the_prefix_and_stops() {
    let view = TestView::device().with_key(test_seeds()[0]);
    let cx = view.ctx();
    let mut state = ready(&view, 'q');
    let typed = state.inner().prefix_text().to_string();
    own(&mut state, &cx, Own::Enter);
    assert!(state.inner().searching());
    assert_eq!(state.inner().at_step(), Step::Search);
    grind(&mut state, &cx);
    let found = state.inner().found_address().expect("a find").to_string();
    assert!(found.starts_with(&typed));
    assert!(!state.inner().searching());
    let mut other = ready(&view, 'q');
    own(&mut other, &cx, Own::Enter);
    press(&mut other, &cx, Press::Stop);
    assert_eq!(other.inner().at_step(), Step::Prefix);
}

/// Invariant: The passphrase dial is refused for a key that cannot turn it, and the press is the refusal's words.
/// Regression: The dial was taken for a key with no words, and a search began that could not find anything.
/// Owner: app
#[test]
fn the_passphrase_dial_is_refused_without_a_key_with_words() {
    let view = TestView::device();
    let state = started(&view);
    let refused = Vanity::refuses(
        &state,
        &FlowMsg::Own(Own::Press(Press::Dial(0))),
        &view.ctx().view,
    );
    assert!(matches!(
        refused,
        Some(faraday_kernel::FlowRefusal::Own(Refusal::NoWords))
    ));
    assert_eq!(Dial::ALL[0], Dial::Passphrase);
}

/// Invariant: A find on the Passphrase dial holds a suffix that shows only after the device check clears the gate it was asked under, another gate shows nothing, and a lock leaves nothing held.
/// Regression: The suffix of a find showed at once, or survived a lock for the next person.
/// Owner: app
#[test]
fn the_passphrase_suffix_shows_after_the_check_and_a_lock_wipes_it() {
    let view = TestView::device().with_key(test_seeds()[0]);
    let cx = view.ctx();
    let mut state = started(&view);
    press(&mut state, &cx, Press::Dial(0));
    press(&mut state, &cx, Press::Script(2));
    own(&mut state, &cx, Own::Typed('q'));
    own(&mut state, &cx, Own::Enter);
    grind(&mut state, &cx);
    assert!(state.inner().suffix_held());
    assert!(state.holds().typed);
    let outs = press(&mut state, &cx, Press::Show);
    let gate = match outs.as_slice() {
        [Out::Reveal(g)] => *g,
        _ => panic!("one reveal asked"),
    };
    own(&mut state, &cx, Own::Cleared(Gate::app(9)));
    assert!(!state.inner().suffix_shown());
    own(&mut state, &cx, Own::Cleared(gate));
    assert!(state.inner().suffix_shown());
    state.hide();
    assert!(!state.inner().suffix_shown());
    state.at_lock();
    assert!(!state.holds().any());
    assert!(!state.inner().suffix_held());
}

/// Invariant: Use on the Account dial asks the session to add the wallet at the account found, its answer ends the flow, and the answer to an earlier ask is dropped.
/// Regression: A late answer of an earlier Use ended the flow that began again.
/// Owner: app
#[test]
fn use_adds_the_wallet_and_a_late_answer_is_dropped() {
    let view = TestView::device().with_key(test_seeds()[0]);
    let cx = view.ctx();
    let mut state = ready(&view, 'q');
    own(&mut state, &cx, Own::Enter);
    grind(&mut state, &cx);
    let mut fx = seen(Vanity::update(
        &mut state,
        FlowMsg::Own(Own::Press(Press::Use)),
        &cx,
    ));
    assert_eq!(fx.changes.len(), 1);
    let (any, reply) = changed(fx.changes.remove(0));
    assert!(matches!(any, AnyChange::Session(Change::AddWallet(_))));
    let added = || {
        Done::Session(session::Done::AddWallet(Ok(
            faraday_kernel::WalletId::minted(0),
        )))
    };
    // Another begins again: the ask in flight is no longer the one awaited.
    press(&mut state, &cx, Press::Another);
    let (late, _) = reply(added());
    let fx = seen(Vanity::update(&mut state, late, &cx));
    assert!(fx.outs.is_empty());
    assert_eq!(state.inner().at_step(), Step::Dial);
    // The live ask's answer ends the flow.
    let mut state = ready(&view, 'q');
    own(&mut state, &cx, Own::Enter);
    grind(&mut state, &cx);
    let mut fx = seen(Vanity::update(
        &mut state,
        FlowMsg::Own(Own::Press(Press::Use)),
        &cx,
    ));
    let (_, reply) = changed(fx.changes.remove(0));
    let (done, _) = reply(Done::Session(session::Done::AddWallet(Ok(
        faraday_kernel::WalletId::minted(0),
    ))));
    let fx = seen(Vanity::update(&mut state, done, &cx));
    assert!(matches!(fx.outs.as_slice(), [Out::Leave(Ending::Finished)]));
}

/// Invariant: Use on the Passphrase dial of a key that has a passphrase of its own is refused, and nothing is asked of the session.
/// Regression: The suffix alone was added as the passphrase, so the key added was not the one whose address was found.
/// Owner: app
#[test]
fn use_refuses_a_key_with_a_passphrase_of_its_own() {
    let view = TestView::device()
        .with_key(test_seeds()[0])
        .with_passphrase_key(0, "TREZOR");
    let cx = view.ctx();
    let mut state = started(&view);
    let own_passphrase = cx
        .view
        .session
        .keys()
        .info(1)
        .expect("the passphrased key")
        .fingerprint;
    press(&mut state, &cx, Press::Key(own_passphrase));
    press(&mut state, &cx, Press::Dial(0));
    press(&mut state, &cx, Press::Script(2));
    own(&mut state, &cx, Own::Typed('q'));
    own(&mut state, &cx, Own::Enter);
    grind(&mut state, &cx);
    assert!(state.inner().found_address().is_some());
    let fx = seen(Vanity::update(
        &mut state,
        FlowMsg::Own(Own::Press(Press::Use)),
        &cx,
    ));
    assert!(fx.changes.is_empty());
}
