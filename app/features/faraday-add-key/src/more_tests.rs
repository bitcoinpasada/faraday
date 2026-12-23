//! The codex32 form's Check a string, Make the rest and Add a share, by its presses and keys. The
//! strings are BIP 93's vectors.

use faraday_app_test::{TestView, seen};
use faraday_forms::Form;
use faraday_kernel::session::Mark;
use faraday_kernel::{Feature, Notice, route};
use faraday_port::event::Key;
use faraday_ways_in::check::{Is, Press as Check};
use faraday_ways_in::correct::Press as Fix;

use crate::{AddKey, More, Msg, Out, Press, State};

/// BIP 93's vector 2: its secret and two shares, any two of which make the key.
const SECRET: &str = "ms12names6xqguzttxkeqnjsjzv4jv3nz5k3kwgsphuh6evw";
const SHARE_A: &str = "ms12namea320zyxwvutsrqpnmlkjhgfedcaxrpp870hkkqrm";
const SHARE_C: &str = "ms12namecacdefghjklmnpqrstuvwxyz023ftr2gdzmpy6pn";
/// The same share C with box 20 mistyped, and what the paper has there.
const WRONG: usize = 19;

/// What a message did: a key sent, or the strings handed over.
#[derive(Default, PartialEq, Debug)]
struct Did {
    keys: usize,
    more: Option<(bool, u8, Vec<String>, Option<Mark>)>,
}

fn send(s: &mut State, msg: Msg, view: &TestView) -> Did {
    let fx = seen(route::<AddKey>(s, msg, &view.ctx()));
    let more = fx.outs.into_iter().find_map(|o| match o {
        Out::More {
            kind,
            rest_n,
            strings,
            mark,
        } => {
            let texts = strings.iter().map(|t| t.encode().as_str().to_owned());
            Some((kind == More::Rest, rest_n, texts.collect(), mark))
        }
        _ => None,
    });
    Did {
        keys: fx.changes.len(),
        more,
    }
}

fn typed(s: &mut State, text: &str, view: &TestView) -> Did {
    for c in text.chars() {
        assert_eq!(send(s, Msg::Key(Key::Char(c)), view), Did::default());
    }
    send(s, Msg::Key(Key::Enter), view)
}

fn form(view: &TestView) -> State {
    let mut s = State::new();
    let press = Press::Ways(faraday_ways_in::Press::Form(Form::Codex32.code()));
    send(&mut s, Msg::Press(press), view);
    s
}

fn mistyped(text: &str) -> (String, char) {
    let paper = char::from(text.as_bytes()[WRONG]);
    let mut wrong = text.to_owned();
    wrong.replace_range(WRONG..=WRONG, if paper == 'q' { "p" } else { "q" });
    (wrong, paper)
}

/// Whether the string checked holds, and whether it is of the set in.
fn found(s: &State) -> Option<(bool, Option<bool>)> {
    let f = s.checking.found()?;
    Some((matches!(f.is, Is::Holds { .. }), f.of_the_set))
}

