//! New key's flow: the walk from Start to the quiz, Lock in's gate, the session's answers and
//! what a lock leaves. The tests call the flow's own methods; the runner that drives them is the
//! kernel's.

use faraday_app_test::{TestView, changed, done, seen};
use faraday_forms::Form;
use faraday_kernel::reveal::Answer as Cleared;
use faraday_kernel::session::{AddKey, Change, Done, KeyInput};
use faraday_kernel::shared::AnyChange;
use faraday_kernel::{
    AtLock, Back, CancelOffer, Done as Answer, Ending, FlowMsg, Gate, Handout, KeyId, Notice,
    PracticeSamples, StepFlow,
};
use faraday_key_making::{LockRefusal, Msg as MakingMsg, Press as Making, Way};
use faraday_keys::Refusal as KeyRefusal;
use faraday_pass_field::{By, Msg as PassMsg};
use faraday_port::bytes::Bytes;
use faraday_port::event::Key;
use faraday_present::ShowFlow;
use faraday_strings::EN;

use crate::{Answer as Choice, KeyGen, Out, Own, Press, Refusal, Start, Step};

fn view() -> TestView {
    TestView::device().with_selftest_passed()
}

/// The proof that no stick is in, as the test's view has none.
fn free() -> faraday_kernel::NoStick<'static> {
    let v: &'static TestView = Box::leak(Box::new(view()));
    v.ctx()
        .view
        .facts
        .no_stick()
        .expect("no stick in the test's view")
}

type Seen = faraday_app_test::Seen<FlowMsg<Step, Own>, Out>;

fn press(kg: &mut KeyGen, p: Press) -> Seen {
    let v = view();
    seen(StepFlow::own(kg, Own::from(p), &v.ctx()))
}

fn making(kg: &mut KeyGen, p: Making) -> Seen {
    press(kg, Press::Making(p))
}

fn place(of: Start) -> u8 {
    of.index()
}

fn flows_own(msg: FlowMsg<Step, Own>) -> Own {
    match msg {
        FlowMsg::Own(own) => own,
        _ => panic!("an answer is the flow's own message"),
    }
}

/// A flow on Length, its words chosen, with coins as its source and 128 tails entered.
fn entered(asks_passphrase: bool) -> KeyGen {
    let mut kg = KeyGen::new(asks_passphrase);
    enter(&mut kg);
    kg
}

/// A flow on Start walked to the Key card: words chosen, coins as the source, 128 tails entered.
fn enter(kg: &mut KeyGen) {
    let _ = press(kg, Press::Start(place(Start::Make(Form::Words))));
    let _ = making(kg, Making::Words(12));
    let _ = making(kg, Making::Way(Way::Coins.index()));
    let v = view();
    assert_eq!(kg.at, Step::Enter);
    for _ in 0..128 {
        let _ = making(kg, Making::Flip(false));
    }
    let _ = StepFlow::forward(kg, &v.ctx());
    assert_eq!(kg.at, Step::Key);
}

/// A flow walked to the Key card with this device's generator: the one way whose words stay
/// behind Show words (the others are made from entries on the screen).
fn enter_by_device(kg: &mut KeyGen) {
    let _ = press(kg, Press::Start(place(Start::Make(Form::Words))));
    let _ = making(kg, Making::Words(12));
    let _ = making(kg, Making::Way(Way::Device.index()));
    let _ = making(kg, Making::Draw);
    let drawn = MakingMsg::Drawn(Ok(Bytes::new(vec![9; 32])));
    let _ = StepFlow::own(kg, Own::Making(drawn), &view().ctx());
    let _ = StepFlow::forward(kg, &view().ctx());
    assert_eq!(kg.at, Step::Key);
}

fn locked(kg: &mut KeyGen) {
    let v = view();
    let fx = seen(StepFlow::forward(kg, &v.ctx()).expect("lock in is allowed"));
    let change = fx.changes.into_iter().next().expect("AddKey");
    let msg = done(change, Answer::Session(Done::AddKey(Ok(KeyId::minted(1)))));
    let _ = StepFlow::own(kg, flows_own(msg), &v.ctx());
}

/// Invariant: Next on Start is refused until a choice is made, only the ways of making words, codex32 shares and SLIP-39 shares are offered on a flow of its own, SLIP-39 under Other forms, choosing words moves on by itself to Length, and choosing codex32 shares hands over to the worksheet and stays on Start.
/// Regression: Next on Start moves on with nothing chosen, or Make codex32 shares is refused as not offered so the worksheet cannot be reached from New key.
/// Owner: app
#[test]
fn start_offers_only_what_is_made_here_and_moves_on_with_a_choice() {
    let v = view();
    let mut kg = KeyGen::new(false);
    assert!(matches!(
        StepFlow::forward(&mut kg, &v.ctx()),
        Err(Refusal::NoStart)
    ));
    let starts = kg.starts();
    assert_eq!(starts.len(), 3);
    assert_eq!(starts[0], Start::Make(Form::Words));
    assert_eq!(starts[1], Start::Make(Form::Codex32));
    assert_eq!(starts[2], Start::Make(Form::Slip39));
    assert!(starts[2].other() && !starts[1].other());
    let codex32 = Own::from(Press::Start(place(Start::Make(Form::Codex32))));
    assert!(StepFlow::refuses(&kg, &codex32, &v.ctx().view).is_none());
    let fx = seen(StepFlow::own(&mut kg, codex32, &v.ctx()));
    assert!(fx.outs.iter().any(|o| matches!(o, Out::Codex32)));
    assert_eq!((kg.at, kg.start), (Step::Start, None));
    assert!(!StepFlow::open(&mut kg, Step::Length));
    assert!(StepFlow::answer(&kg, Step::Start).is_none());
    let _ = press(&mut kg, Press::Start(place(Start::Make(Form::Words))));
    assert_eq!(kg.at, Step::Length);
    assert!(matches!(
        StepFlow::answer(&kg, Step::Start),
        Some(Choice::Start(0))
    ));
}

/// Invariant: Where the ways of adding a key already held are offered, the Start card offers typing every form in the key-form registry, the xprv and the hex seed included, and Scan, and a typed form asks the parent for Add a key in that form.
/// Regression: A form added to the registry, or the xprv or the hex seed, is left off the Start card because its choices are a hand list.
/// Owner: app
#[test]
fn every_form_in_the_registry_is_offered_to_type() {
    let v = view();
    let mut kg = KeyGen::new(false);
    kg.held_offered = true;
    let starts = kg.starts();
    assert!(starts.contains(&Start::Scan));
    for form in Form::ALL {
        assert!(starts.contains(&Start::Type(form)), "{form:?} is offered");
    }
    assert_eq!(starts.first(), Some(&Start::Make(Form::Words)));
    for form in [Form::Xprv, Form::HexSeed] {
        let own = Own::from(Press::Start(place(Start::Type(form))));
        assert!(StepFlow::refuses(&kg, &own, &v.ctx().view).is_none());
        let fx = seen(StepFlow::own(&mut kg, own, &v.ctx()));
        assert!(
            fx.outs
                .iter()
                .any(|o| matches!(o, Out::AddKey(c) if *c == form.code()))
        );
    }
}

