//! GPG keys: when a key signs, the paperkey behind its eye, and a key restored from its
//! paperkey; Make a key and a signature's code are in their own files under `tests/`.
//!
//! A test with an open vault makes and opens one, each with Argon2id at Light's memory, the least a
//! vault is written with, so it takes longer than a unit test's tenth of a second.

use std::sync::OnceLock;

use faraday_app_test::{TestView, seen, test_compute};
use faraday_crypto::Zeroizing;
use faraday_kernel::reveal::Answer;
use faraday_kernel::{AtLock, Ctx, Edits, Feature, Notice, route, vaults};
use faraday_keys::gpg::{Made, create};
use faraday_keys::job::StretchJob;
use faraday_keys::vault::{OpenVaults, SEAL_RANDOM_LEN, VaultId, gpg_field};
use faraday_organisms::Offered;
use faraday_organisms::content::Block;
use faraday_pgp::{Armor, armor};
use faraday_port::Text;
use faraday_port::event::Key;
use faraday_present::Present;
use faraday_text::secret::SecretText;
use faraday_vault::Cost;

use crate::rules::{self, Unusable};
use crate::{Fault, Gpg, Msg, Out, Press, Refusal, State};

mod codes;
mod make;
mod public;

const THEN: u32 = 1_700_000_000;
const DAY: u32 = 86_400;

fn file() -> &'static Vec<u8> {
    static FILE: OnceLock<Vec<u8>> = OnceLock::new();
    FILE.get_or_init(|| {
        StretchJob::make(
            [7; 16],
            Text::of("t"),
            Cost {
                memory_kib: 64 * 1024,
                passes: 1,
                lanes: faraday_vault::file::LANES,
            },
            SecretText::of("abc"),
            Zeroizing::new([9; SEAL_RANDOM_LEN]),
            None,
        )
        .run(test_compute())
        .into_made()
        .unwrap_or_default()
    })
}

struct Shelf(OpenVaults);

impl vaults::Read for Shelf {
    fn open(&self) -> &OpenVaults {
        &self.0
    }
    fn current(&self) -> Option<VaultId> {
        None
    }
    fn edits(&self) -> Edits {
        Edits::NONE
    }
}

fn made(user_id: &str, expiry: u32) -> Made {
    create(
        &Zeroizing::new([0x31; 32]),
        &Zeroizing::new([0x42; 32]),
        THEN,
        Text::of(user_id),
        expiry,
    )
}

struct Held {
    view: TestView,
    id: VaultId,
    /// Where the key is among the vault's records.
    at: usize,
    /// Where a second key is, when `held_two` put one in.
    second: Option<usize>,
}

/// An open vault holding `key` (record 0), marked revoked at `revoked`, or empty.
fn held(key: Option<&Made>, revoked: Option<u32>) -> Held {
    held_in(TestView::device().with_selftest_passed(), key, revoked)
}

fn held_in(view: TestView, key: Option<&Made>, revoked: Option<u32>) -> Held {
    let mut store = OpenVaults::default();
    let stretched = StretchJob::open(file().clone(), SecretText::of("abc")).run(test_compute());
    let Ok((id, _)) = store.adopt(stretched) else {
        panic!("the vault file opens")
    };
    let mut at = 0;
    if let Some(key) = key {
        at = store.insert(id, &key.key).expect("the key goes in");
        if let Some(t) = revoked {
            store.set_public(id, at, gpg_field::REVOKED, &t.to_le_bytes());
        }
    }
    Held {
        view: view.with_vaults(Box::new(Shelf(store))),
        id,
        at,
        second: None,
    }
}

/// An open vault holding both keys.
fn held_two(first: &Made, second: &Made) -> Held {
    held_two_in(TestView::device().with_selftest_passed(), first, second)
}

/// An open vault holding both keys, in `view`.
fn held_two_in(view: TestView, first: &Made, second: &Made) -> Held {
    let mut shelf = OpenVaults::default();
    let stretched = StretchJob::open(file().clone(), SecretText::of("abc")).run(test_compute());
    let Ok((id, _)) = shelf.adopt(stretched) else {
        panic!("the vault file opens")
    };
    let at = shelf.insert(id, &first.key).expect("the first goes in");
    let second = shelf.insert(id, &second.key);
    Held {
        view: view.with_vaults(Box::new(Shelf(shelf))),
        id,
        at,
        second,
    }
}

fn cx_at(h: &Held, at: Option<u32>) -> Ctx<'_> {
    let mut cx = h.view.ctx();
    cx.view.clock.unix_secs = at.map_or(0, u64::from);
    cx.view.clock.offset_secs = 0;
    cx
}

/// The secrets the page shows: every secret row and the line being typed.
fn secrets(h: &Held, state: &State) -> Vec<String> {
    h.view.showing(|view, show| {
        let model = <Gpg as Present>::present(state, view, show);
        model
            .0
            .0
            .iter()
            .flat_map(|b| match b {
                Block::Fact { value, .. } if value.is_secret() => vec![value.as_str().to_owned()],
                Block::Field(f) if f.text.is_secret() => vec![f.text.as_str().to_owned()],
                // The paperkey behind its eye: drawn only while the reveal part is open.
                Block::Reveal(m) if m.open() => m
                    .rows()
                    .map(|(_, v)| v.to_owned())
                    .filter(|v| !v.is_empty())
                    .collect(),
                _ => Vec::new(),
            })
            .collect()
    })
}

/// Whether the page draws a button that sends `press` (offered or refused).
fn drawn(h: &Held, state: &State, press: Press) -> bool {
    h.view.showing(|view, show| {
        <Gpg as Present>::present(state, view, show)
            .0
            .0
            .iter()
            .any(|b| {
                matches!(b, Block::Buttons(row) if row.iter().any(|x| matches!(
                    &x.offered,
                    Offered::Yes(p) | Offered::Refused(p, _) if *p == press
                )))
            })
    })
}

/// Shows key 0 and answers the eye's gate as the device check does when nothing is held.
fn open_the_eye(h: &Held, state: &mut State) {
    let cx = cx_at(h, Some(THEN + DAY));
    drop(route::<Gpg>(state, Msg::Show(h.id, h.at), &cx));
    let out = seen(route::<Gpg>(state, Press::Eye.into(), &cx)).outs;
    let Some(Out::Reveal(gate)) = out.into_iter().next() else {
        panic!("the eye asks the device check")
    };
    drop(route::<Gpg>(
        state,
        Msg::Revealed(Answer::cleared(gate)),
        &cx,
    ));
}

/// Invariant: a key signs only while it is usable at the clock's time: not revoked, not past its term (the instant the term ends is past it), neither the primary key nor the subkey made after now, and never with no clock.
/// Regression: a key at the end of its term, or one made in the future by a wrong clock, signed a file GnuPG calls unusable.
/// Owner: app
#[test]
fn a_key_signs_only_while_it_is_usable() {
    let key = made("Ann <ann@example.org>", 10 * DAY);
    let facts = {
        let h = held(Some(&key), None);
        let store = h.view.ctx().view.vaults.open();
        let r = store.records(h.id).get(h.at).expect("the key is there");
        faraday_keys::vault::gpg_facts(r).expect("its facts")
    };
    let end = THEN + 10 * DAY;
    assert_eq!(rules::usable(&facts, None, Some(THEN + DAY)), Ok(()));
    assert_eq!(rules::usable(&facts, None, None), Err(Unusable::NoClock));
    assert_eq!(
        rules::usable(&facts, Some(THEN + 5), Some(THEN + DAY)),
        Err(Unusable::Revoked(THEN + 5))
    );
    assert_eq!(rules::usable(&facts, None, Some(end - 1)), Ok(()));
    assert_eq!(
        rules::usable(&facts, None, Some(end)),
        Err(Unusable::Expired(end))
    );
    assert_eq!(
        rules::usable(&facts, None, Some(THEN - 30)),
        Err(Unusable::Future(facts.fingerprint, 30))
    );
    let mut later_subkey = facts.clone();
    later_subkey.subkey_created = THEN + 60;
    assert_eq!(
        rules::usable(&later_subkey, None, Some(THEN + 10)),
        Err(Unusable::Future(facts.subkey_fingerprint, 50))
    );
}

/// Invariant: a file's text is shown before signing only when it is non-empty, at most 2048 bytes, UTF-8, and holds no control character but newline, carriage return and tab.
/// Regression: a binary file's bytes were shown as if text, and a person signed what they could not read.
/// Owner: app
#[test]
fn a_small_text_is_only_what_a_person_can_read() {
    assert!(rules::small_text(b"").is_none());
    assert_eq!(
        rules::small_text(b"a\tb\r\nc").as_ref().map(Text::as_str),
        Some("a\tb\r\nc")
    );
    assert!(rules::small_text(&[b'x'; rules::TEXT_MAX]).is_some());
    assert!(rules::small_text(&[b'x'; rules::TEXT_MAX + 1]).is_none());
    assert!(rules::small_text(&[0xff, 0xfe]).is_none());
    assert!(rules::small_text(b"a\x07b").is_none());
}

