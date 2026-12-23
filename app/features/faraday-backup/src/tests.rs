//! Back up's checklist, by what a person doing a wallet's backup would notice.
//!
//! Time (`docs/spec/07-tests.md` §1.4, W5), for every test of this crate: one over 0.1 s in the
//! debug build pays for the seeds loaded (their key stretching), the test kit's wallets derived, an
//! old set or a Krux code really sealed, or a page really drawn. A step that is not about the
//! drawing reads the page's model.

use faraday_app_test::{TestView, seen, test_compute, with_show};
use faraday_bip::keys::Network;
use faraday_bip::policy::WalletPolicy;
use faraday_kernel::session::{self, WalletSource, WalletView};
use faraday_kernel::shared;
use faraday_kernel::{AtLock, Carried, Ctx, Edits, Ending, Notice, StepFlow, WalletId};
use faraday_keys::Keys;
use faraday_plan::{At, Item};
use faraday_text::Text;
use faraday_vault::xor::XorFacts;

use crate::{BackUp, From, Out, Own, Press, Refusal, Step};

mod back_up_key;
mod codex32_set;
// The Krux code on Paper presses the container's Continue, as the quick paper backup's tests do.
mod files_made;
mod files_on_sticks;
mod handover;
mod held_in_part;
#[cfg(test)]
mod kef_options;
#[cfg(test)]
mod kef_paper;
#[cfg(test)]
mod kef_sample;
mod lock_over_other_order;
mod marks_kept;
#[cfg(test)]
mod old_part_destroyed;
#[cfg(test)]
mod old_part_stale_press;
#[cfg(test)]
mod old_part_still_kept;
#[cfg(test)]
mod old_part_whole_line;
#[cfg(test)]
mod old_share_destroyed;
#[cfg(test)]
mod old_support;
mod paper_only_words_alone;
mod plain_on_sticks;
mod plan_of_the_flow;
mod plans_differ;
#[cfg(test)]
mod strings_and_codes_on_sticks;
// The quick paper backup's tests press the container's Continue: each file is a test file of its
// own to the layer lints, as the crate's `#[cfg(test)]` modules are.
#[cfg(test)]
mod quick_begin;
#[cfg(test)]
mod quick_board;
#[cfg(test)]
mod quick_check_back;
#[cfg(test)]
mod quick_end_card;
#[cfg(test)]
mod quick_kef;
#[cfg(test)]
mod quick_kef_refused;
#[cfg(test)]
mod quick_match;
#[cfg(test)]
mod quick_resume;
#[cfg(test)]
mod quick_support;
#[cfg(test)]
mod quick_wrote_refused;
mod release_on_paper;
mod vault_bars;

/// What the session holds: its keys and its wallets, which `TestView` leaves empty.
pub(crate) struct Held {
    keys: Keys,
    wallets: Vec<WalletView>,
    /// The key held for its backup, if any: its fingerprint.
    held_key: Option<faraday_bip::keys::Fingerprint>,
    waiting: Vec<session::WaitingItem>,
    name: Text,
    outbox: Vec<session::FileView>,
    /// The Outbox's files whose bytes a test tells, by their SHA-256.
    shas: Vec<(faraday_kernel::FileId, [u8; 32])>,
}

impl Held {
    /// The first key, loaded under the handle `KeyId::minted(0)`.
    pub(crate) fn with_first_key(mut self) -> Held {
        self.held_key = self.keys.all().next().map(|k| k.fingerprint);
        self
    }

    /// The files of the Outbox, each by its number and name: the same number is the same file.
    pub(crate) fn put_out(&mut self, files: &[(u32, &str)]) {
        let file = |&(id, name): &(u32, &str)| session::FileView {
            id: faraday_kernel::FileId::minted(id),
            name: Text::of(name),
            kind: session::FileKind::Other,
            secret: false,
        };
        self.outbox = files.iter().map(file).collect();
    }

    /// As [`Held::put_out`], each file with the SHA-256 of its bytes.
    pub(crate) fn put_out_as(&mut self, files: &[(u32, &str, [u8; 32])]) {
        let named: Vec<_> = files.iter().map(|&(id, name, _)| (id, name)).collect();
        self.put_out(&named);
        let sha = |&(id, _, sha): &(u32, &str, _)| (faraday_kernel::FileId::minted(id), sha);
        self.shas = files.iter().map(sha).collect();
    }

