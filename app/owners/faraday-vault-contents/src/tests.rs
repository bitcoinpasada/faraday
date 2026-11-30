//! Inside a vault: secrets on show only on the selected record's own page and wiped when hidden,
//! left or locked; what the search matches; what the lock empties.

use std::sync::OnceLock;

use faraday_app_test::{TestView, seen, test_compute};
use faraday_bip::bip39::Language;
use faraday_crypto::Zeroizing;
use faraday_kernel::{AtLock, Edits, Feature, Gate, Notice, vaults};
use faraday_keys::job::StretchJob;
use faraday_keys::vault::{OpenVaults, SEAL_RANDOM_LEN, VaultId};
use faraday_organisms::content::Block;
use faraday_port::event::Key;
use faraday_text::Text;
use faraday_text::secret::SecretText;
use faraday_vault::records::{field, kind, words_payload};
use faraday_vault::{Cost, Record};

use crate::msg::Secret;
use crate::{Msg, Out, Press, State, VaultContents};

const WORDS: &str =
    "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";

/// A vault file made once: a Light vault under the passphrase "abc".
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

/// The vaults a view reads: one store.
struct Shelf(OpenVaults, Option<VaultId>);

impl vaults::Read for Shelf {
    fn open(&self) -> &OpenVaults {
        &self.0
    }
    fn current(&self) -> Option<VaultId> {
        self.1
    }
    fn edits(&self) -> Edits {
        Edits::NONE
    }
}

/// What the vault holds: an entry (index 1 after the label), a second entry, a note, a wallet
/// and a key.
struct Held {
    view: TestView,
    id: VaultId,
    second: VaultId,
}

fn held() -> Held {
    let mut store = OpenVaults::default();
    let stretched = StretchJob::open(file().clone(), SecretText::of("abc")).run(test_compute());
    let Ok((id, _)) = store.adopt(stretched) else {
        panic!("the vault file opens")
    };
    let mnemonic = faraday_keys::words::parse(test_compute(), Language::English, WORDS).ok();
    // A second open vault (the same file again: the store keeps each slot apart).
    let again = StretchJob::open(file().clone(), SecretText::of("abc")).run(test_compute());
    let Ok((second, _)) = store.adopt(again) else {
        panic!("the vault file opens")
    };
    store.insert(
        second,
        Record::new(kind::ENTRY).with(field::TITLE, b"Other"),
    );
    let mut put = |r: Record| store.insert(id, r);
    put(Record::new(kind::ENTRY)
        .with(field::TITLE, b"Bank")
        .with(field::USERNAME, b"ann")
        .with(field::PASSWORD, b"hunter2"));
    put(Record::new(kind::ENTRY)
        .with(field::TITLE, b"Mail")
        .with(field::PASSWORD, b"swordfish"));
    put(Record::new(kind::NOTE).with(field::NOTE, b"first line\nsecond"));
    put(Record::new(kind::NOTE).with(field::NOTE, "é".repeat(60).as_bytes()));
    // An entry with notes and a TOTP secret; a passphrase record; a recovery sheet.
    put(Record::new(kind::ENTRY)
        .with(field::TITLE, b"Cloud")
        .with(field::NOTES, b"recovery codes")
        .with(field::TOTP, b"JBSWY3DPEHPK3PXP"));
    put(Record::new(kind::PASSPHRASE)
        .with(field::PASSPHRASE_KEY, &[0xab, 0xcd, 0xef, 0x01])
        .with(field::PASSPHRASE, b"correct horse"));
    if let Some(sheet) =
        faraday_vault::layouts::sheet_payload(&[b'd'; 150], b"Vacation", b"keep it")
    {
        put(Record::new(kind::SHEET).with(field::SHEET, &sheet));
    }
    put(Record::new(kind::WALLET)
        .with(field::WALLET, b"wpkh(xpub)")
        .with(field::WALLET_NAME, b"Savings"));
    if let Some(m) = &mnemonic {
        put(Record::new(kind::KEY).with(field::KEY, &words_payload(m)));
    }
    let shelf = Shelf(store, Some(id));
    Held {
        view: TestView::device()
            .with_selftest_passed()
            .with_vaults(Box::new(shelf)),
        id,
        second,
    }
}

fn open(h: &Held) -> State {
    let mut state = State::new();
    let cx = h.view.ctx();
    let _ = seen(VaultContents::update(
        &mut state,
        Msg::Open(h.id, Text::of("a.kdbx")),
        &cx,
    ));
    state
}

fn press(h: &Held, state: &mut State, p: Press) {
    let cx = h.view.ctx();
    let _ = seen(VaultContents::update(state, Msg::Press(p), &cx));
}

/// Presses an eye and answers its gate as the device check does when nothing is held.
fn eye(h: &Held, state: &mut State, which: Secret) {
    let cx = h.view.ctx();
    let fx = seen(VaultContents::update(
        state,
        Msg::Press(Press::Eye(which)),
        &cx,
    ));
    for out in fx.outs {
        if let Out::Reveal(gate) = out {
            let _ = seen(VaultContents::update(state, Msg::Cleared(gate), &cx));
        }
    }
}

/// The index of the record of `kind` with `title` in the vault.
fn at(h: &Held, k: u8, nth: usize) -> usize {
    let cx = h.view.ctx();
    cx.view
        .vaults
        .open()
        .records(h.id)
        .of(k)
        .nth(nth)
        .map(|(i, _)| i)
        .unwrap_or(usize::MAX)
}

/// Whether any secret fact is drawn on the page now.
fn secret_drawn(h: &Held, state: &State) -> bool {
    h.view.showing(|view, show| {
        let model = <VaultContents as faraday_present::Present>::present(state, view, show);
        model
            .0
            .0
            .iter()
            .any(|b| matches!(b, Block::Fact { value, .. } if value.is_secret()))
    })
}

/// The secret facts drawn on the page now, as text.
fn secrets_drawn(h: &Held, state: &State) -> Vec<String> {
    h.view.showing(|view, show| {
        let model = <VaultContents as faraday_present::Present>::present(state, view, show);
        model
            .0
            .0
            .iter()
            .filter_map(|b| match b {
                Block::Fact { value, .. } if value.is_secret() => Some(value.as_str().to_owned()),
                _ => None,
            })
            .collect()
    })
}

/// Invariant: a secret is on show only on the selected record's own page: not from a list, not after another record is chosen, and not while a form, a prompt, saving or signing is up.
/// Regression: a password or a note showed in a list row, or stayed on show when another record was chosen or a form opened over the page.
/// Owner: app
#[test]
fn a_secret_shows_only_on_the_selected_records_own_page() {
    let h = held();
    let mut state = open(&h);
    let bank = at(&h, kind::ENTRY, 0);
    let mail = at(&h, kind::ENTRY, 1);
    press(&h, &mut state, Press::Kind(2));
    // From the list, no eye is pressed and nothing is drawn.
    eye(&h, &mut state, Secret::Password);
    assert!(!state.holds_a_secret() && !secret_drawn(&h, &state));
    press(&h, &mut state, Press::Item(bank));
    assert!(!secret_drawn(&h, &state));
    eye(&h, &mut state, Secret::Password);
    assert!(state.holds_a_secret() && secret_drawn(&h, &state));
    assert_eq!(secrets_drawn(&h, &state), ["hunter2"]);
    // Another record's page: the first record's secret is wiped.
    press(&h, &mut state, Press::Item(mail));
    assert!(!state.holds_a_secret() && !secret_drawn(&h, &state));
    eye(&h, &mut state, Secret::Password);
    assert!(state.holds_a_secret());
    // Something put over the item takes every secret off and none comes while it is up.
    state.set_aside(true);
    assert!(!state.holds_a_secret() && !secret_drawn(&h, &state));
    eye(&h, &mut state, Secret::Password);
    assert!(!state.holds_a_secret());
}

