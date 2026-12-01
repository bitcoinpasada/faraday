//! GPG keys: when a key signs, the paperkey behind its eye, and a key restored from its
//! paperkey.

use std::sync::OnceLock;

use faraday_app_test::{TestView, seen, test_compute};
use faraday_crypto::Zeroizing;
use faraday_kernel::{AtLock, Ctx, Edits, Feature, Notice, route, vaults};
use faraday_keys::gpg::{Made, create};
use faraday_keys::job::StretchJob;
use faraday_keys::vault::{OpenVaults, SEAL_RANDOM_LEN, VaultId, gpg_field};
use faraday_organisms::content::Block;
use faraday_pgp::{Armor, armor};
use faraday_port::Text;
use faraday_port::event::Key;
use faraday_present::Present;
use faraday_text::secret::SecretText;
use faraday_vault::Cost;

use crate::rules::{self, Unusable};
use crate::{Fault, Gpg, Msg, Out, Press, Refusal, State};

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
                passes: 3,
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
    let mut h = held(Some(first), None);
    let mut shelf = OpenVaults::default();
    let stretched = StretchJob::open(file().clone(), SecretText::of("abc")).run(test_compute());
    let Ok((id, _)) = shelf.adopt(stretched) else {
        panic!("the vault file opens")
    };
    h.at = shelf.insert(id, &first.key).expect("the first goes in");
    h.second = shelf.insert(id, &second.key);
    h.view = TestView::device()
        .with_selftest_passed()
        .with_vaults(Box::new(Shelf(shelf)));
    h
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
            .filter_map(|b| match b {
                Block::Fact { value, .. } if value.is_secret() => Some(value.as_str().to_owned()),
                Block::Field(f) if f.text.is_secret() => Some(f.text.as_str().to_owned()),
                _ => None,
            })
            .collect()
    })
}

