//! Add a key's rules: the words typed must be on the list and make a mnemonic before a key is
//! sent, the passphrase typed twice gates the add, a share set is ready only at its threshold, and
//! a lock leaves nothing typed.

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

/// Invariant: A lock leaves nothing typed: the words, the line, the parts and the passphrase are gone and the state holds nothing.
/// Regression: A lock leaves the typed words on Add a key, so the next person reads a key's words.
/// Owner: app
#[test]
fn a_lock_leaves_nothing_typed() {
    let mut s = State::new();
    type_text(&mut s, "abandon ability ");
    assert!(s.holds().typed);
    s.at_lock();
    assert!(!s.holds().any());
}

/// Invariant: A word that is not on the list is refused with its place, and no key is sent.
/// Regression: Words go to the session unchecked, so a typo is worded as a bad checksum.
/// Owner: app
#[test]
fn a_word_not_on_the_list_sends_no_key() {
    let view = TestView::device();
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
    let view = TestView::device();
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

/// Invariant: A SLIP-39 or Seed XOR set is ready only at its threshold, and a codex32 secret is ready at once.
/// Regression: A set is put together with fewer parts than it needs, so a wrong key is made from it.
/// Owner: app
#[test]
fn a_set_is_ready_only_at_its_threshold() {
    let mut p = crate::Parts::default();
    assert!(!p.ready(Form::Xor));
    assert!(!p.ready(Form::Slip39));
    // BIP 93's first test vector: a secret, which is the key at once.
    assert!(
        p.add_codex32("ms10testsxxxxxxxxxxxxxxxxxxxxxxxxxx4nzvca9cmczlw")
            .is_ok()
    );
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