/// Invariant: Messages the cards never draw are refused if a replay carries them: a Start choice the flow does not offer (a typed form, Scan), a word count not on offer, and an entry on a step that takes none.
/// Regression: A replayed typed Start choice moves the flow on, or an entry on the Words step changes the key's entries.
/// Owner: app
#[test]
fn a_replayed_message_the_cards_never_offer_is_refused() {
    let v = view();
    let mut kg = KeyGen::new(false);
    for held in [Start::Type(Form::Words), Start::Scan] {
        let own = Own::from(Press::Start(place(held)));
        assert!(matches!(
            StepFlow::refuses(&kg, &own, &v.ctx().view),
            Some(Refusal::NotOffered)
        ));
        let before = kg.at;
        let _ = StepFlow::own(&mut kg, own, &v.ctx());
        assert_eq!((kg.at, kg.start), (before, None));
    }
    let _ = press(&mut kg, Press::Start(place(Start::Make(Form::Words))));
    let _ = making(&mut kg, Making::Words(13));
    assert_eq!((kg.at, kg.making().words()), (Step::Length, 12));
    let mut locked_in = entered(false);
    locked(&mut locked_in);
    let before = locked_in.making().progress();
    let _ = making(&mut locked_in, Making::Flip(true));
    assert_eq!(
        (locked_in.at, locked_in.making().progress()),
        (Step::Words, before)
    );
}

/// Invariant: A press on a word count moves on, the chosen one again too; a different count made later clears the entries and what follows but keeps the Source answer; a count not on offer is no choice.
/// Regression: Changing the length leaves entries of the old length to make the words, or forgets the source.
/// Owner: app
#[test]
fn a_new_length_keeps_the_source_and_clears_the_rest() {
    let mut kg = entered(false);
    assert!(kg.making().made());
    assert!(StepFlow::open(&mut kg, Step::Length));
    let _ = making(&mut kg, Making::Words(24));
    assert_eq!((kg.at, kg.making().words()), (Step::Source, 24));
    assert!(kg.passed.source, "the Source answer stands");
    assert!(!kg.making().made());
    assert_eq!(kg.making().progress().0, 0);
    assert!(!kg.passed.words);
    // The chosen count pressed again moves on from Length.
    assert!(StepFlow::open(&mut kg, Step::Length));
    let _ = making(&mut kg, Making::Words(24));
    assert_eq!(kg.at, Step::Source);
}

/// Invariant: Done with the entries still to come is refused with the counts, and a step is opened from Your choices only when every step before it is answered.
/// Regression: Enter moves on with a short entry, or a later step opens past an unanswered one.
/// Owner: app
#[test]
fn entries_must_be_in_before_the_words_and_steps_open_in_order() {
    let v = view();
    let mut kg = KeyGen::new(false);
    let _ = press(&mut kg, Press::Start(place(Start::Make(Form::Words))));
    assert!(!StepFlow::open(&mut kg, Step::Key));
    assert!(!StepFlow::open(&mut kg, Step::Enter));
    let _ = making(&mut kg, Making::Words(12));
    assert!(StepFlow::forward(&mut kg, &v.ctx()).is_ok());
    let _ = StepFlow::forward(&mut kg, &v.ctx());
    assert_eq!(kg.at, Step::Enter);
    let _ = making(&mut kg, Making::Roll(3));
    match StepFlow::forward(&mut kg, &v.ctx()) {
        Err(Refusal::EntriesShort { have, need }) => assert!(have == 1 && need > 1),
        _ => panic!("short entries are refused"),
    }
    assert_eq!(kg.at, Step::Enter);
    assert!(!StepFlow::open(&mut kg, Step::Key));
}

/// Invariant: Lock in is refused on the Key card while the self-test has not passed, in Practice and while the passphrase pair differs; with none of these it sends the key and its answer moves the flow to Words.
/// Regression: Lock in adds a key with a passphrase typed wrongly twice, before the self-test, or in Practice where it cannot finish.
/// Owner: app
#[test]
fn lock_in_is_refused_until_the_gate_is_met_and_then_adds_the_key() {
    let ok = view();
    let mut kg = entered(true);
    let lock = Own::from(Press::Lock);
    assert!(StepFlow::refuses(&kg, &lock, &ok.ctx().view).is_none());
    let early = TestView::device();
    assert!(matches!(
        StepFlow::refuses(&kg, &lock, &early.ctx().view),
        Some(Refusal::Lock(LockRefusal::SelfTest))
    ));
    let practice = TestView::demo().with_selftest_passed();
    assert!(matches!(
        StepFlow::refuses(&kg, &lock, &practice.ctx().view),
        Some(Refusal::Lock(LockRefusal::Practice))
    ));
    let key = |kg: &mut KeyGen, c: char, by: By| {
        let msg = MakingMsg::Pass(PassMsg::Key(Key::Char(c), by));
        let _ = StepFlow::own(kg, Own::Making(msg), &ok.ctx());
    };
    key(&mut kg, 'a', By::Screen);
    assert!(matches!(
        StepFlow::refuses(&kg, &lock, &ok.ctx().view),
        Some(Refusal::Lock(LockRefusal::PassphrasesDiffer))
    ));
    let _ = StepFlow::own(
        &mut kg,
        Own::Making(MakingMsg::Pass(PassMsg::Key(Key::Tab, By::Screen))),
        &ok.ctx(),
    );
    key(&mut kg, 'a', By::Screen);
    assert!(StepFlow::refuses(&kg, &lock, &ok.ctx().view).is_none());
    // A refused forward sends nothing.
    let mut other = entered(true);
    key(&mut other, 'b', By::Screen);
    assert!(matches!(
        StepFlow::forward(&mut other, &ok.ctx()),
        Err(Refusal::Lock(LockRefusal::PassphrasesDiffer))
    ));
    assert!(!other.adding());

    let fx = seen(StepFlow::forward(&mut kg, &ok.ctx()).expect("allowed"));
    assert_eq!(fx.changes.len(), 1);
    assert!(kg.adding() && StepFlow::running(&kg));
    assert!(
        !StepFlow::open(&mut kg, Step::Length),
        "no step opens while it runs"
    );
    let change = fx.changes.into_iter().next().expect("AddKey");
    let msg = done(change, Answer::Session(Done::AddKey(Ok(KeyId::minted(1)))));
    let after = seen(StepFlow::own(&mut kg, flows_own(msg), &ok.ctx()));
    assert_eq!(
        after.changes.len(),
        1,
        "the key is held until it is backed up"
    );
    assert!(kg.locked() && !kg.adding());
    assert_eq!(kg.at, Step::Words);
    assert!(kg.making().pass().is_empty());
    assert_eq!(kg.key(), Some(KeyId::minted(1)));
}