/// Invariant: a shown secret is held while shown and gone once hidden, once the page is left, once Hide is noticed and after a lock; a kind that has no such secret shows nothing.
/// Regression: a revealed password stayed in the page's state after its eye was closed, the page left or a lock.
/// Owner: app
#[test]
fn a_shown_secret_is_wiped_when_hidden_left_or_locked() {
    let h = held();
    let mut state = open(&h);
    let bank = at(&h, kind::ENTRY, 0);
    let note = at(&h, kind::NOTE, 0);
    let cx = h.view.ctx();
    let show = |state: &mut State, i: usize, which: Secret| {
        press(&h, state, Press::Item(i));
        eye(&h, state, which);
    };
    press(&h, &mut state, Press::Kind(2));
    show(&mut state, bank, Secret::Password);
    assert!(state.holds().typed);
    eye(&h, &mut state, Secret::Password);
    assert!(!state.holds_a_secret() && !state.holds().typed);
    // The eye of a secret the record does not have shows nothing.
    eye(&h, &mut state, Secret::Totp);
    eye(&h, &mut state, Secret::Words);
    assert!(!state.holds_a_secret());
    // Hide, from the idle warning.
    show(&mut state, bank, Secret::Password);
    let _ = seen(VaultContents::notice(&mut state, &Notice::Hide, &cx));
    assert!(!state.holds_a_secret());
    // Back from the item, and the page left.
    show(&mut state, bank, Secret::Password);
    press(&h, &mut state, Press::ItemBack);
    assert!(!state.holds_a_secret());
    show(&mut state, bank, Secret::Password);
    press(&h, &mut state, Press::Back);
    assert!(!state.holds_a_secret() && !state.is_up());
    // A note's text, then a lock.
    let mut state = open(&h);
    press(&h, &mut state, Press::Kind(3));
    show(&mut state, note, Secret::Note);
    assert_eq!(secrets_drawn(&h, &state), ["first line\nsecond"]);
    assert!(state.holds().typed);
    state.at_lock();
    assert!(!state.holds_a_secret() && !state.holds().typed);
    assert!(!state.is_up() && state.current().is_none());
}

/// Invariant: a note's row shows its first line, up to 40 characters, and "{n} characters" under it, lent from the open vault and drawn as a secret, as `main` drew it, only once the device check has answered for Notes: until then it reads "Note" with the count, so a capture or remote device held shows no note text; Notes has no search bar.
/// Regression: a note's row read only "Note", showed more than 40 characters or the whole text, was drawn as no secret, or drew the first line with no device check while a capture device was held.
/// Owner: app
#[test]
fn a_notes_row_shows_its_first_line_and_its_length() {
    let h = held();
    let mut state = open(&h);
    let cx = h.view.ctx();
    let fx = seen(VaultContents::update(
        &mut state,
        Msg::Press(Press::Kind(3)),
        &cx,
    ));
    let rows = |state: &State| {
        h.view.showing(|view, show| {
            let model = <VaultContents as faraday_present::Present>::present(state, view, show);
            let mut out = Vec::new();
            let mut field = false;
            for b in &model.0.0 {
                match b {
                    Block::Rows(rows) => out.extend(rows.iter().map(|r| {
                        (
                            r.headline.as_str().to_owned(),
                            r.headline.is_secret(),
                            r.supporting.as_str().to_owned(),
                        )
                    })),
                    Block::Field(_) => field = true,
                    _ => {}
                }
            }
            (out, field)
        })
    };
    // The device check holds the press: no note text is drawn in any row.
    let [Out::Reveal(gate)] = fx.outs.as_slice() else {
        panic!("one gate asked")
    };
    let (held_back, _) = rows(&state);
    assert!(
        held_back.iter().all(|(_, secret, _)| !secret),
        "{held_back:?}"
    );
    assert!(
        held_back
            .iter()
            .any(|(t, _, line)| t == "Note" && line == "Note · 17 characters"),
        "{held_back:?}"
    );
    assert!(!format!("{held_back:?}").contains("first line"));
    // The device check answers: the first lines come.
    let _ = seen(VaultContents::update(&mut state, Msg::Cleared(*gate), &cx));
    let (listed, field) = rows(&state);
    assert!(!field, "Notes has no search bar");
    assert!(
        listed.contains(&(
            "first line".to_owned(),
            true,
            "Note · 17 characters".to_owned()
        )),
        "{listed:?}"
    );
    // A first line longer than 40 characters is cut there; its length is of the whole text.
    let cut = "é".repeat(40);
    assert!(
        listed.contains(&(cut, true, "Note · 60 characters".to_owned())),
        "{listed:?}"
    );
    // A hide takes the lines off again and asks the device check again.
    let fx = seen(VaultContents::notice(&mut state, &Notice::Hide, &cx));
    assert!(matches!(fx.outs.as_slice(), [Out::Reveal(_)]));
    let (hidden, _) = rows(&state);
    assert!(hidden.iter().all(|(_, secret, _)| !secret), "{hidden:?}");
    // The key's words, on its page.
    press(&h, &mut state, Press::Kind(0));
    let key = at(&h, kind::KEY, 0);
    press(&h, &mut state, Press::Item(key));
    eye(&h, &mut state, Secret::Words);
    assert_eq!(
        state
            .secrets
            .made(h.id, key, Secret::Words)
            .map(SecretText::as_str),
        Some(WORDS),
        "a key's words cost a parse: worked out once and held while shown"
    );
    assert_eq!(secrets_drawn(&h, &state), [WORDS]);
}

/// Invariant: search matches the public title, live and without regard to case, in Wallets, Entries and GPG keys alone, and typing is taken only once the box is pressed.
/// Regression: a query narrowed Notes or Bitcoin keys, matched case-sensitively or took typing with no box pressed.
/// Owner: app
#[test]
fn search_matches_public_titles_in_three_kinds() {
    let h = held();
    let store = h.view.ctx().view.vaults.open();
    assert_eq!(crate::kinds::items(store, h.id, 2, "").len(), 3);
    assert_eq!(crate::kinds::items(store, h.id, 2, "BANK").len(), 1);
    assert_eq!(crate::kinds::items(store, h.id, 2, "zzz").len(), 0);
    assert_eq!(crate::kinds::items(store, h.id, 1, "sav").len(), 1);
    // Notes and keys are not searched: the query leaves them all.
    assert_eq!(crate::kinds::items(store, h.id, 3, "zzz").len(), 3);
    assert_eq!(crate::kinds::items(store, h.id, 0, "zzz").len(), 2);
    // Typing goes to the box once it is pressed, and drops the item and its secret.
    let mut state = open(&h);
    let cx = h.view.ctx();
    press(&h, &mut state, Press::Kind(2));
    let _ = seen(VaultContents::update(
        &mut state,
        Msg::Key(Key::Char('m')),
        &cx,
    ));
    assert!(state.place.query.is_empty());
    press(&h, &mut state, Press::Search);
    let _ = seen(VaultContents::update(
        &mut state,
        Msg::Key(Key::Char('m')),
        &cx,
    ));
    assert_eq!(state.place.query.as_str(), "m");
    assert!(state.place.item.is_none());
    let _ = seen(VaultContents::update(
        &mut state,
        Msg::Key(Key::Backspace),
        &cx,
    ));
    assert!(state.place.query.is_empty());
    let _ = seen(VaultContents::update(&mut state, Msg::Key(Key::Enter), &cx));
    assert!(!state.place.typing);
}

