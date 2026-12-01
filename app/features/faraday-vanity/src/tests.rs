//! The vanity search against the loaded keys: its refusals, its find, the passphrase it names and what a lock wipes.

use faraday_app_test::{TestView, changed, seen};
use faraday_kernel::session::{self, Change, PassphrasedKey};
use faraday_kernel::shared::{AnyChange, Done};
use faraday_kernel::{
    AtLock, Carried, Ctx, Ending, FactsChanged, Feature, FlowMsg, FlowRefusal, Gate, KeyId, Notice,
};
use faraday_port::event::Key;
use faraday_testkit::test_seeds;

use crate::state::ACCOUNT_SHARE;
use crate::{Answer, FieldMsg, Out, Own, Press, Refusal, State, Step, Vanity};

fn started(view: &TestView) -> State {
    Vanity::start(&mut Carried::empty(), &view.ctx()).0
}

fn press(state: &mut State, cx: &Ctx<'_>, p: Press) -> Vec<Out> {
    seen(Vanity::update(state, FlowMsg::Own(Own::Press(p)), cx)).outs
}

fn own(state: &mut State, cx: &Ctx<'_>, m: Own) -> Vec<Out> {
    seen(Vanity::update(state, FlowMsg::Own(m), cx)).outs
}

/// One key to the Characters field.
fn key(state: &mut State, cx: &Ctx<'_>, k: Key) -> Vec<Out> {
    own(state, cx, Own::Field(FieldMsg::Key(k)))
}

/// Characters typed into the Characters field, one key each.
fn type_chars(state: &mut State, cx: &Ctx<'_>, chars: &str) {
    for c in chars.chars() {
        key(state, cx, Key::Char(c));
    }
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
    key(&mut state, &cx, Key::Char(c));
    state
}

/// The same, on the Passphrase dial, and the search run to its find.
fn found_on_passphrase(view: &TestView) -> State {
    let cx = view.ctx();
    let mut state = started(view);
    press(&mut state, &cx, Press::Dial(0));
    press(&mut state, &cx, Press::Script(2));
    key(&mut state, &cx, Key::Char('q'));
    key(&mut state, &cx, Key::Enter);
    grind(&mut state, &cx);
    state
}

fn refused(state: &State, view: &TestView, m: Own) -> Option<Refusal> {
    match Vanity::refuses(state, &FlowMsg::Own(m), &view.ctx().view) {
        Some(FlowRefusal::Own(why)) => Some(why),
        _ => None,
    }
}

/// Invariant: A character that cannot begin an address of the kind chosen is refused with its reason and not added, the kind's fixed characters cannot be erased, and Start with nothing after the fixed part is drawn refused.
/// Regression: Any character was kept in the prefix, so a search for an address that cannot exist ran forever; or the fixed part could be typed over.
/// Owner: app
#[test]
fn the_prefix_takes_only_characters_an_address_can_have() {
    let view = TestView::device().with_key(test_seeds()[0]);
    let cx = view.ctx();
    let mut state = ready(&view, '1');
    assert_eq!(
        state.inner().prefix_text(),
        "bc1q",
        "bech32 has no 1 after the separator, so none was added"
    );
    assert!(matches!(
        state.inner().error,
        Some(Refusal::CannotStand('1'))
    ));
    key(&mut state, &cx, Key::Backspace);
    assert_eq!(state.inner().prefix_text(), "bc1q");
    assert!(matches!(
        refused(&state, &view, Own::Press(Press::Start)),
        Some(Refusal::TypeAtLeast)
    ));
    let _ = seen(Vanity::update(&mut state, FlowMsg::Forward, &cx));
    assert_eq!(state.inner().at_step(), Step::Prefix);
    assert!(!state.inner().searching());
    type_chars(&mut state, &cx, "q");
    assert_eq!(state.inner().prefix_text(), "bc1qq");
    key(&mut state, &cx, Key::Backspace);
    assert_eq!(state.inner().prefix_text(), "bc1q");
}

