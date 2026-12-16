//! A key or wallet file of the Inbox, pressed on a multisig's slot for a cosigner's key (`main`'s
//! `CSlotFile` and `create_scan_arrived`).

use super::run::{Run, card, reply};
use super::vault_key::on_keys;
use super::*;
use crate::draft::Source;
use faraday_kernel::FileId;
use faraday_kernel::session::{FileKind, FileView};
use faraday_port::bytes::Bytes;
use faraday_strings::EN;

/// The session with three files in its Inbox: a key file, a wallet of two keys, and a key file
/// that holds a secret.
fn filed() -> Session {
    let mut ses = Session::of(&[0]);
    ses.inbox = [
        ("cosigner.txt", FileKind::Key, false),
        ("two-keys.txt", FileKind::Wallet, false),
        ("seed.txt", FileKind::KeyWithSecret, true),
    ]
    .into_iter()
    .zip(1..)
    .map(|((name, kind, secret), id)| FileView {
        id: FileId::minted(id),
        name: Text::of(name),
        kind,
        secret,
    })
    .collect();
    ses
}

/// The file row of `id` pressed on slot `slot`, and its bytes read as `text`.
fn pressed(f: &mut Run, tv: &TestView, ses: &Session, (slot, id): (u8, u32), text: &str) -> Fx {
    let c = cx(tv, ses);
    let file = FileId::minted(id);
    let mut fx = card(f, tv, ses, Press::SlotFile(slot, file));
    let (change, answer) = changed(fx.changes.remove(0));
    assert!(
        matches!(some_change(&change), session::Change::ReadFile(r) if r.0 == file),
        "the file pressed is read, and stays"
    );
    let bytes = Bytes::new(text.as_bytes().to_vec());
    let (msg, _) = answer(session_done(Done::ReadFile(Ok(bytes))));
    seen(faraday_kernel::route::<MakeWallet>(f, msg, &c))
}

/// Invariant: A slot that waits for a cosigner's key lists the Inbox's key and wallet files, none that holds a secret; the one pressed is read and its key fills that slot; one that gives the slot no key fills nothing, and the step names the file, the slot and why, until the slot is filled.
/// Regression: A cosigner's key that came in as a file could not be put in its slot: the person had to copy the xpub by hand.
/// Owner: app
#[test]
fn an_inbox_files_key_fills_the_slot_it_is_pressed_on() {
    let other = Session::of(&[1, 2]);
    let (tv, ses) = (view(), filed());
    let c = cx(&tv, &ses);
    let mut f = on_keys(&tv, &ses);
    let _ = card(&mut f, &tv, &ses, Press::SlotLater(0));
    let drawn = drawn_presses(f.inner(), &tv, &ses);
    for id in [1, 2] {
        assert!(
            drawn.contains(&Press::SlotFile(1, FileId::minted(id))),
            "file {id} is offered"
        );
    }
    assert!(
        !drawn.contains(&Press::SlotFile(1, FileId::minted(3))),
        "a file with a secret is not offered"
    );

    let two = NewKind::Multi.descriptor(
        2,
        &[
            other.text(0, NewKind::Multi, 0),
            other.text(1, NewKind::Multi, 0),
        ],
    );
    let fx = pressed(&mut f, &tv, &ses, (1, 2), &two);
    assert!(fx.changes.is_empty(), "no network is followed for it");
    assert_eq!(f.inner().draft.filled(), 1);
    let why = Text::fill(EN.create_scan_keys, &["2"]);
    let line = Text::fill(EN.create_scan_not_in_slot, &["two-keys.txt", "2", &why]);
    assert_eq!(
        scan_slot::said(&f, &tv, &ses).as_deref(),
        Some(line.as_str())
    );

    let key = other.text(0, NewKind::Multi, 0);
    let file = format!("# Account xpub\n{}\n", key.as_str());
    let mut fx = pressed(&mut f, &tv, &ses, (1, 1), &file);
    let same = session_done(Done::Follow(Ok(Followed::Same)));
    let _ = reply(&mut f, &c, &mut fx, same);
    assert_eq!(
        f.inner().draft.slots,
        [Source::Later, Source::Cosigner(key), Source::Empty]
    );
    assert_eq!(scan_slot::said(&f, &tv, &ses), None);
}
