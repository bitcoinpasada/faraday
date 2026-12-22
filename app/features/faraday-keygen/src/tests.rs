//! New key's flow, driven by its messages through the kernel's gate and runner: the walk from
//! Start to the result card, Lock in and the session's answers, the words behind their eye, and
//! what a lock leaves.

use faraday_app_test::{TestView, changed, seen};
use faraday_forms::Form;
use faraday_kernel::reveal::Answer as Cleared;
use faraday_kernel::session::{AddKey, Change, Done, KeyInput, NoRandomness};
use faraday_kernel::shared::{AnyChange, Changed};
use faraday_kernel::{
    AtLock, Carried, Done as Answer, Ending, Feature, FlowMsg, Gate, Handout, Holds, KeyId, Notice,
    Onward, PracticeSamples, StepFlow, route,
};
use faraday_key_making::{LockRefusal, Press as Making, Way};
use faraday_keys::Refusal as KeyRefusal;
use faraday_port::bytes::Bytes;
use faraday_port::event::Key;
use faraday_present::ShowFlow;

use crate::{KeyGen, Out, Own, Press, Refusal, Start, State, Step};

type Seen = faraday_app_test::Seen<FlowMsg<Step, Own>, Out>;

fn view() -> TestView {
    TestView::device().with_selftest_passed()
}

/// The test's key of `abandon` words, by its fingerprint 73c5da0a.
fn with_abandon(view: TestView) -> TestView {
    view.with_key(faraday_testkit::TestSeed {
        name: "abandon",
        words: "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon \
                abandon about",
    })
}

fn a_stick() -> faraday_port::storage::StickInfo {
    faraday_port::storage::StickInfo {
        id: faraday_port::storage::StickId(faraday_text::Text::of("s")),
        label: faraday_text::Text::of("s"),
        boot: false,
        serial: None,
        files: Vec::new(),
        vaults: Vec::new(),
        make: Default::default(),
    }
}

/// New key and the view it is given.
struct Walk {
    flow: State,
    view: TestView,
}

impl Walk {
    fn on(view: TestView) -> Walk {
        let flow = <KeyGen as Feature>::start(&mut Carried::empty(), &view.ctx()).0;
        Walk { flow, view }
    }

    fn send(&mut self, m: FlowMsg<Step, Own>) -> Seen {
        seen(route::<KeyGen>(&mut self.flow, m, &self.view.ctx()))
    }

    fn own(&mut self, own: Own) -> Seen {
        self.send(FlowMsg::Own(own))
    }

    fn press(&mut self, p: Press) -> Seen {
        self.own(Own::from(p))
    }

    fn making(&mut self, p: Making) -> Seen {
        self.press(Press::Making(p))
    }

    fn start(&mut self, start: Start) -> Seen {
        self.press(Press::Start(start.index()))
    }

    /// Continue, which Enter is too.
    fn next(&mut self) -> Seen {
        self.send(FlowMsg::Forward)
    }

    fn left(&mut self) {
        let _ = <KeyGen as Feature>::notice(&mut self.flow, &Notice::Left, &self.view.ctx());
    }

    fn kg(&self) -> &KeyGen {
        self.flow.inner()
    }

    fn at(&self) -> Step {
        self.kg().at_step()
    }

    /// Whether the step opens from Your choices.
    fn opens(&mut self, step: Step) -> bool {
        let _ = self.send(FlowMsg::Open(step));
        self.at() == step
    }

    fn answered(&self, step: Step) -> bool {
        StepFlow::answer(self.kg(), step).is_some()
    }

    /// The session answers the one change `fx` asked.
    fn session(&mut self, fx: Seen, answer: Done) -> Seen {
        let change = fx.changes.into_iter().next().expect("a change was asked");
        let msg = changed(change).1(Answer::Session(answer)).0;
        self.send(msg)
    }

    /// The session gives the bytes the one draw of `fx` asked.
    fn drawn(&mut self, fx: Seen) -> Seen {
        let (any, reply) = changed(fx.changes.into_iter().next().expect("a draw was asked"));
        let msg = match any {
            AnyChange::Session(Change::Draw(d)) => {
                reply(Answer::Session(Done::Draw(Ok(Bytes::new(vec![9; d.n]))))).0
            }
            AnyChange::Session(Change::DrawDevice(_)) => {
                reply(Answer::Session(Done::Draw(Ok(Bytes::new(vec![9; 32]))))).0
            }
            _ => panic!("randomness is asked"),
        };
        self.send(msg)
    }

    /// The words made, as the drawing is lent them where they show.
    fn words(&self) -> Vec<&'static str> {
        (0..self.kg().making().words())
            .filter_map(|i| self.kg().word(i, &self.view.ctx().view))
            .collect()
    }

    fn cards<R>(
        &self,
        read: impl FnOnce(
            Vec<faraday_organisms::content::Block<'_, faraday_present::FlowPress<Step, Press>>>,
        ) -> R,
    ) -> R {
        self.view
            .showing(|view, show| read(ShowFlow::card(self.kg(), view, show).0))
    }

    /// The gate a press on Show words asks the device check under.
    fn show_asked(&mut self) -> Gate {
        match self.making(Making::Show).outs.as_slice() {
            [Out::Reveal(g)] => *g,
            _ => panic!("Show asks the device check"),
        }
    }

    fn cleared(&mut self, gate: Gate) {
        let _ = self.own(Own::Reveal(Cleared::cleared(gate)));
    }
}

