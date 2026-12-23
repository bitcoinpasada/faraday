//! Back up's checklist, by what a person doing a wallet's backup would notice.

use faraday_app_test::{TestView, seen, test_compute, with_show};
use faraday_bip::keys::Network;
use faraday_bip::policy::WalletPolicy;
use faraday_kernel::session::{self, WalletSource, WalletView};
use faraday_kernel::shared::{self, Changed};
use faraday_kernel::{AtLock, Carried, Ctx, Edits, Ending, Notice, Show, StepFlow, WalletId};
use faraday_keys::Keys;
use faraday_organisms::Offered;
use faraday_organisms::content::Block;
use faraday_plan::{At, Item};
use faraday_present::ShowFlow;
use faraday_strings::EN;
use faraday_text::Text;
use faraday_vault::xor::XorFacts;

use crate::{BackUp, From, Out, Own, Press, Refusal, Step};

mod back_up_key;
mod codex32_set;
// The Krux code on Paper presses the container's Continue, as the quick paper backup's tests do.
mod handover;
mod held_in_part;
#[cfg(test)]
mod kef_paper;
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
mod plan_of_the_flow;
mod plans_differ;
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
mod quick_template;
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
}

impl Held {
    /// The first key, loaded under the handle `KeyId::minted(0)`.
    pub(crate) fn with_first_key(mut self) -> Held {
        self.held_key = self.keys.all().next().map(|k| k.fingerprint);
        self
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
        &[]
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
    let policy = WalletPolicy::parse_any(c, &kit.descriptor);
    let wallets = policy
        .map(|policy| {
            vec![WalletView {
                id: WalletId::minted(0),
                name: Text::of(kit.name),
                policy,
                source: WalletSource::Made,
                checked: true,
                network: Network::Testnet,
                ticks: Vec::new(),
            }]
        })
        .unwrap_or_default();
    Held::of(keys, wallets)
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
    let policy = WalletPolicy::parse_any(c, &descriptor).expect("a wallet");
    Held::of(
        keys,
        vec![WalletView {
            id: WalletId::minted(0),
            name: Text::of("Spending"),
            policy,
            source: WalletSource::Made,
            checked: true,
            network: Network::Mainnet,
            ticks: Vec::new(),
        }],
    )
}

pub(crate) fn begun(cx: &Ctx<'_>) -> BackUp {
    begun_from(cx, From::Wallet)
}

fn begun_from(cx: &Ctx<'_>, from: From) -> BackUp {
    let (mut flow, _) = <BackUp as StepFlow>::start(&mut Carried::empty(), cx);
    let own = Own::Begin {
        wallet: WalletId::minted(0),
        from,
    };
    assert!(flow.refuses(&own, &cx.view).is_none());
    let out = seen(flow.own(own, cx)).outs;
    assert!(matches!(
        out.as_slice(),
        [Out::Open(crate::Page::Backup), Out::Begun { .. }]
    ));
    flow
}

/// The checklist stage of a begun backup.
pub(crate) fn checklist(cx: &Ctx<'_>) -> BackUp {
    let mut flow = begun(cx);
    assert!(flow.forward(cx).is_ok());
    assert_eq!(flow.at(), Step::Checklist);
    flow
}

fn items(flow: &BackUp) -> Vec<Item> {
    flow.rows().iter().map(|r| r.item).collect()
}

fn rows_of<'a>(
    flow: &'a BackUp,
    view: &faraday_kernel::View<'a>,
    show: &Show<'a>,
) -> Vec<faraday_organisms::RowModel<'a, faraday_present::FlowPress<Step, Press>>> {
    for block in flow.card(view, show).0 {
        if let Block::Rows(rows) = block {
            return rows;
        }
    }
    Vec::new()
}

/// Invariant: An item that waits on one before it that is not done takes no press, and its line names what it waits for; once the one before is done it opens.
/// Regression: Every item of the checklist was open from the start, so the Seed XOR parts or the vault could be done before the blank templates.
/// Owner: app
#[test]
fn an_item_waiting_on_an_undone_one_takes_no_press_and_says_what_it_waits_for() {
    let view = TestView::device();
    let held = held("Spending", true, 0);
    let cx = on(&view, &held);
    let mut flow = checklist(&cx);
    assert_eq!(items(&flow)[0], Item::Templates);
    assert!(items(&flow).len() > 1);
    with_show(|show| {
        let rows = rows_of(&flow, &cx.view, show);
        assert!(matches!(rows[0].offered, Offered::Yes(_)));
        assert!(matches!(rows[1].offered, Offered::No));
        assert_eq!(
            rows[1].supporting.as_str(),
            Text::fill(EN.backup_after, &[rows[0].headline.as_str()]).as_str()
        );
    });
    match flow.refuses(&Own::Open(items(&flow)[1]), &cx.view) {
        Some(Refusal::Waits(title)) => assert_eq!(title.kind, crate::Kind::Templates),
        other => panic!("not refused as waiting: {:?}", other.is_some()),
    }
    assert!(
        flow.refuses(&Own::Open(Item::Templates), &cx.view)
            .is_none()
    );
    // The templates are done by their own press, which opens the next item.
    assert!(
        flow.refuses(&Own::Next(Item::Templates), &cx.view)
            .is_none()
    );
    let _ = flow.own(Own::Next(Item::Templates), &cx);
    assert_eq!(flow.open_row(), Some(1));
    assert_eq!(flow.at(), Step::Item(items(&flow)[1]));
}

