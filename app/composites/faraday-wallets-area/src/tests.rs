//! What the wallets area does with a child that is not built.

use faraday_app_test::{TestView, seen, test_compute};
use faraday_bip::keys::Network;
use faraday_bip::policy::WalletPolicy;
use faraday_kernel::session::{self, WalletSource, WalletView};
use faraday_kernel::shared::{Changed, session as shared_session};
use faraday_kernel::{AtLock, Carried, Edits, Feature, FlowMsg, Gate, Notice, WalletId};
use faraday_keys::Keys;
use faraday_port::event::Key;
use faraday_text::Text;
use faraday_text::secret::SecretText;

use crate::{Ask, Asker, Msg, State, Wallets, over};

mod back_up_key;
mod marks_route;
mod quick_complete;
mod spend_part;
mod ticks_wait;

/// Invariant: Continue reaching Spend from a backup while nothing of it is open or brought in asks nothing of the parent or the session.
/// Regression: the composite routed every message to its child, and a message to the spend backup panicked in its stub update.
/// Owner: app
#[test]
fn a_stray_continue_of_the_spend_tab_asks_nothing() {
    let view = TestView::device();
    let cx = view.ctx();
    let mut state = Wallets::start(&mut Carried::empty(), &cx).0;
    let fx = Wallets::update(&mut state, Msg::SpendBackup(FlowMsg::Forward), &cx);
    let fx = seen(fx);
    assert!(fx.outs.is_empty() && fx.changes.is_empty());
}

/// Invariant: A notice to the wallets area reaches only the children that are built, so a hide, a leave or a change of what the session holds does not reach a stub's `todo!()`.
/// Regression: the composite broadcast every notice to all its children, and the first notice the device sent to the area panicked.
/// Owner: app
#[test]
fn a_notice_reaches_no_child_that_is_not_built() {
    let view = TestView::device();
    let cx = view.ctx();
    let mut state = Wallets::start(&mut Carried::empty(), &cx).0;
    for notice in [Notice::Left, Notice::Hide, Notice::LockStopped] {
        assert!(
            seen(Wallets::notice(&mut state, &notice, &cx))
                .order
                .is_empty()
        );
    }
}

/// What the session holds for these tests: a testnet key and the first wallet of the test kit.
struct Held {
    keys: Keys,
    wallets: Vec<WalletView>,
}

impl session::Read for Held {
    fn keys(&self) -> &Keys {
        &self.keys
    }
    fn key(&self, _id: faraday_kernel::KeyId) -> Option<session::KeyView<'_>> {
        None
    }
    fn wallets(&self) -> &[WalletView] {
        &self.wallets
    }
    fn wallet(&self, id: WalletId) -> Option<&WalletView> {
        self.wallets.iter().find(|w| w.id == id)
    }
    fn waiting(&self) -> &[session::WaitingItem] {
        &[]
    }
    fn inbox(&self) -> &[session::FileView] {
        &[]
    }
    fn outbox(&self) -> &[session::FileView] {
        &[]
    }
    fn seeded(&self) -> bool {
        false
    }
    fn edits(&self) -> Edits {
        Edits::NONE
    }
}

fn spending() -> Held {
    let c = test_compute();
    let mut keys = Keys::on(Network::Testnet, true);
    for s in faraday_testkit::test_seeds() {
        assert!(keys.add_words(c, s.words, s.name, None).is_ok());
    }
    let kit = faraday_testkit::kits()
        .into_iter()
        .find(|k| k.name == "Spending")
        .expect("the kit's wallet");
    let policy = WalletPolicy::parse_any(c, &kit.descriptor).expect("a wallet");
    let wallets = vec![WalletView {
        id: WalletId::minted(0),
        name: Text::of(kit.name),
        policy,
        source: WalletSource::Made,
        checked: true,
        network: Network::Testnet,
        ticks: Vec::new(),
    }];
    Held { keys, wallets }
}

fn checklist() -> Msg {
    Msg::Backup(FlowMsg::Own(faraday_backup::Own::Checklist))
}

fn begin() -> Msg {
    Msg::Backup(FlowMsg::Own(faraday_backup::Own::Begin {
        wallet: WalletId::minted(0),
        from: faraday_backup::From::Wallet,
    }))
}

/// Invariant: Cancel of Spend from a backup beside a begun spend asks first, and its yes leaves the page and gives the spend up with it.
/// Regression: The tab's Cancel left the half-signed spend open behind it, with the backup forgotten.
/// Owner: app
#[test]
fn the_tabs_cancel_gives_up_the_begun_spend_after_its_question() {
    let view = TestView::device();
    let cx = view.ctx();
    let (mut state, _) = Wallets::start(&mut Carried::empty(), &cx);
    let begun = faraday_kernel::session::SpendOpen {
        wallet: None,
        source: Text::of("pay.psbt"),
        begun: true,
        finished: false,
    };
    let mut outs = |msg| seen(Wallets::update(&mut state, msg, &cx)).outs;
    assert!(outs(Msg::spending(Some(begun))).is_empty());
    assert!(outs(Msg::SpendBackup(FlowMsg::Cancel)).is_empty());
    assert!(matches!(
        outs(Msg::SpendBackup(FlowMsg::CancelSure)).as_slice(),
        [crate::Out::SpendGone(Some(
            faraday_kernel::Ending::Cancelled
        ))]
    ));
}

/// Invariant: A message for Back up reaches it and changes what the person sees: once a wallet's backup is begun the checklist can be made, where before there was no wallet to make it for.
/// Regression: Back up was listed as not built, so the composite answered every message for it with nothing and its screen never left the plan.
/// Owner: app
#[test]
fn a_message_for_back_up_reaches_it_and_changes_what_is_drawn() {
    let view = TestView::device();
    let held = spending();
    let mut cx = view.ctx();
    cx.view.session = &held;
    cx.view.mode.network = Network::Testnet;
    let mut state = Wallets::start(&mut Carried::empty(), &cx).0;
    assert!(Wallets::refuses(&state, &checklist(), &cx.view).is_some());
    let _ = Wallets::update(&mut state, begin(), &cx);
    assert!(Wallets::refuses(&state, &checklist(), &cx.view).is_none());
}

/// Invariant: A lock wipes a backup under way held by the wallets area: nothing is held after it and the plan has no wallet to go on with.
/// Regression: The area kept its Back up child past the lock, so a backup begun before it was still there, with its wallet, after the unlock.
/// Owner: app
#[test]
fn a_lock_wipes_a_backup_the_wallets_area_holds() {
    let view = TestView::device();
    let held = spending();
    let mut cx = view.ctx();
    cx.view.session = &held;
    cx.view.mode.network = Network::Testnet;
    let mut state = Wallets::start(&mut Carried::empty(), &cx).0;
    assert!(!state.holds().any());
    let _ = Wallets::update(&mut state, begin(), &cx);
    assert!(state.holds().session);
    state.at_lock();
    assert!(Wallets::refuses(&state, &checklist(), &cx.view).is_some());
}

/// Invariant: A message for Restore reaches it: No to its Vault question opens Kind, and a kind pressed moves the flow to its next step.
/// Regression: The composite leaves Restore marked as not built, so a press on its page is dropped and the page stays on its first question.
/// Owner: app
#[test]
fn a_message_reaches_restore() {
    use faraday_kernel::StepFlow;
    let view = TestView::device();
    let cx = view.ctx();
    let mut state = Wallets::start(&mut Carried::empty(), &cx).0;
    assert_eq!(state.restore.inner().at(), faraday_restore::Step::Vault);
    let _ = Wallets::update(
        &mut state,
        Msg::Restore(FlowMsg::Own(faraday_restore::Own::Vault(
            faraday_present::vault_first::VaultPress::No,
        ))),
        &cx,
    );
    assert_eq!(state.restore.inner().at(), faraday_restore::Step::Kind);
    let _ = Wallets::update(
        &mut state,
        Msg::Restore(FlowMsg::Own(faraday_restore::Own::Kind(0))),
        &cx,
    );
    assert_eq!(
        state.restore.inner().at(),
        faraday_restore::Step::Description
    );
}

/// Invariant: A lock wipes what Restore has in hand: the Vault answer, the kind chosen and the step it is on, so it opens again on its Vault question.
/// Regression: The composite's lock does not reach Restore, so the next person finds the last wallet's kind and seeds taken on its page.
/// Owner: app
#[test]
fn a_lock_wipes_restore() {
    use faraday_kernel::{AtLock, StepFlow};
    let view = TestView::device();
    let cx = view.ctx();
    let mut state = Wallets::start(&mut Carried::empty(), &cx).0;
    let _ = Wallets::update(
        &mut state,
        Msg::Restore(FlowMsg::Own(faraday_restore::Own::Vault(
            faraday_present::vault_first::VaultPress::No,
        ))),
        &cx,
    );
    let _ = Wallets::update(
        &mut state,
        Msg::Restore(FlowMsg::Own(faraday_restore::Own::Kind(0))),
        &cx,
    );
    assert!(state.restore.inner().begun());
    state.at_lock();
    assert!(!state.restore.inner().begun());
    assert_eq!(state.restore.inner().at(), faraday_restore::Step::Vault);
}