/// On the Entries card for a key of 12 words made by `way`.
fn at_entries(way: Way) -> Walk {
    entries(Walk::on(view()), way)
}

fn entries(mut w: Walk, way: Way) -> Walk {
    let _ = w.start(Start::Make(Form::Words));
    let _ = w.making(Making::Words(12));
    let _ = w.making(Making::Way(way.index()));
    assert!(w.at() == Step::Enter);
    w
}

/// On the Key card, 12 words made from 128 coins that all fell tails.
fn at_key() -> Walk {
    key_card(Walk::on(view()))
}

/// From Start to the Key card.
fn key_card(w: Walk) -> Walk {
    let mut w = entries(w, Way::Coins);
    for _ in 0..128 {
        let _ = w.making(Making::Flip(false));
    }
    let _ = w.next();
    assert!(w.at() == Step::Key);
    w
}

/// On the Key card, 12 words made by this device's generator: the words a Show opens.
fn at_key_by_device() -> Walk {
    let mut w = at_entries(Way::Device);
    let asked = w.making(Making::Draw);
    let _ = w.drawn(asked);
    let _ = w.next();
    assert!(w.at() == Step::Key);
    w
}

/// On the Words card, the key added.
fn at_words() -> Walk {
    let mut w = at_key();
    let sent = w.press(Press::Lock);
    let _ = w.session(sent, Done::AddKey(Ok(KeyId::minted(0))));
    assert!(w.at() == Step::Words);
    w
}

/// On the result card, the quiz skipped, with the key added in the session.
fn at_result() -> Walk {
    let mut w = at_words();
    w.view = with_abandon(view());
    let asked = w.next();
    let _ = w.drawn(asked);
    let _ = w.making(Making::Skip);
    let _ = w.making(Making::Skip);
    let _ = w.next();
    assert!(w.at() == Step::Made);
    w
}

/// 2 of 3 SLIP-39 shares dealt from coins and written down: on the quiz of the first.
fn at_share_quiz() -> Walk {
    share_quiz(Walk::on(view()))
}

/// From Start to the quiz of the first share.
fn share_quiz(mut w: Walk) -> Walk {
    let _ = w.start(Start::Make(Form::Slip39));
    let _ = w.next();
    let _ = w.making(Making::Way(Way::Coins.index()));
    for _ in 0..128 {
        let _ = w.making(Making::Flip(false));
    }
    let split = w.next();
    let _ = w.drawn(split);
    assert!(w.at() == Step::Check);
    let _ = w.next();
    let _ = w.next();
    let _ = w.next();
    let order = w.next();
    let _ = w.drawn(order);
    assert!(w.at() == Step::Quiz && w.kg().making().quiz_stands().is_some());
    w
}

/// Whether a change of `fx` holds the key for its backup.
fn holds(fx: Seen) -> bool {
    fx.changes
        .into_iter()
        .any(|c| matches!(changed(c).0, AnyChange::Session(Change::Hold(_))))
}

/// The words of the one key `fx` adds.
fn words_added(fx: Seen) -> String {
    let change = fx.changes.into_iter().next().expect("a key is added");
    match changed(change).0 {
        AnyChange::Session(Change::AddKey(AddKey {
            key: KeyInput::Words(w),
            passphrase: None,
        })) => w.as_str().to_owned(),
        _ => panic!("the key is added by its words, with no passphrase"),
    }
}

/// Invariant: Next on Start is refused until a choice is made, and choosing codex32 shares hands over to the worksheet with Start left unanswered, so no later card opens.
/// Regression: Next on Start moves on with nothing chosen, or Make codex32 shares answers Start, so Length opens on a key of words nobody chose.
/// Owner: app
#[test]
fn start_waits_for_a_choice_and_codex32_answers_nothing() {
    let mut w = Walk::on(view());
    let _ = w.next();
    assert!(matches!(w.flow.refused(), Some(Refusal::NoStart)));
    let fx = w.start(Start::Make(Form::Codex32));
    assert!(matches!(fx.outs.as_slice(), [Out::Codex32]));
    assert!(w.at() == Step::Start && !w.answered(Step::Start));
    assert!(!w.opens(Step::Length));
    let _ = w.start(Start::Make(Form::Words));
    assert!(w.at() == Step::Length && w.answered(Step::Start));
}