/// Invariant: The session's refusal of the key leaves the flow on the Key card, not locked in, with the reason kept for the card; and Lock in is not sent again while its answer is awaited.
/// Regression: A refused key is shown as added, or a second Lock in sends the same key twice.
/// Owner: app
#[test]
fn a_refused_key_stays_unlocked_and_is_sent_once() {
    let mut kg = entered(false);
    let v = view();
    let first = seen(StepFlow::own(&mut kg, Own::from(Press::Lock), &v.ctx()));
    assert_eq!(first.changes.len(), 1);
    let again = seen(StepFlow::own(&mut kg, Own::from(Press::Lock), &v.ctx()));
    assert!(again.changes.is_empty());
    let change = first.changes.into_iter().next().expect("AddKey");
    let fp = faraday_bip::keys::Fingerprint([1, 2, 3, 4]);
    let msg = done(
        change,
        Answer::Session(Done::AddKey(Err(KeyRefusal::Duplicate(fp)))),
    );
    let _ = StepFlow::own(&mut kg, flows_own(msg), &v.ctx());
    assert!(!kg.adding() && !kg.locked());
    assert_eq!(kg.at, Step::Key);
    assert!(matches!(kg.failed, Some(crate::Why::Duplicate(_))));
    let retry = seen(StepFlow::own(&mut kg, Own::from(Press::Lock), &v.ctx()));
    assert_eq!(retry.changes.len(), 1);
}

/// Invariant: After Lock in Back stops at Key and no step up to Key opens; Next on Words begins the quiz from the session's randomness, once: coming back to Words and on again asks nothing.
/// Regression: Back after Lock in reopens the entries, or the quiz is begun again and its progress lost.
/// Owner: app
#[test]
fn after_lock_in_the_flow_walks_on_to_the_quiz_and_not_back() {
    let v = view();
    let mut kg = entered(false);
    locked(&mut kg);
    assert_eq!(StepFlow::back_stop(&kg), Some(Step::Key));
    for s in [
        Step::Start,
        Step::Length,
        Step::Source,
        Step::Enter,
        Step::Key,
    ] {
        assert!(!StepFlow::open(&mut kg, s), "{s:?}");
    }
    let draw = seen(StepFlow::forward(&mut kg, &v.ctx()).expect("Words"));
    assert_eq!((kg.at, draw.changes.len()), (Step::Quiz, 1));
    let msg = done(
        draw.changes.into_iter().next().expect("Draw"),
        Answer::Session(Done::Draw(Ok(Bytes::new(vec![9; 32])))),
    );
    let _ = StepFlow::own(&mut kg, flows_own(msg), &v.ctx());
    assert!(kg.making().quiz_stands().is_some());
    assert_eq!(StepFlow::back(&mut kg), Back::Stepped);
    assert_eq!(kg.at, Step::Words);
    let again = seen(StepFlow::forward(&mut kg, &v.ctx()).expect("Quiz"));
    assert_eq!((kg.at, again.changes.len()), (Step::Quiz, 0));
    // The quiz is not done until every word is answered or skipped twice.
    assert!(matches!(
        StepFlow::forward(&mut kg, &v.ctx()),
        Err(Refusal::QuizOpen)
    ));
    let _ = making(&mut kg, Making::Skip);
    let _ = making(&mut kg, Making::Skip);
    // The quiz done opens the result card; Done on it ends the flow.
    let on = seen(StepFlow::forward(&mut kg, &v.ctx()).expect("the result"));
    assert!(on.outs.is_empty());
    assert_eq!(kg.at, Step::Made);
    // The words went as it opened, so no card before it does.
    assert!(!kg.making().made());
    assert!(StepFlow::back_stop(&kg) == Some(Step::Quiz));
    assert!(!StepFlow::open(&mut kg, Step::Words) && !StepFlow::open(&mut kg, Step::Quiz));
}

/// The words' block as the card draws it: each row's value as drawn and the press its Show (or
/// Hide) sends, offered.
fn drawn_words(kg: &KeyGen) -> (Vec<String>, Own) {
    use faraday_organisms::content::Block;
    use faraday_organisms::{Offered, RevealForm};
    use faraday_present::{FlowPress, ShowFlow};
    view()
        .showing(|view, show| {
            ShowFlow::card(kg, view, show)
                .0
                .into_iter()
                .find_map(|b| match b {
                    Block::Reveal(m) => match m.form() {
                        RevealForm::Button {
                            offered: Offered::Yes(FlowPress::Own(p)),
                            ..
                        } => Some((
                            m.rows().map(|(_, v)| v.to_owned()).collect(),
                            Own::from(p.clone()),
                        )),
                        _ => None,
                    },
                    _ => None,
                })
        })
        .unwrap_or_else(|| panic!("the card draws the words with an offered Show"))
}

/// Whether every word drawn is the mask, never a word nor its length.
fn masked(kg: &KeyGen) -> bool {
    let (rows, _) = drawn_words(kg);
    rows.len() == 12 && rows.iter().all(|r| *r == "\u{2022}".repeat(8))
}

/// The drawn Show pressed: the gate it asks the device check under.
fn show_asked(kg: &mut KeyGen) -> Gate {
    let (_, show) = drawn_words(kg);
    match seen(StepFlow::own(kg, show, &view().ctx())).outs.as_slice() {
        [Out::Reveal(g)] => *g,
        _ => panic!("Show asks the device check"),
    }
}

fn answer(kg: &mut KeyGen, gate: Gate) {
    let _ = StepFlow::own(kg, Own::Reveal(Cleared::cleared(gate)), &view().ctx());
}

