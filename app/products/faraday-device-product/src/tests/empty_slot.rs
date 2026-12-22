//! Add a key on the row of a wallet too few of whose keys are here, from presses.

use faraday_port::event::{Input, Key};
use faraday_present::{Pressed as _, SessionPress as S};
use faraday_strings::EN;

use super::restore_load_wallet::{answer_the_vault_question, on_files_with, restore};
use super::restore_slot::onward;
use super::stick_return::{on_add_a_key, to_home, to_tools};
use super::{Run, files_press, has, session_press};

/// A window wide enough for the session pane.
const WIDE: (u16, u16, u16) = (1366, 768, 96);

/// The wallet's first key.
const FIRST: &str = "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about ";

/// A 2 of 2 of [`FIRST`] (73c5da0a) and `ORDINARY` (bf459b98).
const BOTH: &str = "wsh(sortedmulti(2,[73c5da0a/48h/0h/0h/2h]xpub6DkFAXWQ2dHxq2vatrt9qyA3bXYU4ToWQwCHbf5XB2mSTexcHZCeKS1VZYcPoBd5X8yVcbXFHJR9R8UCVpt82VX1VhR28mCyxUFL4r6KFrf/<0;1>/*,[bf459b98/48h/0h/1h/2h]xpub6FQezqvpgNUXX9wRvk37K6g5dwYsmZPxFg5uYGtpz35WdL86WkZCjnm8kmZLAe1vLBPdKMFChtToM8dMJyN6wMJHCBYHbwTnTuL547nv6Me/<0;1>/*))";

fn add_a_key(run: &mut Run) {
    run.touch_where(|p| matches!(session_press(p), Some(S::AddKey(_))));
    run.rest();
    let entry = faraday_device::anchor(faraday_device::Page::Keys(faraday_keys_area::Page::Entry));
    assert_eq!(run.page(), (entry.scope, entry.n), "{:?}", run.texts());
}

fn typed_and_added(run: &mut Run, words: &str) {
    for c in words.chars() {
        run.input(Input::Key(Key::Char(c)));
    }
    run.rest();
    run.bring_where(|p| p.kind() == "faraday-add-key.Add");
    run.rest();
}

fn says(run: &Run, what: &str) -> bool {
    run.texts().join(" ").contains(what)
}

/// Invariant: With both keys of a 2 of 2 missing, Add a key on its row takes either and comes back to Home. With one left, the button on Tools names that key and refuses the other of the wallet's; Back is on Tools, a plain Add a key names no key, and the right key loads and comes back to Tools, where the wallet's row has no button any more.
/// Regression: The button opened plain Add a key, so any key loaded with nothing said; or what it asked for stayed after Back, or the person ended on another page.
/// Owner: app
#[test]
fn a_wallet_short_of_one_key_asks_for_that_key() {
    let mut run = on_files_with(WIDE, "both.txt", BOTH);
    run.watch_text();
    run.touch_where(files_press(|f| {
        matches!(f, faraday_files_area::FilesPress::Menu(_))
    }));
    run.touch_where(files_press(|f| {
        matches!(
            f,
            faraday_files_area::FilesPress::Offer(faraday_files_area::Offer::LoadWallet(_))
        )
    }));
    for _ in 0..5 {
        run.rest();
    }
    answer_the_vault_question(&mut run);
    let not_here = restore(faraday_restore::Press::NotHere);
    for _ in 0..2 {
        run.scroll_to(&not_here);
        assert!(has(&run, &not_here));
        run.touch(&not_here);
        run.rest();
    }
    onward(&mut run);
    run.hold(&restore(faraday_restore::Press::Confirm));
    run.rest();

    to_home(&mut run);
    run.rest();
    let home = run.page();
    add_a_key(&mut run);
    assert!(
        says(&run, EN.entry_add_a_key) && !says(&run, "Add a key \u{b7}"),
        "either key: {:?}",
        run.texts()
    );
    typed_and_added(&mut run, super::ORDINARY);
    assert_eq!(run.page(), home, "{:?}", run.texts());

    to_tools(&mut run);
    run.rest();
    let tools = run.page();
    add_a_key(&mut run);
    assert!(says(&run, "Add a key \u{b7} 73c5da0a"), "{:?}", run.texts());
    typed_and_added(&mut run, super::ORDINARY);
    assert!(says(&run, "bf459b98: not 73c5da0a"), "{:?}", run.texts());
    run.input(Input::Back);
    run.rest();
    assert_eq!(run.page(), tools, "Back");

    on_add_a_key(&mut run);
    assert!(
        says(&run, EN.entry_add_a_key) && !says(&run, "Add a key \u{b7}"),
        "plain: {:?}",
        run.texts()
    );
    run.input(Input::Back);
    run.rest();

    add_a_key(&mut run);
    typed_and_added(&mut run, FIRST);
    assert_eq!(run.page(), tools, "{:?}", run.texts());
    assert!(!run.draws_where(|p| matches!(session_press(p), Some(S::AddKey(_)))));
}