/// Invariant: New key opened for a slot backed up as codex32 shares offers that one way of making a key beside every form of a key already held, each typed on its own form of Add a key; opened again on its own it offers no key already held.
/// Regression: A slot of a wallet backed up as codex32 shares is given a key made as words, or a form added to the registry cannot be typed for it.
/// Owner: app
#[test]
fn a_codex32_slot_offers_its_one_making_and_every_key_held() {
    let mut w = Walk::on(view());
    let _ = w.own(Own::Codex32Slot(true));
    let makes = |w: &Walk| -> Vec<Start> {
        let makes = |s: &Start| matches!(s, Start::Make(_));
        w.kg().starts().into_iter().filter(makes).collect()
    };
    assert!(makes(&w) == [Start::Make(Form::Codex32)]);
    assert!(
        !w.start(Start::Make(Form::Words)).refused.is_empty() && w.at() == Step::Start,
        "words are refused for the slot"
    );
    for form in Form::ALL {
        let typed = w.start(Start::Type(form));
        assert!(
            matches!(typed.outs.as_slice(), [Out::AddKey(c)] if *c == form.code()),
            "{form:?}"
        );
    }
    assert!(matches!(
        w.start(Start::Scan).outs.as_slice(),
        [Out::Scan(_)]
    ));
    let _ = w.own(Own::Codex32Slot(false));
    assert!(w.kg().starts() == makes(&w) && makes(&w).len() == 3);
}

/// Invariant: A press no card draws changes nothing: a way in New key does not offer is refused, a word count not on offer leaves Length open, and Clear past the entries keeps the words made.
/// Regression: Clear is taken on the Key card, so the words written down are gone from under it, or a count of 13 words moves on.
/// Owner: app
#[test]
fn a_press_no_card_draws_changes_nothing() {
    let mut w = Walk::on(view());
    for held in [Start::Type(Form::Words), Start::Scan] {
        assert_eq!(w.start(held).refused.len(), 1);
        assert!(w.at() == Step::Start && !w.answered(Step::Start));
    }
    let _ = w.start(Start::Make(Form::Words));
    let _ = w.making(Making::Words(13));
    assert!(w.at() == Step::Length && !w.answered(Step::Length));
    let mut w = at_key();
    let words = w.words();
    let _ = w.making(Making::Clear);
    assert!(w.at() == Step::Key && w.words() == words && words.len() == 12);
}

/// Invariant: The count already chosen, pressed again, moves on and keeps the entries; another count clears them and the words, and keeps the way chosen on Randomness.
/// Regression: Changing the length leaves entries of the old length to make the words, or forgets the way.
/// Owner: app
#[test]
fn a_new_length_keeps_the_way_and_clears_the_entries() {
    let mut w = at_key();
    assert!(w.opens(Step::Length));
    let _ = w.making(Making::Words(12));
    assert!(w.at() == Step::Source && w.answered(Step::Enter));
    assert!(w.opens(Step::Length));
    let _ = w.making(Making::Words(24));
    assert!(w.at() == Step::Source && w.kg().making().words() == 24);
    assert!(w.answered(Step::Source) && !w.answered(Step::Enter));
    assert!(w.kg().making().way() == Way::Coins && w.kg().making().progress().0 == 0);
}

/// Invariant: Enter goes on from no card whose answer is missing: Length has no Next of its own, and entries still to come are refused with how many are in and make no words; a later card opens only past answered ones.
/// Regression: Enter makes a key of a short entry, or the Key card opens with no words made.
/// Owner: app
#[test]
fn a_card_not_answered_is_not_passed() {
    let mut w = Walk::on(view());
    let _ = w.start(Start::Make(Form::Words));
    let _ = w.next();
    assert!(w.at() == Step::Length);
    assert!(!w.opens(Step::Enter));
    let mut w = at_entries(Way::DiceHashed);
    let _ = w.making(Making::Roll(3));
    let onward = |w: &Walk| StepFlow::onward(w.kg(), &w.view.ctx().view);
    assert!(matches!(onward(&w), Onward::Hidden));
    let _ = w.next();
    assert!(matches!(
        w.flow.refused(),
        Some(Refusal::EntriesShort { have: 1, need }) if *need > 1
    ));
    assert!(w.at() == Step::Enter && !w.kg().making().made());
    assert!(!w.opens(Step::Key));
}

/// Invariant: Lock in adds the words on the card once the self-test has passed; until the session answers the flow stays on Key and goes nowhere, and its answer opens Words with the key held for its backup.
/// Regression: The key made here is taken as backed up at once, or Back leads to the entries while the key is on its way.
/// Owner: app
#[test]
fn lock_in_adds_the_words_shown_and_holds_the_key_for_its_backup() {
    let mut w = at_key();
    w.view = TestView::device();
    assert_eq!(w.press(Press::Lock).refused.len(), 1);
    w.view = view();
    let shown = w.words().join(" ");
    let sent = w.press(Press::Lock);
    assert!(!w.send(FlowMsg::Back).refused.is_empty() && !w.next().refused.is_empty());
    assert!(w.at() == Step::Key && !w.answered(Step::Key));
    let (any, reply) = changed(sent.changes.into_iter().next().expect("a key is added"));
    assert!(matches!(
        any,
        AnyChange::Session(Change::AddKey(AddKey { key: KeyInput::Words(ref k), passphrase: None }))
            if k.as_str() == shown
    ));
    let added = reply(Answer::Session(Done::AddKey(Ok(KeyId::minted(1))))).0;
    let after = w.send(added);
    assert!(holds(after));
    assert!(w.at() == Step::Words && w.answered(Step::Key));
}