/// Invariant: a record's page opens only for a record of the kind shown, and a press for a tab or a kind that is not there changes nothing.
/// Regression: a press for a record index out of range, or of another kind, opened a page or panicked.
/// Owner: app
#[test]
fn a_press_for_something_not_there_changes_nothing() {
    let h = held();
    let mut state = open(&h);
    let note = at(&h, kind::NOTE, 0);
    // Kind 0 (keys) is shown first: a note is not of it.
    press(&h, &mut state, Press::Item(note));
    press(&h, &mut state, Press::Item(9999));
    assert!(state.place.item.is_none());
    press(&h, &mut state, Press::Tab(4));
    press(&h, &mut state, Press::Kind(9));
    assert_eq!(state.place.category, 0);
    assert_eq!(state.shown(), Some(h.id));
    assert!(state.is_up());
}

/// Every row of the page now, as "headline supporting", and every fact as "label value".
fn page_text(h: &Held, state: &State) -> String {
    h.view.showing(|view, show| {
        let model = <VaultContents as faraday_present::Present>::present(state, view, show);
        let mut out = Vec::new();
        for b in &model.0.0 {
            match b {
                Block::Rows(rows) => out.extend(
                    rows.iter()
                        .map(|r| format!("{} {}", r.headline.as_str(), r.supporting.as_str())),
                ),
                Block::Fact { label, value, .. } => {
                    out.push(format!("{} {}", label.as_str(), value.as_str()));
                }
                Block::Heading(t) => out.push(t.as_str().to_owned()),
                _ => {}
            }
        }
        out.join("\n")
    })
}

fn second_open(h: &Held, state: &mut State) {
    let cx = h.view.ctx();
    let _ = seen(VaultContents::update(
        state,
        Msg::Open(h.second, Text::of("b.kdbx")),
        &cx,
    ));
    let _ = seen(VaultContents::update(state, Msg::Show(h.id), &cx));
}

/// Invariant: a press that would show a secret waits for the device check: nothing is held until the gate it asked for is answered, and an answer for another gate, or after the page moved on, shows nothing.
/// Regression: the eye put a password on screen at once while a capture or remote device was held, where `main` held the press under the Devices sheet.
/// Owner: app
#[test]
fn an_eye_waits_for_its_gate() {
    let h = held();
    let mut state = open(&h);
    let cx = h.view.ctx();
    let bank = at(&h, kind::ENTRY, 0);
    let mail = at(&h, kind::ENTRY, 1);
    press(&h, &mut state, Press::Kind(2));
    press(&h, &mut state, Press::Item(bank));
    let fx = seen(VaultContents::update(
        &mut state,
        Msg::Press(Press::Eye(Secret::Password)),
        &cx,
    ));
    let gate = match fx.outs.as_slice() {
        [Out::Reveal(g)] => *g,
        _ => panic!("one gate asked"),
    };
    assert!(!state.holds_a_secret() && !secret_drawn(&h, &state));
    // Another gate's answer shows nothing; neither does the right one once another record is up.
    let _ = seen(VaultContents::update(
        &mut state,
        Msg::Cleared(Gate(gate.0 + 1)),
        &cx,
    ));
    assert!(!state.holds_a_secret());
    press(&h, &mut state, Press::Item(mail));
    let _ = seen(VaultContents::update(&mut state, Msg::Cleared(gate), &cx));
    assert!(!state.holds_a_secret());
    // Answered in place, it shows; the answer is taken once.
    press(&h, &mut state, Press::Item(bank));
    let fx = seen(VaultContents::update(
        &mut state,
        Msg::Press(Press::Eye(Secret::Password)),
        &cx,
    ));
    let Some(Out::Reveal(gate)) = fx.outs.into_iter().next() else {
        panic!("a gate asked")
    };
    let _ = seen(VaultContents::update(&mut state, Msg::Cleared(gate), &cx));
    assert!(state.holds_a_secret());
}

/// Invariant: a hide that comes over the page (a sheet, the Devices sheet included) takes every shown secret off but keeps the press that waits for the device check, which then answers it.
/// Regression: the Devices sheet's hide dropped the press that waited under it, so the eye never opened; or a password stayed drawn under the sheet.
/// Owner: app
#[test]
fn a_hide_keeps_the_press_that_waits_for_the_device_check() {
    let h = held();
    let mut state = open(&h);
    let cx = h.view.ctx();
    let cloud = at(&h, kind::ENTRY, 2);
    press(&h, &mut state, Press::Kind(2));
    press(&h, &mut state, Press::Item(cloud));
    eye(&h, &mut state, Secret::Totp);
    assert!(state.holds_a_secret());
    let fx = seen(VaultContents::update(
        &mut state,
        Msg::Press(Press::Eye(Secret::EntryNotes)),
        &cx,
    ));
    let [Out::Reveal(gate)] = fx.outs.as_slice() else {
        panic!("a gate asked")
    };
    let _ = seen(VaultContents::notice(&mut state, &Notice::Hide, &cx));
    assert!(!state.holds_a_secret() && !secret_drawn(&h, &state));
    // The check answers: the press that waited shows alone.
    let _ = seen(VaultContents::update(&mut state, Msg::Cleared(*gate), &cx));
    assert!(state.secrets.is_shown(h.id, cloud, Secret::EntryNotes));
    assert!(!state.secrets.is_shown(h.id, cloud, Secret::Totp));
}

/// Invariant: every kind of secret the page shows (a key's words, a stored passphrase, an entry's password, notes and TOTP secret, a note's text) is held only while shown and is gone after a lock.
/// Regression: a secret of one kind, not the password the first tests used, stayed in the page's state after a lock or after the page was left.
/// Owner: app
#[test]
fn every_kind_of_shown_secret_is_gone_after_a_lock_and_after_leaving() {
    let h = held();
    let cases = [
        (0, kind::KEY, 0, Secret::Words),
        (0, kind::PASSPHRASE, 0, Secret::Passphrase),
        (2, kind::ENTRY, 2, Secret::Password),
        (2, kind::ENTRY, 2, Secret::EntryNotes),
        (2, kind::ENTRY, 2, Secret::Totp),
        (3, kind::NOTE, 0, Secret::Note),
    ];
    for leave_by_lock in [true, false] {
        for (k, t, nth, which) in cases {
            let mut state = open(&h);
            let i = at(&h, t, nth);
            press(&h, &mut state, Press::Kind(k));
            press(&h, &mut state, Press::Item(i));
            eye(&h, &mut state, which);
            if which == Secret::Password {
                // The third entry has no password: its eye shows nothing, as for any absent field.
                assert!(!state.holds_a_secret());
                continue;
            }
            assert!(state.holds_a_secret(), "{which:?} shown");
            if leave_by_lock {
                state.at_lock();
            } else {
                press(&h, &mut state, Press::Back);
            }
            assert!(!state.holds_a_secret(), "{which:?} gone");
        }
    }
}

