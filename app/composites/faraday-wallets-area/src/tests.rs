//! What the wallets area does with a child that is not built.

use faraday_app_test::{TestView, seen, test_compute};
use faraday_bip::keys::Network;
use faraday_bip::policy::WalletPolicy;
use faraday_kernel::session::{self, WalletSource, WalletView};
use faraday_kernel::{AtLock, Carried, Edits, Feature, FlowMsg, Notice, WalletId};
use faraday_keys::Keys;
use faraday_text::Text;
use faraday_text::secret::SecretText;

use crate::{Msg, Wallets, over};

/// Invariant: A message to a child of the wallets area that is not built is answered with nothing, so a press or a stray message never reaches a stub's `todo!()`.
/// Regression: the composite routed every message to its child, and a message to Create a wallet panicked in its stub update.
/// Owner: app
#[test]
fn a_message_to_a_child_that_is_not_built_does_nothing() {
    let view = TestView::device();
    let cx = view.ctx();
    let mut state = Wallets::start(&mut Carried::empty(), &cx).0;
    let fx = Wallets::update(&mut state, Msg::Create(FlowMsg::Forward), &cx);
    assert!(seen(fx).order.is_empty());
    assert!(Wallets::refuses(&state, &Msg::Create(FlowMsg::Forward), &cx.view).is_none());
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
    let mut keys = Keys::on(Network::Testnet);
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
    assert!(!state.holds().any());
    assert!(Wallets::refuses(&state, &checklist(), &cx.view).is_some());
}

/// Invariant: A message for Restore reaches it: a kind pressed moves the flow to its next step.
/// Regression: The composite leaves Restore marked as not built, so a press on its page is dropped and the page stays on Kind.
/// Owner: app
#[test]
fn a_message_reaches_restore() {
    use faraday_kernel::StepFlow;
    let view = TestView::device();
    let cx = view.ctx();
    let mut state = Wallets::start(&mut Carried::empty(), &cx).0;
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

/// Invariant: A lock wipes what Restore has in hand: the kind chosen and the step it is on.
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
        Msg::Restore(FlowMsg::Own(faraday_restore::Own::Kind(0))),
        &cx,
    );
    assert!(state.restore.inner().begun());
    state.at_lock();
    assert!(!state.restore.inner().begun());
    assert_eq!(state.restore.inner().at(), faraday_restore::Step::Kind);
}

/// How many sheets the area draws over its page.
fn sheets(view: &TestView, state: &crate::State) -> usize {
    view.showing(|v, s| over(state, v, s).len())
}

/// A mainnet private key in wallet import format, the key of 1.
const WIF: &str = "KwDiBf89QgGbjEhKnhXJuH7LrciVrZi3qYjgd9M7rFU73sVHnoWn";

/// Invariant: A message to the seeds reaches the seeds and the sheet it opens is drawn over the page, so a private key a person scans or a card reads brings the Sweep sheet up.
/// Regression: The seeds' line was not marked built, so its messages were dropped and no seed sheet ever came up.
/// Owner: app
#[test]
fn a_message_to_the_seeds_brings_up_their_sheet() {
    let view = TestView::device();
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
/// Regression: The wallets area did not pass a lock to the seeds, and the swept key stayed in its sheet.
/// Owner: app
#[test]
fn a_lock_takes_the_sweep_sheet_down() {
    let view = TestView::device();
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