/// Invariant: A message for the backup flow reaches it: Continue on the Where card moves it to Bring in the sticks.
/// Regression: The flow's line was not marked built, so its messages were dropped and its page never left the Where card.
/// Owner: app
#[test]
fn a_message_reaches_the_backup_flow() {
    use faraday_kernel::StepFlow;
    let view = TestView::device();
    let cx = view.ctx();
    let mut state = Wallets::start(&mut Carried::empty(), &cx).0;
    assert_eq!(
        state.backup_flow.inner().at(),
        faraday_backup_flow::Step::Where
    );
    let _ = Wallets::update(&mut state, Msg::BackupFlow(FlowMsg::Forward), &cx);
    assert_eq!(
        state.backup_flow.inner().at(),
        faraday_backup_flow::Step::Sticks
    );
}

/// Invariant: A lock keeps the backup flow's plan and puts it back on the card it resumes at, the carry taken before the wipe, as the kernel does it. What the flow holds for a read or a write is wiped by the flow's own test.
/// Regression: The composite's carry did not reach the flow, so a lock in the middle of a backup sent the next unlock back to a new plan at Where.
/// Owner: app
#[test]
fn a_lock_carries_the_backup_flow_to_its_resume_card() {
    use faraday_kernel::StepFlow;
    let view = TestView::device();
    let cx = view.ctx();
    let mut state = Wallets::start(&mut Carried::empty(), &cx).0;
    let _ = Wallets::update(&mut state, Msg::BackupFlow(FlowMsg::Forward), &cx);
    assert_eq!(
        state.backup_flow.inner().at(),
        faraday_backup_flow::Step::Sticks
    );
    let mut carried = Carried::empty();
    Wallets::carry(&mut state, &mut carried);
    state.at_lock();
    assert!(!state.holds().any());
    let again = Wallets::start(&mut carried, &cx).0;
    assert_eq!(
        again.backup_flow.inner().at(),
        faraday_backup_flow::Step::Sticks
    );
}

/// How many sheets the area draws over its page.
fn sheets(view: &TestView, state: &crate::State) -> usize {
    view.showing(|v, s| over(state, v, s).len())
}

/// A mainnet private key in wallet import format, the key of 1.
const WIF: &str = "KwDiBf89QgGbjEhKnhXJuH7LrciVrZi3qYjgd9M7rFU73sVHnoWn";

/// Invariant: A message to the seeds reaches the seeds and the sheet it opens is drawn over the page.
/// Regression: The seeds' line was not marked built, so its messages were dropped and no seed sheet ever came up.
/// Owner: app
#[test]
fn a_message_to_the_seeds_brings_up_their_sheet() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = Wallets::start(&mut Carried::empty(), &cx).0;
    assert_eq!(sheets(&view, &state), 0);
    let _ = Wallets::update(
        &mut state,
        Msg::Seeds(faraday_seeds::Msg::SweepKey(SecretText::of(WIF))),
        &cx,
    );
    assert_eq!(sheets(&view, &state), 1);
}

/// Invariant: A lock takes the Sweep sheet and the private key in it down, so nothing of the key is drawn or held after it.
/// Regression: The area's lock did not reach the seeds' sheet, so the swept key stayed held and drawn after a lock.
/// Owner: app
#[test]
fn a_lock_takes_the_sweep_sheet_down() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = Wallets::start(&mut Carried::empty(), &cx).0;
    let _ = Wallets::update(
        &mut state,
        Msg::Seeds(faraday_seeds::Msg::SweepKey(SecretText::of(WIF))),
        &cx,
    );
    assert!(state.holds().typed);
    state.at_lock();
    assert!(!state.holds().typed);
    assert_eq!(sheets(&view, &state), 0);
}

/// Invariant: A press on the backup board reaches Back up through the area and opens the board for changes, and a lock leaves nothing of the board the area holds.
/// Regression: The area passed Back up's messages on without its board's presses, so the board drawn in the area took no press, and its held chip and plan stayed past a lock.
/// Owner: app
#[test]
fn a_press_on_the_board_reaches_back_up_and_a_lock_wipes_the_board() {
    let view = TestView::device();
    let held = spending();
    let mut cx = view.ctx();
    cx.view.session = &held;
    cx.view.mode.network = Network::Testnet;
    let mut state = Wallets::start(&mut Carried::empty(), &cx).0;
    let _ = Wallets::update(&mut state, begin(), &cx);
    let opened = |state: &crate::State| state.backup.inner().view().is_some_and(|v| v.custom);
    assert!(!opened(&state));
    let customize = Msg::Backup(FlowMsg::Own(faraday_backup::Own::Board(
        faraday_backup::board::BoardPress::Customize,
    )));
    assert!(Wallets::refuses(&state, &customize, &cx.view).is_none());
    let _ = Wallets::update(&mut state, customize, &cx);
    assert!(opened(&state));
    state.at_lock();
    assert!(state.backup.inner().view().is_none());
}

/// BIP 93's vector 2: the seed of a 2 of n set `NAME`, and its share `a`.
const VECTOR_SEED: [u8; 16] = [
    0xd1, 0x80, 0x8e, 0x09, 0x6b, 0x35, 0xb2, 0x09, 0xca, 0x12, 0x13, 0x2b, 0x26, 0x46, 0x62, 0xa5,
];
const SHARE_A: &str = "ms12namea320zyxwvutsrqpnmlkjhgfedcaxrpp870hkkqrm";

/// A mainnet key of the vector's seed with its codex32 set on paper, and its wallet.
fn with_codex_set() -> Held {
    let c = test_compute();
    let mut keys = Keys::on(Network::Mainnet, true);
    let fp = keys.add_seed(c, &VECTOR_SEED, "Vector").expect("a key");
    assert!(keys.set_codex32(
        0,
        Some(faraday_vault::codex32::SetFacts {
            threshold: 2,
            identifier: *b"name",
            length: 48,
            unknown: 0,
            strings: vec![
                (b'a', faraday_vault::codex32::State::Made),
                (b'c', faraday_vault::codex32::State::Made)
            ],
        })
    ));
    let derivation: faraday_bip::bitcoin::bip32::DerivationPath =
        "m/84'/0'/0'".parse().expect("a path");
    let xpub = keys.xpub_at(c, 0, &derivation).expect("an xpub");
    let descriptor = format!("wpkh([{fp}/84h/0h/0h]{xpub}/<0;1>/*)");
    let policy = WalletPolicy::parse_any(c, &descriptor).expect("a wallet");
    let wallets = vec![WalletView {
        id: WalletId::minted(0),
        name: Text::of("Spending"),
        policy,
        source: WalletSource::Made,
        checked: true,
        network: Network::Mainnet,
        ticks: Vec::new(),
    }];
    Held { keys, wallets }
}

fn own(m: faraday_backup::Own) -> Msg {
    Msg::Backup(FlowMsg::Own(m))
}

/// The share `a` index value of the set.
fn index_a() -> usize {
    faraday_plan::codex32::index_of(b'a').expect("an index")
}

/// Invariant: A string typed on the codex32 item of the backup the wallets area holds is wiped by the area's lock, and nothing of it is held after.
/// Regression: The item's strings were held outside what the backup's lock wipes, so a string typed back on the codex32 card was still held after a lock.
/// Owner: app
#[test]
fn a_lock_wipes_the_strings_typed_on_the_codex32_item_the_area_holds() {
    use faraday_backup::Own;
    let view = TestView::device();
    let held = with_codex_set();
    let mut cx = view.ctx();
    cx.view.session = &held;
    cx.view.mode.network = Network::Mainnet;
    let mut state = Wallets::start(&mut Carried::empty(), &cx).0;
    for m in [
        begin(),
        checklist(),
        own(Own::Open(faraday_plan::Item::Templates)),
        own(Own::Next(faraday_plan::Item::Templates)),
        own(Own::OpenString(index_a())),
    ] {
        let _ = Wallets::update(&mut state, m, &cx);
    }
    let typed = |state: &State| state.holds().typed;
    let before = typed(&state);
    for ch in SHARE_A.chars().skip(3).take(5) {
        let key = own(Own::StringKey(faraday_port::event::Key::Char(ch)));
        assert!(Wallets::refuses(&state, &key, &cx.view).is_none());
        let _ = Wallets::update(&mut state, key, &cx);
    }
    assert!(!before && typed(&state));
    state.at_lock();
    assert!(!state.holds().any());
}

fn create(press: faraday_create::Press) -> Msg {
    Msg::Create(FlowMsg::Own(faraday_create::Own::from(press)))
}

