//! What was typed over an open vault when a lock that began stops: the lock may have written the
//! nonce history into the vault, which moves its records, and may have closed another vault.

use faraday_app_test::{TestView, seen};
use faraday_kernel::vaults::{Change, Close, NonceEntry, NoteNonces};
use faraday_kernel::{Feature, Notice, Top};
use faraday_keys::vault::VaultId;
use faraday_organisms::content::Block;
use faraday_port::ask::Answer;
use faraday_port::event::Key;
use faraday_strings::EN;
use faraday_testkit::test_seeds;
use faraday_text::Text;
use faraday_vault::Record;
use faraday_vault::records::{field, kind, words_payload};
use faraday_vault_contents::{Msg as C, Press as P};

use super::{contents, drive, opened_of, read_keys, start, typed};
use crate::{Model, Msg, State, Vaults};

const TX: [u8; 32] = [9; 32];
const ABANDON: &str =
    "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";

fn entry(msg: u8) -> NonceEntry {
    NonceEntry {
        key: [1; 32],
        r: [2; 32],
        msg: [msg; 32],
    }
}

fn key_of(words: &str) -> Record {
    let words = faraday_keys::words::parse(
        faraday_app_test::test_compute(),
        faraday_bip::bip39::Language::English,
        words,
    );
    let Ok(words) = words else {
        panic!("the words parse")
    };
    Record::new(kind::KEY).with(field::KEY, &words_payload(&words))
}

fn given(state: &mut State, change: Change, cx: &faraday_kernel::Ctx<'_>) {
    let id = faraday_kernel::ChangeId {
        generation: 0,
        n: 1,
    };
    let _ = seen(Vaults::update(
        state,
        Msg::Given(id, faraday_kernel::AnyChange::Vaults(change)),
        cx,
    ));
}

/// The vault open and shown, holding the nonce record of a transaction and `after` it the
/// records given, with a new entry of that transaction waiting: the next seal puts the record
/// last, and those after it move up.
fn with_a_nonce_waiting(
    cx: &faraday_kernel::Ctx<'_>,
    view: &TestView,
    after: Vec<Record>,
) -> (State, VaultId) {
    let mut state = start(view);
    drive(
        &mut state,
        Msg::Opened(Box::new(opened_of("a.kdbx", 7, 1))),
        cx,
    );
    let id = state.open.each()[0].id;
    let nonces = faraday_vault_seal::nonces::record_of(&TX, &[entry(3)]);
    for r in std::iter::once(nonces).chain(after) {
        state.open.store.insert(id, r).expect("room");
    }
    crate::history::opened(&mut state, true, id);
    given(
        &mut state,
        Change::NoteNonces(NoteNonces {
            tx: TX,
            entries: vec![entry(6)],
        }),
        cx,
    );
    drive(&mut state, Msg::Contents(C::Refresh), cx);
    (state, id)
}

/// A lock of every vault the person asked for, stopped for want of randomness: the vaults are
/// open and may be changed again.
fn lock_stops(state: &mut State, id: VaultId, cx: &faraday_kernel::Ctx<'_>) {
    let version = state.open.store.version(id);
    given(
        state,
        Change::Close(Close {
            seal: true,
            idle: false,
        }),
        cx,
    );
    let _ = seen(Vaults::notice(state, &Notice::LockStopped, cx));
    assert!(!state.seal.sealing() && !state.open.store.is_locked(id));
    assert_ne!(state.open.store.version(id), version, "the lock wrote");
}

/// The open vaults' keys read, as the runtime runs that job: `drive` runs none, so the read an
/// unlock began is started again.
fn keys_read(state: &mut State, cx: &faraday_kernel::Ctx<'_>) {
    state.open.keys_stopped();
    let _ = read_keys(state, cx);
}

fn place(state: &State, id: VaultId, title: &str) -> usize {
    let mut entries = state.open.store.records(id).of(kind::ENTRY);
    entries
        .find(|(_, r)| r.public_text(field::TITLE) == Some(title))
        .expect("the entry")
        .0
}