    /// The first wallet given another name.
    pub(crate) fn rename_wallet(&mut self, name: &str) {
        self.wallets[0].name = Text::of(name);
    }

    /// The session's keys.
    pub(crate) fn keys_ref(&self) -> &Keys {
        &self.keys
    }

    /// The session's wallets.
    pub(crate) fn wallets_ref(&self) -> &[WalletView] {
        &self.wallets
    }

    /// The session's keys, to load or remove one as a stick's pull would.
    pub(crate) fn keys_mut(&mut self) -> &mut Keys {
        &mut self.keys
    }

    pub(crate) fn of(keys: Keys, wallets: Vec<WalletView>) -> Held {
        Held {
            keys,
            wallets,
            held_key: None,
            waiting: Vec::new(),
            name: Text::of("Key"),
            outbox: Vec::new(),
            shas: Vec::new(),
        }
    }
}

impl session::Read for Held {
    fn keys(&self) -> &Keys {
        &self.keys
    }
    fn key(&self, _id: faraday_kernel::KeyId) -> Option<session::KeyView<'_>> {
        self.held_key.map(|fingerprint| session::KeyView {
            fingerprint,
            name: &self.name,
            held: true,
            sample: false,
            made_online: false,
        })
    }
    fn key_ids(&self) -> Vec<faraday_kernel::KeyId> {
        self.held_key
            .map(|_| vec![faraday_kernel::KeyId::minted(0)])
            .unwrap_or_default()
    }
    fn wallets(&self) -> &[WalletView] {
        &self.wallets
    }
    fn wallet(&self, id: WalletId) -> Option<&WalletView> {
        self.wallets.iter().find(|w| w.id == id)
    }
    fn waiting(&self) -> &[session::WaitingItem] {
        &self.waiting
    }
    fn inbox(&self) -> &[session::FileView] {
        &[]
    }
    fn outbox(&self) -> &[session::FileView] {
        &self.outbox
    }
    /// A file's hash says which file it is.
    fn file_sha(&self, id: faraday_kernel::FileId) -> Option<[u8; 32]> {
        let at = self.outbox.iter().position(|f| f.id == id)?;
        let told = self.shas.iter().find(|(f, _)| *f == id);
        Some(told.map_or([at as u8 + 1; 32], |(_, sha)| *sha))
    }
    fn seeded(&self) -> bool {
        false
    }
    fn edits(&self) -> Edits {
        Edits::NONE
    }
}

/// The wallet `name` of the test kit, over the first test seed's key (loaded, or not), the
/// first one given a Seed XOR set of `parts` parts when it is.
pub(crate) fn held(name: &str, load: bool, parts: usize) -> Held {
    let c = test_compute();
    let mut keys = Keys::on(Network::Testnet, true);
    let seeds = faraday_testkit::test_seeds();
    if load {
        for s in seeds {
            assert!(keys.add_words(c, s.words, s.name, None).is_ok());
        }
        if parts > 0 {
            let facts = XorFacts {
                parts: (0..parts).map(|j| [9, 9, 9, j as u8]).collect(),
            };
            assert!(keys.set_xor(0, Some(facts)));
        }
    }
    let kit = faraday_testkit::kits().into_iter().find(|k| k.name == name);
    let Some(kit) = kit else {
        return Held::of(keys, Vec::new());
    };
    Held::of(
        keys,
        vec![wallet_of(kit.name, &kit.descriptor, Network::Testnet)],
    )
}

/// A context over `held` in place of the empty session of the test view, in the mode of the
/// network the session's keys are on: a session's keys are on its mode's network, so no other
/// pairing is a state the product reaches.
pub(crate) fn on<'a>(view: &'a TestView, held: &'a Held) -> Ctx<'a> {
    let mut cx = view.ctx();
    cx.view.session = held;
    cx.view.mode.network = held.keys.network();
    cx
}

/// The wallet `name` of `descriptor`, as the session holds one made here.
pub(crate) fn wallet_of(name: &str, descriptor: &str, network: Network) -> WalletView {
    WalletView {
        id: WalletId::minted(0),
        name: Text::of(name),
        policy: WalletPolicy::parse_any(test_compute(), descriptor).expect("a wallet"),
        source: WalletSource::Made,
        checked: true,
        network,
        ticks: Vec::new(),
    }
}

