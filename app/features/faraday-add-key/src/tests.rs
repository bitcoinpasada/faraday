//! Add a key's rules: the words typed must be on the list and make a mnemonic before a key is
//! sent, every way of adding meets the refusals, a share set is ready only at its threshold, a
//! key already loaded is refused with its text, and a lock leaves nothing typed.

use faraday_app_test::{TestView, seen};
use faraday_kernel::{AtLock, Feature};
use faraday_port::event::Key;

use faraday_forms::Form;
use faraday_pass_field as pass;
use faraday_text::secret::SecretText;

use crate::{AddKey, Msg, Press, Refusal, State};

fn type_text(state: &mut State, text: &str) {
    let view = TestView::device();
    for c in text.chars() {
        let _ = AddKey::update(state, Msg::Key(Key::Char(c)), &view.ctx());
    }
}

const SHARE_A: &str = "ms12namea320zyxwvutsrqpnmlkjhgfedcaxrpp870hkkqrm";
const SHARE_C: &str = "ms12namecacdefghjklmnpqrstuvwxyz023ftr2gdzmpy6pn";
const OTHER_SEED: &str = "ms10testsxxxxxxxxxxxxxxxxxxxxxxxxxx4nzvca9cmczlw";
const SLIP_A: &str = "shadow pistol academic always adequate wildlife fancy gross oasis cylinder mustang wrist rescue view short owner flip making coding armed";
const SLIP_B: &str = "shadow pistol academic acid actress prayer class unknown daughter sweater depict flip twice unkind craft early superior advocate guest smoking";
const SLIP_OTHER: &str = "humidity disease academic always aluminum jewelry energy woman receiver strategy amuse duckling lying evidence network walnut tactics forget hairy rebound impulse brother survive clothes stadium mailman rival ocean reward venture always armed unwrap";

fn choose(state: &mut State, form: Form, view: &TestView) {
    let press = Press::Ways(faraday_ways_in::Press::Form(form.code()));
    let _ = AddKey::update(state, Msg::Press(press), &view.ctx());
}

fn press(state: &mut State, press: Press, view: &TestView) -> usize {
    seen(AddKey::update(state, Msg::Press(press), &view.ctx()))
        .changes
        .len()
}

fn enter(state: &mut State, view: &TestView) -> usize {
    seen(AddKey::update(state, Msg::Key(Key::Enter), &view.ctx()))
        .changes
        .len()
}

/// Invariant: A lock leaves nothing typed: the words, the passphrase, the line, the parts and a string held in a clash are gone and the state holds nothing.
/// Regression: A lock leaves a typed passphrase, line, part or clash behind, so the next person reads a key's secret on Add a key.
/// Owner: app
#[test]
fn a_lock_leaves_nothing_typed() {
    let view = TestView::device();
    // The words and a passphrase.
    let mut s = State::new();
    type_text(&mut s, "abandon ability ");
    let _ = press(&mut s, Press::Passphrase, &view);
    type_text(&mut s, "p");
    assert!(s.holds().typed);
    s.at_lock();
    assert!(!s.holds().any());
    // A passphrase alone.
    let mut s = State::new();
    let _ = press(&mut s, Press::Passphrase, &view);
    type_text(&mut s, "p");
    assert!(s.holds().typed);
    s.at_lock();
    assert!(!s.holds().any());
    // A line half typed.
    let mut s = State::new();
    choose(&mut s, Form::Codex32, &view);
    type_text(&mut s, "ms12");
    assert!(s.holds().typed);
    s.at_lock();
    assert!(!s.holds().any());
    // Parts taken.
    let mut s = State::new();
    choose(&mut s, Form::Codex32, &view);
    type_text(&mut s, SHARE_A);
    let _ = press(&mut s, Press::Part, &view);
    assert!(s.holds().typed);
    s.at_lock();
    assert!(!s.holds().any());
    // A string held for its answer.
    let mut s = State::new();
    choose(&mut s, Form::Codex32, &view);
    s.clash = Some(crate::state::Clash {
        string: faraday_bip::codex32::Codex32::parse(SHARE_C).unwrap(),
    });
    assert!(s.holds().typed);
    s.at_lock();
    assert!(!s.holds().any());
}

/// Invariant: A word that is not on the list is refused with its place, and no key is sent.
/// Regression: Words go to the session unchecked, so a typo is worded as a bad checksum.
/// Owner: app
#[test]
fn a_word_not_on_the_list_sends_no_key() {
    let view = TestView::device().with_selftest_passed();
    let mut s = State::new();
    type_text(&mut s, "abandon zzzz ");
    let fx = AddKey::update(&mut s, Msg::Press(Press::Add), &view.ctx());
    assert!(seen(fx).changes.is_empty(), "no change went to the session");
    assert!(s.problem.is_some());
}

const ABANDON: &str = "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about ";

