//! The vanity search against the loaded keys: its refusals, its find, the passphrase it names and what a lock wipes.

use faraday_app_test::{Seen, TestView, changed, seen};
use faraday_kernel::reveal::Answer as Cleared;
use faraday_kernel::session::{self, Change, SearchFound, Searched};
use faraday_kernel::shared::{AnyChange, Done};
use faraday_kernel::{
    AtLock, Carried, ChangeReply, Ctx, Ending, Feature, FlowMsg, FlowRefusal, Gate, KeyId, Notice,
    Onward,
};
use faraday_keys::Refusal as KeysRefusal;
use faraday_port::Text;
use faraday_port::event::Key;
use faraday_testkit::test_seeds;
use faraday_text::secret::SecretText;

use crate::{Answer, FieldMsg, Msg, Out, Own, Press, Refusal, State, Step, Vanity};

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

type Reply = ChangeReply<Msg>;

/// One key loaded, which the session names by a handle.
fn view() -> TestView {
    TestView::device().with_key(test_seeds()[0])
}

/// The same key waiting for its backup.
fn held_view() -> TestView {
    view().with_held_key()
}

fn handle(view: &TestView) -> KeyId {
    view.ctx().view.session.key_ids()[0]
}

/// What a find says: its counter and the suffix of the passphrase dial.
fn found_done(counter: u64, suffix: &str) -> Done {
    Done::Session(session::Done::Search(Searched::Found(SearchFound {
        counter,
        account: 0,
        address: Text::of("bc1qqfound"),
        suffix: SecretText::of(suffix),
    })))
}

fn answer(state: &mut State, cx: &Ctx<'_>, reply: Reply, done: Done) -> Seen<Msg, Out> {
    let (m, _) = reply(done);
    seen(Vanity::update(state, m, cx))
}

/// Enter in the field: the one change it asks of the session.
fn enter(state: &mut State, cx: &Ctx<'_>) -> (AnyChange, Reply) {
    let mut fx = seen(Vanity::update(
        state,
        FlowMsg::Own(Own::Field(FieldMsg::Key(Key::Enter))),
        cx,
    ));
    assert_eq!(fx.changes.len(), 1);
    changed(fx.changes.remove(0))
}

/// The search asked, and its find answered.
fn searched(state: &mut State, cx: &Ctx<'_>, counter: u64, suffix: &str) {
    let (_, reply) = enter(state, cx);
    answer(state, cx, reply, found_done(counter, suffix));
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

/// The same, on the Passphrase dial, and the search answered with a find.
fn found_on_passphrase(view: &TestView) -> State {
    let cx = view.ctx();
    let mut state = started(view);
    press(&mut state, &cx, Press::Dial(0));
    press(&mut state, &cx, Press::Script(2));
    key(&mut state, &cx, Key::Char('q'));
    searched(&mut state, &cx, 6, "ZZ");
    state
}

/// The refusal the Search Continue is drawn with (what Continue would be refused with), if any.
fn start_refused(state: &State, view: &TestView) -> Option<Refusal> {
    match faraday_kernel::StepFlow::onward(state.inner(), &view.ctx().view) {
        Onward::Refused(why) => Some(why),
        _ => None,
    }
}

fn refused(state: &State, view: &TestView, m: Own) -> Option<Refusal> {
    match Vanity::refuses(state, &FlowMsg::Own(m), &view.ctx().view) {
        Some(FlowRefusal::Own(why)) => Some(why),
        _ => None,
    }
}

/// Invariant: A character that cannot begin an address of the kind chosen is refused with its reason and not added, the kind's fixed characters cannot be erased, the caret stays after them so Home and a character typed go after them, and Start with nothing after the fixed part is drawn refused.
/// Regression: Any character was kept in the prefix, so a search for an address that cannot exist ran forever; or the fixed part could be typed over, or the caret went into it so what was typed there was refused.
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
        start_refused(&state, &view),
        Some(Refusal::TypeAtLeast)
    ));
    let _ = seen(Vanity::update(&mut state, FlowMsg::Forward, &cx));
    assert_eq!(state.inner().at_step(), Step::Prefix);
    assert!(!state.inner().searching());
    type_chars(&mut state, &cx, "q");
    assert_eq!(state.inner().prefix_text(), "bc1qq");
    key(&mut state, &cx, Key::Backspace);
    assert_eq!(state.inner().prefix_text(), "bc1q");
    // The caret stays after the fixed part: Home and a character typed go after `bc1q`.
    type_chars(&mut state, &cx, "x");
    key(&mut state, &cx, Key::Home);
    type_chars(&mut state, &cx, "q");
    assert_eq!(state.inner().prefix_text(), "bc1qqx");
    assert!(state.inner().error.is_none());
}

