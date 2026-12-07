//! Make codex32 shares and the correction of a typed string: BIP 93's published vector 2 made
//! and checked, the scheme and identifier rules, the dice, the locked flow, the strings typed
//! back, what a lock leaves and what the correction offers and takes.

use faraday_app_test::{TestView, seen};
use faraday_bip::codex32::{Codex32, Refusal as Decoded};
use faraday_kernel::shared::AnyChange;
use faraday_kernel::{AtLock, Feature, Holds, KeyId};
use faraday_keys::Reveal;
use faraday_port::bytes::Bytes;
use faraday_port::event::Key;

use crate::correct::{Correction, KeyMarks, Mark, Outcome, Press as Fix, Step, typable};
use crate::{
    Begin, Card, CodexShares, DiceChoice, Given, Msg, Note, Out, Place, Press, Refusal, Split,
    State, Taken, Way,
};

/// BIP 93's vector 2: the shares A and C of the set named `name`, and the secret they make.
const SHARE_A: &str = "ms12namea320zyxwvutsrqpnmlkjhgfedcaxrpp870hkkqrm";
const SHARE_C: &str = "ms12namecacdefghjklmnpqrstuvwxyz023ftr2gdzmpy6pn";
const SHARE_D: &str = "ms12namedll4f8jlh4e5vdvuldlfxu2jhdnlsm97xvenrxeg";
const SECRET: &str = "ms12names6xqguzttxkeqnjsjzv4jv3nz5k3kwgsphuh6evw";
/// The data characters of each: after `ms12name` and the index, before the checksum.
const DATA_A: &str = "320zyxwvutsrqpnmlkjhgfedca";
const DATA_C: &str = "acdefghjklmnpqrstuvwxyz023";

fn send(state: &mut State, msg: Msg, view: &TestView) -> faraday_app_test::Seen<Msg, Out> {
    seen(CodexShares::update(state, msg, &view.ctx()))
}

fn press(state: &mut State, p: Press) {
    let view = TestView::device();
    let _ = send(state, Msg::Press(p), &view);
}

fn typ(state: &mut State, text: &str) {
    let view = TestView::device();
    for c in text.chars() {
        let _ = send(state, Msg::Key(Key::Char(c)), &view);
    }
}

/// A flow on the Enter card with the typed way, the set named `name`, 2 of 3.
fn typed_flow() -> State {
    let mut s = State::new();
    press(&mut s, Press::Next);
    typ(&mut s, "name");
    press(&mut s, Press::Next);
    press(&mut s, Press::Way(1));
    press(&mut s, Press::Next);
    assert_eq!(s.make().open(), Some(Card::Enter));
    s
}

/// The set of vector 2 made by typing the data of A and then of C.
pub(crate) fn made_flow() -> State {
    let mut s = typed_flow();
    typ(&mut s, DATA_A);
    typ(&mut s, DATA_C);
    assert!(s.make().strings().is_some());
    s
}

/// Through Sheets and Strings (each string skipped) to Strings made.
fn made_card() -> State {
    let mut s = made_flow();
    press(&mut s, Press::Next);
    press(&mut s, Press::Next);
    assert_eq!(s.make().open(), Some(Card::Strings));
    let n = s.make().strings().map_or(0, <[_]>::len);
    for _ in 0..n {
        press(&mut s, Press::Skip);
        press(&mut s, Press::Skip);
    }
    assert_eq!(s.make().open(), Some(Card::Made));
    s
}

/// Invariant: Typing the data of BIP 93's shares A and C of the set `name` makes the strings of the published vector, share D among them, and the worksheet of the secret ends in the published secret.
/// Regression: A character goes to the wrong share or box, so the set made is not the vector's.
/// Owner: app
#[test]
fn typed_data_of_vector_two_makes_the_published_secret() {
    let s = made_flow();
    let strings: Vec<&str> = s
        .make()
        .strings()
        .expect("strings")
        .iter()
        .map(|t| t.as_str())
        .collect();
    assert_eq!(strings, [SHARE_A, SHARE_C, SHARE_D]);
    let view = TestView::device();
    let work = s.make().work().expect("work");
    let secret = work
        .translation(view.ctx().compute, b's', Reveal::PaperForm)
        .expect("secret's worksheet")
        .result()
        .expect("secret");
    assert_eq!(secret.encode().as_str(), SECRET);
    assert_eq!(s.make().sources(), (false, true));
}

/// Invariant: The threshold is clamped from 2 to 9 and the strings from the threshold to 31, and length and split change only before the work begins, not for a fixed scheme or a typed-in set.
/// Regression: A press on the Scheme card changes the scheme after the entry began, so the strings made no longer belong to the choice shown.
/// Owner: app
#[test]
fn scheme_is_clamped_and_shuts_when_work_begins() {
    let mut s = State::new();
    press(&mut s, Press::Split(2));
    for _ in 0..20 {
        press(&mut s, Press::K(1));
    }
    assert_eq!(s.make().k_n().0, 9);
    for _ in 0..40 {
        press(&mut s, Press::K(-1));
    }
    assert_eq!(s.make().k_n(), (2, 9));
    for _ in 0..40 {
        press(&mut s, Press::N(1));
    }
    assert_eq!(s.make().k_n(), (2, 31));
    for _ in 0..40 {
        press(&mut s, Press::N(-1));
    }
    assert_eq!(s.make().k_n(), (2, 2));
    // The work begun: length and split no longer change.
    let mut s = typed_flow();
    press(&mut s, Press::Card(0));
    press(&mut s, Press::Length(1));
    press(&mut s, Press::Split(1));
    assert_eq!(
        (s.make().length().chars(), s.make().split()),
        (48, Split::TwoOfThree)
    );
    // A scheme fixed before the flow opened.
    let mut s = State::new();
    let view = TestView::device();
    let begin = Begin {
        fixed: Some((3, 4)),
        ..Begin::default()
    };
    let _ = send(&mut s, Msg::Begin(begin), &view);
    press(&mut s, Press::Split(3));
    press(&mut s, Press::K(1));
    assert_eq!(s.make().k_n(), (3, 4));
    assert!(s.make().fixed());
}