/// Invariant: Past an item the person goes on only once it is done, except the blank templates and the envelopes, which their own press does.
/// Regression: Continue on a copy not yet checked moved on to the next item, so a seed was left without a checked copy.
/// Owner: app
#[test]
fn on_past_an_item_needs_it_done_except_the_templates_and_the_envelopes() {
    let view = TestView::device();
    let held = held("Spending", true, 0);
    let cx = on(&view, &held);
    let mut flow = checklist(&cx);
    let _ = flow.own(Own::Next(Item::Templates), &cx);
    assert!(matches!(items(&flow)[1], Item::Copy(0)));
    // The copy is not checked: no way on, and Done on the checklist is refused.
    assert!(matches!(
        flow.refuses(&Own::Next(Item::Copy(0)), &cx.view),
        Some(Refusal::NotDone)
    ));
    // Its Continue is Check my copy, which opens the check and leaves the item to do.
    assert!(flow.forward(&cx).is_ok());
    assert!(!flow.rows()[1].done);
    assert!(matches!(
        flow.refuses(&Own::Next(Item::Copy(0)), &cx.view),
        Some(Refusal::NotDone)
    ));
    let _ = flow.own(Own::Copied { seed: 0 }, &cx);
    assert!(flow.refuses(&Own::Next(Item::Copy(0)), &cx.view).is_none());
    assert!(flow.forward(&cx).is_ok());
}

/// Invariant: The checklist ends the backup only when every item is done: with items left Done is refused, and with all done it ends the flow as Finished, naming where the backup was begun from.
/// Regression: Done on the checklist ended the backup with items left, or its end did not say where it was begun, so a creation that stood was ended by a backup of another wallet.
/// Owner: app
#[test]
fn the_backup_ends_only_when_every_item_is_done() {
    for from in [From::Wallet, From::Create] {
        finished_from(from);
    }
}

fn finished_from(from: From) {
    let view = TestView::device();
    let held = held("Spending", true, 0);
    let cx = on(&view, &held);
    let begun_from_kind = core::mem::discriminant(&from);
    let mut flow = begun_from(&cx, from);
    // From Make a new wallet the single key opens on its quick paper backup: Make a backup plan
    // takes it to the plan, where a wallet's page begins.
    let _ = flow.own(Own::Quick(crate::QuickPress::Plan), &cx);
    // A plan that keeps the wallet's description nowhere has the three items that can be done
    // here: the templates, the copy and the envelopes.
    let mut answers = flow.answers().clone();
    answers.wallet = [false; 4];
    flow.set_answers(answers, &cx);
    assert!(flow.forward(&cx).is_ok());
    assert_eq!(
        items(&flow),
        [Item::Templates, Item::Copy(0), Item::Envelopes]
    );
    assert!(matches!(flow.forward(&cx), Err(Refusal::ItemsLeft)));
    let _ = flow.own(Own::Next(Item::Templates), &cx);
    // The copy opened and is done: Continue goes on to the envelopes, which open.
    let _ = flow.own(Own::Copied { seed: 0 }, &cx);
    assert_eq!(flow.open_row(), Some(1));
    assert!(flow.forward(&cx).is_ok());
    assert_eq!(flow.open_row(), Some(2));
    // Only the envelopes are left, and the checklist does not end under them.
    assert!(!flow.rows()[2].done);
    let _ = flow.back();
    assert!(matches!(flow.forward(&cx), Err(Refusal::ItemsLeft)));
    let _ = flow.own(Own::Next(Item::Envelopes), &cx);
    let _ = flow.back();
    let Ok(fx) = flow.forward(&cx) else {
        panic!("items are left: {:?}", flow.rows());
    };
    let outs = seen(fx).outs;
    assert!(
        matches!(outs.as_slice(), [Out::Finished(f)] if core::mem::discriminant(f) == begun_from_kind)
    );
}

/// Invariant: A key with no set of Seed XOR parts takes its first set into the plan, and the Seed XOR item is done only when every part of the set was typed back.
/// Regression: The item read as done after the first part, leaving the other parts unchecked.
/// Owner: app
#[test]
fn the_seed_xor_item_is_done_when_every_part_is_typed_back() {
    let view = TestView::device();
    let held = held("Spending", true, 0);
    let cx = on(&view, &held);
    let mut flow = begun(&cx);
    let own = Own::PartsMade {
        seed: 0,
        parts: vec![[1, 1, 1, 1], [2, 2, 2, 2]],
    };
    assert!(
        flow.refuses(&Own::MakeParts { seed: 0 }, &cx.view)
            .is_none()
    );
    assert!(flow.refuses(&own, &cx.view).is_none());
    let _ = flow.own(own, &cx);
    assert!(flow.answers().xor(0).is_some());
    assert!(flow.forward(&cx).is_ok());
    let at = items(&flow).iter().position(|i| *i == Item::Parts(0));
    let Some(at) = at else {
        panic!("no Seed XOR item: {:?}", items(&flow));
    };
    let _ = flow.own(Own::PartChecked { seed: 0, part: 0 }, &cx);
    assert!(!flow.rows()[at].done);
    let _ = flow.own(Own::PartChecked { seed: 0, part: 1 }, &cx);
    assert!(flow.rows()[at].done);
}