/// Invariant: Sign a file with a key that is not usable tells the person why and sends nothing; with a usable key it opens the signing page, and with no clock the press is refused before it reaches the key.
/// Regression: signing went on with a revoked or expired key.
/// Owner: app
#[test]
fn sign_a_file_is_refused_for_an_unusable_key() {
    let key = made("Ann <ann@example.org>", 10 * DAY);
    let sign = |h: &Held, at: Option<u32>| {
        let mut state = State::new();
        let cx = cx_at(h, at);
        drop(route::<Gpg>(&mut state, Msg::Show(h.id, h.at), &cx));
        let fx = seen(route::<Gpg>(&mut state, Press::Sign.into(), &cx));
        (fx, state)
    };
    let usable = held(Some(&key), None);
    let (fx, state) = sign(&usable, Some(THEN + DAY));
    assert!(fx.notes.is_empty());
    assert!(state.sign.is_some(), "the signing page is open");
    let revoked = held(Some(&key), Some(THEN + 5));
    let (fx, state) = sign(&revoked, Some(THEN + DAY));
    assert!(state.sign.is_none(), "no page opens for an unusable key");
    assert_eq!(fx.notes.len(), 1, "the person is told why");
    // No clock: refused before the update, with one refusal and no key looked at.
    let (fx, state) = sign(&usable, None);
    assert!(state.sign.is_none());
    assert_eq!(fx.refused.len(), 1);
}

/// Invariant: the paperkey is made only after the device check answers the gate the eye asked, an answer for another gate or after the key shown changed makes none, and it is on the page only until the page is left, hidden, shown another key, the vault edited or a lock.
/// Regression: a late or foreign answer showed a secret the device check had not cleared, and a paperkey stayed on show after Lock.
/// Owner: app
#[test]
fn the_paperkey_shows_only_after_its_own_gate_and_goes_at_every_exit() {
    let key = made("Ann <ann@example.org>", 0);
    let h = held_two(&key, &made("Bob <bob@example.org>", 0));
    let cx = cx_at(&h, Some(THEN + DAY));
    let mut state = State::new();
    drop(route::<Gpg>(&mut state, Msg::Show(h.id, h.at), &cx));
    let Some(Out::Reveal(first)) = seen(route::<Gpg>(&mut state, Press::Eye.into(), &cx))
        .outs
        .into_iter()
        .next()
    else {
        panic!("the eye asks the device check")
    };
    assert!(secrets(&h, &state).is_empty(), "nothing before the answer");
    // Pressed again, the new gate replaces the old: the first answer is stale.
    let Some(Out::Reveal(second)) = seen(route::<Gpg>(&mut state, Press::Eye.into(), &cx))
        .outs
        .into_iter()
        .next()
    else {
        panic!("asked again")
    };
    assert!(first != second);
    drop(route::<Gpg>(
        &mut state,
        Msg::Revealed(Answer::cleared(first)),
        &cx,
    ));
    assert!(secrets(&h, &state).is_empty(), "a stale gate makes none");
    drop(route::<Gpg>(
        &mut state,
        Msg::Revealed(Answer::cleared(second)),
        &cx,
    ));
    let shown = secrets(&h, &state);
    assert_eq!(shown.len(), 1, "the paperkey is on the page");
    assert!(shown[0].contains("00 04"), "it is the paperkey's lines");
    for exit in 0..5 {
        match exit {
            0 => drop(Gpg::notice(&mut state, &Notice::Hide, &cx)),
            // A leave, as the runtime gives it: told, then hidden.
            1 => {
                drop(Gpg::notice(&mut state, &Notice::Left, &cx));
                drop(Gpg::notice(&mut state, &Notice::Hide, &cx));
            }
            2 => {
                let bob = h.second.expect("the second key");
                drop(route::<Gpg>(&mut state, Msg::Show(h.id, bob), &cx));
            }
            3 => drop(Gpg::notice(
                &mut state,
                &Notice::Shared(&faraday_kernel::shared::Changed::Vaults(
                    vaults::Changed::Edited(h.id),
                )),
                &cx,
            )),
            _ => {
                state.at_lock();
                assert!(!state.holds().typed, "a lock leaves no secret counted");
            }
        }
        assert!(secrets(&h, &state).is_empty(), "exit {exit} takes it off");
        open_the_eye(&h, &mut state);
        if exit == 4 {
            break;
        }
    }
    // An answer still out when another key is shown makes none.
    let mut state = State::new();
    drop(route::<Gpg>(&mut state, Msg::Show(h.id, h.at), &cx));
    let Some(Out::Reveal(gate)) = seen(route::<Gpg>(&mut state, Press::Eye.into(), &cx))
        .outs
        .pop()
    else {
        panic!("the eye asks the device check")
    };
    let bob = h.second.expect("the second key");
    drop(route::<Gpg>(&mut state, Msg::Show(h.id, bob), &cx));
    drop(route::<Gpg>(
        &mut state,
        Msg::Revealed(Answer::cleared(gate)),
        &cx,
    ));
    assert!(!state.shows_paperkey());
}

/// The paperkey's lines typed back as a person types them.
fn type_lines(state: &mut State, h: &Held, text: &str) {
    let cx = cx_at(h, Some(THEN + DAY));
    for line in text.lines() {
        for c in line.chars() {
            drop(route::<Gpg>(state, Msg::Key(Key::Char(c)), &cx));
        }
        drop(route::<Gpg>(state, Msg::Key(Key::Enter), &cx));
    }
}

fn paperkey_of(key: &Made) -> String {
    let h = held(Some(key), None);
    let mut state = State::new();
    open_the_eye(&h, &mut state);
    secrets(&h, &state).remove(0)
}

fn certificate_of(key: &Made) -> Vec<u8> {
    armor(Armor::PublicKey, &key.certificate)
        .as_bytes()
        .to_vec()
}

/// Invariant: the paperkey typed back line by line, each line ending by itself at its last digit, restores the key it was made from: the same fingerprint, asked of the vault owner to be kept in the open vault once Restore the key is pressed; the lines are held until it is kept and wiped once it is.
/// Regression: a paperkey that did not check was taken, or one that did was refused, and a restored key was another key; or the restored key was sent where nothing kept it; or its lines stayed held after the key was kept and a second press made and saved it again.
/// Owner: app
#[test]
fn a_typed_paperkey_restores_its_key() {
    let key = made("Ann <ann@example.org>", 0);
    let text = paperkey_of(&key);
    let empty = held(None, None);
    let cx = cx_at(&empty, Some(THEN + DAY));
    let mut state = State::new();
    drop(route::<Gpg>(
        &mut state,
        Msg::Begin(certificate_of(&key), vec![(empty.id, Text::of("a.kdbx"))]),
        &cx,
    ));
    assert!(state.is_restoring());
    type_lines(&mut state, &empty, &text);
    let (fingerprint, vault, keep) = asked_to_keep(&mut state, &cx);
    assert_eq!(fingerprint, fingerprint_of(&key));
    assert_eq!(vault, Some(empty.id));
    // Asked and not answered: the lines are held, and a second press asks nothing more.
    assert!(state.is_restoring());
    let again = seen(route::<Gpg>(&mut state, Press::Restore.into(), &cx));
    assert!(again.changes.is_empty());
    // Kept: no line is held, a second press makes nothing, and the page says where it went.
    drop(route::<Gpg>(&mut state, put_answer(keep, Ok(())), &cx));
    assert!(!state.is_restoring() && !state.holds().typed);
    assert!(secrets(&empty, &state).is_empty());
    assert_eq!(
        Gpg::refuses(&state, &Msg::Press(Press::Restore), &cx.view),
        Some(Refusal::NoRestore)
    );
    assert!(state.is_up(), "the page says where the key was kept");
}

/// Invariant: a key the vault owner does not keep leaves every line of its paperkey held, says why under the button, and is asked to be kept again by the next press; an answer that comes after the restore ended is dropped.
/// Regression: the lines were wiped as the key was sent up, so a vault too full or one that could not be written lost the paperkey typed with nothing kept; or a late answer ended a restore begun since.
/// Owner: app
#[test]
fn a_key_not_kept_keeps_its_lines() {
    let key = made("Ann <ann@example.org>", 0);
    let text = paperkey_of(&key);
    let empty = held(None, None);
    let cx = cx_at(&empty, Some(THEN + DAY));
    let mut state = State::new();
    drop(route::<Gpg>(
        &mut state,
        Msg::Begin(certificate_of(&key), vec![(empty.id, Text::of("a.kdbx"))]),
        &cx,
    ));
    type_lines(&mut state, &empty, &text);
    let checked = state.lines_checked();
    let (_, _, keep) = asked_to_keep(&mut state, &cx);
    drop(route::<Gpg>(
        &mut state,
        put_answer(keep, Err(vaults::PutRefusal::NoRoom)),
        &cx,
    ));
    assert!(state.is_restoring() && state.lines_checked() == checked);
    assert_eq!(
        state.restore.as_ref().and_then(|l| l.refused()),
        Some(&Fault::NotKept(vaults::PutRefusal::NoRoom, empty.id))
    );
    // Pressed again: asked again. Left before the answer: the answer is dropped, and the lines
    // typed are kept until a lock.
    let (_, _, late) = asked_to_keep(&mut state, &cx);
    drop(Gpg::notice(&mut state, &Notice::Left, &cx));
    drop(route::<Gpg>(&mut state, put_answer(late, Ok(())), &cx));
    assert!(state.kept.is_none(), "a late answer shows nothing");
    assert!(state.is_restoring() && state.lines_checked() == checked);
    AtLock::at_lock(&mut state);
    assert!(!state.is_restoring() && !state.holds().typed);
}