/// Invariant: The identifier takes four characters and no more, Continue needs all four, and an identifier another set on this device carries is refused with where.
/// Regression: Continue goes past a short or taken identifier, so two sets of one device share an identifier.
/// Owner: app
#[test]
fn identifier_is_four_characters_and_not_taken() {
    let view = TestView::device();
    let mut s = State::new();
    let taken = Taken {
        id: *b"name",
        place: Place::Plan,
    };
    let _ = send(
        &mut s,
        Msg::Begin(Begin {
            taken: vec![taken],
            ..Begin::default()
        }),
        &view,
    );
    press(&mut s, Press::Next);
    typ(&mut s, "nam");
    press(&mut s, Press::Next);
    assert_eq!(s.make().open(), Some(Card::Identifier));
    assert!(matches!(s.make().note(), Some(Note::FourCharacters)));
    typ(&mut s, "ee");
    assert_eq!(s.make().identifier().as_str(), "name");
    // Taken: Continue stays, and the place is named.
    typ(&mut s, "");
    let key = Key::Backspace;
    let _ = send(&mut s, Msg::Key(key), &view);
    typ(&mut s, "e");
    assert!(s.make().id_refused().is_some());
    assert!(!s.make().id_ready());
    press(&mut s, Press::Next);
    assert_eq!(s.make().open(), Some(Card::Identifier));
    // Another identifier goes on.
    let _ = send(&mut s, Msg::Key(Key::Backspace), &view);
    typ(&mut s, "x");
    assert!(s.make().id_ready());
    press(&mut s, Press::Next);
    assert_eq!(s.make().open(), Some(Card::Entropy));
}

/// Invariant: A late answer to Suggest, after the identifier work has begun or the key is loaded, changes nothing; one that comes in time fills the four characters.
/// Regression: The draw's answer overwrites the identifier of a set whose work has begun.
/// Owner: app
#[test]
fn a_late_suggest_answer_changes_nothing() {
    let view = TestView::device();
    let mut s = State::new();
    press(&mut s, Press::Next);
    let fx = send(&mut s, Msg::Press(Press::Suggest), &view);
    assert_eq!(fx.changes.len(), 1);
    let _ = send(&mut s, Msg::Drawn(Ok(Bytes::new(vec![1; 32]))), &view);
    assert_eq!(s.make().identifier().as_str().len(), 4);
    // The work begun: Suggest asks nothing and an answer is dropped.
    let mut s = typed_flow();
    let id = s.make().identifier().as_str().to_owned();
    let fx = send(&mut s, Msg::Press(Press::Suggest), &view);
    assert_eq!(fx.changes.len(), 0);
    let _ = send(&mut s, Msg::Drawn(Ok(Bytes::new(vec![2; 32]))), &view);
    assert_eq!(s.make().identifier().as_str(), id);
}

/// Invariant: Make the rest asks at least one string more than the threshold typed in, and Add a share refuses the secret's index and the index of a string typed in.
/// Regression: A set made of strings typed in can be asked for fewer strings than it holds, or for a share at an index it holds already.
/// Owner: app
#[test]
fn rest_and_add_refuse_what_is_in() {
    let view = TestView::device();
    let given = |kind| Msg::Given {
        kind,
        strings: vec![
            Codex32::parse(SHARE_A).expect("A"),
            Codex32::parse(SHARE_C).expect("C"),
        ],
        mark: None,
        begin: Begin::default(),
    };
    let mut s = State::new();
    let _ = send(&mut s, given(Given::Rest), &view);
    for _ in 0..5 {
        press(&mut s, Press::N(-1));
    }
    assert_eq!(s.make().k_n(), (2, 3));
    press(&mut s, Press::Next);
    assert!(s.make().work().is_some());
    assert_eq!(s.make().open(), Some(Card::Sheets));
    // Add a share: the secret's index and a typed one are refused, a free one made.
    let mut s = State::new();
    let _ = send(&mut s, given(Given::Add), &view);
    for index in ['s', 'a', 'c'] {
        typ(&mut s, &index.to_string());
        assert!(s.make().add_at_taken(), "{index}");
        press(&mut s, Press::Next);
        assert!(matches!(s.make().note(), Some(Note::IndexTaken)));
        assert!(s.make().work().is_none());
    }
    typ(&mut s, "d");
    press(&mut s, Press::Next);
    assert!(s.make().work().is_some());
    assert!(s.make().strings().is_some());
}

