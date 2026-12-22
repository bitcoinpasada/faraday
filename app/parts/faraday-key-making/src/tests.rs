//! Making a key: the words the entries make and the working that shows them, a mix, a stick put in,
//! Lock in's gate, the quiz, a split into shares and what a lock leaves.

use faraday_app_test::{TestView, done, seen};
use faraday_kernel::session::{Done, KeyInput, NoRandomness};
use faraday_kernel::{AtLock, Done as Answer, Message};
use faraday_pass_field::{By, Msg as PassMsg, Press as PassPress};
use faraday_port::bytes::Bytes;
use faraday_port::event::Key;

use crate::{
    LockRefusal, Msg, Note, Press, QuizState, State, Way, add_key, ask_order, lock_refusal,
    press_of_key, update,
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

/// The view with a stick in.
fn stick_view() -> TestView {
    view().with_sticks(vec![a_stick()])
}

/// A making of `words` words by `way`, nothing entered.
fn begun(way: Way, words: u8) -> State {
    let mut s = State::new(false, faraday_pass_field::Where::NewKey);
    press(&mut s, Press::Words(words));
    press(&mut s, Press::Way(way.index()));
    s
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

/// The outside dice tools' words: 128 bits from rolls hashed as Coldcard and as Keystone read them and from
/// rolls that name words (`tools/vectors/entropy/dice.json`, the last word rolled only as far as the key
/// keeps it).
const DICE: [(Way, &str, [u8; 16]); 3] = [
    (
        Way::DiceHashed,
        "32461151351521144121541512665155412152342515356215",
        [
            0xb4, 0xb7, 0xbf, 0x15, 0x55, 0x11, 0xdf, 0xa1, 0x36, 0x88, 0xd9, 0x36, 0x85, 0xfe,
            0xa5, 0x0b,
        ],
    ),
    (
        Way::DiceSixAsZero,
        "32461151351521144121541512665155412152342515356215",
        [
            0x8b, 0xc1, 0x9a, 0x48, 0x8e, 0xa4, 0x1d, 0xa2, 0x54, 0xda, 0x5f, 0x35, 0xc0, 0x41,
            0xba, 0x3a,
        ],
    ),
    (
        Way::DiceWords,
        "1234112341223412334123441234152341263412314123421234132341243412354321",
        [
            0x1b, 0x0d, 0x8a, 0xc6, 0x63, 0x71, 0xb2, 0xd8, 0xec, 0x66, 0x36, 0x1b, 0x0d, 0x8e,
            0xc6, 0xf2,
        ],
    ),
];

/// Invariant: Dice rolled in Faraday make the words Coldcard's and Keystone's hashing and EntropyLab's word dice make of the same rolls, with a key's last word rolled only as far as its kept bits.
/// Regression: One way's rolls are read by another's procedure, or the last word asks a roll too few or one the key drops.
/// Owner: app
#[test]
fn dice_make_the_words_other_dice_tools_make() {
    for (way, rolls, entropy) in DICE {
        let mut s = begun(way, 12);
        for face in rolls.bytes() {
            assert!(!s.ready(), "{way:?} asks no roll it does not need");
            press(&mut s, Press::Roll(face - b'0'));
        }
        // One past the last is no part of the key.
        press(&mut s, Press::Roll(1));
        press(&mut s, Press::Finish);
        let made =
            faraday_keys::words::from_entropy(faraday_bip::bip39::Language::English, &entropy)
                .expect("the vector's words");
        assert_eq!(s.indices(), Some(made.indices()), "{way:?}");
    }
}

/// Invariant: The working shown for dice that name words, dice read as flips and coins is of the words that are made, at every length: each word's number and Words so far, the last word's kept bits with its checksum, and each entry's own face.
/// Regression: The working takes a roll's bits, the last word's dropped bit or its checksum's size otherwise than the key does, so a person checks by hand words that are not the key's.
/// Owner: app
#[test]
fn the_working_shown_is_of_the_words_made() {
    for way in [Way::DiceWords, Way::DiceFlips, Way::Coins] {
        for words in crate::COUNTS {
            let mut s = begun(way, words);
            let mut faces = String::new();
            // Entries that go through every face, at places a word's length does not divide.
            let mut at = usize::from(words);
            while !s.ready() {
                at = (at * 7 + 3) % 1009;
                let face = (at % 6) as u8 + 1;
                let before = s.progress().0;
                let shown = match way {
                    Way::Coins => {
                        press(&mut s, Press::Flip(face > 3));
                        if face > 3 { 'H' } else { 'T' }
                    }
                    _ => {
                        press(&mut s, Press::Roll(face));
                        char::from(b'0' + face)
                    }
                };
                if s.progress().0 > before {
                    faces.push(shown);
                } else {
                    assert_eq!(s.rerolled(), Some(face), "only a 5 or 6 is rolled again");
                }
            }
            let so_far = s.words_so_far();
            press(&mut s, Press::Finish);
            let made = s.indices().expect("made").to_vec();
            let working = s.working(free()).expect("worked by hand");
            let numbers: Vec<u16> = working.words.iter().filter_map(|w| w.index).collect();
            assert_eq!(numbers, made, "{way:?} {words}");
            let drawn: String = working
                .words
                .iter()
                .flat_map(|w| w.cells.iter().map(|c| c.face))
                .collect();
            assert_eq!(drawn, faces, "{way:?} {words}: each entry as it was made");
            let named: Vec<&str> = working.words.iter().filter_map(|w| w.word()).collect();
            assert_eq!(so_far, named[..named.len() - 1], "{way:?} {words}");
            // The last word: the bits kept, then the checksum.
            let last = working.words.last().expect("the last word");
            let kept: String = last.cells.iter().map(|c| c.bits).collect();
            let (bits, sum) = last.checksum.expect("its checksum");
            assert_eq!(kept.len() + bits, 11);
            let kept = u16::from_str_radix(&kept, 2).expect("bits");
            assert_eq!(
                Some(&(kept << bits | sum.expect("made"))),
                made.last(),
                "{way:?} {words}"
            );
        }
    }
}

/// Invariant: Words made stand only on the entries they came from: another option or another length forgets every entry, and Undo, Clear and Roll again take the words back with the entries they take.
/// Regression: Entries of one source stay behind a change of source and feed the next key, or the words stay on show while an entry under them is changed.
/// Owner: app
#[test]
fn the_words_go_with_the_entries_they_came_from() {
    let mut s = zero_key(false);
    press(&mut s, Press::Words(24));
    assert!(!s.made());
    assert_eq!((s.words(), s.progress().0), (24, 0));
    press(&mut s, Press::Way(Way::Coins.index()));
    press(&mut s, Press::Flip(true));
    press(&mut s, Press::Way(Way::Hex.index()));
    press(&mut s, Press::Way(Way::Coins.index()));
    assert_eq!(s.progress().0, 0);

    for (taking, left) in [(Press::Undo, 127), (Press::Clear, 0), (Press::Again, 0)] {
        let mut s = zero_key(false);
        order(&mut s, Ok(Bytes::new(vec![7; 32])));
        // The entries are closed while the words stand.
        press(&mut s, Press::Flip(true));
        press(&mut s, taking);
        assert!(!s.made() && s.quiz_stands().is_none());
        assert_eq!(s.progress().0, left);
        assert_eq!(s.words_so_far().len(), left / 11);
    }
    // The last flip taken back and thrown the other way makes another key.
    let mut s = zero_key(false);
    press(&mut s, Press::Undo);
    press(&mut s, Press::Flip(true));
    press(&mut s, Press::Finish);
    assert_ne!(phrase(&s), phrase(&zero_key(false)));
}

/// Invariant: A mix makes its words of every source it takes, each entered to its own full count in the card's order; its sources are fixed once an entry is in, and Undo after the words opens the last source again and keeps the ones before it.
/// Regression: A source is left out of the mix or taken twice, one is dropped after its entries are in, or Undo leaves a pad that can make no words.
/// Owner: app
#[test]
fn a_mix_is_made_of_every_source_it_takes() {
    let rolls = |s: &mut State| {
        while !s.ready() {
            press(s, Press::Roll(4));
        }
    };
    let mut s = begun(Way::Mix, 12);
    // Coins first, though dice are entered first: the card's order holds.
    press(&mut s, Press::Member(1));
    press(&mut s, Press::Finish);
    assert_eq!(s.mix_refusal(), Some(Note::MixNeedsTwo));
    press(&mut s, Press::Member(2));
    assert_eq!(s.mix_refusal(), Some(Note::MixNeedsDiceOrDevice));
    press(&mut s, Press::Member(2));
    press(&mut s, Press::Member(0));
    assert_eq!(
        (s.source(), s.mix_place()),
        (crate::Source::Dice, Some((1, 2)))
    );
    press(&mut s, Press::Roll(4));
    press(&mut s, Press::Member(3));
    assert_eq!(
        s.mix_place(),
        Some((1, 2)),
        "no source joins once one is begun"
    );
    rolls(&mut s);
    press(&mut s, Press::Finish);
    assert_eq!(
        (s.source(), s.mix_place(), s.made()),
        (crate::Source::Coins, Some((2, 2)), false)
    );
    for _ in 0..128 {
        press(&mut s, Press::Flip(true));
    }
    press(&mut s, Press::Finish);

    let mut dice = faraday_entropy::DiceRolls::new();
    let mut coins = faraday_entropy::CoinFlips::new();
    for _ in 0..50 {
        assert!(dice.push(4));
    }
    for _ in 0..128 {
        assert!(coins.push(true));
    }
    let mut mixed = faraday_entropy::Mixed::new();
    assert!(mixed.push(dice.commitment()) && mixed.push(coins.commitment()));
    let entropy = mixed
        .entropy(faraday_entropy::Strength::Bits128)
        .expect("two sources");
    let want = faraday_keys::words::from_entropy(
        faraday_bip::bip39::Language::English,
        entropy.as_bytes(),
    )
    .expect("words");
    assert_eq!(s.indices(), Some(want.indices()));

    press(&mut s, Press::Undo);
    assert_eq!(
        (s.made(), s.mix_place(), s.progress()),
        (false, Some((2, 2)), (0, 128))
    );
    for _ in 0..128 {
        press(&mut s, Press::Flip(true));
    }
    press(&mut s, Press::Finish);
    assert_eq!(s.indices(), Some(want.indices()));
}

/// Invariant: Every card typed as its rank and suit letters, in either case, is the card the pad's buttons draw, and a card drawn before is refused and said.
/// Regression: The letters of the suits or the rank's place are read in another order than the deck's, so the key is of other cards than those typed.
/// Owner: app
#[test]
fn a_card_typed_is_the_card_drawn() {
    let suits = ['S', 'H', 'D', 'C'].into_iter().zip(faraday_entropy::SUITS);
    for (letter, suit) in suits {
        for rank in faraday_entropy::RANKS {
            let mut s = begun(Way::Cards, 12);
            for c in [rank.to_ascii_lowercase(), letter.to_ascii_lowercase()] {
                let p = press_of_key(&s, Key::Char(c)).expect("a card's letter");
                press(&mut s, p);
            }
            assert_eq!(s.last_card(), Some((rank, suit)));
            for c in [rank, letter] {
                let p = press_of_key(&s, Key::Char(c)).expect("a card's letter");
                press(&mut s, p);
            }
            assert_eq!(s.progress().0, 1);
            assert_eq!(s.note(), Some(Note::CardAlreadyDrawn));
        }
    }
}

/// Invariant: With a stick in, no entry, typed character or generator's answer is taken and no words, list or quiz's choice opens; what was entered stands for when it is out, and the generator is asked again by a press.
/// Regression: One of the pad's presses, or the bytes asked for before the stick came, goes on making the key while the stick is in.
/// Owner: app
#[test]
fn a_stick_in_the_way_stops_the_making() {
    let stick = stick_view();
    let with_stick = |s: &mut State, m: Msg| seen(update(s, m, &stick.ctx()));
    let mut s = begun(Way::Coins, 12);
    press(&mut s, Press::Flip(true));
    for m in [
        Msg::Press(Press::Flip(true)),
        Msg::Press(Press::Undo),
        Msg::Press(Press::Way(Way::Hex.index())),
        Msg::Press(Press::List(Some(3))),
        Msg::Press(Press::WordsPage(true)),
        Msg::Typed('h'),
    ] {
        let _ = with_stick(&mut s, m);
    }
    assert_eq!((s.way(), s.progress().0), (Way::Coins, 1));
    assert!(s.listed(free()).is_none() && !s.words_page());

    let mut s = zero_key(false);
    order(&mut s, Ok(Bytes::new(vec![7; 32])));
    let _ = with_stick(&mut s, Msg::Press(Press::Show));
    let _ = with_stick(&mut s, Msg::Press(Press::Pick(1)));
    assert!(!s.shown());
    assert_eq!(s.quiz_stands(), Some((QuizState::Asking, false)));
    assert!(matches!(
        s.finish_entry(&stick.ctx().view),
        crate::Finished::Stick
    ));

    let mut s = begun(Way::Device, 12);
    assert!(
        with_stick(&mut s, Msg::Press(Press::Draw))
            .changes
            .is_empty()
    );
    let v = view();
    let asked = seen(update(&mut s, Msg::Press(Press::Draw), &v.ctx()));
    let change = asked.changes.into_iter().next().expect("one");
    let bytes = Done::Draw(Ok(Bytes::new(vec![5; 32])));
    let _ = with_stick(&mut s, done(change, Answer::Session(bytes)));
    assert_eq!(s.progress(), (0, 1));
    let again = seen(update(&mut s, Msg::Press(Press::Draw), &v.ctx()));
    assert_eq!(again.changes.len(), 1);
}

/// Invariant: Nothing of the key stays on show when a hide or a stick comes: the words and the list open at one of them close, and a stick closes Words so far's page and empties the passphrase too; the words made stay.
/// Regression: The idle warning or a stick put in leaves the words, or the list marked at one of them, on the screen.
/// Owner: app
#[test]
fn a_hide_or_a_stick_takes_the_key_off_the_screen() {
    let comes: [fn(&mut State); 2] = [State::hide, State::stick_arrived];
    for (n, come) in comes.into_iter().enumerate() {
        let mut s = zero_key(true);
        type_pass(&mut s, "pw");
        press(&mut s, Press::Show);
        press(&mut s, Press::WordsPage(true));
        press(&mut s, Press::List(Some(3)));
        assert!(s.shown() && s.listed(free()).is_some());
        come(&mut s);
        assert!(!s.shown() && s.listed(free()).is_none() && s.made());
        let stick = n == 1;
        assert_eq!((s.words_page(), s.pass().is_empty()), (!stick, stick));
    }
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
    let stick = stick_view();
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

/// Invariant: The quiz asks every word once, out of order and each among four different words, accepts only the choice checked, waits for Ask again after a wrong answer, and a skip takes two presses.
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
        let mut offered = q.choices().to_vec();
        offered.sort_unstable();
        offered.dedup();
        assert_eq!(offered.len(), crate::CHOICES, "four different words");
        let right = q.correct_slot() as u8;
        press(&mut s, Press::Pick(right));
        press(&mut s, Press::Answer);
    }
    assert_eq!(s.quiz(free()).expect("q").state(), QuizState::Passed);
    assert!(s.backed_up());
    assert!(!seen_places.is_sorted(), "the order is shuffled");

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

/// Invariant: A quiz seed the session could not give begins no quiz and says the randomness is not ready; a seed that comes begins it, and one nobody waits for begins no quiz again.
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
    let right = s.quiz(free()).expect("q").correct_slot() as u8;
    press(&mut s, Press::Pick(right));
    press(&mut s, Press::Answer);
    let unasked = Msg::QuizSeed(Ok(Bytes::new(vec![9; 32])));
    let _ = seen(update(&mut s, unasked, &view().ctx()));
    assert_eq!(s.quiz(free()).expect("q").progress(), (1, 12));
}

/// Invariant: A press that carries an entry prints its name and nothing it carries, and the messages that carry entries are withheld from the log.
/// Regression: A roll or a typed digit appears in a debug print or a replay log.
/// Owner: app
#[test]
fn an_entry_is_never_printed() {
    let carrying = [
        (Press::Roll(5), "Roll"),
        (Press::Flip(true), "Flip"),
        (Press::DieFlip(5), "DieFlip"),
        (Press::Rank(5), "Rank"),
        (Press::Suit(3), "Suit"),
        (Press::Hex('f'), "Hex"),
        (Press::List(Some(5)), "List"),
    ];
    for (p, name) in carrying {
        assert_eq!(format!("{p:?}"), name);
    }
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

/// A key of 3 of 5 shares of 33 words entered as hex digits, and the ask for its split's bytes.
fn shares_entered() -> (State, faraday_kernel::ChangeFor<Msg>) {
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
    let asked = seen(update(&mut s, Msg::Press(Press::Finish), &v.ctx())).changes;
    let change = asked.into_iter().next().expect("the split's bytes");
    (s, change)
}

/// Fresh bytes for the split of [`shares_entered`]: no two near each other are the same, so one taken
/// twice or out of turn shows.
fn split_bytes() -> Vec<u8> {
    let group = faraday_bip::slip39::GroupSpec {
        threshold: 3,
        count: 5,
    };
    let n = faraday_keys::slip39_random_len(32, 1, &[group]);
    (0..n).map(|i| (i * 37 + 11) as u8).collect()
}

/// [`shares_entered`] with `bytes` given to its split.
fn split_with(bytes: &[u8]) -> State {
    let (mut s, change) = shares_entered();
    let msg = done(
        change,
        Answer::Session(Done::Draw(Ok(Bytes::new(bytes.to_vec())))),
    );
    let _ = seen(update(&mut s, msg, &view().ctx()));
    s
}

/// The words of every share, turned to in order.
fn share_words(s: &mut State) -> Vec<Vec<&'static str>> {
    let of = s.share_at().expect("dealt").1;
    (0..of)
        .map(|_| {
            let words = (0..s.words()).filter_map(|n| s.word(n, free())).collect();
            press(s, Press::Share(1));
            words
        })
        .collect()
}

/// Invariant: The split of a key made as shares takes its randomness from the fresh bytes asked for: their first two are the set's identifier, the rest the split's own in their order, so the shares are those the published split deals from the same bytes, and other bytes deal other shares.
/// Regression: The split was dealt from fixed bytes, or from none, so one share and a short search gave the secret away.
/// Owner: app
#[test]
fn the_split_takes_its_randomness_from_the_fresh_bytes() {
    let v = view();
    let fresh = split_bytes();
    let shares = share_words(&mut split_with(&fresh));

    let secret: Vec<u8> = [0x01, 0x23, 0x45, 0x67, 0x89, 0xab, 0xcd, 0xef].repeat(4);
    let id = u16::from_le_bytes([fresh[0], fresh[1]]) & 0x7fff;
    let mut rest = &fresh[2..];
    let mut want: Vec<faraday_bip::slip39::Share> = Vec::new();
    want.resize_with(5, Default::default);
    faraday_keys::words::slip39_split(
        v.ctx().compute,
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
    let want: Vec<Vec<&str>> = want
        .iter()
        .map(|s| {
            s.indices()
                .iter()
                .map(|&i| faraday_bip::slip39::word(i))
                .collect()
        })
        .collect();
    assert_eq!(shares, want);
    for place in [0, 2, fresh.len() - 1] {
        let mut other = fresh.clone();
        other[place] ^= 1;
        let other = share_words(&mut split_with(&other));
        assert_ne!(other, shares, "byte {place} counts");
    }
}

/// Invariant: A split whose randomness came short or not at all deals no share and says so, and Continue asks for the bytes again, the entries kept.
/// Regression: The key is stuck with its secret in and no share, or its shares are dealt from too few fresh bytes.
/// Owner: app
#[test]
fn a_split_without_its_randomness_is_asked_for_again() {
    let v = view();
    let mut s = split_with(&split_bytes()[1..]);
    assert!(!s.made() && s.split_waits());
    assert_eq!(s.note(), Some(Note::NoRandomness));
    for bytes in [Err(NoRandomness::System), Ok(Bytes::new(split_bytes()))] {
        let again = seen(update(&mut s, Msg::Press(Press::Finish), &v.ctx()));
        let change = again.changes.into_iter().next().expect("asked again");
        let _ = seen(update(
            &mut s,
            done(change, Answer::Session(Done::Draw(bytes))),
            &v.ctx(),
        ));
    }
    assert_eq!(s.share_at(), Some((0, 5)));
}

/// Invariant: The shares needed never pass the shares dealt, by either step: dealing fewer takes the needed down with it.
/// Regression: Stepping the shares dealt down leaves 3 of 2, which no split can be made as.
/// Owner: app
#[test]
fn a_split_never_needs_more_shares_than_it_deals() {
    let mut s = State::new(false, faraday_pass_field::Where::NewKey);
    s.set_shares(true);
    for _ in 0..3 {
        press(&mut s, Press::Needed(1));
    }
    assert_eq!(s.split(), Some((3, 3)));
    press(&mut s, Press::Dealt(-1));
    assert_eq!(s.split(), Some((2, 2)));
}

/// A key made as 3 of 5 shares, dealt, with the first share's quiz begun.
fn shares_dealt() -> State {
    let mut s = split_with(&split_bytes());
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