/// The headings of the contents page.
fn headings(state: &State, view: &TestView) -> Vec<String> {
    view.showing(|v, s| {
        let Model::Contents(page) = <Vaults as faraday_present::Present>::present(state, v, s)
        else {
            return Vec::new();
        };
        page.0
            .0
            .iter()
            .filter_map(|b| match b {
                Block::Heading(t) => Some(t.as_str().to_owned()),
                _ => None,
            })
            .collect()
    })
}

/// Invariant: an entry's form up while a lock stops, after the lock's own nonce write moved the records, saves nothing over the record now in the entry's place nor as a new one, and says that nothing was saved, whatever stands there; a new entry's form saves its entry.
/// Regression: Save wrote the entry typed over its neighbour, whose password was lost, and said it was saved; or, past the last record, added it a second time.
/// Owner: app
#[test]
fn a_form_up_at_a_stopped_lock_is_never_saved_over_another_entry() {
    let settings = with_history();
    let view = TestView::device().with_selftest_passed();
    let mut cx = view.ctx();
    cx.view.settings = &settings;
    let of = |title: &[u8], password: &[u8]| {
        Record::new(kind::ENTRY)
            .with(field::TITLE, title)
            .with(field::PASSWORD, password)
    };
    // Mail's place is Bank's after the lock's write; Bank's is the nonce record's.
    for edited in [Some("Mail"), Some("Bank"), None] {
        let after = vec![of(b"Mail", b"swordfish"), of(b"Bank", b"hunter2")];
        let (mut state, id) = with_a_nonce_waiting(&cx, &view, after);
        let before = state.open.store.records(id).len();
        drive(&mut state, contents(P::Kind(2)), &cx);
        match edited {
            Some(title) => {
                let at = place(&state, id, title);
                drive(&mut state, contents(P::Item(at)), &cx);
                drive(&mut state, contents(P::Edit), &cx);
            }
            None => drive(&mut state, contents(P::Add), &cx),
        }
        typed(&mut state, "New", &cx);
        lock_stops(&mut state, id, &cx);
        drive(&mut state, contents(P::FormSave), &cx);
        let store = &state.open.store;
        assert_eq!(
            store.records(id).len(),
            before + usize::from(edited.is_none()),
            "{edited:?}"
        );
        for (title, password) in [("Mail", "swordfish"), ("Bank", "hunter2")] {
            let r = store.records(id).get(place(&state, id, title));
            assert!(r.is_some_and(|r| r.has(field::PASSWORD)), "{edited:?}");
            let held = store.reveal(
                cx.compute,
                id,
                place(&state, id, title),
                field::PASSWORD,
                faraday_keys::session::Reveal::VaultEntry(faraday_keys::session::Part::Password),
            );
            assert_eq!(&*held, password, "{edited:?}");
        }
        assert_eq!(
            headings(&state, &view)
                .iter()
                .any(|t| t == EN.vault_save_changed),
            edited.is_some(),
            "{edited:?}: {:?}",
            headings(&state, &view)
        );
    }
}

/// The jobs and the notes `msg` left, with what it sent the composite itself.
fn asked(state: &mut State, msg: Msg, cx: &faraday_kernel::Ctx<'_>) -> (Vec<Msg>, usize) {
    let mut queue = std::collections::VecDeque::from([msg]);
    let (mut answers, mut notes) = (Vec::new(), 0);
    while let Some(m) = queue.pop_front() {
        let fx = seen(Vaults::update(state, m, cx));
        queue.extend(fx.thens);
        notes += fx.notes.len();
        answers.extend(fx.jobs.into_iter().map(|j| faraday_app_test::work(j).1));
    }
    (answers, notes)
}