/// Invariant: A press that carries a rolled face or a typed key reaches the feature as a withheld `Typed` message, never a loggable `Press`, and still enters the work.
/// Regression: The dice pad's face or a codex32 key lands in the log as a press.
/// Owner: app
#[test]
fn a_pad_face_or_a_key_is_never_a_logged_press() {
    assert!(matches!(
        Msg::from(Press::Face(3)),
        Msg::Typed(Press::Face(3))
    ));
    assert!(matches!(
        Msg::from(Press::Key(Key::Char('q'))),
        Msg::Typed(Press::Key(_))
    ));
    assert!(matches!(Msg::from(Press::Next), Msg::Press(Press::Next)));
}

/// Invariant: On dice of ten faces and up a first digit that could begin a face waits, 0 on a ten-faced die is 10, and changing the dice in the middle of a character clears its rolls and says so.
/// Regression: A two-digit face is rolled as two faces, or a die changed mid-character keeps the rolls of the other die.
/// Owner: app
#[test]
fn dice_digits_wait_and_a_change_mid_character_clears() {
    let mut s = State::new();
    press(&mut s, Press::Next);
    typ(&mut s, "name");
    press(&mut s, Press::Next);
    press(&mut s, Press::Next);
    assert_eq!(s.make().open(), Some(Card::Enter));
    // Twenty-faced dice: 1 waits, then 2 makes 12.
    press(&mut s, Press::Faces(5));
    typ(&mut s, "1");
    assert_eq!((s.make().pending(), s.make().seq_len()), (Some(1), 0));
    typ(&mut s, "2");
    assert_eq!((s.make().pending(), s.make().seq_len()), (None, 1));
    // Mid-character, other dice: the roll is cleared with a note.
    press(&mut s, Press::Faces(1));
    assert_eq!(s.make().seq_len(), 0);
    assert!(matches!(s.make().note(), Some(Note::DiceChanged)));
    // Ten-faced dice: 0 is 10.
    press(&mut s, Press::Faces(3));
    typ(&mut s, "0");
    assert_eq!(s.make().seq_len(), 1);
    // A face above the dice is not a roll.
    let view = TestView::device();
    let _ = send(&mut s, Press::Face(11).into(), &view);
    assert_eq!(s.make().seq_len(), 1);
    let _ = send(&mut s, Press::Face(3).into(), &view);
    assert_eq!(s.make().seq_len(), 2);
    assert_eq!(s.make().dice_choice().faces, 10);
    assert_eq!(DiceChoice::default().faces, 6);
}

/// Invariant: Rolled faces of one pair that come out equal are struck and that die is rolled again.
/// Regression: An equal pair counts as a bit, so a character is made of a biased roll.
/// Owner: app
#[test]
fn equal_pairs_are_struck() {
    let view = TestView::device();
    let mut s = State::new();
    press(&mut s, Press::Next);
    typ(&mut s, "name");
    press(&mut s, Press::Next);
    press(&mut s, Press::Next);
    // Five first faces, then die 1's second face: the pair is equal.
    for face in [3, 2, 1, 2, 3, 3] {
        let _ = send(&mut s, Press::Face(face).into(), &view);
    }
    assert_eq!(s.make().seq_len(), 6);
    assert!(s.make().rows().iter().any(|r| r.bit().is_none()));
    assert_eq!(s.make().equal(), Some(0));
    // The pair's die is cleared, both of its places, to be rolled again.
    assert!(s.make().dice().first(0).is_none() && s.make().dice().second(0).is_none());
}

/// Invariant: A lock between Lock in and the session's answer leaves nothing: the answer comes to a fresh flow and neither locks it nor holds anything.
/// Regression: A late answer to Lock in marks a new flow loaded, or a lock leaves the set's key in the flow that asked.
/// Owner: app
#[test]
fn a_lock_between_ask_and_answer_leaves_nothing() {
    let view = TestView::device().with_selftest_passed();
    let mut s = made_card();
    let fx = send(&mut s, Msg::Press(Press::Lock), &view);
    assert_eq!(fx.changes.len(), 1);
    s.at_lock();
    let _ = send(&mut s, Msg::Loaded(Ok(None)), &view);
    assert!(!s.make().locked());
    assert_eq!(s.holds(), Holds::NONE);
    assert!(s.make().work().is_none());
}

/// Invariant: Once the key is loaded only the cards, the tabs and what shows the sheets change; no character, scheme or string does.
/// Regression: A locked flow takes a character or a split, so the strings shown differ from the key loaded.
/// Owner: app
#[test]
fn a_loaded_flow_takes_only_view_presses() {
    let view = TestView::device().with_selftest_passed();
    let mut s = made_card();
    // Lock in is a change the session carries out once the set is whole on Strings made.
    let fx = send(&mut s, Msg::Press(Press::Lock), &view);
    assert_eq!(fx.changes.len(), 1);
    assert_eq!(
        CodexShares::refuses(&s, &Msg::Press(Press::Lock), &view.ctx().view),
        None
    );
    let _ = send(&mut s, Msg::Loaded(Ok(None)), &view);
    assert!(s.make().locked());
    let strings = s.make().strings().map(<[_]>::len);
    typ(&mut s, "q");
    press(&mut s, Press::Skip);
    press(&mut s, Press::Faces(3));
    press(&mut s, Press::Colour(0));
    press(&mut s, Press::Way(2));
    assert_eq!(s.make().strings().map(<[_]>::len), strings);
    assert_eq!(s.make().dice_choice(), DiceChoice::default());
    assert_eq!(s.make().way(), Way::Typed);
    // The eye and Check still answer.
    press(&mut s, Press::Eye);
    assert!(s.make().masked());
    press(&mut s, Press::Check);
    assert!(s.make().check_open());
    // A locked flow asks nothing more.
    let fx = send(&mut s, Msg::Press(Press::Lock), &view);
    assert!(fx.changes.is_empty());
}

