//! A vault file's line in Files reaching the vault owner (`Top::VaultFile`): Unlock and View
//! contents open the vault on that very file, Load wallet with keys offers that vault's Load sheet
//! again, and what Files reads of the file (`Read::file_is`).

use faraday_app_test::{TestView, seen};
use faraday_kernel::feature::VaultAsk;
use faraday_kernel::vaults::{FileIs, Read};
use faraday_kernel::{Ctx, FactsChanged, Feature, FileId, Notice};
use faraday_text::Text;
use faraday_vault::Record;
use faraday_vault::records::{field, kind};

use crate::tests::{opened_of, start};
use crate::{Msg, Out, State, Vaults};

fn ask(state: &mut State, cx: &Ctx<'_>, file: u32, name: &str, ask: VaultAsk) {
    let _ = seen(Vaults::update(
        state,
        Msg::FileAsked(FileId::minted(file), Text::of(name), ask),
        cx,
    ));
}

fn back(state: &mut State, cx: &Ctx<'_>) {
    let _ = seen(Vaults::update(
        state,
        Msg::Contents(faraday_vault_contents::Msg::Press(
            faraday_vault_contents::Press::Back,
        )),
        cx,
    ));
}

/// `a.kdbx` unlocked from file 1, its contents left for the list.
fn with_a_open(view: &TestView) -> State {
    let cx = view.ctx();
    let mut state = start(view);
    let _ = seen(Vaults::update(
        &mut state,
        Msg::Opened(Box::new(opened_of("a.kdbx", 7, 1))),
        &cx,
    ));
    back(&mut state, &cx);
    state
}

/// Invariant: View contents and Unlock of the file a vault open now came from show that vault's contents with no Unlock between; Unlock or View contents of a file no vault came from, one of the same name included, opens Unlock on that file; Load wallet with keys of a file no vault came from does nothing.
/// Regression: A vault file's line in Files could only show the vault list, so no press reached the vault on that file, or the open vault's records showed under another vault's file of the same name.
/// Owner: app
#[test]
fn each_line_opens_the_vault_owner_on_that_file() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = start(&view);
    ask(&mut state, &cx, 2, "b.kdbx", VaultAsk::LoadWithKeys);
    assert!(!state.contents.is_up() && state.unlock.picked().is_none());
    let mut state = with_a_open(&view);
    assert!(!state.contents.is_up());
    for line in [VaultAsk::ViewContents, VaultAsk::Unlock] {
        ask(&mut state, &cx, 1, "a.kdbx", line);
        assert!(state.contents.is_up() && state.unlock.picked().is_none());
        back(&mut state, &cx);
    }
    ask(&mut state, &cx, 2, "a.kdbx", VaultAsk::ViewContents);
    assert!(!state.contents.is_up() && state.unlock.picked().is_some());
}

/// Invariant: An Unlock asked for by a page that waits for the vault says it was left, once, by Back and, under **Open this copy?**, by Back, Keep locked and Escape, with the vault locked; not when the vault opens, and not for an Unlock asked from Files.
/// Regression: Back from the Unlock a spend asked for landed on the list of vaults, the spend to find again.
/// Owner: app
#[test]
fn an_unlock_asked_for_by_a_page_says_when_it_is_left() {
    use faraday_vault_unlock::{Msg as U, Press as P};
    let view = TestView::device().with_selftest_passed().with_seeded();
    let cx = view.ctx();
    let left = |state: &mut State, msg: Msg| {
        let fx = seen(Vaults::update(state, msg, &cx));
        let n = fx.outs.iter().filter(|o| matches!(o, Out::UnlockLeft));
        n.count()
    };
    let escape = || Msg::Key(faraday_port::event::Key::Escape);
    let press = |p| Msg::Unlock(U::Press(p));
    for (asked, says) in [(VaultAsk::UnlockAndBack, 1), (VaultAsk::Unlock, 0)] {
        let mut state = start(&view);
        ask(&mut state, &cx, 1, "a.kdbx", asked);
        assert!(state.unlock.picked().is_some());
        assert_eq!(left(&mut state, press(P::Back)), says);
        assert!(state.unlock.picked().is_none());
        assert_eq!(left(&mut state, escape()), 0, "said once");

        for leave in [press(P::Back), press(P::OlderKeep), escape()] {
            let mut state = older_asked(&view, asked);
            assert_eq!(left(&mut state, leave), says);
            assert!(state.unlock.picked().is_none() && state.open.each().is_empty());
        }

        let mut state = start(&view);
        ask(&mut state, &cx, 1, "a.kdbx", asked);
        let opened = Msg::Opened(Box::new(opened_of("a.kdbx", 7, 1)));
        assert_eq!(left(&mut state, opened), 0, "the vault is open");
        assert!(!state.open.each().is_empty());
    }
}

