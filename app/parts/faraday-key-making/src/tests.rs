//! Making a key: the words the entries make, Lock in's gate, the quiz and what a lock leaves.

use faraday_app_test::{TestView, done, seen};
use faraday_kernel::session::{Done, KeyInput, NoRandomness};
use faraday_kernel::{AtLock, Done as Answer, Message};
use faraday_pass_field::{By, Msg as PassMsg, Press as PassPress};
use faraday_port::bytes::Bytes;
use faraday_port::event::Key;

use crate::{
    LockRefusal, Msg, Press, QuizState, State, Way, add_key, lock_refusal, quiz_seed, update,
};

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

fn press(state: &mut State, p: Press) {
    let view = view();
    let _ = seen(update(state, Msg::Press(p), &view.ctx()));
}

fn pass(state: &mut State, msg: PassMsg) {
    let view = view();
    let _ = seen(update(state, Msg::Pass(msg), &view.ctx()));
}

fn type_pass(state: &mut State, text: &str) {
    for c in text.chars() {
        pass(state, PassMsg::Key(Key::Char(c), By::Screen));
    }
}

/// 128 heads-or-tails entered as the person would: the zero key.
fn zero_key(asks_passphrase: bool) -> State {
    let mut s = State::new(asks_passphrase, faraday_pass_field::Where::NewKey);
    press(&mut s, Press::Way(Way::Coins.index()));
    for _ in 0..128 {
        press(&mut s, Press::Flip(false));
    }
    press(&mut s, Press::Finish);
    s
}

fn phrase(s: &State) -> String {
    s.phrase()
        .map(|p| p.as_str().to_owned())
        .unwrap_or_default()
}

/// Invariant: 128 coin flips of tails make the twelve words every wallet makes of sixteen zero bytes, and 32 typed hex digits of 7f make the published BIP-39 vector; the last word carries the checksum.
/// Regression: The entries are packed in the wrong order or the checksum is left off, so the words are not the key the person's other wallet makes of the same entries.
/// Owner: app
#[test]
fn entries_make_the_published_words() {
    let s = zero_key(false);
    assert!(s.made());
    assert_eq!(
        phrase(&s),
        "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about"
    );
    let mut s = State::new(false, faraday_pass_field::Where::NewKey);
    press(&mut s, Press::Way(Way::Hex.index()));
    for _ in 0..16 {
        press(&mut s, Press::Hex('7'));
        press(&mut s, Press::Hex('f'));
    }
    press(&mut s, Press::Finish);
    assert_eq!(
        phrase(&s),
        "legal winner thank year wave sausage worth useful legal winner thank yellow"
    );
}

/// Invariant: Done with entries still to come makes no words and says how many are in; a roll past the last needed is not taken.
/// Regression: Finish makes words from a short entry, which a key of fewer bits than its length.
/// Owner: app
#[test]
fn finish_waits_for_every_entry() {
    let mut s = State::new(false, faraday_pass_field::Where::NewKey);
    press(&mut s, Press::Way(Way::Coins.index()));
    for _ in 0..127 {
        press(&mut s, Press::Flip(true));
    }
    press(&mut s, Press::Finish);
    assert!(!s.made());
    assert_eq!(
        s.note(),
        Some(crate::Note::EntryCount {
            have: 127,
            need: 128
        })
    );
    press(&mut s, Press::Flip(true));
    press(&mut s, Press::Flip(true));
    assert_eq!(s.progress(), (128, 128));
}

/// Invariant: Choosing another option or another length forgets every entry and the words made.
/// Regression: Entries of one source stay behind a change of source and feed the next key.
/// Owner: app
#[test]
fn a_choice_forgets_what_was_entered() {
    let mut s = zero_key(false);
    press(&mut s, Press::Words(24));
    assert!(!s.made());
    assert_eq!((s.words(), s.progress().0), (24, 0));
    press(&mut s, Press::Way(Way::Coins.index()));
    press(&mut s, Press::Flip(true));
    press(&mut s, Press::Way(Way::Hex.index()));
    press(&mut s, Press::Way(Way::Coins.index()));
    assert_eq!(s.progress().0, 0);
}