/// The answer to the Vault question the flow opens on: no vault, on to Kind.
fn vault_no() -> Msg {
    create(faraday_create::Press::Vault(
        faraday_present::vault_first::VaultPress::No,
    ))
}

fn kind_press() -> Msg {
    create(faraday_create::Press::Kind(
        faraday_create::NewKind::Multi.index(),
    ))
}

/// Invariant: A message for Make a new wallet reaches it and changes what the person can do: once a kind is chosen the quorum can be stepped, where before there was no kind to step it for.
/// Regression: Make a new wallet was listed as not built, so the composite answered every message for it with nothing and the Kind card never moved on.
/// Owner: app
#[test]
fn a_message_for_make_a_new_wallet_reaches_it_and_changes_what_is_offered() {
    let view = TestView::device();
    let cx = view.ctx();
    let mut state = Wallets::start(&mut Carried::empty(), &cx).0;
    let quorum = || create(faraday_create::Press::N(1));
    assert!(Wallets::refuses(&state, &quorum(), &cx.view).is_some());
    let _ = Wallets::update(&mut state, vault_no(), &cx);
    let _ = Wallets::update(&mut state, kind_press(), &cx);
    assert!(Wallets::refuses(&state, &quorum(), &cx.view).is_none());
}

/// Invariant: A lock wipes the wallet being made that the wallets area holds: the kind chosen is gone after it and the quorum has no kind to step.
/// Regression: The area kept its Make a new wallet child past the lock, so a creation begun before it, with the keys chosen, was still there after the unlock.
/// Owner: app
#[test]
fn a_lock_wipes_the_wallet_being_made() {
    let view = TestView::device();
    let cx = view.ctx();
    let mut state = Wallets::start(&mut Carried::empty(), &cx).0;
    let quorum = create(faraday_create::Press::N(1));
    let _ = Wallets::update(&mut state, vault_no(), &cx);
    let _ = Wallets::update(&mut state, kind_press(), &cx);
    assert!(Wallets::refuses(&state, &quorum, &cx.view).is_none());
    state.at_lock();
    assert!(Wallets::refuses(&state, &quorum, &cx.view).is_some());
}

/// Invariant: A wallet Make a new wallet has checked begins Back up on it, and a Back up that finishes is told to Make a new wallet, whose creation ends with it; any other end of Back up leaves as it is.
/// Regression: The composite dropped the check, or never told Make a new wallet that Back up finished, so a Lock asked about keys kept nowhere for good or stopped asking once Back up began.
/// Owner: app
#[test]
fn a_checked_wallet_begins_its_backup_and_a_finished_backup_ends_the_creation() {
    use crate::Out;
    use faraday_kernel::{Ending, Route};
    let made = crate::update::create_out(faraday_create::Out::Checked {
        wallet: WalletId::minted(3),
    });
    assert!(matches!(
        made,
        Route::To(Msg::Backup(FlowMsg::Own(faraday_backup::Own::Begin {
            wallet,
            from: faraday_backup::From::Create,
        }))) if wallet == WalletId::minted(3)
    ));
    // The Back up begun from Create ends the creation: the message reaches Make a new wallet,
    // which answers with the end of the flow.
    let Route::To(told) =
        crate::update::backup_out(faraday_backup::Out::Finished(faraday_backup::From::Create))
    else {
        panic!("a finished Back up from Create is told to Make a new wallet");
    };
    let view = TestView::device();
    let cx = view.ctx();
    let mut state = Wallets::start(&mut Carried::empty(), &cx).0;
    let _ = Wallets::update(&mut state, vault_no(), &cx);
    let _ = Wallets::update(&mut state, kind_press(), &cx);
    let step = create(faraday_create::Press::N(1));
    assert!(Wallets::refuses(&state, &step, &cx.view).is_none());
    let fx = Wallets::update(&mut state, told, &cx);
    assert!(
        seen(fx)
            .outs
            .iter()
            .any(|o| matches!(o, Out::Leave(Ending::Finished)))
    );
    // A Back up begun from a wallet or a vault, and any other end, goes up as it is: a creation
    // that stands is not told, so its Lock question stays.
    for from in [faraday_backup::From::Wallet, faraday_backup::From::Vault] {
        assert!(matches!(
            crate::update::backup_out(faraday_backup::Out::Finished(from)),
            Route::Up(Out::Leave(Ending::Finished))
        ));
    }
    assert!(matches!(
        crate::update::backup_out(faraday_backup::Out::Leave(Ending::Left)),
        Route::Up(_)
    ));
}
/// The session's notice that the wallet of `spending` came: the Wallets child works out its keys.
fn came(state: &mut crate::State, cx: &faraday_kernel::Ctx<'_>) {
    let changed = Changed::Session(shared_session::Changed::WalletCame(WalletId::minted(0)));
    let _ = Wallets::notice(state, &Notice::Shared(&changed), cx);
}

fn rename() -> Msg {
    Msg::Wallets(faraday_wallets::Msg::Press(faraday_wallets::Press::Rename(
        WalletId::minted(0),
    )))
}

fn typed(key: Key) -> Msg {
    Msg::Wallets(faraday_wallets::Msg::Key(key))
}

/// Invariant: A message for Wallets reaches it and changes what the person sees: a press to rename a wallet held opens its name for typing, a name typed and Enter ask the session to keep it, and a press for a wallet that is not held is refused.
/// Regression: Wallets was listed as not built, so a press to rename a wallet was answered with nothing and the name could not be typed.
/// Owner: app
#[test]
fn a_message_for_wallets_reaches_it_and_changes_what_is_drawn() {
    let view = TestView::device();
    let held = spending();
    let mut cx = view.ctx();
    cx.view.session = &held;
    cx.view.mode.network = Network::Testnet;
    let mut state = Wallets::start(&mut Carried::empty(), &cx).0;
    came(&mut state, &cx);
    let not_held = Msg::Wallets(faraday_wallets::Msg::Press(faraday_wallets::Press::Rename(
        WalletId::minted(7),
    )));
    assert!(Wallets::refuses(&state, &not_held, &cx.view).is_some());
    assert!(Wallets::refuses(&state, &rename(), &cx.view).is_none());
    assert!(!state.holds().any());
    let _ = Wallets::update(&mut state, rename(), &cx);
    assert!(state.holds().session);
    let _ = Wallets::update(&mut state, typed(Key::Char('x')), &cx);
    let fx = seen(Wallets::update(&mut state, typed(Key::Enter), &cx));
    assert_eq!(fx.changes.len(), 1);
    assert!(!state.holds().any());
}

/// Invariant: A lock wipes what the Wallets child holds: a passphrase typed into a chart's field is held as typed before the lock and nothing is held after it, and the field is closed.
/// Regression: The area kept its Wallets child past the lock, so a passphrase typed to be checked was still there after the unlock.
/// Owner: app
#[test]
fn a_lock_wipes_the_passphrase_the_wallets_child_holds() {
    let view = TestView::device();
    let held = spending();
    let mut cx = view.ctx();
    cx.view.session = &held;
    cx.view.mode.network = Network::Testnet;
    let mut state = Wallets::start(&mut Carried::empty(), &cx).0;
    came(&mut state, &cx);
    let open = Msg::Wallets(faraday_wallets::Msg::Press(faraday_wallets::Press::Chart {
        wallet: WalletId::minted(0),
        field: faraday_wallets::Field::Passphrase {
            key: [1, 2, 3, 4],
            things: Vec::new(),
        },
    }));
    let _ = Wallets::update(&mut state, open, &cx);
    let _ = Wallets::update(&mut state, typed(Key::Char('x')), &cx);
    assert!(state.holds().typed);
    state.at_lock();
    assert!(!state.holds().any());
    // The field is closed: a key now is a name's, and there is none to take it.
    let fx = seen(Wallets::update(&mut state, typed(Key::Enter), &cx));
    assert!(fx.changes.is_empty() && fx.outs.is_empty());
}

/// Invariant: Each way in of Wallets start opens its own page: Make a new wallet, Restore and Spend from a backup.
/// Regression: Spend from a backup opened a page whose `present` is not built, so the next frame ended the app; Make a new wallet's way in stayed closed or reached a stub.
/// Owner: app
#[test]
fn a_press_on_a_way_in_opens_its_page() {
    let view = TestView::device();
    let held = spending();
    let mut cx = view.ctx();
    cx.view.session = &held;
    cx.view.mode.network = Network::Testnet;
    let mut state = Wallets::start(&mut Carried::empty(), &cx).0;
    let press = |p| Msg::Wallets(faraday_wallets::Msg::Press(p));
    for (p, page) in [
        (
            faraday_wallets::Press::SpendBackup,
            crate::Page::SpendBackup,
        ),
        (faraday_wallets::Press::Make, crate::Page::Create),
        (faraday_wallets::Press::Restore, crate::Page::Restore),
    ] {
        let fx = seen(Wallets::update(&mut state, press(p), &cx));
        assert!(matches!(fx.outs.as_slice(), [crate::Out::Open(open)] if *open == page));
    }
}

