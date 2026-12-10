//! A key's name, read by the places that name a key: Settings' Remove every key list, a key's line
//! in the session pane's Keys and a key named alone (`KeyInfo::display_name`) agree on which keys
//! have a name of their own.

use faraday_app_test::TestView;
use faraday_strings::EN;
use faraday_testkit::TestSeed;

const ABOUT: &str =
    "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";
/// ABOUT's master fingerprint.
const FP: &str = "73c5da0a";

fn named(name: &'static str) -> TestView {
    TestView::device().with_key(TestSeed { name, words: ABOUT })
}

/// The Remove every key list's line, the pane's key line and the name alone, for the one key.
fn read(view: &TestView) -> (String, String, String) {
    view.showing(|v, _| {
        let key = v.session.keys().all().next().expect("one key").clone();
        let list = crate::lock_read::keys(v, &EN);
        let line = crate::pick::key_line(&key, &[], &EN);
        (
            list[0].line.as_str().to_owned(),
            line.as_str().to_owned(),
            key.display_name().as_str().to_owned(),
        )
    })
}

/// Invariant: A key whose name is its own fingerprint, in any case or with spaces about it, or that has no name, has no name of its own in every place that names a key; a name with spaces about it is the name trimmed in all of them.
/// Regression: Five places each decided "has a name" their own way: the pane and the loose key row showed `73C5DA0A` as a name, the Remove every key list called the same key "Seed 73c5da0a", and a name with spaces about it was shown with them in some places and not others.
/// Owner: app
#[test]
fn a_key_named_by_its_fingerprint_has_no_name_of_its_own_anywhere() {
    let (list, line, alone) = read(&named(""));
    assert!(list.starts_with(&format!("Seed {FP}")), "{list:?}");
    assert_eq!(alone, FP);
    for label in ["73C5DA0A", "  73c5da0a ", "73c5DA0a"] {
        assert_eq!(
            read(&named(label)),
            (list.clone(), line.clone(), alone.clone()),
            "{label:?}"
        );
    }
    let (list, line, alone) = read(&named("  Savings "));
    assert!(list.starts_with("Savings"), "{list:?}");
    assert!(line.starts_with("Savings \u{b7} "), "{line:?}");
    assert_eq!(alone, "Savings");
}