/// Invariant: Lock in is refused before the set is whole on Strings made, before the self-test has passed, and with a stick in the way.
/// Regression: Lock in loads a key from a set not finished, or before the device checked itself.
/// Owner: app
#[test]
fn lock_in_waits_for_the_set_and_the_self_test() {
    let ready = TestView::device().with_selftest_passed();
    let s = typed_flow();
    assert_eq!(
        CodexShares::refuses(&s, &Msg::Press(Press::Lock), &ready.ctx().view),
        Some(Refusal::NotReady)
    );
    let s = made_card();
    let early = TestView::device();
    assert_eq!(
        CodexShares::refuses(&s, &Msg::Press(Press::Lock), &early.ctx().view),
        Some(Refusal::SelfTest)
    );
    assert_eq!(
        CodexShares::refuses(&s, &Msg::Press(Press::Lock), &ready.ctx().view),
        None
    );
}

/// Invariant: A string typed back that differs is marked at its first differing box and does not go on; the first Skip asks and the second skips; the same string typed back goes on.
/// Regression: Continue passes a string typed back wrong, or one Skip press skips it.
/// Owner: app
#[test]
fn strings_typed_back_must_match_or_be_skipped() {
    let mut s = made_flow();
    press(&mut s, Press::Next);
    press(&mut s, Press::Next);
    assert_eq!(s.make().open(), Some(Card::Strings));
    let want = s.make().strings().expect("strings")[0].as_str().to_owned();
    let room = want.len() - 3;
    // The wrong string: the first box differs.
    let mut wrong: String = want[3..].to_owned();
    wrong.replace_range(0..1, if wrong.starts_with('q') { "p" } else { "q" });
    typ(&mut s, &wrong);
    assert_eq!(s.make().typed_back().0.len(), room);
    assert_eq!(s.make().typed_back().1, Some(4));
    press(&mut s, Press::Next);
    assert!(matches!(s.make().note(), Some(Note::TypeItBack)));
    assert_eq!(s.make().at(), 0);
    // Skip asks first.
    press(&mut s, Press::Skip);
    assert_eq!((s.make().at(), s.make().checked().1), (0, true));
    press(&mut s, Press::Skip);
    assert_eq!(s.make().at(), 1);
    // The right one goes on.
    let want = s.make().strings().expect("strings")[1].as_str().to_owned();
    typ(&mut s, &want[3..]);
    assert_eq!(s.make().typed_back().1, None);
    assert!(s.make().checked().0[1]);
    press(&mut s, Press::Next);
    assert_eq!(s.make().at(), 2);
}

/// Invariant: A lock leaves nothing of the key held: the work set, the rolls, the strings made and typed in, the code and the string typed back are gone, and the state holds nothing.
/// Regression: A lock leaves the strings, the rolls or the typed-back text of a set in memory for the next person.
/// Owner: app
#[test]
fn a_lock_leaves_no_secret() {
    let view = TestView::device();
    // Rolls in progress.
    let mut s = State::new();
    press(&mut s, Press::Next);
    typ(&mut s, "name");
    press(&mut s, Press::Next);
    press(&mut s, Press::Next);
    let _ = send(&mut s, Press::Face(2).into(), &view);
    assert!(s.holds().typed);
    s.at_lock();
    assert!(!s.holds().any());
    assert_eq!(s.make().seq_len(), 0);
    // Strings made, and the string typed back.
    let mut s = made_flow();
    press(&mut s, Press::Next);
    press(&mut s, Press::Next);
    typ(&mut s, "qp");
    assert_eq!(s.make().typed_back().0, "qp");
    assert!(s.holds().typed);
    s.at_lock();
    assert_eq!(s.holds(), Holds::NONE);
    assert!(s.make().work().is_none() && s.make().strings().is_none());
    assert_eq!(s.make().typed_back().0, "");
    // Strings typed in.
    let mut s = State::new();
    let _ = send(
        &mut s,
        Msg::Given {
            kind: Given::Rest,
            strings: vec![
                Codex32::parse(SHARE_A).expect("A"),
                Codex32::parse(SHARE_C).expect("C"),
            ],
            mark: Some(Mark::Corrected),
            begin: Begin::default(),
        },
        &view,
    );
    assert!(s.holds().typed && s.make().entered_any());
    s.at_lock();
    assert!(!s.holds().any() && !s.make().entered_any());
    // Practice's sample.
    let mut s = State::new();
    let _ = send(
        &mut s,
        Msg::Sample(vec![Codex32::parse(SHARE_A).expect("A")]),
        &view,
    );
    assert!(s.holds().typed);
    s.at_lock();
    assert!(!s.holds().any());
}

/// Invariant: Taking the secrets off the screen masks the sheets and puts the code away without losing what was entered; leaving the flow drops all of it.
/// Regression: Hide leaves the strings readable, or Leave keeps a half-entered set.
/// Owner: app
#[test]
fn hide_masks_and_leaving_drops() {
    let view = TestView::device();
    let mut s = made_flow();
    assert!(!s.make().masked());
    let _ = CodexShares::notice(&mut s, &faraday_kernel::Notice::Hide, &view.ctx());
    assert!(s.make().masked() && s.make().strings().is_some());
    let _ = CodexShares::notice(&mut s, &faraday_kernel::Notice::Left, &view.ctx());
    assert!(s.make().work().is_none() && !s.holds().any());
}