/// Invariant: Move the money for a wallet the session no longer holds asks nothing of the parent or the session.
/// Regression: The message to the unbuilt child reached its stub, which panics.
/// Owner: app
#[test]
fn move_the_money_of_a_wallet_that_is_gone_asks_nothing() {
    let view = TestView::device();
    let cx = view.ctx();
    let mut state = Wallets::start(&mut Carried::empty(), &cx).0;
    let fx = Wallets::update(
        &mut state,
        Msg::SpendBackup(FlowMsg::Own(faraday_spend_backup::Own::Begin {
            from: WalletId::minted(4),
        })),
        &cx,
    );
    let fx = seen(fx);
    assert!(fx.outs.is_empty() && fx.changes.is_empty());
}

/// Invariant: A press on the Backups page opens the page it names: Make a new wallet opens Create and Restore opens Restore, both built.
/// Regression: Make a new wallet opened Create while it was not built, and the next frame panicked in its stub.
/// Owner: app
#[test]
fn a_press_on_the_backups_page_opens_the_page_it_names() {
    use crate::{Out, Page, Press};
    let view = TestView::device();
    let cx = view.ctx();
    let mut state = Wallets::start(&mut Carried::empty(), &cx).0;
    let press = |p| Msg::from(Press::BackupsList(p));
    let fx = Wallets::update(&mut state, press(faraday_backups_list::Press::Make), &cx);
    assert!(matches!(
        seen(fx).outs.as_slice(),
        [Out::Open(Page::Create)]
    ));
    let fx = Wallets::update(&mut state, press(faraday_backups_list::Press::Restore), &cx);
    assert!(matches!(
        seen(fx).outs.as_slice(),
        [Out::Open(Page::Restore)]
    ));
}

/// Invariant: A lock keeps the Backups list's records through the composite and nothing else it held: the wallet shown is the first again.
/// Regression: The composite's carry did not reach the list, so a lock lost every wallet's record of what was backed up where.
/// Owner: app
#[test]
fn a_lock_keeps_the_lists_records_and_not_the_wallet_it_showed() {
    let view = TestView::device();
    let cx = view.ctx();
    let mut state = Wallets::start(&mut Carried::empty(), &cx).0;
    state
        .backups_list
        .area_mut()
        .set_records(vec![faraday_backups_list::Record {
            id: Text::of("aa"),
            sum: Text::of("abcd1234"),
            ..Default::default()
        }]);
    state.backups_list.area_mut().set_at(1);
    let mut carried = Carried::empty();
    Wallets::carry(&mut state, &mut carried);
    let after = Wallets::start(&mut carried, &cx).0;
    assert_eq!(after.backups_list.area().records().len(), 1);
    assert_eq!(after.backups_list.area().at(), 0);
}

/// Runs a message and every message it queues, as the runtime does, and gives what went up.
fn settle(state: &mut State, msg: Msg, cx: &faraday_kernel::Ctx<'_>) -> Vec<crate::Out> {
    let mut outs = Vec::new();
    let mut waiting = vec![msg];
    while let Some(msg) = waiting.pop() {
        let fx = seen(Wallets::update(state, msg, cx));
        outs.extend(fx.outs);
        waiting.extend(fx.thens);
    }
    outs
}

/// The codex32 item open on string `a`, which this device made.
fn on_made_string(state: &mut State, cx: &faraday_kernel::Ctx<'_>) {
    use faraday_backup::Own;
    for m in [
        begin(),
        checklist(),
        own(Own::Open(faraday_plan::Item::Templates)),
        own(Own::Next(faraday_plan::Item::Templates)),
        own(Own::StringsMade {
            seed: 0,
            strings: vec![(index_a(), SecretText::of(SHARE_A))],
        }),
        own(Own::OpenString(index_a())),
    ] {
        let _ = settle(state, m, cx);
    }
}

/// Invariant: The device check's answer to a Show on the codex32 item reaches Back up, only for the gate it asked, and no answer reaches it while another child's ask is the one open, a lock or leaving the page drops it, the newest ask replaces the open one, and the Devices sheet's Cancel ends it.
/// Regression: The area lifted Back up's reveal and dropped the answer, so the string never showed; or gave an answer to a child that had not asked; or kept the ask across a lock, or a cancelled ask was never ended.
/// Owner: app
#[test]
fn the_device_checks_answer_shows_the_string_to_the_child_that_asked() {
    use faraday_backup::Own;
    let view = TestView::device();
    let held = with_codex_set();
    let mut cx = view.ctx();
    cx.view.session = &held;
    cx.view.mode.network = Network::Mainnet;
    let show = || own(Own::ShowString(index_a()));
    let mut state = Wallets::start(&mut Carried::empty(), &cx).0;
    on_made_string(&mut state, &cx);
    let outs = settle(&mut state, show(), &cx);
    let [crate::Out::Reveal(gate)] = outs.as_slice() else {
        panic!("one reveal asked");
    };
    let gate = *gate;
    assert!(!state.backup.inner().codex32_shown());
    let _ = settle(&mut state, Msg::Cleared(Gate::app(2)), &cx);
    assert!(!state.backup.inner().codex32_shown());
    let _ = settle(&mut state, Msg::Cleared(gate), &cx);
    assert!(state.backup.inner().codex32_shown());
    // Another child asks after Back up's Show: the newest ask is the open one, and the Show's
    // gate answers nothing.
    let mut state = Wallets::start(&mut Carried::empty(), &cx).0;
    on_made_string(&mut state, &cx);
    let _ = settle(&mut state, show(), &cx);
    let other = Msg::Asked(Ask::Reveal(Asker::Restore, Gate::app(9)));
    assert!(matches!(
        settle(&mut state, other, &cx).as_slice(),
        [crate::Out::Reveal(_)]
    ));
    let _ = settle(&mut state, Msg::Cleared(gate), &cx);
    assert!(!state.backup.inner().codex32_shown());
    // The Devices sheet is put away without an answer (Cancel): the answer that comes is
    // dropped, and Back up's next Show is answered. The seeds sheet's reveal is not refused.
    let mut state = Wallets::start(&mut Carried::empty(), &cx).0;
    on_made_string(&mut state, &cx);
    let outs = settle(&mut state, show(), &cx);
    let [crate::Out::Reveal(cancelled)] = outs.as_slice() else {
        panic!("one reveal asked");
    };
    let cancelled = *cancelled;
    let _ = settle(&mut state, Msg::Dropped, &cx);
    let _ = settle(&mut state, Msg::Cleared(cancelled), &cx);
    assert!(!state.backup.inner().codex32_shown());
    let seeds = Msg::Asked(Ask::Reveal(Asker::Seeds, Gate::app(8)));
    assert!(matches!(
        settle(&mut state, seeds, &cx).as_slice(),
        [crate::Out::Reveal(_)]
    ));
    let _ = settle(&mut state, Msg::Dropped, &cx);
    let outs = settle(&mut state, show(), &cx);
    let [crate::Out::Reveal(again)] = outs.as_slice() else {
        panic!("one reveal asked");
    };
    let again = *again;
    let _ = settle(&mut state, Msg::Cleared(again), &cx);
    assert!(state.backup.inner().codex32_shown());
    // A lock, and a page left (as the product leaves it), between the ask and the answer. After
    // the lock the item is made again, so only the dropped ask keeps the string hidden.
    for lock in [true, false] {
        let mut state = Wallets::start(&mut Carried::empty(), &cx).0;
        on_made_string(&mut state, &cx);
        let _ = settle(&mut state, show(), &cx);
        if lock {
            state.at_lock();
            on_made_string(&mut state, &cx);
        } else {
            let _ = settle(&mut state, Msg::Left, &cx);
        }
        let _ = settle(&mut state, Msg::Cleared(gate), &cx);
        assert!(!state.backup.inner().codex32_shown());
    }
}