/// The first test seed's single-key native SegWit wallet on Mainnet, at the standard account.
fn mainnet_spending(path: &str) -> Held {
    let c = test_compute();
    let mut keys = Keys::on(Network::Mainnet, true);
    for s in faraday_testkit::test_seeds() {
        assert!(keys.add_words(c, s.words, s.name, None).is_ok());
    }
    let fp = keys.all().next().map(|k| k.fingerprint);
    let derivation: faraday_bip::bitcoin::bip32::DerivationPath = path.parse().expect("a path");
    let xpub = keys
        .xpub_at(c, 0, &derivation)
        .expect("the first key's xpub");
    let origin = path.trim_start_matches("m/").replace('\'', "h");
    let descriptor = format!("wpkh([{}/{origin}]{xpub}/<0;1>/*)", fp.expect("a key"));
    Held::of(
        keys,
        vec![wallet_of("Spending", &descriptor, Network::Mainnet)],
    )
}

/// A message routed to the backup as the runner routes it, a refused one not reaching it.
pub(crate) fn tell(state: &mut Run, cx: &Ctx<'_>, m: Own) -> Seen {
    let m = faraday_kernel::FlowMsg::Own(m);
    seen(faraday_kernel::route::<BackUp>(state, m, cx))
}

/// Continue, as the button and Enter press it.
pub(crate) fn go_on(state: &mut Run, cx: &Ctx<'_>) -> Seen {
    press_bar(state, cx, Pressing::continue_hit())
}

/// Why `m` is refused, none where it is taken: it is routed too, and stopped at the gate exactly
/// where it is refused.
pub(crate) fn refused(state: &mut Run, cx: &Ctx<'_>, m: impl Fn() -> Own) -> Option<Refusal> {
    let why = state.inner().refuses(&m(), &cx.view);
    assert_eq!(
        tell(state, cx, m()).refused.len(),
        usize::from(why.is_some())
    );
    why
}

/// Why Continue is refused as it is drawn now.
pub(crate) fn stopped(state: &Run, cx: &Ctx<'_>) -> Option<Refusal> {
    match state.inner().onward(&cx.view) {
        faraday_kernel::Onward::Refused(why) => Some(why),
        _ => None,
    }
}

/// What the session says changed.
pub(crate) fn notice(state: &mut Run, cx: &Ctx<'_>, what: session::Changed) -> Seen {
    use faraday_kernel::Feature;
    let what = shared::Changed::Session(what);
    seen(<BackUp as Feature>::notice(
        state,
        &Notice::Shared(&what),
        cx,
    ))
}

/// The items Your choices reads as done.
pub(crate) fn ticked(state: &Run) -> Vec<Item> {
    let list = items(state.inner()).into_iter();
    list.filter(|i| is_done(state, *i)).collect()
}

/// Whether Your choices reads `item` as done.
pub(crate) fn is_done(state: &Run, item: Item) -> bool {
    use crate::{Answer, ItemState};
    let answer = state.inner().answer(Step::Item(item));
    matches!(answer, Some(Answer::Item(ItemState::Done)))
}

/// The first test wallet's backup begun from its page, on its plan.
pub(crate) fn begun_run(cx: &Ctx<'_>) -> Run {
    use faraday_kernel::Feature;
    let (mut state, _) = <BackUp as Feature>::start(&mut Carried::empty(), cx);
    let begin = Own::Begin {
        wallet: WalletId::minted(0),
        from: From::Wallet,
    };
    let _ = tell(&mut state, cx, begin);
    assert_eq!(state.inner().at(), Step::Plan);
    state
}

/// The first test wallet's backup begun over an open vault that keeps its plan, which is the
/// standing one with `change` made to it.
pub(crate) fn planned_run(held: &Held, change: impl FnOnce(&mut faraday_plan::Answers)) -> Run {
    let mut answers = begun_run(&on(&TestView::device(), held))
        .inner()
        .answers()
        .clone();
    change(&mut answers);
    let kept = crate::tests_plan::shelf(&held.wallets[0].policy, &answers);
    let view = TestView::device()
        .with_selftest_passed()
        .with_vaults(Box::new(kept));
    let state = begun_run(&on(&view, held));
    assert_eq!(state.inner().answers().wallet, answers.wallet);
    assert_eq!(state.inner().answers().seeds, answers.seeds);
    state
}

