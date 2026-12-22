//! Whether the key a passphrase makes is new to the session.

use super::*;

/// Invariant: The answer to a key added with a passphrase says it is new where this change added it, and not where the session held it already or only its fingerprint was asked.
/// Regression: The part that asked cannot tell a passphrase that is written nowhere from one typed for a key loaded before, so it holds neither for its backup, or both.
/// Owner: app
#[test]
fn a_key_added_with_a_passphrase_is_new_once() {
    use faraday_kernel::session::PassphraseThen::{Add, Fingerprint};
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = started(&view);
    let _ = add_words(&mut state, &cx, 1);
    let plain = loaded_fingerprint(&state);
    let mut ask = |n, then| {
        let made = with_passphrase(&mut state, &cx, n, plain, "a", then);
        let made = made.unwrap_or_else(|_| panic!("the passphrase makes a key"));
        (made.new, made.key)
    };
    assert_eq!(ask(2, Fingerprint), (false, None));
    let (new, key) = ask(3, Add);
    assert!(new && key.is_some());
    assert_eq!(ask(4, Add), (false, key), "held already");
}