/// Invariant: Lock in is refused until the words are made, while the self-test has not passed, while a stick is in the way, in Practice, while the passphrase pair differs and while a passphrase typed with hardware keys has not been shown once; with none of these it is allowed.
/// Regression: Lock in adds a key with a passphrase the person typed wrongly twice, or one they never saw.
/// Owner: app
#[test]
fn lock_in_is_refused_until_the_gate_is_met() {
    let ok = view();
    let mut s = State::new(true, faraday_pass_field::Where::NewKey);
    assert_eq!(lock_refusal(&s, &ok.ctx().view), Some(LockRefusal::NotMade));
    press(&mut s, Press::Way(Way::Coins.index()));
    for _ in 0..128 {
        press(&mut s, Press::Flip(true));
    }
    press(&mut s, Press::Finish);
    assert_eq!(lock_refusal(&s, &ok.ctx().view), None);
    // Before the self-test passes no key is accepted.
    let early = TestView::device();
    assert_eq!(
        lock_refusal(&s, &early.ctx().view),
        Some(LockRefusal::SelfTest)
    );
    // A stick in the way is named as the stick, not as the self-test.
    let stick = TestView::device().with_selftest_passed().with_sticks(vec![
        faraday_port::storage::StickInfo {
            id: faraday_port::storage::StickId(faraday_text::Text::of("s")),
            label: faraday_text::Text::of("s"),
            boot: false,
            serial: None,
            files: Vec::new(),
            vaults: Vec::new(),
            make: Default::default(),
        },
    ]);
    assert_eq!(
        lock_refusal(&s, &stick.ctx().view),
        Some(LockRefusal::Stick)
    );
    // Practice makes no key a person could take away.
    let practice = TestView::demo().with_selftest_passed();
    assert_eq!(
        lock_refusal(&s, &practice.ctx().view),
        Some(LockRefusal::Practice)
    );
    // The pair differs.
    type_pass(&mut s, "one");
    assert_eq!(
        lock_refusal(&s, &ok.ctx().view),
        Some(LockRefusal::PassphrasesDiffer)
    );
    pass(
        &mut s,
        PassMsg::Press(PassPress::Box(faraday_pass_field::Which::Again)),
    );
    type_pass(&mut s, "one");
    assert_eq!(lock_refusal(&s, &ok.ctx().view), None);
    // A hardware key waits for the eye.
    pass(&mut s, PassMsg::Clear);
    pass(&mut s, PassMsg::Key(Key::Char('x'), By::Hardware));
    pass(
        &mut s,
        PassMsg::Press(PassPress::Box(faraday_pass_field::Which::Again)),
    );
    pass(&mut s, PassMsg::Key(Key::Char('x'), By::Hardware));
    assert_eq!(
        lock_refusal(&s, &ok.ctx().view),
        Some(LockRefusal::EyeWaits)
    );
    pass(&mut s, PassMsg::Press(PassPress::Eye));
    assert_eq!(lock_refusal(&s, &ok.ctx().view), None);
    s.lock();
    assert_eq!(lock_refusal(&s, &ok.ctx().view), Some(LockRefusal::Locked));
}

/// Invariant: The change that adds the key carries the words made and, where the key asks one, the passphrase typed; a key made on its own carries none and takes no typing into the pair.
/// Regression: A passphrase typed on a key made on its own is added, so the key is not the one the backup of its words restores.
/// Owner: app
#[test]
fn the_key_added_carries_the_words_and_the_passphrase_asked() {
    let mut s = zero_key(true);
    type_pass(&mut s, "pw");
    pass(
        &mut s,
        PassMsg::Press(PassPress::Box(faraday_pass_field::Which::Again)),
    );
    type_pass(&mut s, "pw");
    let add = add_key(&s).expect("made");
    match add.key {
        KeyInput::Words(w) => assert_eq!(w.as_str(), phrase(&s)),
        _ => panic!("words"),
    }
    assert_eq!(add.passphrase.as_ref().map(|p| p.as_str()), Some("pw"));

    let mut own = zero_key(false);
    type_pass(&mut own, "pw");
    assert!(own.pass().is_empty());
    assert!(add_key(&own).expect("made").passphrase.is_none());
    assert!(add_key(&State::new(false, faraday_pass_field::Where::NewKey)).is_none());
}

