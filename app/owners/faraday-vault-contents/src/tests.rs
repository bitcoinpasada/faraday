//! Inside a vault: secrets on show only on the selected record's own page and wiped when hidden,
//! left or locked; what the search matches; what the lock empties.

use std::sync::OnceLock;

use faraday_app_test::{TestView, seen, test_compute};
use faraday_bip::bip39::Language;
use faraday_crypto::Zeroizing;
use faraday_kernel::feature::KeyFlow;
use faraday_kernel::reveal::Answer;
use faraday_kernel::{AtLock, Edits, Feature, Gate, Notice, vaults};
use faraday_keys::job::StretchJob;
use faraday_keys::vault::{OpenVaults, SEAL_RANDOM_LEN, VaultId};
use faraday_organisms::content::Block;
use faraday_port::event::Key;
use faraday_text::Text;
use faraday_text::secret::SecretText;
use faraday_vault::records::{field, kind, words_payload};
use faraday_vault::{Cost, Record};

use crate::copy::{Cannot, Dest, Hold, Locked};
use crate::msg::Secret;
use crate::{Msg, Out, Press, State, VaultContents};

mod saving;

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
    held_with(None, None)
}

/// The same, with a record more in the first vault and one more in the second.
fn held_with(first: Option<Record>, second_extra: Option<Record>) -> Held {
    held_in(
        TestView::device().with_selftest_passed(),
        first,
        second_extra,
    )
}