/// The vault owner's answer to the save of the key, as the page hears it.
fn put_answer(
    reply: faraday_kernel::ChangeReply<Msg>,
    answer: Result<(), vaults::PutRefusal>,
) -> Msg {
    reply(faraday_kernel::shared::Done::Vaults(vaults::Done::Put(
        answer,
    )))
    .0
}

/// The fingerprint of `key` as a vault holds it.
fn fingerprint_of(key: &Made) -> [u8; 20] {
    let h = held(Some(key), None);
    let store = h.view.ctx().view.vaults.open();
    faraday_keys::vault::gpg_facts(store.records(h.id).get(h.at).expect("key"))
        .expect("facts")
        .fingerprint
}

/// Restore the key pressed: the one change asked is the save of the key, into the vault named;
/// its fingerprint, the vault and the change to answer.
fn asked_to_keep(
    state: &mut State,
    cx: &Ctx<'_>,
) -> ([u8; 20], Option<VaultId>, faraday_kernel::ChangeReply<Msg>) {
    let mut fx = seen(route::<Gpg>(state, Press::Restore.into(), cx));
    assert!(fx.outs.is_empty(), "nothing of the key goes up");
    assert_eq!(fx.changes.len(), 1, "the key is asked to be kept");
    let (change, reply) = faraday_app_test::changed(fx.changes.remove(0));
    let (fingerprint, vault) = match &change {
        faraday_kernel::shared::AnyChange::Vaults(vaults::Change::Put(put)) => (
            faraday_keys::vault::gpg_facts(faraday_keys::vault::RecordView::of(&put.record))
                .expect("a GPG record")
                .fingerprint,
            put.vault,
        ),
        _ => panic!("a save of the key"),
    };
    (fingerprint, vault, reply)
}

/// Invariant: a paperkey read whole by the camera restores the key it was made from, the same fingerprint, with no line typed, and nothing of the code stays held once the key is out.
/// Regression: a scanned code was taken as lines yet did not restore, or its lines stayed held after the key went out.
/// Owner: app
#[test]
fn a_scanned_paperkey_restores_its_key() {
    let key = made("Ann <ann@example.org>", 0);
    let text = paperkey_of(&key);
    let empty = held(None, None);
    let cx = cx_at(&empty, Some(THEN + DAY));
    let mut state = State::new();
    drop(route::<Gpg>(
        &mut state,
        Msg::Begin(certificate_of(&key), vec![(empty.id, Text::of("a.kdbx"))]),
        &cx,
    ));
    let fx = seen(route::<Gpg>(&mut state, Press::Scan.into(), &cx));
    assert!(matches!(
        fx.outs.as_slice(),
        [Out::Scan(faraday_kernel::ScanFor::Paperkey)]
    ));
    drop(route::<Gpg>(
        &mut state,
        Msg::Code(SecretText::of(&text)),
        &cx,
    ));
    let (fingerprint, _, keep) = asked_to_keep(&mut state, &cx);
    assert_eq!(fingerprint, fingerprint_of(&key));
    drop(route::<Gpg>(&mut state, put_answer(keep, Ok(())), &cx));
    assert!(!state.is_restoring() && !state.holds().typed);
}

/// Invariant: Restore the key is refused, saying which vault, where an open vault holds the key already, and nothing is sent.
/// Regression: a key restored over the copy a vault held made a second record of one key.
/// Owner: app
#[test]
fn a_key_an_open_vault_holds_is_not_restored_again() {
    let key = made("Ann <ann@example.org>", 0);
    let text = paperkey_of(&key);
    let h = held(Some(&key), None);
    let cx = cx_at(&h, Some(THEN + DAY));
    let mut state = State::new();
    drop(route::<Gpg>(
        &mut state,
        Msg::Begin(certificate_of(&key), vec![(h.id, Text::of("a.kdbx"))]),
        &cx,
    ));
    type_lines(&mut state, &h, &text);
    let fx = seen(route::<Gpg>(&mut state, Press::Restore.into(), &cx));
    assert!(fx.outs.is_empty());
    let refused = state.restore.as_ref().and_then(|l| l.refused());
    assert_eq!(refused, Some(&Fault::InVault(h.id)));
}

/// Invariant: a character a paperkey line does not take (anything but hex digits, spaces and one colon) is refused and the line kept as it was; a line that does not check is held with why and takes no place among the lines checked.
/// Regression: a mistyped line was taken, and the key restored from it was another key.
/// Owner: app
#[test]
fn a_line_that_does_not_check_is_never_taken() {
    let key = made("Ann <ann@example.org>", 0);
    let text = paperkey_of(&key);
    let first = text.lines().next().expect("a first line").to_owned();
    let empty = held(None, None);
    let cx = cx_at(&empty, Some(THEN));
    let mut state = State::new();
    drop(route::<Gpg>(
        &mut state,
        Msg::Begin(certificate_of(&key), Vec::new()),
        &cx,
    ));
    for c in "  1: 0".chars() {
        drop(route::<Gpg>(&mut state, Msg::Key(Key::Char(c)), &cx));
    }
    drop(route::<Gpg>(&mut state, Msg::Key(Key::Char('g')), &cx));
    let live = state.restore.as_ref().expect("restoring");
    assert_eq!(live.error(), Some(&Fault::Chars));
    assert_eq!(live.line().text(), "  1: 0", "the line is kept");
    // A line with a changed digit: ends by itself at its last digit, its CRC does not match, so
    // it runs on; Next line says why.
    let mut state = State::new();
    drop(route::<Gpg>(
        &mut state,
        Msg::Begin(certificate_of(&key), Vec::new()),
        &cx,
    ));
    let bad = first.replacen("00 04", "00 05", 1);
    for c in bad.chars() {
        drop(route::<Gpg>(&mut state, Msg::Key(Key::Char(c)), &cx));
    }
    drop(route::<Gpg>(&mut state, Press::Next.into(), &cx));
    let live = state.restore.as_ref().expect("restoring");
    assert_eq!(live.error(), Some(&Fault::Crc(1)));
    assert_eq!(live.checked(), 0);
}

/// Invariant: in Practice no restore begins, from a public key chosen or picked on the sheet, and Restore the key with a stick in the way is refused; a public key that is not one Faraday takes is refused with why.
/// Regression: Practice, which makes no secrets, restored a key, and a restore went on with a stick in the way.
/// Owner: app
#[test]
fn restore_is_refused_in_practice_and_with_a_stick_in_the_way() {
    let key = made("Ann <ann@example.org>", 0);
    let practice = held_in(TestView::demo(), None, None);
    let state = State::new();
    assert_eq!(
        Gpg::refuses(
            &state,
            &Msg::Begin(certificate_of(&key), Vec::new()),
            &practice.view.ctx().view
        ),
        Some(Refusal::Practice)
    );
    // A public key picked on the sheet is refused there too.
    assert_eq!(
        Gpg::refuses(
            &state,
            &Msg::Press(Press::Pick(0)),
            &practice.view.ctx().view
        ),
        Some(Refusal::Practice)
    );
    let device = held(None, None);
    let cx = cx_at(&device, Some(THEN));
    let mut state = State::new();
    drop(route::<Gpg>(
        &mut state,
        Msg::Begin(b"not a key".to_vec(), Vec::new()),
        &cx,
    ));
    assert!(!state.is_restoring());
    assert_eq!(state.begin_fault, Some(Fault::NotPublic));
    drop(route::<Gpg>(
        &mut state,
        Msg::Begin(certificate_of(&key), Vec::new()),
        &cx,
    ));
    let stuck = held_in(TestView::device(), None, None);
    assert_eq!(
        Gpg::refuses(&state, &Msg::Press(Press::Restore), &stuck.view.ctx().view),
        Some(Refusal::SelfTest),
        "the self-test has not passed"
    );
    let stick = held_in(
        TestView::device()
            .with_selftest_passed()
            .with_stick_attached(),
        None,
        None,
    );
    let restore = Msg::Press(Press::Restore);
    assert!(
        crate::waits_for_the_stick(&state, &restore, &stick.view.ctx().view),
        "a stick is in the way: the press waits for it"
    );
}