/// Invariant: This device's generator is asked for bytes by a press only: a press sends one draw, a second press while it waits sends none, and bytes that arrive unasked are not taken.
/// Regression: The device source takes randomness without a press, which collects it passively.
/// Owner: app
#[test]
fn the_generator_is_asked_by_a_press_and_never_otherwise() {
    let v = view();
    let mut s = State::new(false, faraday_pass_field::Where::NewKey);
    press(&mut s, Press::Way(Way::Device.index()));
    let unasked = Msg::Drawn(Ok(Bytes::new(vec![9; 32])));
    let _ = seen(update(&mut s, unasked, &v.ctx()));
    assert_eq!(s.progress(), (0, 1));

    let first = seen(update(&mut s, Msg::Press(Press::Draw), &v.ctx()));
    assert_eq!(first.changes.len(), 1);
    let second = seen(update(&mut s, Msg::Press(Press::Draw), &v.ctx()));
    assert!(second.changes.is_empty());

    let change = first.changes.into_iter().next().expect("one");
    let msg = done(
        change,
        Answer::Session(Done::Draw(Ok(Bytes::new(vec![5; 32])))),
    );
    let _ = seen(update(&mut s, msg, &v.ctx()));
    assert_eq!(s.progress(), (1, 1));
    press(&mut s, Press::Finish);
    assert!(s.made());

    let mut none = State::new(false, faraday_pass_field::Where::NewKey);
    press(&mut none, Press::Way(Way::Device.index()));
    let ask = seen(update(&mut none, Msg::Press(Press::Draw), &v.ctx()));
    let change = ask.changes.into_iter().next().expect("one");
    let msg = done(
        change,
        Answer::Session(Done::Draw(Err(NoRandomness::System))),
    );
    let _ = seen(update(&mut none, msg, &v.ctx()));
    assert_eq!(none.progress(), (0, 1));
    assert_eq!(none.note(), Some(crate::Note::NoRandomness));
}

/// Invariant: The quiz asks every word once, accepts only the choice checked, waits for Ask again after a wrong answer, and a skip takes two presses.
/// Regression: A wrong tap counts as an answer, or one press skips the backup check.
/// Owner: app
#[test]
fn the_quiz_checks_every_word_and_skips_only_twice() {
    let v = view();
    let mut s = zero_key(false);
    let _ = seen(update(
        &mut s,
        Msg::QuizSeed(Ok(Bytes::new(vec![7; 32]))),
        &v.ctx(),
    ));
    let indices: Vec<u16> = s.indices().expect("made").to_vec();
    // A wrong choice waits for Ask again.
    let q = s.quiz(free()).expect("begun");
    let wrong = (q.correct_slot() + 1) % crate::CHOICES;
    press(&mut s, Press::Pick(wrong as u8));
    press(&mut s, Press::Answer);
    assert_eq!(s.quiz(free()).expect("q").state(), QuizState::Wrong);
    assert_eq!(s.quiz(free()).expect("q").progress(), (0, 12));
    press(&mut s, Press::Retry);
    assert_eq!(s.quiz(free()).expect("q").state(), QuizState::Asking);
    // An answer with nothing checked is no answer.
    press(&mut s, Press::Answer);
    assert_eq!(s.quiz(free()).expect("q").progress(), (0, 12));
    let mut seen_places = Vec::new();
    for _ in 0..12 {
        let q = s.quiz(free()).expect("q");
        let place = q.position();
        assert!(!seen_places.contains(&place));
        seen_places.push(place);
        assert_eq!(q.choices()[q.correct_slot()], indices[place]);
        let right = q.correct_slot() as u8;
        press(&mut s, Press::Pick(right));
        press(&mut s, Press::Answer);
    }
    assert_eq!(s.quiz(free()).expect("q").state(), QuizState::Passed);
    assert!(s.backed_up());

    let mut t = zero_key(false);
    let _ = seen(update(
        &mut t,
        Msg::QuizSeed(Ok(Bytes::new(vec![1; 32]))),
        &v.ctx(),
    ));
    assert!(!t.backed_up());
    press(&mut t, Press::Skip);
    assert!(t.skip_asked() && !t.skipped() && !t.backed_up());
    press(&mut t, Press::SkipNot);
    press(&mut t, Press::Skip);
    assert!(!t.skipped());
    press(&mut t, Press::Skip);
    assert!(t.skipped() && t.backed_up());
    let _ = seen(quiz_seed());
}

/// Invariant: After Lock in the words, the way and the count cannot be changed or cleared by a press, the passphrase typed is wiped and takes no typing, and Show still shows the words.
/// Regression: A press after Lock in changes or clears the words under the key already added, or a passphrase is typed into the pair after it was wiped.
/// Owner: app
#[test]
fn after_lock_in_the_words_stay_and_the_passphrase_takes_no_typing() {
    let mut s = zero_key(true);
    type_pass(&mut s, "pw");
    s.lock();
    assert!(s.pass().is_empty());
    let words = phrase(&s);
    press(&mut s, Press::Way(Way::Hex.index()));
    press(&mut s, Press::Words(24));
    press(&mut s, Press::Undo);
    press(&mut s, Press::Clear);
    assert_eq!(phrase(&s), words);
    assert_eq!((s.words(), s.way()), (12, Way::Coins));
    press(&mut s, Press::Show);
    assert!(s.shown());
    type_pass(&mut s, "late");
    assert!(s.pass().is_empty());
}