/// Invariant: A scan's text reaches Back up when its codex32 item asked for a scan and no other child, and a lock or leaving the page between the ask and the text drops it.
/// Regression: The area dropped the scan's text, gave it to a child that had not asked, or kept the ask across a lock.
/// Owner: app
#[test]
fn a_scans_text_reaches_the_item_that_asked_and_no_other() {
    use faraday_backup::Own;
    let view = TestView::device();
    let held = with_codex_set();
    let mut cx = view.ctx();
    cx.view.session = &held;
    cx.view.mode.network = Network::Mainnet;
    let text = || SecretText::of(SHARE_A);
    let asked = |state: &mut State| {
        let outs = settle(state, own(Own::ScanCopy), &cx);
        assert!(matches!(
            outs.as_slice(),
            [crate::Out::Scan(faraday_kernel::ScanFor::Text)]
        ));
    };
    let mut state = Wallets::start(&mut Carried::empty(), &cx).0;
    on_made_string(&mut state, &cx);
    asked(&mut state);
    assert_eq!(state.backup.inner().codex32_typed(), 0);
    let _ = settle(&mut state, Msg::Scanned(text()), &cx);
    assert_eq!(state.backup.inner().codex32_typed(), 45);
    // Another child asks for a scan after Back up: the newest ask is the open one, and the text
    // is not Back up's.
    let mut state = Wallets::start(&mut Carried::empty(), &cx).0;
    on_made_string(&mut state, &cx);
    asked(&mut state);
    let other = Msg::Asked(Ask::Scan(Asker::Restore, faraday_kernel::ScanFor::Key));
    assert!(matches!(
        settle(&mut state, other, &cx).as_slice(),
        [crate::Out::Scan(_)]
    ));
    let _ = settle(&mut state, Msg::Scanned(text()), &cx);
    assert_eq!(state.backup.inner().codex32_typed(), 0);
    // A lock, and a page left (as the product leaves it), between the ask and the text: the
    // item is made again after the lock, so only the dropped ask keeps the text out.
    for lock in [true, false] {
        let mut state = Wallets::start(&mut Carried::empty(), &cx).0;
        on_made_string(&mut state, &cx);
        asked(&mut state);
        if lock {
            state.at_lock();
            on_made_string(&mut state, &cx);
        } else {
            let _ = settle(&mut state, Msg::Left, &cx);
        }
        let _ = settle(&mut state, Msg::Scanned(text()), &cx);
        assert_eq!(state.backup.inner().codex32_typed(), 0);
    }
}

/// Invariant: A change the chart makes to a wallet's notes reaches the vault owner as one change, rather than being dropped on the way up.
/// Regression: The area dropped the chart's notes, so a holder's name or a checked date typed on the chart was lost at once and no vault ever kept it.
/// Owner: app
#[test]
fn a_note_the_chart_makes_goes_to_the_vault_owner() {
    use faraday_kernel::Route;
    let view = TestView::device();
    let held = spending();
    let mut cx = view.ctx();
    cx.view.session = &held;
    cx.view.mode.network = Network::Testnet;
    let out = crate::update::wallets_out(faraday_wallets::Out::Notes(
        WalletId::minted(0),
        faraday_wallets::NoteChange::Holder([1, 2, 3, 4], Text::of("Alice")),
    ));
    let Route::To(msg) = out else {
        panic!("the note is routed to the area")
    };
    let mut state = Wallets::start(&mut Carried::empty(), &cx).0;
    assert_eq!(seen(Wallets::update(&mut state, msg, &cx)).changes.len(), 1);
}

/// Invariant: A note the chart makes that no open vault could keep, because the plan kept there has the wallet's keys in the other order, is said to the person, as is any plan refusal; it is not dropped quietly.
/// Regression: A chart press on a plan kept only for the other key order did nothing visible (main c8ec28109).
/// Owner: app
#[test]
fn a_note_a_vault_refuses_for_the_other_key_order_is_said() {
    use faraday_kernel::Route;
    use faraday_kernel::shared::{Done, vaults};
    use faraday_kernel::vaults::PlanRefusal;
    let view = TestView::device();
    let held = spending();
    let mut cx = view.ctx();
    cx.view.session = &held;
    cx.view.mode.network = Network::Testnet;
    let out = crate::update::wallets_out(faraday_wallets::Out::Notes(
        WalletId::minted(0),
        faraday_wallets::NoteChange::Holder([1, 2, 3, 4], Text::of("Alice")),
    ));
    let Route::To(msg) = out else {
        panic!("the note is routed to the area")
    };
    let mut state = Wallets::start(&mut Carried::empty(), &cx).0;
    let mut asked = seen(Wallets::update(&mut state, msg, &cx));
    let answer = faraday_app_test::done(
        asked.changes.remove(0),
        Done::Vaults(vaults::Done::Plan(Err(PlanRefusal::OtherOrder))),
    );
    let said = seen(Wallets::update(&mut state, answer, &cx));
    assert_eq!(said.notes.len(), 1, "the refusal is said");
}

/// Invariant: A message for Silent payments reaches it: a loaded key pressed moves the flow to its Address card.
/// Regression: The composite left Silent marked as not built, so a press on its page was dropped and the page stayed on the Key card.
/// Owner: app
#[test]
fn a_message_reaches_silent_payments() {
    use faraday_kernel::StepFlow;
    let view = TestView::device();
    let held = spending();
    let mut cx = view.ctx();
    cx.view.session = &held;
    cx.view.mode.network = Network::Testnet;
    let mut state = Wallets::start(&mut Carried::empty(), &cx).0;
    assert_eq!(state.silent.inner().at(), faraday_silent::Step::Key);
    let fingerprint = cx
        .view
        .session
        .keys()
        .info(0)
        .map(|k| k.fingerprint)
        .expect("a key");
    let press = Msg::Silent(FlowMsg::Own(faraday_silent::Own::Press(
        faraday_silent::Press::Key(fingerprint),
    )));
    let _ = Wallets::update(&mut state, press, &cx);
    assert_eq!(state.silent.inner().at(), faraday_silent::Step::Address);
}

/// Invariant: The wallets area holds no secret for Silent payments after it shows an address: a lock has nothing of the flow to wipe, and the area reports none held.
/// Regression: The flow kept the receiver of the key on its page, which holds the scan private key, in the area's state.
/// Owner: app
#[test]
fn silent_payments_holds_no_secret_in_the_wallets_area() {
    let view = TestView::device();
    let held = spending();
    let mut cx = view.ctx();
    cx.view.session = &held;
    cx.view.mode.network = Network::Testnet;
    let mut state = Wallets::start(&mut Carried::empty(), &cx).0;
    let fingerprint = cx
        .view
        .session
        .keys()
        .info(0)
        .map(|k| k.fingerprint)
        .expect("a key");
    let press = Msg::Silent(FlowMsg::Own(faraday_silent::Own::Press(
        faraday_silent::Press::Key(fingerprint),
    )));
    let _ = Wallets::update(&mut state, press, &cx);
    // The page is reached first: with Silent switched off the press is dropped and nothing is
    // held either way, so the claim would pass over a page that was never opened.
    use faraday_kernel::StepFlow;
    assert_eq!(state.silent.inner().at(), faraday_silent::Step::Address);
    assert!(!state.holds().any());
}

/// Invariant: A lock carries the backups in progress through the wallets area, and a carried backup that does not read is named once in a notice the area passes on.
/// Regression: The area throws away what its backup flow's start tells, so a backup dropped at a lock goes unsaid, or it starts the flow without what the last build carried.
/// Owner: app
#[test]
fn a_carried_backup_that_does_not_read_is_named_once_by_the_area() {
    let view = TestView::device();
    let cx = view.ctx();
    let mut state = Wallets::start(&mut Carried::empty(), &cx).0;
    let mut carried = Carried::empty();
    Wallets::carry(&mut state, &mut carried);
    let body = "version\t3\nflow\tgpg\t0\t0\t0\t\t\t1\nplan\tzz\t\t0\t0\tp\n";
    let mut bad = Carried::from_carry(
        faraday_port::storage::Carry {
            inbox: Vec::new(),
            outbox: Vec::new(),
            kept: vec![(
                Text::of("backup_flow.kept"),
                faraday_port::bytes::Bytes::new(body.as_bytes().to_vec()),
            )],
        },
        false,
    )
    .0;
    let (_, fx) = Wallets::start(&mut bad, &cx);
    assert_eq!(seen(fx).notes.len(), 1);
    let (_, fx) = Wallets::start(&mut carried, &cx);
    assert!(seen(fx).notes.is_empty());
}

/// A kept body of a wallet's backup in progress that came from Make a new wallet or Restore with this kind number.
fn kept_again(code: u8) -> Carried {
    let body = format!("version\t3\nflow\tw\t0\t0\t0\t\t\t1\nwagain\t0\t{code}\t1\t1\t0\n");
    Carried::from_carry(
        faraday_port::storage::Carry {
            inbox: Vec::new(),
            outbox: Vec::new(),
            kept: vec![(
                Text::of("backup_flow.kept"),
                faraday_port::bytes::Bytes::new(body.into_bytes()),
            )],
        },
        false,
    )
    .0
}

/// Invariant: A wallet's backup in progress that Make a new wallet or Restore began comes back after a lock for every kind number Make a new wallet writes, and only for those.
/// Regression: A kind is added to Make a new wallet and not to the numbers the backup flow reads, so each lock drops the backup of a wallet of that kind and says so.
/// Owner: app
#[test]
fn every_kind_number_make_a_new_wallet_writes_is_read_by_the_backup_flow() {
    let view = TestView::device();
    let cx = view.ctx();
    let mut written: Vec<u8> = faraday_create::NewKind::ALL
        .iter()
        .map(|k| k.code())
        .collect();
    written.push(faraday_create::OLD_SHARES_CODE);
    for code in 0..=u8::MAX {
        let (_, fx) = Wallets::start(&mut kept_again(code), &cx);
        let read = seen(fx).notes.is_empty();
        assert_eq!(read, written.contains(&code), "kind number {code}");
    }
}