/// Shows key 0 and answers the eye's gate as the device check does when nothing is held.
fn open_the_eye(h: &Held, state: &mut State) {
    let cx = cx_at(h, Some(THEN + DAY));
    drop(Gpg::update(state, Msg::Show(h.id, h.at), &cx));
    let out = seen(Gpg::update(state, Press::Eye.into(), &cx)).outs;
    let Some(Out::Reveal(gate)) = out.into_iter().next() else {
        panic!("the eye asks the device check")
    };
    drop(Gpg::update(state, Msg::Cleared(gate), &cx));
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

/// Invariant: Sign a file with a key that is revoked, past its term or made after now tells the person why and sends nothing; with a usable key it sends the key and the clock's time, and with no clock the press is refused before it reaches the key.
/// Regression: signing went on with a revoked or expired key.
/// Owner: app
#[test]
fn sign_a_file_is_refused_for_an_unusable_key() {
    let key = made("Ann <ann@example.org>", 10 * DAY);
    let sign = |h: &Held, at: Option<u32>| {
        let mut state = State::new();
        let cx = cx_at(h, at);
        drop(Gpg::update(&mut state, Msg::Show(h.id, h.at), &cx));
        seen(route::<Gpg>(&mut state, Press::Sign.into(), &cx))
    };
    let usable = held(Some(&key), None);
    let fx = sign(&usable, Some(THEN + DAY));
    assert!(
        matches!(fx.outs.as_slice(), [Out::Sign(_, at, t)] if *at == usable.at && *t == THEN + DAY)
    );
    assert!(fx.notes.is_empty());
    for (h, at) in [
        (held(Some(&key), Some(THEN + 5)), THEN + DAY),
        (held(Some(&key), None), THEN + 11 * DAY),
        (held(Some(&key), None), THEN - 30),
    ] {
        let fx = sign(&h, Some(at));
        assert!(fx.outs.is_empty(), "nothing is sent for an unusable key");
        assert_eq!(fx.notes.len(), 1, "the person is told why");
    }
    // No clock: refused before the update, with one note and no key looked at.
    let fx = sign(&usable, None);
    assert!(fx.outs.is_empty());
    assert_eq!(fx.notes.len(), 1);
    let mut state = State::new();
    let cx = cx_at(&usable, None);
    drop(Gpg::update(
        &mut state,
        Msg::Show(usable.id, usable.at),
        &cx,
    ));
    assert_eq!(
        Gpg::refuses(&state, &Msg::Press(Press::Sign), &cx.view),
        Some(Refusal::NoClock)
    );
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
    drop(Gpg::update(&mut state, Msg::Show(h.id, h.at), &cx));
    let Some(Out::Reveal(first)) = seen(Gpg::update(&mut state, Press::Eye.into(), &cx))
        .outs
        .into_iter()
        .next()
    else {
        panic!("the eye asks the device check")
    };
    assert!(secrets(&h, &state).is_empty(), "nothing before the answer");
    // Pressed again, the new gate replaces the old: the first answer is stale.
    let Some(Out::Reveal(second)) = seen(Gpg::update(&mut state, Press::Eye.into(), &cx))
        .outs
        .into_iter()
        .next()
    else {
        panic!("asked again")
    };
    assert!(first != second);
    drop(Gpg::update(&mut state, Msg::Cleared(first), &cx));
    assert!(secrets(&h, &state).is_empty(), "a stale gate makes none");
    drop(Gpg::update(&mut state, Msg::Cleared(second), &cx));
    let shown = secrets(&h, &state);
    assert_eq!(shown.len(), 1, "the paperkey is on the page");
    assert!(shown[0].contains("00 04"), "it is the paperkey's lines");
    for exit in 0..5 {
        match exit {
            0 => drop(Gpg::notice(&mut state, &Notice::Hide, &cx)),
            1 => drop(Gpg::notice(&mut state, &Notice::Left, &cx)),
            2 => {
                let bob = h.second.expect("the second key");
                drop(Gpg::update(&mut state, Msg::Show(h.id, bob), &cx));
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
}

/// The paperkey's lines typed back as a person types them.
fn type_lines(state: &mut State, h: &Held, text: &str) {
    let cx = cx_at(h, Some(THEN + DAY));
    for line in text.lines() {
        for c in line.chars() {
            drop(Gpg::update(state, Msg::Key(Key::Char(c)), &cx));
        }
        drop(Gpg::update(state, Msg::Key(Key::Enter), &cx));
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

/// Invariant: the paperkey typed back line by line, each line ending by itself at its last digit, restores the key it was made from: the same fingerprint, sent up once Restore the key is pressed.
/// Regression: a paperkey that did not check was taken, or one that did was refused, and a restored key was another key.
/// Owner: app
#[test]
fn a_typed_paperkey_restores_its_key() {
    let key = made("Ann <ann@example.org>", 0);
    let text = paperkey_of(&key);
    let empty = held(None, None);
    let cx = cx_at(&empty, Some(THEN + DAY));
    let mut state = State::new();
    drop(Gpg::update(
        &mut state,
        Msg::Begin(certificate_of(&key), vec![(empty.id, Text::of("a.kdbx"))]),
        &cx,
    ));
    assert!(state.is_restoring());
    type_lines(&mut state, &empty, &text);
    let fx = seen(route::<Gpg>(&mut state, Press::Restore.into(), &cx));
    let [Out::Restored(restored)] = fx.outs.as_slice() else {
        panic!("the key is restored")
    };
    let original = {
        let h = held(Some(&key), None);
        let store = h.view.ctx().view.vaults.open();
        faraday_keys::vault::gpg_facts(store.records(h.id).get(h.at).expect("key"))
            .expect("facts")
            .fingerprint
    };
    assert_eq!(restored.made.facts.fingerprint, original);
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
    drop(Gpg::update(
        &mut state,
        Msg::Begin(certificate_of(&key), vec![(h.id, Text::of("a.kdbx"))]),
        &cx,
    ));
    type_lines(&mut state, &h, &text);
    let fx = seen(route::<Gpg>(&mut state, Press::Restore.into(), &cx));
    assert!(fx.outs.is_empty());
    let refused = state.restore.as_ref().and_then(|l| l.refused.as_ref());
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
    drop(Gpg::update(
        &mut state,
        Msg::Begin(certificate_of(&key), Vec::new()),
        &cx,
    ));
    for c in "  1: 0".chars() {
        drop(Gpg::update(&mut state, Msg::Key(Key::Char(c)), &cx));
    }
    drop(Gpg::update(&mut state, Msg::Key(Key::Char('g')), &cx));
    let live = state.restore.as_ref().expect("restoring");
    assert_eq!(live.error, Some(Fault::Chars));
    assert_eq!(live.typed.as_str(), "  1: 0", "the line is kept");
    // A line with a changed digit: ends by itself at its last digit, its CRC does not match, so
    // it runs on; Next line says why.
    let mut state = State::new();
    drop(Gpg::update(
        &mut state,
        Msg::Begin(certificate_of(&key), Vec::new()),
        &cx,
    ));
    let bad = first.replacen("00 04", "00 05", 1);
    for c in bad.chars() {
        drop(Gpg::update(&mut state, Msg::Key(Key::Char(c)), &cx));
    }
    drop(Gpg::update(&mut state, Press::Next.into(), &cx));
    let live = state.restore.as_ref().expect("restoring");
    assert_eq!(live.error, Some(Fault::Crc(1)));
    assert_eq!(live.checked(), 0);
}

/// Invariant: a lock wipes the paperkey lines typed and checked, leaves no restore, and counts nothing held; the page shows no line after it.
/// Regression: lines of a paperkey stayed in memory and on the page after Lock.
/// Owner: app
#[test]
fn a_lock_wipes_the_lines_of_a_restore() {
    let key = made("Ann <ann@example.org>", 0);
    let text = paperkey_of(&key);
    let empty = held(None, None);
    let cx = cx_at(&empty, Some(THEN));
    let mut state = State::new();
    drop(Gpg::update(
        &mut state,
        Msg::Begin(certificate_of(&key), Vec::new()),
        &cx,
    ));
    let first = text.lines().next().expect("a first line");
    for c in first.chars() {
        drop(Gpg::update(&mut state, Msg::Key(Key::Char(c)), &cx));
    }
    assert!(state.holds().typed, "a line checked is a secret on its way");
    for c in "  2: 1".chars() {
        drop(Gpg::update(&mut state, Msg::Key(Key::Char(c)), &cx));
    }
    assert_eq!(secrets(&empty, &state), vec!["  2: 1".to_owned()]);
    state.at_lock();
    assert!(!state.holds().typed);
    assert!(!state.is_restoring());
    assert!(secrets(&empty, &state).is_empty());
}

/// Invariant: in Practice no restore begins, and Restore the key with a stick in the way is refused; a public key that is not one Faraday takes is refused with why.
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
    let device = held(None, None);
    let cx = cx_at(&device, Some(THEN));
    let mut state = State::new();
    drop(Gpg::update(
        &mut state,
        Msg::Begin(b"not a key".to_vec(), Vec::new()),
        &cx,
    ));
    assert!(!state.is_restoring());
    assert_eq!(state.begin_fault, Some(Fault::NotPublic));
    drop(Gpg::update(
        &mut state,
        Msg::Begin(certificate_of(&key), Vec::new()),
        &cx,
    ));
    let stuck = held_in(TestView::device(), None, None);
    assert_eq!(
        Gpg::refuses(&state, &Msg::Press(Press::Restore), &stuck.view.ctx().view),
        Some(Refusal::RemoveFirst),
        "the self-test has not passed"
    );
}