fn items(flow: &BackUp) -> Vec<Item> {
    flow.rows().iter().map(|r| r.item).collect()
}

/// Invariant: An item that waits on one before it that is not done opens by no press, and says which it waits for; once the one before is done it opens.
/// Regression: Every item of the checklist was open from the start, so the Seed XOR parts or the vault could be done before the blank templates.
/// Owner: app
#[test]
fn an_item_waiting_on_an_undone_one_takes_no_press_and_says_what_it_waits_for() {
    let view = TestView::device();
    let held = held("Spending", true, 0);
    let cx = on(&view, &held);
    let mut state = checklist_run(&cx);
    let list = items(state.inner());
    assert_eq!(list[..2], [Item::Templates, Item::Copy(0)]);
    let waits = |why: Option<Refusal>| matches!(why, Some(Refusal::Waits(t)) if t.kind == crate::Kind::Templates);
    assert!(waits(refused(&mut state, &cx, || Own::Open(list[1]))));
    assert_eq!(state.inner().at(), Step::Checklist);
    // Each is drawn so too: the first takes its press, the second none.
    let rows = drawn(&state, &cx, false).1;
    assert!(rows.contains(&Pressing::Own(Press::Open(list[0]))));
    assert!(!rows.contains(&Pressing::Own(Press::Open(list[1]))));
    // The templates are done by their own press, which opens the next item.
    let _ = press_drawn(&mut state, &cx, false, Pressing::Own(Press::Open(list[0])));
    let _ = press_drawn(&mut state, &cx, false, Pressing::continue_hit());
    assert!(is_done(&state, list[0]));
    assert_eq!(state.inner().at(), Step::Item(list[1]));
}

/// Invariant: Past a copy the person goes on only once it is checked: its Continue opens the check, and leaves the item to do.
/// Regression: Continue on a copy not yet checked moved on to the next item, so a seed was left without a checked copy.
/// Owner: app
#[test]
fn on_past_a_copy_needs_it_checked() {
    let view = TestView::device();
    let held = held("Spending", true, 0);
    let cx = on(&view, &held);
    let mut state = checklist_run(&cx);
    let _ = tell(&mut state, &cx, Own::Next(Item::Templates));
    let copy = Item::Copy(0);
    for _ in 0..2 {
        assert_eq!(state.inner().at(), Step::Item(copy));
        assert!(!is_done(&state, copy));
        assert!(matches!(
            refused(&mut state, &cx, || Own::Next(copy)),
            Some(Refusal::NotDone)
        ));
        let _ = go_on(&mut state, &cx);
    }
    let _ = tell(&mut state, &cx, Own::Copied { seed: 0 });
    let _ = go_on(&mut state, &cx);
    assert_ne!(state.inner().at(), Step::Item(copy));
}

/// Invariant: The checklist ends the backup only when every item is done: with one left Done ends nothing, and with all done it ends the flow as Finished, naming where the backup was begun from.
/// Regression: Done on the checklist ended the backup with items left.
/// Owner: app
#[test]
fn the_backup_ends_only_when_every_item_is_done() {
    let view = TestView::device();
    let held = held("Spending", true, 0);
    let cx = on(&view, &held);
    // A plan of the words on paper and the description nowhere, whose items are all done here.
    let mut state = planned_run(&held, |a| a.wallet = [false; 4]);
    let _ = go_on(&mut state, &cx);
    let steps = [
        (Item::Templates, Own::Next(Item::Templates)),
        (Item::Copy(0), Own::Copied { seed: 0 }),
        (Item::Envelopes, Own::Next(Item::Envelopes)),
    ];
    assert_eq!(items(state.inner()), steps.each_ref().map(|s| s.0));
    for (item, done) in steps {
        assert!(go_on(&mut state, &cx).outs.is_empty(), "{item:?} is left");
        assert_eq!(state.inner().at(), Step::Checklist);
        let _ = tell(&mut state, &cx, Own::Open(item));
        let _ = tell(&mut state, &cx, done);
        if state.inner().at() != Step::Checklist {
            let _ = press_bar(&mut state, &cx, Pressing::Back);
        }
    }
    let outs = go_on(&mut state, &cx).outs;
    assert!(matches!(outs.as_slice(), [Out::Finished(From::Wallet)]));
}

