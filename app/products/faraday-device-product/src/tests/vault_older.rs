//! An older copy of a vault on unlock, by drawn presses (VAULT §11): a copy whose seal count is
//! lower than one seen since power-on stops at **Open this copy?**, never refused; Keep locked
//! and Escape close it unread, and Open opens it.

#![cfg(test)]

use std::path::Path;
use std::sync::Arc;

use faraday_fixture_adapters::Fixtures;
use faraday_pass_field::{Press as PassPress, Which};
use faraday_port::event::{Input, Key};
use faraday_runtime::{Runtime, Workers};

use super::{Contents, NoWake, Run, contents};
use crate::{AppPress, Device, Press};

fn anchor(n: usize) -> (&'static str, u32) {
    let a = faraday_vaults::ANCHORS[n];
    (a.scope, a.n)
}

/// The product on the small panel with the test vault in the Inbox as a stick brings it, and
/// the session's randomness given, at the vault list.
fn with_a_stick_copy() -> Run {
    let mut fixtures = Fixtures::device(Path::new(""));
    fixtures.display_of(480, 640, 286);
    fixtures.randomness([7; 32]);
    fixtures.carrying(faraday_port::storage::Carry {
        inbox: vec![(
            faraday_text::Text::of("test.kdbx"),
            faraday_port::bytes::Bytes::new(faraday_testkit::test_vault().unwrap_or_default()),
        )],
        outbox: Vec::new(),
        kept: Vec::new(),
    });
    let runtime = Runtime::new(Device, Arc::new(NoWake), Workers::Inline);
    let mut run = Run {
        runtime,
        fixtures,
        last: Vec::new(),
        size: (1024, 600),
    };
    run.settle();
    run.watch_text();
    run.touch(&Press::App(AppPress::Device(faraday_device::Press::Home(
        faraday_home::Press::Place(faraday_home::Place::Vaults),
    ))));
    run.rest();
    run
}

fn unlock_press(p: &Press) -> bool {
    matches!(
        p,
        Press::Vaults(faraday_vaults::Press::Unlock(
            faraday_vault_unlock::Press::Unlock
        ))
    )
}

fn unlock_is(is: impl Fn(&faraday_vault_unlock::Press) -> bool) -> impl Fn(&Press) -> bool {
    move |p| matches!(p, Press::Vaults(faraday_vaults::Press::Unlock(u)) if is(u))
}

/// The vault files the list offers to open, as drawn.
fn listed(run: &Run) -> Vec<Press> {
    assert_eq!(run.page(), anchor(0), "the vault list is up");
    run.runtime
        .hits()
        .iter()
        .filter(|h| {
            matches!(
                h.press,
                Press::Vaults(faraday_vaults::Press::List(
                    faraday_vault_list::Press::Open(_)
                ))
            )
        })
        .map(|h| h.press.clone())
        .collect()
}

/// `copy` opened from the list and Unlock pressed with `passphrase`.
fn try_copy(run: &mut Run, copy: &Press, passphrase: &str) {
    run.touch(copy);
    assert_eq!(run.page(), anchor(1));
    run.typed(passphrase);
    run.touch_where(unlock_press);
    run.rest();
}

/// The stick's copy opened, its passphrase changed (a seal one count higher, which the session
/// now has seen), and Back from that copy's Unlock to the list: the stick's copy is now older
/// than the one sealed beside it.
fn sealed_once_more() -> Run {
    let mut run = with_a_stick_copy();
    let copies = listed(&run);
    assert_eq!(copies.len(), 1);
    try_copy(&mut run, &copies[0], "test vault");
    run.touch_where(contents(|c| matches!(c, Contents::LoadNotNow)));
    run.touch_where(contents(|c| matches!(c, Contents::ChangePassphrase)));
    for which in [Which::First, Which::Again] {
        run.touch_where(contents(move |c| {
            *c == Contents::RekeyPass(PassPress::Box(which))
        }));
        run.typed("a new passphrase");
    }
    run.touch_where(contents(|c| matches!(c, Contents::RekeySave)));
    run.rest();
    assert_eq!(
        run.page(),
        anchor(1),
        "the copy sealed is unlocked once (F301)"
    );
    run.touch_where(unlock_is(|u| *u == faraday_vault_unlock::Press::Back));
    run.rest();
    run
}

