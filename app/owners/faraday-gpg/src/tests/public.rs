//! The public key of the key shown: **Export public key** and **Show as QR** on its page.

use faraday_app_test::seen;
use faraday_kernel::shared::{AnyChange, Done, session};
use faraday_kernel::{FileId, Line, route};
use faraday_keys::gpg::Made;
use faraday_organisms::content::Block;
use faraday_present::Present;

use super::{DAY, Held, THEN, cx_at, held, made};
use crate::{Gpg, Msg, Press, State};

/// The page of `key` in an open vault.
fn shown(key: &Made) -> (Held, State) {
    let h = held(Some(key), None);
    let mut state = State::new();
    let cx = cx_at(&h, Some(THEN + DAY));
    drop(route::<Gpg>(&mut state, Msg::Show(h.id, h.at), &cx));
    (h, state)
}

/// What the page draws: how many codes, and every line of what cannot be had.
fn code_and_lost(h: &Held, state: &State) -> (usize, Vec<String>) {
    h.view.showing(|view, show| {
        let model = <Gpg as Present>::present(state, view, show);
        let blocks = &model.0.0;
        (
            blocks
                .iter()
                .filter(|b| matches!(b, Block::Code(_)))
                .count(),
            blocks
                .iter()
                .filter_map(|b| match b {
                    Block::Lost(c) => Some(c.text.as_str().to_owned()),
                    _ => None,
                })
                .collect(),
        )
    })
}

/// Invariant: Export public key offers the key's public file and says nothing until the Outbox answers: that it waits once it is in, and why when it is not.
/// Regression: the page said the file waits before the Outbox answered, and a refusal was dropped, so a file that is not there was said to wait.
/// Owner: app
#[test]
fn an_exported_public_key_is_said_to_wait_only_once_it_is_in() {
    let key = made("Ann <ann@example.org>", 0);
    for refused in [false, true] {
        let (h, mut state) = shown(&key);
        let cx = cx_at(&h, Some(THEN + DAY));
        let mut fx = seen(route::<Gpg>(&mut state, Press::ExportPublic.into(), &cx));
        assert!(fx.notes.is_empty(), "nothing is said before the answer");
        let (any, reply) =
            faraday_app_test::changed(fx.changes.pop().expect("the file is offered"));
        let AnyChange::Session(session::Change::PutOutbox(put)) = any else {
            panic!("a file for the Outbox")
        };
        let answer = if refused {
            Err(faraday_keys::Refusal::SecretNotHeld)
        } else {
            Ok(FileId::minted(9))
        };
        let msg = reply(Done::Session(session::Done::PutOutbox(answer))).0;
        let fx = seen(route::<Gpg>(&mut state, msg, &cx));
        let said: Vec<String> = h.view.showing(|_, show| {
            fx.notes
                .iter()
                .map(|n| match n.words(show) {
                    Line::Filled(t) => t.as_str().to_owned(),
                    _ => String::new(),
                })
                .collect()
        });
        assert_eq!(said.len(), 1);
        let waits = said[0].contains(put.name.as_str());
        assert_eq!(waits, !refused, "{said:?}");
    }
}

/// Invariant: Show as QR shows the public key as one code and puts it away at a second press; a public key too long for one code is said to be, and shows none.
/// Regression: a key with a long user ID showed nothing at all at the press.
/// Owner: app
#[test]
fn show_as_qr_says_when_the_public_key_is_too_long_for_one_code() {
    let press = |h: &Held, state: &mut State| {
        let cx = cx_at(h, Some(THEN + DAY));
        drop(route::<Gpg>(state, Press::PublicCode.into(), &cx));
    };
    let (h, mut state) = shown(&made("Ann <ann@example.org>", 0));
    press(&h, &mut state);
    assert_eq!(code_and_lost(&h, &state), (1, Vec::new()));
    press(&h, &mut state);
    assert_eq!(code_and_lost(&h, &state), (0, Vec::new()));
    let (h, mut state) = shown(&made(&"Ann ".repeat(700), 0));
    press(&h, &mut state);
    let (codes, lost) = code_and_lost(&h, &state);
    assert_eq!((codes, lost.len()), (0, 1), "{lost:?}");
    press(&h, &mut state);
    assert_eq!(code_and_lost(&h, &state), (0, Vec::new()));
}
