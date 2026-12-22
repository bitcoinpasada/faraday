//! The vanity search against the loaded keys: its refusals, its find, the passphrase it names and what a lock wipes.

use faraday_app_test::{Seen, TestView, changed, seen};
use faraday_kernel::reveal::Answer as Cleared;
use faraday_kernel::session::{self, Change, Hold, SearchFound, Searched};
use faraday_kernel::shared::{AnyChange, Changed, Done};
use faraday_kernel::{
    AtLock, Carried, ChangeReply, Ctx, Ending, Feature, FlowMsg, FlowRefusal, Gate, KeyId, Notice,
    Onward, StepFlow, route,
};
use faraday_keys::Refusal as KeysRefusal;
use faraday_port::Text;
use faraday_port::event::Key;
use faraday_testkit::test_seeds;
use faraday_text::secret::SecretText;

use crate::{Answer, FieldMsg, Msg, Out, Own, Press, Refusal, State, Step, Vanity};

fn started(view: &TestView) -> State {
    <Vanity as Feature>::start(&mut Carried::empty(), &view.ctx()).0
}

fn press(state: &mut State, cx: &Ctx<'_>, p: Press) -> Vec<Out> {
    seen(route::<Vanity>(state, FlowMsg::Own(Own::Press(p)), cx)).outs
}