fn asks(run: &Run) -> bool {
    run.draws_where(unlock_is(|u| *u == faraday_vault_unlock::Press::OlderOpen))
}

/// The stick's copy, older now, opened from the list with its own passphrase: the press that
/// brings **Open this copy?**. The copy sealed refuses that passphrase and asks nothing.
fn the_older_copy(run: &mut Run) -> Press {
    let copies = listed(run);
    assert_eq!(copies.len(), 2, "the stick's copy and the copy sealed");
    let mut asked = Vec::new();
    for copy in &copies {
        try_copy(run, copy, "test vault");
        if asks(run) {
            asked.push(copy.clone());
            run.touch_where(unlock_is(|u| *u == faraday_vault_unlock::Press::OlderKeep));
            run.rest();
        } else {
            assert_eq!(
                run.page(),
                anchor(1),
                "the copy sealed refuses the old passphrase"
            );
            run.touch_where(unlock_is(|u| *u == faraday_vault_unlock::Press::Back));
            run.rest();
        }
    }
    assert_eq!(asked.len(), 1, "one copy, the older, is asked about");
    asked.remove(0)
}

/// Invariant: a copy of a vault sealed fewer times than one seen since power-on stops at Open this copy?, naming the vault and the counts; Keep locked closes it unread (its contents never shown) and leaves the list, and the same copy asks again; Open opens it.
/// Regression: an older copy put back on a stick opened with no word, so a vault rolled back (a seed removed since put back, a backup marked done shown as not done) was taken for the newest; a copy from another line was not asked about (main ca3ca4251).
/// Owner: app
#[test]
fn an_older_copy_is_asked_about_and_keep_locked_leaves_it_unread() {
    let mut run = sealed_once_more();
    let older = the_older_copy(&mut run);
    assert_eq!(run.page(), anchor(0), "Keep locked lands on the list");
    try_copy(&mut run, &older, "test vault");
    assert!(asks(&run), "the copy kept locked asks again");
    let texts = run.texts();
    let line = faraday_strings::EN.vault_seals_older;
    let lead = &line[..line.find("{}").unwrap_or(line.len())];
    assert!(
        texts.iter().any(|t| t.contains(lead.trim_end())),
        "the dialog says why: {texts:?}"
    );
    assert!(
        !run.draws_where(contents(|_| true)),
        "nothing of the copy is shown under the question"
    );
    run.touch_where(unlock_is(|u| *u == faraday_vault_unlock::Press::OlderOpen));
    run.rest();
    if run.draws_where(contents(|c| matches!(c, Contents::LoadNotNow))) {
        run.touch_where(contents(|c| matches!(c, Contents::LoadNotNow)));
    }
    assert_eq!(run.page(), anchor(2), "Open opens the older copy");
}

/// Invariant: under Open this copy? Escape is Keep locked: the copy closes unread and asks again when opened; Enter does not open it, and the dialog is all that takes a press.
/// Regression: a key under the question opened the older copy, or left it held open in the store with the question gone.
/// Owner: app
#[test]
fn escape_keeps_an_older_copy_locked_and_enter_does_not_open_it() {
    let mut run = sealed_once_more();
    let older = the_older_copy(&mut run);
    try_copy(&mut run, &older, "test vault");
    assert!(asks(&run));
    assert!(
        !run.draws_where(unlock_is(|u| *u == faraday_vault_unlock::Press::Unlock)),
        "the page under the question takes no press"
    );
    run.input(Input::Key(Key::Enter));
    run.rest();
    assert!(asks(&run), "Enter does not answer the question");
    run.input(Input::Key(Key::Escape));
    run.rest();
    assert!(!asks(&run), "Escape keeps it locked");
    assert_eq!(run.page(), anchor(0));
    try_copy(&mut run, &older, "test vault");
    assert!(asks(&run), "the copy asks again");
}