/// A string of vector 2 with the boxes at `at` (from 1) typed as `?`.
fn unreadable(at: &[usize]) -> String {
    let mut bytes = SHARE_A.as_bytes().to_vec();
    for &i in at {
        bytes[i - 1] = b'?';
    }
    String::from_utf8(bytes).expect("ascii")
}

/// The correction on with a proposal for `text`.
fn proposed(text: &str) -> Correction {
    let mut c = Correction::new();
    let _ = c.press(Fix::Tick);
    let view = TestView::device();
    let _ = c.offer(view.ctx().compute, text, None);
    c
}

fn retype(c: &mut Correction, chars: &[u8]) -> Outcome {
    let mut last = Outcome::Stay;
    for &b in chars {
        last = c.key(Key::Char(char::from(b)));
    }
    last
}

/// Invariant: With the tick off nothing is decoded and the string is left to the form as typed.
/// Regression: The correction decodes a string the person did not ask it to, or shows a proposal with the tick off.
/// Owner: app
#[test]
fn the_correction_is_off_until_ticked() {
    let view = TestView::device();
    let mut c = Correction::new();
    let bad = unreadable(&[20]);
    let _ = c.offer(view.ctx().compute, &bad, None);
    assert!(!c.is_open() && !c.on());
    // A string that holds is the form's with the tick on, too.
    let _ = c.press(Fix::Tick);
    let _ = c.offer(view.ctx().compute, SHARE_A, None);
    assert!(!c.is_open());
    // Turned off, what is shown closes.
    let _ = c.offer(view.ctx().compute, &bad, None);
    assert!(c.is_open());
    let _ = c.press(Fix::Tick);
    assert!(!c.is_open());
}

/// Invariant: A corrected string is offered only where the checksum proves it: every page of pairs is seen before a way on, the changed boxes are typed again from the paper, and only an exact match is taken, as Corrected; a wrong one is cleared and nothing is taken.
/// Regression: A proposal is applied unseen or on a wrong retype, so a string the paper does not carry goes in.
/// Owner: app
#[test]
fn a_proposal_is_taken_only_on_an_exact_retype() {
    // Five unreadable boxes: five pairs, two pages.
    let mut c = proposed(&unreadable(&[12, 14, 20, 25, 30]));
    assert_eq!(c.step(), Some(Step::Pairs));
    assert_eq!(c.page(), Some((0, 2)));
    // Mistyped waits until the second page was seen.
    assert!(matches!(c.press(Fix::Mistyped), Outcome::Stay));
    assert_eq!(c.step(), Some(Step::Pairs));
    let _ = c.press(Fix::Next);
    let _ = c.press(Fix::Previous);
    let _ = c.press(Fix::Next);
    let _ = c.press(Fix::Mistyped);
    assert_eq!(c.step(), Some(Step::Retype));
    let now: Vec<u8> = c.edits().iter().map(|e| e.now()).collect();
    assert_eq!(now.len(), 5);
    // A wrong retype: cleared, differs, nothing taken.
    let wrong: Vec<u8> = now
        .iter()
        .map(|&b| if b == b'q' { b'p' } else { b'q' })
        .collect();
    assert!(matches!(retype(&mut c, &wrong), Outcome::Stay));
    assert!(c.differs());
    assert_eq!(c.retyped(), (0, 5));
    // The exact retype from the paper is taken, as Corrected.
    let Outcome::Take(taken) = retype(&mut c, &now) else {
        panic!("not taken");
    };
    assert_eq!((taken.text(), taken.mark()), (SHARE_A, Mark::Corrected));
    assert!(!c.is_open());
    // The mark is noted per string and never goes down.
    let a = Codex32::parse(SHARE_A).expect("A");
    c.note(&a, Mark::Repaired);
    c.note(&a, Mark::Corrected);
    assert_eq!(c.mark_of(&a), Some(Mark::Repaired));
    assert_eq!(c.key_mark(), Some(Mark::Repaired));
}

/// Invariant: The correction's screen draws the ways on dimmed until every page of pairs was seen, and each way it draws is a button whose press the correction takes.
/// Regression: A way on is drawn live before the pages were seen, or a button the screen draws sends a press the correction ignores.
/// Owner: app
#[test]
fn the_correction_screen_dims_the_ways_on_until_every_page_is_seen() {
    use faraday_organisms::Offered;
    use faraday_organisms::content::Block;
    let mut c = proposed(&unreadable(&[12, 14, 20, 25, 30]));
    let ways = |c: &Correction| -> Vec<(String, Offered<Fix>)> {
        crate::correct_screen::blocks(c, None, |p| p)
            .into_iter()
            .filter_map(|b| match b {
                Block::Buttons(items) => Some(items),
                _ => None,
            })
            .flatten()
            .map(|i| (i.label.as_str().to_owned(), i.offered))
            .collect()
    };
    let mistyped = |c: &Correction| {
        ways(c)
            .into_iter()
            .find(|(l, _)| l == faraday_strings::EN.codex32_correct_mistyped)
            .map(|(_, o)| o)
    };
    assert!(matches!(mistyped(&c), Some(Offered::No)));
    let _ = c.press(Fix::Next);
    let Some(Offered::Yes(p)) = mistyped(&c) else {
        panic!("Mistyped is not offered after every page was seen");
    };
    assert!(matches!(c.press(p), Outcome::Stay));
    assert_eq!(c.step(), Some(Step::Retype));
}