/// Invariant: A message for the Bitcoin Core wallet import reaches it: a wallet file pressed in Files is the file the flow has chosen.
/// Regression: The composite left the import marked as not built, so a press on its page was dropped and no file was ever chosen.
/// Owner: app
#[test]
fn a_message_reaches_the_core_wallet_import() {
    let view =
        TestView::device().with_inbox_file("plain-wallet.dat", session::FileKind::CoreWallet);
    let cx = view.ctx();
    let mut state = Wallets::start(&mut Carried::empty(), &cx).0;
    assert!(!state.core_import.inner().file_chosen());
    let file = cx.view.session.inbox()[0].id;
    let press = Msg::CoreImport(FlowMsg::Own(faraday_core_import::Own::Press(
        faraday_core_import::Press::File(file),
    )));
    let _ = Wallets::update(&mut state, press, &cx);
    assert!(state.core_import.inner().file_chosen());
}

/// Invariant: The wallets area holds nothing of the Bitcoin Core wallet import after a lock: the file chosen is gone and the area reports none held.
/// Regression: The area's lock did not reach the import's state, so the chosen file stayed.
/// Owner: app
#[test]
fn a_lock_empties_the_core_wallet_import_in_the_wallets_area() {
    let view =
        TestView::device().with_inbox_file("plain-wallet.dat", session::FileKind::CoreWallet);
    let cx = view.ctx();
    let mut state = Wallets::start(&mut Carried::empty(), &cx).0;
    let file = cx.view.session.inbox()[0].id;
    let press = Msg::CoreImport(FlowMsg::Own(faraday_core_import::Own::Press(
        faraday_core_import::Press::File(file),
    )));
    let _ = Wallets::update(&mut state, press, &cx);
    assert!(state.holds().any());
    state.at_lock();
    assert!(!state.holds().any());
    assert!(!state.core_import.inner().file_chosen());
}

/// What Check an address's Address card draws in the field and under it, for `state`.
fn check_field(view: &TestView, state: &crate::State) -> (String, bool) {
    use faraday_organisms::content::Block;
    view.showing(|v, s| {
        faraday_present::ShowFlow::card(state.check.inner(), v, s)
            .0
            .iter()
            .find_map(|b| match b {
                Block::Field(f) | Block::AddressField(f) => {
                    Some((f.text.as_str().to_owned(), f.error.is_some()))
                }
                _ => None,
            })
            .expect("the Address card draws the field")
    })
}

/// Check an address's own message, as the area routes it.
fn check(m: faraday_addresses::CheckOwn) -> Msg {
    Msg::Check(faraday_kernel::FlowMsg::Own(m))
}

/// Invariant: A message for Check an address reaches it, and a scan it asked for opens it on the scanned text, checked at once.
/// Regression: The area left Check an address marked as not built, so a pasted address was dropped and a scan's answer went to no one.
/// Owner: app
#[test]
fn a_message_and_a_scan_reach_check_an_address() {
    let view = TestView::device();
    let cx = view.ctx();
    let mut state = Wallets::start(&mut Carried::empty(), &cx).0;
    let paste = |text: &str| check(faraday_addresses::CheckOwn::Pasted(SecretText::of(text)));
    let _ = Wallets::update(&mut state, paste("hello"), &cx);
    assert_eq!(check_field(&view, &state), ("hello".to_owned(), true));
    let ask = Msg::Asked(Ask::Scan(Asker::Check, faraday_kernel::ScanFor::Address));
    let _ = Wallets::update(&mut state, ask, &cx);
    let _ = Wallets::update(&mut state, Msg::Scanned(SecretText::of("scanned")), &cx);
    assert_eq!(check_field(&view, &state), ("scanned".to_owned(), true));
}

/// Invariant: Restore's Scan it asks for a wallet's scan, and the text scanned reaches Restore, whose description opens its slots.
/// Regression: The area dropped the scan Restore asked for, so a description scanned on Kind went to no one.
/// Owner: app
#[test]
fn a_scan_restore_asked_for_reaches_restore() {
    use faraday_kernel::StepFlow;
    let view = TestView::device();
    let cx = view.ctx();
    let mut state = Wallets::start(&mut Carried::empty(), &cx).0;
    let _ = Wallets::update(
        &mut state,
        Msg::Restore(FlowMsg::Own(faraday_restore::Own::Vault(
            faraday_present::vault_first::VaultPress::No,
        ))),
        &cx,
    );
    let scan_it = Msg::Restore(FlowMsg::Own(faraday_restore::Own::Scan));
    assert!(matches!(
        settle(&mut state, scan_it, &cx).as_slice(),
        [crate::Out::Scan(faraday_kernel::ScanFor::Wallet)]
    ));
    let description = "wpkh([9a6a2580/84h/0h/0h]xpub6EeqK2JLwngrHJEQ4X4iqrySZV9qU3TgwMgf6NStLZa37AfNiHTtTE9ji1F9YQDLArJMLy8sw3Q2samVj5VQQjaaUHr5z2Hz57NWHJCfh31/<0;1>/*)";
    let _ = settle(&mut state, Msg::Scanned(SecretText::of(description)), &cx);
    assert_eq!(
        StepFlow::at(state.restore.inner()),
        faraday_restore::Step::Seeds
    );
}

/// Invariant: A lock empties the field of Check an address the area holds, so a mistyped secret is not drawn or held after it.
/// Regression: The area's lock did not reach Check an address, so the text typed stayed in its field.
/// Owner: app
#[test]
fn a_lock_wipes_check_an_addresss_field() {
    let view = TestView::device();
    let cx = view.ctx();
    let mut state = Wallets::start(&mut Carried::empty(), &cx).0;
    let paste = check(faraday_addresses::CheckOwn::Pasted(SecretText::of("hello")));
    let _ = Wallets::update(&mut state, paste, &cx);
    assert!(state.holds().typed);
    state.at_lock();
    assert!(!state.holds().typed);
    assert_eq!(check_field(&view, &state).0, "");
}

/// The path Explore draws in its box, and whether it names a key at all.
fn explore_facts(view: &TestView, state: &crate::State) -> usize {
    view.showing(
        |v, s| match crate::present::body(state, crate::Page::Explore, v, s) {
            crate::Body::Explore(m) => m.items.len(),
            _ => panic!("Explore is the page"),
        },
    )
}

/// Invariant: A press on Explore reaches it through the area and a path is worked out for the key loaded, so the page draws more than its head; a lock leaves the page with no key on show.
/// Regression: The area left Explore marked as not built, so every press on it was dropped and the page stayed empty.
/// Owner: app
#[test]
fn a_message_reaches_explore() {
    let view = TestView::device()
        .with_selftest_passed()
        .with_key(faraday_testkit::TestSeed {
            name: "abandon",
            words: "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about",
        });
    let cx = view.ctx();
    let mut state = Wallets::start(&mut Carried::empty(), &cx).0;
    let before = explore_facts(&view, &state);
    let open = Msg::Addresses(faraday_addresses::Msg::Press(
        faraday_addresses::Press::Explore(faraday_addresses::ExplorePress::Page(
            faraday_addresses::Tab::Path,
        )),
    ));
    let _ = Wallets::update(&mut state, open, &cx);
    assert!(explore_facts(&view, &state) > before);
    let eye = Msg::Addresses(faraday_addresses::Msg::Press(
        faraday_addresses::Press::Explore(faraday_addresses::ExplorePress::Eye(
            faraday_addresses::Eye::Xprv,
        )),
    ));
    let outs = settle(&mut state, eye, &cx);
    let [crate::Out::Reveal(gate)] = outs.as_slice() else {
        panic!("the eye asks the device check: {outs:?}");
    };
    let _ = settle(&mut state, Msg::Cleared(*gate), &cx);
    assert!(state.holds().typed);
    state.at_lock();
    assert!(!state.holds().typed);
}

/// Invariant: Opening Explore through the area works its reading out for the key loaded, so the page draws more than its head; opening any other page starts nothing and Explore, opened with no key, still draws.
/// Regression: Nothing sent Explore its first message when the page opened, so it drew only its head until a press.
/// Owner: app
#[test]
fn opening_explore_works_its_reading_out() {
    let view = TestView::device()
        .with_selftest_passed()
        .with_key(faraday_testkit::TestSeed {
            name: "abandon",
            words: "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about",
        });
    let cx = view.ctx();
    let mut state = Wallets::start(&mut Carried::empty(), &cx).0;
    let before = explore_facts(&view, &state);
    let _ = Wallets::update(&mut state, Msg::Show(crate::Page::Wallets), &cx);
    assert_eq!(explore_facts(&view, &state), before);
    let _ = Wallets::update(&mut state, Msg::Show(crate::Page::Explore), &cx);
    assert!(explore_facts(&view, &state) > before);
    // With no key loaded Explore still draws what it has.
    let bare = TestView::device().with_selftest_passed();
    let cx = bare.ctx();
    let mut state = Wallets::start(&mut Carried::empty(), &cx).0;
    let _ = Wallets::update(&mut state, Msg::Show(crate::Page::Explore), &cx);
    assert!(explore_facts(&bare, &state) > 0);
}