/// Invariant: A key the session refuses is not taken as added: the flow stays on Key with the reason, and Lock in may be pressed again; while an answer is awaited a second press sends nothing.
/// Regression: A refused key is shown as added, or two presses send the same key twice.
/// Owner: app
#[test]
fn a_refused_key_stays_unlocked_and_is_sent_once() {
    let mut w = at_key();
    let sent = w.press(Press::Lock);
    assert!(w.press(Press::Lock).changes.is_empty());
    let _ = w.session(sent, Done::AddKey(Err(KeyRefusal::Moving)));
    assert!(w.at() == Step::Key && !w.answered(Step::Key));
    assert!(failure(&w));
    assert_eq!(w.press(Press::Lock).changes.len(), 1);
}

/// Whether the card says why something failed.
fn failure(w: &Walk) -> bool {
    w.view
        .showing(|view, show| ShowFlow::failure(w.kg(), view, show).is_some())
}

/// Invariant: Why the session refused a key is said of that key alone: once its words are gone the Key card of the next words says nothing of it.
/// Regression: The words of a key already loaded were cleared and others made, and the card still called them already loaded.
/// Owner: app
#[test]
fn a_refusal_goes_with_the_words_it_was_of() {
    let mut w = at_key();
    let sent = w.press(Press::Lock);
    let fp = faraday_bip::keys::Fingerprint([1, 2, 3, 4]);
    let _ = w.session(sent, Done::AddKey(Err(KeyRefusal::Duplicate(fp))));
    let _ = w.send(FlowMsg::Back);
    let _ = w.making(Making::Clear);
    for _ in 0..128 {
        let _ = w.making(Making::Flip(true));
    }
    let _ = w.next();
    assert!(w.at() == Step::Key && w.kg().making().made());
    assert!(!failure(&w));
}

/// Invariant: Why the session refused a key goes with a change of form: neither the quiz that adds shares dealt after refused words, nor the Key card of words made after refused shares, says it.
/// Regression: The words of a key already loaded were refused, shares were made next, and their quiz opened with "already loaded", naming the first key, before anything was sent.
/// Owner: app
#[test]
fn a_refusal_goes_with_a_change_of_form() {
    let fp = faraday_bip::keys::Fingerprint([1, 2, 3, 4]);
    let refuse = |w: &mut Walk, sent: Seen| {
        let _ = w.session(sent, Done::AddKey(Err(KeyRefusal::Duplicate(fp))));
        assert!(failure(w));
        let _ = w.send(FlowMsg::Open(Step::Start));
        assert!(w.at() == Step::Start);
    };
    let mut w = at_key();
    let sent = w.press(Press::Lock);
    refuse(&mut w, sent);
    let mut w = share_quiz(w);
    assert!(!failure(&w));

    let _ = w.making(Making::Skip);
    let _ = w.making(Making::Skip);
    let sent = w.next();
    refuse(&mut w, sent);
    let w = key_card(w);
    assert!(!failure(&w));
}

/// Invariant: "Already loaded" is said only while the keys it was said beside are the ones loaded.
/// Regression: The key it named was removed, and the card still called the words already loaded.
/// Owner: app
#[test]
fn a_refusal_goes_with_the_loaded_keys_it_was_said_beside() {
    let mut w = at_key();
    let sent = w.press(Press::Lock);
    let fp = faraday_bip::keys::Fingerprint([1, 2, 3, 4]);
    let _ = w.session(sent, Done::AddKey(Err(KeyRefusal::Duplicate(fp))));
    assert!(failure(&w));
    let gone = Changed::Session(faraday_kernel::session::Changed::KeyGone(KeyId::minted(0)));
    let _ = <KeyGen as Feature>::notice(&mut w.flow, &Notice::Shared(&gone), &w.view.ctx());
    assert!(!failure(&w));
}

/// Two samples of 12 words as Practice hands them out, the first by the fingerprint of the test's
/// key of `abandon` words, so a session that holds that key has the first loaded.
static HANDOUTS: PracticeSamples = PracticeSamples {
    handouts: &[
        Handout {
            name: "ocean",
            words: 12,
            plain: [1, 1, 1, 1],
            with_passphrase: [0x73, 0xc5, 0xda, 0x0a],
        },
        Handout {
            name: "lake",
            words: 24,
            plain: [4, 4, 4, 4],
            with_passphrase: [5, 5, 5, 5],
        },
        Handout {
            name: "river",
            words: 12,
            plain: [2, 2, 2, 2],
            with_passphrase: [3, 3, 3, 3],
        },
    ],
    public: &[],
    nodes: &[],
    signer: None,
    texts: &[],
};