/// Invariant: while an eye is open the page's state holds only which field is shown, never its text: the text of a stored field is lent from the open vault each frame it is drawn, and only a key's words, which cost a parse, are held.
/// Regression: the page kept a copy of a password, notes, TOTP secret, note or stored passphrase while its eye was open (a new kept copy of a secret `main` lent).
/// Owner: app
#[test]
fn an_open_eye_keeps_a_flag_and_no_copy_of_a_stored_field() {
    let h = held();
    let cases = [
        (0, kind::PASSPHRASE, 0, Secret::Passphrase, "correct horse"),
        (2, kind::ENTRY, 0, Secret::Password, "hunter2"),
        (2, kind::ENTRY, 2, Secret::EntryNotes, "recovery codes"),
        (2, kind::ENTRY, 2, Secret::Totp, "JBSWY3DPEHPK3PXP"),
        (3, kind::NOTE, 0, Secret::Note, "first line\nsecond"),
    ];
    for (k, t, nth, which, text) in cases {
        let mut state = open(&h);
        let i = at(&h, t, nth);
        press(&h, &mut state, Press::Kind(k));
        press(&h, &mut state, Press::Item(i));
        eye(&h, &mut state, which);
        assert!(state.holds_a_secret(), "{which:?} shown");
        assert!(
            state.secrets.shown.iter().all(|s| s.made.is_none()),
            "{which:?} holds no text"
        );
        assert!(state.secrets.made(h.id, i, which).is_none());
        assert!(secrets_drawn(&h, &state).iter().any(|d| d == text));
    }
}

/// Invariant: another tab, another kind, a cleared search or another vault shown each take a shown secret off, and typing is taken only on the list.
/// Regression: a password stayed on show after the person pressed another vault's tab on a record's page, or typed into a box that was not on screen.
/// Owner: app
#[test]
fn a_change_of_page_takes_a_shown_secret_off() {
    let h = held();
    let bank = at(&h, kind::ENTRY, 0);
    let cx = h.view.ctx();
    type Move<'a> = &'a dyn Fn(&Held, &mut State);
    let moves: [Move<'_>; 4] = [
        &|h, s| press(h, s, Press::Tab(1)),
        &|h, s| press(h, s, Press::Kind(1)),
        &|h, s| press(h, s, Press::SearchClear),
        &|h, s| {
            let cx = h.view.ctx();
            let _ = seen(VaultContents::update(s, Msg::Show(h.second), &cx));
        },
    ];
    for go in moves {
        let mut state = open(&h);
        second_open(&h, &mut state);
        press(&h, &mut state, Press::Kind(2));
        press(&h, &mut state, Press::Item(bank));
        eye(&h, &mut state, Secret::Password);
        assert!(state.holds_a_secret());
        go(&h, &mut state);
        assert!(!state.holds_a_secret());
    }
    // A record's page takes no typing.
    let mut state = open(&h);
    press(&h, &mut state, Press::Kind(2));
    press(&h, &mut state, Press::Search);
    press(&h, &mut state, Press::Item(bank));
    let _ = seen(VaultContents::update(
        &mut state,
        Msg::Key(Key::Char('x')),
        &cx,
    ));
    assert!(state.place.query.is_empty());
}

/// Invariant: a press for a vault tab that is not open leaves the vault shown, and a vault closed leaves the page on the vault that was shown, never on another's record or fingerprints.
/// Regression: a tab past the last moved the page to nothing, and closing the first of three vaults showed the third with the second's item.
/// Owner: app
#[test]
fn tabs_and_closed_vaults_keep_the_page_on_its_vault() {
    let h = held();
    let mut state = open(&h);
    second_open(&h, &mut state);
    let cx = h.view.ctx();
    press(&h, &mut state, Press::Tab(5));
    assert_eq!(state.shown(), Some(h.id));
    press(&h, &mut state, Press::Tab(1));
    assert_eq!(state.shown(), Some(h.second));
    // The vault shown is the second; the first closes: the second stays shown.
    let _ = seen(VaultContents::update(&mut state, Msg::Closed(h.id), &cx));
    assert_eq!(state.shown(), Some(h.second));
    assert_eq!(state.place.each.len(), 1);
    // The last closes: the page is gone.
    let _ = seen(VaultContents::update(
        &mut state,
        Msg::Closed(h.second),
        &cx,
    ));
    assert!(!state.is_up());
}

/// Invariant: a passphrase record is headed by the key it is of, a recovery sheet by its name with its descriptor, name and note as separate facts, and a kind with nothing in it is not listed unless chosen.
/// Regression: a passphrase record was headed "Key", and a recovery sheet drew its length-prefixed payload labelled "Note" (or nothing, with a descriptor of 128 bytes or more).
/// Owner: app
#[test]
fn headings_and_sheets_read_as_main_read_them() {
    let h = held();
    let mut state = open(&h);
    let keys = page_text(&h, &state);
    assert!(keys.contains("Passphrase of abcdef01"), "{keys}");
    // Nothing of GPG or Secure Boot is held: neither is listed while Bitcoin keys is chosen.
    assert!(
        !keys.contains("GPG keys") && !keys.contains("Secure Boot"),
        "{keys}"
    );
    press(&h, &mut state, Press::Kind(4));
    assert!(page_text(&h, &state).contains("GPG keys"));
    press(&h, &mut state, Press::Kind(3));
    let notes = page_text(&h, &state);
    assert!(
        notes.contains("Vacation Recovery sheet · Vacation"),
        "{notes}"
    );
    let sheet = at(&h, kind::SHEET, 0);
    press(&h, &mut state, Press::Item(sheet));
    let page = page_text(&h, &state);
    assert!(
        page.contains(&format!("Descriptor {}", "d".repeat(150))),
        "{page}"
    );
    assert!(page.contains("Note keep it"), "{page}");
    assert!(!page.contains('\u{0}'));
}

/// Invariant: a key's fingerprint and word count are used only where they were found for this vault at its present version; a stale find shows the plain heading.
/// Regression: a fingerprint worked out for another vault, or before an edit, headed a key row of the vault shown.
/// Owner: app
#[test]
fn a_stale_find_is_not_drawn() {
    let h = held();
    let mut state = open(&h);
    let fresh = page_text(&h, &state);
    assert!(fresh.contains("words"), "{fresh}");
    state.place.found.vault = state.place.found.vault.map(|(id, v)| (id, v + 1));
    let stale = page_text(&h, &state);
    assert!(!stale.contains("words") && stale.contains("Key"), "{stale}");
}

// ---- loading into the session ----

use faraday_kernel::session::{self, AddKept, Change as SessionChange, Loaded};
use faraday_kernel::{AnyChange, Done, WalletId};
use faraday_keys::Refusal;
use faraday_testkit::{TestSeed, savings, test_seeds};

/// A vault holding the three test seeds as key records, a loose key (`WORDS`) and the 2-of-3 over
/// the test seeds as a wallet record, with a session that holds the test seeds `held` names.
fn loadable(held: &[usize], selftest: bool) -> Held {
    loadable_with(held, selftest, false)
}