/// Invariant: A search on the Account dial finds an address that begins with the characters typed, stops there, and a Stop before a find returns to the characters; typing while it runs changes nothing.
/// Regression: The search went on after a find, Stop left the card on a search that was not running, or a key typed while it ran changed what it looked for.
/// Owner: app
#[test]
fn a_search_finds_an_address_with_the_prefix_and_stops() {
    let view = TestView::device().with_key(test_seeds()[0]);
    let cx = view.ctx();
    let mut state = ready(&view, 'q');
    let typed = state.inner().prefix_text().to_string();
    key(&mut state, &cx, Key::Enter);
    assert!(state.inner().searching());
    assert_eq!(state.inner().at_step(), Step::Search);
    key(&mut state, &cx, Key::Char('p'));
    assert_eq!(state.inner().prefix_text(), typed);
    grind(&mut state, &cx);
    let found = state.inner().found_address().expect("a find").to_string();
    assert!(found.starts_with(&typed));
    assert!(!state.inner().searching());
    let mut other = ready(&view, 'q');
    key(&mut other, &cx, Key::Enter);
    press(&mut other, &cx, Press::Stop);
    assert_eq!(other.inner().at_step(), Step::Prefix);
}

/// Invariant: The search tests a fixed share of candidates at each time notice, whatever the clock says between notices, so a runtime that sends one notice a second still searches.
/// Regression: The next budget was worked out from the gap between notices, which counts the idle second, so the search tested one candidate a second.
/// Owner: app
#[test]
fn a_notice_tests_its_share_however_far_apart_the_notices_are() {
    let at = |ms| TestView::device().with_key(test_seeds()[0]).with_now(ms);
    let first = at(0);
    let cx = first.ctx();
    let mut state = started(&first);
    press(&mut state, &cx, Press::Dial(1));
    press(&mut state, &cx, Press::Script(2));
    type_chars(&mut state, &cx, "qqq");
    key(&mut state, &cx, Key::Enter);
    for second in 1..=3u64 {
        let view = at(second * 1000);
        let _ = Vanity::notice(&mut state, &Notice::Facts(FactsChanged::Time), &view.ctx());
    }
    assert!(state.inner().searching());
    assert!(state.inner().tested >= 3 * ACCOUNT_SHARE);
}

/// Invariant: The passphrase dial is refused in Practice, and Start on it is drawn refused once no key is loaded to have words.
/// Regression: The dial was taken in Practice, and a search began that could not find anything.
/// Owner: app
#[test]
fn the_passphrase_dial_is_refused_without_a_key_with_words() {
    let practice = TestView::demo().with_key(test_seeds()[0]);
    let state = started(&practice);
    assert!(matches!(
        refused(&state, &practice, Own::Press(Press::Dial(0))),
        Some(Refusal::NoWords)
    ));
    // A key chosen without words after the dial was chosen: Start is drawn refused.
    let device = TestView::device().with_key(test_seeds()[0]);
    let mut state = started(&device);
    let cx = device.ctx();
    press(&mut state, &cx, Press::Dial(0));
    press(&mut state, &cx, Press::Script(2));
    key(&mut state, &cx, Key::Char('q'));
    assert!(refused(&state, &device, Own::Press(Press::Start)).is_none());
    let without = TestView::device();
    assert!(matches!(
        refused(&state, &without, Own::Press(Press::Start)),
        Some(Refusal::NoWords)
    ));
}

/// Invariant: A find on the Passphrase dial holds a suffix that shows only after the device check clears the gate it was asked under, another gate shows nothing, and a lock or leaving the flow leaves nothing held.
/// Regression: The suffix of a find showed at once, or survived a lock or the flow's end for the next person.
/// Owner: app
#[test]
fn the_passphrase_suffix_shows_after_the_check_and_a_lock_wipes_it() {
    let view = TestView::device().with_key(test_seeds()[0]);
    let cx = view.ctx();
    let mut state = found_on_passphrase(&view);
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
    let mut left = found_on_passphrase(&view);
    assert!(left.inner().suffix_held());
    let _ = Vanity::notice(&mut left, &Notice::Left, &cx);
    assert!(!left.inner().suffix_held());
    assert!(!left.holds().typed);
}

/// Invariant: Use on the Account dial asks the session to add the wallet at the account found, its answer ends the flow, and the answer to an earlier ask is dropped.
/// Regression: A late answer of an earlier Use ended the flow that began again.
/// Owner: app
#[test]
fn use_adds_the_wallet_and_a_late_answer_is_dropped() {
    let view = TestView::device().with_key(test_seeds()[0]);
    let cx = view.ctx();
    let mut state = ready(&view, 'q');
    key(&mut state, &cx, Key::Enter);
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
    key(&mut state, &cx, Key::Enter);
    grind(&mut state, &cx);
    let mut fx = seen(Vanity::update(
        &mut state,
        FlowMsg::Own(Own::Press(Press::Use)),
        &cx,
    ));
    let (_, reply) = changed(fx.changes.remove(0));
    let (done, _) = reply(added());
    let fx = seen(Vanity::update(&mut state, done, &cx));
    assert!(matches!(fx.outs.as_slice(), [Out::Leave(Ending::Finished)]));
}