/// Invariant: A plan that keeps a seed nowhere is not made into a checklist.
/// Regression: The checklist was made for a plan that kept no copy of a key made here.
/// Owner: app
#[test]
fn a_plan_that_keeps_a_seed_nowhere_makes_no_checklist() {
    let view = TestView::device();
    let held = held("Spending", true, 0);
    let cx = on(&view, &held);
    let mut flow = begun(&cx);
    let mut answers = flow.answers().clone();
    answers.seeds = [false; 4];
    flow.set_answers(answers, &cx);
    assert!(matches!(
        flow.refuses(&Own::Checklist, &cx.view),
        Some(Refusal::KeptNowhere(_))
    ));
    assert!(matches!(flow.forward(&cx), Err(Refusal::KeptNowhere(_))));
    assert_eq!(flow.at(), Step::Plan);
}

/// Invariant: A wallet of several keys whose description is kept nowhere is not made into a checklist, and the plan names why.
/// Regression: A 2-of-3 wallet with no copy of its description and no share of it was offered Make the checklist, and the plan gave no reason (main 6007cfeb7).
/// Owner: app
#[test]
fn a_plan_that_keeps_the_description_nowhere_makes_no_checklist() {
    let view = TestView::device();
    let held = held("Savings", true, 0);
    let cx = on(&view, &held);
    let mut flow = begun(&cx);
    assert!(flow.refuses(&Own::Checklist, &cx.view).is_none());
    let mut answers = flow.answers().clone();
    answers.wallet = [false; 4];
    flow.set_answers(answers, &cx);
    assert!(matches!(
        flow.refuses(&Own::Checklist, &cx.view),
        Some(Refusal::KeptNowhere(_))
    ));
    assert!(matches!(flow.forward(&cx), Err(Refusal::KeptNowhere(_))));
    assert_eq!(flow.at(), Step::Plan);
}

/// Invariant: A backup of a wallet that is not loaded is refused, and a wallet that goes ends the backup in progress.
/// Regression: Back up of a wallet taken off the session read its keys out of range.
/// Owner: app
#[test]
fn a_wallet_that_is_not_loaded_is_refused_and_one_that_goes_ends_the_backup() {
    let view = TestView::device();
    let held = held("Spending", true, 0);
    let cx = on(&view, &held);
    let (flow, _) = <BackUp as StepFlow>::start(&mut Carried::empty(), &cx);
    let gone = Own::Begin {
        wallet: WalletId::minted(7),
        from: From::Wallet,
    };
    assert!(matches!(
        flow.refuses(&gone, &cx.view),
        Some(Refusal::NoWallet)
    ));
    let mut flow = begun(&cx);
    let changed = shared::Changed::Session(session::Changed::WalletGone(WalletId::minted(0)));
    let out = seen(flow.notice(&Notice::Shared(&changed), &cx)).outs;
    assert!(matches!(out.as_slice(), [Out::Leave(Ending::Left)]));
    assert!(!flow.begun());
    let _ = Changed::Vaults;
}

/// Invariant: A lock leaves nothing of a backup: its wallet, plan and marks are gone and it holds nothing.
/// Regression: A backup survived a lock with the plan and the typed-back marks of the wallet before.
/// Owner: app
#[test]
fn a_lock_leaves_nothing_of_the_backup() {
    let view = TestView::device();
    let held = held("Spending", true, 2);
    let cx = on(&view, &held);
    let mut flow = checklist(&cx);
    let _ = flow.own(Own::PartChecked { seed: 0, part: 0 }, &cx);
    let _ = flow.own(Own::Copied { seed: 0 }, &cx);
    assert!(flow.begun());
    assert!(flow.holds().session);
    flow.at_lock();
    assert!(!flow.begun());
    assert!(flow.rows().is_empty());
    assert!(!flow.holds().any());
    assert_eq!(*flow.answers(), faraday_plan::Answers::default());
    assert!(flow.marks().typed.is_empty() && flow.marks().parts.is_empty());
}