/// Invariant: Start asks the session's search job once for the key, dial, kind, prefix and first counter chosen, a find answers it and stops the search, a Stop answers nothing more and tells the job to stop, and the find of a stopped search is dropped.
/// Regression: The search ground inline on time notices, so it could not be stopped in the session and a late find of a stopped search showed.
/// Owner: app
#[test]
fn a_search_asks_the_job_and_a_stop_drops_its_late_find() {
    let view = view();
    let cx = view.ctx();
    let mut state = ready(&view, 'q');
    let typed = state.inner().prefix_text().to_string();
    let (any, reply) = enter(&mut state, &cx);
    let AnyChange::Session(Change::Search(ask)) = any else {
        panic!("a search asked");
    };
    assert_eq!(ask.key, handle(&view));
    assert_eq!(ask.prefix.as_str(), typed);
    assert_eq!(ask.from, 0);
    assert!(state.inner().searching());
    assert_eq!(state.inner().at_step(), Step::Search);
    key(&mut state, &cx, Key::Char('p'));
    assert_eq!(state.inner().prefix_text(), typed);
    // Stop: the job is told, the card returns to the characters, the late find is dropped.
    let mut fx = seen(Vanity::update(
        &mut state,
        FlowMsg::Own(Own::Press(Press::Stop)),
        &cx,
    ));
    assert_eq!(fx.changes.len(), 1);
    let (stop, _) = changed(fx.changes.remove(0));
    assert!(matches!(stop, AnyChange::Session(Change::StopSearch(_))));
    assert!(!state.inner().searching());
    assert_eq!(state.inner().at_step(), Step::Prefix);
    answer(&mut state, &cx, reply, found_done(3, ""));
    assert!(state.inner().found_address().is_none());
    // A search that is answered finds the address and ends.
    let (_, reply) = enter(&mut state, &cx);
    answer(&mut state, &cx, reply, found_done(3, ""));
    assert_eq!(state.inner().found_address(), Some("bc1qqfound"));
    assert!(!state.inner().searching());
}

/// Invariant: Each answer of the job that is no find ends the search with its own reason: every counter tried, no key, and no words or Practice on the passphrase dial.
/// Regression: A search answered with no find stayed on the running card for ever, or an answer named the wrong reason (no key said as no words, Practice said as no key).
/// Owner: app
#[test]
fn an_answer_with_no_find_ends_the_search_with_its_reason() {
    let view = view();
    let cx = view.ctx();
    let ended = |dial: u8, done: Searched| {
        let mut state = started(&view);
        press(&mut state, &cx, Press::Dial(dial));
        press(&mut state, &cx, Press::Script(2));
        key(&mut state, &cx, Key::Char('q'));
        let (_, reply) = enter(&mut state, &cx);
        answer(
            &mut state,
            &cx,
            reply,
            Done::Session(session::Done::Search(done)),
        );
        assert!(!state.inner().searching());
        state
    };
    assert!(matches!(
        ended(1, Searched::Exhausted).inner().error,
        Some(Refusal::EveryCounter)
    ));
    assert!(matches!(
        ended(1, Searched::NoKey).inner().error,
        Some(Refusal::NoKey)
    ));
    assert!(matches!(
        ended(0, Searched::NoKey).inner().error,
        Some(Refusal::NoWords)
    ));
    assert!(matches!(
        ended(0, Searched::Practice).inner().error,
        Some(Refusal::Practice)
    ));
}

/// Invariant: A lock or leaving the flow while a search runs drops it: the job is told to stop and its late find shows nothing.
/// Regression: A search ground on after the flow was left and its find, with a suffix, appeared in the next flow.
/// Owner: app
#[test]
fn leaving_the_flow_stops_the_search_and_drops_its_find() {
    let view = view();
    let cx = view.ctx();
    let mut state = started(&view);
    press(&mut state, &cx, Press::Dial(0));
    press(&mut state, &cx, Press::Script(2));
    key(&mut state, &cx, Key::Char('q'));
    let (_, reply) = enter(&mut state, &cx);
    let mut fx = seen(Vanity::notice(&mut state, &Notice::Left, &cx));
    assert_eq!(fx.changes.len(), 1);
    let (stop, _) = changed(fx.changes.remove(0));
    assert!(matches!(stop, AnyChange::Session(Change::StopSearch(_))));
    answer(&mut state, &cx, reply, found_done(1, "QQ"));
    assert!(state.inner().found_address().is_none());
    assert!(!state.inner().suffix_held());
}

