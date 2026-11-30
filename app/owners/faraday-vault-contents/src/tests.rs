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
        let Out::Reveal(gate) = out;
        let _ = seen(VaultContents::update(state, Msg::Cleared(gate), &cx));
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