/// Invariant: A key made with the passphrase found is held for its backup whenever the session says it added it, also when the flow was left while the session worked.
/// Regression: The hold was sent only for the answer of the live ask, so Done or Another while the key was made left it added and never held, its suffix nowhere else.
/// Owner: app
#[test]
fn a_key_the_passphrase_made_is_held_though_the_flow_was_left() {
    let view = TestView::device().with_key(test_seeds()[0]);
    let cx = view.ctx();
    let fingerprint = cx.view.session.keys().info(0).expect("the key").fingerprint;
    let mut state = found_on_passphrase(&view);
    let mut fx = seen(Vanity::update(
        &mut state,
        FlowMsg::Own(Own::Press(Press::Use)),
        &cx,
    ));
    assert_eq!(fx.changes.len(), 1);
    let (any, reply) = changed(fx.changes.remove(0));
    assert!(matches!(any, AnyChange::Session(Change::WithPassphrase(_))));
    // Done while the session works, and the flow ends.
    press(&mut state, &cx, Press::Done);
    let _ = Vanity::notice(&mut state, &Notice::Left, &cx);
    let (late, _) = reply(Done::Session(session::Done::WithPassphrase(Ok(
        PassphrasedKey {
            fingerprint,
            key: Some(KeyId::minted(0)),
        },
    ))));
    let fx = seen(Vanity::update(&mut state, late, &cx));
    assert_eq!(fx.changes.len(), 1);
    let (held, _) = changed(fx.changes.into_iter().next().expect("the hold"));
    assert!(matches!(held, AnyChange::Session(Change::Hold(_))));
}

/// Invariant: A find whose key waits for its backup shows no address in Your choices or on the card, only that it is to be backed up.
/// Regression: Your choices drew the whole address of a key that was never backed up.
/// Owner: app
#[test]
fn a_held_key_s_find_shows_no_address() {
    let held = TestView::device().with_key(test_seeds()[0]).with_held_key();
    let cx = held.ctx();
    let mut state = ready(&held, 'q');
    key(&mut state, &cx, Key::Enter);
    grind(&mut state, &cx);
    assert!(state.inner().found_address().is_some());
    assert!(matches!(
        faraday_kernel::StepFlow::answer(state.inner(), Step::Search),
        Some(Answer::BackUp)
    ));
    let open = TestView::device().with_key(test_seeds()[0]);
    let cx = open.ctx();
    let mut state = ready(&open, 'q');
    key(&mut state, &cx, Key::Enter);
    grind(&mut state, &cx);
    assert!(matches!(
        faraday_kernel::StepFlow::answer(state.inner(), Step::Search),
        Some(Answer::Address(_))
    ));
}

/// Invariant: Use on the Passphrase dial of a key that has a passphrase of its own is drawn refused, and nothing is asked of the session.
/// Regression: The suffix alone was added as the passphrase, so the key added was not the one whose address was found; and the refusal came after the press, from a control drawn enabled.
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
    key(&mut state, &cx, Key::Char('q'));
    key(&mut state, &cx, Key::Enter);
    grind(&mut state, &cx);
    assert!(state.inner().found_address().is_some());
    assert!(matches!(
        refused(&state, &view, Own::Press(Press::Use)),
        Some(Refusal::HasPassphrase)
    ));
    let fx = seen(Vanity::update(
        &mut state,
        FlowMsg::Own(Own::Press(Press::Use)),
        &cx,
    ));
    assert!(fx.changes.is_empty());
}

