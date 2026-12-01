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
use faraday_plan::Item;
use faraday_present::ShowFlow;
use faraday_strings::EN;
use faraday_text::Text;
use faraday_vault::xor::XorFacts;

use crate::{BackUp, From, Out, Own, Press, Refusal, Step};

/// What the session holds: its keys and its wallets, which `TestView` leaves empty.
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

/// The wallet `name` of the test kit, over the first test seed's key (loaded, or not), the
/// first one given a Seed XOR set of `parts` parts when it is.
fn held(name: &str, load: bool, parts: usize) -> Held {
    let c = test_compute();
    let mut keys = Keys::on(Network::Testnet);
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
        return Held {
            keys,
            wallets: Vec::new(),
        };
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
            }]
        })
        .unwrap_or_default();
    Held { keys, wallets }
}

/// A context over `held` in place of the empty session of the test view.
fn on<'a>(view: &'a TestView, held: &'a Held) -> Ctx<'a> {
    let mut cx = view.ctx();
    cx.view.session = held;
    cx
}

fn begun(cx: &Ctx<'_>) -> BackUp {
    let (mut flow, _) = <BackUp as StepFlow>::start(&mut Carried::empty(), cx);
    let own = Own::Begin {
        wallet: WalletId::minted(0),
        from: From::Wallet,
    };
    assert!(flow.refuses(&own, &cx.view).is_none());
    let out = seen(flow.own(own, cx)).outs;
    assert!(matches!(out.as_slice(), [Out::Open(crate::Page::Backup)]));
    flow
}

/// The checklist stage of a begun backup.
fn checklist(cx: &Ctx<'_>) -> BackUp {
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
    match flow.refuses(&Own::Open(1), &cx.view) {
        Some(Refusal::Waits(title)) => assert_eq!(title.kind, crate::Kind::Templates),
        other => panic!("not refused as waiting: {:?}", other.is_some()),
    }
    assert!(flow.refuses(&Own::Open(0), &cx.view).is_none());
    // The templates are done by their own press, which opens the next item.
    assert!(flow.refuses(&Own::Next(0), &cx.view).is_none());
    let _ = flow.own(Own::Next(0), &cx);
    assert_eq!(flow.open_row(), Some(1));
    assert_eq!(flow.at(), Step::Item);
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
    let _ = flow.own(Own::Next(0), &cx);
    assert!(matches!(items(&flow)[1], Item::Copy(0)));
    // The copy is not checked: no way on, and Done on the checklist is refused.
    assert!(matches!(
        flow.refuses(&Own::Next(1), &cx.view),
        Some(Refusal::NotDone)
    ));
    assert!(matches!(flow.forward(&cx), Err(Refusal::NotDone)));
    let _ = flow.own(Own::Copied { seed: 0 }, &cx);
    assert!(flow.refuses(&Own::Next(1), &cx.view).is_none());
    assert!(flow.forward(&cx).is_ok());
}

/// Invariant: The checklist ends the backup only when every item is done: with items left Done is refused, and with all done it ends the flow as Finished.
/// Regression: Done on the checklist ended the backup with items left.
/// Owner: app
#[test]
fn the_backup_ends_only_when_every_item_is_done() {
    let view = TestView::device();
    let held = held("Spending", true, 0);
    let cx = on(&view, &held);
    let mut flow = begun(&cx);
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
    let _ = flow.own(Own::Next(0), &cx);
    let _ = flow.own(Own::Copied { seed: 0 }, &cx);
    assert!(matches!(flow.forward(&cx), Err(Refusal::NotDone)) || flow.open_row().is_some());
    let _ = flow.own(Own::Next(1), &cx);
    // Only the envelopes are left, and the checklist does not end under them.
    assert!(!flow.rows()[2].done);
    let _ = flow.back();
    assert!(matches!(flow.forward(&cx), Err(Refusal::ItemsLeft)));
    let _ = flow.own(Own::Next(2), &cx);
    let _ = flow.back();
    let Ok(fx) = flow.forward(&cx) else {
        panic!("items are left: {:?}", flow.rows());
    };
    assert!(matches!(
        seen(fx).outs.as_slice(),
        [Out::Leave(Ending::Finished)]
    ));
}

/// Invariant: A key that already has a set of Seed XOR parts is split again only where the plan can keep the old set: past the old sets the plan keeps, new parts are refused and the plan is left as it was.
/// Regression: Making new parts again for a key whose plan could keep no more old sets dropped parts the person still held on paper.
/// Owner: app
#[test]
fn seed_xor_parts_are_not_made_again_where_the_plan_keeps_no_old_set() {
    let view = TestView::device();
    let held = held("Spending", true, 2);
    let cx = on(&view, &held);
    let mut flow = begun(&cx);
    assert_eq!(flow.parts_of(0), 2);
    let made = |n: u8| Own::PartsMade {
        seed: 0,
        parts: vec![[n, 1, 1, 1], [n, 2, 2, 2]],
    };
    // The plan keeps up to four old sets of a seed.
    for n in 1..=faraday_plan::xor::MAX_OLD_SETS as u8 {
        assert!(flow.refuses(&made(n), &cx.view).is_none());
        let _ = flow.own(made(n), &cx);
    }
    let before = flow.answers().clone();
    assert!(matches!(
        flow.refuses(&made(9), &cx.view),
        Some(Refusal::NoMoreOldParts)
    ));
    let _ = flow.own(made(9), &cx);
    assert_eq!(*flow.answers(), before);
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
    flow.at_lock();
    assert!(!flow.begun());
    assert!(flow.rows().is_empty());
    assert!(!flow.holds().any());
    assert_eq!(*flow.answers(), faraday_plan::Answers::default());
    assert!(flow.marks().copied.is_empty() && flow.marks().parts.is_empty());
}