/// An open vault holding `key` as an older Faraday kept it: with no revocation certificate.
fn held_old(key: &Made) -> Held {
    let mut store = OpenVaults::default();
    let stretched = StretchJob::open(file().clone(), SecretText::of("abc")).run(test_compute());
    let Ok((id, _)) = store.adopt(stretched) else {
        panic!("the vault file opens")
    };
    // The record's fields, from the seeds `made` gave `create` and what `create` made public.
    let facts = &key.facts;
    let record = faraday_vault::Record::new(faraday_vault::records::kind::GPG)
        .with(gpg_field::PRIMARY, &[0x31; 32])
        .with(gpg_field::CREATED, &facts.created.to_le_bytes())
        .with(gpg_field::SUBKEY, &[0x42; 32])
        .with(
            gpg_field::SUBKEY_CREATED,
            &facts.subkey_created.to_le_bytes(),
        )
        .with(gpg_field::USER_ID, facts.user_ids[0].as_str().as_bytes())
        .with(gpg_field::EXPIRY, &facts.expiry.to_le_bytes())
        .with(gpg_field::CERTIFICATE, &key.certificate);
    let at = store.insert(id, record).expect("the key goes in");
    Held {
        view: TestView::device()
            .with_selftest_passed()
            .with_vaults(Box::new(Shelf(store))),
        id,
        at,
        second: None,
    }
}

/// The context at `at`, with the clock as the person set it this power-on.
fn checked_cx(h: &Held, at: Option<u32>) -> Ctx<'_> {
    let mut cx = cx_at(h, at);
    cx.view.clock.set = true;
    cx
}

/// The edit a press sent to the vault owner, if any.
fn sent(fx: &mut faraday_app_test::Seen<Msg, Out>) -> Option<faraday_kernel::vaults::GpgEdit> {
    fx.changes.iter().position(|_| true).and_then(|n| {
        match faraday_app_test::changed(fx.changes.remove(n)).0 {
            faraday_kernel::AnyChange::Vaults(faraday_kernel::vaults::Change::GpgEdit(e)) => {
                Some(e)
            }
            _ => None,
        }
    })
}

/// Invariant: Renew asks the vault owner only with a term chosen, a checked clock and a key not revoked, counts the new term from now, signs one second after the last signature when the clock is within four seconds of it, and refuses a clock earlier than that; with the clock not checked it opens Set the time and sends nothing.
/// Regression: a renewal went out with a term chosen for another key, or with no term chosen, over a revoked key or at a clock before the last signature, which GnuPG's "Time conflict" refuses and a verifier ignores.
/// Owner: app
#[test]
fn renew_is_refused_as_gnupg_refuses_it_and_counts_its_term_from_now() {
    use faraday_kernel::vaults::GpgChange;
    let key = made("Ann <ann@example.org>", 0);
    let h = held(Some(&key), None);
    let mut state = State::new();
    let now = THEN + 400 * DAY;
    let cx = checked_cx(&h, Some(now));
    drop(route::<Gpg>(&mut state, Msg::Show(h.id, h.at), &cx));
    // No term chosen.
    assert_eq!(
        Gpg::refuses(&state, &Msg::Press(Press::Renew), &cx.view),
        Some(Refusal::ChooseTerm)
    );
    drop(route::<Gpg>(&mut state, Press::Term(2).into(), &cx));
    // The term was chosen for this key: another key shown, or this page left, asks again.
    let other = held_two(&key, &made("Bea <bea@example.org>", 0));
    let both = checked_cx(&other, Some(now));
    drop(route::<Gpg>(
        &mut state,
        Msg::Show(other.id, other.at),
        &both,
    ));
    drop(route::<Gpg>(&mut state, Press::Term(5).into(), &both));
    drop(route::<Gpg>(
        &mut state,
        Msg::Show(other.id, other.second.expect("a second key")),
        &both,
    ));
    assert_eq!(
        Gpg::refuses(&state, &Msg::Press(Press::Renew), &both.view),
        Some(Refusal::ChooseTerm)
    );
    drop(route::<Gpg>(&mut state, Press::Term(5).into(), &both));
    drop(route::<Gpg>(&mut state, Msg::Show(h.id, h.at), &cx));
    drop(route::<Gpg>(&mut state, Press::Term(2).into(), &cx));
    state_left(&mut state, &cx);
    drop(route::<Gpg>(&mut state, Msg::Show(h.id, h.at), &cx));
    assert_eq!(
        Gpg::refuses(&state, &Msg::Press(Press::Renew), &cx.view),
        Some(Refusal::ChooseTerm),
        "the page was left"
    );
    drop(route::<Gpg>(&mut state, Press::Term(2).into(), &cx));
    // A clock not checked opens Set the time, with nothing sent.
    let unchecked = cx_at(&h, Some(now));
    assert_eq!(
        Gpg::refuses(&state, &Msg::Press(Press::Renew), &unchecked.view),
        None
    );
    let fx = seen(route::<Gpg>(&mut state, Press::Renew.into(), &unchecked));
    assert!(matches!(fx.outs.as_slice(), [Out::SetTime]));
    assert!(fx.changes.is_empty());
    // Two years from now, counted from the key's creation.
    let mut fx = seen(route::<Gpg>(&mut state, Press::Renew.into(), &cx));
    let edit = sent(&mut fx).expect("the vault owner is asked");
    assert_eq!((edit.vault, edit.record), (h.id, h.at));
    assert_eq!(
        edit.edit,
        GpgChange::Renew {
            at: now,
            expiry: 400 * DAY + 2 * rules::YEAR
        }
    );
    // Never is a term too, and is only made by choosing it.
    drop(route::<Gpg>(&mut state, Press::Term(0).into(), &cx));
    let mut fx = seen(route::<Gpg>(&mut state, Press::Renew.into(), &cx));
    assert_eq!(
        sent(&mut fx).map(|e| e.edit),
        Some(GpgChange::Renew { at: now, expiry: 0 })
    );
    // A clock a few seconds before the key's own signatures: signed one second after them.
    let early = checked_cx(&h, Some(THEN - 2));
    let mut fx = seen(route::<Gpg>(&mut state, Press::Renew.into(), &early));
    assert_eq!(
        sent(&mut fx).map(|e| e.edit),
        Some(GpgChange::Renew {
            at: THEN + 1,
            expiry: 0
        })
    );
    // Ten seconds before: a time conflict, nothing sent.
    let conflict = checked_cx(&h, Some(THEN - 10));
    assert_eq!(
        Gpg::refuses(&state, &Msg::Press(Press::Renew), &conflict.view),
        Some(Refusal::TimeConflict)
    );
    // A revoked key renews nothing.
    let revoked = held(Some(&key), Some(THEN + 5));
    let mut state = State::new();
    let cx = checked_cx(&revoked, Some(now));
    drop(route::<Gpg>(
        &mut state,
        Msg::Show(revoked.id, revoked.at),
        &cx,
    ));
    drop(route::<Gpg>(&mut state, Press::Term(1).into(), &cx));
    assert_eq!(
        Gpg::refuses(&state, &Msg::Press(Press::Renew), &cx.view),
        Some(Refusal::Revoked(THEN + 5))
    );
}

/// Invariant: a renewed key's public file is offered to the Outbox under its own name unless a file of that name waits there, the choice of term is spent, and a refusal of the vault owner is told once and spends nothing.
/// Regression: a renewal wrote the record and a second press renewed again for the term left chosen, or a waiting file of the same name was replaced.
/// Owner: app
#[test]
fn a_renewed_keys_file_goes_to_the_outbox_unless_its_name_waits() {
    use faraday_kernel::session::Change as SessionChange;
    use faraday_kernel::shared::{AnyChange, Done};
    let key = made("Ann <ann@example.org>", 0);
    let renew = |h: &Held| {
        let mut state = State::new();
        let cx = checked_cx(h, Some(THEN + DAY));
        drop(route::<Gpg>(&mut state, Msg::Show(h.id, h.at), &cx));
        drop(route::<Gpg>(&mut state, Press::Term(1).into(), &cx));
        let msg = Msg::Edited(crate::Which::Renew(1), Ok(()));
        let fx = seen(route::<Gpg>(&mut state, msg, &cx));
        (state, fx)
    };
    let h = held(Some(&key), None);
    let (state, mut fx) = renew(&h);
    assert_eq!(state.term, None, "the choice is spent");
    assert!(fx.notes.is_empty(), "nothing is said before it is in");
    let put = fx.changes.pop().expect("the file is offered");
    let (AnyChange::Session(SessionChange::PutOutbox(put)), reply) = faraday_app_test::changed(put)
    else {
        panic!("a file for the Outbox")
    };
    let mut state = state;
    let answer = reply(Done::Session(faraday_kernel::session::Done::PutOutbox(Ok(
        faraday_kernel::FileId::minted(9),
    ))));
    let cx = checked_cx(&h, Some(THEN + DAY));
    let fx = seen(route::<Gpg>(&mut state, answer.0, &cx));
    assert_eq!(fx.notes.len(), 1, "then that it waits");
    assert!(put.name.as_str().starts_with("ann-") && put.name.as_str().ends_with(".asc"));
    assert!(
        put.bytes
            .expose()
            .starts_with(b"-----BEGIN PGP PUBLIC KEY BLOCK-----")
    );
    assert_eq!(
        put.admit,
        faraday_kernel::session::Admit::Public(faraday_kernel::session::PublicFile::Gpg)
    );
    // A file of that name waits already, in other letters: nothing is put over it.
    let taken = held_in(
        TestView::device()
            .with_selftest_passed()
            .with_outbox_named(&put.name.as_str().to_uppercase()),
        Some(&key),
        None,
    );
    let (_, fx) = renew(&taken);
    assert!(fx.changes.is_empty());
    assert_eq!(fx.notes.len(), 1, "the person is told it exists");
    // The vault owner refused: told once, and the choice stays.
    let mut state = State::new();
    let cx = checked_cx(&h, Some(THEN + DAY));
    drop(route::<Gpg>(&mut state, Msg::Show(h.id, h.at), &cx));
    drop(route::<Gpg>(&mut state, Press::Term(1).into(), &cx));
    let msg = Msg::Edited(
        crate::Which::Renew(1),
        Err(faraday_kernel::vaults::GpgRefusal::NoRoom),
    );
    let fx = seen(route::<Gpg>(&mut state, msg, &cx));
    assert_eq!((fx.notes.len(), fx.changes.len()), (1, 0));
    assert_eq!(state.term, Some(1));
}