/// Invariant: a passphrase typed for a vault key's load, up while a lock stops after its own nonce write moved the records, loads that key or none: on the key's own page it loads the key, and on a wallet's sheet of seeds nothing is loaded, that is said and the sheet goes with what was typed.
/// Regression: the passphrase was typed for a place in the vault, so the next key was loaded with it.
/// Owner: app
#[test]
fn a_load_passphrase_up_at_a_stopped_lock_never_loads_another_key() {
    use faraday_kernel::session::{AddLoaded, Change as SessionChange};
    let settings = with_history();
    let view = TestView::device()
        .with_loaded_wallet(faraday_testkit::kits()[0].clone())
        .with_selftest_passed();
    let mut cx = view.ctx();
    cx.view.settings = &settings;
    let (mut state, id) = with_a_nonce_waiting(
        &cx,
        &view,
        test_seeds()[1..3].iter().map(|s| key_of(s.words)).collect(),
    );
    let first = state.open.store.records(id).of(kind::KEY).next();
    let first = first.expect("a key").0;
    drive(&mut state, contents(P::Kind(0)), &cx);
    drive(&mut state, contents(P::Item(first)), &cx);
    drive(&mut state, contents(P::LoadWithPassphrase), &cx);
    typed(&mut state, "hunter2", &cx);
    lock_stops(&mut state, id, &cx);
    let (mut answers, _) = asked(&mut state, contents(P::PassLoad), &cx);
    let worked = answers.pop().expect("the key is loaded");
    let mut fx = seen(Vaults::update(&mut state, worked, &cx));
    let (any, _) = faraday_app_test::changed(fx.changes.pop().expect("the key goes in"));
    let faraday_kernel::AnyChange::Session(SessionChange::AddLoaded(AddLoaded(keys))) = any else {
        panic!("AddLoaded")
    };
    let mut own = faraday_keys::Keys::on(faraday_bip::keys::Network::Mainnet, true);
    let fp = own
        .add_words_with(cx.compute, test_seeds()[1].words, "hunter2", "", None)
        .expect("a key");
    assert_eq!(keys.fingerprints(), [fp]);

    let (mut state, id) = with_a_nonce_waiting(
        &cx,
        &view,
        test_seeds()[1..3].iter().map(|s| key_of(s.words)).collect(),
    );
    keys_read(&mut state, &cx);
    let wallet = cx.view.session.wallets()[0].id;
    drive(&mut state, Msg::Contents(C::PassSeeds(wallet)), &cx);
    drive(&mut state, contents(P::SeedPick(0)), &cx);
    typed(&mut state, "hunter2", &cx);
    assert!(state.contents.holds_a_secret());
    lock_stops(&mut state, id, &cx);
    let (answers, notes) = asked(&mut state, contents(P::PassLoad), &cx);
    assert_eq!((answers.len(), notes), (0, 1));
    assert!(!state.contents.seeds_asked() && !state.contents.holds_a_secret());
}

/// Invariant: the sheet of seeds that a vault closed by a stopped lock takes with it takes the passphrase typed on it too, for whichever vault's seed: nothing typed is held, and a key typed over the next sheet, before a seed is picked, goes nowhere.
/// Regression: the passphrase typed for a seed of the vault still open stayed, on no page, and took the keys typed over the next sheet; Enter tried the seed picked before with them.
/// Owner: app
#[test]
fn a_seeds_passphrase_goes_with_the_sheet_a_closed_vault_takes() {
    let view = TestView::device()
        .with_loaded_wallet(faraday_testkit::kits()[0].clone())
        .with_selftest_passed();
    let cx = view.ctx();
    let mut state = start(&view);
    let of_b = [test_seeds()[1].words, test_seeds()[2].words];
    for (name, file, seeds) in [("a.kdbx", 1, &[ABANDON][..]), ("b.kdbx", 2, &of_b)] {
        let opened = Box::new(opened_of(name, 6 + file, file.into()));
        drive(&mut state, Msg::Opened(opened), &cx);
        let id = state.open.each().last().expect("open").id;
        for seed in seeds {
            state.open.store.insert(id, key_of(seed)).expect("room");
        }
    }
    keys_read(&mut state, &cx);
    let wallet = cx.view.session.wallets()[0].id;
    drive(&mut state, Msg::Contents(C::PassSeeds(wallet)), &cx);
    // The first of the vault still open.
    drive(&mut state, contents(P::SeedPick(1)), &cx);
    typed(&mut state, "hunter2", &cx);
    assert!(state.contents.holds_a_secret());
    // The lock closed the first vault, then stopped.
    let a = state.open.each()[0].id;
    state.open.store.close(a);
    let _ = state.open.sync();
    let _ = seen(Vaults::notice(&mut state, &Notice::LockStopped, &cx));
    assert!(!state.contents.seeds_asked() && !state.contents.holds_a_secret());
    keys_read(&mut state, &cx);
    drive(&mut state, Msg::Contents(C::PassSeeds(wallet)), &cx);
    assert!(state.contents.seeds_asked());
    typed(&mut state, "x", &cx);
    assert!(!state.contents.holds_a_secret());
    let enter = Msg::Contents(C::Key(Key::Enter));
    assert_eq!(asked(&mut state, enter, &cx).0.len(), 0);
}