/// Invariant: In Practice the passphrase dial is drawn refused, and a press on it says it is not available in Practice and leaves the dial card as it was; Start on it is drawn refused once no key is loaded to have words.
/// Regression: The dial was taken in Practice, and a search began that could not find anything.
/// Owner: app
#[test]
fn the_passphrase_dial_is_refused_without_a_key_with_words() {
    let practice = TestView::demo().with_key(test_seeds()[0]);
    let mut state = started(&practice);
    let cx = practice.ctx();
    let at = faraday_kernel::StepFlow::at(state.inner());
    assert_eq!(
        dial_offered(&state, &practice),
        Some(false),
        "the dial is drawn refused"
    );
    let fx = seen(faraday_kernel::route::<Vanity>(
        &mut state,
        FlowMsg::Own(Own::Press(Press::Dial(0))),
        &cx,
    ));
    let words = fx
        .refused
        .first()
        .map(|n| faraday_app_test::with_show(|show| n.words(show)));
    assert!(
        matches!(words, Some(faraday_kernel::Line::Fixed(t)) if t == faraday_strings::EN.practice_refused),
        "the press says Practice refuses it"
    );
    assert_eq!(
        faraday_kernel::StepFlow::at(state.inner()),
        at,
        "the press changed nothing"
    );
    // A key chosen without words after the dial was chosen: Start is drawn refused.
    let device = TestView::device().with_key(test_seeds()[0]);
    let mut state = started(&device);
    let cx = device.ctx();
    press(&mut state, &cx, Press::Dial(0));
    press(&mut state, &cx, Press::Script(2));
    key(&mut state, &cx, Key::Char('q'));
    assert!(start_refused(&state, &device).is_none());
    let without = TestView::device();
    assert!(matches!(
        start_refused(&state, &without),
        Some(Refusal::NoWords)
    ));
}

/// Whether the dial card draws the dial at `i` offered (true) or refused (false); none where it
/// draws no such button.
fn dial_offered(state: &State, view: &TestView) -> Option<bool> {
    use faraday_organisms::Offered;
    use faraday_organisms::content::Block;
    use faraday_present::{FlowPress, ShowFlow};
    let cx = view.ctx();
    faraday_app_test::with_show(|show| {
        ShowFlow::card(state.inner(), &cx.view, show)
            .0
            .into_iter()
            .find_map(|b| match b {
                Block::Buttons(buttons) => buttons.into_iter().find_map(|b| match b.offered {
                    Offered::Yes(FlowPress::Own(Press::Dial(0))) => Some(true),
                    Offered::Refused(FlowPress::Own(Press::Dial(0)), _) => Some(false),
                    _ => None,
                }),
                _ => None,
            })
    })
}

/// The suffix as the search card draws it, and what its Show (or Hide) sends where offered.
fn drawn_suffix(state: &State, cx: &Ctx<'_>) -> (String, Option<Press>) {
    use faraday_organisms::content::Block;
    use faraday_organisms::{Offered, RevealForm};
    use faraday_present::{FlowPress, ShowFlow};
    faraday_app_test::with_show(|show| {
        ShowFlow::card(state.inner(), &cx.view, show)
            .0
            .into_iter()
            .find_map(|b| match b {
                Block::Reveal(m) => Some((
                    m.rows()
                        .next()
                        .map(|(_, v)| v.to_owned())
                        .unwrap_or_default(),
                    match m.form() {
                        RevealForm::Button {
                            offered: Offered::Yes(FlowPress::Own(p)),
                            ..
                        } => Some(p.clone()),
                        _ => None,
                    },
                )),
                _ => None,
            })
    })
    .unwrap_or_else(|| panic!("the find draws its suffix"))
}

/// A new find on the Passphrase dial, the key picked first where `key` names it.
fn refind(state: &mut State, cx: &Ctx<'_>, key: Option<faraday_bip::keys::Fingerprint>) {
    if let Some(fp) = key {
        press(state, cx, Press::Key(fp));
    }
    press(state, cx, Press::Dial(0));
    press(state, cx, Press::Script(2));
    self::key(state, cx, Key::Char('q'));
    searched(state, cx, 6, "YY");
}

/// The drawn Show pressed: the gate it asks the device check under.
fn show_asked(state: &mut State, cx: &Ctx<'_>) -> Gate {
    let show = drawn_suffix(state, cx)
        .1
        .unwrap_or_else(|| panic!("Show is offered"));
    match press(state, cx, show).as_slice() {
        [Out::Reveal(g)] => *g,
        _ => panic!("one reveal asked"),
    }
}