/// Invariant: The words are drawn masked (eight bullets each, never a word) until the device check answers the drawn Show's own latest ask; an unasked answer, an earlier ask's or another gate's shows nothing; Show while they show hides them asking nothing; an ask answered after Back left the Key step, after Left or after a lock shows nothing; the Devices sheet's hide keeps the ask; shown words are masked again after a hide.
/// Regression: The words show at the press before the device check cleared it, a late or stray answer shows them, Show stays dead after a cancelled check, or they stay on screen after a lock or a step change.
/// Owner: app
#[test]
fn the_words_show_only_after_the_device_check_clears_the_press() {
    let mut kg = KeyGen::new(false);
    enter_by_device(&mut kg);
    assert!(masked(&kg));
    answer(&mut kg, Gate::app(8));
    assert!(masked(&kg));
    // The check was cancelled without an answer: the next press asks again, under a fresh gate.
    let first = show_asked(&mut kg);
    let second = show_asked(&mut kg);
    assert_ne!(first, second);
    answer(&mut kg, first);
    answer(&mut kg, Gate::app(second.get() + 1));
    assert!(masked(&kg));
    // The Devices sheet's hide keeps the ask; its answer shows the words made.
    AtLock::hide(&mut kg);
    answer(&mut kg, second);
    let (rows, hide) = drawn_words(&kg);
    let words: Vec<String> = (0..12)
        .map(|i| kg.making().word(i, free()).unwrap_or_default().to_owned())
        .collect();
    assert!(!words[0].is_empty());
    assert_eq!(rows, words);
    // Hiding is at once and asks nothing.
    assert!(
        seen(StepFlow::own(&mut kg, hide, &view().ctx()))
            .outs
            .is_empty()
    );
    assert!(masked(&kg));
    // Shown, then a hide (a step change, the idle warning): masked.
    let gate = show_asked(&mut kg);
    answer(&mut kg, gate);
    assert!(!masked(&kg));
    AtLock::hide(&mut kg);
    assert!(masked(&kg));
    // Asked, then Back off the Key step: the answer on Entries opens nothing, on return either.
    let gate = show_asked(&mut kg);
    assert_eq!(StepFlow::back(&mut kg), Back::Stepped);
    AtLock::hide(&mut kg);
    answer(&mut kg, gate);
    let _ = StepFlow::forward(&mut kg, &view().ctx());
    assert_eq!(kg.at, Step::Key);
    assert!(masked(&kg));
    // Asked, then the page left and resumed on Key: the late answer opens nothing.
    let gate = show_asked(&mut kg);
    let _ = faraday_app_test::left(&mut kg, &TestView::device().ctx());
    assert_eq!(kg.at, Step::Key);
    answer(&mut kg, gate);
    assert!(masked(&kg));
    // Asked, then a lock: the answer opens nothing, and the flow holds nothing.
    let gate = show_asked(&mut kg);
    AtLock::at_lock(&mut kg);
    answer(&mut kg, gate);
    assert_eq!(AtLock::holds(&kg), faraday_kernel::Holds::NONE);
}

/// Invariant: A lock wipes the flow: the entries, the words, the typed passphrase and the quiz are gone and the flow holds nothing; before it the flow reports what it holds, and a Cancel with entries asks first.
/// Regression: A lock leaves the entries or words made in the flow's state.
/// Owner: app
#[test]
fn a_lock_leaves_nothing_the_flow_held() {
    let v = view();
    let mut kg = entered(true);
    let _ = StepFlow::own(
        &mut kg,
        Own::Making(MakingMsg::Pass(PassMsg::Key(Key::Char('p'), By::Screen))),
        &v.ctx(),
    );
    assert!(kg.holds().typed);
    assert!(matches!(StepFlow::cancel(&kg), CancelOffer::Ask(_)));
    kg.at_lock();
    assert!(!kg.holds().any());
    assert!(!kg.making().made() && kg.making().progress().0 == 0);
    assert!(kg.making().pass().is_empty());
    assert!(kg.making().indices().is_none());
    assert!(matches!(StepFlow::cancel(&kg), CancelOffer::Now));
}

/// Invariant: Cancelling wipes the entries and ends with Cancelled; leaving the screen keeps the flow, its entries and its place in progress until a lock; the flow ended by the person drops it unless the session's answer to the key is awaited.
/// Regression: Leaving New key lost the rolls, so a flow resumed began again, or an ended flow kept them.
/// Owner: app
#[test]
fn cancel_drops_and_leaving_keeps_what_was_entered() {
    let v = view();
    let mut kg = entered(false);
    assert!(StepFlow::begun(&kg));
    assert_eq!(StepFlow::cancelled(&mut kg), Ending::Cancelled);
    assert!(!kg.making().made());
    let mut left = entered(false);
    let _ = faraday_app_test::left(&mut left, &v.ctx());
    assert!(
        left.making().made() && StepFlow::begun(&left),
        "kept while the page is left"
    );
    let _ = faraday_app_test::discarded(&mut left);
    assert!(!left.making().made() && !StepFlow::begun(&left));
    let mut waiting = entered(false);
    let _ = StepFlow::own(&mut waiting, Own::from(Press::Lock), &v.ctx());
    let _ = faraday_app_test::discarded(&mut waiting);
    assert!(waiting.making().made() && waiting.adding());
}

/// Invariant: A refusal of the session that is not about the key's own words is worded: the session moving to another network shows its own line, none is an empty heading.
/// Regression: A refusal the card has no arm for is drawn as an empty line and nothing says why the key was not added.
/// Owner: app
#[test]
fn a_session_refusal_while_moving_is_worded() {
    let mut kg = entered(false);
    let v = view();
    let first = seen(StepFlow::own(&mut kg, Own::from(Press::Lock), &v.ctx()));
    let change = first.changes.into_iter().next().expect("AddKey");
    let msg = done(
        change,
        Answer::Session(Done::AddKey(Err(KeyRefusal::Moving))),
    );
    let _ = StepFlow::own(&mut kg, flows_own(msg), &v.ctx());
    let why = kg.failed.as_ref().expect("a reason is kept");
    assert!(!why.words(&faraday_strings::EN).is_empty());
    assert!(!kg.locked() && kg.at == Step::Key);
}

/// Invariant: When the session has no randomness for the quiz's order the flow stays on Words with the note, no quiz begins, and Next asks again.
/// Regression: The quiz begins in one fixed order when the session's seed is not ready.
/// Owner: app
#[test]
fn a_quiz_without_randomness_waits_on_words() {
    let v = view();
    let mut kg = entered(false);
    locked(&mut kg);
    let draw = seen(StepFlow::forward(&mut kg, &v.ctx()).expect("Words"));
    let msg = done(
        draw.changes.into_iter().next().expect("Draw"),
        Answer::Session(Done::Draw(Err(
            faraday_kernel::session::NoRandomness::System,
        ))),
    );
    let _ = StepFlow::own(&mut kg, flows_own(msg), &v.ctx());
    assert!(kg.making().quiz_stands().is_none());
    assert_eq!(kg.at, Step::Words);
    assert!(kg.making().note().is_some());
    let retry = seen(StepFlow::forward(&mut kg, &v.ctx()).expect("Words"));
    assert_eq!((kg.at, retry.changes.len()), (Step::Quiz, 1));
}

/// Invariant: When the quiz's seed fails after Back went to Words, the flow stays on Words and Quiz does not open with no quiz.
/// Regression: The failed seed arrives on Words, leaves Words answered, and the Quiz step opens with no quiz begun.
/// Owner: app
#[test]
fn a_failed_quiz_seed_after_back_keeps_quiz_shut() {
    let v = view();
    let mut kg = entered(false);
    locked(&mut kg);
    let draw = seen(StepFlow::forward(&mut kg, &v.ctx()).expect("Words"));
    assert_eq!(StepFlow::back(&mut kg), Back::Stepped);
    let msg = done(
        draw.changes.into_iter().next().expect("Draw"),
        Answer::Session(Done::Draw(Err(
            faraday_kernel::session::NoRandomness::System,
        ))),
    );
    let _ = StepFlow::own(&mut kg, flows_own(msg), &v.ctx());
    assert_eq!(kg.at, Step::Words);
    assert!(!StepFlow::open(&mut kg, Step::Quiz));
    let retry = seen(StepFlow::forward(&mut kg, &v.ctx()).expect("Words"));
    assert_eq!((kg.at, retry.changes.len()), (Step::Quiz, 1));
}