/// Invariant: Check a string says whether the checksum holds and whether the string is of the set in, keeps it in the line until the next key, puts nothing among the strings in and makes no key, by Enter over an empty line too; back to adding, or leaving the page, drops it.
/// Regression: A string checked went in as a part, or Enter while checking made the key of the strings in.
/// Owner: app
#[test]
fn a_string_checked_is_told_of_and_never_goes_in() {
    let view = TestView::device().with_selftest_passed();
    let mut s = form(&view);
    typed(&mut s, SHARE_A, &view);
    send(&mut s, Msg::Press(Press::Check(Check::Toggle)), &view);
    assert_eq!(typed(&mut s, SHARE_C, &view), Did::default());
    assert_eq!(found(&s), Some((true, Some(true))));
    assert!(s.checking.sheet().is_some() && s.line().as_str() == SHARE_C);
    assert_eq!(s.parts().count(Form::Codex32), 1);
    send(&mut s, Msg::Key(Key::Backspace), &view);
    assert!(found(&s).is_none() && s.checking.sheet().is_none());
    // Its last box typed wrong: the checksum fails, and nothing says of which set it is.
    typed(&mut s, "q", &view);
    assert_eq!(found(&s), Some((false, None)));
    send(&mut s, Msg::Press(Press::Check(Check::Toggle)), &view);
    assert!(s.line().is_empty() && !s.checking.on());
    // The secret alone makes the key: with it asked to make more, both strings stay in, and Enter
    // over the empty line of a check does nothing with them.
    send(&mut s, Msg::Press(Press::More(More::Rest)), &view);
    assert!(typed(&mut s, SHARE_C, &view).more.is_some());
    send(&mut s, Msg::Press(Press::Check(Check::Toggle)), &view);
    assert_eq!(send(&mut s, Msg::Key(Key::Enter), &view), Did::default());
    typed(&mut s, SHARE_A, &view);
    let _ = AddKey::notice(&mut s, &Notice::Left, &view.ctx());
    assert!(!s.checking.on() && found(&s).is_none() && s.line().is_empty());
    assert_eq!(send(&mut s, Msg::Key(Key::Enter), &view).keys, 1);
}

/// Invariant: A string corrected while checking is checked, with what it carries, and leaves no mark on a key.
/// Regression: The corrected string went in, or its mark went with the next key made.
/// Owner: app
#[test]
fn a_string_corrected_while_checking_is_only_checked() {
    let view = TestView::device().with_selftest_passed();
    let mut s = form(&view);
    send(&mut s, Msg::Press(Press::Check(Check::Toggle)), &view);
    send(&mut s, Msg::Press(Press::Correct(Fix::Tick)), &view);
    let (wrong, paper) = mistyped(SECRET);
    typed(&mut s, &wrong, &view);
    assert!(s.correcting() && found(&s).is_none());
    send(&mut s, Msg::Press(Press::Correct(Fix::Mistyped)), &view);
    assert_eq!(
        send(&mut s, Msg::Key(Key::Char(paper)), &view),
        Did::default()
    );
    let mark = s.checking.found().and_then(|f| f.mark);
    assert_eq!(
        (found(&s), mark),
        (Some((true, None)), Some(Mark::Corrected))
    );
    assert_eq!(s.parts().count(Form::Codex32), 0);
    assert_eq!(s.correction.key_mark(), None);
}

/// Invariant: With Make the rest or Add a share on, the strings wait for the threshold typed, the secret counting as one, and then go on to be made more of, with the strings in all chosen before and the mark they carry, in place of loading the key; they stay in, and make the key after.
/// Regression: The secret, or what an open vault keeps, loaded the key at the first string and the rest was never made; or the mark was lost on the way.
/// Owner: app
#[test]
fn strings_asked_to_make_more_wait_for_the_threshold_and_go_on() {
    let view = TestView::device().with_selftest_passed();
    let mut s = form(&view);
    send(&mut s, Msg::Making(More::Rest, 5), &view);
    assert_eq!(typed(&mut s, SECRET, &view), Did::default());
    send(&mut s, Msg::Press(Press::Correct(Fix::Tick)), &view);
    let (wrong, paper) = mistyped(SHARE_A);
    typed(&mut s, &wrong, &view);
    send(&mut s, Msg::Press(Press::Correct(Fix::Mistyped)), &view);
    let did = send(&mut s, Msg::Key(Key::Char(paper)), &view);
    let strings = vec![SECRET.to_owned(), SHARE_A.to_owned()];
    let mark = Some(Mark::Corrected);
    assert_eq!(did.more, Some((true, 5, strings.clone(), mark)));
    assert_eq!(did.keys, 0);
    // Pressed with enough in, they go on at once.
    let did = send(&mut s, Msg::Press(Press::More(More::Share)), &view);
    assert_eq!(did.more, Some((false, 5, strings, mark)));
    // Not asked for more, they are the key.
    let did = send(&mut s, Msg::Press(Press::Recover), &view);
    assert_eq!((did.keys, did.more), (1, None));
}