/// Invariant: A checklist of no backup is refused and never finishes: with no wallet begun, or after the wallet went, Make the checklist is refused and Done ends nothing as Finished; an item not on the checklist is refused.
/// Regression: A Make the checklist press from a frame before the wallet went made a checklist of no rows, and Done then ended the backup as Finished, a backup never done.
/// Owner: app
#[test]
fn a_checklist_of_no_backup_is_refused_and_never_finishes() {
    let view = TestView::device();
    let held = held("Spending", true, 0);
    let cx = on(&view, &held);
    let (flow, _) = <BackUp as StepFlow>::start(&mut Carried::empty(), &cx);
    assert!(matches!(
        flow.refuses(&Own::Checklist, &cx.view),
        Some(Refusal::NoWallet)
    ));
    assert!(matches!(
        flow.refuses(&Own::Next(Item::Envelopes), &cx.view),
        Some(Refusal::NotListed)
    ));
    assert!(matches!(
        flow.refuses(&Own::Open(Item::Templates), &cx.view),
        Some(Refusal::NotListed)
    ));
    // The wallet goes, and a press from the frame before arrives.
    let mut flow = checklist(&cx);
    let changed = shared::Changed::Session(session::Changed::WalletGone(WalletId::minted(0)));
    let _ = flow.notice(&Notice::Shared(&changed), &cx);
    assert!(matches!(
        flow.refuses(&Own::Checklist, &cx.view),
        Some(Refusal::NoWallet)
    ));
    let _ = flow.own(Own::Checklist, &cx);
    assert_eq!(flow.at(), Step::Plan);
    assert!(matches!(flow.forward(&cx), Err(Refusal::NoWallet)));
    // A checklist with no rows is not done.
    flow.set_stage(crate::state::Stage::Checklist);
    assert!(matches!(flow.forward(&cx), Err(Refusal::ItemsLeft)));
}

/// Invariant: A backup under way is something a lock loses: it holds while a wallet is begun and holds nothing before it and after the lock.
/// Regression: The backup's lock was written by hand and always said it held nothing, so the idle lock and the Lock sheet read a begun backup as nothing to lose.
/// Owner: app
#[test]
fn a_backup_under_way_is_held_until_the_lock() {
    let view = TestView::device();
    let held = held("Spending", true, 0);
    let cx = on(&view, &held);
    let (mut flow, _) = <BackUp as StepFlow>::start(&mut Carried::empty(), &cx);
    assert!(!flow.holds().any());
    let own = Own::Begin {
        wallet: WalletId::minted(0),
        from: From::Wallet,
    };
    let _ = flow.own(own, &cx);
    assert!(flow.holds().session);
    flow.at_lock();
    assert!(!flow.holds().any());
}

/// Invariant: A key that goes closes the open item, and a press for an item addressed by what it is marks no other item done once the rows have changed.
/// Regression: Rows were addressed by place, so after a key went a press from the old frame marked the envelopes done from another item's card, and the open item stayed open under another.
/// Owner: app
#[test]
fn a_key_that_goes_closes_the_open_item_and_a_stale_press_marks_nothing() {
    let view = TestView::device();
    let mut held = held("Savings", true, 0);
    let mut flow = {
        let cx = on(&view, &held);
        let mut flow = begun(&cx);
        let mut answers = flow.answers().clone();
        // The description goes to watch-only software alone: a wallet of several keys with it
        // kept nowhere has no checklist.
        answers.wallet = [false, false, true, false];
        flow.set_answers(answers, &cx);
        assert!(flow.forward(&cx).is_ok());
        let _ = flow.own(Own::Next(Item::Templates), &cx);
        let _ = flow.own(Own::Copied { seed: 0 }, &cx);
        let _ = flow.own(Own::Next(Item::Copy(0)), &cx);
        assert_eq!(
            flow.open_row().map(|n| items(&flow)[n]),
            Some(Item::Copy(1))
        );
        flow
    };
    // The first seed's key goes: its copy is no longer listed.
    held.keys.remove(0);
    let cx = on(&view, &held);
    let gone =
        shared::Changed::Session(session::Changed::KeyGone(faraday_kernel::KeyId::minted(0)));
    let _ = flow.notice(&Notice::Shared(&gone), &cx);
    assert!(!items(&flow).contains(&Item::Copy(0)));
    assert_eq!(flow.open_row(), None);
    assert_eq!(flow.at(), Step::Checklist);
    // A press built before, for the item that is no longer listed, does nothing.
    assert!(matches!(
        flow.refuses(&Own::Next(Item::Copy(0)), &cx.view),
        Some(Refusal::NotListed)
    ));
    let _ = flow.own(Own::Next(Item::Copy(0)), &cx);
    assert!(!flow.marks().envelopes);
}

/// Invariant: A single-key wallet at the standard account of its network is rebuilt from its words alone and the plan does not keep its description, on Testnet and on Mainnet; another account needs the description.
/// Regression: Every test ran a Mainnet view over Testnet keys, a pairing the product cannot hold, so the words-alone shape of a Testnet wallet was never read.
/// Owner: app
#[test]
fn a_wallet_its_seed_alone_gives_back_needs_no_description_on_either_network() {
    let view = TestView::device();
    let testnet = held("Spending", true, 0);
    let cx = on(&view, &testnet);
    assert!(!begun(&cx).shape().seed_alone_fails);
    let mainnet = mainnet_spending("m/84'/0'/0'");
    let cx = on(&view, &mainnet);
    assert!(!begun(&cx).shape().seed_alone_fails);
    let other = mainnet_spending("m/84'/0'/1'");
    let cx = on(&view, &other);
    assert!(begun(&cx).shape().seed_alone_fails);
}