/// Invariant: A stick arriving empties the passphrase pair typed on the Key card.
/// Regression: A passphrase typed before a stick was put in is kept and added with the key.
/// Owner: app
#[test]
fn a_stick_arriving_empties_the_passphrase() {
    let mut kg = entered(true);
    let v = view();
    let _ = StepFlow::own(
        &mut kg,
        Own::Making(MakingMsg::Pass(PassMsg::Key(Key::Char('p'), By::Screen))),
        &v.ctx(),
    );
    assert!(!kg.making().pass().is_empty());
    let stick = view().with_sticks(vec![faraday_port::storage::StickInfo {
        id: faraday_port::storage::StickId(faraday_text::Text::of("s")),
        label: faraday_text::Text::of("s"),
        boot: false,
        serial: None,
        files: Vec::new(),
        vaults: Vec::new(),
        make: Default::default(),
    }]);
    faraday_kernel::AtLock::stick_arrived(&mut kg);
    let _ = StepFlow::notice(
        &mut kg,
        &Notice::Facts(faraday_kernel::FactsChanged::Sticks),
        &stick.ctx(),
    );
    assert!(kg.making().pass().is_empty());
}

/// A flow on its Entries step with dice rolled as `way` names, nothing rolled yet.
fn at_the_dice(way: Way) -> KeyGen {
    let mut kg = KeyGen::new(false);
    let _ = press(&mut kg, Press::Start(place(Start::Make(Form::Words))));
    let _ = making(&mut kg, Making::Words(12));
    let _ = making(&mut kg, Making::Way(way.index()));
    assert_eq!(kg.at, Step::Enter);
    kg
}

/// Invariant: A digit typed on the Entries step leaves the flow as the same press tapped does (a roll, or a die's flip where the dice are read as flips), a digit that is no face of a die changes nothing, and Backspace takes the last entry back as Undo does.
/// Regression: A typed digit reached a path of its own or none, so the device took a roll the tapped pad does not send or none the person typed.
/// Owner: app
#[test]
fn typed_dice_leave_the_flow_as_tapped_dice_do() {
    let v = view();
    for way in [
        Way::DiceHashed,
        Way::DiceSixAsZero,
        Way::DiceWords,
        Way::DiceFlips,
    ] {
        let mut typed = at_the_dice(way);
        let mut tapped = at_the_dice(way);
        let pad = |c: char| {
            let n = c as u8 - b'0';
            if way == Way::DiceFlips {
                Making::DieFlip(n)
            } else {
                Making::Roll(n)
            }
        };
        for c in ['3', '5', '6', '1', '4'] {
            let _ = StepFlow::own(&mut typed, Own::Key(Key::Char(c)), &v.ctx());
            let _ = making(&mut tapped, pad(c));
            assert_eq!(typed.making.progress(), tapped.making.progress());
            assert_eq!(typed.making.note(), tapped.making.note());
        }
        let taken = typed.making.progress();
        assert!(taken.0 > 0, "rolls were taken");
        // No pad has a 0, 7, 8 or 9: typed, each changes the entries not at all.
        for c in ['0', '7', '8', '9'] {
            let _ = StepFlow::own(&mut typed, Own::Key(Key::Char(c)), &v.ctx());
            assert_eq!(typed.making.progress(), taken);
        }
        let _ = StepFlow::own(&mut typed, Own::Key(Key::Backspace), &v.ctx());
        let _ = making(&mut tapped, Making::Undo);
        assert_eq!(typed.making.progress(), tapped.making.progress());
        assert_eq!(typed.making.note(), tapped.making.note());
        // A letter and Enter are not the entries'.
        let before = typed.making.progress();
        let _ = StepFlow::own(&mut typed, Own::Key(Key::Char('x')), &v.ctx());
        let _ = StepFlow::own(&mut typed, Own::Key(Key::Enter), &v.ctx());
        assert_eq!(typed.making.progress(), before);
    }
}

/// Invariant: Enter is the flow's Forward, so it changes nothing on a step that must refuse to go on: Length, Entries not complete, Key, where Enter is the Lock in press (refused with the self-test not passed, in Practice and with a stick in, sent once, and not sent again or moved on while the session's answer is awaited), and Quiz unanswered.
/// Regression: Enter typed on New key skipped a count, an entry still to come, Lock in's gate or the backup quiz.
/// Owner: app
#[test]
fn enter_changes_nothing_where_the_step_must_refuse_to_go_on() {
    let v = view();
    // Length: only a press on a count moves on.
    let mut kg = KeyGen::new(false);
    let _ = press(&mut kg, Press::Start(place(Start::Make(Form::Words))));
    let _ = making(&mut kg, Making::Words(12));
    assert!(StepFlow::open(&mut kg, Step::Length));
    assert!(StepFlow::forward(&mut kg, &v.ctx()).is_ok());
    assert_eq!(kg.at, Step::Length);
    // Entries short of what the key needs.
    let mut kg = at_the_dice(Way::DiceHashed);
    let _ = making(&mut kg, Making::Roll(3));
    assert!(StepFlow::forward(&mut kg, &v.ctx()).is_err());
    assert_eq!(kg.at, Step::Enter);
    // Key: the passphrase pair differs.
    let mut kg = entered(true);
    let _ = StepFlow::own(
        &mut kg,
        Own::Making(MakingMsg::Pass(PassMsg::Key(Key::Char('a'), By::Screen))),
        &v.ctx(),
    );
    assert!(matches!(
        StepFlow::forward(&mut kg, &v.ctx()),
        Err(Refusal::Lock(LockRefusal::PassphrasesDiffer))
    ));
    assert_eq!((kg.at, kg.adding), (Step::Key, false));
    // Quiz: not answered or skipped.
    let mut kg = entered(false);
    kg.at = Step::Quiz;
    assert!(matches!(
        StepFlow::forward(&mut kg, &v.ctx()),
        Err(Refusal::QuizOpen)
    ));
    assert_eq!(kg.at, Step::Quiz);
    // Key, Enter as the Lock in press: each refusal sends nothing and stays on Key.
    let stick = view().with_sticks(vec![faraday_port::storage::StickInfo {
        id: faraday_port::storage::StickId(faraday_text::Text::of("s")),
        label: faraday_text::Text::of("s"),
        boot: false,
        serial: None,
        files: Vec::new(),
        vaults: Vec::new(),
        make: Default::default(),
    }]);
    let refusals = [
        (TestView::device(), LockRefusal::SelfTest),
        (
            TestView::demo().with_selftest_passed(),
            LockRefusal::Practice,
        ),
        (stick, LockRefusal::Stick),
    ];
    for (view, why) in refusals {
        let mut kg = entered(false);
        assert_eq!(kg.at, Step::Key);
        assert!(matches!(
            StepFlow::forward(&mut kg, &view.ctx()),
            Err(Refusal::Lock(w)) if w == why
        ));
        assert_eq!((kg.at, kg.adding()), (Step::Key, false));
    }
    // Sent once; Enter again while the answer is awaited sends nothing and stays on Key.
    let mut kg = entered(false);
    let first = seen(StepFlow::forward(&mut kg, &v.ctx()).expect("Lock in"));
    assert_eq!((first.changes.len(), kg.at), (1, Step::Key));
    let again = seen(StepFlow::forward(&mut kg, &v.ctx()).expect("waiting"));
    assert_eq!((again.changes.len(), kg.at), (0, Step::Key));
    // Only the session's answer moves the flow on.
    let change = first.changes.into_iter().next().expect("AddKey");
    let msg = done(change, Answer::Session(Done::AddKey(Ok(KeyId::minted(1)))));
    let _ = StepFlow::own(&mut kg, flows_own(msg), &v.ctx());
    assert_eq!(kg.at, Step::Words);
}

