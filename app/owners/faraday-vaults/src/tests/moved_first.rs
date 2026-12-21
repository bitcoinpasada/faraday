//! An item moved from one open vault to another is in no file until the target is sealed
//! (`docs/VAULT.md` §7.2): the original is not sealed alone before it.

use faraday_app_test::{TestView, seen, with_show};
use faraday_kernel::{Feature, Line};
use faraday_port::event::{Key, KeyBy, Typed};
use faraday_strings::EN;
use faraday_text::Text;
use faraday_vault_contents::Press as P;

use crate::tests::{contents, start, two_vaults};
use crate::{Msg, State, Vaults};

/// Sends `msg` and all it leads to; what the notes say.
fn drive(state: &mut State, msg: Msg, cx: &faraday_kernel::Ctx<'_>) -> Vec<String> {
    let mut said = Vec::new();
    let mut queue = std::collections::VecDeque::from([msg]);
    while let Some(m) = queue.pop_front() {
        let fx = seen(Vaults::update(state, m, cx));
        with_show(|show| {
            said.extend(fx.notes.iter().map(|n| match n.words(show) {
                Line::Fixed(t) => t.to_owned(),
                Line::Filled(t) => t.as_str().to_owned(),
            }));
        });
        queue.extend(fx.thens);
    }
    said
}

/// Invariant: a new passphrase saved on a vault an item was moved out of, the target not sealed yet, seals nothing: the vault stays open with the change, and the target to lock first is named.
/// Regression: the original was sealed at once without the item while the target's file did not hold it, so a power-off lost the key moved.
/// Owner: app
#[test]
fn a_new_passphrase_waits_for_the_vault_an_item_was_moved_to() {
    let view = TestView::device().with_selftest_passed().with_seeded();
    let cx = view.ctx();
    let mut state = start(&view);
    let (a, b, _) = two_vaults(&view, &mut state);
    for p in [P::MoveTo, P::CopyPick(0), P::CopyGo, P::ChangePassphrase] {
        let _ = drive(&mut state, contents(p), &cx);
    }
    assert!(state.contents.sheet_is_up(), "Change passphrase is up");
    let key = |key| {
        contents(P::RekeyKey(Typed {
            key,
            by: KeyBy::Hardware,
        }))
    };
    // Enter in the first box goes on to the second.
    let twice = ["a new passphrase", "a new passphrase"];
    for (n, phrase) in twice.iter().enumerate() {
        if n > 0 {
            let _ = drive(&mut state, key(Key::Enter), &cx);
        }
        for c in phrase.chars() {
            let _ = drive(&mut state, key(Key::Char(c)), &cx);
        }
    }
    let said = drive(&mut state, contents(P::RekeySave), &cx);
    // Both vaults made for the test are labelled "t".
    let line = Text::fill(EN.vault_moved_lock_first, &["t"]);
    assert_eq!(said, [line.as_str()]);
    assert!(!state.seal.sealing());
    let open: Vec<_> = state.open.each().iter().map(|o| o.id).collect();
    assert_eq!(open, [a, b]);
    assert!(state.open.store.rekeyed(a), "the next seal writes it");
}