/// Invariant: A key with no set of Seed XOR parts takes its first set into the plan, and the Seed XOR item is done only when every part of the set was typed back.
/// Regression: The item read as done after the first part, leaving the other parts unchecked.
/// Owner: app
#[test]
fn the_seed_xor_item_is_done_when_every_part_is_typed_back() {
    let view = TestView::device();
    let held = held("Spending", true, 0);
    let cx = on(&view, &held);
    let mut state = begun_run(&cx);
    let made = Own::PartsMade {
        seed: 0,
        parts: vec![[1, 1, 1, 1], [2, 2, 2, 2]],
    };
    let _ = tell(&mut state, &cx, made);
    let _ = go_on(&mut state, &cx);
    assert!(items(state.inner()).contains(&Item::Parts(0)));
    for part in [0, 1] {
        assert!(!is_done(&state, Item::Parts(0)));
        let _ = tell(&mut state, &cx, Own::PartChecked { seed: 0, part });
    }
    assert!(is_done(&state, Item::Parts(0)));
}

/// Invariant: A plan that keeps a seed nowhere is not made into a checklist.
/// Regression: The checklist was made for a plan that kept no copy of a key made here.
/// Owner: app
#[test]
fn a_plan_that_keeps_a_seed_nowhere_makes_no_checklist() {
    kept_nowhere("Spending", |a| a.seeds = [false; 4]);
}

/// On test wallet `name`, a plan changed by `leave_out` makes no checklist, by Make the checklist
/// or by Continue, and says a thing is kept nowhere; as it was it makes one.
fn kept_nowhere(name: &str, leave_out: fn(&mut faraday_plan::Answers)) {
    let view = TestView::device();
    let held = held(name, true, 0);
    let cx = on(&view, &held);
    assert!(stopped(&begun_run(&cx), &cx).is_none());
    let mut state = planned_run(&held, leave_out);
    let nowhere = |why| matches!(why, Some(Refusal::KeptNowhere(_)));
    assert!(nowhere(stopped(&state, &cx)));
    assert!(nowhere(refused(&mut state, &cx, || Own::Checklist)));
    let _ = go_on(&mut state, &cx);
    assert_eq!(state.inner().at(), Step::Plan);
}

/// Invariant: A wallet of several keys whose description is kept nowhere is not made into a checklist, and the plan names why.
/// Regression: A 2-of-3 wallet with no copy of its description and no share of it was offered Make the checklist, and the plan gave no reason (main 6007cfeb7).
/// Owner: app
#[test]
fn a_plan_that_keeps_the_description_nowhere_makes_no_checklist() {
    kept_nowhere("Savings", |a| a.wallet = [false; 4]);
}

/// Invariant: A backup of a wallet that is not loaded is refused; a wallet that goes ends the backup in progress, and a Make the checklist or Done pressed on the frame before it went makes nothing and finishes nothing.
/// Regression: A Make the checklist press from a frame before the wallet went made a checklist of no rows, and Done then ended the backup as Finished, a backup never done.
/// Owner: app
#[test]
fn a_wallet_that_is_not_loaded_is_refused_and_one_that_goes_ends_the_backup() {
    let view = TestView::device();
    let held = held("Spending", true, 0);
    let cx = on(&view, &held);
    let no_wallet = |why| matches!(why, Some(Refusal::NoWallet));
    let mut state = begun_run(&cx);
    let other = || Own::Begin {
        wallet: WalletId::minted(7),
        from: From::Wallet,
    };
    assert!(no_wallet(refused(&mut state, &cx, other)));
    let _ = go_on(&mut state, &cx);
    let went = session::Changed::WalletGone(WalletId::minted(0));
    let out = notice(&mut state, &cx, went).outs;
    assert!(matches!(out.as_slice(), [Out::Leave(Ending::Left)]));
    assert!(no_wallet(refused(&mut state, &cx, || Own::Checklist)));
    assert!(no_wallet(stopped(&state, &cx)));
    assert!(go_on(&mut state, &cx).outs.is_empty());
    assert_eq!(state.inner().at(), Step::Plan);
}