/// Invariant: A silent payments wallet whose key is held for this backup is planned with its description as the text file only; one whose key is loaded but not held, or not here, is not.
/// Regression: The shape went by a key being loaded, so a silent payments wallet whose key was backed up and loaded again lost its picture; before, it always said the description may be a QR code, so a held silent payments wallet was planned with the picture its key must never make.
/// Owner: app
#[test]
fn a_held_silent_payments_wallet_is_planned_with_its_description_as_text() {
    use faraday_bip::bitcoin::secp256k1::PublicKey;
    let view = TestView::device();
    let mut held = held("Spending", true, 0);
    let fp = held
        .keys
        .all()
        .next()
        .map(|k| k.fingerprint)
        .expect("a key");
    // The points of the generator and its double: public keys, not any key's.
    let point = |hex: &str| {
        let bytes: Vec<u8> = (0..hex.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap_or(0))
            .collect();
        PublicKey::from_slice(&bytes).expect("a point")
    };
    let silent = |fingerprint| {
        let record = faraday_bip::silent_wallet::SilentWallet {
            network: Network::Testnet,
            fingerprint,
            account: 0,
            scan: point("0279be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798"),
            spend: point("02c6047f9441ed7d6d3045406e95c07cd85c778e4b8cef3ca7abac09b95c709ee5"),
            labels: 0,
        };
        WalletView {
            id: WalletId::minted(1),
            name: Text::of("Silent"),
            policy: WalletPolicy::of_silent(record),
            source: WalletSource::Made,
            checked: true,
            network: Network::Testnet,
            ticks: Vec::new(),
        }
    };
    let here = silent(fp);
    let away = silent(faraday_bip::keys::Fingerprint([0xde, 0xad, 0xbe, 0xef]));
    held.wallets.push(here);
    held.wallets.push(away);
    let cx = on(&view, &held);
    // Loaded but not held for this backup: the picture stays.
    assert!(!crate::shape::shape_of(&cx.view, &held.wallets[1]).text_files);
    held.held_key = Some(fp);
    held.waiting
        .push(session::WaitingItem::Held(faraday_kernel::KeyId::minted(0)));
    let cx = on(&view, &held);
    assert!(crate::shape::shape_of(&cx.view, &held.wallets[1]).text_files);
    assert!(!crate::shape::shape_of(&cx.view, &held.wallets[2]).text_files);
}

/// Invariant: A script that states a quorum is planned with that quorum, a Taproot multisig's included.
/// Regression: Every wallet but a plain multisig was planned as needing every seed, so a place holding two of a 2-of-3 Taproot multisig's keys read as unable to spend and the check did not warn of theft.
/// Owner: app
#[test]
fn a_taproot_multisig_is_planned_with_its_stated_quorum() {
    let view = TestView::device();
    let mut held = held("Savings", true, 0);
    let c = test_compute();
    let keys: Vec<String> = faraday_testkit::kits()
        .into_iter()
        .find(|k| k.name == "Savings")
        .map(|k| {
            k.descriptor
                .split('#')
                .next()
                .unwrap_or_default()
                .split(['(', ','])
                .filter(|p| p.starts_with('['))
                .map(|p| p.trim_end_matches(')').to_string())
                .collect()
        })
        .unwrap_or_default();
    assert_eq!(keys.len(), 3);
    let nums = "50929b74c1a04954b78b4b6035e97a5e078a5a0f28ec96d547bfee9ace803ac0";
    let descriptor = format!(
        "tr({nums},sortedmulti_a(2,{},{},{}))",
        keys[0], keys[1], keys[2]
    );
    let policy = WalletPolicy::parse_any(c, &descriptor).expect("a Taproot multisig");
    held.wallets[0].policy = policy;
    let cx = on(&view, &held);
    assert_eq!(crate::shape::shape_of(&cx.view, &held.wallets[0]).m, 2);
}