/// Types `keys` into `typed` and sends `taps` to `tapped`, which are what each key is taken as,
/// then asks for the entries' state of both.
fn same_entries(way: Way, keys: &[Key], taps: &[Making]) {
    let v = view();
    let mut typed = at_the_dice(way);
    let mut tapped = at_the_dice(way);
    for key in keys {
        let _ = StepFlow::own(&mut typed, Own::Key(*key), &v.ctx());
    }
    for tap in taps {
        let _ = making(&mut tapped, tap.clone());
    }
    assert_eq!(typed.making.progress(), tapped.making.progress());
    assert_eq!(typed.making.note(), tapped.making.note());
    assert_eq!(typed.making.rank(), tapped.making.rank());
    assert!(typed.making.progress().0 > 0, "entries were taken");
}

/// Invariant: A flip, a card or a hex digit typed on the Entries step leaves the flow as the same entry tapped does, by the keys `main`'s typing box took (H, T, 1 and 0 for coins and for dice read as flips, a rank then a suit letter for cards, a hex digit), a refused card refused as tapped, and a key the source does not take changes nothing.
/// Regression: A typed coin, card or hex entry reached nothing, or a path of its own that took a key the tapped pad refuses.
/// Owner: app
#[test]
fn typed_coins_cards_and_hex_leave_the_flow_as_tapped_ones_do() {
    use Key::Char as C;
    same_entries(
        Way::Coins,
        &[
            C('h'),
            C('0'),
            C('T'),
            C('1'),
            C('H'),
            C('t'),
            C('x'),
            C('4'),
        ],
        &[
            Making::Flip(true),
            Making::Flip(false),
            Making::Flip(false),
            Making::Flip(true),
            Making::Flip(true),
            Making::Flip(false),
        ],
    );
    same_entries(
        Way::DiceFlips,
        &[C('4'), C('h'), C('t'), C('1'), C('7'), C('x')],
        &[
            Making::DieFlip(4),
            Making::Flip(true),
            Making::Flip(false),
            Making::DieFlip(1),
            Making::DieFlip(7),
        ],
    );
    same_entries(
        Way::Hex,
        &[C('a'), C('F'), C('3'), C('g'), C('z')],
        &[Making::Hex('a'), Making::Hex('F'), Making::Hex('3')],
    );
    // A rank waits for its suit, a repeated card is refused with the note a tapped one gets, and
    // a letter that is neither a rank nor a suit is not the entries'.
    same_entries(
        Way::Cards,
        &[
            C('a'),
            C('s'),
            C('k'),
            C('h'),
            C('t'),
            C('x'),
            C('a'),
            C('S'),
        ],
        &[
            Making::Rank(0),
            Making::Suit(0),
            Making::Rank(12),
            Making::Suit(1),
            Making::Rank(9),
            Making::Rank(0),
            Making::Suit(0),
        ],
    );
}

/// Invariant: A key made from coins typed is the key the same coins tapped make.
/// Regression: Typed flips fill the entries differently from tapped ones, so the words they make differ.
/// Owner: app
#[test]
fn typed_coins_make_the_words_tapped_coins_make() {
    let v = view();
    let mut typed = at_the_dice(Way::Coins);
    let mut tapped = at_the_dice(Way::Coins);
    for n in 0..128 {
        let heads = n % 3 == 0;
        let key = Key::Char(if n % 2 == 0 {
            if heads { 'h' } else { 't' }
        } else if heads {
            '1'
        } else {
            '0'
        });
        let _ = StepFlow::own(&mut typed, Own::Key(key), &v.ctx());
        let _ = making(&mut tapped, Making::Flip(heads));
    }
    assert!(StepFlow::forward(&mut typed, &v.ctx()).is_ok());
    assert!(StepFlow::forward(&mut tapped, &v.ctx()).is_ok());
    assert_eq!((typed.at, tapped.at), (Step::Key, Step::Key));
    for i in 0..12 {
        assert!(typed.making.word(i, free()).is_some());
        assert_eq!(typed.making.word(i, free()), tapped.making.word(i, free()));
    }
}

/// Invariant: Choosing an option on Source moves on to Entries by itself, the one already chosen too, and a place that is no option moves nothing.
/// Regression: A way pressed on Source stays on Source, so on a touch screen the Entries step is reached only by Enter.
/// Owner: app
#[test]
fn choosing_a_way_on_source_moves_on_to_the_entries() {
    let mut kg = KeyGen::new(false);
    let _ = press(&mut kg, Press::Start(place(Start::Make(Form::Words))));
    let _ = making(&mut kg, Making::Words(12));
    assert_eq!(kg.at, Step::Source);
    let _ = making(&mut kg, Making::Way(200));
    assert_eq!(kg.at, Step::Source);
    let _ = making(&mut kg, Making::Way(Way::Hex.index()));
    assert_eq!((kg.at, kg.making().way()), (Step::Enter, Way::Hex));
    assert!(StepFlow::answer(&kg, Step::Source).is_some());
    assert!(StepFlow::open(&mut kg, Step::Source));
    let _ = making(&mut kg, Making::Way(Way::Hex.index()));
    assert_eq!(kg.at, Step::Enter);
}