/// The Savings wallet's checklist, its description kept by the watch-only software alone (a wallet
/// of several keys with it kept nowhere has no checklist).
fn software_alone(held: &Held, cx: &Ctx<'_>) -> Run {
    let mut state = planned_run(held, |a| a.wallet = [false, false, true, false]);
    let _ = go_on(&mut state, cx);
    assert_eq!(state.inner().at(), Step::Checklist);
    state
}

/// Invariant: A key that goes closes the open item, and a press for an item addressed by what it is does nothing once the rows have changed.
/// Regression: Rows were addressed by place, so after a key went a press from the old frame marked the envelopes done from another item's card, and the open item stayed open under another.
/// Owner: app
#[test]
fn a_key_that_goes_closes_the_open_item_and_a_stale_press_marks_nothing() {
    let view = TestView::device();
    let mut held = held("Savings", true, 0);
    let mut state = {
        let cx = on(&view, &held);
        let mut state = software_alone(&held, &cx);
        let _ = tell(&mut state, &cx, Own::Next(Item::Templates));
        let _ = tell(&mut state, &cx, Own::Copied { seed: 0 });
        let _ = tell(&mut state, &cx, Own::Next(Item::Copy(0)));
        assert_eq!(state.inner().at(), Step::Item(Item::Copy(1)));
        state
    };
    // The first seed's key goes: its copy is no longer listed.
    held.keys.remove(0);
    let cx = on(&view, &held);
    let gone = session::Changed::KeyGone(faraday_kernel::KeyId::minted(0));
    let _ = notice(&mut state, &cx, gone);
    assert_eq!(state.inner().at(), Step::Checklist);
    // A press built before, for the item that is no longer listed, does nothing.
    let was = ticked(&state);
    assert!(matches!(
        refused(&mut state, &cx, || Own::Next(Item::Copy(0))),
        Some(Refusal::NotListed)
    ));
    assert_eq!(ticked(&state), was);
    assert_eq!(state.inner().at(), Step::Checklist);
}

/// Invariant: A silent payments wallet whose key is held for this backup is planned with its description as the text file only; one whose key is loaded but not held, or not here, is not.
/// Regression: The shape went by a key being loaded, so a silent payments wallet whose key was backed up and loaded again lost its picture; before, it always said the description may be a QR code, so a held silent payments wallet was planned with the picture its key must never make.
/// Owner: app
#[test]
fn a_held_silent_payments_wallet_is_planned_with_its_description_as_text() {
    use faraday_bip::bitcoin::secp256k1::PublicKey;
    let view = TestView::device();
    // The points of the generator and its double: public keys, not any key's.
    let point = |hex: &str| hex.parse::<PublicKey>().expect("a point");
    let away = faraday_bip::keys::Fingerprint([0xde, 0xad, 0xbe, 0xef]);
    for (here, is_held) in [(true, true), (true, false), (false, true)] {
        let mut held = held("Spending", true, 0);
        let key = held.keys.all().next().expect("a key").fingerprint;
        let record = faraday_bip::silent_wallet::SilentWallet {
            network: Network::Testnet,
            fingerprint: if here { key } else { away },
            account: 0,
            scan: point("0279be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798"),
            spend: point("02c6047f9441ed7d6d3045406e95c07cd85c778e4b8cef3ca7abac09b95c709ee5"),
            labels: 0,
        };
        held.wallets[0].policy = WalletPolicy::of_silent(record);
        if is_held {
            held.held_key = Some(key);
            let waits = session::WaitingItem::Held(faraday_kernel::KeyId::minted(0));
            held.waiting.push(waits);
        }
        let state = begun_run(&on(&view, &held));
        let files = state.inner().answers().form_in(state.inner().shape());
        assert_eq!(files == [false, true], here && is_held);
    }
}