fn cleared(state: &mut State, cx: &Ctx<'_>, gate: Gate) {
    own(state, cx, Own::Reveal(Cleared::cleared(gate)));
}

/// Invariant: A find on the Passphrase dial draws its suffix masked (eight bullets, never the suffix nor its length) until the device check answers the drawn Show's own latest ask: an unasked answer, an earlier ask's or another gate's shows nothing; the Devices sheet's hide keeps the ask; Show while shown hides it asking nothing; Stop hides it; an ask answered after Another or after Left shows nothing; a page left keeps the find, masked, and a lock leaves nothing held.
/// Regression: The suffix of a find showed at once or for a stray answer, its mask gave away its length, or it survived a lock for the next person, or a page left lost the find.
/// Owner: app
#[test]
fn the_passphrase_suffix_shows_after_the_check_and_a_lock_wipes_it() {
    let view = view();
    let cx = view.ctx();
    let mask = "\u{2022}".repeat(8);
    let mut state = found_on_passphrase(&view);
    assert!(state.inner().suffix_held());
    assert!(state.holds().typed);
    assert_eq!(drawn_suffix(&state, &cx).0, mask);
    cleared(&mut state, &cx, Gate::app(8));
    assert_eq!(drawn_suffix(&state, &cx).0, mask);
    let first = show_asked(&mut state, &cx);
    let gate = show_asked(&mut state, &cx);
    assert_ne!(first, gate);
    cleared(&mut state, &cx, first);
    cleared(&mut state, &cx, Gate::app(gate.get() + 1));
    assert!(!state.inner().suffix_shown());
    assert_eq!(drawn_suffix(&state, &cx).0, mask);
    // The Devices sheet's hide keeps the ask: its answer shows the suffix.
    state.hide();
    cleared(&mut state, &cx, gate);
    assert!(state.inner().suffix_shown());
    assert_eq!(drawn_suffix(&state, &cx).0, "ZZ");
    // Show again hides it, asking nothing.
    let hide = drawn_suffix(&state, &cx)
        .1
        .unwrap_or_else(|| panic!("Hide is offered"));
    assert!(press(&mut state, &cx, hide).is_empty());
    assert_eq!(drawn_suffix(&state, &cx).0, mask);
    // Shown, then Stop: masked.
    let gate = show_asked(&mut state, &cx);
    cleared(&mut state, &cx, gate);
    assert!(state.inner().suffix_shown());
    press(&mut state, &cx, Press::Stop);
    assert!(!state.inner().suffix_shown());
    // Asked, then Another and a new find: the late answer opens nothing.
    let late = show_asked(&mut state, &cx);
    press(&mut state, &cx, Press::Another);
    refind(&mut state, &cx, None);
    cleared(&mut state, &cx, late);
    assert!(!state.inner().suffix_shown());
    assert_eq!(drawn_suffix(&state, &cx).0, mask);
    state.hide();
    state.at_lock();
    assert!(!state.holds().any());
    assert!(!state.inner().suffix_held());
    // Asked, then Left: the find is kept for the page shown again, masked, and the late answer
    // opens nothing; a lock then leaves nothing held.
    let mut left = found_on_passphrase(&view);
    let late = show_asked(&mut left, &cx);
    let _ = Vanity::notice(&mut left, &Notice::Left, &cx);
    left.hide();
    assert!(left.inner().suffix_held());
    assert!(left.holds().typed);
    cleared(&mut left, &cx, late);
    assert!(!left.inner().suffix_shown());
    assert_eq!(drawn_suffix(&left, &cx).0, mask);
    left.at_lock();
    assert!(!left.inner().suffix_held());
    assert!(!left.holds().typed);
}