/// Invariant: Use says why when the wallet of a find cannot be made, instead of doing nothing.
/// Regression: A step of adding the wallet failing cleared the press and said nothing.
/// Owner: app
#[test]
fn use_says_why_when_the_wallet_cannot_be_made() {
    let view = TestView::device().with_key(test_seeds()[0]);
    let cx = view.ctx();
    let mut state = ready(&view, 'q');
    key(&mut state, &cx, Key::Enter);
    grind(&mut state, &cx);
    // The key is gone from the session by the time Use is pressed.
    let gone = TestView::device();
    let fx = seen(Vanity::update(
        &mut state,
        FlowMsg::Own(Own::Press(Press::Use)),
        &gone.ctx(),
    ));
    assert!(fx.changes.is_empty());
    assert!(matches!(state.inner().failed, Some(Refusal::NoKey)));
}

/// Invariant: A search that has tried every counter stops with the card saying so.
/// Regression: The search went on testing nothing after the last counter, with no reason shown.
/// Owner: app
#[test]
fn a_search_that_tried_every_counter_stops_and_says_so() {
    let view = TestView::device().with_key(test_seeds()[0]);
    let cx = view.ctx();
    let mut v = Vanity::new();
    v.reset_prefix(&cx);
    v.key = Some(cx.view.session.keys().info(0).expect("the key").fingerprint);
    v.running = true;
    v.cursor = 1 << 31;
    v.grind(&cx);
    assert!(!v.running);
    assert!(matches!(v.error, Some(Refusal::EveryCounter)));
}

/// Invariant: Enter in the Characters field starts the search, and a later press on the field, with Enter the field's last key, does not.
/// Regression: After Stop, a press on the field read the field's last key as Enter and started the search again.
/// Owner: app
#[test]
fn a_press_on_the_field_after_stop_does_not_start_the_search() {
    let view = TestView::device().with_key(test_seeds()[0]);
    let cx = view.ctx();
    let mut state = ready(&view, 'q');
    key(&mut state, &cx, Key::Enter);
    assert!(state.inner().searching());
    press(&mut state, &cx, Press::Stop);
    assert_eq!(state.inner().at_step(), Step::Prefix);
    press(
        &mut state,
        &cx,
        Press::Field(faraday_text_field::Press::Field),
    );
    assert!(!state.inner().searching());
    assert_eq!(state.inner().at_step(), Step::Prefix);
}

/// Invariant: Erasing a character of the fixed part from inside the prefix puts it back and names no character the person did not type.
/// Regression: The card said a character cannot stand that the person never typed, after a Backspace in the fixed part.
/// Owner: app
#[test]
fn erasing_into_the_fixed_part_names_no_character() {
    let view = TestView::device().with_key(test_seeds()[0]);
    let cx = view.ctx();
    let mut state = ready(&view, 'q');
    type_chars(&mut state, &cx, "x");
    assert_eq!(state.inner().prefix_text(), "bc1qqx");
    for _ in 0..4 {
        key(&mut state, &cx, Key::Left);
    }
    key(&mut state, &cx, Key::Backspace);
    assert_eq!(state.inner().prefix_text(), "bc1qqx");
    assert!(state.inner().error.is_none());
}

/// Invariant: A search started after a find looks past the counter of that find, so it does not find the same address again.
/// Regression: The next search began at zero and found the address the last one had.
/// Owner: app
#[test]
fn the_next_search_starts_after_the_last_find() {
    let view = TestView::device().with_key(test_seeds()[0]);
    let cx = view.ctx();
    let mut state = ready(&view, 'q');
    key(&mut state, &cx, Key::Enter);
    grind(&mut state, &cx);
    let first = state.inner().found.as_ref().expect("a find").counter;
    let _ = seen(Vanity::update(&mut state, FlowMsg::Open(Step::Prefix), &cx));
    assert_eq!(state.inner().at_step(), Step::Prefix);
    key(&mut state, &cx, Key::Enter);
    assert!(state.inner().searching());
    assert_eq!(state.inner().cursor, first + 1);
}

/// Invariant: Choosing the key, the dial or the kind of address again drops the find the earlier choice made.
/// Regression: A find stayed after an earlier choice changed, so Use added the wallet of a search that was not the one chosen.
/// Owner: app
#[test]
fn an_earlier_choice_drops_the_find() {
    let view = TestView::device().with_key(test_seeds()[0]);
    let cx = view.ctx();
    for change in [Press::Dial(1), Press::Script(1)] {
        let mut state = ready(&view, 'q');
        key(&mut state, &cx, Key::Enter);
        grind(&mut state, &cx);
        assert!(state.inner().found_address().is_some());
        press(&mut state, &cx, change);
        assert!(state.inner().found_address().is_none());
    }
}