/// Invariant: In Practice, Lock in and Enter on the Key card alike add the first sample of the length made that is not loaded, with or without its passphrase, in place of the words made; with none left, before the self-test and with a stick in both are refused.
/// Regression: Practice keeps the key made, which a person could take away, or Enter asks the making's own gate and is refused where the button locks in.
/// Owner: app
#[test]
fn practice_locks_in_the_next_sample_by_the_button_and_by_enter() {
    let practice = || TestView::demo().with_samples(&HANDOUTS);
    let button = |w: &mut Walk| w.press(Press::Lock);
    let enter = |w: &mut Walk| w.next();
    for lock_in in [&button as &dyn Fn(&mut Walk) -> Seen, &enter] {
        let on = |view: TestView| {
            let mut w = at_key();
            w.view = view;
            let fx = lock_in(&mut w);
            (w, fx)
        };
        let (_, fx) = on(practice().with_selftest_passed());
        assert_eq!(words_added(fx), ["ocean"; 12].join(" "));
        let (_, fx) = on(with_abandon(practice()).with_selftest_passed());
        assert_eq!(words_added(fx), ["river"; 12].join(" "));
        for (view, why) in [
            (
                TestView::demo().with_selftest_passed(),
                LockRefusal::Practice,
            ),
            (practice(), LockRefusal::SelfTest),
            (
                practice()
                    .with_selftest_passed()
                    .with_sticks(vec![a_stick()]),
                LockRefusal::Stick,
            ),
        ] {
            let (w, fx) = on(view);
            assert!(fx.changes.is_empty() && w.at() == Step::Key);
            let lock = StepFlow::refuses(w.kg(), &Own::from(Press::Lock), &w.view.ctx().view);
            assert!(matches!(lock, Some(Refusal::Lock(r)) if r == why));
        }
    }
}

/// Invariant: The strip says a sample was added only once the session has added it: beside a refusal it says what Lock in adds, as before the press.
/// Regression: The strip read "Added sample" beside the reason the session gave for not adding it.
/// Owner: app
#[test]
fn a_sample_is_said_added_only_once_it_is() {
    let strip = |w: &Walk| -> Vec<String> {
        w.view.showing(|view, show| {
            let aids = ShowFlow::aids(w.kg(), view, show);
            aids.lines().iter().map(|l| l.as_str().to_owned()).collect()
        })
    };
    let mut w = at_key();
    w.view = TestView::demo()
        .with_samples(&HANDOUTS)
        .with_selftest_passed();
    let before = strip(&w);
    let sent = w.press(Press::Lock);
    assert_eq!(strip(&w), before);
    let _ = w.session(sent, Done::AddKey(Err(KeyRefusal::Moving)));
    assert!(failure(&w) && before.len() == 1);
    assert_eq!(strip(&w), before);
    let sent = w.press(Press::Lock);
    let _ = w.session(sent, Done::AddKey(Ok(KeyId::minted(0))));
    assert!(strip(&w).len() == 1 && strip(&w) != before);
}

/// Invariant: Once the key is added no card up to Key opens again, by Back or from Your choices; the quiz begins on one draw of the session's randomness, and coming back from Words asks no other.
/// Regression: Back after Lock in reopens the entries of a key already in the session, or the quiz is begun again and its progress lost.
/// Owner: app
#[test]
fn after_lock_in_the_flow_walks_on_to_the_quiz_and_not_back() {
    let mut w = at_words();
    assert_eq!(w.send(FlowMsg::Back).refused.len(), 1);
    for s in [
        Step::Start,
        Step::Length,
        Step::Source,
        Step::Enter,
        Step::Key,
    ] {
        assert!(!w.opens(s), "{s:?}");
    }
    let order = w.next();
    assert_eq!(order.changes.len(), 1);
    let _ = w.drawn(order);
    let _ = w.send(FlowMsg::Back);
    assert!(w.at() == Step::Words);
    assert!(w.next().changes.is_empty() && w.at() == Step::Quiz);
}

/// Invariant: The quiz is done only once it is passed or skipped by two presses: Continue is refused with no word picked, after the first press on Skip too.
/// Regression: Done is offered with the quiz still open, or one press on Skip leaves the words unchecked.
/// Owner: app
#[test]
fn the_quiz_is_left_only_answered_or_skipped_twice() {
    let mut w = at_words();
    let order = w.next();
    let _ = w.drawn(order);
    for _ in 0..2 {
        let onward = StepFlow::onward(w.kg(), &w.view.ctx().view);
        assert!(matches!(onward, Onward::Refused(Refusal::QuizOpen)));
        let _ = w.next();
        assert!(matches!(w.flow.refused(), Some(Refusal::QuizOpen)));
        assert!(w.at() == Step::Quiz);
        let _ = w.making(Making::Skip);
    }
    let onward = StepFlow::onward(w.kg(), &w.view.ctx().view);
    assert!(matches!(onward, Onward::Ready));
    let _ = w.next();
    assert!(w.at() == Step::Made);
}

/// Invariant: When the session has no randomness for the quiz's order no quiz begins, on Quiz or with Back pressed to Words before the answer: the flow stands on Words, says why, Quiz stays shut, and Next asks again.
/// Regression: The quiz begins in one fixed order, or the failure arrives on Words, leaves Words answered, and Quiz opens with no quiz begun.
/// Owner: app
#[test]
fn a_quiz_without_randomness_waits_on_words() {
    for back_first in [false, true] {
        let mut w = at_words();
        let order = w.next();
        if back_first {
            let _ = w.send(FlowMsg::Back);
        }
        let _ = w.session(order, Done::Draw(Err(NoRandomness::System)));
        assert!(w.at() == Step::Words && failure(&w));
        assert!(!w.opens(Step::Quiz));
        assert_eq!(w.next().changes.len(), 1, "asked again");
    }
}

