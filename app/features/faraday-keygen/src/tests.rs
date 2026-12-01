//! New key's flow: the walk from Start to the quiz, Lock in's gate, the session's answers and
//! what a lock leaves. The tests call the flow's own methods; the runner that drives them is the
//! kernel's.

use faraday_app_test::{TestView, done, seen};
use faraday_forms::Form;
use faraday_kernel::session::Done;
use faraday_kernel::{
    AtLock, Back, CancelOffer, Done as Answer, Ending, FlowMsg, KeyId, Notice, StepFlow,
};
use faraday_key_making::{LockRefusal, Msg as MakingMsg, Press as Making, Way};
use faraday_keys::Refusal as KeyRefusal;
use faraday_pass_field::{By, Msg as PassMsg};
use faraday_port::bytes::Bytes;
use faraday_port::event::Key;

use crate::{Answer as Choice, KeyGen, Out, Own, Press, Refusal, STARTS, Start, Step};

fn view() -> TestView {
    TestView::device().with_selftest_passed()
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
    let _ = press(&mut kg, Press::Start(place(Start::Make(Form::Words))));
    let _ = making(&mut kg, Making::Words(12));
    let _ = making(&mut kg, Making::Way(Way::Coins.index()));
    let v = view();
    let _ = StepFlow::forward(&mut kg, &v.ctx());
    assert_eq!(kg.at, Step::Enter);
    for _ in 0..128 {
        let _ = making(&mut kg, Making::Flip(false));
    }
    let _ = StepFlow::forward(&mut kg, &v.ctx());
    assert_eq!(kg.at, Step::Key);
    kg
}

fn locked(kg: &mut KeyGen) {
    let v = view();
    let fx = seen(StepFlow::forward(kg, &v.ctx()).expect("lock in is allowed"));
    let change = fx.changes.into_iter().next().expect("AddKey");
    let msg = done(change, Answer::Session(Done::AddKey(Ok(KeyId::minted(1)))));
    let _ = StepFlow::own(kg, flows_own(msg), &v.ctx());
}

/// Invariant: Next on Start is refused until a choice is made, only the ways of making words and codex32 shares are offered on a flow of its own, and a choice moves on by itself: words to Length, codex32 shares to the codex32 flow.
/// Regression: SLIP-39 making or a typed form is chosen on a flow that does not offer it, or Next on Start moves on with nothing chosen.
/// Owner: app
#[test]
fn start_offers_only_what_is_made_here_and_moves_on_with_a_choice() {
    let v = view();
    let mut kg = KeyGen::new(false);
    assert!(matches!(
        StepFlow::forward(&mut kg, &v.ctx()),
        Err(Refusal::NoStart)
    ));
    assert_eq!(kg.starts(), vec![STARTS[0], STARTS[1]]);
    for held in [
        Start::Make(Form::Slip39),
        Start::Type(Form::Words),
        Start::Scan,
    ] {
        let own = Own::from(Press::Start(place(held)));
        assert!(matches!(
            StepFlow::refuses(&kg, &own, &v.ctx().view),
            Some(Refusal::NotOffered)
        ));
        let before = kg.at;
        let _ = StepFlow::own(&mut kg, own, &v.ctx());
        assert_eq!((kg.at, kg.start), (before, None));
    }
    let outs = press(&mut kg, Press::Start(place(Start::Make(Form::Codex32)))).outs;
    assert!(matches!(outs.as_slice(), [Out::Codex32]));
    let _ = press(&mut kg, Press::Start(place(Start::Make(Form::Words))));
    assert_eq!(kg.at, Step::Length);
    assert!(matches!(
        StepFlow::answer(&kg, Step::Start),
        Some(Choice::Start(0))
    ));
}