/// Invariant: A script that states a quorum is planned with that quorum, a Taproot multisig's included.
/// Regression: Every wallet but a plain multisig was planned as needing every seed, so a place holding two of a 2-of-3 Taproot multisig's keys read as unable to spend and the check did not warn of theft.
/// Owner: app
#[test]
fn a_taproot_multisig_is_planned_with_its_stated_quorum() {
    let view = TestView::device();
    let mut held = held("Savings", true, 0);
    let savings = held.wallets[0].policy.to_descriptor_checksummed();
    let keys = savings
        .split_once("(2,")
        .and_then(|(_, rest)| rest.split_once(')'))
        .expect("the keys of a 2-of-3")
        .0;
    let nums = "50929b74c1a04954b78b4b6035e97a5e078a5a0f28ec96d547bfee9ace803ac0";
    let taproot = format!("tr({nums},sortedmulti_a(2,{keys}))");
    held.wallets = vec![wallet_of("Savings", &taproot, Network::Testnet)];
    let state = begun_run(&on(&view, &held));
    assert_eq!(
        (state.inner().shape().m, state.inner().shape().keys),
        (2, 3)
    );
}

/// Invariant: A backup holds something a lock would lose while a wallet is begun, and nothing once it has ended, whatever answer arrives after the wallet went.
/// Regression: A late answer was marked in the backup that had ended, so the idle power-off and the Lock sheet read a backup that was over as something to lose.
/// Owner: app
#[test]
fn a_backup_already_ended_holds_nothing() {
    let view = TestView::device();
    let held = held("Spending", true, 0);
    let cx = on(&view, &held);
    let mut state = begun_run(&cx);
    assert!(state.holds().session);
    let went = session::Changed::WalletGone(WalletId::minted(0));
    let _ = notice(&mut state, &cx, went);
    let late = Own::FilesListed {
        wallet: WalletId::minted(0),
        item: Item::Sheets,
        names: vec![Text::of("savings-backup.pdf")],
    };
    for own in [late, Own::Copied { seed: 0 }] {
        let _ = tell(&mut state, &cx, own);
        assert!(!state.holds().any());
    }
}

/// Invariant: A seed whose key is loaded without words (a master seed) is planned with a vault of its own and is not placed on its own device; a seed with no key loaded is placed there and has no vault.
/// Regression: A key without words was read as no key, so the plan put its seed on a device of its own that the key never left.
/// Owner: app
#[test]
fn a_key_loaded_without_words_gets_a_vault_and_is_not_on_its_own_device() {
    let view = TestView::device();
    let c = test_compute();
    let mut keys = Keys::on(Network::Testnet, true);
    let fp = keys.add_seed(c, &[7u8; 32], "seed").expect("a seed");
    let path = "m/84'/1'/0'".parse().expect("a path");
    let xpub = keys.xpub_at(c, 0, &path).expect("an xpub");
    let descriptor = format!("wpkh([{fp}/84h/1h/0h]{xpub}/<0;1>/*)");
    let wallet = || vec![wallet_of("Spending", &descriptor, Network::Testnet)];
    let gone = Held::of(Keys::on(Network::Testnet, true), wallet());
    for (held, loaded) in [(Held::of(keys, wallet()), true), (gone, false)] {
        let cx = on(&view, &held);
        let state = begun_run(&cx);
        let map = &state.inner().mapped().expect("the plan's map").map;
        assert_eq!(map.iter().any(|s| s.at == At::Away), !loaded);
        // The vault a plan with one puts it in.
        let vaults = &state.inner().answers().vaults;
        assert_eq!(vaults.iter().flatten().any(|&held| held), loaded);
    }
}

/// Invariant: A press to go on from an item that now waits (a key came and added an undone copy before it) is refused and marks nothing.
/// Regression: The press was refused only for an item not done, so a press from the frame drawn before the key came marked the envelopes done over the new copy item.
/// Owner: app
#[test]
fn a_press_to_go_on_from_an_item_that_now_waits_is_refused() {
    let view = TestView::device();
    let mut held = held("Savings", true, 0);
    let mut state = software_alone(&held, &on(&view, &held));
    // The first seed's key goes, and everything before the envelopes is done.
    held.keys.remove(0);
    let cx = on(&view, &held);
    let key = faraday_kernel::KeyId::minted(0);
    let _ = notice(&mut state, &cx, session::Changed::KeyGone(key));
    let _ = tell(&mut state, &cx, Own::Next(Item::Templates));
    for seed in [1, 2] {
        let _ = tell(&mut state, &cx, Own::Copied { seed });
        let _ = tell(&mut state, &cx, Own::Next(Item::Copy(seed)));
    }
    let _ = tell(&mut state, &cx, Own::ShowDescriptor);
    let _ = tell(&mut state, &cx, Own::Next(Item::ShowDescriptor));
    assert_eq!(state.inner().at(), Step::Item(Item::Envelopes));
    // The key comes again: its copy is undone and listed before the envelopes.
    let first = faraday_testkit::test_seeds()[0];
    let added = held
        .keys
        .add_words(test_compute(), first.words, first.name, None);
    assert!(added.is_ok());
    let cx = on(&view, &held);
    let _ = notice(&mut state, &cx, session::Changed::KeyCame(key));
    // A press from the frame drawn before it marks nothing.
    assert!(matches!(
        refused(&mut state, &cx, || Own::Next(Item::Envelopes)),
        Some(Refusal::Waits(_))
    ));
    assert!(!is_done(&state, Item::Envelopes));
}