/// Invariant: A string an open vault keeps of the set makes the key with one typed; with Make the rest on it does not count, and the strings typed go on once they alone reach the threshold.
/// Regression: The vault's string loaded the key at the first share typed, which closes the form, so the rest of the set was never made.
/// Owner: app
#[test]
fn an_open_vaults_string_does_not_end_the_wait_for_the_rest() {
    let view = TestView::device()
        .with_selftest_passed()
        .with_vaults(Box::new(crate::tests::Shelf::of_codex32(SHARE_C)));
    let mut s = form(&view);
    assert_eq!(typed(&mut s, SHARE_A, &view).keys, 1, "the vault's counts");
    let mut s = form(&view);
    send(&mut s, Msg::Making(More::Rest, 3), &view);
    assert_eq!(typed(&mut s, SHARE_A, &view), Did::default());
    let strings = vec![SHARE_A.to_owned(), SECRET.to_owned()];
    let did = typed(&mut s, SECRET, &view);
    assert_eq!((did.keys, did.more), (0, Some((true, 3, strings, None))));
}

/// Invariant: In a backup's round, which asks for one string, a string that came by a correction and is not the one asked for goes out again and leaves no mark; the one asked for, corrected, stays with its mark and is given to the session.
/// Regression: The mark was noted before the string was refused, so a string typed later was drawn as corrected; or the round's string lost its mark.
/// Owner: app
#[test]
fn a_corrected_string_the_round_does_not_ask_for_leaves_no_mark() {
    let view = TestView::device().with_selftest_passed();
    let mut s = crate::tests::for_string_c(&view);
    send(&mut s, Msg::Press(Press::Correct(Fix::Tick)), &view);
    let corrected = |s: &mut State, text: &str| {
        let (wrong, paper) = mistyped(text);
        typed(s, &wrong, &view);
        send(s, Msg::Press(Press::Correct(Fix::Mistyped)), &view);
        send(s, Msg::Key(Key::Char(paper)), &view)
    };
    assert_eq!(corrected(&mut s, SHARE_A), Did::default());
    assert_eq!(s.parts().count(Form::Codex32), 0);
    assert_eq!(s.correction.key_mark(), None);
    assert_eq!(corrected(&mut s, SHARE_C).keys, 1, "given to the session");
    assert_eq!(s.parts().count(Form::Codex32), 1);
    assert_eq!(s.correction.key_mark(), Some(Mark::Corrected));
}

/// Invariant: With Make the rest on and too few strings typed, Enter over the empty line and Add key load nothing and keep what is in, for the secret alone and for a share an open vault completes; with the button off again the key loads.
/// Regression: The second Enter loaded the key and closed the form, so the rest of the set was never made.
/// Owner: app
#[test]
fn enter_and_add_key_wait_while_the_rest_is_asked_for() {
    let alone = TestView::device().with_selftest_passed();
    let vault = TestView::device()
        .with_selftest_passed()
        .with_vaults(Box::new(crate::tests::Shelf::of_codex32(SHARE_C)));
    for (view, string) in [(&alone, SECRET), (&vault, SHARE_A)] {
        let mut s = form(view);
        send(&mut s, Msg::Making(More::Rest, 3), view);
        typed(&mut s, string, view);
        for msg in [|| Msg::Key(Key::Enter), || Msg::Press(Press::Recover)] {
            assert_eq!(send(&mut s, msg(), view), Did::default());
        }
        assert_eq!(s.parts().count(Form::Codex32), 1);
        send(&mut s, Msg::Press(Press::More(More::Rest)), view);
        assert_eq!(send(&mut s, Msg::Press(Press::Recover), view).keys, 1);
    }
}