fn state_left(state: &mut State, cx: &Ctx<'_>) {
    drop(Gpg::notice(state, &Notice::Left, cx));
}

/// Invariant: marking a key revoked needs a known clock and sends the time; keeping a revocation sends only with a checked clock and only for a record that keeps none; a key made here keeps one, so its button is not drawn.
/// Regression: a key marked revoked at the Unix epoch, a revocation made while the clock was a guess, or a second revocation certificate made over the first.
/// Owner: app
#[test]
fn marking_revoked_and_keeping_a_revocation_ask_only_when_they_should() {
    use faraday_kernel::vaults::GpgChange;
    let key = made("Ann <ann@example.org>", 0);
    let h = held(Some(&key), None);
    let mut state = State::new();
    let cx = checked_cx(&h, Some(THEN + DAY));
    drop(route::<Gpg>(&mut state, Msg::Show(h.id, h.at), &cx));
    let none = cx_at(&h, None);
    assert_eq!(
        Gpg::refuses(&state, &Msg::Press(Press::MarkRevoked), &none.view),
        Some(Refusal::NoClock)
    );
    let mut fx = seen(route::<Gpg>(&mut state, Press::MarkRevoked.into(), &cx));
    assert_eq!(
        sent(&mut fx).map(|e| e.edit),
        Some(GpgChange::MarkRevoked(THEN + DAY))
    );
    // A key made here keeps its revocation: nothing to make.
    assert!(!drawn(&h, &state, Press::KeepRevocation));
    // One an older Faraday made has none: with a checked clock it is made at that time, and with
    // a clock only guessed, not.
    let old = held_old(&key);
    let mut state = State::new();
    let cx = checked_cx(&old, Some(THEN + DAY));
    drop(route::<Gpg>(&mut state, Msg::Show(old.id, old.at), &cx));
    let mut fx = seen(route::<Gpg>(&mut state, Press::KeepRevocation.into(), &cx));
    assert_eq!(
        sent(&mut fx).map(|e| e.edit),
        Some(GpgChange::KeepRevocation(THEN + DAY))
    );
    assert!(drawn(&old, &state, Press::KeepRevocation));
    let guess = cx_at(&old, Some(THEN + DAY));
    let fx = seen(route::<Gpg>(
        &mut state,
        Press::KeepRevocation.into(),
        &guess,
    ));
    assert!(fx.changes.is_empty());
}

/// The secret a press offered to the Secret out sheet: its file name and its text.
fn offered(outs: Vec<Out>) -> Option<(String, String, faraday_kernel::Keep)> {
    outs.into_iter().find_map(|o| match o {
        Out::Secret(out) => Some((
            out.name.as_str().to_string(),
            String::from_utf8_lossy(out.bytes.expose()).into_owned(),
            out.keep,
        )),
        _ => None,
    })
}

/// Invariant: Export the kept revocation is drawn for every key; for a key that keeps one it offers it to the Secret out sheet as `{name}-{FPR}.rev` in GnuPG's layout (nothing added to a vault), never to the Outbox or a public file; for a key that keeps none it first keeps one made at the checked clock and exports it once kept (F32), and with the clock not checked opens Set the time and makes nothing.
/// Regression: the kept certificate went to the Outbox as a public file, Export was hidden for a key that keeps none, or a revocation was kept at a clock only guessed (main ca3aaf584).
/// Owner: app
#[test]
fn the_kept_revocation_leaves_only_through_the_secret_sheet() {
    let key = made("Ann <ann@example.org>", 0);
    let h = held(Some(&key), None);
    let cx = checked_cx(&h, Some(THEN + DAY));
    let mut state = State::new();
    drop(route::<Gpg>(&mut state, Msg::Show(h.id, h.at), &cx));
    assert!(drawn(&h, &state, Press::ExportRevocation));
    let fx = seen(route::<Gpg>(
        &mut state,
        Press::ExportRevocation.into(),
        &cx,
    ));
    assert!(fx.changes.is_empty(), "nothing is written to the vault");
    let fpr: String = key
        .facts
        .fingerprint
        .iter()
        .map(|b| format!("{b:02X}"))
        .collect();
    let Some((name, text, keep)) = offered(fx.outs) else {
        panic!("the certificate is offered to the Secret out sheet");
    };
    assert_eq!(name, format!("ann-{fpr}.rev"));
    assert!(text.starts_with("This is a revocation certificate for the OpenPGP key:"));
    assert!(text.contains("\n:-----BEGIN PGP PUBLIC KEY BLOCK-----\n"));
    assert!(matches!(keep, faraday_kernel::Keep::None));
    // Once a keep made for Export is answered, the kept one is exported.
    let fx = seen(route::<Gpg>(
        &mut state,
        Msg::Edited(crate::msg::Which::KeepAndExport, Ok(())),
        &cx,
    ));
    assert_eq!(offered(fx.outs).map(|(_, t, _)| t), Some(text));
    // A key that keeps none: Export is drawn, and with a checked clock it keeps one made now
    // first, offering nothing until the keep is answered.
    let old = held_old(&key);
    let mut state = State::new();
    let cx = checked_cx(&old, Some(THEN + DAY));
    drop(route::<Gpg>(&mut state, Msg::Show(old.id, old.at), &cx));
    assert!(drawn(&old, &state, Press::ExportRevocation));
    let mut fx = seen(route::<Gpg>(
        &mut state,
        Press::ExportRevocation.into(),
        &cx,
    ));
    assert_eq!(
        sent(&mut fx).map(|e| e.edit),
        Some(faraday_kernel::vaults::GpgChange::KeepRevocation(
            THEN + DAY
        ))
    );
    assert!(offered(fx.outs).is_none());
    // A keep that kept nothing exports nothing and asks no second keep.
    let fx = seen(route::<Gpg>(
        &mut state,
        Msg::Edited(crate::msg::Which::KeepAndExport, Ok(())),
        &cx,
    ));
    assert!(fx.changes.is_empty() && offered(fx.outs).is_none());
    // With the clock only guessed, Set the time opens and nothing is kept; with no clock at all
    // the press is refused.
    let guess = cx_at(&old, Some(THEN + DAY));
    let fx = seen(route::<Gpg>(
        &mut state,
        Press::ExportRevocation.into(),
        &guess,
    ));
    assert!(fx.changes.is_empty());
    assert!(matches!(fx.outs.as_slice(), [Out::SetTime]));
    let none = cx_at(&old, None);
    assert_eq!(
        Gpg::refuses(&state, &Msg::Press(Press::ExportRevocation), &none.view),
        Some(Refusal::NoClock)
    );
}

/// The packets of a revocation file's certificate: the armour after the colon GnuPG puts before
/// its first line.
fn revocation_packets(file: &str) -> Vec<u8> {
    let Some((_, armoured)) = file.split_once("\n:") else {
        panic!("the file holds the armoured certificate");
    };
    faraday_pgp::dearmor(
        b"-----BEGIN PGP PUBLIC KEY BLOCK-----",
        b"-----END PGP PUBLIC KEY BLOCK-----",
        armoured.as_bytes(),
    )
    .map(|p| p.to_vec())
    .expect("the certificate dearmours")
}

/// Whether `packets` hold the reason-for-revocation subpacket (RFC 4880 §5.2.3.23, type 29) with
/// `code` and `text`.
fn says_reason(packets: &[u8], code: u8, text: &str) -> bool {
    let mut sub = vec![
        u8::try_from(text.len() + 2).expect("a short text"),
        29,
        code,
    ];
    sub.extend_from_slice(text.as_bytes());
    packets.windows(sub.len()).any(|w| w == sub.as_slice())
}