fn own(state: &mut State, cx: &Ctx<'_>, m: Own) -> Vec<Out> {
    seen(route::<Vanity>(state, FlowMsg::Own(m), cx)).outs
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

/// The account every find of these tests is at.
const ACCOUNT: u32 = 7;

/// What a find says: its counter and the suffix of the passphrase dial.
fn found_done(counter: u64, suffix: &str) -> Done {
    Done::Session(session::Done::Search(Searched::Found(SearchFound {
        counter,
        account: ACCOUNT,
        address: Text::of("bc1qqfound"),
        suffix: SecretText::of(suffix),
    })))
}

fn answer(state: &mut State, cx: &Ctx<'_>, reply: Reply, done: Done) -> Seen<Msg, Out> {
    let (m, _) = reply(done);
    seen(route::<Vanity>(state, m, cx))
}

/// Enter in the field: the one change it asks of the session.
fn enter(state: &mut State, cx: &Ctx<'_>) -> (AnyChange, Reply) {
    let mut fx = seen(route::<Vanity>(
        state,
        FlowMsg::Own(Own::Field(FieldMsg::Key(Key::Enter))),
        cx,
    ));
    assert_eq!(fx.changes.len(), 1);
    changed(fx.changes.remove(0))
}

/// Use pressed: the one change it asks of the session.
fn used(state: &mut State, cx: &Ctx<'_>) -> (AnyChange, Reply) {
    let m = FlowMsg::Own(Own::Press(Press::Use));
    let mut fx = seen(route::<Vanity>(state, m, cx));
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
    match StepFlow::onward(state.inner(), &view.ctx().view) {
        Onward::Refused(why) => Some(why),
        _ => None,
    }
}

fn refused(state: &State, view: &TestView, m: Own) -> Option<Refusal> {
    match <Vanity as Feature>::refuses(state, &FlowMsg::Own(m), &view.ctx().view) {
        Some(FlowRefusal::Own(why)) => Some(why),
        _ => None,
    }
}

/// Invariant: A character that cannot begin an address of the kind chosen is refused with its reason and not added, the kind's fixed characters cannot be erased, the caret stays after them so Home and a character typed go after them, and Start with nothing after the fixed part is drawn refused.
/// Regression: Any character was kept in the prefix, so a search for an address that cannot exist ran forever; or the fixed part could be typed over, or the caret went into it so what was typed there was refused.
/// Owner: app
#[test]
fn the_prefix_takes_only_characters_an_address_can_have() {
    let view = view();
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
    let _ = seen(route::<Vanity>(&mut state, FlowMsg::Forward, &cx));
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
    let mut fx = seen(route::<Vanity>(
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

/// Invariant: An answer of the job that is no find ends the search: with a reason on the card where the person can act on it, no key told from no words by the dial; with none, back at the characters, where the session stopped it.
/// Regression: A search answered with no find stayed on the running card for ever, or a key with no words was said to be no key.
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
        let done = Done::Session(session::Done::Search(done));
        answer(&mut state, &cx, reply, done);
        assert!(!state.inner().searching());
        state
    };
    for (dial, done, why) in [
        (1, Searched::Exhausted, Refusal::EveryCounter),
        (1, Searched::NoKey, Refusal::NoKey),
        (0, Searched::NoKey, Refusal::NoWords),
        (0, Searched::Practice, Refusal::Practice),
    ] {
        let state = ended(dial, done);
        let said = state.inner().error.as_ref().map(std::mem::discriminant);
        assert_eq!(said, Some(std::mem::discriminant(&why)));
        assert_eq!(state.inner().at_step(), Step::Search);
    }
    for done in [Searched::Moving, Searched::Stopped] {
        let state = ended(1, done);
        assert!(state.inner().error.is_none());
        assert_eq!(state.inner().at_step(), Step::Prefix);
    }
}

/// Invariant: Leaving the page while a search runs tells the job to stop, and its late find, after a leave or a lock, shows nothing and holds no suffix.
/// Regression: A search ground on after the flow was left and its find, with a suffix, appeared in the next flow.
/// Owner: app
#[test]
fn a_search_left_or_locked_brings_no_find() {
    let view = view();
    let cx = view.ctx();
    for locked in [false, true] {
        let mut state = started(&view);
        press(&mut state, &cx, Press::Dial(0));
        press(&mut state, &cx, Press::Script(2));
        key(&mut state, &cx, Key::Char('q'));
        let (_, reply) = enter(&mut state, &cx);
        if locked {
            state.at_lock();
        } else {
            let mut fx = seen(<Vanity as Feature>::notice(&mut state, &Notice::Left, &cx));
            let (stop, _) = changed(fx.changes.remove(0));
            assert!(matches!(stop, AnyChange::Session(Change::StopSearch(_))));
        }
        answer(&mut state, &cx, reply, found_done(1, "QQ"));
        assert!(state.inner().found_address().is_none());
        assert!(!state.inner().suffix_held());
    }
}

/// Invariant: In Practice, and for a key with no words, the passphrase dial is drawn refused, and a press on it in Practice changes nothing; once no key with words is loaded, Start on it is drawn refused.
/// Regression: The dial was taken in Practice, and a search began that could not find anything.
/// Owner: app
#[test]
fn the_passphrase_dial_is_refused_without_a_key_with_words() {
    let practice = TestView::demo().with_key(test_seeds()[0]);
    let mut state = started(&practice);
    let cx = practice.ctx();
    assert_eq!(dial_offered(&state, &practice), Some(false));
    let m = FlowMsg::Own(Own::Press(Press::Dial(0)));
    let fx = seen(route::<Vanity>(&mut state, m, &cx));
    assert_eq!(fx.refused.len(), 1);
    assert_eq!(state.inner().at_step(), Step::Dial);
    // A key of codex32 shares (BIP-93's published ones) has no words.
    let shares = TestView::device().with_codex32_key(&[
        "MS12NAMEA320ZYXWVUTSRQPNMLKJHGFEDCAXRPP870HKKQRM",
        "MS12NAMECACDEFGHJKLMNPQRSTUVWXYZ023FTR2GDZMPY6PN",
    ]);
    assert_eq!(dial_offered(&started(&shares), &shares), Some(false));
    // The key is gone after the dial was chosen: Start is drawn refused.
    let device = view();
    let mut state = started(&device);
    assert_eq!(dial_offered(&state, &device), Some(true));
    let cx = device.ctx();
    press(&mut state, &cx, Press::Dial(0));
    press(&mut state, &cx, Press::Script(2));
    key(&mut state, &cx, Key::Char('q'));
    assert!(start_refused(&state, &device).is_none());
    assert!(matches!(
        start_refused(&state, &TestView::device()),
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

/// A new find on the Passphrase dial.
fn refind(state: &mut State, cx: &Ctx<'_>) {
    press(state, cx, Press::Dial(0));
    press(state, cx, Press::Script(2));
    key(state, cx, Key::Char('q'));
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

/// Invariant: A find on the Passphrase dial draws its suffix masked until the device check answers the drawn Show; Show while it shows hides it; an answer after Another, after the page was left or after a stick was put in shows nothing; a page left keeps the find, masked, and a lock leaves nothing of it.
/// Regression: The suffix of a find showed at once, for a new find or on a page left, or it survived a lock for the next person.
/// Owner: app
#[test]
fn the_passphrase_suffix_shows_after_the_check_and_a_lock_wipes_it() {
    let view = view();
    let cx = view.ctx();
    let suffix = |state: &State| drawn_suffix(state, &cx).0;
    let mut state = found_on_passphrase(&view);
    assert_ne!(suffix(&state), "ZZ");
    let gate = show_asked(&mut state, &cx);
    assert_ne!(suffix(&state), "ZZ");
    // The Devices sheet's hide keeps the ask: its answer shows the suffix.
    state.hide();
    cleared(&mut state, &cx, gate);
    assert_eq!(suffix(&state), "ZZ");
    let hide = drawn_suffix(&state, &cx).1.expect("Hide is offered");
    assert!(press(&mut state, &cx, hide).is_empty());
    assert_ne!(suffix(&state), "ZZ");
    // Asked, then Another and a new find, asked for too: the first answer opens nothing.
    let mut state = found_on_passphrase(&view);
    let late = show_asked(&mut state, &cx);
    press(&mut state, &cx, Press::Another);
    refind(&mut state, &cx);
    let _ = show_asked(&mut state, &cx);
    cleared(&mut state, &cx, late);
    assert_ne!(suffix(&state), "YY");
    // Asked, then the page left: the find is kept, masked, and the late answer opens nothing.
    let late = show_asked(&mut state, &cx);
    left(&mut state, &cx);
    cleared(&mut state, &cx, late);
    assert!(state.inner().suffix_held() && state.holds().typed);
    assert_ne!(suffix(&state), "YY");
    // Asked, then a stick put in: the late answer opens nothing.
    let late = show_asked(&mut state, &cx);
    state.stick_arrived();
    cleared(&mut state, &cx, late);
    assert_ne!(suffix(&state), "YY");
    let gate = show_asked(&mut state, &cx);
    cleared(&mut state, &cx, gate);
    state.at_lock();
    assert!(!state.inner().suffix_held() && !state.holds().any());
}

/// The account and the key's fingerprint of the wallet a change adds.
fn wallet_of(change: &AnyChange) -> (String, faraday_bip::keys::Fingerprint) {
    let AnyChange::Session(Change::AddWallet(add)) = change else {
        panic!("a wallet added");
    };
    let key = &add.policy.keys()[0];
    (
        key.path().expect("a path").to_string(),
        key.fingerprint().expect("a fingerprint"),
    )
}

/// Invariant: Use on the Account dial asks the session to add the wallet of this key at the account found, for the kind of address searched, and its answer ends the flow.
/// Regression: The wallet was made at account 0, so it did not hold the address found.
/// Owner: app
#[test]
fn use_adds_the_wallet_at_the_account_found() {
    let view = view();
    let cx = view.ctx();
    let own = cx.view.session.keys().info(0).expect("a key").fingerprint;
    let mut state = ready(&view, 'q');
    searched(&mut state, &cx, 0, "");
    let (change, reply) = used(&mut state, &cx);
    let coin = cx.view.session.keys().network().coin_type();
    assert_eq!(wallet_of(&change), (format!("84'/{coin}'/{ACCOUNT}'"), own));
    let fx = answer(&mut state, &cx, reply, wallet_added());
    assert!(matches!(fx.outs.as_slice(), [Out::Leave(Ending::Finished)]));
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
            let _ = seen(route::<Vanity>(s, FlowMsg::Open(Step::Prefix), cx));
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

fn key_gone(state: &mut State, cx: &Ctx<'_>, id: KeyId) -> Seen<Msg, Out> {
    let gone = Changed::Session(session::Changed::KeyGone(id));
    seen(<Vanity as Feature>::notice(
        state,
        &Notice::Shared(&gone),
        cx,
    ))
}

/// Invariant: A find, and a search under way, go with the key they are of: once it left, the flow asks which key, and names neither the key nor the address.
/// Regression: The address found went on being shown, with its Use, for a key no longer loaded.
/// Owner: app
#[test]
fn a_find_goes_with_its_key() {
    let view = view();
    let cx = view.ctx();
    let none = TestView::device().with_selftest_passed();
    for found in [true, false] {
        let mut state = ready(&view, 'q');
        if found {
            searched(&mut state, &cx, 0, "");
        } else {
            let _ = enter(&mut state, &cx);
        }
        let fx = key_gone(&mut state, &none.ctx(), handle(&view));
        // The session's search is told to stop.
        assert_eq!(fx.changes.len(), usize::from(!found));
        assert!(state.inner().at_step() == Step::Key);
        let answers = |step| StepFlow::answer(state.inner(), step).is_some();
        assert!(!answers(Step::Key) && !answers(Step::Search));
    }
}

/// The session refuses a wallet while its files move.
fn moving() -> session::AddRefusal {
    session::AddRefusal::Refused(KeysRefusal::Moving)
}

/// Whether the find's card says why its Use was refused.
fn says_refused(state: &State, cx: &Ctx<'_>) -> bool {
    use faraday_kernel::{Line, Worded};
    use faraday_organisms::content::Block;
    use faraday_present::ShowFlow;
    faraday_app_test::with_show(|show| {
        let why = match Refusal::Wallet(Box::new(moving())).words(show) {
            Line::Fixed(t) => t.to_owned(),
            Line::Filled(t) => t.as_str().to_owned(),
        };
        let card = ShowFlow::card(state.inner(), &cx.view, show);
        card.0
            .iter()
            .any(|b| matches!(b, Block::Fact { label, .. } if label.as_str() == why))
    })
}

/// Invariant: Why a Use was refused is said of its own find, beside the keys loaded then: neither a new find's card nor the same card once another key left says it.
/// Regression: The refusal of the first find's wallet stood under the next find, whose Use had not been pressed.
/// Owner: app
#[test]
fn a_refusal_goes_with_its_find() {
    let view = view();
    let cx = view.ctx();
    let on: [fn(&mut State, &Ctx<'_>); 3] = [
        |s, cx| {
            press(s, cx, Press::Script(2));
            key(s, cx, Key::Char('q'));
            searched(s, cx, 9, "");
        },
        |s, cx| {
            let _ = seen(route::<Vanity>(s, FlowMsg::Open(Step::Prefix), cx));
            searched(s, cx, 9, "");
        },
        |s, cx| {
            let _ = key_gone(s, cx, KeyId::minted(7));
        },
    ];
    for go_on in on {
        let mut state = ready(&view, 'q');
        searched(&mut state, &cx, 0, "");
        let (_, reply) = used(&mut state, &cx);
        let done = Done::Session(session::Done::AddWallet(Err(moving())));
        answer(&mut state, &cx, reply, done);
        assert!(says_refused(&state, &cx));
        go_on(&mut state, &cx);
        assert!(state.inner().found_address().is_some());
        assert!(!says_refused(&state, &cx));
    }
}

/// Invariant: A find is shown beside the characters it was found for alone: another character typed drops it, with a Use not answered yet, while a press that changes nothing keeps it.
/// Regression: One more character typed after a find left Your choices showing the new characters beside the old address.
/// Owner: app
#[test]
fn a_find_goes_with_the_characters_it_was_found_for() {
    let view = view();
    let cx = view.ctx();
    let named = |state: &State| {
        matches!(
            StepFlow::answer(state.inner(), Step::Search),
            Some(Answer::Address(_))
        )
    };
    let mut state = ready(&view, 'q');
    searched(&mut state, &cx, 0, "");
    let (_, late) = used(&mut state, &cx);
    let _ = seen(route::<Vanity>(
        &mut state,
        FlowMsg::Open(Step::Prefix),
        &cx,
    ));
    // Not a character of an address.
    key(&mut state, &cx, Key::Char('b'));
    assert!(named(&state));
    key(&mut state, &cx, Key::Char('p'));
    assert!(!named(&state));
    let ended = answer(&mut state, &cx, late, wallet_added());
    assert!(ended.outs.is_empty());
}

/// Invariant: Use on the Passphrase dial adds the key the found suffix makes, holds it for its backup and asks for the wallet of that new key; answered after the page was left, the key is held all the same and nothing else is asked or ended.
/// Regression: The key was not held when the flow was left while the session worked, or the wallet was made of the key searched from, which does not hold the address.
/// Owner: app
#[test]
fn use_on_the_passphrase_dial_adds_the_key_with_the_suffix_and_holds_it() {
    let view = view();
    let cx = view.ctx();
    // The session once the key is added.
    let with_new = self::view().with_passphrase_key(0, "ZZ");
    let after = with_new.ctx();
    let new = after.view.session.key_ids()[1];
    for gone in [false, true] {
        let mut state = found_on_passphrase(&view);
        let (any, reply) = used(&mut state, &cx);
        let AnyChange::Session(Change::AddFound(add)) = any else {
            panic!("a key added with the suffix");
        };
        assert_eq!(add.key, handle(&view));
        assert_eq!(add.suffix.as_str(), "ZZ");
        if gone {
            left(&mut state, &cx);
        }
        let done = Done::Session(session::Done::AddFound(Ok(new)));
        let fx = answer(&mut state, &after, reply, done);
        assert!(fx.outs.is_empty());
        let mut asked = fx.changes.into_iter().map(|c| changed(c).0);
        let hold = asked.next();
        assert!(matches!(hold, Some(AnyChange::Session(Change::Hold(Hold(id)))) if id == new));
        let made = after
            .view
            .session
            .key(new)
            .expect("the new key")
            .fingerprint;
        assert_eq!(
            asked.next().map(|c| wallet_of(&c).1),
            (!gone).then_some(made)
        );
    }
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
        let (_, reply) = used(&mut state, &cx);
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

/// Invariant: A find whose key waits for its backup shows its address nowhere: not on the card, not in Your choices, and not as a code; a find of a key not waiting shows it in all three.
/// Regression: A key never backed up was given out to be paid to: Your choices drew its address, or the row opened its code.
/// Owner: app
#[test]
fn a_held_keys_find_shows_no_address() {
    use faraday_organisms::content::Block;
    use faraday_present::ShowFlow;
    for (view, shows) in [(held_view(), false), (view(), true)] {
        let cx = view.ctx();
        let mut state = ready(&view, 'q');
        searched(&mut state, &cx, 0, "");
        assert!(state.inner().found_address().is_some());
        let on_the_card = view.showing(|v, show| {
            let card = ShowFlow::card(state.inner(), v, show).0;
            card.iter().any(|b| matches!(b, Block::Address(..)))
        });
        let choice = StepFlow::answer(state.inner(), Step::Search);
        let codes = press(&mut state, &cx, Press::Code);
        assert_eq!(on_the_card, shows);
        assert_eq!(matches!(choice, Some(Answer::Address(_))), shows);
        assert_eq!(codes.len(), usize::from(shows));
    }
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
    let fx = seen(route::<Vanity>(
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

/// Invariant: An erase that would leave characters no address begins with is put back, and names no character, since the person typed none.
/// Regression: The card said a character cannot stand that the person never typed, after a Backspace.
/// Owner: app
#[test]
fn an_erase_put_back_names_no_character() {
    // A legacy address of a test network begins with m or n, and has no fixed part.
    let view = TestView::device_on(faraday_bip::keys::Network::Testnet).with_key(test_seeds()[0]);
    let cx = view.ctx();
    let mut state = started(&view);
    press(&mut state, &cx, Press::Script(0));
    type_chars(&mut state, &cx, "mq");
    key(&mut state, &cx, Key::Home);
    key(&mut state, &cx, Key::Delete);
    assert_eq!(state.inner().prefix_text(), "mq");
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
    let _ = seen(route::<Vanity>(
        &mut state,
        FlowMsg::Open(Step::Prefix),
        &cx,
    ));
    assert_eq!(state.inner().at_step(), Step::Prefix);
    let (any, _) = enter(&mut state, &cx);
    let AnyChange::Session(Change::Search(ask)) = any else {
        panic!("a search asked");
    };
    assert_eq!(ask.from, 42);
}

/// Invariant: Choosing the key, the dial or the kind of address again drops the find the earlier choice made.
/// Regression: A find stayed after an earlier choice changed, so Use added the wallet of a search that was not the one chosen.
/// Owner: app
#[test]
fn an_earlier_choice_drops_the_find() {
    let view = view();
    let cx = view.ctx();
    let own = cx.view.session.keys().info(0).expect("a key").fingerprint;
    for change in [Press::Key(own), Press::Dial(1), Press::Script(1)] {
        let mut state = ready(&view, 'q');
        searched(&mut state, &cx, 0, "");
        assert!(state.inner().found_address().is_some());
        press(&mut state, &cx, change);
        assert!(state.inner().found_address().is_none());
    }
}

/// The numbers a line says, in order.
fn numbers(line: &str) -> Vec<u64> {
    line.split(|c: char| !c.is_ascii_digit())
        .filter_map(|n| n.parse().ok())
        .collect()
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
    let (_, reply) = used(&mut state, &cx);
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
    let (any, _) = used(&mut state, &cx);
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
    let _ = seen(route::<Vanity>(
        &mut state,
        FlowMsg::Open(Step::Prefix),
        &cx,
    ));
    let _ = enter(&mut state, &cx);
    assert!(state.inner().searching());
    // At 3 s the job's counter reads 142: 100 tries in 2 s.
    let later = view().with_now(3_000).with_running_at(job, 142);
    let cx = later.ctx();
    let _ = <Vanity as Feature>::notice(
        &mut state,
        &Notice::Facts(faraday_kernel::FactsChanged::Time),
        &cx,
    );
    let line = facts_of(&state, &later)
        .into_iter()
        .map(|(l, _)| l)
        .find(|l| l.contains("100"))
        .expect("a count drawn");
    let [tried, rate, expected] = numbers(&line)[..] else {
        panic!("tries, rate and time: {line}");
    };
    assert_eq!((tried, rate), (100, 50));
    // Three characters of the 32 a bech32 address has are 32,768 tries: at 50 a second, 655 s.
    assert_eq!(expected, 10, "minutes");
    assert!(matches!(
        StepFlow::answer(state.inner(), Step::Search),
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
    let _ = seen(route::<Vanity>(
        &mut state,
        FlowMsg::Open(Step::Prefix),
        &cx,
    ));
    searched(&mut state, &cx, 57, "");
    let drawn = facts_of(&state, &view);
    let said = drawn
        .iter()
        .map(|(l, _)| numbers(l))
        .find(|n| !n.is_empty());
    assert_eq!(said, Some(vec![u64::from(ACCOUNT), 16]));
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