/// An older copy of a vault an earlier session sealed, asked for as `asked` and held at **Open
/// this copy?**.
fn older_asked(view: &TestView, asked: VaultAsk) -> State {
    let cx = view.ctx();
    let mut later = crate::copies_tests::after_a_seal(view);
    ask(&mut later, &cx, 1, "a.kdbx", asked);
    let mut opened = opened_of("a.kdbx", 7, 1);
    opened.sha = Some([3; 32]);
    let opened = Msg::Opened(Box::new(opened));
    let _ = seen(Vaults::update(&mut later, opened, &cx));
    assert!(later.open.held.is_some() && later.unlock.picked().is_some());
    later
}

/// Invariant: Files reads a vault file as open only where a vault open now came from that very file, with how many of its wallets chosen to load at unlock the session lacks, and Load wallet with keys of that file shows the vault's contents with its Load sheet up.
/// Regression: Load wallet with keys was offered with nothing left to load, or for a copy of another vault, and its press opened no Load sheet.
/// Owner: app
#[test]
fn load_with_keys_counts_what_the_session_lacks_and_offers_the_load_sheet() {
    let seed = faraday_testkit::test_seeds()[0];
    let kit = faraday_testkit::kits()[1].clone();
    let wallet = || {
        Record::new(kind::WALLET)
            .with(field::WALLET, kit.descriptor.as_bytes())
            .with(field::WALLET_NAME, b"W")
    };
    let read = |view: &TestView| {
        let cx = view.ctx();
        let mut state = with_a_open(view);
        let id = state.open.each()[0].id;
        assert!(state.open.store.insert(id, wallet()).is_some());
        let _ = seen(Vaults::notice(
            &mut state,
            &Notice::Facts(FactsChanged::Time),
            &cx,
        ));
        (state.file_is(FileId::minted(1)), state)
    };
    let lacks = TestView::device().with_selftest_passed();
    let (is, mut state) = read(&lacks);
    assert_eq!(is, FileIs::Open { unloaded: 1 });
    assert_eq!(state.file_is(FileId::minted(2)), FileIs::Locked);
    let cx = lacks.ctx();
    ask(&mut state, &cx, 1, "a.kdbx", VaultAsk::LoadWithKeys);
    assert!(state.contents.is_up() && state.contents.sheet_is_up());
    let holds = TestView::device()
        .with_selftest_passed()
        .with_key(seed)
        .with_loaded_wallet(kit.clone());
    assert_eq!(read(&holds).0, FileIs::Open { unloaded: 0 });
}

/// Invariant: A vault that keeps a wallet the session lacks says so though the wallet is not chosen to load at unlock, and no longer once the session holds it.
/// Regression: Spend from a backup offered no Load for a vault whose one wallet was left out of the unlock's load.
/// Owner: app
#[test]
fn a_vault_lends_a_wallet_left_out_of_the_unlocks_load() {
    let kit = faraday_testkit::kits()[1].clone();
    let read = |view: &TestView| {
        let cx = view.ctx();
        let mut state = with_a_open(view);
        let id = state.open.each()[0].id;
        let wallet = Record::new(kind::WALLET)
            .with(field::WALLET, kit.descriptor.as_bytes())
            .with(field::WALLET_FLAGS, &[1]);
        assert!(state.open.store.insert(id, wallet).is_some());
        let time = Notice::Facts(FactsChanged::Time);
        let _ = seen(Vaults::notice(&mut state, &time, &cx));
        let file = FileId::minted(1);
        (state.file_is(file), state.lends_wallet(file))
    };
    let lacks = TestView::device().with_selftest_passed();
    assert_eq!(read(&lacks), (FileIs::Open { unloaded: 0 }, true));
    let holds = lacks.with_loaded_wallet(kit.clone());
    assert!(!read(&holds).1);
}