pub(crate) type Pressing = faraday_present::FlowPress<Step, Press>;
pub(crate) type Run = <BackUp as faraday_kernel::Feature>::State;
pub(crate) type Seen = faraday_app_test::Seen<<BackUp as faraday_kernel::Feature>::Msg, Out>;

/// What the page draws at the pair's size or the small panel's: its lines and its controls' presses.
pub(crate) fn drawn(state: &Run, cx: &Ctx<'_>, compact: bool) -> (Vec<String>, Vec<Pressing>) {
    use faraday_present::Page;
    let size = if compact { (480, 1600) } else { (1300, 2000) };
    with_show(|show| {
        let model = faraday_present::fill(state, &cx.view, show);
        let texts = faraday_app_test::texts_of(size, |ui| {
            ui.compact = compact;
            <BackUp as Page>::draw(&model, ui);
        });
        let hits = faraday_app_test::hits_of(size, |ui| {
            ui.compact = compact;
            <BackUp as Page>::draw(&model, ui);
        })
        .into_iter()
        .map(|h| h.press)
        .collect();
        (texts, hits)
    })
}

/// A press of a control the page draws, through the runner's routing (a refused one gives its words).
pub(crate) fn press_drawn(state: &mut Run, cx: &Ctx<'_>, compact: bool, p: Pressing) -> Seen {
    assert!(
        drawn(state, cx, compact).1.contains(&p),
        "the page draws no such control"
    );
    press_bar(state, cx, p)
}

/// A press of one of the bar's controls (Back, Your choices), which the page's own draw leaves out.
pub(crate) fn press_bar(state: &mut Run, cx: &Ctx<'_>, p: Pressing) -> Seen {
    seen(faraday_kernel::route::<BackUp>(
        state,
        faraday_kernel::FlowMsg::from(p),
        cx,
    ))
}

/// A backup begun and its plan made into the checklist, by the drawn Continue.
pub(crate) fn checklist_run(cx: &Ctx<'_>) -> Run {
    let mut state = begun_run(cx);
    let _ = press_drawn(&mut state, cx, false, Pressing::continue_hit());
    assert_eq!(state.inner().at(), Step::Checklist);
    state
}

/// Invariant: With the checklist made, Your choices lists one row for each item, each with its state: To do for the next, After the one it waits on for a later one, and Done for a done item.
/// Regression: Your choices listing only the plan, the checklist and one Item step, so the items were not rows with a state of their own.
/// Owner: app
#[test]
fn your_choices_lists_each_item_with_its_state() {
    use crate::{Answer, ItemState};
    let view = TestView::device();
    let held = held("Spending", true, 0);
    let cx = on(&view, &held);
    let mut state = checklist_run(&cx);
    let states = |state: &Run| -> Vec<char> {
        let rows = state.inner().steps().list;
        rows.into_iter()
            .filter_map(|s| match state.inner().answer(s)? {
                Answer::Item(ItemState::Done) => Some('d'),
                Answer::Item(ItemState::ToDo) => Some('t'),
                Answer::Item(ItemState::After(_)) => Some('a'),
                Answer::Count { .. } => None,
            })
            .collect()
    };
    let n = items(state.inner()).len();
    let of = |first: &str| -> Vec<char> {
        first
            .chars()
            .chain("a".repeat(n - first.len()).chars())
            .collect()
    };
    assert_eq!(states(&state), of("t"));
    let _ = tell(&mut state, &cx, Own::Next(Item::Templates));
    assert_eq!(states(&state), of("dt"));
}