/// Invariant: The result card holds nothing of the key made but its place in the session: the entries, the words and the quiz are gone, and no card before it opens.
/// Regression: The words stay in New key's state after the quiz, behind a card that shows none.
/// Owner: app
#[test]
fn the_result_card_keeps_no_words() {
    let mut w = at_result();
    assert!(!w.kg().making().made() && w.kg().making().quiz_stands().is_none());
    assert!(w.kg().making().progress().0 == 0);
    assert_eq!(w.send(FlowMsg::Back).refused.len(), 1);
    assert!(!w.opens(Step::Words) && !w.opens(Step::Quiz));
}

/// Invariant: From the result card, Make a wallet with this key names the key just added and Done ends the flow, and after either, as after Another, New key stands on Start with nothing chosen; none of them is taken before the result.
/// Regression: The wallet is begun with another key than the one made, or New key opened again stands on the last key's card.
/// Owner: app
#[test]
fn the_result_leads_on_and_new_key_begins_again() {
    let mut early = at_words();
    early.view = with_abandon(view());
    let _ = early.press(Press::Another);
    assert!(early.press(Press::Wallet).outs.is_empty() && early.at() == Step::Words);
    let begun_again = |w: &Walk| w.at() == Step::Start && !StepFlow::begun(w.kg());
    let mut w = at_result();
    let fx = w.press(Press::Wallet);
    assert!(matches!(
        fx.outs.as_slice(),
        [Out::MakeWallet([0x73, 0xc5, 0xda, 0x0a])]
    ));
    assert!(begun_again(&w));
    let mut w = at_result();
    let fx = w.next();
    assert!(matches!(fx.outs.as_slice(), [Out::Leave(Ending::Finished)]));
    assert!(begun_again(&w));
    let mut w = at_result();
    let _ = w.press(Press::Another);
    assert!(begun_again(&w));
}

/// Each word's row as the Key card draws it behind Show words.
fn drawn_words(w: &Walk) -> Vec<String> {
    use faraday_organisms::content::Block;
    w.cards(|blocks| {
        blocks
            .into_iter()
            .find_map(|b| match b {
                Block::Reveal(m) => Some(m.rows().map(|(_, v)| v.to_owned()).collect()),
                _ => None,
            })
            .unwrap_or_default()
    })
}

/// Invariant: The generator's words are drawn masked, none by its length, until the device check answers a press on Show words; an answer that comes after Back left the card, or after the page was left, shows nothing, and a card come back to is masked.
/// Regression: The words show at the press before the device check cleared it, or a late answer shows them to whoever opens the page next.
/// Owner: app
#[test]
fn the_words_show_only_after_the_device_check_clears_the_press() {
    let mut w = at_key_by_device();
    let masked = |w: &Walk| {
        let rows = drawn_words(w);
        rows.len() == 12 && rows.iter().all(|r| *r == rows[0]) && w.words().is_empty()
    };
    assert!(masked(&w));
    let gate = w.show_asked();
    assert!(masked(&w));
    w.cleared(gate);
    assert!(drawn_words(&w) == w.words() && w.words().len() == 12);
    // Back and on again: masked.
    let _ = w.send(FlowMsg::Back);
    let _ = w.next();
    assert!(w.at() == Step::Key && masked(&w));
    // Asked, then Back: the answer opens nothing on Entries.
    let gate = w.show_asked();
    let _ = w.send(FlowMsg::Back);
    w.cleared(gate);
    assert!(!w.kg().words_shown());
    let _ = w.next();
    // Asked, then the page left and come back to on Key.
    let gate = w.show_asked();
    w.left();
    w.cleared(gate);
    assert!(w.at() == Step::Key && masked(&w));
}

/// Invariant: The words of a key made from entries on the screen show at once on Key, with no Show words, and a Show press asks the device check nothing.
/// Regression: New key's Key and Words steps held every key's words behind Show words though the rolls they come from were on the screen.
/// Owner: app
#[test]
fn the_words_made_from_entries_show_with_no_eye() {
    let mut w = at_key();
    assert_eq!(w.words().len(), 12);
    assert!(drawn_words(&w).is_empty(), "no Show words is drawn");
    assert!(w.making(Making::Show).outs.is_empty());
    assert_eq!(w.words().len(), 12);
}