/// What a message came to once the composite's own messages ran, a device check cleared and the
/// memory free told: the jobs' answers, the changes asked of the owners, and the notes' count.
#[derive(Default)]
struct Came {
    answers: Vec<Msg>,
    changes: Vec<faraday_kernel::AnyChange>,
    notes: usize,
}

fn run(state: &mut State, msg: Msg, cx: &faraday_kernel::Ctx<'_>) -> Came {
    let mut queue = std::collections::VecDeque::from([msg]);
    let mut came = Came::default();
    while let Some(m) = queue.pop_front() {
        let fx = seen(Vaults::update(state, m, cx));
        queue.extend(fx.thens);
        queue.extend(fx.outs.into_iter().filter_map(|o| match o {
            Top::Reveal(gate) => Some(Msg::Cleared(gate)),
            _ => None,
        }));
        let free = |ask| faraday_app_test::answer(ask, Answer::Memory(Some(16 * 1024)));
        queue.extend(fx.asks.into_iter().map(free));
        came.notes += fx.notes.len();
        came.answers
            .extend(fx.jobs.into_iter().map(|j| faraday_app_test::work(j).1));
        let changes = fx.changes.into_iter();
        came.changes
            .extend(changes.map(|c| faraday_app_test::changed(c).0));
    }
    came
}

fn with_history() -> faraday_kernel::settings::Settings {
    faraday_kernel::settings::Settings {
        nonce_history: true,
        ..Default::default()
    }
}

fn entry_of(title: &str) -> Record {
    Record::new(kind::ENTRY)
        .with(field::TITLE, title.as_bytes())
        .with(field::TOTP, b"JBSWY3DPEHPK3PXP")
}

/// Invariant: the Load sheet, and the sheet of seeds with none picked yet, up while a lock stops after its own nonce write moved the records, load nothing and ask for no passphrase: that is said, and the sheet goes.
/// Regression: the sheet named its keys by their places when it opened, so Load loaded the neighbour of the key ticked.
/// Owner: app
#[test]
fn a_sheet_of_keys_up_at_a_stopped_lock_loads_none_of_them() {
    let settings = with_history();
    let view = TestView::device()
        .with_loaded_wallet(faraday_testkit::kits()[0].clone())
        .with_selftest_passed();
    let mut cx = view.ctx();
    cx.view.settings = &settings;
    let wallet = cx.view.session.wallets()[0].id;
    for seeds in [false, true] {
        let after = test_seeds()[1..3].iter().map(|s| key_of(s.words)).collect();
        let (mut state, id) = with_a_nonce_waiting(&cx, &view, after);
        keys_read(&mut state, &cx);
        let press = if seeds {
            drive(&mut state, Msg::Contents(C::PassSeeds(wallet)), &cx);
            P::SeedPick(0)
        } else {
            // Every key is ticked; the second is unticked.
            drive(&mut state, Msg::Contents(C::OfferHere(id)), &cx);
            let second = state.open.store.records(id).of(kind::KEY).nth(1);
            let second = second.expect("a key").0;
            drive(&mut state, contents(P::LoadTick(second)), &cx);
            P::LoadTicked
        };
        assert!(state.contents.seeds_asked());
        lock_stops(&mut state, id, &cx);
        let came = run(&mut state, contents(press), &cx);
        assert_eq!((came.answers.len(), came.notes), (0, 1), "seeds: {seeds}");
        assert!(!state.contents.seeds_asked(), "seeds: {seeds}");
        typed(&mut state, "x", &cx);
        assert!(!state.contents.holds_a_secret(), "seeds: {seeds}");
    }
}