/// As `loadable`, the session holding the loose key too when `loose`.
fn loadable_with(held: &[usize], selftest: bool, loose: bool) -> Held {
    loadable_n(held, selftest, loose, false)
}

/// As `loadable_with`, with a second, empty vault open too when `two`.
fn loadable_n(held: &[usize], selftest: bool, loose: bool, two: bool) -> Held {
    let mut store = OpenVaults::default();
    let stretched = StretchJob::open(file().clone(), SecretText::of("abc")).run(test_compute());
    let Ok((id, _)) = store.adopt(stretched) else {
        panic!("the vault file opens")
    };
    let key = |words: &str| {
        let m = faraday_keys::words::parse(test_compute(), Language::English, words).ok();
        m.map(|m| Record::new(kind::KEY).with(field::KEY, &words_payload(&m)))
    };
    let mut second = id;
    if two {
        let again = StretchJob::open(file().clone(), SecretText::of("abc")).run(test_compute());
        let Ok((b, _)) = store.adopt(again) else {
            panic!("the vault file opens")
        };
        second = b;
    }
    for seed in test_seeds() {
        if let Some(r) = key(seed.words) {
            store.insert(id, r);
        }
    }
    if let Some(r) = key(WORDS) {
        store.insert(id, r);
    }
    store.insert(
        id,
        Record::new(kind::WALLET)
            .with(field::WALLET, savings().as_bytes())
            .with(field::WALLET_NAME, b"Savings"),
    );
    let mut view = TestView::device();
    if selftest {
        view = view.with_selftest_passed();
    }
    for n in held {
        let seed: TestSeed = test_seeds()[*n];
        view = view.with_key(seed);
    }
    if loose {
        view = view.with_key(TestSeed {
            name: "Loose",
            words: WORDS,
        });
    }
    Held {
        view: view.with_vaults(Box::new(Shelf(store, Some(id)))),
        id,
        second,
    }
}

fn offered(h: &Held) -> State {
    let mut state = open(h);
    let cx = h.view.ctx();
    let _ = seen(VaultContents::update(&mut state, Msg::Offer(h.id), &cx));
    state
}

/// The loadable vault's wallet record and key record `n` (the test seeds first, then the loose key).
fn record(h: &Held, k: u8, n: usize) -> usize {
    at(h, k, n)
}

fn session_done(d: session::Done) -> Done {
    Done::Session(d)
}

fn loaded(keys: usize) -> Loaded {
    Loaded {
        keys: (0..keys as u32)
            .map(faraday_kernel::KeyId::minted)
            .collect(),
        refused: Vec::new(),
    }
}

/// Invariant: the Load sheet is offered only for what a vault holds that the session lacks, each wallet's card with the seeds the vault keeps for it, a key in no wallet on the Keys card, and everything that loads at unlock ticked, except what the session already holds.
/// Regression: the sheet is offered with everything loaded, or ticks a key the session has, or puts a key of a wallet on the Keys card too.
/// Owner: app
#[test]
fn the_load_sheet_offers_only_what_the_session_lacks() {
    let h = loadable(&[0], true);
    let state = offered(&h);
    assert!(state.sheet_is_up());
    h.view.showing(|view, _| {
        let Some(load) = state.loads.sheet.as_ref() else {
            panic!("the sheet is up")
        };
        let v = load.view(view);
        assert_eq!(v.cards.len(), 1);
        let seeds = &v.cards[0].seeds;
        assert_eq!(seeds.len(), 3);
        assert_eq!(seeds.iter().filter(|s| s.loaded).count(), 1);
        // The wallet and the loose key are ticked; the seeds on the card load with it.
        assert!(v.cards[0].ticked && !v.cards[0].done);
        assert_eq!(v.keys.len(), 1);
        assert!(v.keys[0].ticked);
        assert_eq!(v.to_load().len(), 1 + 2 + 1);
    });

    // Everything the vault keys is held: nothing to offer.
    let all = loadable(&[0, 1, 2], true);
    let mut keys_only = open(&all);
    let cx = all.view.ctx();
    // The loose key is not held, so the sheet is still offered; a vault with no key or wallet
    // offers none.
    let _ = seen(VaultContents::update(
        &mut keys_only,
        Msg::Offer(all.id),
        &cx,
    ));
    assert!(keys_only.sheet_is_up());
    let plain = held();
    let mut state = open(&plain);
    let cx = plain.view.ctx();
    let _ = seen(VaultContents::update(
        &mut state,
        Msg::Offer(plain.second),
        &cx,
    ));
    assert!(!state.sheet_is_up());
}

/// Invariant: Load ticked loads the keys in a job over the open vault and the wallets as the session's named way (`AddKept`) once the keys are in; the sheet closes and the load says what came in. Not now loads nothing; a tick that names no card changes nothing.
/// Regression: a wallet is added before its keys, a key is added without the job, or the sheet stays up after a load.
/// Owner: app
#[test]
fn load_ticked_loads_keys_then_wallets_and_closes_the_sheet() {
    let h = loadable(&[0], true);
    let mut state = offered(&h);
    let cx = h.view.ctx();

    // Not now: nothing loads, the sheet is gone.
    let mut not_now = offered(&h);
    let fx = seen(VaultContents::update(
        &mut not_now,
        Msg::Press(Press::LoadNotNow),
        &cx,
    ));
    assert!(!not_now.sheet_is_up() && fx.jobs.is_empty() && fx.changes.is_empty());

    // A tick for a record no card names changes nothing.
    let was = state.loads.sheet.as_ref().map(|l| l.ticked.clone());
    let _ = seen(VaultContents::update(
        &mut state,
        Msg::Press(Press::LoadTick(999)),
        &cx,
    ));
    assert_eq!(state.loads.sheet.as_ref().map(|l| l.ticked.clone()), was);

    let mut fx = seen(VaultContents::update(
        &mut state,
        Msg::Press(Press::LoadTicked),
        &cx,
    ));
    // The keys are worked out in a job, and nothing is added before it answers.
    assert_eq!((fx.jobs.len(), fx.changes.len()), (1, 0));
    let Some(job) = fx.jobs.pop() else {
        panic!("a job")
    };
    let (kind_of_job, worked) = faraday_app_test::work(job);
    assert_eq!(kind_of_job, crate::LOAD);
    let mut fx = seen(VaultContents::update(&mut state, worked, &cx));
    let Some(change) = fx.changes.pop() else {
        panic!("the keys go to the session")
    };
    let (any, reply) = faraday_app_test::changed(change);
    // The two seeds the session lacks and the loose key; the held seed is not worked out again.
    let AnyChange::Session(SessionChange::AddLoaded(session::AddLoaded(keys))) = any else {
        panic!("AddLoaded")
    };
    assert_eq!(keys.fingerprints().len(), 3);
    let (msg, _) = reply(session_done(session::Done::AddLoaded(Ok(loaded(3)))));
    let mut fx = seen(VaultContents::update(&mut state, msg, &cx));
    // The wallet comes in as the named way, named for the vault, after the keys.
    assert_eq!(fx.changes.len(), 1);
    let Some(change) = fx.changes.pop() else {
        panic!("the wallet")
    };
    let (any, reply) = faraday_app_test::changed(change);
    let AnyChange::Session(SessionChange::AddKept(AddKept { name, source, .. })) = any else {
        panic!("AddKept")
    };
    assert_eq!(name.as_ref().map(|n| n.as_str()), Some("Savings"));
    assert!(matches!(source, session::WalletSource::Vault(_)));
    let (msg, _) = reply(session_done(session::Done::AddKept(Ok(WalletId::minted(
        0,
    )))));
    let fx = seen(VaultContents::update(&mut state, msg, &cx));
    assert!(!state.sheet_is_up() && state.loads.run.is_none());
    assert_eq!(fx.notes.len(), 1);
}