/// Invariant: A find's Open the wallet in Check an address, pressed through the area, opens that wallet's page in the area.
/// Regression: The area dropped the addresses feature's open of a wallet, so Open the wallet did nothing.
/// Owner: app
#[test]
fn a_finds_open_wallet_reaches_the_wallets_page() {
    let kit = faraday_testkit::kits()
        .into_iter()
        .find(|k| k.id == "spending")
        .unwrap();
    let view = TestView::device_on(faraday_bip::keys::Network::Testnet)
        .with_selftest_passed()
        .with_loaded_wallet(kit);
    let cx = view.ctx();
    let wallet = &cx.view.session.wallets()[0];
    let first = wallet
        .policy
        .address_at(
            faraday_app_test::test_compute(),
            faraday_bip::keys::Network::Testnet,
            false,
            2,
        )
        .unwrap()
        .to_string();
    let mut state = Wallets::start(&mut Carried::empty(), &cx).0;
    let _ = Wallets::update(
        &mut state,
        check(faraday_addresses::CheckOwn::Pasted(SecretText::of(&first))),
        &cx,
    );
    let fx = faraday_app_test::seen(Wallets::update(
        &mut state,
        check(faraday_addresses::CheckOwn::Press(
            faraday_addresses::CheckPress::Way(faraday_addresses::Way::Open),
        )),
        &cx,
    ));
    let id = wallet.id;
    assert!(
        matches!(
            fx.thens.as_slice(),
            [Msg::Wallets(faraday_wallets::Msg::Press(faraday_wallets::Press::Open(w)))] if *w == id
        ),
        "the wallet's own page is opened by the wallets feature"
    );
}

/// Invariant: A key typed on Addresses' Check field, Core wallet's passphrase or the codex32 string of Back up reaches that feature's field through the wallets area, and a key on Explore reaches the field of the page it is on (the path's, the search's) and none on its address list.
/// Regression: The area had no arm for a typed key, then none for Explore, so its path and search could not be typed in on the device.
/// Owner: app
#[test]
fn a_key_typed_on_a_wallets_page_reaches_its_field() {
    let view = TestView::device();
    let cx = view.ctx();
    let typed_on = |page| {
        let mut state = Wallets::start(&mut Carried::empty(), &cx).0;
        let _ = Wallets::update(&mut state, Msg::Key(page, Key::Char('q')), &cx);
        state.holds().typed
    };
    assert!(typed_on(crate::Page::CheckAddress));
    assert!(typed_on(crate::Page::CoreWallet));
    assert!(!typed_on(crate::Page::WalletsStart));
    let on_tab = |tab, c| {
        use faraday_addresses::{ExplorePress, Press as P};
        let mut state = Wallets::start(&mut Carried::empty(), &cx).0;
        let press = P::Explore(ExplorePress::Page(tab));
        let _ = Wallets::update(
            &mut state,
            Msg::Addresses(faraday_addresses::Msg::Press(press)),
            &cx,
        );
        let _ = Wallets::update(
            &mut state,
            Msg::Key(crate::Page::Explore, Key::Char(c)),
            &cx,
        );
        state.holds().typed
    };
    assert!(on_tab(faraday_addresses::Tab::Path, '7'));
    assert!(on_tab(faraday_addresses::Tab::Find, 'q'));
    assert!(!on_tab(faraday_addresses::Tab::Addresses, '7'));
}

/// The Sweep sheet opened and its Scan pressed through the area; the ask that went up.
fn sweep_scan_asked(state: &mut State, cx: &faraday_kernel::Ctx<'_>) -> Vec<crate::Out> {
    for press in [
        faraday_seeds::Press::SweepOpen,
        faraday_seeds::Press::SweepScan,
    ] {
        let _ = settle(state, Msg::Seeds(faraday_seeds::Msg::Press(press)), cx);
    }
    settle(
        state,
        Msg::Seeds(faraday_seeds::Msg::Press(faraday_seeds::Press::SweepScan)),
        cx,
    )
}

/// Invariant: A private key the Sweep sheet's scan answers is swept: it reaches the sheet, which holds it until a lock takes it down; an answer for a scan another page asked for never reaches the sheet.
/// Regression: The area dropped every scan answer for the seeds' sheet, so a scanned WIF was never swept, or it fed the sheet the text another page's scan read.
/// Owner: app
#[test]
fn a_sweep_scans_wif_reaches_the_sheet_and_another_asks_answer_does_not() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = Wallets::start(&mut Carried::empty(), &cx).0;
    let outs = sweep_scan_asked(&mut state, &cx);
    assert!(matches!(
        outs.as_slice(),
        [crate::Out::Scan(faraday_kernel::ScanFor::Sweep)]
    ));
    assert!(!state.holds().typed);
    let _ = settle(&mut state, Msg::Scanned(SecretText::of(WIF)), &cx);
    assert!(state.holds().typed);
    state.at_lock();
    assert!(!state.holds().typed);
    // The newest ask is another page's: its answer is not the sheet's.
    let mut state = Wallets::start(&mut Carried::empty(), &cx).0;
    let _ = sweep_scan_asked(&mut state, &cx);
    let other = Msg::Asked(Ask::Scan(Asker::Restore, faraday_kernel::ScanFor::Key));
    let _ = settle(&mut state, other, &cx);
    let _ = settle(&mut state, Msg::Scanned(SecretText::of(WIF)), &cx);
    assert!(!state.holds().typed);
}

/// A message to the seeds' sheet, settled through the area.
fn to_seeds(state: &mut State, msg: faraday_seeds::Msg, cx: &faraday_kernel::Ctx<'_>) {
    let _ = settle(state, Msg::Seeds(msg), cx);
}

/// The Sweep sheet open with its Scan pressed, its answer not yet in.
fn sweep_scanning(state: &mut State, cx: &faraday_kernel::Ctx<'_>) {
    use faraday_seeds::{Msg as S, Press as P};
    to_seeds(state, S::Press(P::SweepOpen), cx);
    to_seeds(state, S::Press(P::SweepScan), cx);
}

/// The base64 text of `bytes`.
fn base64_of(bytes: &[u8]) -> String {
    const A: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for chunk in bytes.chunks(3) {
        let n = chunk
            .iter()
            .enumerate()
            .fold(0u32, |n, (i, b)| n | (u32::from(*b) << (16 - 8 * i)));
        for i in 0..4 {
            if i <= chunk.len() {
                out.push(char::from(A[((n >> (18 - 6 * i)) & 63) as usize]));
            } else {
                out.push('=');
            }
        }
    }
    out
}

/// A PSBT, as base64 text, that spends the native address of the key the sheet holds.
fn sweep_psbt_text(state: &State) -> String {
    base64_of(&sweep_psbt(state))
}

/// A PSBT, as its binary bytes, that spends the native address of the key the sheet holds.
fn sweep_psbt(state: &State) -> Vec<u8> {
    use faraday_bip::bitcoin::{self, Address, address::NetworkUnchecked};
    let script_of = |a: &str| {
        a.parse::<Address<NetworkUnchecked>>()
            .map(|a| a.assume_checked().script_pubkey())
            .unwrap_or_default()
    };
    let native = state
        .seeds
        .sweep()
        .sheet()
        .and_then(|s| s.addresses().get(1).map(|(_, a, _)| a.to_string()))
        .unwrap_or_default();
    let tx = bitcoin::Transaction {
        version: bitcoin::transaction::Version::TWO,
        lock_time: bitcoin::absolute::LockTime::ZERO,
        input: vec![bitcoin::TxIn {
            previous_output: bitcoin::OutPoint {
                txid: bitcoin::Txid::from_raw_hash(bitcoin::hashes::Hash::all_zeros()),
                vout: 0,
            },
            script_sig: bitcoin::ScriptBuf::new(),
            sequence: bitcoin::Sequence::MAX,
            witness: bitcoin::Witness::new(),
        }],
        output: vec![bitcoin::TxOut {
            value: bitcoin::Amount::from_sat(99_000),
            script_pubkey: script_of("bc1qar0srrr7xfkvy5l643lydnw9re59gtzzwf5mdq"),
        }],
    };
    let mut psbt = bitcoin::Psbt::from_unsigned_tx(tx).unwrap_or_else(|_| unreachable!());
    psbt.inputs[0].witness_utxo = Some(bitcoin::TxOut {
        value: bitcoin::Amount::from_sat(100_000),
        script_pubkey: script_of(&native),
    });
    psbt.serialize()
}