/// Invariant: Use on the Account dial asks the session to add the wallet at the account found, its answer ends the flow, and the answer to an earlier ask is dropped.
/// Regression: A late answer of an earlier Use ended the flow that began again.
/// Owner: app
#[test]
fn use_adds_the_wallet_and_a_late_answer_is_dropped() {
    let view = view();
    let cx = view.ctx();
    let added = || {
        Done::Session(session::Done::AddWallet(Ok(
            faraday_kernel::WalletId::minted(0),
        )))
    };
    let mut state = ready(&view, 'q');
    searched(&mut state, &cx, 0, "");
    let mut fx = seen(Vanity::update(
        &mut state,
        FlowMsg::Own(Own::Press(Press::Use)),
        &cx,
    ));
    assert_eq!(fx.changes.len(), 1);
    let (any, reply) = changed(fx.changes.remove(0));
    assert!(matches!(any, AnyChange::Session(Change::AddWallet(_))));
    // Another begins again: the ask in flight is no longer the one awaited.
    press(&mut state, &cx, Press::Another);
    let fx = answer(&mut state, &cx, reply, added());
    assert!(fx.outs.is_empty());
    assert_eq!(state.inner().at_step(), Step::Dial);
    // The live ask's answer ends the flow.
    let mut state = ready(&view, 'q');
    searched(&mut state, &cx, 0, "");
    let mut fx = seen(Vanity::update(
        &mut state,
        FlowMsg::Own(Own::Press(Press::Use)),
        &cx,
    ));
    let (_, reply) = changed(fx.changes.remove(0));
    let fx = answer(&mut state, &cx, reply, added());
    assert!(matches!(fx.outs.as_slice(), [Out::Leave(Ending::Finished)]));
}

/// Invariant: Use on the Passphrase dial asks the session to add the key the found suffix makes, with the suffix and a label, and the key added is held for its backup however late the answer comes.
/// Regression: The added key was not held when the flow was left while the session worked.
/// Owner: app
#[test]
fn use_on_the_passphrase_dial_adds_the_key_with_the_suffix_and_holds_it() {
    let view = view();
    let cx = view.ctx();
    let mut state = found_on_passphrase(&view);
    let mut fx = seen(Vanity::update(
        &mut state,
        FlowMsg::Own(Own::Press(Press::Use)),
        &cx,
    ));
    assert_eq!(fx.changes.len(), 1);
    let (any, reply) = changed(fx.changes.remove(0));
    let AnyChange::Session(Change::AddFound(add)) = any else {
        panic!("a key added with the suffix");
    };
    assert_eq!(add.key, handle(&view));
    assert_eq!(add.suffix.as_str(), "ZZ");
    assert!(add.label.as_str().ends_with("vanity passphrase"));
    // Done while the session works, and the page left: the key is held all the same.
    let _ = seen(Vanity::update(&mut state, FlowMsg::Forward, &cx));
    let _ = Vanity::notice(&mut state, &Notice::Left, &cx);
    let fx = answer(
        &mut state,
        &cx,
        reply,
        Done::Session(session::Done::AddFound(Ok(handle(&view)))),
    );
    let held = fx
        .changes
        .into_iter()
        .map(|c| changed(c).0)
        .filter(|c| matches!(c, AnyChange::Session(Change::Hold(_))))
        .count();
    assert_eq!(held, 1, "the key added is held");
}

/// Invariant: A refusal of the add keeps the find, so Use can be tried again, and says why; a key with no words is refused with nothing said, as `main` refused it.
/// Regression: The find was dropped with a refusal, or an empty "no words" refusal showed a message.
/// Owner: app
#[test]
fn a_refused_add_keeps_the_find_and_no_words_says_nothing() {
    let view = view();
    let cx = view.ctx();
    for (why, said) in [
        (KeysRefusal::Words(Text::of("")), false),
        (
            KeysRefusal::Duplicate(faraday_bip::keys::Fingerprint([1; 4])),
            true,
        ),
    ] {
        let mut state = found_on_passphrase(&view);
        let mut fx = seen(Vanity::update(
            &mut state,
            FlowMsg::Own(Own::Press(Press::Use)),
            &cx,
        ));
        let (_, reply) = changed(fx.changes.remove(0));
        let fx = answer(
            &mut state,
            &cx,
            reply,
            Done::Session(session::Done::AddFound(Err(why))),
        );
        assert!(fx.changes.is_empty());
        assert_eq!(state.inner().failed.is_some(), said);
        assert!(state.inner().suffix_held());
        assert!(refused(&state, &view, Own::Press(Press::Use)).is_none());
    }
}

/// Invariant: A find whose key waits for its backup shows no address in Your choices, only that it is to be backed up; a find of a key not waiting shows its address there.
/// Regression: Your choices drew the whole address of a key that was never backed up, or hid the address of every find.
/// Owner: app
#[test]
fn a_held_key_s_find_shows_no_address() {
    let held = held_view();
    let cx = held.ctx();
    let mut state = ready(&held, 'q');
    searched(&mut state, &cx, 0, "");
    assert!(state.inner().found_address().is_some());
    assert!(matches!(
        faraday_kernel::StepFlow::answer(state.inner(), Step::Search),
        Some(Answer::BackUp)
    ));
    let open = view();
    let cx = open.ctx();
    let mut state = ready(&open, 'q');
    searched(&mut state, &cx, 0, "");
    assert!(matches!(
        faraday_kernel::StepFlow::answer(state.inner(), Step::Search),
        Some(Answer::Address(_))
    ));
}