/// Invariant: Make a revocation opens the reason and description on the key's page; Make the revocation (button or Enter) signs at the clock checked this power-on the reason chosen and the description typed, offers the new certificate to the Secret out sheet without replacing the kept one, and the form is gone after it, once another key is shown, after Cancel and after Back; with the clock only guessed it opens Set the time and makes nothing, and with no clock it is refused.
/// Regression: a revocation made for the reason first chosen, with the description lost, at a clock only guessed, over the kept one, or a form left open on the next key.
/// Owner: app
#[test]
fn make_a_revocation_takes_its_reason_and_description_and_keeps_the_kept_one() {
    let key = made("Ann <ann@example.org>", 0);
    let h = held_two(&key, &made("Bob <bob@example.org>", 0));
    let cx = checked_cx(&h, Some(THEN + DAY));
    let mut state = State::new();
    drop(route::<Gpg>(&mut state, Msg::Show(h.id, h.at), &cx));
    assert!(drawn(&h, &state, Press::MakeRevocation));
    assert!(!drawn(&h, &state, Press::MakeTheRevocation));
    let none = cx_at(&h, None);
    assert_eq!(
        Gpg::refuses(&state, &Msg::Press(Press::MakeRevocation), &none.view),
        Some(Refusal::NoClock)
    );
    drop(route::<Gpg>(&mut state, Press::MakeRevocation.into(), &cx));
    assert!(drawn(&h, &state, Press::MakeTheRevocation));
    let key = |k| {
        Msg::Press(Press::Key(faraday_port::event::Typed {
            key: k,
            by: faraday_port::event::KeyBy::Hardware,
        }))
    };
    let make = |state: &mut State, reason: u8, text: &str, enter: bool| {
        drop(route::<Gpg>(state, Press::Reason(reason).into(), &cx));
        for c in text.chars() {
            drop(route::<Gpg>(state, key(Key::Char(c)), &cx));
        }
        let msg = if enter {
            key(Key::Enter)
        } else {
            Press::MakeTheRevocation.into()
        };
        seen(route::<Gpg>(state, msg, &cx))
    };
    // With the clock only guessed, neither the button nor Enter makes one: Set the time opens,
    // and the form stays.
    let guess = cx_at(&h, Some(THEN + DAY));
    for msg in [Press::MakeTheRevocation.into(), key(Key::Enter)] {
        let fx = seen(route::<Gpg>(&mut state, msg, &guess));
        assert!(matches!(fx.outs.as_slice(), [Out::SetTime]));
        assert!(state.is_revoking());
    }
    // With no clock at all, both are refused.
    for msg in [Press::MakeTheRevocation.into(), key(Key::Enter)] {
        assert_eq!(
            Gpg::refuses(&state, &msg, &none.view),
            Some(Refusal::NoClock)
        );
    }
    let fx = make(&mut state, 1, "My key was stolen", false);
    assert!(fx.changes.is_empty(), "the kept one stays");
    let Some((name, first, _)) = offered(fx.outs) else {
        panic!("offered to the Secret out sheet");
    };
    assert!(name.ends_with(".rev") && name.starts_with("ann-"));
    assert!(first.contains(
        "\n:-----BEGIN PGP PUBLIC KEY BLOCK-----\nComment: This is a revocation certificate\n"
    ));
    // Compromised is menu 1 and code 2; the description and the checked clock are in it.
    let packets = revocation_packets(&first);
    assert!(says_reason(&packets, 2, "My key was stolen"));
    assert_eq!(faraday_pgp::signature_time(&packets), Some(THEN + DAY));
    assert!(!state.is_revoking(), "the form is gone after it");
    // Another reason and no description is another certificate; Enter makes it as the button does.
    drop(route::<Gpg>(&mut state, Press::MakeRevocation.into(), &cx));
    let fx = make(&mut state, 3, "", true);
    let Some((_, second, _)) = offered(fx.outs) else {
        panic!("Enter makes it");
    };
    // No longer used is menu 3 and code 3, with no description.
    assert!(says_reason(&revocation_packets(&second), 3, ""));
    // Another key shown, Cancel and Back put the form away.
    drop(route::<Gpg>(&mut state, Press::MakeRevocation.into(), &cx));
    let bob = h.second.expect("the second key");
    drop(route::<Gpg>(&mut state, Msg::Show(h.id, bob), &cx));
    assert!(!state.is_revoking());
    drop(route::<Gpg>(&mut state, Press::MakeRevocation.into(), &cx));
    drop(route::<Gpg>(
        &mut state,
        Press::RevocationCancel.into(),
        &cx,
    ));
    assert!(!state.is_revoking());
    drop(route::<Gpg>(&mut state, Press::MakeRevocation.into(), &cx));
    drop(route::<Gpg>(&mut state, Press::Back.into(), &cx));
    assert!(!state.is_revoking());
}

/// Invariant: the camera is asked for a paperkey's code only while a restore is under way and outside Practice, and a code that comes when none was asked for, or a second one for the same ask, is dropped.
/// Regression: a scan answered after the restore was left, or twice, wrote a stranger's lines over the person's own.
/// Owner: app
#[test]
fn a_paperkey_scan_answers_only_the_ask_that_asked() {
    let key = made("Ann <ann@example.org>", 0);
    let text = paperkey_of(&key);
    let h = held(None, None);
    let cx = cx_at(&h, Some(THEN + DAY));
    let mut state = State::new();
    assert_eq!(
        Gpg::refuses(&state, &Msg::Press(Press::Scan), &cx.view),
        Some(Refusal::NoRestore)
    );
    drop(route::<Gpg>(
        &mut state,
        Msg::Begin(certificate_of(&key), Vec::new()),
        &cx,
    ));
    // A code nobody asked for.
    drop(route::<Gpg>(
        &mut state,
        Msg::Code(SecretText::of(&text)),
        &cx,
    ));
    assert_eq!(state.restore.as_ref().map(|l| l.checked()), Some(0));
    let fx = seen(route::<Gpg>(&mut state, Press::Scan.into(), &cx));
    assert!(matches!(
        fx.outs.as_slice(),
        [Out::Scan(faraday_kernel::ScanFor::Paperkey)]
    ));
    drop(route::<Gpg>(
        &mut state,
        Msg::Code(SecretText::of(&text)),
        &cx,
    ));
    let taken = state.restore.as_ref().map(|l| l.checked());
    assert!(taken > Some(0), "the asked scan is taken");
    // The same code again with no ask out: dropped, nothing more is taken.
    drop(route::<Gpg>(
        &mut state,
        Msg::Code(SecretText::of("00 04 ff")),
        &cx,
    ));
    assert_eq!(state.restore.as_ref().map(|l| l.checked()), taken);
    // An ask left by Left, a new restore and a lock does not answer for the next restore.
    drop(route::<Gpg>(&mut state, Press::Scan.into(), &cx));
    state_left(&mut state, &cx);
    for _ in 0..2 {
        drop(route::<Gpg>(
            &mut state,
            Msg::Begin(certificate_of(&key), Vec::new()),
            &cx,
        ));
        drop(route::<Gpg>(
            &mut state,
            Msg::Code(SecretText::of(&text)),
            &cx,
        ));
        assert_eq!(state.restore.as_ref().map(|l| l.checked()), Some(0));
        // Asked, then a new restore begun without leaving, and then a lock.
        drop(route::<Gpg>(&mut state, Press::Scan.into(), &cx));
    }
    drop(route::<Gpg>(
        &mut state,
        Msg::Begin(certificate_of(&key), Vec::new()),
        &cx,
    ));
    drop(route::<Gpg>(
        &mut state,
        Msg::Code(SecretText::of(&text)),
        &cx,
    ));
    assert_eq!(state.restore.as_ref().map(|l| l.checked()), Some(0));
    drop(route::<Gpg>(&mut state, Press::Scan.into(), &cx));
    state.at_lock();
    drop(route::<Gpg>(
        &mut state,
        Msg::Begin(certificate_of(&key), Vec::new()),
        &cx,
    ));
    drop(route::<Gpg>(
        &mut state,
        Msg::Code(SecretText::of(&text)),
        &cx,
    ));
    assert_eq!(state.restore.as_ref().map(|l| l.checked()), Some(0));
    let demo = held_in(TestView::demo(), None, None);
    assert_eq!(
        Gpg::refuses(&state, &Msg::Press(Press::Scan), &demo.view.ctx().view),
        Some(Refusal::Practice)
    );
}

/// The key shown and a view whose Inbox holds `files` (named, in order), as Files holds them.
fn signing(files: &[&str], outbox: &[&str]) -> (Held, State) {
    let mut view = TestView::device().with_selftest_passed();
    for f in files {
        view = view.with_inbox_file(f, faraday_kernel::session::FileKind::Other);
    }
    for f in outbox {
        view = view.with_outbox_named(f);
    }
    let key = made("Ann <ann@example.org>", 0);
    let h = held_in(view, Some(&key), None);
    let mut state = State::new();
    let cx = cx_at(&h, Some(THEN + DAY));
    drop(route::<Gpg>(&mut state, Msg::Show(h.id, h.at), &cx));
    (h, state)
}