/// Invariant: A mix stays on Randomness until it has two sources, and one that takes this device's generator keeps its words behind Show words.
/// Regression: The mix moves on as every other way does, before its sources are picked, or its words show at once though part of them was never on the screen.
/// Owner: app
#[test]
fn a_mix_waits_for_its_sources_and_hides_the_generators_words() {
    let mut w = at_entries(Way::Coins);
    assert!(w.opens(Step::Source));
    let _ = w.making(Making::Way(Way::Mix.index()));
    // Coins, and the generator.
    let _ = w.making(Making::Member(1));
    let _ = w.next();
    assert!(matches!(w.flow.refused(), Some(Refusal::Mix(_))));
    assert!(w.at() == Step::Source && !w.answered(Step::Source));
    let _ = w.making(Making::Member(3));
    let _ = w.next();
    for _ in 0..128 {
        let _ = w.making(Making::Flip(false));
    }
    let _ = w.next();
    assert!(w.at() == Step::Enter, "the generator is still to come");
    let asked = w.making(Making::Draw);
    let _ = w.drawn(asked);
    let _ = w.next();
    assert!(w.at() == Step::Key && w.kg().making().made());
    assert!(w.words().is_empty());
}

/// Invariant: SLIP-39 shares put no key in the session until every share is read back; the key of shares read back needs no other backup, and one whose quiz was skipped is held for it.
/// Regression: The key of the shares is added as they are dealt, or a skipped quiz leaves a key that says it is backed up.
/// Owner: app
#[test]
fn shares_are_read_back_before_their_key_is_added() {
    let mut w = at_share_quiz();
    let mut answers = 0;
    let added = loop {
        let right = {
            let view = w.view.ctx().view;
            w.kg()
                .making()
                .quiz_on_screen(&view)
                .map(|q| q.correct_slot())
        };
        let _ = w.making(Making::Pick(right.expect("a word is asked") as u8));
        let fx = w.next();
        answers += 1;
        assert!(answers < 200, "the quiz ends");
        if w.kg().making().quiz_passed() {
            assert!(fx.changes.is_empty(), "nothing is added by the last answer");
            break w.next();
        }
        if w.kg().making().next_share_waits() {
            let _ = w.drawn(fx);
        } else {
            assert!(fx.changes.is_empty());
        }
    };
    assert!(w.kg().making().share_quizzed() == Some((2, 3)));
    let after = w.session(added, Done::AddKey(Ok(KeyId::minted(0))));
    assert!(!holds(after) && w.at() == Step::Made);

    let mut w = at_share_quiz();
    let _ = w.making(Making::Skip);
    let _ = w.making(Making::Skip);
    let added = w.next();
    let after = w.session(added, Done::AddKey(Ok(KeyId::minted(0))));
    assert!(holds(after) && w.at() == Step::Made);
}

/// Invariant: Each share opens hidden: one shown is off the screen as soon as another is turned to (F104).
/// Regression: Next share draws the next one's words in the clear while the person still writes the last.
/// Owner: app
#[test]
fn another_share_opens_hidden() {
    let mut w = at_share_quiz();
    assert!(w.opens(Step::Words));
    let _ = w.making(Making::Share(-1));
    let gate = w.show_asked();
    w.cleared(gate);
    assert!(!w.words().is_empty());
    let _ = w.next();
    assert!(w.at() == Step::Words && w.words().is_empty());
}

/// Invariant: Practice deals no SLIP-39 shares, for no sample stands in for a set: no way is taken on Randomness, by a press or by Enter.
/// Regression: Practice deals shares of a key of the person's own, which they could take away.
/// Owner: app
#[test]
fn practice_takes_no_way_for_shares() {
    let mut w = Walk::on(
        TestView::demo()
            .with_samples(&HANDOUTS)
            .with_selftest_passed(),
    );
    let _ = w.start(Start::Make(Form::Slip39));
    let _ = w.next();
    assert_eq!(w.making(Making::Way(Way::Coins.index())).refused.len(), 1);
    let _ = w.next();
    assert!(matches!(w.flow.refused(), Some(Refusal::Practice)));
    assert!(w.at() == Step::Source);
}

/// Invariant: A lock leaves nothing of the key being made: the entries, the words and an ask of the device check are gone.
/// Regression: The flow's lock is written by hand, as Make a new wallet's is, and leaves out the making or the ask.
/// Owner: app
#[test]
fn a_lock_leaves_nothing_the_flow_held() {
    let mut w = at_key_by_device();
    let gate = w.show_asked();
    assert!(AtLock::holds(&w.flow).any());
    AtLock::at_lock(&mut w.flow);
    w.cleared(gate);
    assert!(AtLock::holds(&w.flow) == Holds::NONE);
    assert!(!w.kg().making().made() && w.kg().making().indices().is_none());
}

/// Invariant: A page left keeps the entries and its place until a lock; Cancel asks before entries are lost and then drops them; nothing drops them while the session's answer to the key is awaited.
/// Regression: Leaving New key loses the rolls, Cancel throws them away unasked, or a flow ended keeps them.
/// Owner: app
#[test]
fn cancel_asks_and_drops_and_leaving_keeps_what_was_entered() {
    let mut w = at_key();
    w.left();
    assert!(w.at() == Step::Key && w.kg().making().made());
    let asked = w.send(FlowMsg::Cancel);
    assert!(asked.outs.is_empty() && w.kg().making().made());
    let ended = w.send(FlowMsg::CancelSure);
    assert!(matches!(
        ended.outs.as_slice(),
        [Out::Leave(Ending::Cancelled)]
    ));
    assert!(!w.kg().making().made() && !StepFlow::begun(w.kg()));
    let mut w = at_key();
    let _ = w.press(Press::Lock);
    assert_eq!(w.send(FlowMsg::Cancel).refused.len(), 1);
    assert!(w.kg().making().made());
}