/// Invariant: A quiz seed the session could not give begins no quiz and says the randomness is not ready; a seed that comes begins it.
/// Regression: The quiz begins in one fixed order when the session has no randomness (the constant seed).
/// Owner: app
#[test]
fn a_quiz_seed_that_fails_begins_no_quiz() {
    let v = view();
    let mut s = zero_key(false);
    let _ = seen(update(
        &mut s,
        Msg::QuizSeed(Err(NoRandomness::System)),
        &v.ctx(),
    ));
    assert!(s.quiz(free()).is_none());
    assert_eq!(s.note(), Some(crate::Note::NoRandomness));
    let _ = seen(update(
        &mut s,
        Msg::QuizSeed(Ok(Bytes::new(vec![7; 32]))),
        &v.ctx(),
    ));
    assert!(s.quiz(free()).is_some() && s.note().is_none());
}

/// Invariant: A press that carries an entry prints its name and nothing it carries, and the messages that carry entries are withheld from the log.
/// Regression: A roll or a typed digit appears in a debug print or a replay log.
/// Owner: app
#[test]
fn an_entry_is_never_printed() {
    assert_eq!(format!("{:?}", Press::Roll(5)), "Roll");
    assert_eq!(format!("{:?}", Press::Hex('f')), "Hex");
    assert!(Msg::Press(Press::Roll(5)).public().is_none());
    assert!(Msg::Typed('3').public().is_none());
    assert!(Msg::QuizSeed(Err(NoRandomness::System)).public().is_none());
    assert_eq!(format!("{:?}", Msg::Typed('3')), "Typed { .. }");
}

/// Invariant: A lock wipes every secret the making holds: the entries of each source, the words made, the passphrase pair and the quiz; before it the making reports what is held, after it nothing.
/// Regression: A lock leaves the rolls, the words or the typed passphrase in the state the scope drops late.
/// Owner: app
#[test]
fn a_lock_leaves_nothing_held() {
    let v = view();
    let mut s = State::new(true, faraday_pass_field::Where::NewKey);
    for way in [Way::DiceHashed, Way::Coins, Way::Hex, Way::Cards] {
        press(&mut s, Press::Way(way.index()));
        match way {
            Way::DiceHashed => press(&mut s, Press::Roll(3)),
            Way::Coins => press(&mut s, Press::Flip(true)),
            Way::Hex => press(&mut s, Press::Hex('a')),
            _ => {
                press(&mut s, Press::Rank(3));
                press(&mut s, Press::Suit(1));
            }
        }
        assert!(s.holds().typed, "{way:?} entries are held");
        assert_eq!(s.progress().0, 1, "{way:?}");
        s.at_lock();
        assert_eq!(s.progress().0, 0, "{way:?}");
        assert!(!s.holds().any());
    }
    // The device's bytes, the words, the quiz and the passphrase.
    press(&mut s, Press::Way(Way::Device.index()));
    let asked = seen(update(&mut s, Msg::Press(Press::Draw), &v.ctx()));
    let change = asked.changes.into_iter().next().expect("one");
    let msg = done(
        change,
        Answer::Session(Done::Draw(Ok(Bytes::new(vec![2; 32])))),
    );
    let _ = seen(update(&mut s, msg, &v.ctx()));
    assert_eq!(s.progress(), (1, 1));
    press(&mut s, Press::Finish);
    let _ = seen(update(
        &mut s,
        Msg::QuizSeed(Ok(Bytes::new(vec![4; 32]))),
        &v.ctx(),
    ));
    press(&mut s, Press::Show);
    type_pass(&mut s, "secret");
    assert!(s.made() && s.shown() && s.quiz(free()).is_some() && !s.pass().is_empty());
    assert!(s.holds().typed);
    s.at_lock();
    assert!(!s.made() && !s.shown() && s.quiz(free()).is_none() && s.pass().is_empty());
    assert_eq!(s.progress(), (0, 1));
    assert!(!s.holds().any());
    assert!(s.phrase().is_none());
}

/// Invariant: Hiding takes the words off the screen and keeps what was typed.
/// Regression: The idle warning leaves the words on screen.
/// Owner: app
#[test]
fn hide_takes_the_words_off_the_screen() {
    let mut s = zero_key(false);
    press(&mut s, Press::Show);
    assert!(s.shown());
    s.hide();
    assert!(!s.shown() && s.made());
}