/// Each `ReadFile` of `fx` answered with the bytes of its file (`bytes` in the Inbox's order),
/// the answers sent back; what they led to, as one effect.
fn read_all(
    state: &mut State,
    h: &Held,
    fx: faraday_app_test::Seen<Msg, Out>,
    bytes: &[&[u8]],
) -> faraday_app_test::Seen<Msg, Out> {
    use faraday_kernel::shared::{AnyChange, Done, session};
    let cx = cx_at(h, Some(THEN + DAY));
    let mut sent = Vec::new();
    for change in fx.changes {
        let (any, reply) = faraday_app_test::changed(change);
        let AnyChange::Session(session::Change::ReadFile(read)) = any else {
            panic!("only files are read")
        };
        let at = cx
            .view
            .session
            .inbox()
            .iter()
            .position(|f| f.id == read.0)
            .expect("a file of the Inbox");
        let answer = Ok(faraday_port::bytes::Bytes::new(bytes[at].to_vec()));
        sent.push(reply(Done::Session(session::Done::ReadFile(answer))).0);
    }
    let mut all = seen(faraday_kernel::Effects::<Msg, Out>::none());
    for msg in sent {
        let fx = seen(route::<Gpg>(state, msg, &cx));
        all.changes.extend(fx.changes);
        all.notes.extend(fx.notes);
        all.outs.extend(fx.outs);
    }
    all
}

/// The page opened and read, and the lone file ticked: Sign, the sheet and the hold pressed.
fn hold_signing(state: &mut State, h: &Held, bytes: &[&[u8]]) -> faraday_app_test::Seen<Msg, Out> {
    let cx = cx_at(h, Some(THEN + DAY));
    let fx = seen(route::<Gpg>(state, Press::Sign.into(), &cx));
    drop(read_all(state, h, fx, bytes));
    drop(route::<Gpg>(state, Press::SignSheet.into(), &cx));
    seen(route::<Gpg>(state, Press::SignHold.into(), &cx))
}

/// Invariant: Sign a file's hold reads each ticked file again and signs it only while its bytes are those ticked and no file of the signature's name, in any letter case, waits in the Outbox; a signature is one detached armoured block named `{file}.asc`, and the person is told how many wait or why one did not.
/// Regression: a file replaced after it was ticked was signed, a signature was made of other bytes than the ticked ones, or one was written over a waiting file of its name, in any letter case (main da6c56035).
/// Owner: app
#[test]
fn the_hold_signs_a_ticked_file_only_while_it_is_unchanged_and_its_signature_is_free() {
    use faraday_kernel::shared::{AnyChange, Done, session};
    let ticked: &[u8] = b"hello\n";
    // The file is read, ticked as the only one, and signed once its bytes still hash the same.
    let (h, mut state) = signing(&["a.txt"], &[]);
    let fx = hold_signing(&mut state, &h, &[ticked]);
    let cx = cx_at(&h, Some(THEN + DAY));
    let mut fx = read_all(&mut state, &h, fx, &[ticked]);
    assert!(
        fx.notes.is_empty(),
        "nothing is told before the signature is placed"
    );
    let put = fx
        .changes
        .pop()
        .expect("the signature is offered to the Outbox");
    let (any, reply) = faraday_app_test::changed(put);
    let AnyChange::Session(session::Change::PutOutbox(put)) = any else {
        panic!("a file for the Outbox")
    };
    assert_eq!(put.name.as_str(), "a.txt.asc");
    let cert = faraday_pgp::Certificate::read(&certificate_of(&made("Ann <ann@example.org>", 0)))
        .expect("the key's certificate");
    assert_eq!(
        faraday_pgp::verify_detached(&cert, ticked, put.bytes.expose()),
        Ok(THEN + DAY),
        "the key's signature over the bytes ticked, at the clock's time"
    );
    let msg = reply(Done::Session(session::Done::PutOutbox(Ok(
        faraday_kernel::FileId::minted(500),
    ))))
    .0;
    let told = seen(route::<Gpg>(&mut state, msg, &cx));
    assert_eq!(
        told.notes.len(),
        1,
        "the person is told one signature waits"
    );
    // The file changed after it was ticked: not signed, and the person is told.
    let (h, mut state) = signing(&["a.txt"], &[]);
    let fx = hold_signing(&mut state, &h, &[ticked]);
    let fx = read_all(&mut state, &h, fx, &[b"changed\n"]);
    assert!(fx.changes.is_empty());
    assert_eq!(fx.notes.len(), 1);
    // A signature of that name waits, in other letters: nothing is put over it.
    let (h, mut state) = signing(&["a.txt"], &["A.TXT.ASC"]);
    let fx = hold_signing(&mut state, &h, &[ticked]);
    let fx = read_all(&mut state, &h, fx, &[ticked]);
    assert!(
        fx.changes.is_empty(),
        "a file of that name in other letters is not replaced"
    );
    assert_eq!(fx.notes.len(), 1);
}

/// Invariant: the signing page takes only the answers of the listing it asked: a read for another ticket, for an Inbox file not asked for, or a second one for a file already listed adds nothing; leaving the page and a lock take the files read off it.
/// Regression: a late read of an earlier listing, or of a signature file never asked for, put files on the page, and the hashes and texts of files stayed after Left and Lock.
/// Owner: app
#[test]
fn only_the_listing_asked_is_taken_and_leaving_or_a_lock_takes_it_away() {
    let (h, mut state) = signing(&["a.txt", "x.txt.asc"], &[]);
    let cx = cx_at(&h, Some(THEN + DAY));
    let (a, x) = (cx.view.session.inbox()[0].id, cx.view.session.inbox()[1].id);
    let files = |s: &State| s.sign.as_ref().map_or(0, |p| p.files.len());
    // Two listings: the first one's answers are stale.
    let first = seen(route::<Gpg>(&mut state, Press::Sign.into(), &cx));
    let second = seen(route::<Gpg>(&mut state, Press::Sign.into(), &cx));
    let stale = read_all(&mut state, &h, first, &[b"one", b"two"]);
    assert!(stale.changes.is_empty());
    assert_eq!(files(&state), 0);
    // The live ticket, for an Inbox file the page did not ask for: dropped.
    let Msg::Listed(ticket, id, bytes) = answer_read(second, Some(b"one")) else {
        panic!("the answer is a listed file")
    };
    assert_eq!(id, a);
    let again = || Ok(faraday_port::bytes::Bytes::new(b"one".to_vec()));
    drop(route::<Gpg>(
        &mut state,
        Msg::Listed(ticket, x, again()),
        &cx,
    ));
    assert_eq!(files(&state), 0);
    // The file asked for is listed once, however often it is answered.
    drop(route::<Gpg>(&mut state, Msg::Listed(ticket, a, bytes), &cx));
    drop(route::<Gpg>(
        &mut state,
        Msg::Listed(ticket, a, again()),
        &cx,
    ));
    assert_eq!(files(&state), 1);
    assert!(state.holds().typed, "the files read are held");
    // Left takes the page and what it read away; so does a lock.
    state_left(&mut state, &cx);
    assert!(state.sign.is_none());
    let fx = seen(route::<Gpg>(&mut state, Msg::Show(h.id, h.at), &cx));
    drop(fx);
    let fx = seen(route::<Gpg>(&mut state, Press::Sign.into(), &cx));
    drop(read_all(&mut state, &h, fx, &[b"one", b"two"]));
    assert_eq!(files(&state), 1);
    state.at_lock();
    assert!(state.sign.is_none());
    assert!(!state.holds().typed);
}

/// Invariant: a file still being read for the signing page when Set the time is pressed on Sign with {key} is asked for again when Set the time is done, and listed with the ticks as they were (F63).
/// Regression: the trip to Set the time dropped the reads still under way, so a large file being hashed when the person pressed Set the time never came back to the list.
/// Owner: app
#[test]
fn a_file_still_read_at_set_the_time_is_listed_on_the_way_back() {
    let (h, mut state) = signing(&["small.txt", "large.iso"], &[]);
    let cx = cx_at(&h, Some(THEN + DAY));
    let large = cx.view.session.inbox()[1].id;
    let bytes: &[&[u8]] = &[b"small", b"large"];
    let files = |s: &State| s.sign.as_ref().map_or(0, |p| p.files.len());
    let ticks = |s: &State| s.sign.as_ref().map(|p| p.ticks.clone());
    // The small file answers; the large one's read has not.
    let mut fx = seen(route::<Gpg>(&mut state, Press::Sign.into(), &cx));
    assert_eq!(fx.changes.len(), 2);
    let small = answer_read(
        faraday_app_test::Seen {
            changes: vec![fx.changes.remove(0)],
            ..seen(faraday_kernel::Effects::<Msg, Out>::none())
        },
        Some(bytes[0]),
    );
    drop(route::<Gpg>(&mut state, small, &cx));
    assert_eq!(files(&state), 1);
    drop(route::<Gpg>(&mut state, Press::Tick(0).into(), &cx));
    drop(route::<Gpg>(&mut state, Press::SignSheet.into(), &cx));
    let ticked = ticks(&state);
    let out = seen(route::<Gpg>(&mut state, Press::SetTime.into(), &cx));
    assert!(matches!(out.outs.as_slice(), [Out::SetTimeAndBack]));
    state_left(&mut state, &cx);
    // The large file's first answer comes while Set the time is shown: dropped.
    let late = answer_read(fx, Some(bytes[1]));
    drop(route::<Gpg>(&mut state, late, &cx));
    assert_eq!(files(&state), 1);
    // Back from Set the time: the large file is asked for again and listed, the ticks unchanged.
    let back = seen(route::<Gpg>(&mut state, Msg::TimeBack, &cx));
    assert_eq!(back.changes.len(), 1, "the large file is asked for again");
    drop(read_all(&mut state, &h, back, bytes));
    let page = state.sign.as_ref().expect("the signing page stays");
    assert!(page.sheet, "the sheet is up");
    assert!(page.files.iter().any(|f| f.id == large));
    assert_eq!(files(&state), 2);
    assert_eq!(ticks(&state), ticked);
    // A second way back asks nothing more.
    let again = seen(route::<Gpg>(&mut state, Msg::TimeBack, &cx));
    assert!(again.changes.is_empty());
}

