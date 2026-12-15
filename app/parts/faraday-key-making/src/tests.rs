//! Making a key: the words the entries make, Lock in's gate, the quiz and what a lock leaves.

use faraday_app_test::{TestView, done, seen};
use faraday_kernel::session::{Done, KeyInput, NoRandomness};
use faraday_kernel::{AtLock, Done as Answer, Message};
use faraday_pass_field::{By, Msg as PassMsg, Press as PassPress};
use faraday_port::bytes::Bytes;
use faraday_port::event::Key;

use crate::{
    LockRefusal, Msg, Press, QuizState, State, Way, add_key, ask_order, lock_refusal, update,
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

/// The quiz's order asked for, and the session's answer to it.
fn order(state: &mut State, bytes: Result<Bytes, NoRandomness>) {
    let view = view();
    let asked = seen(ask_order(state));
    let change = asked.changes.into_iter().next().expect("the order's ask");
    let msg = done(change, Answer::Session(Done::Draw(bytes)));
    let _ = seen(update(state, msg, &view.ctx()));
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
    let mut s = zero_key(false);
    order(&mut s, Ok(Bytes::new(vec![7; 32])));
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
    order(&mut t, Ok(Bytes::new(vec![1; 32])));
    assert!(!t.backed_up());
    press(&mut t, Press::Skip);
    assert!(t.skip_asked() && !t.skipped() && !t.backed_up());
    press(&mut t, Press::SkipNot);
    press(&mut t, Press::Skip);
    assert!(!t.skipped());
    press(&mut t, Press::Skip);
    assert!(t.skipped() && t.backed_up());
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
    let mut s = zero_key(false);
    order(&mut s, Err(NoRandomness::System));
    assert!(s.quiz(free()).is_none());
    assert_eq!(s.note(), Some(crate::Note::NoRandomness));
    order(&mut s, Ok(Bytes::new(vec![7; 32])));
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
    order(&mut s, Ok(Bytes::new(vec![4; 32])));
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

/// Invariant: The split of a key made as shares takes its randomness from the fresh bytes asked for: their first two are the set's identifier, the rest the split's own in their order, so the shares are those the published split deals from the same bytes, and other bytes deal other shares.
/// Regression: The split was dealt from fixed bytes, or from none, so one share and a short search gave the secret away.
/// Owner: app
#[test]
fn the_split_takes_its_randomness_from_the_fresh_bytes() {
    use crate::shares::Sharing;

    let v = view();
    let cx = v.ctx();
    let secret = [0x21_u8; 32];
    let dealt = |random: &[u8]| {
        let mut s = Sharing::new();
        s.step_dealt(2);
        s.step_needed(1);
        s.set_secret(&secret);
        assert!(s.deal(cx.compute, random), "dealt");
        s.dealt()
            .iter()
            .map(|s| (s.identifier(), s.indices().to_vec()))
            .collect::<Vec<_>>()
    };
    let mut asks = Sharing::new();
    asks.step_dealt(2);
    asks.step_needed(1);
    asks.set_secret(&secret);
    let n = asks.random_len().expect("the entries are in");
    // No two bytes near each other are the same, so one taken twice or out of turn shows.
    let fresh: Vec<u8> = (0..n).map(|i| (i * 37 + 11) as u8).collect();
    let shares = dealt(&fresh);

    let id = u16::from_le_bytes([fresh[0], fresh[1]]) & 0x7fff;
    let mut rest = &fresh[2..];
    let mut want: Vec<faraday_bip::slip39::Share> = Vec::new();
    want.resize_with(5, Default::default);
    faraday_keys::words::slip39_split(
        cx.compute,
        &secret,
        id,
        3,
        5,
        &mut |out: &mut [u8]| {
            let (now, after) = rest.split_at(out.len());
            out.copy_from_slice(now);
            rest = after;
        },
        &mut want,
    )
    .expect("a split");
    assert!(rest.is_empty(), "no byte asked for is left over");
    assert_eq!(
        shares,
        want.iter()
            .map(|s| (id, s.indices().to_vec()))
            .collect::<Vec<_>>()
    );
    for place in [0, 2, n - 1] {
        let mut other = fresh.clone();
        other[place] ^= 1;
        assert_ne!(dealt(&other), shares, "byte {place} counts");
    }
    assert!(!asks.deal(cx.compute, &fresh[1..]), "one byte short");
    assert!(asks.dealt().is_empty(), "and nothing is dealt");
}

/// A key made as 3 of 5 shares of 33 words from hex digits, dealt, with the first share's quiz begun.
fn shares_dealt() -> State {
    let v = view();
    let mut s = State::new(false, faraday_pass_field::Where::NewKey);
    s.set_shares(true);
    for p in [
        Press::Words(33),
        Press::Dealt(1),
        Press::Dealt(1),
        Press::Needed(1),
        Press::Way(Way::Hex.index()),
    ] {
        press(&mut s, p);
    }
    for c in "0123456789abcdef".repeat(4).chars() {
        press(&mut s, Press::Hex(c));
    }
    assert!(matches!(
        s.finish_entry(&v.ctx().view),
        crate::Finished::Deal
    ));
    let asked = seen(crate::deal(&mut s)).changes;
    let change = asked.into_iter().next().expect("the split's bytes");
    let n = faraday_keys::slip39_random_len(
        32,
        1,
        &[faraday_bip::slip39::GroupSpec {
            threshold: 3,
            count: 5,
        }],
    );
    let msg = done(
        change,
        Answer::Session(Done::Draw(Ok(Bytes::new(
            (0..n).map(|i| i as u8).collect(),
        )))),
    );
    let _ = seen(update(&mut s, msg, &v.ctx()));
    order(&mut s, Ok(Bytes::new(vec![4; 32])));
    assert_eq!(s.share_at(), Some((0, 5)), "five shares are dealt");
    s
}

/// Invariant: A lock, and the flow's end once the key is added, leave nothing of a key made as shares: not its entries, its master secret, a share, or the quiz over one; the length and the split, which are no secret, stay at the end.
/// Regression: The secret and every share stayed in the app after the key was added, until Done or a lock.
/// Owner: app
#[test]
fn neither_a_lock_nor_the_end_leaves_a_share() {
    let ends: [fn(&mut State); 2] = [State::at_lock, State::finish];
    for end in ends {
        let mut s = shares_dealt();
        assert!(s.holds().typed && s.quiz(free()).is_some());
        assert!(s.secret().is_some() && s.share_fingerprint().is_some());
        end(&mut s);
        assert!(!s.made() && s.secret().is_none() && s.share_fingerprint().is_none());
        assert!(s.quiz(free()).is_none() && !s.split_waits());
        assert_eq!(s.progress().0, 0, "no entry");
        assert!(!s.holds().any());
    }
    let mut s = shares_dealt();
    s.finish();
    assert_eq!((s.split(), s.words()), (Some((3, 5)), 33));
}