/// Invariant: loading a key is refused until the self-test has passed and while a stick is in the way, and starts no job and sends no change; a wallet the session refuses (two keys of one seed) says why and does not open.
/// Regression: Load goes ahead with a stick attached, or before the self-test, or a refused wallet is opened as if it had come in.
/// Owner: app
#[test]
fn a_load_is_refused_before_the_self_test_or_with_a_stick_and_a_refused_wallet_is_said() {
    let h = loadable(&[], false);
    let mut state = offered(&h);
    let cx = h.view.ctx();
    h.view.showing(|view, _| {
        assert!(VaultContents::refuses(&state, &Msg::Press(Press::LoadTicked), view).is_some());
        assert!(VaultContents::refuses(&state, &Msg::Press(Press::Load), view).is_some());
    });
    let fx = seen(VaultContents::update(
        &mut state,
        Msg::Press(Press::LoadTicked),
        &cx,
    ));
    assert!(fx.jobs.is_empty() && fx.changes.is_empty() && state.loads.run.is_none());

    // A wallet record on its page: Open in Wallets, and the session refuses it.
    let h = loadable(&[], true);
    let mut state = open(&h);
    let cx = h.view.ctx();
    press(&h, &mut state, Press::Kind(1));
    let wallet = record(&h, kind::WALLET, 0);
    press(&h, &mut state, Press::Item(wallet));
    let mut fx = seen(VaultContents::update(
        &mut state,
        Msg::Press(Press::OpenWallet),
        &cx,
    ));
    let Some(change) = fx.changes.pop() else {
        panic!("the wallet goes to the session")
    };
    let msg = faraday_app_test::done(
        change,
        session_done(session::Done::AddKept(Err(Refusal::MuSigOneSeed))),
    );
    let fx = seen(VaultContents::update(&mut state, msg, &cx));
    assert!(fx.outs.is_empty());
    assert_eq!(fx.notes.len(), 1);

    // The same wallet when the session takes it: Wallets opens on it.
    let mut fx = seen(VaultContents::update(
        &mut state,
        Msg::Press(Press::OpenWallet),
        &cx,
    ));
    let Some(change) = fx.changes.pop() else {
        panic!("the wallet goes to the session")
    };
    let msg = faraday_app_test::done(
        change,
        session_done(session::Done::AddKept(Ok(WalletId::minted(4)))),
    );
    let fx = seen(VaultContents::update(&mut state, msg, &cx));
    assert!(matches!(fx.outs.as_slice(), [Out::OpenWallet(w)] if *w == WalletId::minted(4)));
}

/// Invariant: a load's answer is dropped, and its keys wiped, when the vault is no longer open as it was, the page was left or a lock came: nothing is sent to the session.
/// Regression: a key the person did not load reaches the session after the vault closed or the scope locked.
/// Owner: app
#[test]
fn a_stale_load_answer_reaches_no_session() {
    let h = loadable(&[], true);
    let cx = h.view.ctx();
    let start = |state: &mut State| {
        let mut fx = seen(VaultContents::update(
            state,
            Msg::Press(Press::LoadTicked),
            &cx,
        ));
        let Some(job) = fx.jobs.pop() else {
            panic!("a job")
        };
        faraday_app_test::work(job).1
    };
    // The vault closed under the job.
    let mut state = offered(&h);
    let worked = start(&mut state);
    let _ = seen(VaultContents::update(&mut state, Msg::Closed(h.id), &cx));
    let fx = seen(VaultContents::update(&mut state, worked, &cx));
    assert!(fx.changes.is_empty());
    // The page was left.
    let mut state = offered(&h);
    let worked = start(&mut state);
    let _ = seen(VaultContents::update(
        &mut state,
        Msg::Press(Press::Back),
        &cx,
    ));
    let fx = seen(VaultContents::update(&mut state, worked, &cx));
    assert!(fx.changes.is_empty());
    // A lock.
    let mut state = offered(&h);
    let worked = start(&mut state);
    AtLock::at_lock(&mut state);
    let fx = seen(VaultContents::update(&mut state, worked, &cx));
    assert!(fx.changes.is_empty() && !state.sheet_is_up());
}

/// Invariant: a key page leads on to Explore, the backup and Convert only once the session holds the key, and says another area's name by an `Out`; a key not loaded leads nowhere.
/// Regression: Open the key opens for a key the session does not hold.
/// Owner: app
#[test]
fn a_key_page_leads_on_only_once_the_key_is_loaded() {
    // The loose key (`WORDS`) is the fourth key record of the vault.
    for (loose_held, leads) in [(false, false), (true, true)] {
        let h = loadable_with(&[], true, loose_held);
        let loose = at(&h, kind::KEY, 3);
        let mut state = open(&h);
        let cx = h.view.ctx();
        press(&h, &mut state, Press::Kind(0));
        press(&h, &mut state, Press::Item(loose));
        let fx = seen(VaultContents::update(
            &mut state,
            Msg::Press(Press::OpenKey),
            &cx,
        ));
        assert_eq!(fx.outs.len(), usize::from(leads));
        let fx = seen(VaultContents::update(
            &mut state,
            Msg::Press(Press::Convert),
            &cx,
        ));
        assert_eq!(fx.outs.len(), usize::from(leads));
        // The key page offers Load only while the key is not in the session.
        let loadable_here = h.view.showing(|view, show| {
            let model = <VaultContents as faraday_present::Present>::present(&state, view, show);
            model.0.0.iter().any(|b| {
                matches!(b, Block::Buttons(bs) if bs.iter().any(|x| x.label.as_str() == show.strings().vault_load_into_session))
            })
        });
        assert_eq!(loadable_here, !leads);
    }
}