/// Invariant: the hold signs nothing, and asks for no file, with no sheet up, with the clock not known or once another key is shown; Sign with nothing ticked opens no sheet.
/// Regression: a hold pressed with no sheet, no clock or on a page opened for another key signed.
/// Owner: app
#[test]
fn the_hold_signs_nothing_without_its_sheet_a_clock_or_the_key_it_was_opened_for() {
    let key = made("Ann <ann@example.org>", 0);
    let other = made("Bob <bob@example.org>", 0);
    let mut view = TestView::device().with_selftest_passed();
    view = view.with_inbox_file("a.txt", faraday_kernel::session::FileKind::Other);
    view = view.with_inbox_file("b.txt", faraday_kernel::session::FileKind::Other);
    let h = held_two_in(view, &key, &other);
    let cx = cx_at(&h, Some(THEN + DAY));
    let page = |state: &mut State, tick: bool| {
        let _ = route::<Gpg>(state, Msg::Show(h.id, h.at), &cx);
        let fx = seen(route::<Gpg>(state, Press::Sign.into(), &cx));
        drop(read_all(state, &h, fx, &[b"one", b"two"]));
        if tick {
            drop(route::<Gpg>(state, Press::Tick(0).into(), &cx));
        }
    };
    let nothing = |fx: faraday_app_test::Seen<Msg, Out>| fx.changes.is_empty();
    // Two files and none ticked: Sign opens no sheet.
    let mut state = State::new();
    page(&mut state, false);
    drop(route::<Gpg>(&mut state, Press::SignSheet.into(), &cx));
    assert!(state.sign.as_ref().is_some_and(|p| !p.sheet));
    // Ticked, but no sheet: the hold asks for nothing.
    let mut state = State::new();
    page(&mut state, true);
    assert!(nothing(seen(route::<Gpg>(
        &mut state,
        Press::SignHold.into(),
        &cx
    ))));
    // The sheet up, then no clock: the hold asks for nothing.
    drop(route::<Gpg>(&mut state, Press::SignSheet.into(), &cx));
    assert!(state.sign.as_ref().is_some_and(|p| p.sheet));
    let no_clock = cx_at(&h, None);
    assert!(nothing(seen(route::<Gpg>(
        &mut state,
        Press::SignHold.into(),
        &no_clock
    ))));
    // Another key shown after the page was opened and a file ticked: nothing is signed.
    let mut state = State::new();
    page(&mut state, true);
    let second = h.second.expect("a second key");
    drop(route::<Gpg>(&mut state, Msg::Show(h.id, second), &cx));
    drop(route::<Gpg>(&mut state, Press::SignSheet.into(), &cx));
    assert!(nothing(seen(route::<Gpg>(
        &mut state,
        Press::SignHold.into(),
        &cx
    ))));
}

/// The one `ReadFile` of `fx` answered with `bytes` (or no file), the message that comes back.
fn answer_read(mut fx: faraday_app_test::Seen<Msg, Out>, bytes: Option<&[u8]>) -> Msg {
    use faraday_kernel::shared::{AnyChange, Done, session};
    let (any, reply) = faraday_app_test::changed(fx.changes.remove(0));
    assert!(matches!(
        any,
        AnyChange::Session(session::Change::ReadFile(_))
    ));
    let answer = match bytes {
        Some(b) => Ok(faraday_port::bytes::Bytes::new(b.to_vec())),
        None => <session::ReadFile as faraday_kernel::shared::Change>::fault(),
    };
    reply(Done::Session(session::Done::ReadFile(answer))).0
}

/// Invariant: a public key chosen from Files is read through its handle and the restore begins from what is read; the answer of an earlier choice is dropped, a file gone from Files is told as gone, and in Practice nothing is chosen.
/// Regression: the public key a restore begins from could only be handed in by message, and a late answer began a restore from the wrong key.
/// Owner: app
#[test]
fn a_public_key_chosen_from_files_begins_the_restore_it_names() {
    let key = made("Ann <ann@example.org>", 0);
    let (h, mut state) = signing(&["ann.asc", "bob.asc"], &[]);
    let cx = cx_at(&h, Some(THEN));
    let (ann, bob) = (cx.view.session.inbox()[0].id, cx.view.session.inbox()[1].id);
    let first = seen(route::<Gpg>(&mut state, Msg::Choose(ann, Vec::new()), &cx));
    let second = seen(route::<Gpg>(&mut state, Msg::Choose(bob, Vec::new()), &cx));
    let late = answer_read(first, Some(&certificate_of(&key)));
    drop(route::<Gpg>(&mut state, late, &cx));
    assert!(
        !state.is_restoring(),
        "the earlier choice is no longer asked"
    );
    let answer = answer_read(second, Some(&certificate_of(&key)));
    drop(route::<Gpg>(&mut state, answer, &cx));
    assert!(state.is_restoring());
    let gone = seen(route::<Gpg>(&mut state, Msg::Choose(ann, Vec::new()), &cx));
    let answer = answer_read(gone, None);
    drop(route::<Gpg>(&mut state, answer, &cx));
    assert!(!state.is_restoring());
    assert_eq!(state.begin_fault, Some(Fault::FileGone));
    let practice = held_in(TestView::demo(), None, None);
    assert_eq!(
        Gpg::refuses(
            &state,
            &Msg::Choose(ann, Vec::new()),
            &practice.view.ctx().view
        ),
        Some(Refusal::Practice)
    );
}

/// Invariant: the signature time reads in the person's zone, date, time of day and `UTC` with its offset, the date moving over midnight with the zone; with no zone chosen it reads in UTC and says so.
/// Regression: the sheet showed the UTC date alone, so a person east of UTC near midnight signed a key's file with a date other than the one on their wall.
/// Owner: app
#[test]
fn the_signature_time_reads_in_the_zone_chosen() {
    // 2026-12-08 23:30:05 UTC.
    let at = 1_796_772_605;
    assert_eq!(
        rules::clock_reading(at, None).as_str(),
        "2026-12-08 23:30:05 UTC"
    );
    assert_eq!(
        rules::clock_reading(at, Some(150)).as_str(),
        "2026-12-09 02:00:05 UTC+02:30"
    );
    assert_eq!(
        rules::clock_reading(at, Some(-90)).as_str(),
        "2026-12-08 22:00:05 UTC-01:30"
    );
}

/// Invariant: Restore a GPG key lists the public keys of Files, one Faraday does not restore under the others with why, and a press on a row restores from that row's file; the row not restored, and the answers of a sheet closed since, restore nothing.
/// Regression: the rows took the order of Files, the key not restored among the others, so a press restored from another row's file.
/// Owner: app
#[test]
fn a_row_of_the_restore_sheet_restores_from_its_own_file() {
    use faraday_kernel::session::FileKind;
    let view = TestView::device()
        .with_selftest_passed()
        .with_inbox_file("odd.asc", FileKind::Gpg)
        .with_inbox_file("ann.asc", FileKind::Gpg);
    let h = held_in(view, None, None);
    let cx = cx_at(&h, Some(THEN));
    let ann = cx.view.session.inbox()[1].id;
    // A key GnuPG made with no signing subkey: listed, and not restored.
    let odd = include_bytes!("../../../../tools/vectors/paperkey/gpg-no-subkey.asc");
    let good = certificate_of(&made("Ann <ann@example.org>", 0));
    let files: &[&[u8]] = &[odd, &good];
    let mut state = State::new();
    let picked = |state: &mut State, k: u32| {
        seen(route::<Gpg>(state, Press::Pick(k).into(), &cx))
            .outs
            .pop()
    };
    let closed = seen(route::<Gpg>(&mut state, Msg::Sheet(Vec::new()), &cx));
    drop(route::<Gpg>(&mut state, Press::PickCancel.into(), &cx));
    let open = seen(route::<Gpg>(&mut state, Msg::Sheet(Vec::new()), &cx));
    drop(read_all(&mut state, &h, closed, files));
    assert!(picked(&mut state, 0).is_none(), "a closed sheet's answers");
    drop(read_all(&mut state, &h, open, files));
    assert!(picked(&mut state, 1).is_none(), "the key not restored");
    assert!(matches!(picked(&mut state, 0), Some(Out::Restore(id)) if id == ann));
}