/// Fills the entries of `way` by `entry` (a key and the press it is taken as) typed in one flow and
/// tapped in another, makes the words in both and compares the 12 words.
fn same_words(way: Way, entry: impl Fn(usize) -> (Key, Making)) {
    let v = view();
    let mut typed = at_the_dice(way);
    let mut tapped = at_the_dice(way);
    let mut i = 0;
    while typed.making.progress().0 < typed.making.progress().1 {
        let (key, tap) = entry(i);
        let _ = StepFlow::own(&mut typed, Own::Key(key), &v.ctx());
        let _ = making(&mut tapped, tap);
        i += 1;
        assert!(i < 400, "the entries fill");
    }
    assert!(StepFlow::forward(&mut typed, &v.ctx()).is_ok());
    assert!(StepFlow::forward(&mut tapped, &v.ctx()).is_ok());
    for w in 0..12 {
        assert!(typed.making.word(w, free()).is_some());
        assert_eq!(typed.making.word(w, free()), tapped.making.word(w, free()));
    }
}

/// Invariant: A key made from hex digits, cards or dice read as flips, typed, has the words the same entries tapped make, so no typed key is taken as another entry than its pad's.
/// Regression: A typed suit, a heads or tails or a hex digit was taken as a different entry from the one its pad sends, and the key made was not the one the person entered.
/// Owner: app
#[test]
fn typed_entries_make_the_words_tapped_entries_make() {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    same_words(Way::Hex, |i| {
        let d = (i * 7 + i / 3) % 16;
        (Key::Char(HEX[d] as char), Making::Hex(HEX[d] as char))
    });
    same_words(Way::Cards, |j| {
        // Every card once, in an order that uses every suit; a rank then its suit.
        let c = (j / 2 * 7) % 52;
        if j % 2 == 0 {
            let r = c % 13;
            (Key::Char(faraday_entropy::RANKS[r]), Making::Rank(r as u8))
        } else {
            let s = c / 13;
            (Key::Char(['S', 'H', 'D', 'C'][s]), Making::Suit(s as u8))
        }
    });
    same_words(Way::DiceFlips, |i| match i % 3 {
        0 => (Key::Char('h'), Making::Flip(true)),
        1 => (Key::Char('t'), Making::Flip(false)),
        _ => {
            let face = (i % 6) as u8 + 1;
            (Key::Char((b'0' + face) as char), Making::DieFlip(face))
        }
    });
}

/// What the container's Continue offers on the step: its label and whether it is live; none where
/// the step has no Continue.
fn next_buttons(kg: &KeyGen) -> Vec<(String, bool)> {
    use faraday_organisms::Offered;
    view().showing(|view, show| {
        faraday_present::onward_button(kg, view, show)
            .map(|b| {
                (
                    b.label.as_str().to_owned(),
                    matches!(b.offered, Offered::Yes(_)),
                )
            })
            .into_iter()
            .collect()
    })
}

/// Invariant: Entries draws no foot button until the last entry is in, then Make the words; Words draws I wrote them down; Quiz draws Continue to answer the word (refused until one is picked) and Done only once every word is answered or the quiz skipped.
/// Regression: A card drew no Next, so a touch screen could not move on from Entries, Words or Quiz, or Done was offered with the quiz still open.
/// Owner: app
#[test]
fn each_step_draws_the_next_main_drew() {
    let v = view();
    let kg = at_the_dice(Way::DiceHashed);
    assert!(
        next_buttons(&kg).is_empty(),
        "no foot button before the last entry"
    );
    let mut kg = entered(false);
    assert_eq!(kg.at, Step::Key);
    locked(&mut kg);
    assert_eq!(kg.at, Step::Words);
    assert_eq!(next_buttons(&kg), [("I wrote them down".to_owned(), true)]);
    let draw = seen(StepFlow::forward(&mut kg, &v.ctx()).expect("Words"));
    let msg = done(
        draw.changes.into_iter().next().expect("Draw"),
        Answer::Session(Done::Draw(Ok(Bytes::new(vec![9; 32])))),
    );
    let _ = StepFlow::own(&mut kg, flows_own(msg), &v.ctx());
    assert_eq!(kg.at, Step::Quiz);
    // The container's one button answers the word asked: refused until a word is picked.
    let answer = [("Continue".to_owned(), false)];
    assert_eq!(next_buttons(&kg), answer);
    let _ = making(&mut kg, Making::Skip);
    assert_eq!(next_buttons(&kg), answer);
    let _ = making(&mut kg, Making::Skip);
    assert_eq!(next_buttons(&kg), [("Continue".to_owned(), true)]);
}

/// Invariant: On Entries the strip's info button sends the Guide out at "How dice make your words" (`keygen.dice`) for dice and coins, the same section the bar's ? opens there, and each other step names its own section.
/// Regression: The info button opens nothing, or the ? on the dice step opens New key's page from its top.
/// Owner: app
#[test]
fn the_dice_step_opens_the_guide_at_how_dice_make_your_words() {
    for (way, key) in [
        (Way::DiceWords, "keygen.dice"),
        (Way::Coins, "keygen.dice"),
        (Way::Hex, "keygen.enter"),
    ] {
        let mut kg = KeyGen::new(false);
        let _ = press(&mut kg, Press::Start(place(Start::Make(Form::Words))));
        assert_eq!(StepFlow::guide_part(&kg, kg.at), Some("keygen.length"));
        let _ = making(&mut kg, Making::Words(12));
        let _ = making(&mut kg, Making::Way(way.index()));
        assert_eq!(kg.at, Step::Enter);
        assert_eq!(StepFlow::guide_part(&kg, kg.at), Some(key), "{way:?}");
        let fx = making(&mut kg, Making::Guide);
        assert!(
            fx.outs
                .iter()
                .any(|o| matches!(o, Out::Guide(k) if *k == key)),
            "{way:?}"
        );
    }
}

/// Invariant: Showing the made words works nothing out: the press that asks the device check, its answer and a note of the time count no costly work, the words having been made before the press.
/// Regression: The words were made or worked on again for the answer or for each message while they showed, a costly call on the path of a press that shows a secret.
/// Owner: app
#[test]
fn showing_the_words_works_nothing_out() {
    let mut kg = KeyGen::new(false);
    enter_by_device(&mut kg);
    faraday_app_test::forget_counts();
    let gate = show_asked(&mut kg);
    answer(&mut kg, gate);
    assert!(!masked(&kg), "the words show");
    let _ = StepFlow::notice(
        &mut kg,
        &faraday_kernel::Notice::Facts(faraday_kernel::FactsChanged::Time),
        &view().ctx(),
    );
    assert!(!masked(&kg), "the words still show");
    assert_eq!(faraday_app_test::counted(), [], "nothing worked out");
}