/// Invariant: A press on a group of four boxes of the re-entry, drawn as a button, puts the caret on the group's first box typed again, so the next character goes there; a group with none is not offered.
/// Regression: The re-entry's groups took no press, so a box in the middle of the string was reached only by typing through every box before it.
/// Owner: app
#[test]
fn a_press_on_a_group_of_the_reentry_puts_the_caret_in_it() {
    use faraday_organisms::Offered;
    use faraday_organisms::content::Block;
    let mut c = proposed(&unreadable(&[12, 14, 15, 25]));
    for _ in 0..5 {
        let _ = c.press(Fix::Next);
    }
    let _ = c.press(Fix::Mistyped);
    assert_eq!(c.step(), Some(Step::Retype));
    let groups = |c: &Correction| -> Vec<Offered<Fix>> {
        crate::correct_screen::blocks(c, None, |p| p)
            .into_iter()
            .filter_map(|b| match b {
                Block::Buttons(items) => Some(items),
                _ => None,
            })
            .flatten()
            .map(|i| i.offered)
            .collect()
    };
    // Group 3 holds boxes 13 to 16: its button is drawn and offered; group 1 (boxes 5 to 8) holds
    // none typed again, so its button is not.
    let drawn = groups(&c);
    assert!(drawn.contains(&Offered::Yes(Fix::Group(3))));
    assert!(!drawn.contains(&Offered::Yes(Fix::Group(1))));
    let _ = c.press(Fix::Group(3));
    let _ = c.key(Key::Char('q'));
    assert!(matches!(
        c.box_at(14),
        Some(crate::correct::BoxShown::Typed { ch: b'q', .. })
    ));
    assert!(
        matches!(c.box_at(12), Some(crate::correct::BoxShown::Open { .. })),
        "the first box is still waiting"
    );
}

/// Invariant: Unreadable on the paper is offered only where every changed box was marked `?`, and what it takes is marked Repaired; a box misread rather than unreadable is not offered it.
/// Regression: A string with a wrong box is taken from the checksum without the person reading the paper, or is marked as corrected.
/// Owner: app
#[test]
fn unreadable_is_offered_only_for_unreadable_boxes() {
    let mut c = proposed(&unreadable(&[12, 20]));
    assert!(c.offers_unreadable());
    let _ = c.press(Fix::Unreadable);
    assert_eq!(c.step(), Some(Step::FromChecksum));
    let Outcome::Take(taken) = c.press(Fix::Take) else {
        panic!("not taken");
    };
    assert_eq!((taken.text(), taken.mark()), (SHARE_A, Mark::Repaired));
    // One box misread and one unreadable: not offered.
    let mut bytes = unreadable(&[20]).into_bytes();
    bytes[11] = if bytes[11] == b'q' { b'p' } else { b'q' };
    let mut c = proposed(&String::from_utf8(bytes).expect("ascii"));
    assert!(c.is_open() && !c.offers_unreadable());
    let _ = c.press(Fix::Unreadable);
    assert_eq!(c.step(), Some(Step::Pairs));
}

/// Invariant: More unreadable boxes than the checksum fills is refused with its bound, and Check the boxes hands the entry back as typed.
/// Regression: A string with too many boxes unreadable gets a guessed proposal.
/// Owner: app
#[test]
fn too_many_unreadable_boxes_are_refused() {
    // Nine boxes in a run fill from the checksum with a caution first.
    let nine: Vec<usize> = (10..=18).collect();
    let mut c = proposed(&unreadable(&nine));
    assert_eq!(c.step(), Some(Step::Caution));
    assert!(c.assumes_the_rest());
    let _ = c.press(Fix::Continue);
    assert_eq!(c.step(), Some(Step::Pairs));
    // A run longer than the checksum fills is refused.
    let many: Vec<usize> = (10..=23).collect();
    let mut c = proposed(&unreadable(&many));
    let Some((refusal, len)) = c.refusal() else {
        panic!("not refused");
    };
    assert!(matches!(refusal, Decoded::TooManyUnreadable), "{len}");
    assert_eq!(Correction::run_bound(len), 13);
    assert!(matches!(c.press(Fix::CheckBoxes), Outcome::Edit));
    assert!(!c.is_open());
}

/// Invariant: A set made from strings typed in has no entry to take back: Backspace on the Enter card changes none of its characters.
/// Regression: Backspace pops a character of a given set, so the strings shown no longer decode to the key typed in.
/// Owner: app
#[test]
fn undo_leaves_a_given_set_whole() {
    let view = TestView::device();
    let mut s = State::new();
    let given = Msg::Given {
        kind: Given::Rest,
        strings: vec![
            Codex32::parse(SHARE_A).expect("A"),
            Codex32::parse(SHARE_C).expect("C"),
        ],
        mark: None,
        begin: Begin::default(),
    };
    let _ = send(&mut s, given, &view);
    for _ in 0..5 {
        press(&mut s, Press::N(-1));
    }
    press(&mut s, Press::Next);
    press(&mut s, Press::Card(Card::Enter.index()));
    assert_eq!(s.make().open(), Some(Card::Enter));
    let before: Vec<String> = s
        .make()
        .strings()
        .map(|t| t.iter().map(|x| (**x).to_string()).collect())
        .unwrap_or_default();
    assert!(!before.is_empty());
    let _ = send(&mut s, Msg::Key(Key::Backspace), &view);
    let after: Vec<String> = s
        .make()
        .strings()
        .map(|t| t.iter().map(|x| (**x).to_string()).collect())
        .unwrap_or_default();
    assert_eq!(before, after);
}

