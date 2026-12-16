//! The public key of the key shown: **Export public key** and **Show as QR** on its page.

use faraday_app_test::seen;
use faraday_kernel::shared::{AnyChange, Done, session};
use faraday_kernel::{FileId, Line, route};
use faraday_keys::gpg::Made;

use super::{DAY, Held, THEN, cx_at, held, made};
use crate::{Gpg, Msg, Out, Press, State};

/// The page of `key` in an open vault.
fn shown(key: &Made) -> (Held, State) {
    let h = held(Some(key), None);
    let mut state = State::new();
    let cx = cx_at(&h, Some(THEN + DAY));
    drop(route::<Gpg>(&mut state, Msg::Show(h.id, h.at), &cx));
    (h, state)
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

/// Invariant: Show as QR hands the code sheet the key's whole armoured public key, however long, with a picture named as its file is.
/// Regression: the code was made on the page as one code, so a public key too long for one showed nothing at all at the press.
/// Owner: app
#[test]
fn show_as_qr_gives_the_code_sheet_the_whole_public_key() {
    for user_id in ["Ann <ann@example.org>".to_owned(), "Ann ".repeat(1000)] {
        let key = made(&user_id, 0);
        let (h, mut state) = shown(&key);
        let cx = cx_at(&h, Some(THEN + DAY));
        let mut fx = seen(route::<Gpg>(&mut state, Press::PublicCode.into(), &cx));
        let Some(Out::PublicCode(code)) = fx.outs.pop() else {
            panic!("the code sheet is asked")
        };
        let whole = faraday_pgp::armor(faraday_pgp::Armor::PublicKey, &key.certificate);
        assert_eq!(code.text.as_str(), whole.as_str());
        assert!(code.name.as_str().starts_with("ann") && code.name.as_str().ends_with(".png"));
    }
}