/// Invariant: A mix that takes this device's generator keeps its words behind Show words, the generator's part of them not being made from entries on the screen: they are not shown at once, and Show asks the device check.
/// Regression: Every mix's words showed at once, though one made with the generator is not made from the rolls on the screen alone.
/// Owner: app
#[test]
fn a_mix_that_takes_the_generator_keeps_its_words_behind_the_eye() {
    let mut kg = KeyGen::new(false);
    let _ = press(&mut kg, Press::Start(place(Start::Make(Form::Words))));
    let _ = making(&mut kg, Making::Words(12));
    let _ = making(&mut kg, Making::Way(Way::Mix.index()));
    // Coins and the generator.
    let _ = making(&mut kg, Making::Member(1));
    let _ = making(&mut kg, Making::Member(3));
    let _ = StepFlow::forward(&mut kg, &view().ctx());
    for _ in 0..128 {
        let _ = making(&mut kg, Making::Flip(false));
    }
    let _ = StepFlow::forward(&mut kg, &view().ctx());
    let _ = making(&mut kg, Making::Draw);
    let drawn = MakingMsg::Drawn(Ok(Bytes::new(vec![9; 32])));
    let _ = StepFlow::own(&mut kg, Own::Making(drawn), &view().ctx());
    let _ = StepFlow::forward(&mut kg, &view().ctx());
    assert_eq!(kg.at, Step::Key);
    assert!(kg.making().made());
    assert!(!kg.words_shown(), "behind the eye");
    let gate = show_asked(&mut kg);
    answer(&mut kg, gate);
    assert!(kg.words_shown(), "shown once the device check answers");
}

/// Invariant: The words of a key made from entries on the screen (coins here) are shown at once on Key with no Show words to press, and a Show press asks the device check nothing; only the generator's words wait behind the eye.
/// Regression: New key's Key and Words steps held every key's words behind Show words though the rolls they come from were on the screen.
/// Owner: app
#[test]
fn the_words_made_from_entries_show_with_no_eye() {
    let mut kg = entered(false);
    assert!(kg.words_shown(), "shown at once");
    let tv = view();
    let words: Vec<_> = (0..12).filter_map(|i| kg.word(i, &tv.ctx().view)).collect();
    assert_eq!(words.len(), 12, "every word is lent to the drawing");
    let show = seen(StepFlow::own(
        &mut kg,
        Own::Press(Press::Making(Making::Show)),
        &view().ctx(),
    ));
    assert!(show.outs.is_empty(), "Show asks the device check nothing");
    assert!(kg.words_shown());
}

/// Invariant: New key's typed rolls and its hexadecimal pad, which are the seed, each carry the caution against a real one once on an online product, and not on the device.
/// Regression: The line was drawn under no field that takes a secret (main 24a4901f7).
/// Owner: app
#[test]
fn what_is_entered_for_a_key_cautions_on_an_online_product_alone() {
    use faraday_organisms::content::Block;
    let cautions = |kg: &KeyGen, view: &TestView| {
        view.showing(|view, show| {
            faraday_present::ShowFlow::card(kg, view, show)
                .0
                .iter()
                .filter(|b| matches!(b, Block::Caution(c) if c.text.as_str() == EN.never_real_seed))
                .count()
        })
    };
    for (way, typing) in [(Way::DiceHashed, true), (Way::Hex, false)] {
        let mut kg = at_the_dice(way);
        let _ = making(&mut kg, Making::Typing(typing));
        assert_eq!(cautions(&kg, &TestView::demo()), 1, "{way:?}");
        assert_eq!(cautions(&kg, &view()), 0, "{way:?} on the device");
    }
}

/// Two samples of 12 words as Practice hands them out, the first by the fingerprint of the test's
/// key of `abandon` words, so a session that holds that key has the first loaded.
static HANDOUTS: PracticeSamples = PracticeSamples {
    handouts: &[
        Handout {
            name: "ocean",
            words: 12,
            plain: [0x73, 0xc5, 0xda, 0x0a],
            with_passphrase: [1, 1, 1, 1],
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

/// The words of the one key a Lock in adds.
fn words_added(fx: Seen) -> String {
    let change = fx.changes.into_iter().next().expect("AddKey");
    match changed(change).0 {
        AnyChange::Session(Change::AddKey(AddKey {
            key: KeyInput::Words(w),
            passphrase: None,
        })) => w.as_str().to_owned(),
        _ => panic!("the key is added by its words, with no passphrase"),
    }
}

/// Invariant: In Practice, Lock in and Enter on the Key card alike add the first sample of the length made that is not loaded, in place of the words made; with none left, before the self-test and with a stick in both are refused.
/// Regression: Enter asked the making's own gate, which refuses every key in Practice, so the button locked in and Enter was refused.
/// Owner: app
#[test]
fn practice_locks_in_the_next_sample_by_the_button_and_by_enter() {
    let practice = || TestView::demo().with_samples(&HANDOUTS);
    let by_button = |v: &TestView| {
        let mut kg = entered(false);
        let own = Own::from(Press::Lock);
        match StepFlow::refuses(&kg, &own, &v.ctx().view) {
            Some(why) => Err(why),
            None => Ok(words_added(seen(StepFlow::own(&mut kg, own, &v.ctx())))),
        }
    };
    let by_enter = |v: &TestView| {
        StepFlow::forward(&mut entered(false), &v.ctx()).map(|fx| words_added(seen(fx)))
    };
    let ocean = practice().with_selftest_passed();
    let river = practice()
        .with_key(faraday_testkit::TestSeed {
            name: "abandon",
            words: "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon \
                    abandon about",
        })
        .with_selftest_passed();
    for lock_in in [&by_button as &dyn Fn(&TestView) -> _, &by_enter] {
        assert_eq!(lock_in(&ocean).ok(), Some(["ocean"; 12].join(" ")));
        assert_eq!(lock_in(&river).ok(), Some(["river"; 12].join(" ")));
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
            assert!(matches!(lock_in(&view), Err(Refusal::Lock(w)) if w == why));
        }
    }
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

/// Invariant: Why the session refused a key is said of that key alone: once its words are gone the Key card of the next words says nothing of it.
/// Regression: The words of a key already loaded were cleared and others made, and the card still called them already loaded.
/// Owner: app
#[test]
fn a_refusal_goes_with_the_words_it_was_of() {
    let v = view();
    let failure = |kg: &KeyGen| v.showing(|view, show| ShowFlow::failure(kg, view, show).is_some());
    let mut kg = entered(false);
    let sent = press(&mut kg, Press::Lock).changes.into_iter().next();
    let fp = faraday_bip::keys::Fingerprint([1, 2, 3, 4]);
    let refused = Answer::Session(Done::AddKey(Err(KeyRefusal::Duplicate(fp))));
    let msg = done(sent.expect("AddKey"), refused);
    let _ = StepFlow::own(&mut kg, flows_own(msg), &v.ctx());
    assert!(failure(&kg));
    assert_eq!(StepFlow::back(&mut kg), Back::Stepped);
    let _ = making(&mut kg, Making::Clear);
    for _ in 0..128 {
        let _ = making(&mut kg, Making::Flip(true));
    }
    assert!(StepFlow::forward(&mut kg, &v.ctx()).is_ok());
    assert_eq!(kg.at, Step::Key);
    assert!(!failure(&kg));
}