/// Invariant: The sets to try on another device are as many as ceil(n/k), each of k indices, every string in at least one; the secret alone has none.
/// Regression: A string is left out of every set to try, so a share record is never checked on another device.
/// Owner: app
#[test]
fn sets_to_try_cover_every_string() {
    let mut s = State::new();
    let sets = s.make().sets_to_try();
    assert_eq!(sets.len(), 2);
    assert!(sets.iter().all(|set| set.len() == 2));
    let mut seen: Vec<u8> = sets.concat();
    seen.sort_unstable();
    seen.dedup();
    assert_eq!(seen.len(), 3);
    press(&mut s, Press::Split(3));
    assert!(s.make().sets_to_try().is_empty());
}

/// Invariant: A wallet's key is made as shares: the Scheme card does not list the secret alone for it, and lists it otherwise.
/// Regression: A wallet's key is made as the secret alone, a single string that is the whole key (F240).
/// Owner: app
#[test]
fn shares_only_drops_the_secret_alone() {
    let view = TestView::device();
    let mut s = State::new();
    assert!(s.make().splits().iter().any(|&(_, p)| p == Split::Alone));
    let begin = Begin {
        shares_only: true,
        ..Begin::default()
    };
    let _ = send(&mut s, Msg::Begin(begin), &view);
    assert!(!s.make().splits().iter().any(|&(_, p)| p == Split::Alone));
}

/// Invariant: A mark is never taken away: a stronger one replaces a weaker and a weaker does not replace a stronger.
/// Regression: A key whose paper was repaired shows "Share entry corrected" after a later matching, hiding that nothing read the repair.
/// Owner: app
#[test]
fn a_key_mark_only_grows() {
    let mut marks = KeyMarks::default();
    let fp = [1, 2, 3, 4];
    assert_eq!(marks.of(fp), None);
    marks.note(fp, Mark::Corrected);
    marks.note(fp, Mark::Repaired);
    marks.note(fp, Mark::Corrected);
    assert_eq!(marks.of(fp), Some(Mark::Repaired));
    assert_eq!(marks.of([9, 9, 9, 9]), None);
}

/// Invariant: A `?` is typable into a string only while the correction is on and not asking for the retype; no other character is the correction's.
/// Regression: The correction is off and a `?` is typed, so the form's field holds a box it cannot decode.
/// Owner: app
#[test]
fn a_question_mark_is_typable_only_with_the_tick() {
    let mut c = Correction::new();
    assert!(!typable(&c, '?'));
    let _ = c.press(Fix::Tick);
    assert!(typable(&c, '?'));
    assert!(!typable(&c, 'a'));
}

/// Invariant: The Entropy card's Continue on shares made by hand hands over to Add a key once, and begins no work here.
/// Regression: Shares made by hand begin a work set here, or the hand-over is sent again on every press.
/// Owner: app
#[test]
fn entropy_by_hand_hands_over_once() {
    let view = TestView::device();
    let mut s = State::new();
    press(&mut s, Press::Next);
    typ(&mut s, "name");
    press(&mut s, Press::Next);
    press(&mut s, Press::Way(2));
    let way = s.make().way();
    assert_eq!(way, Way::Shares);
    let first = send(&mut s, Msg::Press(Press::Next), &view);
    assert!(first.outs.iter().any(|o| matches!(o, Out::ByHand)));
    assert!(s.make().by_hand() && s.make().work().is_none());
    let again = send(&mut s, Msg::Press(Press::Next), &view);
    assert!(!again.outs.iter().any(|o| matches!(o, Out::ByHand)));
}

/// The dice flow on the Enter card, rolled by the five-dice roller: its draw is answered with
/// `bytes` of one value, or refused, and time goes on. How many draws it asked for.
fn rolled_with(bytes: Option<u8>) -> (State, usize) {
    let mut s = State::new();
    press(&mut s, Press::Next);
    typ(&mut s, "name");
    press(&mut s, Press::Next);
    press(&mut s, Press::Next);
    assert_eq!(s.make().open(), Some(Card::Enter));
    let view = TestView::device().with_now(1_000);
    let _ = send(&mut s, Msg::Press(Press::Roll), &view);
    let mut asked = 0;
    for t in 1..400u64 {
        let view = TestView::device().with_now(1_000 + t * 50);
        let fx = seen(CodexShares::notice(
            &mut s,
            &faraday_kernel::Notice::Facts(faraday_kernel::FactsChanged::Time),
            &view.ctx(),
        ));
        if !fx.changes.is_empty() {
            asked += fx.changes.len();
            let answer = match bytes {
                Some(b) => Ok(Bytes::new(vec![b; 32])),
                None => Err(faraday_kernel::session::NoRandomness::System),
            };
            let _ = send(&mut s, Msg::Drew(answer), &view);
        }
    }
    (s, asked)
}