/// Invariant: A press on a word count moves on, the chosen one again too; a different count made later clears the entries and what follows but keeps the Source answer; a count not on offer is no choice.
/// Regression: Changing the length leaves entries of the old length to make the words, or forgets the source.
/// Owner: app
#[test]
fn a_new_length_keeps_the_source_and_clears_the_rest() {
    let mut kg = entered(false);
    assert!(kg.making().made());
    assert!(StepFlow::open(&mut kg, Step::Length));
    let _ = making(&mut kg, Making::Words(13));
    assert_eq!((kg.at, kg.making().words()), (Step::Length, 12));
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

/// Invariant: Lock in is refused on the Key card while the self-test has not passed, while the passphrase pair differs and while a passphrase typed by hardware has not been shown once; with none of these it sends the key and its answer moves the flow to Words.
/// Regression: Lock in adds a key with a passphrase typed wrongly twice, or before the self-test.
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
        Some(Refusal::Lock(LockRefusal::MayNotLoad))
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

/// Invariant: After Lock in Back stops at Key and no step up to Key opens; the entries and options take no press; the words and the quiz do, and the quiz begins from the session's randomness once.
/// Regression: Back after Lock in reopens the entries and a roll changes the words of a key already added.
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
    let before = kg.making().progress();
    let _ = making(&mut kg, Making::Flip(true));
    assert_eq!(kg.making().progress(), before);
    let draw = seen(StepFlow::forward(&mut kg, &v.ctx()).expect("Words"));
    assert_eq!((kg.at, draw.changes.len()), (Step::Quiz, 1));
    let msg = done(
        draw.changes.into_iter().next().expect("Draw"),
        Answer::Session(Done::Draw(Ok(Bytes::new(vec![9; 32])))),
    );
    let _ = StepFlow::own(&mut kg, flows_own(msg), &v.ctx());
    assert!(kg.making().quiz().is_some());
    // The quiz is not done until every word is answered or skipped twice.
    assert!(matches!(
        StepFlow::forward(&mut kg, &v.ctx()),
        Err(Refusal::QuizOpen)
    ));
    let _ = making(&mut kg, Making::Skip);
    let _ = making(&mut kg, Making::Skip);
    let end = seen(StepFlow::forward(&mut kg, &v.ctx()).expect("done"));
    assert!(matches!(
        end.outs.as_slice(),
        [Out::Leave(Ending::Finished)]
    ));
    assert_eq!(StepFlow::back(&mut kg), Back::Stepped);
}

/// Invariant: Show on the words asks the device check first and shows them only when it answers for that gate, on the Key and Words steps; an answer unasked, or after the step moved, shows nothing.
/// Regression: The words show at the press, before the device check cleared it.
/// Owner: app
#[test]
fn the_words_show_only_after_the_device_check_clears_the_press() {
    let mut kg = entered(false);
    let asked = making(&mut kg, Making::Show);
    let gate = match asked.outs.as_slice() {
        [Out::Reveal(g)] => *g,
        _ => panic!("one reveal asked"),
    };
    assert!(!kg.making().shown());
    // Nothing asked: a stray answer shows nothing.
    let mut fresh = entered(false);
    let _ = StepFlow::own(&mut fresh, Own::Cleared(gate), &view().ctx());
    assert!(!fresh.making().shown());
    let _ = StepFlow::own(&mut kg, Own::Cleared(gate), &view().ctx());
    assert!(kg.making().shown());
    // Hiding is at once.
    let hid = making(&mut kg, Making::Show);
    assert!(hid.outs.is_empty() && !kg.making().shown());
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
    assert!(kg.making().phrase().is_none());
    assert!(matches!(StepFlow::cancel(&kg), CancelOffer::Now));
}

/// Invariant: Cancelling wipes the entries and ends with Cancelled; leaving the screen drops the flow unless the session's answer to the key is awaited, and what is left of a flow is not offered as in progress.
/// Regression: Leaving New key keeps the rolls in a state nothing shows.
/// Owner: app
#[test]
fn cancel_and_leaving_drop_what_was_entered() {
    let v = view();
    let mut kg = entered(false);
    assert!(StepFlow::begun(&kg));
    assert_eq!(StepFlow::cancelled(&mut kg), Ending::Cancelled);
    assert!(!kg.making().made());
    let mut left = entered(false);
    let _ = StepFlow::notice(&mut left, &Notice::Left, &v.ctx());
    assert!(!left.making().made() && !StepFlow::begun(&left));
    let mut waiting = entered(false);
    let _ = StepFlow::own(&mut waiting, Own::from(Press::Lock), &v.ctx());
    let _ = StepFlow::notice(&mut waiting, &Notice::Left, &v.ctx());
    assert!(waiting.making().made() && waiting.adding());
}