/// Invariant: A backup never begun, or already ended, holds nothing a lock would lose: a key that goes with no backup begun, and an answer that arrives after the wallet went, leave `holds().session` false.
/// Regression: The backup's state latched "held" on any write, even of its starting value, so the first key to go made the idle power-off and the Lock sheet read a backup that was never begun as something to lose.
/// Owner: app
#[test]
fn a_backup_never_begun_or_already_ended_holds_nothing() {
    let view = TestView::device();
    let mut held = held("Spending", true, 0);
    let cx = on(&view, &held);
    let (mut flow, _) = <BackUp as StepFlow>::start(&mut Carried::empty(), &cx);
    let gone =
        shared::Changed::Session(session::Changed::KeyGone(faraday_kernel::KeyId::minted(0)));
    let _ = flow.notice(&Notice::Shared(&gone), &cx);
    let released = shared::Changed::Session(session::Changed::HeldReleased(
        faraday_kernel::KeyId::minted(0),
    ));
    let _ = flow.notice(&Notice::Shared(&released), &cx);
    assert!(!flow.holds().any());
    // A backup that ended: a stale answer from its last frame marks nothing.
    let cx = on(&view, &held);
    let mut flow = begun(&cx);
    held.wallets.clear();
    let cx = on(&view, &held);
    let wallet_gone = shared::Changed::Session(session::Changed::WalletGone(WalletId::minted(0)));
    let _ = flow.notice(&Notice::Shared(&wallet_gone), &cx);
    assert!(!flow.holds().any());
    for own in [
        Own::Copied { seed: 0 },
        Own::Shown,
        Own::Phrased { seed: 0 },
        Own::PartChecked { seed: 0, part: 0 },
    ] {
        let _ = flow.own(own, &cx);
        assert!(!flow.holds().any());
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
    let derivation: faraday_bip::bitcoin::bip32::DerivationPath =
        "m/84'/1'/0'".parse().expect("a path");
    let xpub = keys.xpub_at(c, 0, &derivation).expect("an xpub");
    let descriptor = format!("wpkh([{fp}/84h/1h/0h]{xpub}/<0;1>/*)");
    let wallet = |policy| WalletView {
        id: WalletId::minted(0),
        name: Text::of("Spending"),
        policy,
        source: WalletSource::Made,
        checked: true,
        network: Network::Testnet,
        ticks: Vec::new(),
    };
    let policy = WalletPolicy::parse_any(c, &descriptor).expect("a wallet");
    let loaded = Held::of(keys, vec![wallet(policy.clone())]);
    let cx = on(&view, &loaded);
    let flow = begun(&cx);
    assert!(flow.shape().seeds[0].shares && !flow.shape().seeds[0].here);
    assert_eq!(flow.answers().vaults, vec![vec![true]]);
    let away = |f: &BackUp| {
        f.mapped()
            .is_some_and(|m| m.map.iter().any(|s| s.at == At::Away))
    };
    assert!(!away(&flow));
    let none = Held::of(Keys::on(Network::Testnet, true), vec![wallet(policy)]);
    let cx = on(&view, &none);
    let flow = begun(&cx);
    assert!(!flow.shape().seeds[0].shares);
    assert!(away(&flow));
    assert!(flow.answers().vaults.iter().all(|v| v.iter().all(|&h| !h)));
}

/// Invariant: A press to go on from an item that now waits (a key came and added an undone copy before it) is refused and marks nothing.
/// Regression: The press was refused only for an item not done, so a press from the frame drawn before the key came marked the envelopes done over the new copy item.
/// Owner: app
#[test]
fn a_press_to_go_on_from_an_item_that_now_waits_is_refused() {
    let view = TestView::device();
    let mut held = held("Savings", true, 0);
    let mut flow = {
        let cx = on(&view, &held);
        let mut flow = begun(&cx);
        let mut answers = flow.answers().clone();
        // The description goes to watch-only software alone: a wallet of several keys with it
        // kept nowhere has no checklist.
        answers.wallet = [false, false, true, false];
        flow.set_answers(answers, &cx);
        assert!(flow.forward(&cx).is_ok());
        flow
    };
    // The first seed's key goes, and everything before the envelopes is done.
    held.keys.remove(0);
    let cx = on(&view, &held);
    let gone =
        shared::Changed::Session(session::Changed::KeyGone(faraday_kernel::KeyId::minted(0)));
    let _ = flow.notice(&Notice::Shared(&gone), &cx);
    let _ = flow.own(Own::Next(Item::Templates), &cx);
    for seed in [1, 2] {
        let _ = flow.own(Own::Copied { seed }, &cx);
        let _ = flow.own(Own::Next(Item::Copy(seed)), &cx);
    }
    let _ = flow.own(Own::ShowDescriptor, &cx);
    let _ = flow.own(Own::Next(Item::ShowDescriptor), &cx);
    assert_eq!(
        flow.open_row().map(|n| items(&flow)[n]),
        Some(Item::Envelopes)
    );
    // The key comes again: its copy is undone and listed before the envelopes.
    let c = test_compute();
    let first = faraday_testkit::test_seeds()
        .into_iter()
        .next()
        .expect("a seed");
    assert!(
        held.keys
            .add_words(c, first.words, first.name, None)
            .is_ok()
    );
    let cx = on(&view, &held);
    let came =
        shared::Changed::Session(session::Changed::KeyCame(faraday_kernel::KeyId::minted(0)));
    let _ = flow.notice(&Notice::Shared(&came), &cx);
    let list = items(&flow);
    let copy = list.iter().position(|i| *i == Item::Copy(0));
    let envelopes = list.iter().position(|i| *i == Item::Envelopes);
    assert!(copy.zip(envelopes).is_some_and(|(c, e)| c < e));
    // A press from the frame drawn before it marks nothing.
    assert!(
        flow.refuses(&Own::Next(Item::Envelopes), &cx.view)
            .is_some()
    );
    let _ = flow.own(Own::Next(Item::Envelopes), &cx);
    assert!(!flow.marks().envelopes);
}

/// Invariant: Where the pair stands the wallet backed up is Your choices' first row and no chip is drawn over the card; where it does not (the small panel), with more than one wallet loaded, the chip names it; neither takes a press (the list of wallets is not built).
/// Regression: The wallet shown by both the chip and the row at once, the chip or the row left unfilled, or a press that leaves the flow.
/// Owner: app
#[test]
fn the_wallet_is_the_lead_row_on_the_pair_and_the_chip_elsewhere() {
    use faraday_present::Page;
    let view = TestView::device();
    let mut held = held("Spending", true, 0);
    let mut other = self::held("Spending", false, 0).wallets.remove(0);
    other.id = WalletId::minted(1);
    other.name = Text::of("Second");
    held.wallets.push(other);
    let cx = on(&view, &held);
    // The checklist: the plan is full width and keeps Your choices in the sheet, not a pane.
    let state = checklist_run(&cx);
    let drawn = |compact: bool, size: (u16, u16)| {
        faraday_app_test::with_show(|show| {
            let model = faraday_present::fill(&state, &cx.view, show);
            faraday_app_test::texts_of(size, |ui| {
                ui.compact = compact;
                <BackUp as Page>::draw(&model, ui);
            })
        })
    };
    let named = |t: &Vec<String>| t.iter().filter(|s| s.as_str() == "Spending").count();
    let pair = drawn(false, (1300, 700));
    assert!(pair.iter().any(|t| t == EN.app_wallet));
    assert_eq!(named(&pair), 1, "the lead's answer alone names the wallet");
    let small = drawn(true, (480, 800));
    assert!(!small.iter().any(|t| t == EN.app_wallet));
    assert_eq!(named(&small), 1, "the chip alone names the wallet");
}

/// Invariant: Back up's map stands under Your choices' rows once the checklist is the open card, and the plan card, which is the map itself, has none under the rows.
/// Regression: The map drawn twice on the plan card, or left out of the pane where the checklist stands.
/// Owner: app
#[test]
fn the_map_stands_under_the_rows_from_the_checklist_on() {
    let view = TestView::device();
    let held = held("Spending", true, 0);
    let cx = on(&view, &held);
    let under =
        |flow: &BackUp| with_show(|show| ShowFlow::under(flow, &cx.view, show).map(|c| c.0.len()));
    assert_eq!(under(&begun(&cx)), None, "the plan card is the map");
    assert_eq!(under(&checklist(&cx)), Some(1));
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
    use faraday_kernel::{Feature, FlowMsg};
    let (mut state, _) = <BackUp as Feature>::start(&mut Carried::empty(), cx);
    let begin = FlowMsg::Own(Own::Begin {
        wallet: WalletId::minted(0),
        from: From::Wallet,
    });
    let _ = <BackUp as Feature>::update(&mut state, begin, cx);
    let _ = press_drawn(&mut state, cx, false, Pressing::continue_hit());
    assert_eq!(state.inner().at(), Step::Checklist);
    state
}

fn after_text(state: &Run, first: usize) -> String {
    Text::fill(
        EN.backup_after,
        &[crate::present::title_text(&state.inner().rows()[first].title).as_str()],
    )
    .as_str()
    .to_owned()
}

fn your_choices_rows(view: TestView) {
    let held = held("Spending", true, 0);
    let cx = on(&view, &held);
    let mut state = checklist_run(&cx);
    let first = Step::Item(items(state.inner())[0]);
    let second = Step::Item(items(state.inner())[1]);
    let (texts, _) = drawn(&state, &cx, false);
    let after = after_text(&state, 0);
    assert!(
        texts.iter().any(|t| t == EN.backup_to_do),
        "the first item is To do"
    );
    assert!(texts.contains(&after), "the second waits on the first");
    assert!(!texts.iter().any(|t| t == EN.backup_done));
    // The first item done by its own card's Continue: its row reads Done, the next is To do.
    let _ = press_drawn(&mut state, &cx, false, Pressing::Open(first));
    assert_eq!(state.inner().at(), first);
    let _ = press_drawn(&mut state, &cx, false, Pressing::continue_hit());
    assert_eq!(state.inner().at(), second);
    let _ = press_bar(&mut state, &cx, Pressing::Back);
    let (texts, _) = drawn(&state, &cx, false);
    assert!(
        texts.iter().any(|t| t == EN.backup_done),
        "the first item is Done"
    );
    assert!(
        texts.iter().any(|t| t == EN.backup_to_do),
        "the second item is To do"
    );
}

/// Invariant: With the checklist made, Your choices lists one row for each item under the checklist's own, each with its state: To do for the next, After the one it waits on for a later one, and Done for a done item.
/// Regression: Your choices listing only the plan, the checklist and one Item step, so the items were not rows with a state of their own.
/// Owner: app
#[test]
fn your_choices_lists_each_item_with_its_state_on_the_device() {
    your_choices_rows(TestView::device());
}

/// Invariant: With the checklist made in Faraday Demo, Your choices lists each item with its state, as on the device.
/// Regression: The items' rows drawn for the device and not for Demo.
/// Owner: app
#[test]
fn your_choices_lists_each_item_with_its_state_in_demo() {
    your_choices_rows(TestView::demo());
}

/// Invariant: An item that waits on an earlier one is refused before any press, and pressing its row leaves the checklist open and says After the item it waits on.
/// Regression: Your choices' row of a waiting item opening its card, or drawn as pressable and doing nothing without a word.
/// Owner: app
#[test]
fn a_waiting_items_row_in_your_choices_is_refused_before_a_press() {
    use faraday_kernel::{Feature, FlowMsg};
    let view = TestView::device();
    let held = held("Spending", true, 0);
    let cx = on(&view, &held);
    let mut state = checklist_run(&cx);
    let second = Step::Item(items(state.inner())[1]);
    assert!(
        <BackUp as Feature>::refuses(&state, &FlowMsg::Open(second), &cx.view).is_some(),
        "refused before any press"
    );
    let fx = press_drawn(&mut state, &cx, false, Pressing::Open(second));
    assert_eq!(fx.refused.len(), 1);
    let words = with_show(|show| fx.refused[0].words(show));
    let after = after_text(&state, 0);
    assert!(matches!(&words, faraday_kernel::Line::Filled(t) if t.as_str() == after));
    assert_eq!(state.inner().at(), Step::Checklist);
}

/// Invariant: Pressing an item's row in Your choices opens its card, the bar's way back from any item is named after the checklist and not the item before, Back opens the checklist and Back from the checklist leaves the flow.
/// Regression: The bar naming the previous item for item k, Back from an item leaving the flow, or a row that does not open its card.
/// Owner: app
#[test]
fn an_items_row_opens_its_card_and_back_goes_to_the_checklist_then_leaves() {
    let view = TestView::device();
    let held = held("Spending", true, 0);
    let cx = on(&view, &held);
    let mut state = checklist_run(&cx);
    let list = items(state.inner());
    let _ = press_drawn(&mut state, &cx, false, Pressing::Open(Step::Item(list[0])));
    assert_eq!(state.inner().at(), Step::Item(list[0]));
    let (texts, _) = drawn(&state, &cx, false);
    let title = with_show(
        |show| match ShowFlow::title(state.inner(), state.inner().at(), show) {
            faraday_kernel::Line::Filled(t) => t.as_str().to_owned(),
            faraday_kernel::Line::Fixed(t) => t.to_owned(),
        },
    );
    assert!(texts.contains(&title), "the card's title is the item's");
    // On to the second item: the way back is still named after the checklist.
    let _ = press_drawn(&mut state, &cx, false, Pressing::continue_hit());
    let at = state.inner().at();
    assert_eq!(at, Step::Item(list[1]));
    let steps = state.inner().steps().list;
    assert_eq!(
        ShowFlow::before(state.inner(), at, &steps),
        Some(Step::Checklist)
    );
    let _ = press_bar(&mut state, &cx, Pressing::Back);
    assert_eq!(state.inner().at(), Step::Checklist);
    let out = press_bar(&mut state, &cx, Pressing::Back).outs;
    assert!(matches!(out.as_slice(), [Out::Leave(Ending::Left)]));
}

/// Invariant: Change the plan under the checklist opens the plan card, and Make the checklist there returns to the checklist with the items as Your choices' rows.
/// Regression: The plan's way back lost when it left Your choices, or the items missing after the plan is made again.
/// Owner: app
#[test]
fn change_the_plan_returns_to_the_questions_and_make_the_checklist_comes_back() {
    let view = TestView::device();
    let held = held("Spending", true, 0);
    let cx = on(&view, &held);
    let mut state = checklist_run(&cx);
    let (texts, _) = drawn(&state, &cx, false);
    assert!(texts.iter().any(|t| t == EN.backup_change_the_plan));
    let _ = press_drawn(&mut state, &cx, false, Pressing::Own(Press::ChangePlan));
    assert_eq!(state.inner().at(), Step::Plan);
    let (_, hits) = drawn(&state, &cx, false);
    assert!(
        !hits
            .iter()
            .any(|p| matches!(p, Pressing::Open(Step::Item(_))))
    );
    let _ = press_drawn(&mut state, &cx, false, Pressing::continue_hit());
    assert_eq!(state.inner().at(), Step::Checklist);
    let first = Step::Item(items(state.inner())[0]);
    assert!(drawn(&state, &cx, false).1.contains(&Pressing::Open(first)));
}

/// Invariant: On the small panel the sheet of Your choices lists the items, and a row pressed opens its item and shuts the sheet.
/// Regression: The sheet listing the three steps, or staying open over the item's card.
/// Owner: app
#[test]
fn the_small_panels_sheet_lists_the_items_and_a_row_opens_one_and_shuts_it() {
    let view = TestView::device();
    let held = held("Spending", true, 0);
    let cx = on(&view, &held);
    let mut state = checklist_run(&cx);
    let first = Step::Item(items(state.inner())[0]);
    assert!(!drawn(&state, &cx, true).1.contains(&Pressing::Open(first)));
    let _ = press_bar(&mut state, &cx, Pressing::ChoicesOpen);
    assert!(drawn(&state, &cx, true).1.contains(&Pressing::Open(first)));
    let _ = press_drawn(&mut state, &cx, true, Pressing::Open(first));
    assert_eq!(state.inner().at(), first);
    assert!(!state.choices_open());
}