/// Invariant: an entry's page up while a lock stops after its own nonce write moved the records is left for the list, so a hold on Delete there takes no entry out.
/// Regression: the page named its entry by place, so after the stop it stood on the next entry, and Delete took that one out.
/// Owner: app
#[test]
fn an_entrys_page_at_a_stopped_lock_deletes_no_other_entry() {
    let settings = with_history();
    let view = TestView::device().with_selftest_passed();
    let mut cx = view.ctx();
    cx.view.settings = &settings;
    let after = vec![entry_of("Mail"), entry_of("Bank")];
    let (mut state, id) = with_a_nonce_waiting(&cx, &view, after);
    drive(&mut state, contents(P::Kind(2)), &cx);
    let mail = place(&state, id, "Mail");
    drive(&mut state, contents(P::Item(mail)), &cx);
    let before = state.open.store.records(id).len();
    lock_stops(&mut state, id, &cx);
    drive(&mut state, contents(P::HoldDelete), &cx);
    assert_eq!(state.open.store.records(id).len(), before);
}

/// Invariant: a row of the codes screen pressed right after a lock stopped, its own nonce write having moved the records, opens the entry the row names.
/// Regression: the rows named their entries by the places before the lock until the next second, so a press opened the next entry's page.
/// Owner: app
#[test]
fn a_codes_row_pressed_after_a_stopped_lock_opens_its_own_entry() {
    let settings = with_history();
    let view = TestView::device()
        .with_selftest_passed()
        .with_checked_clock(1_790_000_000);
    let mut cx = view.ctx();
    cx.view.settings = &settings;
    let after = vec![entry_of("Mail"), entry_of("Bank")];
    let (mut state, id) = with_a_nonce_waiting(&cx, &view, after);
    let _ = run(&mut state, Msg::Codes, &cx);
    assert!(state.totp.holds_a_code());
    lock_stops(&mut state, id, &cx);
    let row = Msg::Totp(faraday_totp::Msg::Press(faraday_totp::Press::Row(0)));
    drive(&mut state, row, &cx);
    drive(&mut state, contents(P::HoldDelete), &cx);
    let left = state.open.store.records(id);
    let titles: Vec<_> = left
        .of(kind::ENTRY)
        .filter_map(|(_, r)| r.public_text(field::TITLE))
        .collect();
    assert_eq!(titles, ["Bank"], "Mail's own page was opened");
}