/// Invariant: Twelve words on the list whose checksum fails send no key, and the refusal is the mnemonic's; the same words with the right last word send one change to the session.
/// Regression: A mnemonic that fails its checksum is sent to the session, which words the refusal as an unreadable key.
/// Owner: app
#[test]
fn only_words_that_check_are_sent() {
    let view = TestView::device().with_selftest_passed();
    let mut s = State::new();
    type_text(&mut s, &ABANDON.replace("about ", "abandon "));
    let fx = AddKey::update(&mut s, Msg::Press(Press::Add), &view.ctx());
    assert!(seen(fx).changes.is_empty());
    assert!(matches!(
        s.problem,
        Some(crate::state::Problem::Mnemonic(_))
    ));
    let mut s = State::new();
    type_text(&mut s, ABANDON);
    let fx = AddKey::update(&mut s, Msg::Press(Press::Add), &view.ctx());
    assert_eq!(seen(fx).changes.len(), 1);
    assert!(s.adding());
}

/// Invariant: Where the passphrase is typed twice, the key waits while the two differ and is added once they agree.
/// Regression: Add key goes on with two different passphrases, so a typo makes another key with no way to see it.
/// Owner: app
#[test]
fn the_key_waits_while_the_passphrases_differ() {
    let view = TestView::device().with_selftest_passed();
    let mut s = State::new();
    let ctx = view.ctx();
    let _ = pass::update(
        &mut s.pass,
        pass::Msg::FillFirst(SecretText::of("one")),
        &ctx,
    );
    let _ = pass::update(
        &mut s.pass,
        pass::Msg::FillAgain(SecretText::of("two")),
        &ctx,
    );
    let add = Msg::Press(Press::Add);
    assert!(matches!(
        AddKey::refuses(&s, &add, &ctx.view),
        Some(Refusal::Differ)
    ));
    let _ = pass::update(
        &mut s.pass,
        pass::Msg::FillAgain(SecretText::of("one")),
        &ctx,
    );
    assert!(AddKey::refuses(&s, &add, &ctx.view).is_none());
}

/// Invariant: A SLIP-39 or codex32 set is ready only at its threshold, and a string or share of another seed is refused.
/// Regression: A set is ready below its threshold, so Add key is offered and the person meets the session's wording of a refusal instead of the screen's own.
/// Owner: app
#[test]
fn a_set_is_ready_only_at_its_threshold() {
    // SLIP-39's 2-of-3 vector.
    let mut p = crate::Parts::default();
    assert!(!p.ready(Form::Slip39));
    assert!(p.add_slip39(SLIP_A).is_ok());
    assert!(!p.ready(Form::Slip39), "one share of two");
    assert!(p.add_slip39(SLIP_OTHER).is_err(), "a share of another set");
    assert!(!p.ready(Form::Slip39));
    assert!(p.add_slip39(SLIP_B).is_ok());
    assert!(p.ready(Form::Slip39));
    // BIP 93's k=2 vector.
    let mut p = crate::Parts::default();
    assert!(p.add_codex32(SHARE_A).is_ok());
    assert!(!p.ready(Form::Codex32), "one string of two");
    assert!(
        p.add_codex32(OTHER_SEED).is_err(),
        "a string of another seed"
    );
    assert!(!p.ready(Form::Codex32));
    assert!(p.add_codex32(SHARE_C).is_ok());
    assert!(p.ready(Form::Codex32));
    // A secret is the key at once.
    let mut p = crate::Parts::default();
    assert!(p.add_codex32(OTHER_SEED).is_ok());
    assert!(p.ready(Form::Codex32));
}

/// Invariant: Keys load only once the self-test has passed: Add key is refused before it.
/// Regression: Add key goes through before the self-test, so a key is loaded on a device that has not checked itself.
/// Owner: app
#[test]
fn add_key_is_refused_before_the_self_test() {
    let view = TestView::device();
    let ctx = view.ctx();
    let s = State::new();
    assert!(matches!(
        AddKey::refuses(&s, &Msg::Press(Press::Add), &ctx.view),
        Some(Refusal::SelfTest)
    ));
}

/// Invariant: Every way of adding a key meets the refusals of the buttons: Enter on the grid before the self-test, on the xprv line, and on the string that completes a codex32 set send no key.
/// Regression: A hardware Enter skips the refusals, so a key is loaded on a device that has not checked itself.
/// Owner: app
#[test]
fn enter_before_the_self_test_sends_no_key() {
    let view = TestView::device();
    let mut s = State::new();
    type_text(&mut s, ABANDON);
    assert_eq!(enter(&mut s, &view), 0, "the grid");
    assert!(!s.adding());
    let mut s = State::new();
    choose(&mut s, Form::Xprv, &view);
    type_text(&mut s, "xprv9s21ZrQH143K");
    assert_eq!(enter(&mut s, &view), 0, "the xprv line");
    let mut s = State::new();
    choose(&mut s, Form::Codex32, &view);
    type_text(&mut s, OTHER_SEED);
    assert_eq!(enter(&mut s, &view), 0, "the string that completes the set");
    assert!(!s.adding());
    // Once the self-test has passed the same Enter sends the key.
    let view = TestView::device().with_selftest_passed();
    let mut s = State::new();
    type_text(&mut s, ABANDON);
    assert_eq!(enter(&mut s, &view), 1);
}

