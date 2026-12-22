//! What a caller of `Text` notices.

use faraday_text::secret::SecretText;
use faraday_text::{Num, Text};

/// Invariant: A template's places are filled in order, one with nothing for it is left out, and what is over is not used.
/// Regression: The text after a place is taken from the wrong byte, or a line of the screen shows its empty braces.
/// Owner: domain
#[test]
fn a_template_is_filled_in_order() {
    let cases: [(&str, &[&str], &str); 5] = [
        ("Word {} of {}", &["7", "12"], "Word 7 of 12"),
        ("no placeholder", &["x"], "no placeholder"),
        ("{} and {}", &["a"], "a and "),
        ("{}{}{}", &["ä", "", "€"], "ä€"),
        ("{}", &["a", "spare"], "a"),
    ];
    for (template, args, want) in cases {
        assert_eq!(Text::fill(template, args), want);
    }
}

/// Invariant: A number is written with every digit, up to the largest and down to the smallest.
/// Regression: The digits have room for 19, or a sign is taken off the smallest number, which has no positive.
/// Owner: domain
#[test]
fn a_number_is_written_whole_at_its_limits() {
    assert_eq!(&*Text::num(0), "0");
    assert_eq!(&*Text::num(u64::MAX), "18446744073709551615");
    assert_eq!(&*Text::int(-1), "-1");
    assert_eq!(&*Text::int(i64::MIN), "-9223372036854775808");
}

/// Invariant: Each place a text is changed at is changed once, from its start, and the rest is kept.
/// Regression: The text between two changes is taken from the wrong byte, or a change is looked for in what was just written.
/// Owner: domain
#[test]
fn a_replacement_changes_each_place_and_keeps_the_rest() {
    for (s, from, to, want) in [
        ("a b c", " ", "\u{a0}", "a\u{a0}b\u{a0}c"),
        ("m/0h/1h", "h", "hh", "m/0hh/1hh"),
        ("none", "x", "y", "none"),
        ("aaa", "aa", "b", "ba"),
        ("x", "", "y", "x"),
    ] {
        assert_eq!(Text::replaced(s, from, to), want);
    }
}

/// Invariant: A text, a secret one or a number printed for a log says how long it is and none of what it holds.
/// Regression: The type derives its debug text, so a log or a panic's message shows a passphrase.
/// Owner: domain
#[test]
fn what_is_printed_for_a_log_holds_none_of_the_text() {
    let held = "7391";
    for printed in [
        format!("{:?}", Text::of(held)),
        format!("{:?}", SecretText::of(held)),
        format!("{:?}", Num::from_u64(7391)),
    ] {
        assert!(!printed.contains(held), "{printed}");
        assert!(printed.contains('4'), "{printed}");
    }
}