/// Fills the entries of `way` by `entry` (a key, and the press it is taken as) typed in one flow
/// and tapped in another, and compares the words made.
fn same_words(way: Way, stray: &[char], entry: impl Fn(usize) -> (char, Making)) {
    let mut typed = at_entries(way);
    let mut tapped = at_entries(way);
    let progress = |w: &Walk| w.kg().making().progress();
    // One entry too many is taken back by Backspace.
    let _ = typed.own(Own::Key(Key::Char(entry(1).0)));
    let _ = typed.own(Own::Key(Key::Backspace));
    let mut i = 0;
    while progress(&tapped).0 < progress(&tapped).1 {
        let (key, tap) = entry(i);
        let _ = typed.own(Own::Key(Key::Char(key)));
        let _ = tapped.making(tap);
        for c in stray {
            let _ = typed.own(Own::Key(Key::Char(*c)));
        }
        i += 1;
        assert!(i < 400, "the entries fill");
    }
    assert!(progress(&typed) == progress(&tapped), "{}", way.index());
    let _ = typed.next();
    let _ = tapped.next();
    assert!(typed.words().len() == 12 && typed.words() == tapped.words());
}

/// Invariant: A key made from typed entries is the key the same entries tapped make, for dice, dice read as flips, coins, cards and hex; Backspace takes the last one back, and a key that is no entry of the source changes nothing.
/// Regression: A typed suit, side or digit is taken as another entry than the one its pad sends, and the key made is not the one the person entered.
/// Owner: app
#[test]
fn typed_entries_make_the_words_tapped_entries_make() {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let face = |i: usize| (i % 6) as u8 + 1;
    same_words(Way::DiceHashed, &['0', '7', 'h'], |i| {
        ((b'0' + face(i)) as char, Making::Roll(face(i)))
    });
    same_words(Way::DiceFlips, &['0', 'x'], |i| match i % 5 {
        0 => ('h', Making::Flip(true)),
        1 => ('T', Making::Flip(false)),
        _ => ((b'0' + face(i)) as char, Making::DieFlip(face(i))),
    });
    same_words(Way::Coins, &['4', 'x'], |i| {
        let side = ['h', 'T', '1', '0', 'H', 't'][i % 6];
        (side, Making::Flip(matches!(side, 'h' | 'H' | '1')))
    });
    same_words(Way::Hex, &['g'], |i| {
        let d = HEX[(i * 7 + i / 3) % 16] as char;
        (d, Making::Hex(d))
    });
    same_words(Way::Cards, &['x'], |j| {
        // Every card once, in an order that uses every suit; a rank then its suit.
        let c = (j / 2 * 7) % 52;
        if j % 2 == 0 {
            let r = c % 13;
            (faraday_entropy::RANKS[r], Making::Rank(r as u8))
        } else {
            let s = c / 13;
            (['s', 'H', 'd', 'C'][s], Making::Suit(s as u8))
        }
    });
}

/// Invariant: New key's typed rolls and its hexadecimal pad, which are the seed, each carry the caution against a real one once on an online product, and not on the device.
/// Regression: The line was drawn under no field that takes a secret (main 24a4901f7).
/// Owner: app
#[test]
fn what_is_entered_for_a_key_cautions_on_an_online_product_alone() {
    use faraday_organisms::content::Block;
    let cautions = |w: &Walk| {
        w.cards(|blocks| {
            blocks
                .iter()
                .filter(|b| matches!(b, Block::Caution(_)))
                .count()
        })
    };
    for (way, typing) in [(Way::DiceHashed, true), (Way::Hex, false)] {
        let mut w = at_entries(way);
        let _ = w.making(Making::Typing(typing));
        assert_eq!(cautions(&w), 0, "{} on the device", way.index());
        w.view = TestView::demo();
        assert_eq!(cautions(&w), 1, "{}", way.index());
    }
}

/// Invariant: Only the Enter step of SLIP-39 shares, whose Next deals the set, says its press draws the system's randomness; the same step of words does not.
/// Regression: The small panel's menu offered no Add randomness before the shares' identifier and split were drawn.
/// Owner: app
#[test]
fn only_the_shares_enter_step_draws_at_its_press() {
    for (form, words, draws) in [(Form::Words, 12, false), (Form::Slip39, 20, true)] {
        let mut w = Walk::on(view());
        let _ = w.start(Start::Make(form));
        let _ = w.making(Making::Words(words));
        assert!(!w.kg().draws_at_press());
        // A share's length card waits for Continue.
        if w.at() == Step::Length {
            let _ = w.next();
        }
        let _ = w.making(Making::Way(Way::Coins.index()));
        assert!(w.at() == Step::Enter);
        assert_eq!(w.kg().draws_at_press(), draws);
    }
}