/// Invariant: A stick put in takes a string checked and what was found of it off the form.
/// Regression: The line went and "Checksum holds" stayed with the worksheet, every character of the string, to be opened beside the stick.
/// Owner: app
#[test]
fn a_stick_takes_the_string_checked() {
    let view = TestView::device().with_selftest_passed();
    let mut s = form(&view);
    send(&mut s, Msg::Press(Press::Check(Check::Toggle)), &view);
    typed(&mut s, SHARE_A, &view);
    assert!(found(&s).is_some() && s.checking.sheet().is_some());
    faraday_kernel::AtLock::stick_arrived(&mut s);
    assert!(found(&s).is_none() && s.checking.sheet().is_none() && s.line().is_empty());
}

/// Invariant: The strings of a round the session refuses go with their marks: the one asked for, typed clean after, is not said to be corrected.
/// Regression: The strings were dropped and their marks kept, so a string typed right was drawn as corrected.
/// Owner: app
#[test]
fn a_refused_rounds_marks_go_with_its_strings() {
    use faraday_kernel::session::StringTaken;
    let view = TestView::device().with_selftest_passed();
    let mut s = crate::tests::for_string_c(&view);
    send(&mut s, Msg::Press(Press::Correct(Fix::Tick)), &view);
    let (wrong, paper) = mistyped(SHARE_C);
    typed(&mut s, &wrong, &view);
    send(&mut s, Msg::Press(Press::Correct(Fix::Mistyped)), &view);
    send(&mut s, Msg::Key(Key::Char(paper)), &view);
    assert!(s.correction.key_mark().is_some());
    send(&mut s, Msg::StringTaken(StringTaken::OtherSeed), &view);
    assert_eq!(typed(&mut s, SHARE_C, &view).keys, 1);
    assert_eq!(s.correction.key_mark(), None);
}

/// A string with the header of share A, of another secret.
#[expect(
    clippy::disallowed_methods,
    reason = "a test makes its own string; nothing here is a person's key"
)]
fn other_a() -> String {
    use faraday_bip::codex32::Codex32;
    let secret = Codex32::from_seed(2, *b"name", &[0x5a; 16]).expect("a secret");
    let share = Codex32::parse(SHARE_C).expect("share C");
    let made = Codex32::derive_share(&[secret, share], b'a').expect("a share");
    made.encode().as_str().to_owned()
}

/// Invariant: With Make the rest on, a string put in the place of another at its index waits as one typed does, below the threshold, and goes on with its mark once the threshold is in.
/// Regression: Replace asked only whether the strings make the key, so with an open vault's string it loaded and the rest was never made.
/// Owner: app
#[test]
fn a_string_put_in_anothers_place_waits_for_the_rest_too() {
    let view = TestView::device()
        .with_selftest_passed()
        .with_vaults(Box::new(crate::tests::Shelf::of_codex32(SHARE_C)));
    let mut s = form(&view);
    send(&mut s, Msg::Making(More::Rest, 3), &view);
    assert_eq!(typed(&mut s, &other_a(), &view), Did::default());
    send(&mut s, Msg::Press(Press::Correct(Fix::Tick)), &view);
    let (wrong, paper) = mistyped(SHARE_A);
    typed(&mut s, &wrong, &view);
    send(&mut s, Msg::Press(Press::Correct(Fix::Mistyped)), &view);
    send(&mut s, Msg::Key(Key::Char(paper)), &view);
    assert!(s.clash.is_some());
    assert_eq!(
        send(&mut s, Msg::Press(Press::Replace), &view),
        Did::default()
    );
    let strings = vec![SHARE_A.to_owned(), SECRET.to_owned()];
    let did = typed(&mut s, SECRET, &view);
    let more = Some((true, 3, strings, Some(Mark::Corrected)));
    assert_eq!((did.keys, did.more), (0, more));
}
