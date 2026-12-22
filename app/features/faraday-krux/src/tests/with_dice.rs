//! The passphrase made with dice: what the words fill, and that Make is not there meanwhile.

use faraday_app_test::TestView;
use faraday_kernel::{Onward, StepFlow};
use faraday_pass_field::Msg as PassMsg;
use faraday_text::secret::SecretText;

use super::{button_press, drawn, forward, give, on_make, press};
use crate::{Field, Own, Slot};

/// Invariant: The words the dice made fill the passphrase and its repeat, in Practice the public passphrase in their place, and rolls that made no word leave the passphrase as it was.
/// Regression: The words fill one box, so Make stays refused, or a rolled secret is kept in Practice, which makes none.
/// Owner: app
#[test]
fn rolled_words_fill_the_passphrase() {
    for (v, words, want) in [
        (TestView::device(), "abacusabacus", "abacusabacus"),
        (TestView::device(), "", "one"),
        (TestView::demo(), "abacusabacus", faraday_pass_field::SAMPLE),
    ] {
        let v = v.with_selftest_passed();
        let mut k = on_make(&v);
        let dice = button_press(&k, &v, faraday_strings::EN.kef_form_dice);
        let _ = press(&mut k, &v, dice);
        let _ = give(&mut k, &v, Own::Rolled(SecretText::of(words)));
        assert!(!k.inner().dice_open());
        assert!(k.inner().pass(Slot::Make).ready(), "both boxes agree");
        assert_eq!(k.inner().pass(Slot::Make).secret().as_str(), want);
    }
}

/// Invariant: The strength the dice entry reads counts the rounds only where Make takes them: a count it refuses, over or under its range, adds nothing.
/// Regression: Ten million rounds typed add bits no code can be sealed with, and a passphrase is chosen by that figure.
/// Owner: app
#[test]
fn rounds_make_refuses_add_no_strength() {
    let v = TestView::device().with_selftest_passed();
    let mut k = on_make(&v);
    assert!(k.inner().cost_bits() > 0.0);
    for refused in ["9999999", "500001", "9999", ""] {
        let typed = faraday_text_field::Msg::Fill(SecretText::of(refused));
        let _ = give(&mut k, &v, Own::Field(Field::Rounds, typed));
        assert!(k.inner().cost_bits() <= 0.0, "{refused}");
    }
}

/// Invariant: While the dice entry stands on the card the passphrase typed before is neither drawn nor typed into, and Make is not offered and makes nothing.
/// Regression: Continue seals under the old passphrase while the person is rolling a new one.
/// Owner: app
#[test]
fn make_waits_while_the_dice_are_out() {
    let v = TestView::device().with_selftest_passed();
    let mut k = on_make(&v);
    let dice = button_press(&k, &v, faraday_strings::EN.kef_form_dice);
    let _ = press(&mut k, &v, dice);
    assert!(drawn(&k, &v).is_empty());
    assert!(matches!(
        StepFlow::onward(k.inner(), &v.ctx().view),
        Onward::Hidden
    ));
    assert!(forward(&mut k, &v).changes.is_empty());
    let typed = Own::Pass(Slot::Make, PassMsg::Fill(SecretText::of("two")));
    let _ = give(&mut k, &v, typed);
    assert_eq!(k.inner().pass(Slot::Make).secret().as_str(), "one");
}