/// Invariant: a passphrase typed for a seed loads the key it gives only where the wallet that asked lacks that key; any other key loads nothing, and the typed passphrase is taken at the press and held nowhere.
/// Regression: a passphrase that gives another key than the wallet's loads it anyway, or the typed passphrase stays in the field after the press.
/// Owner: app
#[test]
fn a_passphrase_loads_only_a_key_the_wallet_lacks_and_is_never_kept() {
    use crate::load::{PassSeed, PassSeeds};
    let h = loadable_with(&[], true, false);
    let loose = at(&h, kind::KEY, 3);
    let cx = h.view.ctx();
    let typed = |state: &mut State| {
        for c in "pass".chars() {
            let _ = seen(VaultContents::update(state, Msg::Key(Key::Char(c)), &cx));
        }
    };
    // The wallet lacks a key that "pass" does not give: it loads nothing and says so.
    let mut state = open(&h);
    state.loads.pass_seeds = Some(PassSeeds {
        wallet_name: Text::of("Savings"),
        missing: vec![faraday_bip::keys::Fingerprint([1, 2, 3, 4])],
        seeds: vec![PassSeed {
            vault: h.id,
            record: loose,
            vault_name: Text::of("a.kdbx"),
            line: Text::of("seed"),
        }],
        picked: None,
    });
    press(&h, &mut state, Press::SeedPick(0));
    typed(&mut state);
    assert!(state.holds_a_secret());
    let mut fx = seen(VaultContents::update(
        &mut state,
        Msg::Press(Press::PassLoad),
        &cx,
    ));
    // Taken at the press: nothing typed is held while the key is worked out.
    assert!(!state.holds_a_secret());
    let Some(job) = fx.jobs.pop() else {
        panic!("a job")
    };
    let fx = seen(VaultContents::update(
        &mut state,
        faraday_app_test::work(job).1,
        &cx,
    ));
    assert!(fx.changes.is_empty());
    assert_eq!(fx.notes.len(), 1);

    // With no wallet asking, the key the passphrase gives goes to the session.
    let mut state = open(&h);
    press(&h, &mut state, Press::Kind(0));
    press(&h, &mut state, Press::Item(loose));
    press(&h, &mut state, Press::LoadWithPassphrase);
    typed(&mut state);
    let mut fx = seen(VaultContents::update(
        &mut state,
        Msg::Press(Press::PassLoad),
        &cx,
    ));
    let Some(job) = fx.jobs.pop() else {
        panic!("a job")
    };
    let mut fx = seen(VaultContents::update(
        &mut state,
        faraday_app_test::work(job).1,
        &cx,
    ));
    let Some(change) = fx.changes.pop() else {
        panic!("the key goes to the session")
    };
    let (any, _) = faraday_app_test::changed(change);
    let AnyChange::Session(SessionChange::AddLoaded(session::AddLoaded(keys))) = any else {
        panic!("AddLoaded")
    };
    assert_eq!(keys.fingerprints().len(), 1);
}

/// A key's page with "Load with a passphrase" up and "hunter2" typed in it, on the loose key.
fn prompted(h: &Held) -> State {
    let loose = at(h, kind::KEY, 3);
    let mut state = open(h);
    press(h, &mut state, Press::Kind(0));
    press(h, &mut state, Press::Item(loose));
    press(h, &mut state, Press::LoadWithPassphrase);
    let cx = h.view.ctx();
    for c in "hunter2".chars() {
        let _ = seen(VaultContents::update(
            &mut state,
            Msg::Key(Key::Char(c)),
            &cx,
        ));
    }
    assert!(state.holds_a_secret());
    state
}