/// The same in this view, which already holds the files a test needs: the vaults come last, as
/// adding a file builds the session's reads again.
fn held_in(view: TestView, first: Option<Record>, second_extra: Option<Record>) -> Held {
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
    if let Some(r) = first {
        store.insert(id, r);
    }
    if let Some(r) = second_extra {
        store.insert(second, r);
    }
    let shelf = Shelf(store, Some(id));
    Held {
        view: view.with_vaults(Box::new(shelf)),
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
            let _ = seen(VaultContents::update(
                state,
                Msg::Answered(Answer::cleared(gate)),
                &cx,
            ));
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
        model.0.0.iter().any(|b| {
            matches!(b, Block::Fact { value, .. } if value.is_secret())
                || matches!(b, Block::Reveal(m) if m.open())
        })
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
            .flat_map(|b| match b {
                Block::Fact { value, .. } if value.is_secret() => vec![value.as_str().to_owned()],
                // A secret behind its eye: drawn only while the reveal part is open.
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
                    Block::Rows(rows) | Block::List { rows, .. } => {
                        out.extend(rows.iter().map(|r| {
                            (
                                r.headline.as_str().to_owned(),
                                r.headline.is_secret(),
                                r.supporting.as_str().to_owned(),
                            )
                        }))
                    }
                    Block::ButtonList { rows, .. } => out.extend(rows.iter().map(|r| {
                        (
                            r.row.headline.as_str().to_owned(),
                            r.row.headline.is_secret(),
                            r.row.supporting.as_str().to_owned(),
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
    let _ = seen(VaultContents::update(
        &mut state,
        Msg::Answered(Answer::cleared(*gate)),
        &cx,
    ));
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
    assert_eq!(state.place.query_text(), "m");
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
                Block::Rows(rows) | Block::List { rows, .. } => out.extend(
                    rows.iter()
                        .map(|r| format!("{} {}", r.headline.as_str(), r.supporting.as_str())),
                ),
                Block::ButtonList { rows, .. } => {
                    out.extend(rows.iter().map(|r| {
                        format!("{} {}", r.row.headline.as_str(), r.row.supporting.as_str())
                    }))
                }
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
        Msg::Answered(Answer::cleared(Gate::app(gate.get() + 1))),
        &cx,
    ));
    assert!(!state.holds_a_secret());
    press(&h, &mut state, Press::Item(mail));
    let _ = seen(VaultContents::update(
        &mut state,
        Msg::Answered(Answer::cleared(gate)),
        &cx,
    ));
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
    let _ = seen(VaultContents::update(
        &mut state,
        Msg::Answered(Answer::cleared(gate)),
        &cx,
    ));
    assert!(state.holds_a_secret());
}

/// Invariant: an eye's answer opens only the secret of the latest ask: a second eye's press replaces the first's ask, and an answer to an ask made before a lock opens nothing once the page is shown again and asks anew.
/// Regression: the page's count of asks started again at a lock, so the eye pressed after it asked under the gate an earlier press had and the late answer to that press showed the secret; or two eyes asked at once both opened on one answer.
/// Owner: app
#[test]
fn an_eye_opens_only_on_its_latest_ask_and_not_across_a_lock() {
    let h = held();
    let mut state = open(&h);
    let cx = h.view.ctx();
    let bank = at(&h, kind::ENTRY, 0);
    let cloud = at(&h, kind::ENTRY, 2);
    let ask = |state: &mut State, which: Secret| -> Gate {
        let fx = seen(VaultContents::update(
            state,
            Msg::Press(Press::Eye(which)),
            &cx,
        ));
        match fx.outs.as_slice() {
            [Out::Reveal(g)] => *g,
            _ => panic!("one gate asked"),
        }
    };
    let answer = |state: &mut State, g: Gate| {
        let _ = seen(VaultContents::update(
            state,
            Msg::Answered(Answer::cleared(g)),
            &cx,
        ));
    };
    press(&h, &mut state, Press::Kind(2));
    press(&h, &mut state, Press::Item(cloud));
    let totp = ask(&mut state, Secret::Totp);
    let notes = ask(&mut state, Secret::EntryNotes);
    answer(&mut state, totp);
    assert!(!state.holds_a_secret(), "the replaced ask opens nothing");
    answer(&mut state, notes);
    assert_eq!(
        secrets_drawn(&h, &state).len(),
        1,
        "only the asked eye opens"
    );
    // A second press on the open eye shuts it and asks nothing.
    let fx = seen(VaultContents::update(
        &mut state,
        Msg::Press(Press::Eye(Secret::EntryNotes)),
        &cx,
    ));
    assert!(fx.outs.is_empty() && !state.holds_a_secret());
    // Asked, then a lock: shown again, the page's new ask is not the old one's.
    press(&h, &mut state, Press::Item(bank));
    let before = ask(&mut state, Secret::Password);
    state.at_lock();
    let _ = seen(VaultContents::update(
        &mut state,
        Msg::Open(h.id, Text::of("a.kdbx")),
        &cx,
    ));
    press(&h, &mut state, Press::Kind(2));
    press(&h, &mut state, Press::Item(bank));
    let after = ask(&mut state, Secret::Password);
    assert_ne!(before, after);
    answer(&mut state, before);
    assert!(!state.holds_a_secret() && !secret_drawn(&h, &state));
    answer(&mut state, after);
    assert!(state.holds_a_secret() && secret_drawn(&h, &state));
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
    let _ = seen(VaultContents::update(
        &mut state,
        Msg::Answered(Answer::cleared(*gate)),
        &cx,
    ));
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

/// The Savings wallet's policy.
pub(crate) fn savings_policy() -> faraday_bip::policy::WalletPolicy {
    faraday_intake::wallet::read_wallet(test_compute(), &savings()).expect("a wallet")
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

/// Invariant: the Load sheet a page of another owner asks for stands over that page with everything the session lacks ticked, a wallet left out of the unlock's load too, and loads nothing by itself for a vault of one wallet.
/// Regression: a spend went on with the wallet and not its seeds because a record was left out of the unlock's load, or the vault of one wallet loaded on the tab with nothing asked.
/// Owner: app
#[test]
fn the_load_sheet_asked_for_by_a_page_ticks_everything_and_asks() {
    let h = held();
    let wallet = |on: u8| {
        Record::new(kind::WALLET)
            .with(
                field::WALLET,
                faraday_testkit::kits()[0].descriptor.as_bytes(),
            )
            .with(field::WALLET_FLAGS, &[on])
    };
    for flags in [0, 1] {
        let (store, id) = faraday_testkit::open_vault_of(vec![wallet(flags)]).expect("a vault");
        let h = Held {
            view: TestView::device()
                .with_selftest_passed()
                .with_vaults(Box::new(Shelf(store, Some(id)))),
            id,
            second: h.second,
        };
        let mut state = open(&h);
        let cx = h.view.ctx();
        let fx = seen(VaultContents::update(&mut state, Msg::OfferHere(id), &cx));
        assert!(fx.jobs.is_empty() && fx.changes.is_empty());
        assert!(state.seeds_asked() && state.loads.run.is_none());
        let Some(load) = state.loads.sheet.as_ref() else {
            panic!("the sheet is up")
        };
        h.view
            .showing(|view, _| assert_eq!(load.view(view).to_load().len(), 1));
    }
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
/// Regression: Load goes ahead with a stick attached, or before the self-test, or a refused wallet is opened as if it had come in (main 69e9c543f).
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

/// Invariant: a key page leads on to Explore, the backup and Convert only once the session holds the key itself, and says another area's name by an `Out`; a key not loaded leads nowhere and offers Load, also while another key is in the session.
/// Regression: Open the key opens for a key the session does not hold; a vault key read as loaded because some other key was (main 49e69f7fa).
/// Owner: app
#[test]
fn a_key_page_leads_on_only_once_the_key_is_loaded() {
    // The loose key (`WORDS`) is the fourth key record of the vault; test seed 0 is another key.
    let other: &[usize] = &[0];
    for (held, loose_held, leads) in [
        (&[][..], false, false),
        (other, false, false),
        (&[][..], true, true),
    ] {
        let h = loadable_with(held, true, loose_held);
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
        policy: savings_policy(),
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

/// Invariant: a passphrase typed for a key's load is kept, with what was typed, when the person leaves that key's page by any way that is no discard (another tab, kind or item, Back from the item, the page left, a hide): nothing typed away from the key's page reaches it and Enter there loads nothing; back on the key's page it takes the keys again. It goes when its vault is closed and at a lock.
/// Regression: the passphrase was wiped when its key's page was left, so the person coming back typed it again (A13); or, kept, it took the keys typed in the search box and loaded the key on Enter.
/// Owner: app
#[test]
fn a_load_passphrase_is_kept_off_its_key_until_a_lock() {
    let h = loadable_with(&[], true, false);
    let cx = h.view.ctx();
    let loose = at(&h, kind::KEY, 3);
    let other = at(&h, kind::KEY, 0);
    type Leave<'a> = Box<dyn Fn(&mut State) + 'a>;
    let leaves: [(&str, Leave<'_>); 6] = [
        ("tab", Box::new(|s| press(&h, s, Press::Tab(0)))),
        ("kind", Box::new(|s| press(&h, s, Press::Kind(1)))),
        ("item", Box::new(|s| press(&h, s, Press::Item(other)))),
        (
            "back from the item",
            Box::new(|s| press(&h, s, Press::ItemBack)),
        ),
        ("back", Box::new(|s| press(&h, s, Press::Back))),
        (
            "hide",
            Box::new(|s| {
                let _ = seen(VaultContents::notice(s, &Notice::Hide, &cx));
            }),
        ),
    ];
    let typed = |s: &State| {
        s.loads.prompt.as_ref().map(|p| {
            p.pass
                .read(faraday_pass_field::Which::First, true, &cx.view)
                .count()
        })
    };
    for (how, leave) in leaves {
        let mut state = prompted(&h);
        leave(&mut state);
        assert!(state.holds_a_secret(), "{how}: kept");
        if how != "hide" {
            // Typed on, in the search box or at Enter: nothing reaches it, nothing is loaded.
            press(&h, &mut state, Press::Search);
            for key in [Key::Char('a'), Key::Enter] {
                let fx = seen(VaultContents::update(&mut state, Msg::Key(key), &cx));
                assert!(fx.jobs.is_empty() && fx.changes.is_empty(), "{how}");
            }
            assert!(state.loads.run.is_none(), "{how}");
            assert_eq!(typed(&state), Some("hunter2".len()), "{how}");
            // Back on the key's page, the keys go to it again.
            if how == "back" {
                let _ = seen(VaultContents::update(&mut state, Msg::Show(h.id), &cx));
            }
            press(&h, &mut state, Press::SearchClear);
            press(&h, &mut state, Press::Kind(0));
            press(&h, &mut state, Press::Item(loose));
        }
        let _ = seen(VaultContents::update(
            &mut state,
            Msg::Key(Key::Char('x')),
            &cx,
        ));
        assert_eq!(
            typed(&state),
            Some("hunter2x".len()),
            "{how}: back on its key"
        );
        AtLock::at_lock(&mut state);
        assert!(!state.holds_a_secret(), "{how}: a lock wipes it");
    }
    // The vault closed: its key's passphrase goes with it.
    let mut state = prompted(&h);
    let _ = seen(VaultContents::update(&mut state, Msg::Closed(h.id), &cx));
    assert!(!state.holds_a_secret());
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
    faraday_kernel::AtLock::stick_arrived(&mut state);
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

/// Invariant: a passphrase that gives a key of the missing fingerprint which is not the wallet's key at its path loads nothing and says whose it is not; the wallet's own key goes to the session.
/// Regression: the key was matched by its four-byte fingerprint alone, so another key loaded as the wallet's.
/// Owner: app
#[test]
fn a_passphrase_loads_only_the_wallets_whole_key() {
    use crate::load::{PassSeed, PassSeeds};
    let h = loadable_with(&[], true, false);
    let loose = at(&h, kind::KEY, 3);
    let cx = h.view.ctx();
    let c = test_compute();
    let path: faraday_bip::bitcoin::bip32::DerivationPath =
        "m/84'/0'/0'".parse().unwrap_or_default();
    let account = |pass: &str| {
        let mut keys = faraday_keys::Keys::on(faraday_bip::keys::Network::Mainnet, true);
        let fp = keys
            .add_words_with(c, WORDS, pass, "", None)
            .expect("a key");
        (fp, keys.xpub_at(c, 0, &path).expect("its account"))
    };
    let (fp, own) = account("pass");
    let (_, other) = account("");
    let named = String::from_utf8_lossy(&fp.to_hex()).into_owned();
    for (xpub, loads) in [(other, false), (own, true)] {
        let text = format!("wpkh([{named}/84'/0'/0']{xpub}/<0;1>/*)");
        let mut state = open(&h);
        state.loads.pass_seeds = Some(PassSeeds {
            wallet_name: Text::of("Savings"),
            policy: faraday_intake::wallet::read_wallet(c, &text).expect("a wallet"),
            missing: vec![fp],
            seeds: vec![PassSeed {
                vault: h.id,
                record: loose,
                vault_name: Text::of("a.kdbx"),
                line: Text::of("seed"),
            }],
            picked: None,
        });
        press(&h, &mut state, Press::SeedPick(0));
        for ch in "pass".chars() {
            let _ = VaultContents::update(&mut state, Msg::Key(Key::Char(ch)), &cx);
        }
        let mut fx = seen(VaultContents::update(
            &mut state,
            Msg::Press(Press::PassLoad),
            &cx,
        ));
        let job = fx.jobs.pop().expect("a job");
        let msg = faraday_app_test::work(job).1;
        let fx = seen(VaultContents::update(&mut state, msg, &cx));
        assert_eq!(fx.changes.len(), usize::from(loads));
        assert_eq!(fx.notes.len(), usize::from(!loads), "it says why");
    }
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
        policy: savings_policy(),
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

/// Invariant: every press that loads, the passphrase presses included, is refused, as drawn, before the self-test has passed, and with a stick in the way is not refused but waits for it to go.
/// Regression: Load with a passphrase, or its Load, is offered with a stick in, or before the self-test.
/// Owner: app
#[test]
fn every_load_press_is_refused_before_the_self_test_and_waits_for_a_stick() {
    let loads = [
        Press::LoadTicked,
        Press::Load,
        Press::LoadWithPassphrase,
        Press::PassLoad,
        Press::OpenWallet,
        Press::ExportGo,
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
            let press = Msg::Press(p.clone());
            assert!(crate::waits_for_the_stick(&state, &press));
            assert!(VaultContents::refuses(&state, &press, view).is_none());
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

// Part 3: forms and edits.

use crate::edit::{self, Done as Made, Edit, Refused};

/// Types `text`, as the keys of a person.
fn type_in(h: &Held, state: &mut State, text: &str) {
    let cx = h.view.ctx();
    for c in text.chars() {
        let _ = seen(VaultContents::update(state, Msg::Key(Key::Char(c)), &cx));
    }
}

fn key(h: &Held, state: &mut State, k: Key) {
    let cx = h.view.ctx();
    let _ = seen(VaultContents::update(state, Msg::Key(k), &cx));
}

/// Presses and gives back the edits the press handed up.
fn press_edits(h: &Held, state: &mut State, p: Press) -> Vec<(VaultId, Edit)> {
    let cx = h.view.ctx();
    let fx = seen(VaultContents::update(state, Msg::Press(p), &cx));
    fx.outs
        .into_iter()
        .filter_map(|o| match o {
            Out::Edit(id, e) => Some((id, *e)),
            _ => None,
        })
        .collect()
}

fn answered(h: &Held, state: &mut State, done: Result<Made, Refused>) {
    let cx = h.view.ctx();
    let _ = seen(VaultContents::update(state, Msg::Edited(h.id, done), &cx));
}

/// The entry form open on a new entry: title "Bank2", then the password field typed "pw1".
fn typed_entry(h: &Held, state: &mut State) {
    press(h, state, Press::Kind(2));
    press(h, state, Press::Add);
    type_in(h, state, "Bank2");
    key(h, state, Key::Tab);
    key(h, state, Key::Tab);
    type_in(h, state, "pw1");
}

/// Invariant: what is typed into an entry's secret field is held only by the form, is on the lock's list of typed secrets while it is there, and is wiped when the form is given up or a lock comes; a page left keeps the form, over the item, until a lock.
/// Regression: a password typed into a form stayed in the app's state after Cancel or into a lock, or a page left lost what was typed.
/// Owner: app
#[test]
fn a_typed_secret_is_wiped_when_its_form_closes_or_a_lock_comes_and_kept_when_the_page_is_left() {
    let h = held();
    let mut state = open(&h);
    typed_entry(&h, &mut state);
    assert!(state.holds().typed && state.holds_a_secret() && state.place.aside);
    press(&h, &mut state, Press::FormCancel);
    assert!(!state.holds().typed && state.forms.form.is_none() && !state.place.aside);
    // The page left: the form is kept, still over the item, and a lock wipes it.
    typed_entry(&h, &mut state);
    press(&h, &mut state, Press::Back);
    assert!(state.holds().typed && state.forms.form.is_some() && state.place.aside);
    state.at_lock();
    assert!(!state.holds().typed && state.forms.form.is_none());
    // A lock.
    let mut state = open(&h);
    typed_entry(&h, &mut state);
    assert!(state.holds().typed);
    state.at_lock();
    assert!(!state.holds().typed && state.forms.form.is_none() && !state.place.aside);
}

/// Invariant: no secret is on show while a form is up over the record, and Edit never puts the record's secrets on the page.
/// Regression: a password stayed on show under the form that edits it, or came on while the form was up.
/// Owner: app
#[test]
fn no_secret_shows_while_a_form_is_up() {
    let h = held();
    let mut state = open(&h);
    let bank = at(&h, kind::ENTRY, 0);
    press(&h, &mut state, Press::Kind(2));
    press(&h, &mut state, Press::Item(bank));
    eye(&h, &mut state, Secret::Password);
    assert!(state.holds_a_secret() && secret_drawn(&h, &state));
    press(&h, &mut state, Press::Edit);
    assert!(state.forms.form.is_some());
    assert!(!state.secrets.any() && !secret_drawn(&h, &state));
    eye(&h, &mut state, Secret::Password);
    assert!(!state.secrets.any());
    // The form was filled with what the record holds, and it is the form's alone.
    assert!(state.holds().typed);
    press(&h, &mut state, Press::FormCancel);
    assert!(!state.holds().typed);
    eye(&h, &mut state, Secret::Password);
    assert!(state.secrets.any());
}

/// Invariant: Save hands one edit up with each field as it was typed, and the form stays, unsaved twice, until the vault answers: a refusal keeps the form with its reason, an answer closes it, wipes it and shows the new record.
/// Regression: the form closed before the vault said it was saved, so a refused entry was lost, or Save twice made two entries.
/// Owner: app
#[test]
fn save_hands_one_edit_up_and_the_form_waits_for_the_answer() {
    let h = held();
    let mut state = open(&h);
    typed_entry(&h, &mut state);
    let mut edits = press_edits(&h, &mut state, Press::FormSave);
    assert_eq!(edits.len(), 1);
    let Some((
        id,
        Edit::Form {
            at,
            kind: k,
            fields,
        },
    )) = edits.pop()
    else {
        panic!("a form edit")
    };
    assert!(id == h.id && at.is_none() && k == kind::ENTRY);
    let value = |n: u8| {
        fields
            .iter()
            .find(|f| f.0 == n)
            .map(|f| String::from_utf8_lossy(&f.1).into_owned())
    };
    assert_eq!(value(field::TITLE).as_deref(), Some("Bank2"));
    assert_eq!(value(field::PASSWORD).as_deref(), Some("pw1"));
    // Pressed again before the answer: nothing more goes up.
    assert!(press_edits(&h, &mut state, Press::FormSave).is_empty());
    assert!(state.forms.form.is_some());
    // Refused: the form stays, with the reason, and can be saved again.
    answered(&h, &mut state, Err(Refused::Full));
    assert!(
        state
            .forms
            .form
            .as_ref()
            .is_some_and(|f| f.error == Some(Refused::Full) && !f.saving)
    );
    assert_eq!(press_edits(&h, &mut state, Press::FormSave).len(), 1);
    // Made: the form is gone with what was typed, and the new record is the one shown.
    let new = at_last(&h);
    answered(
        &h,
        &mut state,
        Ok(Made::Saved {
            at: new,
            was: false,
            note: false,
        }),
    );
    assert!(state.forms.form.is_none() && !state.holds().typed && !state.place.aside);
    assert!(state.place.item == Some(new) && state.place.category == 2);
}

fn at_last(h: &Held) -> usize {
    h.view
        .ctx()
        .view
        .vaults
        .open()
        .records(h.id)
        .len()
        .saturating_sub(1)
}

/// Invariant: with a stick in the way, Edit and Add of an entry or a note wait for it to go, and Rename, which types no secret, does not; a stick that comes while a form is up gives the form up, so it is never saved half empty over the record.
/// Regression: an entry's password was typed or edited with a stick attached, or kept typed when one came (main 69e9c543f).
/// Owner: app
#[test]
fn an_entry_form_takes_no_typing_with_a_stick_in() {
    let h = held();
    let mut state = open(&h);
    press(&h, &mut state, Press::Kind(2));
    let refuses = |h: &Held, state: &State, p: Press| {
        <VaultContents as faraday_kernel::Feature>::refuses(
            state,
            &Msg::Press(p),
            &h.view.ctx().view,
        )
    };
    assert!(refuses(&h, &state, Press::Edit).is_none());
    assert!(refuses(&h, &state, Press::Add).is_none());
    typed_entry(&h, &mut state);
    assert!(state.holds().typed);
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
    assert!(!state.holds().typed && !state.form_is_up() && !state.place.aside);
    // Nothing typed now goes in.
    type_in(&h, &mut state, "x");
    assert!(!state.holds().typed);
    for p in [
        Press::Edit,
        Press::Add,
        Press::AddKind(2),
        Press::AddKind(3),
    ] {
        assert!(crate::waits_for_the_stick(&state, &Msg::Press(p)));
    }
    assert!(refuses(&h, &state, Press::Rename).is_none());
    assert!(refuses(&h, &state, Press::AddKind(0)).is_none());
}

/// Invariant: Delete and Load at unlock hand an edit of the record shown up, Delete only from the record's page, and neither a vault that is not shown nor a kind that does not load is edited.
/// Regression: a record was deleted or toggled from a list, or a note was marked to load at unlock.
/// Owner: app
#[test]
fn delete_and_load_at_unlock_edit_only_the_record_shown() {
    let h = held();
    let mut state = open(&h);
    let note = at(&h, kind::NOTE, 0);
    let wallet = at(&h, kind::WALLET, 0);
    press(&h, &mut state, Press::Kind(3));
    assert!(press_edits(&h, &mut state, Press::HoldDelete).is_empty());
    press(&h, &mut state, Press::Item(note));
    assert!(press_edits(&h, &mut state, Press::ToggleLoad).is_empty());
    let mut edits = press_edits(&h, &mut state, Press::HoldDelete);
    assert!(matches!(edits.pop(), Some((id, Edit::Delete(i))) if id == h.id && i == note));
    press(&h, &mut state, Press::Kind(1));
    press(&h, &mut state, Press::Item(wallet));
    let mut edits = press_edits(&h, &mut state, Press::ToggleLoad);
    assert!(matches!(edits.pop(), Some((_, Edit::ToggleLoad(i))) if i == wallet));
}

/// Invariant: Trim asks first for a seed that has the field, hands the edit up at the version it was asked at, and Cancel hands nothing up; a seed without the field is not asked about.
/// Regression: Remove went ahead with no dialog, or on a seed that had nothing to remove, or after Cancel.
/// Owner: app
#[test]
fn trim_asks_first_and_cancel_removes_nothing() {
    let mut store = OpenVaults::default();
    let stretched = StretchJob::open(file().clone(), SecretText::of("abc")).run(test_compute());
    let Ok((id, _)) = store.adopt(stretched) else {
        panic!("the vault file opens")
    };
    let m = faraday_keys::words::parse(test_compute(), Language::English, WORDS).ok();
    let Some(m) = m else { panic!("words") };
    let seed = store.insert(
        id,
        Record::new(kind::KEY)
            .with(field::KEY, &words_payload(&m))
            .with(field::KEY_CODEX32, b"ms10"),
    );
    let h = Held {
        view: TestView::device()
            .with_selftest_passed()
            .with_vaults(Box::new(Shelf(store, Some(id)))),
        id,
        second: id,
    };
    let Some(seed) = seed else { panic!("inserted") };
    let mut state = open(&h);
    press(&h, &mut state, Press::Item(seed));
    // No origin on this seed: nothing is asked.
    press(&h, &mut state, Press::TrimAsk(field::KEY_CHILD));
    assert!(state.forms.trim.is_none());
    press(&h, &mut state, Press::TrimAsk(field::KEY_CODEX32));
    assert!(state.forms.trim.is_some() && state.sheet_is_up());
    press(&h, &mut state, Press::TrimCancel);
    assert!(state.forms.trim.is_none() && press_edits(&h, &mut state, Press::TrimGo).is_empty());
    press(&h, &mut state, Press::TrimAsk(field::KEY_CODEX32));
    let mut edits = press_edits(&h, &mut state, Press::TrimGo);
    let version = h.view.ctx().view.vaults.open().version(id);
    assert!(matches!(
        edits.pop(),
        Some((_, Edit::Trim { at, field: f, version: v }))
            if at == seed && f == field::KEY_CODEX32 && v == version
    ));
    assert!(state.forms.trim.is_none());
}

/// Invariant: a vault with nothing to load leaves another vault's Load sheet up, as it was.
/// Regression: a second vault kept with nothing to load closed the first vault's Load sheet.
/// Owner: app
#[test]
fn a_vault_with_nothing_to_load_leaves_anothers_sheet_up() {
    let h = loadable_n(&[], true, false, true);
    let mut state = offered(&h);
    assert!(state.loads.sheet.as_ref().is_some_and(|l| l.vault == h.id));
    let cx = h.view.ctx();
    let _ = seen(VaultContents::update(&mut state, Msg::Offer(h.second), &cx));
    assert!(state.loads.sheet.as_ref().is_some_and(|l| l.vault == h.id));
}

/// Invariant: the sheet of seeds taking the page drops the passphrase typed on a key's page under it, with what was typed, so a key typed meanwhile goes nowhere and Enter loads nothing.
/// Regression: a key page's prompt stayed up under the seeds sheet and took the keys typed for the sheet.
/// Owner: app
#[test]
fn the_seeds_sheet_drops_a_key_pages_passphrase() {
    let h = loadable_with(&[], true, false);
    let mut state = prompted(&h);
    crate::loading::put_seeds_for_test(&mut state, h.id);
    assert!(state.loads.prompt.is_none() && state.loads.pass_seeds.is_some());
    assert!(!state.holds_a_secret());
}

/// A vault file a later Faraday made (`faraday.format` 2), sealed under "abc": it opens to be
/// read only.
fn read_only_file() -> Vec<u8> {
    let Ok(file) = faraday_testkit::newer_format_vault("abc") else {
        panic!("the file seals")
    };
    file
}

/// Whether the page offers an Add of any kind: a button whose press is `Add` or `AddKind`.
fn offers_add(view: &TestView, state: &State) -> bool {
    use faraday_organisms::Offered;
    view.showing(|v, show| {
        let model = <VaultContents as faraday_present::Present>::present(state, v, show);
        model.0.0.iter().any(|b| {
            matches!(b, Block::Buttons(bs) if bs.iter().any(|x| matches!(
                &x.offered,
                Offered::Yes(Press::Add | Press::AddKind(_))
                    | Offered::Refused(Press::Add | Press::AddKind(_), _)
            )))
        })
    })
}

/// Invariant: a vault open to read only offers no Add of any kind, empty or not, and an Add pressed in it opens no form and no Save panel; a vault that may be changed offers them.
/// Regression: a read-only vault showed Add buttons, and Add opened a form or started a key flow whose save it would refuse (main b41418afc).
/// Owner: app
#[test]
fn a_read_only_vault_offers_no_add() {
    for (file, writable) in [(read_only_file(), false), (file().clone(), true)] {
        let mut store = OpenVaults::default();
        let stretched = StretchJob::open(file, SecretText::of("abc")).run(test_compute());
        let Ok((id, _)) = store.adopt(stretched) else {
            panic!("the vault file opens")
        };
        assert_eq!(store.read_only(id).is_none(), writable);
        let h = Held {
            view: TestView::device()
                .with_selftest_passed()
                .with_vaults(Box::new(Shelf(store, Some(id)))),
            id,
            second: id,
        };
        let mut state = open(&h);
        assert_eq!(offers_add(&h.view, &state), writable, "empty");
        for k in 0..4 {
            press(&h, &mut state, Press::AddKind(k));
            if !writable {
                assert!(
                    !state.form_is_up() && !state.place.saving && !state.place.aside,
                    "kind {k}"
                );
                assert!(!offers_add(&h.view, &state), "kind {k}");
            }
            press(&h, &mut state, Press::Add);
            if !writable {
                assert!(!state.form_is_up() && !state.place.saving, "kind {k}");
            }
        }
    }
}

fn held_store() -> (OpenVaults, VaultId) {
    let mut store = OpenVaults::default();
    let stretched = StretchJob::open(file().clone(), SecretText::of("abc")).run(test_compute());
    let Ok((id, _)) = store.adopt(stretched) else {
        panic!("the vault file opens")
    };
    (store, id)
}

fn form_of(k: u8, at: Option<usize>, fields: &[(u8, &str)]) -> Edit {
    Edit::Form {
        at,
        kind: k,
        fields: fields
            .iter()
            .map(|(n, t)| (*n, Zeroizing::new(t.as_bytes().to_vec())))
            .collect(),
    }
}

/// Invariant: Add in the GPG keys and in Secure Boot, by the kind's button or an empty vault's, asks for that kind's backup flow and opens no form here.
/// Regression: both kinds offered no Add, so neither key could be made from the vault it is to be kept in; or a form made a key no flow had placed (main 2a279ad6c).
/// Owner: app
#[test]
fn add_of_a_key_its_flow_makes_asks_for_the_flow() {
    let h = held();
    for (k, flow) in [(4, KeyFlow::Gpg), (5, KeyFlow::SecureBoot)] {
        let mut state = open(&h);
        press(&h, &mut state, Press::Kind(k));
        for add in [Press::Add, Press::AddKind(k)] {
            let cx = h.view.ctx();
            let outs = seen(VaultContents::update(&mut state, Msg::Press(add), &cx)).outs;
            assert!(matches!(outs.as_slice(), [Out::KeyFlow(f)] if *f == flow));
            assert!(state.forms.form.is_none());
        }
    }
}

/// Invariant: an entry with no title, a note with no text, a TOTP field that is no key, and a GPG or Secure Boot record made here are each refused and leave the vault as it was; an entry saved is the record the form described, and a TOTP field left as it was is kept even where it does not read, while a changed one must read.
/// Regression: Save wrote an empty entry, a TOTP secret that reads as nothing, or a GPG key no flow had made; a TOTP field left as it was that does not read here refused every save, so only blanking it, which lost the key, got out (main 5c3897094).
/// Owner: app
#[test]
fn a_form_is_saved_only_as_vault_form_save_saved_it() {
    let (mut store, id) = held_store();
    let net = faraday_bip::keys::Network::Mainnet;
    let c = test_compute();
    let before = store.records(id).len();
    let refused = |store: &mut OpenVaults, e: Edit| edit::apply(store, c, net, id, e);
    assert_eq!(
        refused(
            &mut store,
            form_of(kind::ENTRY, None, &[(field::TITLE, "  ")])
        ),
        Err(Refused::EntryNeedsTitle)
    );
    assert_eq!(
        refused(&mut store, form_of(kind::NOTE, None, &[(field::NOTE, "")])),
        Err(Refused::NoteEmpty)
    );
    assert_eq!(
        refused(
            &mut store,
            form_of(
                kind::ENTRY,
                None,
                &[(field::TITLE, "T"), (field::TOTP, "not a key!")]
            )
        ),
        Err(Refused::NotATotpKey)
    );
    for k in [kind::GPG, kind::SECURE_BOOT] {
        assert_eq!(
            refused(&mut store, form_of(k, None, &[(1, "x")])),
            Err(Refused::Kind)
        );
    }
    assert_eq!(store.records(id).len(), before);
    let made = refused(
        &mut store,
        form_of(
            kind::ENTRY,
            None,
            &[
                (field::TITLE, "Bank"),
                (field::USERNAME, "ann"),
                (field::PASSWORD, "hunter2"),
                (field::URL, ""),
                (field::TOTP, "JBSWY3DPEHPK3PXP"),
            ],
        ),
    );
    let Ok(Made::Saved {
        at,
        was: false,
        note: false,
    }) = made
    else {
        panic!("saved")
    };
    assert_eq!(store.records(id).len(), before + 1);
    let r = store.records(id).get(at);
    assert!(r.is_some_and(|r| r.public_text(field::TITLE) == Some("Bank") && !r.has(field::URL)));
    // A TOTP left as it was stays as it was, though it reads as no key here; a new one must read.
    let odd = store.insert(
        id,
        Record::new(kind::ENTRY)
            .with(field::TITLE, b"Old")
            .with(field::TOTP, b"not a key!"),
    );
    let Some(odd) = odd else { panic!("inserted") };
    let again = refused(
        &mut store,
        form_of(
            kind::ENTRY,
            Some(odd),
            &[(field::TITLE, "Old"), (field::TOTP, "not a key!")],
        ),
    );
    assert!(matches!(again, Ok(Made::Saved { was: true, .. })));
    assert_eq!(
        refused(
            &mut store,
            form_of(
                kind::ENTRY,
                Some(odd),
                &[(field::TITLE, "Old"), (field::TOTP, "another!")]
            ),
        ),
        Err(Refused::NotATotpKey)
    );
}

/// Invariant: the vault's name is trimmed, cut to 64 bytes on a character, put first and replaced, and an empty one takes it away; Delete of a place that is not there and Load at unlock of a note are refused, and a key that loads with a wallet of its vault has no setting of its own.
/// Regression: Rename kept two names or cut a character in two, Delete of a stale place was counted as an edit, and a note or a wallet's seed was marked to load.
/// Owner: app
#[test]
fn rename_delete_and_load_at_unlock_edit_as_main_did() {
    let (mut store, id) = held_store();
    let net = faraday_bip::keys::Network::Mainnet;
    let c = test_compute();
    let label = |store: &OpenVaults| {
        store
            .records(id)
            .of(kind::SLOT_LABEL)
            .map(|(_, r)| r.public_text(field::LABEL).unwrap_or("").to_owned())
            .collect::<Vec<_>>()
    };
    let name = format!("  {}  ", "é".repeat(40));
    let done = edit::apply(&mut store, c, net, id, Edit::Rename(Text::of(&name)));
    assert!(matches!(done, Ok(Made::Renamed(_))));
    assert_eq!(label(&store), ["é".repeat(32)]);
    let _ = edit::apply(&mut store, c, net, id, Edit::Rename(Text::of("Home")));
    assert_eq!(label(&store), ["Home"]);
    assert!(matches!(
        edit::apply(&mut store, c, net, id, Edit::Rename(Text::of(" "))),
        Ok(Made::Renamed(n)) if n.is_empty()
    ));
    assert!(label(&store).is_empty());
    assert_eq!(
        edit::apply(&mut store, c, net, id, Edit::Delete(99)),
        Err(Refused::NoRecord)
    );
    let note = store.insert(id, Record::new(kind::NOTE).with(field::NOTE, b"n"));
    let Some(note) = note else { panic!("inserted") };
    assert_eq!(
        edit::apply(&mut store, c, net, id, Edit::ToggleLoad(note)),
        Err(Refused::NotLoadable)
    );
    // A key a wallet of the vault names has no setting of its own.
    let m = faraday_keys::words::parse(test_compute(), Language::English, WORDS).ok();
    let Some(m) = m else { panic!("words") };
    let key = store.insert(
        id,
        Record::new(kind::KEY).with(field::KEY, &words_payload(&m)),
    );
    let Some(key) = key else { panic!("inserted") };
    let was = store
        .records(id)
        .get(key)
        .is_some_and(|r| r.loads_at_unlock());
    assert_eq!(
        edit::apply(&mut store, c, net, id, Edit::ToggleLoad(key)),
        Ok(Made::LoadToggled)
    );
    assert_eq!(
        store.records(id).get(key).map(|r| r.loads_at_unlock()),
        Some(!was)
    );
    assert_eq!(
        edit::apply(&mut store, c, net, id, Edit::Delete(note)),
        Ok(Made::Deleted)
    );
    // A vault that is not open takes no edit.
    let mut other = OpenVaults::default();
    assert_eq!(
        edit::apply(&mut other, c, net, id, Edit::Delete(0)),
        Err(Refused::Locked)
    );
}

/// Invariant: Remove takes the codex32 set or the BIP-85 origin off a seed and nothing else, only while the vault is at the version the dialog was asked at.
/// Regression: Remove went ahead after the vault changed under the dialog, or took the seed's words with it.
/// Owner: app
#[test]
fn trim_takes_off_only_the_field_and_only_at_the_version_asked() {
    let (mut store, id) = held_store();
    let net = faraday_bip::keys::Network::Mainnet;
    let c = test_compute();
    let m = faraday_keys::words::parse(test_compute(), Language::English, WORDS).ok();
    let Some(m) = m else { panic!("words") };
    let key = store.insert(
        id,
        Record::new(kind::KEY)
            .with(field::KEY, &words_payload(&m))
            .with(field::KEY_CODEX32, b"ms10"),
    );
    let Some(key) = key else { panic!("inserted") };
    let version = store.version(id);
    store.insert(id, Record::new(kind::NOTE).with(field::NOTE, b"n"));
    let trim = |version| Edit::Trim {
        at: key,
        field: field::KEY_CODEX32,
        version,
    };
    assert_eq!(
        edit::apply(&mut store, c, net, id, trim(version)),
        Err(Refused::TrimRefused)
    );
    assert!(
        store
            .records(id)
            .get(key)
            .is_some_and(|r| r.has(field::KEY_CODEX32))
    );
    let now = store.version(id);
    assert_eq!(
        edit::apply(&mut store, c, net, id, trim(now)),
        Ok(Made::Trimmed(field::KEY_CODEX32))
    );
    assert!(
        store
            .records(id)
            .get(key)
            .is_some_and(|r| !r.has(field::KEY_CODEX32) && r.has(field::KEY))
    );
}

/// Invariant: a key that a wallet of its vault names loads with the wallet and has no setting of its own; a key no wallet names has one.
/// Regression: Load at unlock was toggled for a seed of a wallet (F62), so the wallet and its seed disagreed at the next unlock.
/// Owner: app
#[test]
fn a_seed_of_a_wallet_of_its_vault_has_no_load_setting_of_its_own() {
    let (mut store, id) = held_store();
    let net = faraday_bip::keys::Network::Mainnet;
    let c = test_compute();
    let key = |words: &str| {
        let m = faraday_keys::words::parse(test_compute(), Language::English, words).ok();
        m.map(|m| Record::new(kind::KEY).with(field::KEY, &words_payload(&m)))
    };
    let seed = key(test_seeds()[0].words).and_then(|r| store.insert(id, r));
    let loose = key(WORDS).and_then(|r| store.insert(id, r));
    let (Some(seed), Some(loose)) = (seed, loose) else {
        panic!("inserted")
    };
    store.insert(
        id,
        Record::new(kind::WALLET)
            .with(field::WALLET, savings().as_bytes())
            .with(field::WALLET_NAME, b"Savings"),
    );
    assert_eq!(
        edit::apply(&mut store, c, net, id, Edit::ToggleLoad(seed)),
        Err(Refused::LoadsWithWallet)
    );
    assert_eq!(
        edit::apply(&mut store, c, net, id, Edit::ToggleLoad(loose)),
        Ok(Made::LoadToggled)
    );
}

/// The headings drawn on the page now, as text.
fn headings_drawn(h: &Held, state: &State) -> Vec<String> {
    h.view.showing(|view, show| {
        let model = <VaultContents as faraday_present::Present>::present(state, view, show);
        model
            .0
            .0
            .iter()
            .filter_map(|b| match b {
                Block::Heading(s) => Some(s.as_str().to_owned()),
                _ => None,
            })
            .collect()
    })
}

/// Invariant: the form's eye over a stored secret (Edit) opens only when the device check clears it, and shows nothing while it is unanswered; a new record's form opens at once.
/// Regression: Edit then the form's eye drew the stored password with a capture or remote device held, where the item page's eye showed nothing.
/// Owner: app
#[test]
fn the_forms_eye_over_a_stored_secret_waits_for_the_device_check() {
    let h = held();
    let mut state = open(&h);
    let bank = at(&h, kind::ENTRY, 0);
    press(&h, &mut state, Press::Kind(2));
    press(&h, &mut state, Press::Item(bank));
    press(&h, &mut state, Press::Edit);
    let cx = h.view.ctx();
    let fx = seen(VaultContents::update(
        &mut state,
        Msg::Press(Press::FormEye),
        &cx,
    ));
    let gates: Vec<_> = fx
        .outs
        .iter()
        .filter_map(|o| match o {
            Out::Reveal(g) => Some(*g),
            _ => None,
        })
        .collect();
    assert_eq!(gates.len(), 1);
    assert!(state.forms.form.as_ref().is_some_and(|f| !f.eye_open()));
    // A stale answer opens nothing; the answer of its own gate does.
    let _ = seen(VaultContents::update(
        &mut state,
        Msg::Answered(Answer::cleared(Gate::app(gates[0].get() + 7))),
        &cx,
    ));
    assert!(state.forms.form.as_ref().is_some_and(|f| !f.eye_open()));
    let _ = seen(VaultContents::update(
        &mut state,
        Msg::Answered(Answer::cleared(gates[0])),
        &cx,
    ));
    assert!(state.forms.form.as_ref().is_some_and(|f| f.eye_open()));
    // Shut again at once.
    press(&h, &mut state, Press::FormEye);
    assert!(state.forms.form.as_ref().is_some_and(|f| !f.eye_open()));
    // A new record holds only what was typed: no check.
    press(&h, &mut state, Press::FormCancel);
    press(&h, &mut state, Press::Add);
    assert!(press_outs(&h, &mut state, Press::FormEye).is_empty());
    assert!(state.forms.form.as_ref().is_some_and(|f| f.eye_open()));
}

fn press_outs(h: &Held, state: &mut State, p: Press) -> Vec<Out> {
    let cx = h.view.ctx();
    seen(VaultContents::update(state, Msg::Press(p), &cx)).outs
}

/// Invariant: a key file for a vault is a file of Files that is not a vault: an Outbox file, a vault of Files or a handle the session does not hold is refused and nothing is read.
/// Regression: the key file press took an Outbox file once the chooser chained the Outbox before Files.
/// Owner: app
#[test]
fn a_key_file_is_chosen_from_files_only() {
    use faraday_kernel::FileId;
    use faraday_kernel::session::FileKind;
    let h = held_in(
        TestView::device()
            .with_selftest_passed()
            .with_outbox_named("out.key")
            .with_inbox_file("b.vault", FileKind::Vault)
            .with_inbox_file("k.key", FileKind::Other),
        None,
        None,
    );
    let mut state = open(&h);
    for p in [Press::More, Press::KeyAsk, Press::KeyChoose] {
        press(&h, &mut state, p);
    }
    // Handle 0 is the Outbox's file, 100 a vault of Files, 9 none.
    for (n, name) in [(0, "out.key"), (100, "b.vault"), (9, "gone.key")] {
        let fx = sent(
            &h,
            &mut state,
            Msg::Press(Press::KeyPick(FileId::minted(n), Text::of(name))),
        );
        assert!(fx.changes.is_empty() && fx.outs.is_empty());
    }
    let fx = sent(
        &h,
        &mut state,
        Msg::Press(Press::KeyPick(FileId::minted(101), Text::of("k.key"))),
    );
    assert_eq!(fx.changes.len(), 1);
}

/// Invariant: Enter in a note's text and in an entry's Notes types a line break and saves nothing; Enter in any other field moves on, and a line break is typed into no other field.
/// Regression: a note could not take a second line, and Enter in it saved the half-typed note.
/// Owner: app
#[test]
fn enter_in_a_notes_field_types_a_line_break() {
    let h = held();
    let mut state = open(&h);
    press(&h, &mut state, Press::Kind(3));
    press(&h, &mut state, Press::Add);
    type_in(&h, &mut state, "one");
    key(&h, &mut state, Key::Enter);
    type_in(&h, &mut state, "two");
    assert!(state.forms.form.is_some());
    let mut edits = press_edits(&h, &mut state, Press::FormSave);
    let Some((_, Edit::Form { fields, .. })) = edits.pop() else {
        panic!("a form edit")
    };
    assert_eq!(
        fields.iter().find(|f| f.0 == field::NOTE).map(|f| &f.1[..]),
        Some(&b"one\ntwo"[..])
    );
    // An entry: Enter moves from the title to the next field, and types a line break in Notes
    // only.
    press(&h, &mut state, Press::FormCancel);
    press(&h, &mut state, Press::Kind(2));
    press(&h, &mut state, Press::Add);
    key(&h, &mut state, Key::Enter);
    assert_eq!(state.forms.form.as_ref().map(|f| f.focus), Some(1));
    key(&h, &mut state, Key::Char('\n'));
    key(&h, &mut state, Key::Enter);
    key(&h, &mut state, Key::Char('\n'));
    assert_eq!(state.forms.form.as_ref().map(|f| f.focus), Some(2));
    key(&h, &mut state, Key::Enter);
    key(&h, &mut state, Key::Enter);
    key(&h, &mut state, Key::Char('x'));
    key(&h, &mut state, Key::Enter);
    key(&h, &mut state, Key::Char('y'));
    let Some(f) = state.forms.form.as_ref() else {
        panic!("the form is up")
    };
    assert_eq!(f.focus, 4);
    let edit = f.edit();
    let Edit::Form { fields, .. } = edit else {
        panic!("a form edit")
    };
    let value = |n: u8| {
        fields
            .iter()
            .find(|f| f.0 == n)
            .map(|f| String::from_utf8_lossy(&f.1).into_owned())
    };
    assert_eq!(value(field::NOTES).as_deref(), Some("x\ny"));
    assert_eq!(value(field::PASSWORD).as_deref(), Some(""));
    assert_eq!(value(field::USERNAME).as_deref(), Some(""));
}

/// Invariant: a record opened while Add's panel is up takes the panel down, so its eyes ask the device check.
/// Regression: Bitcoin keys, Add, then a key's row left the page aside, so the eye of its words did nothing and nothing said why.
/// Owner: app
#[test]
fn opening_a_record_gives_up_add_s_panel() {
    let h = held();
    let mut state = open(&h);
    let key_at = at(&h, kind::KEY, 0);
    press(&h, &mut state, Press::Kind(0));
    press(&h, &mut state, Press::Add);
    assert!(state.place.saving && state.place.aside);
    press(&h, &mut state, Press::Item(key_at));
    assert!(!state.place.saving && !state.place.aside);
    let outs = press_outs(&h, &mut state, Press::Eye(Secret::Words));
    assert!(outs.iter().any(|o| matches!(o, Out::Reveal(_))));
}

/// Invariant: a Save refused for want of memory says what a copy needs and what the computer has free.
/// Regression: the refusal said only that memory is short, where it had said how much was needed and free.
/// Owner: app
#[test]
fn a_save_short_of_memory_says_what_is_needed_and_free() {
    let h = held();
    let mut state = open(&h);
    typed_entry(&h, &mut state);
    let _ = press_edits(&h, &mut state, Press::FormSave);
    let cx = h.view.ctx();
    let fx = seen(VaultContents::update(
        &mut state,
        Msg::Edited(h.id, Err(Refused::Short(100 * 1024 * 1024))),
        &cx,
    ));
    assert!(!fx.asks.is_empty());
    let _ = seen(VaultContents::update(
        &mut state,
        Msg::Memory(Some(512)),
        &cx,
    ));
    let said = headings_drawn(&h, &state);
    assert!(
        said.iter()
            .any(|t| t.contains("1.6\u{a0}GiB") && t.contains("512")),
        "{said:?}"
    );
}

/// Invariant: a Rename of a vault being sealed is refused and writes nothing, so the vault is not counted as changed.
/// Regression: Rename answered "Renamed" for a vault whose seal was running, with no label written.
/// Owner: app
#[test]
fn rename_of_a_vault_being_sealed_is_refused() {
    let (mut store, id) = held_store();
    let net = faraday_bip::keys::Network::Mainnet;
    let c = test_compute();
    let named = |s: &OpenVaults| s.records(id).of(kind::SLOT_LABEL).count();
    let before = (named(&store), store.version(id));
    let job = store.seal_job(id, &[9; SEAL_RANDOM_LEN], &[0; 16 * 64], None);
    assert!(job.is_some());
    assert_eq!(
        edit::apply(&mut store, c, net, id, Edit::Rename(Text::of("Home"))),
        Err(Refused::Locked)
    );
    assert_eq!((named(&store), store.version(id)), before);
}

/// Invariant: a Delete in one vault leaves the Load sheet of another vault up.
/// Regression: Delete in vault A dropped the load of vault B, so B's keys never loaded and nothing said why.
/// Owner: app
#[test]
fn delete_drops_only_its_own_vaults_load() {
    use crate::load::Load;
    let h = held();
    let mut state = open(&h);
    let sheet = |vault| Load {
        vault,
        name: Text::of("v"),
        wallets: Vec::new(),
        left_out: false,
        keys: Vec::new(),
        ticked: Default::default(),
        choice: Default::default(),
    };
    state.loads.sheet = Some(sheet(h.second));
    answered(&h, &mut state, Ok(Made::Deleted));
    assert!(state.loads.sheet.is_some());
    state.loads.sheet = Some(sheet(h.id));
    answered(&h, &mut state, Ok(Made::Deleted));
    assert!(state.loads.sheet.is_none());
}

/// Both vaults on the page, the first shown, its entry `title` chosen.
fn with_both(h: &Held, title: &str) -> State {
    let mut state = open(h);
    let cx = h.view.ctx();
    let _ = seen(VaultContents::update(
        &mut state,
        Msg::Open(h.second, Text::of("b.kdbx")),
        &cx,
    ));
    press(h, &mut state, Press::Tab(0));
    press(h, &mut state, Press::Kind(2));
    let i = cx
        .view
        .vaults
        .open()
        .records(h.id)
        .of(kind::ENTRY)
        .find(|(_, r)| r.public_text(field::TITLE) == Some(title))
        .map(|(i, _)| i);
    press(h, &mut state, Press::Item(i.unwrap_or(0)));
    state
}

fn copy_outs(h: &Held, state: &mut State, p: Press) -> (Vec<(VaultId, Edit)>, usize) {
    let cx = h.view.ctx();
    let fx = seen(VaultContents::update(state, Msg::Press(p), &cx));
    let said = fx.notes.len();
    let edits = fx
        .outs
        .into_iter()
        .filter_map(|o| match o {
            Out::Edit(id, e) => Some((id, *e)),
            _ => None,
        })
        .collect();
    (edits, said)
}

/// Invariant: Copy to lists the other open vaults and a new vault, and picking one hands up one copy of the item addressed to that vault, which the page itself never writes.
/// Regression: the sheet wrote into the target from the page, or offered the vault the item is in, or left a vault that could not take it pressable.
/// Owner: app
#[test]
fn a_copy_goes_up_as_one_edit_to_the_vault_chosen() {
    let h = held();
    let mut state = with_both(&h, "Mail");
    press(&h, &mut state, Press::CopyTo);
    let Some(sheet) = state.copy.sheet.as_ref() else {
        panic!("the sheet is up")
    };
    assert!(matches!(
        sheet.rows.iter().map(|r| r.to).collect::<Vec<_>>()[..],
        [Dest::Open(to), Dest::New] if to == h.second
    ));
    assert!(sheet.rows.iter().all(|r| r.why.is_none()));
    let (edits, _) = copy_outs(&h, &mut state, Press::CopyPick(0));
    assert!(matches!(&edits[..], [(to, Edit::Copy(_))] if *to == h.second));
    assert!(state.copy.sheet.is_none());
}

/// Invariant: a vault that already holds the item is dimmed with its reason and takes no press, and a move over a ring of pending moves says to lock the other vault first.
/// Regression: the same item was copied twice into one vault, or a move made two vaults each wait for the other's seal.
/// Owner: app
#[test]
fn a_vault_holding_the_item_or_making_a_ring_takes_no_press() {
    let bank = Record::new(kind::ENTRY)
        .with(field::TITLE, b"Bank")
        .with(field::USERNAME, b"ann")
        .with(field::PASSWORD, b"hunter2");
    let h = held_with(None, Some(bank));
    let mut state = with_both(&h, "Bank");
    press(&h, &mut state, Press::CopyTo);
    let row = |state: &State| {
        state
            .copy
            .sheet
            .as_ref()
            .and_then(|s| s.rows.first())
            .map(|r| r.why.is_some())
    };
    assert_eq!(row(&state), Some(true));
    assert!(copy_outs(&h, &mut state, Press::CopyPick(0)).0.is_empty());
    // A ring: an item already moved from the second vault into the first waits for the first.
    let h = held();
    let mut state = with_both(&h, "Mail");
    state.know(Vec::new(), vec![(h.second, h.id)]);
    press(&h, &mut state, Press::CopyTo);
    assert_eq!(row(&state), Some(false));
    press(&h, &mut state, Press::CopyCancel);
    press(&h, &mut state, Press::MoveTo);
    assert_eq!(row(&state), Some(true));
    assert!(matches!(
        state
            .copy
            .sheet
            .as_ref()
            .and_then(|s| s.rows[0].why.as_ref()),
        Some(Cannot::Ring(_))
    ));
}

/// Invariant: a move always asks first, hands up one move at the version the sheet was made at, and Cancel at the dialog hands up nothing.
/// Regression: a move went ahead with no dialog, or at a version other than the one its place was taken at.
/// Owner: app
#[test]
fn a_move_asks_first_and_goes_up_at_the_version_of_its_sheet() {
    let h = held();
    let mut state = with_both(&h, "Mail");
    press(&h, &mut state, Press::MoveTo);
    let (edits, _) = copy_outs(&h, &mut state, Press::CopyPick(0));
    assert!(edits.is_empty() && state.copy.sheet.as_ref().is_some_and(|s| s.ask == Some(0)));
    press(&h, &mut state, Press::CopyCancel);
    assert!(copy_outs(&h, &mut state, Press::CopyGo).0.is_empty());
    press(&h, &mut state, Press::MoveTo);
    let _ = copy_outs(&h, &mut state, Press::CopyPick(0));
    let (edits, _) = copy_outs(&h, &mut state, Press::CopyGo);
    let version = h.view.ctx().view.vaults.open().version(h.id);
    assert!(matches!(
        &edits[..],
        [(from, Edit::Move { to, version: v, .. })] if *from == h.id && *to == h.second && *v == version
    ));
}

/// Invariant: an original that changed since the sheet was made refuses the copy with a toast and writes nothing.
/// Regression: the copy took whatever was at the place the sheet had named, an item other than the one chosen.
/// Owner: app
#[test]
fn a_changed_original_refuses_the_copy() {
    let h = held();
    let mut state = with_both(&h, "Mail");
    press(&h, &mut state, Press::CopyTo);
    if let Some(s) = state.copy.sheet.as_mut() {
        s.version += 1;
    }
    let (edits, said) = copy_outs(&h, &mut state, Press::CopyPick(0));
    assert!(edits.is_empty() && said == 1 && state.copy.sheet.is_none());
}

/// The page with a share of a set held by the second vault waiting at its dialog, as picking the
/// second vault leaves it (`relates` is the keys crate's own, tested there).
fn with_share_waiting() -> (Held, State) {
    let a = Record::new(kind::CODEX32_SHARE)
        .with(
            field::CODEX32_STRING,
            b"ms12namea320zyxwvutsrqpnmlkjhgfedcaxrpp870hkkqrm",
        )
        .with(field::CODEX32_KEY, b"name");
    let h = held_with(Some(a), None);
    let mut state = open(&h);
    let cx = h.view.ctx();
    let _ = seen(VaultContents::update(
        &mut state,
        Msg::Open(h.second, Text::of("b.kdbx")),
        &cx,
    ));
    press(&h, &mut state, Press::Tab(0));
    let record = h
        .view
        .ctx()
        .view
        .vaults
        .open()
        .records(h.id)
        .of(kind::CODEX32_SHARE)
        .next()
        .map_or(0, |r| r.0);
    let staged = h
        .view
        .ctx()
        .view
        .vaults
        .open()
        .stage(h.id, record, &[], false);
    state.copy.hold = staged.map(|record| Hold {
        id: h.second,
        name: Text::of("b.kdbx"),
        record,
        moved: None,
    });
    (h, state)
}

/// Invariant: a record waiting at the dialog for a share of a set is held and listed as a typed secret, Cancel, leaving the page and a lock each drop it, and Continue hands it up for the vault it waits for.
/// Regression: a record waiting at a dialog outlived its dialog, or Continue saved it into another vault.
/// Owner: app
#[test]
fn a_share_waiting_at_its_dialog_is_dropped_with_it_and_goes_up_on_continue() {
    for how in 0..4 {
        let (h, mut state) = with_share_waiting();
        assert!(state.copy.hold.is_some());
        assert!(AtLock::holds(&state).typed && state.holds_a_secret());
        match how {
            0 => {
                let (edits, _) = copy_outs(&h, &mut state, Press::SaveAlsoContinue);
                assert!(matches!(&edits[..], [(to, Edit::Copy(_))] if *to == h.second));
            }
            1 => press(&h, &mut state, Press::SaveAlsoCancel),
            // A leave, as the runtime gives it: told, then hidden.
            2 => {
                let cx = h.view.ctx();
                let _ = seen(VaultContents::notice(&mut state, &Notice::Left, &cx));
                let _ = seen(VaultContents::notice(&mut state, &Notice::Hide, &cx));
            }
            _ => AtLock::at_lock(&mut state),
        }
        assert!(state.copy.hold.is_none() && !AtLock::holds(&state).typed);
    }
}

/// Invariant: a vault unlocked for an item waiting for it is judged as an open vault is: the copy goes up, a standing sheet or a changed original is toasted with its reason, and an original that closed ends it with no word.
/// Regression: an item waited past its original's change and was put in as the item that had been chosen, or a refusal said nothing.
/// Owner: app
#[test]
fn a_vault_unlocked_for_a_waiting_item_is_judged_like_an_open_one() {
    let h = held();
    let target = h.view.ctx().view.vaults.open().vault_id(h.second);
    let Some(target) = target else {
        panic!("the second vault is open")
    };
    let waiting = |h: &Held| {
        let mut state = open(h);
        press(h, &mut state, Press::Kind(2));
        press(h, &mut state, Press::Item(at(h, kind::ENTRY, 0)));
        state.know(
            vec![Locked {
                id: target,
                name: Text::of("b"),
                file: Some((faraday_kernel::FileId::minted(5), Text::of("b.kdbx"))),
            }],
            Vec::new(),
        );
        press(h, &mut state, Press::CopyTo);
        let cx = h.view.ctx();
        let fx = seen(VaultContents::update(
            &mut state,
            Msg::Press(Press::CopyPick(0)),
            &cx,
        ));
        assert!(fx.outs.iter().any(|o| matches!(o, Out::Unlock(..))));
        assert!(state.copy.wait.is_some() && state.copy.sheet.is_none());
        state
    };
    let unlock = |h: &Held, state: &mut State| {
        let cx = h.view.ctx();
        seen(VaultContents::update(
            state,
            Msg::Open(h.second, Text::of("b.kdbx")),
            &cx,
        ))
    };
    // As it was: the copy goes up.
    let mut state = waiting(&h);
    let fx = unlock(&h, &mut state);
    assert!(
        fx.outs.iter().any(
            |o| matches!(o, Out::Edit(to, e) if *to == h.second && matches!(**e, Edit::Copy(_)))
        )
    );
    // A sheet standing: nothing goes up, and a toast says why.
    let mut state = waiting(&h);
    state.loads.pass_seeds = Some(crate::load::PassSeeds {
        wallet_name: Text::new(),
        policy: savings_policy(),
        missing: Vec::new(),
        seeds: Vec::new(),
        picked: None,
    });
    let fx = unlock(&h, &mut state);
    assert!(fx.outs.is_empty() && fx.notes.len() == 1);
    // A changed original: refused with a toast.
    let mut state = waiting(&h);
    if let Some(w) = state.copy.wait.as_mut() {
        w.version += 1;
    }
    let fx = unlock(&h, &mut state);
    assert!(fx.outs.is_empty() && fx.notes.len() == 1);
    // An original that closed: no word.
    let mut state = waiting(&h);
    let cx = h.view.ctx();
    let _ = seen(VaultContents::update(&mut state, Msg::Closed(h.id), &cx));
    let fx = unlock(&h, &mut state);
    assert!(fx.outs.is_empty() && fx.notes.is_empty() && state.copy.wait.is_none());
    // The screen it waited at ended with no vault (Back, the list left) or the page was left: a
    // vault unlocked or made later, for another reason, takes nothing.
    for how in 0..4 {
        let mut state = waiting(&h);
        let cx = h.view.ctx();
        if how >= 2
            && let Some(w) = state.copy.wait.as_mut()
        {
            w.new = true;
            w.to = None;
        }
        if how % 2 == 0 {
            let _ = seen(VaultContents::update(&mut state, Msg::Ended, &cx));
        } else {
            let _ = seen(VaultContents::notice(&mut state, &Notice::Left, &cx));
        }
        assert!(state.copy.wait.is_none(), "{how}");
        let fx = unlock(&h, &mut state);
        assert!(fx.outs.is_empty() && fx.notes.is_empty(), "{how}");
        let fx = seen(VaultContents::update(&mut state, Msg::Made(target), &cx));
        assert!(fx.outs.is_empty() && state.copy.wait.is_none(), "{how}");
    }
}

/// Two vaults of one store, the first holding a mail entry and a key, the second a mail entry too.
fn two() -> (OpenVaults, VaultId, VaultId) {
    let mut store = OpenVaults::default();
    let mut ids = Vec::new();
    for _ in 0..2 {
        let stretched = StretchJob::open(file().clone(), SecretText::of("abc")).run(test_compute());
        let Ok((id, _)) = store.adopt(stretched) else {
            panic!("the vault file opens")
        };
        ids.push(id);
    }
    store.insert(ids[0], Record::new(kind::ENTRY).with(field::TITLE, b"Mail"));
    let mnemonic = faraday_keys::words::parse(test_compute(), Language::English, WORDS).ok();
    if let Some(m) = &mnemonic {
        store.insert(
            ids[0],
            Record::new(kind::KEY).with(field::KEY, &words_payload(m)),
        );
    }
    (store, ids[0], ids[1])
}

/// Invariant: a move puts the record into the target before it takes the item out of the original, the item leaves only where the original is as it was and takes the removal, and otherwise the record stays in both, counted for the target alone.
/// Regression: a move removed the item first, or a move whose second half failed lost the item, or counted a vault it did not change.
/// Owner: app
#[test]
fn a_move_puts_in_before_it_takes_out_and_never_loses_the_item() {
    let titles = |s: &OpenVaults, id| s.records(id).of(kind::ENTRY).count();
    let go = |s: &mut OpenVaults, (a, b): (VaultId, VaultId), version: Option<u64>| {
        let mail = s.records(a).of(kind::ENTRY).next().map_or(0, |r| r.0);
        let Some(record) = s.stage(a, mail, &[], false) else {
            panic!("staged")
        };
        let version = version.unwrap_or_else(|| s.version(a));
        edit::apply(
            s,
            test_compute(),
            faraday_bip::keys::Network::Mainnet,
            a,
            Edit::Move {
                to: b,
                at: mail,
                version,
                record,
            },
        )
    };
    // The original changed meanwhile: the record is put in and stays, a copy.
    let (mut store, a, b) = two();
    let stale = store.version(a) + 1;
    assert_eq!(
        go(&mut store, (a, b), Some(stale)),
        Ok(Made::Moved { to: b, left: false })
    );
    assert_eq!((titles(&store, a), titles(&store, b)), (1, 1));
    // The original is being sealed: nothing can be taken out of it, and nothing is lost.
    let (mut store, a, b) = two();
    let job = store.seal_job(a, &[9; SEAL_RANDOM_LEN], &[0; 16 * 64], None);
    assert!(job.is_some());
    assert_eq!(
        go(&mut store, (a, b), None),
        Ok(Made::Moved { to: b, left: false })
    );
    assert_eq!((titles(&store, a), titles(&store, b)), (1, 1));
    // As it was: the item leaves.
    let (mut store, a, b) = two();
    assert_eq!(
        go(&mut store, (a, b), None),
        Ok(Made::Moved { to: b, left: true })
    );
    assert_eq!((titles(&store, a), titles(&store, b)), (0, 1));
    // The target takes nothing (sealing): the move is refused whole and the item stays.
    let (mut store, a, b) = two();
    let job = store.seal_job(b, &[9; SEAL_RANDOM_LEN], &[0; 16 * 64], None);
    assert!(job.is_some());
    assert_eq!(go(&mut store, (a, b), None), Err(Refused::Locked));
    assert_eq!((titles(&store, a), titles(&store, b)), (1, 0));
}

/// Invariant: a copy of a key a vault already holds is refused as holding it, and put in a vault that is being sealed it is refused as locked, each leaving the vault as it was.
/// Regression: the same key was put in twice, or a refused copy was counted as a change.
/// Owner: app
#[test]
fn a_copy_of_a_held_key_is_refused_and_writes_nothing() {
    let (mut store, a, b) = two();
    let (c, net) = (test_compute(), faraday_bip::keys::Network::Mainnet);
    let key = store.records(a).of(kind::KEY).next().map_or(0, |r| r.0);
    let Some(record) = store.stage(a, key, &[], false) else {
        panic!("staged")
    };
    assert_eq!(
        edit::apply(&mut store, c, net, b, Edit::Copy(record)),
        Ok(Made::Copied)
    );
    let before = (store.records(b).len(), store.version(b));
    let Some(record) = store.stage(a, key, &[], false) else {
        panic!("staged")
    };
    assert_eq!(
        edit::apply(&mut store, c, net, b, Edit::Copy(record)),
        Err(Refused::Holds)
    );
    assert_eq!((store.records(b).len(), store.version(b)), before);
    // A vault being sealed takes no record.
    let other = store.stage(a, key, &[], false);
    let job = store.seal_job(b, &[9; SEAL_RANDOM_LEN], &[0; 16 * 64], None);
    assert!(job.is_some() && other.is_some());
    let before = (store.records(b).len(), store.version(b));
    if let Some(record) = other {
        assert_eq!(
            edit::apply(&mut store, c, net, b, Edit::Copy(record)),
            Err(Refused::Locked)
        );
    }
    assert_eq!((store.records(b).len(), store.version(b)), before);
}

/// Invariant: a copy refused for want of memory says the MiB it needs, as a form's refusal does.
/// Regression: the refusal said only that memory is short, so the person could not tell what to free.
/// Owner: app
#[test]
fn a_copy_refused_for_memory_says_what_it_needs() {
    let (store, _, b) = two();
    let why = Cannot::of(Refused::Short(1 << 30), &store, b);
    let Some(why) = why else { panic!("a refusal") };
    let said = why.words(&faraday_strings::EN, &Text::of("b"));
    assert!(said.as_str().contains("16384"), "{}", said.as_str());
}

/// Invariant: a copy the vault has no memory for is said once, with what it needs beside what this computer has free.
/// Regression: the refusal gave the need alone, so the person could not tell how far short the computer is.
/// Owner: app
#[test]
fn a_copy_short_of_memory_is_said_beside_what_is_free() {
    let h = held();
    let mut state = with_both(&h, "Mail");
    press(&h, &mut state, Press::CopyTo);
    let _ = copy_outs(&h, &mut state, Press::CopyPick(0));
    let cx = h.view.ctx();
    let short = Msg::Edited(h.second, Err(Refused::Short(1 << 30)));
    let mut fx = seen(VaultContents::update(&mut state, short, &cx));
    assert!(fx.notes.is_empty(), "said once what is free is known");
    let Some(ask) = fx.asks.pop() else {
        panic!("the free memory asked")
    };
    let free = faraday_app_test::answer(ask, faraday_port::ask::Answer::Memory(Some(2048)));
    let fx = seen(VaultContents::update(&mut state, free, &cx));
    let said = faraday_app_test::with_show(|show| match fx.notes[0].words(show) {
        faraday_kernel::Line::Fixed(t) => t.to_owned(),
        faraday_kernel::Line::Filled(t) => t.as_str().to_owned(),
    });
    let (need, free) = (
        faraday_present::mib(16384, &faraday_strings::EN),
        faraday_present::mib(2048, &faraday_strings::EN),
    );
    assert!(
        fx.notes.len() == 1 && said.contains(need.as_str()) && said.contains(free.as_str()),
        "{said}"
    );
}

// ---- Save to a stick and the key file ----

/// The Outbox writes in `fx`, each with its answer: the file's name, its bytes and whether it is a secret let out.
fn puts(
    fx: &mut faraday_app_test::Seen<Msg, Out>,
) -> Vec<(String, Vec<u8>, bool, faraday_kernel::ChangeReply<Msg>)> {
    use faraday_kernel::AnyChange;
    use faraday_kernel::session::Change as SessionChange;
    fx.changes
        .drain(..)
        .map(|c| {
            let (any, reply) = faraday_app_test::changed(c);
            let AnyChange::Session(SessionChange::PutOutbox(put)) = any else {
                panic!("the change is not a put in the Outbox")
            };
            (
                put.name.as_str().to_owned(),
                put.bytes.expose().to_vec(),
                matches!(
                    &put.admit,
                    faraday_kernel::session::Admit::Held(c)
                        if c.covers(&faraday_crypto::sha256(put.bytes.expose()))
                ),
                reply,
            )
        })
        .collect()
}

/// `msg` handled; a hold's press (Save's, Make a key file's) is handled as the runtime sends it
/// once the hold is held to its end, with the hold lent.
fn sent(h: &Held, state: &mut State, msg: Msg) -> faraday_app_test::Seen<Msg, Out> {
    let hold = faraday_app_test::hold_done();
    let cx = if matches!(msg, Msg::Press(Press::SaveHold | Press::KeyHold)) {
        h.view.ctx_holding(&hold)
    } else {
        h.view.ctx()
    };
    seen(VaultContents::update(state, msg, &cx))
}

/// The key's page, up.
fn key_page(h: &Held) -> State {
    let mut state = open(h);
    press(h, &mut state, Press::Item(at(h, kind::KEY, 0)));
    state
}

/// Invariant: Save to a stick offers a key's words and its SeedQR under neutral names (`seed-1.txt`, `seedqr-1.png`, no fingerprint), holds no bytes of either until Save is held, and then writes both to the Outbox as secrets let out; an unticked line is not written and Cancel writes nothing.
/// Regression: Save wrote a seed to the Outbox without the hold, kept the words in the popup's state, or wrote a line the person had unticked.
/// Owner: app
#[test]
fn save_to_a_stick_makes_a_keys_words_and_seedqr_only_at_the_hold() {
    let h = held();
    let mut state = key_page(&h);
    press(&h, &mut state, Press::SaveToStick);
    let Some(save) = state.stick.save.as_ref() else {
        panic!("the popup is up")
    };
    let names: Vec<_> = save
        .lines
        .iter()
        .map(|l| l.names[0].as_str().to_owned())
        .collect();
    assert_eq!(names, ["seed-1.txt", "seedqr-1.png"]);
    // Nothing of the seed is held: the lines hold names, and no secret shows on the page.
    assert!(save.lines.iter().all(|l| l.made.is_empty()) && !state.secrets.any());
    // Save asks the hold first, and writes nothing.
    let fx = sent(&h, &mut state, Msg::Press(Press::SaveGo));
    assert!(fx.changes.is_empty() && state.stick.save.as_ref().is_some_and(|s| s.asking));
    // The hold writes both, as secrets, and the popup is gone.
    let mut fx = sent(&h, &mut state, Msg::Press(Press::SaveHold));
    let written = puts(&mut fx);
    assert!(state.stick.save.is_none());
    assert_eq!(written.len(), 2);
    assert!(written.iter().all(|w| w.2));
    assert_eq!(written[0].0, "seed-1.txt");
    assert_eq!(written[0].1, format!("{WORDS}\n").into_bytes());
    assert_eq!(written[1].0, "seedqr-1.png");
    assert!(written[1].1.starts_with(&[0x89, b'P', b'N', b'G']));
    // Both answered: what waits for the stick is said once.
    let mut said = 0;
    for (_, _, _, reply) in written {
        let (msg, _) = reply(faraday_kernel::Done::Session(
            faraday_kernel::session::Done::PutOutbox(Ok(faraday_kernel::FileId::minted(5))),
        ));
        said += sent(&h, &mut state, msg).notes.len();
    }
    assert_eq!(said, 1);

    // The SeedQR unticked is not written; Cancel writes nothing.
    press(&h, &mut state, Press::SaveToStick);
    press(&h, &mut state, Press::SaveTick(1));
    let _ = sent(&h, &mut state, Msg::Press(Press::SaveGo));
    let mut fx = sent(&h, &mut state, Msg::Press(Press::SaveHold));
    assert_eq!(puts(&mut fx).len(), 1);
    press(&h, &mut state, Press::SaveToStick);
    let _ = sent(&h, &mut state, Msg::Press(Press::SaveGo));
    let fx = sent(&h, &mut state, Msg::Press(Press::SaveCancel));
    assert!(fx.changes.is_empty() && state.stick.save.is_none());
}

/// Invariant: Save's hold press that comes with no completed hold (a tap, a hold let go early, a press the runtime did not lend the hold to) writes no file of a key's words or SeedQR, under any name or as any kind, and leaves the popup asking; the hold then completed writes them as secrets.
/// Regression: a secret line with no hold fell through to a wallet's public file, so the SeedQR picture went in unmarked and crossed every lock.
/// Owner: app
#[test]
fn save_without_its_hold_writes_no_seed_line() {
    let h = held();
    let mut state = key_page(&h);
    press(&h, &mut state, Press::SaveToStick);
    let _ = sent(&h, &mut state, Msg::Press(Press::SaveGo));
    // The hold's press with no hold lent: nothing goes to the Outbox, the popup still asks.
    let mut fx = seen(VaultContents::update(
        &mut state,
        Msg::Press(Press::SaveHold),
        &h.view.ctx(),
    ));
    assert!(puts(&mut fx).is_empty());
    assert!(state.stick.save.as_ref().is_some_and(|s| s.asking));
    // Held to its end, the words and the SeedQR go out as secrets let out.
    let mut fx = sent(&h, &mut state, Msg::Press(Press::SaveHold));
    let written = puts(&mut fx);
    assert_eq!(written.len(), 2);
    assert!(written.iter().all(|w| w.2));
}

/// Invariant: Save to a stick for a wallet writes its public files at once, with no hold, as files that are not secrets, the descriptor ticked and the rest not.
/// Regression: a wallet's public file asked the hold for secrets, was marked secret, or was written without being ticked.
/// Owner: app
#[test]
fn save_to_a_stick_writes_a_wallets_public_files_at_once() {
    let wallet = Record::new(kind::WALLET)
        .with(
            field::WALLET,
            b"wpkh([73c5da0a/84'/0'/0']xpub6CatWdiZiodmUeTDp8LT5or8nmbKNcuyvz7WyksVFkKB4RHwCD3XyuvPEbvqAQY3rAPshWcMLoP2fMFMKHPJ4ZeZXYVUhLv1VMrjPC7PW6V/0/*)",
        )
        .with(field::WALLET_NAME, b"My Coins");
    let h = held_with(Some(wallet), None);
    let mut state = open(&h);
    press(&h, &mut state, Press::Kind(1));
    let last = at(&h, kind::WALLET, 1);
    press(&h, &mut state, Press::Item(last));
    press(&h, &mut state, Press::SaveToStick);
    let Some(save) = state.stick.save.as_ref() else {
        panic!("the popup is up")
    };
    assert!(!save.seed && save.lines[0].ticked && !save.lines[1].ticked);
    let mut fx = sent(&h, &mut state, Msg::Press(Press::SaveGo));
    let written = puts(&mut fx);
    assert_eq!(written.len(), 1);
    assert_eq!(written[0].0, "my-coins-descriptor.txt");
    assert!(written[0].1.ends_with(b"\n") && !written[0].2);
}

/// Invariant: Save to a stick for a wallet offers, after its descriptor, the descriptor's QR picture and the file of each other software Back up writes for (Sparrow's, Bitcoin Core's for a single-key wallet); each ticked is written as the wallet's own public files make it.
/// Regression: Save to a stick wrote only the descriptor, Bitcoin Core's and BIP 129's files, and no QR picture or Sparrow's file.
/// Owner: app
#[test]
fn save_to_a_stick_writes_a_wallets_qr_picture_and_sparrows_file() {
    let wallet = Record::new(kind::WALLET)
        .with(
            field::WALLET,
            b"wpkh([73c5da0a/84'/0'/0']xpub6CatWdiZiodmUeTDp8LT5or8nmbKNcuyvz7WyksVFkKB4RHwCD3XyuvPEbvqAQY3rAPshWcMLoP2fMFMKHPJ4ZeZXYVUhLv1VMrjPC7PW6V/0/*)",
        )
        .with(field::WALLET_NAME, b"My Coins");
    let h = held_with(Some(wallet), None);
    let mut state = open(&h);
    press(&h, &mut state, Press::Kind(1));
    let last = at(&h, kind::WALLET, 1);
    press(&h, &mut state, Press::Item(last));
    press(&h, &mut state, Press::SaveToStick);
    let lines = state.stick.save.as_ref().map_or(0, |s| s.lines.len());
    assert_eq!(
        lines, 4,
        "the descriptor, its QR picture, Sparrow's and Bitcoin Core's"
    );
    press(&h, &mut state, Press::SaveTick(1));
    press(&h, &mut state, Press::SaveTick(2));
    let mut fx = sent(&h, &mut state, Msg::Press(Press::SaveGo));
    let written = puts(&mut fx);
    let named = |end: &str| written.iter().find(|w| w.0.ends_with(end));
    assert!(named(".png").is_some_and(|w| w.1.starts_with(&[0x89, b'P', b'N', b'G'])));
    let sparrow = named("my-coins-wallet.json").map(|w| String::from_utf8_lossy(&w.1).into_owned());
    assert!(
        sparrow.is_some_and(|t| t.contains("73c5da0a")),
        "{:?}",
        written.iter().map(|w| &w.0).collect::<Vec<_>>()
    );
    assert!(named("bitcoin-core.json").is_none(), "unticked");
}

/// Invariant: Save to a stick for a multisig wallet makes the hardware signers' config, whose making rebuilds the wallet to check it, on the worker and not as the popup opens; its line joins the popup it was asked for when the worker answers, and a popup given up takes none.
/// Regression: the popup worked the config's rebuild check out inline as it opened, though its kind is marked slow.
/// Owner: app
#[test]
fn save_to_a_stick_makes_a_multisig_config_on_the_worker() {
    const SORTED: &[u8] = b"wsh(sortedmulti(2,[6738736c/48h/0h/0h/2h]xpub6FC1fXFP1GXLX5TKtcjHGT4q89SDRehkQLtbKJ2PzWcvbBHtyDsJPLtpLtkGqYNYZdVVAjRQ5kug9CsapegmmeRutpP7PW4u4wVF9JfkDhw/<0;1>/*,[b2b1f0cf/48h/0h/0h/2h]xpub6EWhjpPa6FqrcaPBuGBZRJVjzGJ1ZsMygRF26RwN932Vfkn1gyCiTbECVitBjRCkexEvetLdiqzTcYimmzYxyR1BZ79KNevgt61PDcukmC7/<0;1>/*))";
    let wallet = Record::new(kind::WALLET)
        .with(field::WALLET, SORTED)
        .with(field::WALLET_NAME, b"Joint");
    let h = held_with(Some(wallet), None);
    let mut state = open(&h);
    press(&h, &mut state, Press::Kind(1));
    let last = at(&h, kind::WALLET, 1);
    press(&h, &mut state, Press::Item(last));
    let config = |state: &State| {
        state.stick.save.as_ref().and_then(|s| {
            s.lines
                .iter()
                .position(|l| l.names.iter().any(|n| n.ends_with("-multisig-config.txt")))
        })
    };
    let mut fx = sent(&h, &mut state, Msg::Press(Press::SaveToStick));
    assert!(state.stick.save.is_some(), "the popup is up");
    assert_eq!(config(&state), None, "not made as the popup opens");
    let Some(job) = fx.jobs.pop() else {
        panic!("the config is asked of the worker")
    };
    let (kind_of_job, made) = faraday_app_test::work(job);
    assert_eq!(kind_of_job, crate::STICK_FILES);
    // Given up and opened again, the first popup's answer is not this one's.
    press(&h, &mut state, Press::SaveCancel);
    let _ = sent(&h, &mut state, made);
    assert_eq!(state.stick.save.as_ref().map(|s| s.lines.len()), None);
    let mut fx = sent(&h, &mut state, Msg::Press(Press::SaveToStick));
    let Some(job) = fx.jobs.pop() else {
        panic!("asked again")
    };
    let _ = sent(&h, &mut state, faraday_app_test::work(job).1);
    let Some(k) = config(&state) else {
        panic!("the config's line came with the answer")
    };
    press(&h, &mut state, Press::SaveTick(k));
    let mut fx = sent(&h, &mut state, Msg::Press(Press::SaveGo));
    let written = puts(&mut fx);
    let text = written
        .iter()
        .find(|w| w.0.ends_with("-multisig-config.txt"))
        .map(|w| String::from_utf8_lossy(&w.1).into_owned());
    assert!(
        text.is_some_and(|t| t.starts_with("# Coldcard Multisig setup file")),
        "{:?}",
        written.iter().map(|w| &w.0).collect::<Vec<_>>()
    );
}

/// The presses of the list rows' own buttons on the page now.
fn row_buttons(h: &Held, state: &State) -> Vec<Press> {
    h.view.showing(|view, show| {
        let model = <VaultContents as faraday_present::Present>::present(state, view, show);
        let mut out = Vec::new();
        for b in &model.0.0 {
            if let Block::ButtonList { rows, .. } = b {
                for r in rows {
                    if let Some(
                        faraday_organisms::Offered::Yes(p)
                        | faraday_organisms::Offered::Refused(p, _),
                    ) = r.button.as_ref().map(|b| &b.offered)
                    {
                        out.push(p.clone());
                    }
                }
            }
        }
        out
    })
}

/// Invariant: A key row's own Load in the list loads that record alone in a job, the row not selected; it loads nothing once the list no longer shows the record or the vault changed since the row was drawn.
/// Regression: the rows had no Load of their own, or a press drawn before a change loaded another record than the one it showed (main's `V::LoadRow` stale rule).
/// Owner: app
#[test]
fn a_rows_own_load_loads_its_record_alone_while_the_list_shows_it() {
    let h = held();
    let mut state = open(&h);
    press(&h, &mut state, Press::Kind(0));
    let key = at(&h, kind::KEY, 0);
    let Some(load) = row_buttons(&h, &state)
        .into_iter()
        .find(|p| matches!(p, Press::LoadRow(_, i, _) if *i == key))
    else {
        panic!("the key's row offers its own Load")
    };
    let Press::LoadRow(id, i, version) = load.clone() else {
        unreachable!()
    };
    // A row drawn at another version of the vault loads nothing.
    let stale = sent(
        &h,
        &mut state,
        Msg::Press(Press::LoadRow(id, i, version + 1)),
    );
    assert!(stale.jobs.is_empty() && stale.changes.is_empty());
    // The list on another kind no longer shows the record: nothing loads.
    press(&h, &mut state, Press::Kind(2));
    let gone = sent(&h, &mut state, Msg::Press(load.clone()));
    assert!(gone.jobs.is_empty() && gone.changes.is_empty());
    press(&h, &mut state, Press::Kind(0));
    let mut fx = sent(&h, &mut state, Msg::Press(load));
    let Some(job) = fx.jobs.pop() else {
        panic!("the record loads")
    };
    assert_eq!(faraday_app_test::work(job).0, crate::LOAD);
    assert_eq!(state.place.item, None, "the row is not selected");
}

/// Make a key file as a person does: its row, then the hold the dialog asks.
fn make_held(h: &Held, state: &mut State) -> faraday_app_test::Seen<Msg, Out> {
    press(h, state, Press::KeyMake);
    sent(h, state, Msg::Press(Press::KeyHold))
}

/// Invariant: Make a key file asks the hold that saves its file without encryption before it draws a byte or puts a file in the Outbox: the row alone, the hold with no dialog, and Cancel draw and write nothing.
/// Regression: the key file was drawn and put in the Outbox on the row's press, with no completed hold (the bypass `vault_key_file` consent).
/// Owner: app
#[test]
fn a_key_file_is_made_only_after_its_hold() {
    let h = held();
    let mut state = open(&h);
    // The hold with no dialog up does nothing.
    let fx = sent(&h, &mut state, Msg::Press(Press::KeyHold));
    assert!(fx.changes.is_empty() && fx.outs.is_empty() && !state.key.busy());
    for p in [Press::More, Press::KeyAsk] {
        press(&h, &mut state, p);
    }
    // The row asks the hold; nothing is drawn.
    let fx = sent(&h, &mut state, Msg::Press(Press::KeyMake));
    assert!(fx.changes.is_empty() && fx.outs.is_empty() && !state.key.busy());
    assert!(state.key.more == Some(crate::key_file::More::Hold));
    // Cancel gives the hold up: a hold press after it does nothing.
    press(&h, &mut state, Press::KeyCancel);
    let fx = sent(&h, &mut state, Msg::Press(Press::KeyHold));
    assert!(fx.changes.is_empty() && fx.outs.is_empty() && !state.key.busy());
    // The hold draws.
    for p in [Press::More, Press::KeyAsk] {
        press(&h, &mut state, p);
    }
    let fx = make_held(&h, &mut state);
    assert_eq!(fx.changes.len(), 1);
}

/// Invariant: Make a key file draws its 32 bytes from the session, the store makes the key, its KeePass document goes to the Outbox as a secret under `<vault name>.keyx` and is then pending for the seal, and a refused put takes the key back so no key file waits for a document that is not kept.
/// Regression: the key file was made from bytes the session did not draw, written under another file's name, written as a public file, or left pending with no `.keyx` to open the vault by.
/// Owner: app
#[test]
fn make_a_key_file_draws_from_the_session_and_keeps_its_document_in_the_outbox() {
    use faraday_kernel::session::{Change as SessionChange, Done as SessionDone};
    use faraday_kernel::{AnyChange, Done, FileId};
    let h = held();
    let mut state = open(&h);
    for p in [Press::More, Press::KeyAsk] {
        press(&h, &mut state, p);
    }
    let mut fx = make_held(&h, &mut state);
    assert_eq!(fx.changes.len(), 1);
    let (any, reply) = faraday_app_test::changed(fx.changes.remove(0));
    let AnyChange::Session(SessionChange::Draw(draw)) = any else {
        panic!("the change is not a draw")
    };
    assert!(draw.n == 32 && draw.what == "vault key file");
    // A second press before the answer draws nothing more.
    let again = sent(&h, &mut state, Msg::Press(Press::KeyMake));
    assert!(again.changes.is_empty() && again.outs.is_empty());
    let (msg, _) = reply(Done::Session(SessionDone::Draw(Ok(
        faraday_port::bytes::Bytes::new(vec![5; 32]),
    ))));
    let mut fx = sent(&h, &mut state, msg);
    let Some(Out::KeyFile(ticket, _, edit)) = fx.outs.pop() else {
        panic!("the edit is handed up")
    };
    assert!(matches!(*edit, crate::KeyEdit::Make(ref k) if **k == [5; 32]));
    // The composite's store makes it.
    let mut store = OpenVaults::default();
    let stretched = StretchJob::open(file().clone(), SecretText::of("abc")).run(test_compute());
    let Ok((own, _)) = store.adopt(stretched) else {
        panic!("the vault file opens")
    };
    let done = crate::apply_key_file(&mut store, own, *edit);
    assert!(store.key_file_changing(own) && store.key_file_made(own));
    let mut fx = sent(&h, &mut state, Msg::KeyApplied(ticket, done));
    let mut written = puts(&mut fx);
    assert_eq!(written.len(), 1);
    let (name, bytes, secret, reply) = written.remove(0);
    assert_eq!(name, "a.keyx");
    assert!(secret && bytes.starts_with(b"<?xml"));
    // Put: the key is pending for its seal.
    let (msg, _) = reply(Done::Session(SessionDone::PutOutbox(Ok(FileId::minted(9)))));
    let fx = sent(&h, &mut state, msg);
    assert!(matches!(fx.outs[..], [Out::KeyPending(_, f)] if f == FileId::minted(9)));
    assert_eq!(fx.notes.len(), 1);

    // A put the Outbox refuses takes the key back.
    let fx = sent(&h, &mut state, Msg::Press(Press::More));
    assert!(fx.outs.is_empty());
    press(&h, &mut state, Press::KeyAsk);
    let mut fx = make_held(&h, &mut state);
    let (_, reply) = faraday_app_test::changed(fx.changes.remove(0));
    let (msg, _) = reply(Done::Session(SessionDone::Draw(Ok(
        faraday_port::bytes::Bytes::new(vec![6; 32]),
    ))));
    let mut fx = sent(&h, &mut state, msg);
    let Some(Out::KeyFile(ticket, _, edit)) = fx.outs.pop() else {
        panic!("the edit is handed up")
    };
    let done = crate::apply_key_file(&mut store, own, *edit);
    let mut fx = sent(&h, &mut state, Msg::KeyApplied(ticket, done));
    let (_, _, _, reply) = puts(&mut fx).remove(0);
    let (msg, _) = reply(Done::Session(SessionDone::PutOutbox(Err(
        faraday_keys::Refusal::SecretNotHeld,
    ))));
    let mut fx = sent(&h, &mut state, msg);
    let Some(Out::KeyFile(ticket, _, edit)) = fx.outs.pop() else {
        panic!("the key is taken back")
    };
    assert!(matches!(*edit, crate::KeyEdit::Unmake));
    let done = crate::apply_key_file(&mut store, own, *edit);
    assert!(!store.key_file_made(own));
    let fx = sent(&h, &mut state, Msg::KeyApplied(ticket, done));
    assert_eq!(fx.notes.len(), 1);
}

/// Invariant: a draw, a read or an edit of the key file that is answered after the page was left or the device locked does nothing: no key is made from it and nothing is written.
/// Regression: a key file drawn before a lock was made and put in the Outbox after it, from state the lock should have wiped.
/// Owner: app
#[test]
fn a_key_file_step_answered_after_a_lock_or_leaving_does_nothing() {
    use faraday_kernel::session::{Change as SessionChange, Done as SessionDone};
    use faraday_kernel::{AnyChange, Done, Notice};
    let h = held();
    for lock in [true, false] {
        let mut state = open(&h);
        for p in [Press::More, Press::KeyAsk] {
            press(&h, &mut state, p);
        }
        let mut fx = make_held(&h, &mut state);
        let (any, reply) = faraday_app_test::changed(fx.changes.remove(0));
        assert!(matches!(any, AnyChange::Session(SessionChange::Draw(_))));
        if lock {
            AtLock::at_lock(&mut state);
        } else {
            let cx = h.view.ctx();
            let _ = seen(VaultContents::notice(&mut state, &Notice::Left, &cx));
        }
        assert!(!state.holds().typed && !state.key.busy() && state.key.more.is_none());
        let (msg, _) = reply(Done::Session(SessionDone::Draw(Ok(
            faraday_port::bytes::Bytes::new(vec![5; 32]),
        ))));
        let fx = sent(&h, &mut state, msg);
        assert!(fx.outs.is_empty() && fx.changes.is_empty() && fx.notes.is_empty());
    }
}

/// Invariant: no session randomness says so and makes no key file; Remove key file is offered only where the next seal would write one.
/// Regression: a refused draw left a key file pending made from zeroes, or Remove was offered for a vault with no key file.
/// Owner: app
#[test]
fn no_randomness_makes_no_key_file_and_remove_needs_one() {
    use faraday_kernel::session::{Change as SessionChange, Done as SessionDone};
    use faraday_kernel::{AnyChange, Done};
    let h = held();
    let mut state = open(&h);
    for p in [Press::More, Press::KeyAsk] {
        press(&h, &mut state, p);
    }
    // The vault has no key file: Remove does nothing.
    let fx = sent(&h, &mut state, Msg::Press(Press::KeyRemove));
    assert!(fx.outs.is_empty() && state.key.more.is_some());
    let mut fx = make_held(&h, &mut state);
    let (any, reply) = faraday_app_test::changed(fx.changes.remove(0));
    assert!(matches!(any, AnyChange::Session(SessionChange::Draw(_))));
    let (msg, _) = reply(Done::Session(SessionDone::Draw(Err(
        faraday_kernel::session::NoRandomness::System,
    ))));
    let fx = sent(&h, &mut state, msg);
    assert!(fx.outs.is_empty() && fx.notes.len() == 1 && !state.key.busy());
}

/// Invariant: Save to a stick's popup (and the hold it asks), the ⋮ menu, the Key file dialog and the list a key file is chosen from are each shown as a sheet while up, none otherwise.
/// Regression: a state was up with no sheet drawn for it, so the page behind took no press and the person could not leave.
/// Owner: app
#[test]
fn each_screen_of_save_to_a_stick_and_the_key_file_is_a_sheet() {
    let h = held();
    let shown = |state: &State| {
        h.view
            .showing(|view, show| crate::sheet(state, view, show).map(|s| s.0))
    };
    let mut state = key_page(&h);
    assert!(shown(&state).is_none());
    press(&h, &mut state, Press::SaveToStick);
    assert_eq!(shown(&state), Some(crate::SAVE_SHEET));
    let _ = sent(&h, &mut state, Msg::Press(Press::SaveGo));
    assert_eq!(shown(&state), Some(crate::SAVE_SHEET));
    press(&h, &mut state, Press::SaveCancel);
    assert!(shown(&state).is_none());
    let mut state = open(&h);
    for p in [Press::More, Press::KeyAsk, Press::KeyChoose] {
        press(&h, &mut state, p);
        assert_eq!(shown(&state), Some(crate::KEY_SHEET));
    }
    press(&h, &mut state, Press::KeyCancel);
    assert!(shown(&state).is_none());
}

// ---- Export for KeePass ----

mod export_tests {
    use super::*;
    use crate::export::{Why, free_among, out_title};
    use faraday_kernel::session::{self, Change as SessionChange};
    use faraday_kernel::{AnyChange, Done, FileId};
    use faraday_organisms::Offered;
    use faraday_port::bytes::Bytes;

    const PASS: &str = "keepass passphrase";

    fn type_text(h: &Held, state: &mut State, text: &str) {
        for c in text.chars() {
            let _ = sent(h, state, Msg::Key(Key::Char(c)));
        }
    }

    /// The page of the `nth` entry with the export's prompt up and the passphrase typed twice.
    fn prompt_with(h: &Held, nth: usize, (first, second): (&str, &str)) -> State {
        let mut state = open(h);
        press(h, &mut state, Press::Kind(2));
        press(h, &mut state, Press::Item(at(h, kind::ENTRY, nth)));
        press(h, &mut state, Press::ExportKdbx);
        type_text(h, &mut state, first);
        let _ = sent(h, &mut state, Msg::Key(Key::Tab));
        type_text(h, &mut state, second);
        state
    }

    fn error(state: &State) -> Option<&Why> {
        state.export.prompt.as_ref().and_then(|p| p.error.as_ref())
    }

    /// The labels of the prompt's buttons and whether each is offered.
    fn buttons(h: &Held, state: &State) -> Vec<(String, bool)> {
        h.view.showing(|view, show| {
            let model = <VaultContents as faraday_present::Present>::present(state, view, show);
            model
                .0
                .0
                .iter()
                .filter_map(|b| match b {
                    Block::Buttons(b) => Some(b),
                    _ => None,
                })
                .flatten()
                .map(|b| {
                    (
                        b.label.as_str().to_owned(),
                        matches!(b.offered, Offered::Yes(_)),
                    )
                })
                .collect()
        })
    }

    /// What the export put in the Outbox, and what was said once it was answered.
    struct Out {
        name: String,
        bytes: Vec<u8>,
        secret: bool,
        said: usize,
    }

    /// Go, the session's bytes, the sealing job and the Outbox's answer.
    fn seal(h: &Held, state: &mut State) -> Out {
        let mut fx = sent(h, state, Msg::Press(Press::ExportGo));
        assert_eq!((fx.changes.len(), fx.jobs.len()), (1, 0));
        let Some(change) = fx.changes.pop() else {
            panic!("a draw")
        };
        let (any, reply) = faraday_app_test::changed(change);
        let AnyChange::Session(SessionChange::Draw(draw)) = any else {
            panic!("the change is a draw")
        };
        assert_eq!(draw.n, 16 + SEAL_RANDOM_LEN + 32);
        let drawn: Vec<u8> = (0..draw.n).map(|i| (i % 251) as u8).collect();
        let (msg, _) = reply(session_done(session::Done::Draw(Ok(Bytes::new(drawn)))));
        let mut fx = sent(h, state, msg);
        let Some(job) = fx.jobs.pop() else {
            panic!("the sealing job")
        };
        let (job_kind, made) = faraday_app_test::work(job);
        assert_eq!(job_kind, crate::EXPORT);
        let mut fx = sent(h, state, made);
        let mut written = puts(&mut fx);
        assert_eq!(written.len(), 1);
        let (name, bytes, secret, reply) = written.remove(0);
        let (msg, _) = reply(Done::Session(session::Done::PutOutbox(Ok(FileId::minted(
            5,
        )))));
        let said = sent(h, state, msg).notes.len();
        Out {
            name,
            bytes,
            secret,
            said,
        }
    }

    /// The check on a computer with plenty free: the passphrase typed and Check pressed, the job
    /// run, its answer given.
    fn check(h: &Held, state: &mut State, typed: &str) -> faraday_app_test::Seen<Msg, crate::Out> {
        check_with(h, state, typed, 8192)
    }

    /// [`check`] on a computer with `free` MiB free.
    fn check_with(
        h: &Held,
        state: &mut State,
        typed: &str,
        free: u32,
    ) -> faraday_app_test::Seen<Msg, crate::Out> {
        type_text(h, state, typed);
        let mut fx = sent(h, state, Msg::Press(Press::ExportGo));
        assert!(fx.jobs.is_empty(), "what is free is asked first");
        let Some(ask) = fx.asks.pop() else {
            panic!("the free memory asked")
        };
        let answered = faraday_app_test::answer(ask, faraday_port::ask::Answer::Memory(Some(free)));
        let mut fx = sent(h, state, answered);
        let Some(job) = fx.jobs.pop() else {
            panic!("the check's job")
        };
        let (job_kind, opened) = faraday_app_test::work(job);
        assert_eq!(job_kind, crate::EXPORT_CHECK);
        sent(h, state, opened)
    }

    /// The file opened under `pass` as a vault of its own: the store and the vault, or why not.
    fn reopened(file: &[u8], pass: &str) -> Option<(OpenVaults, VaultId)> {
        let stretched = StretchJob::open(file.to_vec(), SecretText::of(pass)).run(test_compute());
        if stretched.error().is_some() {
            return None;
        }
        let mut store = OpenVaults::default();
        store.adopt(stretched).ok().map(|(id, _)| (store, id))
    }

    /// The entries of a reopened vault: each one's title, username, password and notes.
    fn entries(store: &OpenVaults, id: VaultId) -> Vec<[String; 4]> {
        use faraday_keys::session::{Part, Reveal};
        store
            .records(id)
            .of(kind::ENTRY)
            .map(|(i, r)| {
                let lent =
                    |f: u8, part: Part| store.lend(id, i, f, Reveal::VaultLent(part)).to_owned();
                [
                    r.public_text(field::TITLE).unwrap_or("").to_owned(),
                    r.public_text(field::USERNAME).unwrap_or("").to_owned(),
                    lent(field::PASSWORD, Part::Password),
                    lent(field::NOTES, Part::EntryNotes),
                ]
            })
            .collect()
    }

    /// Invariant: Export for KeePass is offered on an entry only; Seal and export is offered only while the two passphrases agree, and a press with fewer than eight characters or with the two differing starts no draw and no job.
    /// Regression: a note or a key offered the export, or a short or mismatched passphrase sealed a file the person could not open again, or a short one waited for randomness before it was refused (main f36d75418).
    /// Owner: app
    #[test]
    fn the_export_goes_on_only_for_an_entry_and_two_agreeing_passphrases_of_eight_characters() {
        let h = held();
        // A note has no export.
        let mut state = open(&h);
        press(&h, &mut state, Press::Kind(3));
        press(&h, &mut state, Press::Item(at(&h, kind::NOTE, 0)));
        press(&h, &mut state, Press::ExportKdbx);
        assert!(state.export.prompt.is_none());
        // Seven characters, twice: refused with the line, nothing drawn.
        let mut state = prompt_with(&h, 0, ("seven77", "seven77"));
        let fx = sent(&h, &mut state, Msg::Press(Press::ExportGo));
        assert!(fx.changes.is_empty() && fx.jobs.is_empty());
        assert!(matches!(error(&state), Some(Why::Short)));
        // Two that differ: Go is not offered and a press does nothing.
        let mut state = prompt_with(&h, 0, (PASS, "keepass passphrasf"));
        assert!(buttons(&h, &state).contains(&("Seal and export".to_owned(), false)));
        let fx = sent(&h, &mut state, Msg::Press(Press::ExportGo));
        assert!(fx.changes.is_empty() && fx.jobs.is_empty() && error(&state).is_none());
        // Two that agree: Go is offered.
        let state = prompt_with(&h, 0, (PASS, PASS));
        assert!(buttons(&h, &state).contains(&("Seal and export".to_owned(), true)));
    }

    /// Invariant: the entry goes into one new KeePass file under the passphrase typed, put in the Outbox sealed and not as a secret let out, which opens under that passphrase and no other, to the entry.
    /// Regression: the export wrote a file the passphrase did not open, held more than the one entry, or was refused by the Outbox as a secret.
    /// Owner: app
    #[test]
    fn an_entry_is_sealed_into_a_keepass_file_that_opens_under_its_passphrase_alone() {
        let h = held();
        let mut state = prompt_with(&h, 0, (PASS, PASS));
        let out = seal(&h, &mut state);
        assert_eq!(out.name, "keepass-export.kdbx");
        assert!(!out.secret && out.said == 1);
        let Some((store, id)) = reopened(&out.bytes, PASS) else {
            panic!("the file opens under its passphrase")
        };
        assert!(reopened(&out.bytes, "another one").is_none());
        assert_eq!(
            entries(&store, id),
            [["Bank", "ann", "hunter2", ""].map(str::to_owned)]
        );
    }

    /// An implementation Faraday did not write: pykeepass, read through the vectors' `reread.py`;
    /// a missing python3 or pykeepass fails, never skips.
    #[expect(
        clippy::disallowed_methods,
        reason = "a test hands the file to pykeepass, which Faraday did not write, through a scratch directory"
    )]
    fn pykeepass_reads(file: &[u8]) -> String {
        let dir = std::env::temp_dir().join(format!("faraday-export-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("export.kdbx");
        std::fs::write(&path, file).unwrap();
        let script = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../tools/vectors/kdbx/reread.py");
        let out = std::process::Command::new("python3")
            .args(["-I", "-B"])
            .arg(script)
            .arg(&path)
            .arg(PASS)
            .output();
        let _ = std::fs::remove_dir_all(&dir);
        let Ok(out) = out else {
            panic!("python3 does not start: the cross-check needs it and pykeepass")
        };
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(out.status.success(), "pykeepass: {err}");
        String::from_utf8_lossy(&out.stdout).into_owned()
    }

    /// Invariant: the file the export puts in the Outbox is read by pykeepass, an implementation Faraday did not write, to the one entry, and the test fails, never skips, where python3 or pykeepass is missing.
    /// Regression: the export wrote a file only Faraday's own reader opened, and the cross-check skipped without a word where pykeepass was missing.
    /// Owner: app
    #[test]
    fn the_exported_file_is_read_by_pykeepass() {
        let h = held();
        let mut state = prompt_with(&h, 0, (PASS, PASS));
        let out = seal(&h, &mut state);
        let text = pykeepass_reads(&out.bytes);
        assert!(
            text.starts_with("/Bank\tann\thunter2\t\t0\t\nbin: no"),
            "{text}"
        );
    }

    /// Invariant: after the file is written the check opens it once more under the passphrase typed again: a wrong one says so and leaves the check up, the right one ends it saying so; any other refusal says what it is.
    /// Regression: the check passed for any passphrase, ended on a failure so the person could not try again, or kept its prompt after it opened; a refusal that is no wrong passphrase read as one (main 2862380b9).
    /// Owner: app
    #[test]
    fn the_check_opens_the_file_again_and_a_wrong_passphrase_may_be_tried_again() {
        let h = held();
        let mut state = prompt_with(&h, 0, (PASS, PASS));
        let _ = seal(&h, &mut state);
        assert!(state.export.holds_file() && !AtLock::holds(&state.export).typed);
        assert!(buttons(&h, &state).contains(&("Check".to_owned(), false)));
        let fx = check(&h, &mut state, "not the passphrase");
        assert!(fx.notes.is_empty());
        assert!(matches!(error(&state), Some(Why::Wrong)) && state.export.holds_file());
        assert!(!AtLock::holds(&state.export).typed);
        let fx = check(&h, &mut state, PASS);
        assert_eq!(fx.notes.len(), 1);
        assert!(state.export.prompt.is_none() && !state.export.holds_file());
        // A computer with too little free for the file's contents opens nothing and says so.
        let mut state = prompt_with(&h, 0, (PASS, PASS));
        let _ = seal(&h, &mut state);
        let _ = check_with(&h, &mut state, PASS, 100);
        assert!(matches!(
            error(&state),
            Some(Why::Failed(faraday_vault::file::Error::Memory(need))) if *need > 100
        ));
        // A file that is no KeePass file: its own refusal, not a wrong passphrase.
        let mut state = prompt_with(&h, 0, (PASS, PASS));
        let _ = seal(&h, &mut state);
        if let Some(crate::export::Step::Check(file)) =
            state.export.prompt.as_mut().map(|p| &mut p.step)
        {
            file[0] ^= 1;
        }
        let _ = check(&h, &mut state, PASS);
        assert!(matches!(error(&state), Some(Why::Failed(_))));
    }

    /// Invariant: the file written and the passphrase typed are wiped at Skip, at Cancel and at a lock: none is held afterwards. The page left keeps them until the lock.
    /// Regression: the written bytes or the typed passphrase stayed in the page's state after the check was skipped, the prompt cancelled or a lock.
    /// Owner: app
    #[test]
    fn the_written_file_and_the_passphrase_are_wiped_at_skip_cancel_and_lock() {
        let h = held();
        let held_nothing = |state: &State| {
            !state.export.holds_file()
                && state.export.prompt.is_none()
                && !AtLock::holds(&state.export).typed
        };
        // Cancel at the passphrase.
        let mut state = prompt_with(&h, 0, (PASS, PASS));
        assert!(AtLock::holds(&state.export).typed);
        press(&h, &mut state, Press::ExportCancel);
        assert!(held_nothing(&state) && !state.holds_a_secret());
        // Skip at the check.
        let mut state = prompt_with(&h, 0, (PASS, PASS));
        let _ = seal(&h, &mut state);
        assert!(state.export.holds_file());
        press(&h, &mut state, Press::ExportCancel);
        assert!(held_nothing(&state));
        // The page left at the check keeps the file and the prompt (A13); the lock wipes them.
        let mut state = prompt_with(&h, 0, (PASS, PASS));
        let _ = seal(&h, &mut state);
        press(&h, &mut state, Press::Back);
        assert!(state.export.holds_file() && state.export.prompt.is_some());
        state.at_lock();
        assert!(held_nothing(&state));
        // A lock at the check, with a passphrase half typed.
        let mut state = prompt_with(&h, 0, (PASS, PASS));
        let _ = seal(&h, &mut state);
        type_text(&h, &mut state, "half");
        assert!(AtLock::holds(&state.export).typed);
        state.at_lock();
        assert!(held_nothing(&state));
    }

    /// Invariant: a BIP-85 password goes out titled "Password" and without the line that names its path, and the file is called after nothing of the entry.
    /// Regression: the export carried the key and index of a BIP-85 password in its title or notes, or named the file after the entry.
    /// Owner: app
    #[test]
    fn a_bip_85_password_goes_out_without_its_key_and_index() {
        let title = "BIP-85 Password (base64) · 73c5da0a · index 0";
        assert_eq!(out_title(title, &faraday_strings::EN), "Password");
        assert_eq!(out_title("Bank", &faraday_strings::EN), "Bank");
        let entry = Record::new(kind::ENTRY)
            .with(field::TITLE, title.as_bytes())
            .with(field::PASSWORD, b"p4ssw0rd")
            .with(field::NOTES, b"m/83696968'/707764'/21'/0'\nkeep this");
        let h = held_with(Some(entry), None);
        let mut state = prompt_with(&h, 3, (PASS, PASS));
        let out = seal(&h, &mut state);
        assert_eq!(out.name, "keepass-export.kdbx");
        let Some((store, id)) = reopened(&out.bytes, PASS) else {
            panic!("the file opens")
        };
        assert_eq!(
            entries(&store, id),
            [["Password", "", "p4ssw0rd", "keep this"].map(str::to_owned)]
        );
    }

    /// Invariant: a file waiting in the Outbox under the export's name, in letters of either case, is never replaced: the export takes the next free number.
    /// Regression: a second export replaced the first, or a sealed vault waiting under the name (main 6c5190f9c).
    /// Owner: app
    #[test]
    fn an_export_goes_beside_a_same_named_file_never_over_it() {
        assert_eq!(
            free_among(&[], "keepass-export.kdbx").as_str(),
            "keepass-export.kdbx"
        );
        assert_eq!(
            free_among(&["KeePass-Export.kdbx"], "keepass-export.kdbx").as_str(),
            "keepass-export-2.kdbx"
        );
        assert_eq!(
            free_among(
                &["keepass-export.kdbx", "keepass-export-2.kdbx"],
                "keepass-export.kdbx"
            )
            .as_str(),
            "keepass-export-3.kdbx"
        );
        // The one sealed from the page, beside a vault waiting in the Outbox under the name.
        let view = TestView::device()
            .with_selftest_passed()
            .with_outbox_named("keepass-export.kdbx");
        let h = held_in(view, None, None);
        let mut state = prompt_with(&h, 0, (PASS, PASS));
        assert_eq!(seal(&h, &mut state).name, "keepass-export-2.kdbx");
    }

    /// Invariant: an answer that finds the page left, the session without randomness or a lock makes no job and puts nothing in the Outbox; after a lock no passphrase or file is left held, and after Back the prompt is kept, waiting for nothing.
    /// Regression: a draw answered after Back or a lock sealed a file nobody asked for, or put one in the Outbox; an export before the session's randomness had come gave no reason on its prompt (main 97ba0334a).
    /// Owner: app
    #[test]
    fn an_export_whose_page_was_left_or_locked_makes_and_puts_nothing() {
        let h = held();
        let draw_of = |fx: &mut faraday_app_test::Seen<Msg, crate::Out>| {
            let Some(change) = fx.changes.pop() else {
                panic!("a draw")
            };
            faraday_app_test::changed(change).1
        };
        // The page is left while the draw waits.
        let mut state = prompt_with(&h, 0, (PASS, PASS));
        let mut fx = sent(&h, &mut state, Msg::Press(Press::ExportGo));
        let reply = draw_of(&mut fx);
        press(&h, &mut state, Press::Back);
        let (msg, _) = reply(session_done(session::Done::Draw(Ok(Bytes::new(vec![
            7;
            16 + SEAL_RANDOM_LEN + 32
        ])))));
        let fx = sent(&h, &mut state, msg);
        assert!(fx.jobs.is_empty() && fx.changes.is_empty() && !state.export.busy());
        // The session gives none.
        let mut state = prompt_with(&h, 0, (PASS, PASS));
        let mut fx = sent(&h, &mut state, Msg::Press(Press::ExportGo));
        let reply = draw_of(&mut fx);
        let (msg, _) = reply(session_done(session::Done::Draw(Err(
            session::NoRandomness::System,
        ))));
        let fx = sent(&h, &mut state, msg);
        assert!(fx.jobs.is_empty() && fx.changes.is_empty() && !state.export.busy());
        assert!(matches!(error(&state), Some(Why::NoRandomness)));
        // A lock while the file is sealed.
        let mut state = prompt_with(&h, 0, (PASS, PASS));
        let mut fx = sent(&h, &mut state, Msg::Press(Press::ExportGo));
        let reply = draw_of(&mut fx);
        let (msg, _) = reply(session_done(session::Done::Draw(Ok(Bytes::new(vec![
            9;
            16 + SEAL_RANDOM_LEN + 32
        ])))));
        let mut fx = sent(&h, &mut state, msg);
        let Some(job) = fx.jobs.pop() else {
            panic!("the sealing job")
        };
        let (_, made) = faraday_app_test::work(job);
        state.at_lock();
        let fx = sent(&h, &mut state, made);
        assert!(fx.changes.is_empty() && fx.jobs.is_empty());
        assert!(state.export.prompt.is_none() && !AtLock::holds(&state.export).typed);
        // Back while the file is sealed: the job answers and nothing is put or said.
        let mut state = prompt_with(&h, 0, (PASS, PASS));
        let mut fx = sent(&h, &mut state, Msg::Press(Press::ExportGo));
        let reply = draw_of(&mut fx);
        let (msg, _) = reply(session_done(session::Done::Draw(Ok(Bytes::new(vec![
            5;
            16 + SEAL_RANDOM_LEN + 32
        ])))));
        let mut fx = sent(&h, &mut state, msg);
        let Some(job) = fx.jobs.pop() else {
            panic!("the sealing job")
        };
        let (_, made) = faraday_app_test::work(job);
        press(&h, &mut state, Press::Back);
        let fx = sent(&h, &mut state, made);
        assert!(fx.changes.is_empty() && fx.jobs.is_empty() && fx.notes.is_empty());
        assert!(state.export.prompt.is_some() && !state.export.busy());
    }

    /// Invariant: the export's passphrase is kept, with what was typed, when the person leaves its entry's page by any way that is no discard (another kind or item, Back from the item, the page left): nothing typed or pressed away from the entry's page reaches it, another entry's secrets are not held back by it, and back on the entry's page it takes the keys again. Export for KeePass on another entry replaces it; it goes when its vault is closed and at a lock.
    /// Regression: the passphrase was wiped when its entry's page was left, so the person coming back typed it twice again (A13); or, kept, it took the keys typed in the search box.
    /// Owner: app
    #[test]
    fn the_export_passphrase_is_kept_off_its_entry_until_a_lock() {
        let h = held();
        let cx = h.view.ctx();
        let entry = at(&h, kind::ENTRY, 0);
        let other = at(&h, kind::ENTRY, 1);
        type Leave<'a> = Box<dyn Fn(&mut State) + 'a>;
        let leaves: [(&str, Leave<'_>); 4] = [
            ("kind", Box::new(|s| press(&h, s, Press::Kind(0)))),
            ("item", Box::new(|s| press(&h, s, Press::Item(other)))),
            (
                "back from the item",
                Box::new(|s| press(&h, s, Press::ItemBack)),
            ),
            ("back", Box::new(|s| press(&h, s, Press::Back))),
        ];
        // What the two boxes hold together.
        let typed = |s: &State| {
            s.export.prompt.as_ref().map(|p| {
                [
                    faraday_pass_field::Which::First,
                    faraday_pass_field::Which::Again,
                ]
                .into_iter()
                .map(|w| p.pass.read(w, true, &cx.view).count())
                .sum::<usize>()
            })
        };
        for (how, leave) in leaves {
            let mut state = prompt_with(&h, 0, (PASS, PASS));
            leave(&mut state);
            assert!(state.export.prompt.is_some(), "{how}: kept");
            if how == "item" {
                // The other entry's page holds its secrets as any page does.
                assert!(state.secrets_allowed(other), "{how}");
            }
            // Typed on, in the search box, and the prompt's own presses: nothing reaches it.
            press(&h, &mut state, Press::Search);
            for key in [Key::Char('a'), Key::Enter] {
                let fx = sent(&h, &mut state, Msg::Key(key));
                assert!(fx.jobs.is_empty() && fx.changes.is_empty(), "{how}");
            }
            for p in [Press::ExportGo, Press::ExportCancel] {
                let fx = sent(&h, &mut state, Msg::Press(p));
                assert!(fx.changes.is_empty(), "{how}");
            }
            assert_eq!(typed(&state), Some(2 * PASS.len()), "{how}");
            // Back on the entry's page, the keys go to it again.
            if how == "back" {
                let _ = seen(VaultContents::update(&mut state, Msg::Show(h.id), &cx));
            }
            press(&h, &mut state, Press::SearchClear);
            press(&h, &mut state, Press::Kind(2));
            press(&h, &mut state, Press::Item(entry));
            let _ = sent(&h, &mut state, Msg::Key(Key::Char('x')));
            assert_eq!(
                typed(&state),
                Some(2 * PASS.len() + 1),
                "{how}: back on its entry"
            );
            state.at_lock();
            assert!(state.export.prompt.is_none(), "{how}: a lock wipes it");
            assert!(!AtLock::holds(&state.export).typed, "{how}");
        }
        // Export for KeePass on another entry replaces it.
        let mut state = prompt_with(&h, 0, (PASS, PASS));
        press(&h, &mut state, Press::Item(other));
        press(&h, &mut state, Press::ExportKdbx);
        assert!(
            state
                .export
                .prompt
                .as_ref()
                .is_some_and(|p| p.record == other)
        );
        assert_eq!(typed(&state), Some(0));
        // The vault closed: its entry's passphrase goes with it.
        let mut state = prompt_with(&h, 0, (PASS, PASS));
        let _ = seen(VaultContents::update(&mut state, Msg::Closed(h.id), &cx));
        assert!(state.export.prompt.is_none() && !AtLock::holds(&state.export).typed);
    }
}

mod seedqr {
    use faraday_bip::bip39::Mnemonic;
    use faraday_codec::qr::QrMatrix;
    use faraday_kernel::reveal::Answer;
    use faraday_organisms::RevealForm;
    use faraday_organisms::content::Block;

    use super::*;

    /// Whether the page draws Show SeedQR, offered to a press.
    fn seedqr_offered(h: &Held, state: &State) -> bool {
        h.view.showing(|view, show| {
            let model = <VaultContents as faraday_present::Present>::present(state, view, show);
            model.0.0.iter().any(|b| {
                matches!(b, Block::Reveal(m) if matches!(
                    m.form(),
                    RevealForm::Button { offered: faraday_organisms::Offered::Yes(Press::SeedQr), .. }
                ))
            })
        })
    }

    /// Presses Show SeedQR and answers its ask as the vault composite does once the device check
    /// clears. Whether an ask went out.
    fn show_seedqr(h: &Held, state: &mut State) -> bool {
        let cx = h.view.ctx();
        let fx = seen(VaultContents::update(state, Msg::Press(Press::SeedQr), &cx));
        let mut asked = false;
        for out in fx.outs {
            if let Out::RevealPart(gate) = out {
                asked = true;
                let _ = seen(VaultContents::update(
                    state,
                    Msg::Answered(Answer::cleared(gate)),
                    &cx,
                ));
            }
        }
        asked
    }

    fn same(a: &QrMatrix, b: &QrMatrix) -> bool {
        a.size() == b.size()
            && (0..a.size()).all(|y| (0..a.size()).all(|x| a.module(x, y) == b.module(x, y)))
    }

    /// Invariant: Show SeedQR on a key record, once the device check clears, holds that record's own standard SeedQR (its words' indices as digits, numeric mode), not a CompactSeedQR or another record's code.
    /// Regression: the code was made as a CompactSeedQR, from another record, or not at all, while the reveal opened over an empty row.
    /// Owner: app
    #[test]
    fn show_seedqr_holds_the_records_own_standard_seedqr() {
        let h = held();
        let mut state = open(&h);
        press(&h, &mut state, Press::Kind(0));
        let key = at(&h, kind::KEY, 0);
        press(&h, &mut state, Press::Item(key));
        assert!(
            seedqr_offered(&h, &state),
            "a 12-word English key offers Show SeedQR"
        );
        assert!(
            state.secrets.seedqr(h.id, key).is_none(),
            "nothing before the press"
        );
        assert!(
            show_seedqr(&h, &mut state),
            "Show SeedQR asks the device check"
        );
        let Ok(words) = faraday_keys::words::parse(test_compute(), Language::English, WORDS) else {
            panic!("the fixture's words parse")
        };
        let Ok(standard) = faraday_codec::seedqr::encode_seedqr(test_compute(), &words) else {
            panic!("the fixture's SeedQR")
        };
        let Ok(compact) = faraday_codec::seedqr::encode_compact(test_compute(), &words) else {
            panic!("the fixture's CompactSeedQR")
        };
        let Some(held_code) = state.secrets.seedqr(h.id, key) else {
            panic!("the answer made no code")
        };
        assert!(same(held_code, &standard), "the record's standard SeedQR");
        assert!(!same(held_code, &compact), "not its CompactSeedQR");
    }

    /// A key record of `m`'s words.
    fn key_of(m: &Mnemonic) -> Record {
        Record::new(kind::KEY).with(field::KEY, &words_payload(m))
    }

    /// Invariant: a key record whose words have no standard SeedQR (18 words, or a word list other than English) draws no Show SeedQR, and a press for it makes no code and asks nothing.
    /// Regression: an 18-word or a Spanish key was offered Show SeedQR and drew a code no SeedQR reader takes.
    /// Owner: app
    #[test]
    fn a_key_without_a_standard_seedqr_offers_none() {
        let Ok(eighteen) = faraday_keys::words::from_entropy(Language::English, &[3; 24]) else {
            panic!("18 English words")
        };
        let Ok(spanish) = faraday_keys::words::from_entropy(Language::Spanish, &[3; 16]) else {
            panic!("12 Spanish words")
        };
        for (m, what) in [(eighteen, "18 words"), (spanish, "Spanish words")] {
            let h = held_with(Some(key_of(&m)), None);
            let mut state = open(&h);
            press(&h, &mut state, Press::Kind(0));
            // The fixture's own key comes first; the record added is the second key.
            let key = at(&h, kind::KEY, 1);
            press(&h, &mut state, Press::Item(key));
            assert_eq!(state.place.item, Some(key), "{what}: its page is up");
            assert!(!seedqr_offered(&h, &state), "{what}: no Show SeedQR drawn");
            assert!(!show_seedqr(&h, &mut state), "{what}: a press asks nothing");
            assert!(state.secrets.code.is_none(), "{what}: no code made");
            // The fixture's 12 English words still offer it.
            let first = at(&h, kind::KEY, 0);
            press(&h, &mut state, Press::Item(first));
            assert!(
                seedqr_offered(&h, &state),
                "{what}: the English key offers it"
            );
        }
    }
}

/// The words of each note `fx` gave.
fn notes_said(fx: &faraday_app_test::Seen<Msg, Out>) -> Vec<String> {
    faraday_app_test::with_show(|show| {
        fx.notes
            .iter()
            .map(|n| match n.words(show) {
                faraday_kernel::Line::Fixed(t) => t.to_owned(),
                faraday_kernel::Line::Filled(t) => t.as_str().to_owned(),
            })
            .collect()
    })
}

/// A vault holding the silent payments record of test seed `points`'s keys under test seed
/// `named`'s fingerprint, on a device with test seed 0 loaded (`held`: and waiting for its
/// backup), its Save to a stick pressed on the record's page.
fn silent_save(
    named: usize,
    points: usize,
    held: bool,
) -> (State, faraday_app_test::Seen<Msg, Out>) {
    use faraday_bip::keys::Network;
    use faraday_keys::Keys;
    let seeds = faraday_testkit::test_seeds();
    let mut keys = Keys::on(Network::Mainnet, true);
    for s in &seeds[..2] {
        assert!(
            keys.add_words(test_compute(), s.words, s.name, None)
                .is_ok()
        );
    }
    let r = keys
        .silent_receiver(test_compute(), points, 0)
        .expect("a receiver");
    let record = faraday_bip::silent_wallet::SilentWallet {
        network: Network::Mainnet,
        fingerprint: keys.info(named).expect("a key").fingerprint,
        account: 0,
        scan: r.scan_public_key(),
        spend: r.spend_public_key(),
        labels: 0,
    };
    let wallet = Record::new(kind::WALLET)
        .with(field::WALLET, record.to_text().as_bytes())
        .with(field::WALLET_NAME, b"Silent");
    let mut view = TestView::device().with_selftest_passed().with_key(seeds[0]);
    if held {
        view = view.with_held_key();
    }
    let h = held_in(view, Some(wallet), None);
    let mut state = open(&h);
    press(&h, &mut state, Press::Kind(1));
    let last = at(&h, kind::WALLET, 1);
    press(&h, &mut state, Press::Item(last));
    let fx = sent(&h, &mut state, Msg::Press(Press::SaveToStick));
    (state, fx)
}

/// Invariant: Save to a stick writes no file of a silent payments record whose key waits for its backup, or that the loaded key of its fingerprint contradicts, and says why; a record the loaded key gives goes out as any wallet does.
/// Regression: A vault's wallet item let a silent payments record out whose key was not yet backed up, or whose points were not its key's, so a payment could go to a key with no backup or to another key (main 97d73414f, 9f01d737c).
/// Owner: app
#[test]
fn a_silent_record_held_or_contradicted_is_not_saved_to_a_stick() {
    let (state, fx) = silent_save(0, 0, true);
    assert!(state.stick.save.is_none(), "a held key's record went out");
    assert_eq!(notes_said(&fx), [faraday_strings::EN.message_waits_backup]);
    let (state, fx) = silent_save(0, 1, false);
    assert!(state.stick.save.is_none(), "a contradicted record went out");
    assert_eq!(notes_said(&fx).len(), 1);
    let (state, fx) = silent_save(0, 0, false);
    assert!(state.stick.save.is_some() && fx.notes.is_empty());
}

/// Invariant: A GPG key's row in an open vault says the day the key ends, in the person's zone, or that it does not expire.
/// Regression: The row read "GPG key" alone, so a key about to end looked like any other until its page was opened.
/// Owner: app
#[test]
fn a_gpg_keys_row_says_when_it_ends() {
    use faraday_keys::vault::gpg_field;
    let key = |expiry: u32| {
        // 2023-11-14, 22:13 UTC.
        let made = 1_700_000_000_u32.to_le_bytes();
        Record::new(kind::GPG)
            .with(gpg_field::PRIMARY, &[0x51; 32])
            .with(gpg_field::CREATED, &made)
            .with(gpg_field::SUBKEY, &[0x52; 32])
            .with(gpg_field::SUBKEY_CREATED, &made)
            .with(gpg_field::USER_ID, b"Ann <ann@example.org>")
            .with(gpg_field::EXPIRY, &expiry.to_le_bytes())
    };
    let rows = |expiry: u32| {
        let h = held_with(Some(key(expiry)), None);
        let mut state = open(&h);
        press(&h, &mut state, Press::Kind(4));
        page_text(&h, &state)
    };
    // Ten days on.
    let ends = rows(864_000);
    assert!(ends.contains("2023-11-24"), "{ends}");
    let never = rows(0);
    assert!(
        never.contains(faraday_strings::EN.vault_ed25519_does),
        "{never}"
    );
}