/// Invariant: The five-dice roller's faces are made of the 32 bytes the session drew for it: none drawn, none rolled; a draw refused, the roller stops with nothing entered; the same bytes, the same faces, each marked as rolled by this computer.
/// Regression: The roller makes faces from a generator of its own, or lands faces before its draw answers, or does not mark them.
/// Owner: app
#[test]
fn the_rollers_faces_come_from_the_drawn_bytes() {
    let (none, asked) = rolled_with(None);
    assert!(asked >= 1);
    assert_eq!(none.make().seq_len(), 0);
    assert!(!none.make().entered_any());
    assert!(!none.make().five().active());
    let (a, asked) = rolled_with(Some(7));
    let (b, _) = rolled_with(Some(7));
    assert!(asked >= 1);
    assert!(a.make().entered_any() || a.make().seq_len() > 0);
    assert_eq!(a.make().seq_len(), b.make().seq_len());
    assert!(a.make().five().char_rolled(0) || a.make().five().is_rolled(0, 0));
}

/// Locks the flow in on `view`: Lock in sends the session's `AddKey`, its answer carries the key
/// `minted(1)`; what the flow sends then is returned as the session's changes.
fn lock_and_answer(s: &mut State, view: &TestView) -> Vec<faraday_kernel::session::Change> {
    let asked = send(s, Msg::Press(Press::Lock), view);
    let mut sent = Vec::new();
    for c in asked.changes {
        let (AnyChange::Session(change), _) = faraday_app_test::changed(c) else {
            panic!("Lock in is a session change")
        };
        sent.push(change);
    }
    let after = send(s, Msg::Loaded(Ok(Some(KeyId::minted(1)))), view);
    for c in after.changes {
        let (AnyChange::Session(change), _) = faraday_app_test::changed(c) else {
            panic!("the hold is a session change")
        };
        sent.push(change);
    }
    sent
}

/// Invariant: A set made here is added and then held for its backup, so no wallet signs with it before the backup is done; a set typed in or corrected is added and not held.
/// Regression: Lock in answers without sending Hold for a set made here, so a wallet using the key signs at once.
/// Owner: app
#[test]
fn a_set_made_here_is_held_for_its_backup_and_one_typed_in_is_not() {
    use faraday_kernel::session::Change;
    let view = TestView::device().with_selftest_passed();
    let mut made = made_card();
    let sent = lock_and_answer(&mut made, &view);
    assert_eq!(sent.len(), 2);
    assert!(matches!(sent[0], Change::AddKey(_)));
    assert!(matches!(&sent[1], Change::Hold(h) if h.0 == KeyId::minted(1)));
    assert!(made.make().locked());

    let mut typed = State::new();
    let _ = send(
        &mut typed,
        Msg::Given {
            kind: Given::Rest,
            strings: vec![
                Codex32::parse(SHARE_A).expect("A"),
                Codex32::parse(SHARE_C).expect("C"),
            ],
            mark: Some(Mark::Corrected),
            begin: Begin::default(),
        },
        &view,
    );
    press(&mut typed, Press::Next);
    press(&mut typed, Press::Next);
    assert_eq!(typed.make().open(), Some(Card::Strings));
    let n = typed.make().strings().map_or(0, <[_]>::len);
    for _ in 0..n {
        press(&mut typed, Press::Skip);
        press(&mut typed, Press::Skip);
    }
    assert_eq!(typed.make().open(), Some(Card::Made));
    let sent = lock_and_answer(&mut typed, &view);
    assert_eq!(sent.len(), 1);
    assert!(matches!(sent[0], Change::AddKey(_)));
    assert!(typed.make().locked());
}

/// A flow begun in Practice, on its Enter card with a set named `xyzs` typed in by hand.
fn practice_flow() -> State {
    let view = TestView::device();
    let mut s = State::new();
    let _ = send(
        &mut s,
        Msg::Begin(Begin {
            practice: true,
            ..Begin::default()
        }),
        &view,
    );
    press(&mut s, Press::Next);
    typ(&mut s, "xyzs");
    press(&mut s, Press::Next);
    press(&mut s, Press::Way(1));
    press(&mut s, Press::Next);
    assert_eq!(s.make().open(), Some(Card::Enter));
    typ(&mut s, DATA_A);
    typ(&mut s, DATA_C);
    assert!(
        s.make()
            .strings()
            .is_some_and(|v| v.iter().all(|t| t.as_str().starts_with("ms12xyzs")))
    );
    s
}

/// Invariant: In Practice the strings the person's own entry made never leave the entry card: with no sample Continue stays on Enter with the no-sample note, and with the sample Strings shows the sample's strings.
/// Regression: Practice shows the strings of a seed rolled or typed there, or a missing sample lets them through.
/// Owner: app
#[test]
fn in_practice_the_own_strings_are_replaced_by_the_sample_or_stay_on_enter() {
    let mut none = practice_flow();
    press(&mut none, Press::Next);
    assert_eq!(none.make().open(), Some(Card::Enter));
    assert!(matches!(none.make().note(), Some(Note::NoSample)));

    let mut with = practice_flow();
    let view = TestView::device();
    let sample = vec![
        Codex32::parse(SHARE_A).expect("A"),
        Codex32::parse(SHARE_C).expect("C"),
    ];
    let _ = send(&mut with, Msg::Sample(sample), &view);
    press(&mut with, Press::Next);
    assert_eq!(with.make().open(), Some(Card::Sheets));
    assert!(with.make().sample());
    let shown: Vec<String> = with
        .make()
        .strings()
        .expect("strings")
        .iter()
        .map(|t| t.as_str().to_owned())
        .collect();
    assert!(!shown.is_empty() && shown.iter().all(|t| t.starts_with("ms12name")));
}