/// Invariant: a passphrase typed for a key's load is dropped, with what was typed, when the person leaves that key's page by any way (another tab, kind or item, Back from the item, the vault closed, the page left, a hide or a lock); nothing typed afterwards reaches it, and Enter loads nothing.
/// Regression: the passphrase stays in the app's state after its screen is gone, still takes the keys typed in the search box, and loads the key on Enter.
/// Owner: app
#[test]
fn a_load_passphrase_is_dropped_wherever_the_person_leaves_its_key() {
    let h = loadable_with(&[], true, false);
    let cx = h.view.ctx();
    let other = at(&h, kind::KEY, 0);
    type Leave<'a> = Box<dyn Fn(&mut State) + 'a>;
    let leaves: [(&str, Leave<'_>); 8] = [
        ("tab", Box::new(|s| press(&h, s, Press::Tab(0)))),
        ("kind", Box::new(|s| press(&h, s, Press::Kind(1)))),
        ("item", Box::new(|s| press(&h, s, Press::Item(other)))),
        (
            "back from the item",
            Box::new(|s| press(&h, s, Press::ItemBack)),
        ),
        (
            "closed",
            Box::new(|s| {
                let _ = seen(VaultContents::update(s, Msg::Closed(h.id), &cx));
            }),
        ),
        ("back", Box::new(|s| press(&h, s, Press::Back))),
        (
            "hide",
            Box::new(|s| {
                let _ = seen(VaultContents::notice(s, &Notice::Hide, &cx));
            }),
        ),
        ("lock", Box::new(AtLock::at_lock)),
    ];
    for (how, leave) in leaves {
        let mut state = prompted(&h);
        leave(&mut state);
        assert!(!state.holds_a_secret(), "{how}");
        // Typed on, in the search box or at Enter: nothing is loaded.
        press(&h, &mut state, Press::Search);
        for key in [Key::Char('a'), Key::Enter] {
            let fx = seen(VaultContents::update(&mut state, Msg::Key(key), &cx));
            assert!(fx.jobs.is_empty() && fx.changes.is_empty(), "{how}");
        }
        assert!(
            state.loads.run.is_none() && !state.holds_a_secret(),
            "{how}"
        );
    }
    // The failing input: the kind changes, then the search is typed in; the passphrase is gone and
    // the text is the search's.
    let mut state = prompted(&h);
    press(&h, &mut state, Press::Kind(2));
    press(&h, &mut state, Press::Search);
    let _ = seen(VaultContents::update(
        &mut state,
        Msg::Key(Key::Char('a')),
        &cx,
    ));
    assert!(state.loads.prompt.is_none());
    assert_eq!(state.place.query.as_str(), "a");
}

/// Invariant: a stick arriving empties the passphrase typed for a load, and the field is drawn as taking no typing while a stick is in.
/// Regression: the passphrase typed before a stick came in is still there when the stick is out again and loads the key; the field is drawn as taking typing with a stick in.
/// Owner: app
#[test]
fn a_stick_arriving_empties_the_load_passphrase() {
    let h = loadable_with(&[], true, false);
    let mut state = prompted(&h);
    let Held { view, id, second } = h;
    let h = Held {
        view: view.with_sticks(vec![faraday_port::storage::StickInfo {
            id: faraday_port::storage::StickId(Text::of("s")),
            label: Text::of("s"),
            boot: false,
            serial: None,
            files: Vec::new(),
            vaults: Vec::new(),
            make: Default::default(),
        }]),
        id,
        second,
    };
    let _ = seen(VaultContents::notice(
        &mut state,
        &Notice::Facts(faraday_kernel::FactsChanged::Sticks),
        &h.view.ctx(),
    ));
    assert!(!state.holds_a_secret());
    // The field is still up, empty, and drawn as taking no typing.
    let untyped = h.view.showing(|view, show| {
        let model = <VaultContents as faraday_present::Present>::present(&state, view, show);
        model
            .0
            .0
            .iter()
            .filter_map(|b| match b {
                Block::Pass(m) => Some(matches!(m.press, faraday_organisms::Offered::No)),
                _ => None,
            })
            .collect::<Vec<_>>()
    });
    assert_eq!(untyped, [true]);
}

/// Invariant: a sheet load's answer is dropped, and its keys wiped, unless the sheet is still up for the vault it was started on; another vault's sheet is not closed by it.
/// Regression: Not now, or a second vault's sheet, does not stop the answer: its keys still reach the session, and the finish closes the sheet the person never answered.
/// Owner: app
#[test]
fn a_sheet_loads_answer_is_dropped_once_its_sheet_is_gone() {
    let h = loadable(&[], true);
    let cx = h.view.ctx();
    let other = held().second;
    let start = |state: &mut State| {
        let mut fx = seen(VaultContents::update(
            state,
            Msg::Press(Press::LoadTicked),
            &cx,
        ));
        let Some(job) = fx.jobs.pop() else {
            panic!("a job")
        };
        faraday_app_test::work(job).1
    };
    // Not now before the job answers.
    let mut state = offered(&h);
    let worked = start(&mut state);
    press(&h, &mut state, Press::LoadNotNow);
    let fx = seen(VaultContents::update(&mut state, worked, &cx));
    assert!(fx.changes.is_empty() && fx.notes.is_empty() && state.loads.run.is_none());
    // A second vault's sheet is offered meanwhile: kept, and the answer is dropped.
    let mut state = offered(&h);
    let worked = start(&mut state);
    if let Some(sheet) = state.loads.sheet.as_mut() {
        sheet.vault = other;
    }
    let fx = seen(VaultContents::update(&mut state, worked, &cx));
    assert!(fx.changes.is_empty() && state.loads.run.is_none());
    assert!(state.sheet_is_up());
}

/// Invariant: the sheet of seeds with no passphrase, for a wallet that lacks no key, accepts no key: whatever a passphrase gives is refused as not the wallet's.
/// Regression: with nothing missing the wanted check is skipped, and any key the passphrase gives loads.
/// Owner: app
#[test]
fn a_seeds_sheet_with_nothing_missing_refuses_every_key() {
    use crate::load::{PassSeed, PassSeeds};
    let h = loadable_with(&[], true, false);
    let loose = at(&h, kind::KEY, 3);
    let cx = h.view.ctx();
    let mut state = open(&h);
    state.loads.pass_seeds = Some(PassSeeds {
        wallet_name: Text::of("Savings"),
        missing: Vec::new(),
        seeds: vec![PassSeed {
            vault: h.id,
            record: loose,
            vault_name: Text::of("a.kdbx"),
            line: Text::of("seed"),
        }],
        picked: None,
    });
    press(&h, &mut state, Press::SeedPick(0));
    for c in "pass".chars() {
        let _ = seen(VaultContents::update(
            &mut state,
            Msg::Key(Key::Char(c)),
            &cx,
        ));
    }
    let mut fx = seen(VaultContents::update(
        &mut state,
        Msg::Press(Press::PassLoad),
        &cx,
    ));
    let Some(job) = fx.jobs.pop() else {
        panic!("a job")
    };
    let fx = seen(VaultContents::update(
        &mut state,
        faraday_app_test::work(job).1,
        &cx,
    ));
    assert!(fx.changes.is_empty());
    assert_eq!(fx.notes.len(), 1);
}

/// Invariant: every press that loads is refused, as drawn, before the self-test has passed and while a stick is in the way, the passphrase presses included, and the stick's refusal says it.
/// Regression: Load with a passphrase, or its Load, is offered with a stick in, or before the self-test.
/// Owner: app
#[test]
fn every_load_press_is_refused_before_the_self_test_and_with_a_stick() {
    let loads = [
        Press::LoadTicked,
        Press::Load,
        Press::LoadWithPassphrase,
        Press::PassLoad,
        Press::OpenWallet,
    ];
    let h = loadable(&[], false);
    let state = open(&h);
    h.view.showing(|view, _| {
        for p in &loads {
            assert!(matches!(
                VaultContents::refuses(&state, &Msg::Press(p.clone()), view),
                Some(crate::Refusal::NoSelfTest)
            ));
        }
        assert!(VaultContents::refuses(&state, &Msg::Press(Press::Back), view).is_none());
    });
    let h = loadable(&[], true);
    let Held { view, id, second } = h;
    let h = Held {
        view: view.with_sticks(vec![faraday_port::storage::StickInfo {
            id: faraday_port::storage::StickId(Text::of("s")),
            label: Text::of("s"),
            boot: false,
            serial: None,
            files: Vec::new(),
            vaults: Vec::new(),
            make: Default::default(),
        }]),
        id,
        second,
    };
    h.view.showing(|view, _| {
        for p in &loads {
            assert!(matches!(
                VaultContents::refuses(&state, &Msg::Press(p.clone()), view),
                Some(crate::Refusal::Stick(_))
            ));
        }
    });
}

/// Invariant: with two vaults open, closing the vault a load passphrase was typed on drops that passphrase, and the other vault stays shown.
/// Regression: the passphrase typed on a key of a closed vault stays in the app's state, hidden, and takes keys later.
/// Owner: app
#[test]
fn closing_the_vault_of_a_load_passphrase_drops_it() {
    let h = loadable_n(&[], true, false, true);
    let cx = h.view.ctx();
    // Back to the first vault's key page, its passphrase typed there.
    let mut state = {
        let mut s = open(&h);
        let _ = seen(VaultContents::update(
            &mut s,
            Msg::Open(h.second, Text::of("b.kdbx")),
            &cx,
        ));
        let _ = seen(VaultContents::update(&mut s, Msg::Show(h.id), &cx));
        let loose = at(&h, kind::KEY, 3);
        press(&h, &mut s, Press::Kind(0));
        press(&h, &mut s, Press::Item(loose));
        press(&h, &mut s, Press::LoadWithPassphrase);
        for c in "hunter2".chars() {
            let _ = seen(VaultContents::update(&mut s, Msg::Key(Key::Char(c)), &cx));
        }
        s
    };
    assert!(state.holds_a_secret());
    let _ = seen(VaultContents::update(&mut state, Msg::Closed(h.id), &cx));
    assert!(!state.holds_a_secret());
    assert!(state.loads.prompt.is_none());
    assert_eq!(state.current(), Some(h.second));
}

/// Invariant: a sheet load that finishes after another vault's sheet replaced its own closes nothing of that sheet, and says what came in.
/// Regression: the finish closes the sheet the person never answered, since it only asks whether the load had a sheet.
/// Owner: app
#[test]
fn a_finished_load_leaves_another_vaults_sheet_up() {
    let h = loadable(&[], true);
    let cx = h.view.ctx();
    let other = held().second;
    let mut state = offered(&h);
    let mut fx = seen(VaultContents::update(
        &mut state,
        Msg::Press(Press::LoadTicked),
        &cx,
    ));
    let Some(job) = fx.jobs.pop() else {
        panic!("a job")
    };
    let mut fx = seen(VaultContents::update(
        &mut state,
        faraday_app_test::work(job).1,
        &cx,
    ));
    // The answer passed: the keys go to the session. Meanwhile another vault's sheet replaces it.
    if let Some(sheet) = state.loads.sheet.as_mut() {
        sheet.vault = other;
    }
    let Some(change) = fx.changes.pop() else {
        panic!("the keys go to the session")
    };
    let msg = faraday_app_test::done(
        change,
        session_done(session::Done::AddLoaded(Ok(loaded(1)))),
    );
    let mut fx = seen(VaultContents::update(&mut state, msg, &cx));
    // The wallets come in, and the load finishes on the last answer.
    let mut n = 4;
    while let Some(change) = fx.changes.pop() {
        n += 1;
        let msg = faraday_app_test::done(
            change,
            session_done(session::Done::AddKept(Ok(WalletId::minted(n)))),
        );
        fx = seen(VaultContents::update(&mut state, msg, &cx));
    }
    assert!(state.loads.run.is_none());
    assert!(state.sheet_is_up());
}
