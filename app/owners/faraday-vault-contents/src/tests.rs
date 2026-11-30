//! Inside a vault: secrets on show only on the selected record's own page and wiped when hidden,
//! left or locked; what the search matches; what the lock empties.

use std::sync::OnceLock;

use faraday_app_test::{TestView, seen, test_compute};
use faraday_bip::bip39::Language;
use faraday_crypto::Zeroizing;
use faraday_kernel::{AtLock, Edits, Feature, Notice, vaults};
use faraday_keys::job::StretchJob;
use faraday_keys::vault::{OpenVaults, SEAL_RANDOM_LEN, VaultId};
use faraday_organisms::content::Block;
use faraday_port::event::Key;
use faraday_text::Text;
use faraday_text::secret::SecretText;
use faraday_vault::records::{field, kind, words_payload};
use faraday_vault::{Cost, Record};

use crate::msg::Secret;
use crate::{Msg, Press, State, VaultContents};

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
}

fn held() -> Held {
    let mut store = OpenVaults::default();
    let stretched = StretchJob::open(file().clone(), SecretText::of("abc")).run(test_compute());
    let Ok((id, _)) = store.adopt(stretched) else {
        panic!("the vault file opens")
    };
    let mnemonic = faraday_keys::words::parse(test_compute(), Language::English, WORDS).ok();
    let mut put = |r: Record| store.insert(id, r);
    put(Record::new(kind::ENTRY)
        .with(field::TITLE, b"Bank")
        .with(field::USERNAME, b"ann")
        .with(field::PASSWORD, b"hunter2"));
    put(Record::new(kind::ENTRY)
        .with(field::TITLE, b"Mail")
        .with(field::PASSWORD, b"swordfish"));
    put(Record::new(kind::NOTE).with(field::NOTE, b"first line\nsecond"));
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
    press(&h, &mut state, Press::Eye(Secret::Password));
    assert!(!state.holds_a_secret() && !secret_drawn(&h, &state));
    press(&h, &mut state, Press::Item(bank));
    assert!(!secret_drawn(&h, &state));
    press(&h, &mut state, Press::Eye(Secret::Password));
    assert!(state.holds_a_secret() && secret_drawn(&h, &state));
    let shown = state.secrets.text(h.id, bank, Secret::Password);
    assert_eq!(shown.map(SecretText::as_str), Some("hunter2"));
    // Another record's page: the first record's secret is wiped.
    press(&h, &mut state, Press::Item(mail));
    assert!(!state.holds_a_secret() && !secret_drawn(&h, &state));
    press(&h, &mut state, Press::Eye(Secret::Password));
    assert!(state.holds_a_secret());
    // Something put over the item takes every secret off and none comes while it is up.
    state.set_aside(true);
    assert!(!state.holds_a_secret() && !secret_drawn(&h, &state));
    press(&h, &mut state, Press::Eye(Secret::Password));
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
        press(&h, state, Press::Eye(which));
    };
    press(&h, &mut state, Press::Kind(2));
    show(&mut state, bank, Secret::Password);
    assert!(state.holds().typed);
    press(&h, &mut state, Press::Eye(Secret::Password));
    assert!(!state.holds_a_secret() && !state.holds().typed);
    // The eye of a secret the record does not have shows nothing.
    press(&h, &mut state, Press::Eye(Secret::Totp));
    press(&h, &mut state, Press::Eye(Secret::Words));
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
    assert_eq!(
        state
            .secrets
            .text(h.id, note, Secret::Note)
            .map(SecretText::as_str),
        Some("first line\nsecond")
    );
    assert!(state.holds().typed);
    state.at_lock();
    assert!(!state.holds_a_secret() && !state.holds().typed);
    assert!(!state.is_up() && state.current().is_none());
}

/// Invariant: a note's text, a secret, is never drawn in a list row, and a key's words are shown only behind their eye.
/// Regression: a note's first line was drawn as its list title, a secret put on screen with no eye.
/// Owner: app
#[test]
fn a_list_row_holds_no_secret() {
    let h = held();
    let mut state = open(&h);
    press(&h, &mut state, Press::Kind(3));
    let heading = h.view.showing(|view, show| {
        let model = <VaultContents as faraday_present::Present>::present(&state, view, show);
        model
            .0
            .0
            .iter()
            .filter_map(|b| match b {
                Block::Rows(rows) => Some(
                    rows.iter()
                        .map(|r| format!("{} {}", r.headline.as_str(), r.supporting.as_str()))
                        .collect::<Vec<_>>()
                        .join("|"),
                ),
                _ => None,
            })
            .collect::<Vec<_>>()
            .join("|")
    });
    assert!(!heading.contains("first line"));
    // The key's words, on its page.
    press(&h, &mut state, Press::Kind(0));
    let key = at(&h, kind::KEY, 0);
    press(&h, &mut state, Press::Item(key));
    press(&h, &mut state, Press::Eye(Secret::Words));
    assert_eq!(
        state
            .secrets
            .text(h.id, key, Secret::Words)
            .map(SecretText::as_str),
        Some(WORDS)
    );
}

/// Invariant: search matches the public title, live and without regard to case, in Wallets, Entries and GPG keys alone, and typing is taken only once the box is pressed.
/// Regression: a query narrowed Notes or Bitcoin keys, matched case-sensitively or took typing with no box pressed.
/// Owner: app
#[test]
fn search_matches_public_titles_in_three_kinds() {
    let h = held();
    let store = h.view.ctx().view.vaults.open();
    assert_eq!(crate::kinds::items(store, h.id, 2, "").len(), 2);
    assert_eq!(crate::kinds::items(store, h.id, 2, "BANK").len(), 1);
    assert_eq!(crate::kinds::items(store, h.id, 2, "zzz").len(), 0);
    assert_eq!(crate::kinds::items(store, h.id, 1, "sav").len(), 1);
    // Notes and keys are not searched: the query leaves them all.
    assert_eq!(crate::kinds::items(store, h.id, 3, "zzz").len(), 1);
    assert_eq!(crate::kinds::items(store, h.id, 0, "zzz").len(), 1);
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
    assert!(state.is_up());
}