/// Invariant: The found address's row asks for its code with the address as the card prints it; with no find it is refused, and a find whose key waits for its backup asks for none, as the card shows no address.
/// Regression: The row showed the code of a key never backed up, or a press before any find asked for an empty code.
/// Owner: app
#[test]
fn the_found_address_opens_its_code_only_when_it_is_shown() {
    use faraday_kernel::CodeOf;
    let view = view();
    let cx = view.ctx();
    let mut state = ready(&view, 'q');
    assert!(matches!(
        refused(&state, &view, Own::Press(Press::Code)),
        Some(Refusal::NoFind)
    ));
    searched(&mut state, &cx, 0, "");
    assert!(refused(&state, &view, Own::Press(Press::Code)).is_none());
    let outs = press(&mut state, &cx, Press::Code);
    assert!(
        matches!(outs.as_slice(), [Out::Code(CodeOf::Address, t)] if t.as_str() == "bc1qqfound")
    );
    let held = held_view();
    let cx = held.ctx();
    let mut state = ready(&held, 'q');
    searched(&mut state, &cx, 0, "");
    assert!(press(&mut state, &cx, Press::Code).is_empty());
}

/// Invariant: Use says why when the wallet of a find cannot be made, instead of doing nothing.
/// Regression: A step of adding the wallet failing cleared the press and said nothing.
/// Owner: app
#[test]
fn use_says_why_when_the_wallet_cannot_be_made() {
    let view = view();
    let cx = view.ctx();
    let mut state = ready(&view, 'q');
    searched(&mut state, &cx, 0, "");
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

/// Invariant: Enter in the Characters field starts the search, and a later press on the field, with Enter the field's last key, does not.
/// Regression: After Stop, a press on the field read the field's last key as Enter and started the search again.
/// Owner: app
#[test]
fn a_press_on_the_field_after_stop_does_not_start_the_search() {
    let view = view();
    let cx = view.ctx();
    let mut state = ready(&view, 'q');
    let _ = enter(&mut state, &cx);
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
    let view = view();
    let cx = view.ctx();
    let mut state = ready(&view, 'q');
    searched(&mut state, &cx, 41, "");
    let _ = seen(Vanity::update(&mut state, FlowMsg::Open(Step::Prefix), &cx));
    assert_eq!(state.inner().at_step(), Step::Prefix);
    let (any, _) = enter(&mut state, &cx);
    let AnyChange::Session(Change::Search(ask)) = any else {
        panic!("a search asked");
    };
    assert_eq!(ask.from, 42);
}

/// Invariant: Choosing the dial or the kind of address again drops the find the earlier choice made.
/// Regression: A find stayed after an earlier choice changed, so Use added the wallet of a search that was not the one chosen.
/// Owner: app
#[test]
fn an_earlier_choice_drops_the_find() {
    let view = view();
    let cx = view.ctx();
    for change in [Press::Dial(1), Press::Script(1)] {
        let mut state = ready(&view, 'q');
        searched(&mut state, &cx, 0, "");
        assert!(state.inner().found_address().is_some());
        press(&mut state, &cx, change);
        assert!(state.inner().found_address().is_none());
    }
}

/// The blocks the card draws, as label and value text of each fact.
fn facts_of(state: &State, view: &TestView) -> Vec<(String, String)> {
    use faraday_organisms::content::Block;
    use faraday_present::ShowFlow;
    view.showing(|v, show| {
        ShowFlow::card(state.inner(), v, show)
            .0
            .into_iter()
            .filter_map(|b| match b {
                Block::Fact { label, value, .. } => {
                    Some((label.as_str().to_string(), value.as_str().to_string()))
                }
                _ => None,
            })
            .collect()
    })
}

/// Invariant: The find's suffix stays held after the key it makes is added, so a wallet refused after it leaves the card able to show what the person is told to write down, and a second Use asks for the same key again.
/// Regression: The suffix was emptied when the key was added, so the card still said to write it down above an empty value and a second Use asked for the loaded key itself.
/// Owner: app
#[test]
fn the_suffix_stays_when_the_wallet_after_the_added_key_is_refused() {
    let view = view();
    let cx = view.ctx();
    let mut state = found_on_passphrase(&view);
    let mut fx = seen(Vanity::update(
        &mut state,
        FlowMsg::Own(Own::Press(Press::Use)),
        &cx,
    ));
    let (_, reply) = changed(fx.changes.remove(0));
    let fx = answer(
        &mut state,
        &cx,
        reply,
        Done::Session(session::Done::AddFound(Ok(handle(&view)))),
    );
    // The key is added, the hold and the wallet are asked; the wallet is refused.
    let wallet = fx
        .changes
        .into_iter()
        .map(changed)
        .find_map(|(any, reply)| {
            matches!(any, AnyChange::Session(Change::AddWallet(_))).then_some(reply)
        })
        .expect("the wallet asked");
    answer(
        &mut state,
        &cx,
        wallet,
        Done::Session(session::Done::AddWallet(Err(session::AddRefusal::Refused(
            KeysRefusal::Moving,
        )))),
    );
    assert!(state.inner().failed.is_some());
    assert!(state.inner().suffix_held());
    let mut again = seen(Vanity::update(
        &mut state,
        FlowMsg::Own(Own::Press(Press::Use)),
        &cx,
    ));
    let (any, _) = changed(again.changes.remove(0));
    let AnyChange::Session(Change::AddFound(add)) = any else {
        panic!("the key asked again");
    };
    assert_eq!(add.suffix.as_str(), "ZZ");
}

/// Invariant: A search under way draws how many it has tried since it began (not the job's whole counter), its rate over the time since it began and the time to expect, and Your choices shows the count.
/// Regression: The running card drew only the characters searched for, or counted from the job's counter 0, or took no new count at a time notice, or left out the rate and the expected time.
/// Owner: app
#[test]
fn the_running_card_and_your_choices_show_the_count() {
    let job = faraday_kernel::JobKind("session.search");
    // A first find at counter 41, then a search begun at 1 s on the clock.
    let begun = view().with_now(1_000);
    let cx = begun.ctx();
    let mut state = ready(&begun, 'q');
    key(&mut state, &cx, Key::Char('q'));
    key(&mut state, &cx, Key::Char('q'));
    searched(&mut state, &cx, 41, "");
    let _ = seen(Vanity::update(&mut state, FlowMsg::Open(Step::Prefix), &cx));
    let _ = enter(&mut state, &cx);
    assert!(state.inner().searching());
    // At 3 s the job's counter reads 142: 100 tries in 2 s.
    let later = view().with_now(3_000).with_running_at(job, 142);
    let cx = later.ctx();
    let _ = Vanity::notice(
        &mut state,
        &Notice::Facts(faraday_kernel::FactsChanged::Time),
        &cx,
    );
    let line = facts_of(&state, &later)
        .into_iter()
        .map(|(l, _)| l)
        .find(|l| l.contains("tried"))
        .expect("a count drawn");
    assert_eq!(line, "100 tried · 50 a second · about 10 min expected");
    assert!(matches!(
        faraday_kernel::StepFlow::answer(state.inner(), Step::Search),
        Some(Answer::Tried(100))
    ));
}

/// Invariant: The find's card counts the tries of this search, from where it began, not from counter 0.
/// Regression: A search started after an earlier find said it took as many tries as the counter, the earlier find's included.
/// Owner: app
#[test]
fn a_search_after_a_find_counts_its_own_tries() {
    let view = view();
    let cx = view.ctx();
    let mut state = ready(&view, 'q');
    searched(&mut state, &cx, 41, "");
    let _ = seen(Vanity::update(&mut state, FlowMsg::Open(Step::Prefix), &cx));
    searched(&mut state, &cx, 57, "");
    let said = facts_of(&state, &view)
        .into_iter()
        .map(|(l, _)| l)
        .find(|l| l.starts_with("Account"))
        .expect("the find drawn");
    assert_eq!(said, "Account 0 of this key, after 16 tries");
}

/// Invariant: Showing a find's suffix works nothing out: the press that asks the device check, its answer and a note of the time count no costly work, the suffix having been found by the search before the press.
/// Regression: The suffix was worked out again for the answer or for each message while it showed, a costly call on the path of a press that shows a secret.
/// Owner: app
#[test]
fn showing_the_suffix_works_nothing_out() {
    let view = view();
    let cx = view.ctx();
    let mut state = found_on_passphrase(&view);
    faraday_app_test::forget_counts();
    let gate = show_asked(&mut state, &cx);
    cleared(&mut state, &cx, gate);
    assert_eq!(drawn_suffix(&state, &cx).0, "ZZ", "the suffix shows");
    let _ = Vanity::notice(
        &mut state,
        &Notice::Facts(faraday_kernel::FactsChanged::Time),
        &cx,
    );
    assert_eq!(drawn_suffix(&state, &cx).0, "ZZ", "it still shows");
    assert_eq!(faraday_app_test::counted(), [], "nothing worked out");
}

/// Invariant: A lock empties the runner's record of the steps done: after the key, the dial and the kind were chosen and the lock, no step is done.
/// Regression: The steps done outlived a lock, so the flow reset to its Key step reported later steps as done and came back to a step no choice stood for.
/// Owner: app
#[test]
fn a_lock_empties_the_steps_done() {
    let view = view();
    let mut state = ready(&view, 'q');
    assert!(state.is_done(Step::Key), "the key was taken at the start");
    assert!(state.is_done(Step::Dial), "the dial was chosen");
    assert!(state.is_done(Step::Script), "the kind was chosen");
    AtLock::at_lock(&mut state);
    for step in [Step::Key, Step::Dial, Step::Script] {
        assert!(!state.is_done(step), "{step:?} after the lock");
    }
}

/// Use pressed: the one change it asks of the session.
fn used(state: &mut State, cx: &Ctx<'_>) -> (AnyChange, Reply) {
    let m = FlowMsg::Own(Own::Press(Press::Use));
    let mut fx = seen(faraday_kernel::route::<Vanity>(state, m, cx));
    assert_eq!(fx.changes.len(), 1);
    changed(fx.changes.remove(0))
}

/// The page left.
fn left(state: &mut State, cx: &Ctx<'_>) {
    let _ = <Vanity as Feature>::notice(state, &Notice::Left, cx);
}

/// The session's answer that a wallet was added.
fn wallet_added() -> Done {
    let id = faraday_kernel::WalletId::minted(0);
    Done::Session(session::Done::AddWallet(Ok(id)))
}

/// Invariant: A Use the person went on from (another dial, a new search, Another, the page left) ends nothing when the session answers it, and the next find can be used.
/// Regression: The late answer ended the flow begun again, or left the page the person had gone on to, or every later Use was refused as still waiting.
/// Owner: app
#[test]
fn a_use_gone_on_from_ends_nothing() {
    let view = view();
    let cx = view.ctx();
    let on: [fn(&mut State, &Ctx<'_>); 4] = [
        |s, cx| {
            press(s, cx, Press::Dial(1));
        },
        |s, cx| {
            let _ = seen(faraday_kernel::route::<Vanity>(
                s,
                FlowMsg::Open(Step::Prefix),
                cx,
            ));
            let _ = enter(s, cx);
            press(s, cx, Press::Stop);
        },
        |s, cx| {
            press(s, cx, Press::Another);
        },
        left,
    ];
    for go_on in on {
        let mut state = ready(&view, 'q');
        searched(&mut state, &cx, 0, "");
        let (_, late) = used(&mut state, &cx);
        go_on(&mut state, &cx);
        assert!(
            answer(&mut state, &cx, late, wallet_added())
                .outs
                .is_empty()
        );
        if state.inner().found_address().is_none() {
            // Back at the characters, they are still typed.
            if state.inner().at_step() != Step::Prefix {
                press(&mut state, &cx, Press::Script(2));
                key(&mut state, &cx, Key::Char('q'));
            }
            searched(&mut state, &cx, 0, "");
        }
        let _ = used(&mut state, &cx);
    }
}

/// Invariant: Why a Use was refused is said of its own find: a new find's card does not say it.
/// Regression: The refusal of the first find's wallet stood under the next find, whose Use had not been pressed.
/// Owner: app
#[test]
fn a_refusal_goes_with_its_find() {
    let view = view();
    let cx = view.ctx();
    for change in [None, Some(Press::Script(2))] {
        let mut state = ready(&view, 'q');
        searched(&mut state, &cx, 0, "");
        let (_, reply) = used(&mut state, &cx);
        let refused = session::AddRefusal::Refused(KeysRefusal::Moving);
        let done = Done::Session(session::Done::AddWallet(Err(refused)));
        answer(&mut state, &cx, reply, done);
        assert!(state.inner().failed.is_some());
        match change {
            Some(p) => {
                press(&mut state, &cx, p);
                assert!(state.inner().failed.is_none());
            }
            None => {
                let _ = seen(faraday_kernel::route::<Vanity>(
                    &mut state,
                    FlowMsg::Open(Step::Prefix),
                    &cx,
                ));
                searched(&mut state, &cx, 9, "");
                assert!(state.inner().failed.is_none());
            }
        }
    }
}