/// Invariant: A PSBT scanned for the Sweep sheet that holds a key opens its review, so the sweep can be signed.
/// Regression: The area sent the Sweep scan's answer as Home's scan, which drops a PSBT, so a scanned key could be taken and the PSBT that spends it never opened a review.
/// Owner: app
#[test]
fn a_psbt_scanned_for_a_sweep_that_holds_a_key_opens_its_review() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = Wallets::start(&mut Carried::empty(), &cx).0;
    sweep_scanning(&mut state, &cx);
    let _ = settle(&mut state, Msg::Scanned(SecretText::of(WIF)), &cx);
    assert!(state.seeds.sweep().sheet().is_some_and(|s| s.has_key()));
    to_seeds(
        &mut state,
        faraday_seeds::Msg::Press(faraday_seeds::Press::SweepScan),
        &cx,
    );
    let psbt = sweep_psbt_text(&state);
    let _ = settle(&mut state, Msg::Scanned(SecretText::of(&psbt)), &cx);
    assert!(
        state
            .seeds
            .sweep()
            .sheet()
            .is_some_and(|s| s.review().is_some()),
        "the review opens"
    );
}

/// Invariant: A binary PSBT code scanned for the Sweep sheet that holds a key opens its review, as its base64 text does; one read for a scan another page asked for never reaches the sheet.
/// Regression: Only a base64 PSBT reached the sheet, so a wallet that shows its PSBT as a binary code could not be swept; or a binary code fed the sheet another page's scan.
/// Owner: app
#[test]
fn a_binary_psbt_scanned_for_a_sweep_opens_its_review_and_another_asks_does_not() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let reviewed = |state: &State| {
        state
            .seeds
            .sweep()
            .sheet()
            .is_some_and(|s| s.review().is_some())
    };
    for other in [false, true] {
        let mut state = Wallets::start(&mut Carried::empty(), &cx).0;
        sweep_scanning(&mut state, &cx);
        let _ = settle(&mut state, Msg::Scanned(SecretText::of(WIF)), &cx);
        to_seeds(
            &mut state,
            faraday_seeds::Msg::Press(faraday_seeds::Press::SweepScan),
            &cx,
        );
        if other {
            let ask = Msg::Asked(Ask::Scan(Asker::Restore, faraday_kernel::ScanFor::Key));
            let _ = settle(&mut state, ask, &cx);
        }
        let code = faraday_port::bytes::Bytes::new(sweep_psbt(&state));
        let _ = settle(&mut state, Msg::ScannedCode(code), &cx);
        assert_eq!(reviewed(&state), !other, "another page's ask: {other}");
    }
}

/// Invariant: Cancel on the Sweep sheet's scan ends the sheet's wait: it no longer scans, and a code that comes after is not taken.
/// Regression: No composite told the sheet its scanner had closed, so it kept waiting and a stray code after Cancel opened a review the person never scanned.
/// Owner: app
#[test]
fn a_cancelled_sweep_scan_ends_the_sheets_wait() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = Wallets::start(&mut Carried::empty(), &cx).0;
    sweep_scanning(&mut state, &cx);
    assert!(state.seeds.sweep().sheet().is_some_and(|s| s.scanning()));
    let _ = settle(&mut state, Msg::ScanClosed, &cx);
    assert!(state.seeds.sweep().sheet().is_some_and(|s| !s.scanning()));
    let _ = settle(&mut state, Msg::Scanned(SecretText::of(WIF)), &cx);
    assert!(!state.holds().typed, "the late key is not taken");
}

/// Invariant: A scanned private key the Sweep sheet refuses leaves the sheet as it was: it stays open, with what was typed in it and no key.
/// Regression: The area sent the Sweep scan's answer as Home's scan, so a refused key closed the sheet the person was on.
/// Owner: app
#[test]
fn a_refused_scanned_key_leaves_the_sweep_sheet_as_it_was() {
    use faraday_bip::bitcoin::base58;
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = Wallets::start(&mut Carried::empty(), &cx).0;
    to_seeds(
        &mut state,
        faraday_seeds::Msg::Press(faraday_seeds::Press::SweepOpen),
        &cx,
    );
    for c in "abc".chars() {
        to_seeds(&mut state, faraday_seeds::Msg::Key(Key::Char(c)), &cx);
    }
    to_seeds(
        &mut state,
        faraday_seeds::Msg::Press(faraday_seeds::Press::SweepScan),
        &cx,
    );
    let mut data = vec![0xef];
    data.extend_from_slice(&[1; 32]);
    data.push(1);
    let test_key = base58::encode_check(&data);
    let _ = settle(&mut state, Msg::Scanned(SecretText::of(&test_key)), &cx);
    let sheet = state.seeds.sweep().sheet();
    assert!(sheet.is_some_and(|s| !s.has_key() && s.typed_count() == 3 && s.typing()));
}

/// Every message `msg` sends on, run through the area as the runtime runs them: what the area
/// told its parent.
fn sent(state: &mut State, msg: Msg, cx: &faraday_kernel::Ctx<'_>) -> Vec<crate::Out> {
    let mut outs = Vec::new();
    let mut waiting = vec![msg];
    while let Some(msg) = waiting.pop() {
        let fx = seen(Wallets::update(state, msg, cx));
        waiting.extend(fx.thens);
        outs.extend(fx.outs);
    }
    outs
}

/// Invariant: The wallets area gives Back up's copy item the device check's answer to its own ask, which shows the seed, and the bytes of a scanned code that is no text, so a Compact SeedQR of the seed matches Scan my copy and is not asked again, where another seed's is.
/// Regression: The area handed Back up only the codex32 item's answer, or dropped every code that is no text for every child but the seeds, so a drawn Compact SeedQR could never match.
/// Owner: app
#[test]
fn back_ups_copy_item_takes_its_answer_and_a_scanned_compact_seedqr() {
    use faraday_backup::Own;
    use faraday_backup::board::{BoardPress, Thing, Zone};
    let camera = faraday_port::camera::CameraInfo {
        id: faraday_port::camera::CameraId(faraday_port::Text::of("cam")),
        name: faraday_port::Text::of("Camera"),
    };
    let view = TestView::device().with_cameras(vec![camera]);
    let held = spending();
    let mut cx = view.ctx();
    cx.view.session = &held;
    cx.view.mode.network = Network::Testnet;
    let mut state = Wallets::start(&mut Carried::empty(), &cx).0;
    for m in [
        begin(),
        own(Own::Board(BoardPress::Customize)),
        own(Own::Board(BoardPress::Form(
            Zone::Paper(0),
            Thing::Seed(0),
            1,
        ))),
        checklist(),
        own(Own::Open(faraday_plan::Item::Templates)),
        own(Own::Next(faraday_plan::Item::Templates)),
    ] {
        let _ = sent(&mut state, m, &cx);
    }
    // Show the seed: the device check's answer reaches the copy item, which shows it.
    let outs = sent(&mut state, own(Own::CopyShow), &cx);
    let [crate::Out::Reveal(gate)] = outs.as_slice() else {
        panic!("Show the seed asks the device check: {}", outs.len());
    };
    assert!(!state.holds().typed);
    let _ = sent(&mut state, Msg::Cleared(*gate), &cx);
    assert!(state.holds().typed, "the answer shows the seed");
    let _ = sent(&mut state, own(Own::CopyShow), &cx);
    assert!(!state.holds().typed, "Hide the seed puts it away");

    // Scan my copy, read as a code that is no text.
    let scan = |state: &mut State, hex: &str| {
        let outs = sent(state, own(Own::CopyScan), &cx);
        assert!(matches!(outs.as_slice(), [crate::Out::Scan(_)]));
        let bytes = (0..hex.len())
            .step_by(2)
            .map(|k| u8::from_str_radix(&hex[k..k + 2], 16).expect("hex"))
            .collect();
        let _ = sent(
            state,
            Msg::ScannedCode(faraday_port::bytes::Bytes::new(bytes)),
            &cx,
        );
    };
    // "zebra" twenty-four times, as a Compact SeedQR: another seed's.
    scan(
        &mut state,
        "ff9ff3fe7fcff9ff3fe7fcff9ff3fe7fcff9ff3fe7fcff9ff3fe7fcff9ff3fe7",
    );
    // "bacon" twenty-four times (BIP-39 word 138), the test seed's own.
    scan(
        &mut state,
        "1142284508a1142284508a1142284508a1142284508a1142284508a114228450",
    );
    let outs = sent(&mut state, own(Own::CopyScan), &cx);
    assert!(
        outs.is_empty(),
        "the Compact SeedQR matched: Scan my copy is not asked again"
    );
}