/// Invariant: Enter in the passphrase pair sends no key while the repeat differs, and none while a hardware-typed passphrase's eye has not been opened.
/// Regression: Enter in the repeat adds the key past the pair, so a typo in the passphrase makes another key with no way to see it.
/// Owner: app
#[test]
fn enter_in_the_pair_sends_no_key_until_it_agrees() {
    let view = TestView::device().with_selftest_passed();
    // The repeat left empty.
    let mut s = State::new();
    type_text(&mut s, ABANDON);
    let _ = press(&mut s, Press::Passphrase, &view);
    type_text(&mut s, "one");
    assert_eq!(enter(&mut s, &view), 0, "Enter moves to the repeat");
    assert_eq!(enter(&mut s, &view), 0, "the repeat is empty");
    // The repeat differing.
    type_text(&mut s, "two");
    assert_eq!(enter(&mut s, &view), 0, "the repeat differs");
    // Agreeing, but typed on a hardware keyboard with the eye never opened.
    let mut s = State::new();
    type_text(&mut s, ABANDON);
    let _ = press(&mut s, Press::Passphrase, &view);
    type_text(&mut s, "one");
    let _ = enter(&mut s, &view);
    type_text(&mut s, "one");
    assert_eq!(enter(&mut s, &view), 0, "the eye is unopened");
}

/// Invariant: Add share that completes a codex32 set makes the key, and Replace that completes it does the same.
/// Regression: Add share at the threshold leaves the key unmade, so the next string meets the session's share-count refusal.
/// Owner: app
#[test]
fn add_share_at_the_threshold_makes_the_key() {
    let view = TestView::device().with_selftest_passed();
    let mut s = State::new();
    choose(&mut s, Form::Codex32, &view);
    type_text(&mut s, SHARE_A);
    assert_eq!(press(&mut s, Press::Part, &view), 0, "one string of two");
    type_text(&mut s, SHARE_C);
    assert_eq!(press(&mut s, Press::Part, &view), 1, "the second makes it");
    assert!(s.adding());
}

/// Invariant: A key already loaded that came by a form other than words is refused with its text, and the words path takes it as given.
/// Regression: Every form takes a loaded key as given, so the form resets without a word where a refusal is owed.
/// Owner: app
#[test]
fn a_key_loaded_already_is_refused_except_for_words() {
    let view = TestView::device().with_selftest_passed();
    let fp = faraday_bip::keys::Fingerprint([1, 2, 3, 4]);
    let dup = || Msg::Added(Err(faraday_keys::Refusal::Duplicate(fp)));
    let mut s = State::new();
    choose(&mut s, Form::Xprv, &view);
    type_text(&mut s, "xprv9s21ZrQH143K");
    assert_eq!(enter(&mut s, &view), 1);
    let fx = seen(AddKey::update(&mut s, dup(), &view.ctx()));
    assert!(fx.outs.is_empty());
    assert!(matches!(
        s.problem,
        Some(crate::state::Problem::Keys(
            faraday_keys::Refusal::Duplicate(_)
        ))
    ));
    let mut s = State::new();
    type_text(&mut s, ABANDON);
    assert_eq!(enter(&mut s, &view), 1);
    let fx = seen(AddKey::update(&mut s, dup(), &view.ctx()));
    assert_eq!(fx.outs.len(), 1);
}

/// Invariant: Add a key asks the passphrase twice wherever no check of a wallet, slot or fingerprint stands behind it, and a begin for a wanted fingerprint is refused.
/// Regression: A restore asks the passphrase once with nothing to check it, so a typo loads a key of another fingerprint.
/// Owner: app
#[test]
fn a_passphrase_is_asked_twice_until_a_check_exists() {
    let view = TestView::device();
    let restore = crate::state::Begin {
        back: crate::state::Back::Restore,
        ..crate::state::Begin::add_a_key()
    };
    let mut s = State::new();
    let _ = AddKey::update(&mut s, Msg::Begin(restore), &view.ctx());
    assert!(s.pair());
    let wanted = crate::state::Begin {
        wanted: Some(faraday_bip::keys::Fingerprint([1, 2, 3, 4])),
        ..crate::state::Begin::add_a_key()
    };
    assert!(matches!(
        AddKey::refuses(&s, &Msg::Begin(wanted), &view.ctx().view),
        Some(Refusal::Unchecked)
    ));
}