/// Invariant: a GPG key's page up while a lock stops after its own nonce write moved the records stays on its key, wherever that is now, and marks it alone revoked; a press sent before the stop and made after it changes no key; a key no longer in the vault takes its page with it, which is said.
/// Regression: the page named its key by place, so after the stop the hold marked the next key revoked, which then signs and renews nothing.
/// Owner: app
#[test]
fn a_gpg_keys_page_at_a_stopped_lock_changes_no_other_key() {
    use faraday_crypto::Zeroizing;
    use faraday_keys::vault::gpg_field;
    const MADE: u32 = 1_700_000_000;
    let settings = with_history();
    let view = TestView::device()
        .with_selftest_passed()
        .with_checked_clock(u64::from(MADE) + 100);
    let mut cx = view.ctx();
    cx.view.settings = &settings;
    let key = |seed: u8, name: &str| {
        let seeds = [seed, seed + 1].map(|s| Zeroizing::new([s; 32]));
        let user = Text::of(name);
        faraday_keys::gpg::create(&seeds[0], &seeds[1], MADE, user, 0)
    };
    let revoked = |state: &State, id: VaultId| -> Vec<bool> {
        let keys = state.open.store.records(id);
        keys.of(kind::GPG)
            .map(|(_, r)| r.has(gpg_field::REVOKED))
            .collect()
    };
    let gpg = |p| Msg::Gpg(faraday_gpg::Msg::Press(p));
    let opened = || {
        let (mut state, id) = with_a_nonce_waiting(&cx, &view, Vec::new());
        // The keys stand after the nonce record.
        let first = state
            .open
            .store
            .insert(id, &key(0x31, "Ann").key)
            .expect("room");
        state
            .open
            .store
            .insert(id, &key(0x41, "Bob").key)
            .expect("room");
        drive(&mut state, Msg::Contents(C::Refresh), &cx);
        drive(&mut state, contents(P::Kind(4)), &cx);
        drive(&mut state, contents(P::Item(first)), &cx);
        assert_eq!(state.gpg.shown(), Some((id, first)));
        (state, id, first)
    };
    let made = |state: &mut State, change: faraday_kernel::AnyChange| {
        let id = faraday_kernel::ChangeId {
            generation: 0,
            n: 1,
        };
        let _ = seen(Vaults::update(state, Msg::Given(id, change), &cx));
    };
    let pressed = |state: &mut State| {
        let mut came = run(state, gpg(faraday_gpg::Press::MarkRevoked), &cx);
        came.changes.pop().expect("the edit is asked for")
    };

    // Pressed after the stop: the key shown, found again.
    let (mut state, id, first) = opened();
    lock_stops(&mut state, id, &cx);
    assert_ne!(state.gpg.shown(), Some((id, first)), "the key moved");
    let change = pressed(&mut state);
    made(&mut state, change);
    assert_eq!(revoked(&state, id), [true, false]);

    // Pressed before it, made after it: no key.
    let (mut state, id, _) = opened();
    let change = pressed(&mut state);
    lock_stops(&mut state, id, &cx);
    made(&mut state, change);
    assert_eq!(revoked(&state, id), [false, false]);

    // The key is gone.
    let (mut state, id, first) = opened();
    assert!(state.open.store.remove(id, first));
    let fx = seen(Vaults::notice(&mut state, &Notice::LockStopped, &cx));
    assert_eq!((state.gpg.is_up(), fx.notes.len()), (false, 1));
}

/// Invariant: a passphrase typed for a key's load and left there loads the key after the vault's Memory step was changed, which moves no record.
/// Regression: the step made the vault another version, so Load refused the passphrase, said the vault changed and dropped what was typed.
/// Owner: app
#[test]
fn a_typed_passphrase_still_loads_after_the_memory_step_changed() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let after = vec![key_of(test_seeds()[1].words)];
    let (mut state, id) = with_a_nonce_waiting(&cx, &view, after);
    let key = state.open.store.records(id).of(kind::KEY).next();
    let key = key.expect("a key").0;
    drive(&mut state, contents(P::Kind(0)), &cx);
    drive(&mut state, contents(P::Item(key)), &cx);
    drive(&mut state, contents(P::LoadWithPassphrase), &cx);
    typed(&mut state, "hunter2", &cx);
    drive(&mut state, contents(P::ItemBack), &cx);
    let version = state.open.store.version(id);
    for press in [P::MemoryAsk, P::MemoryStep(3)] {
        let _ = run(&mut state, contents(press), &cx);
    }
    assert_ne!(state.open.store.version(id), version, "the step is taken");
    drive(&mut state, contents(P::Item(key)), &cx);
    let came = run(&mut state, contents(P::PassLoad), &cx);
    assert_eq!((came.answers.len(), came.notes), (1, 0));
}
