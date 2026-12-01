//! The plan the open vaults keep for the wallet, as a person backing it up would notice: Back up
//! begins from the last plan saved, refuses a Make over a plan of the other key order, and puts
//! the plan in the vaults when the checklist is made.

use faraday_app_test::{TestView, seen, test_compute};
use faraday_bip::keys::Network;
use faraday_bip::policy::WalletPolicy;
use faraday_crypto::Zeroizing;
use faraday_kernel::session::{WalletSource, WalletView};
use faraday_kernel::vaults;
use faraday_kernel::{Carried, Edits, StepFlow, WalletId};
use faraday_keys::Keys;
use faraday_keys::job::StretchJob;
use faraday_keys::vault::{OpenVaults, SEAL_RANDOM_LEN, VaultId};
use faraday_text::Text;
use faraday_text::secret::SecretText;
use faraday_vault::Record;
use faraday_vault::records::{field, kind};

use crate::tests::{Held, begun, on};
use crate::{BackUp, Own, Refusal};

struct Shelf(OpenVaults, VaultId);

impl vaults::Read for Shelf {
    fn open(&self) -> &OpenVaults {
        &self.0
    }
    fn current(&self) -> Option<VaultId> {
        Some(self.1)
    }
    fn edits(&self) -> Edits {
        Edits::NONE
    }
}

/// The testkit's 2 of 3 wallet with its keys in the written order, and with the first and last
/// swapped (a sorted multisig is the same wallet either way).
fn wallets() -> (WalletPolicy, WalletPolicy) {
    let c = test_compute();
    let text = faraday_testkit::savings();
    let bare = text.split('#').next().unwrap_or_default().to_string();
    let inner = bare
        .strip_prefix("wsh(sortedmulti(2,")
        .and_then(|t| t.strip_suffix("))"))
        .unwrap_or_default();
    let keys: Vec<&str> = inner.split(',').collect();
    assert_eq!(keys.len(), 3);
    let swapped = format!("wsh(sortedmulti(2,{},{},{}))", keys[2], keys[1], keys[0]);
    (
        WalletPolicy::parse_any(c, &bare).expect("a wallet"),
        WalletPolicy::parse_any(c, &swapped).expect("the same wallet"),
    )
}

fn held_of(policy: &WalletPolicy) -> Held {
    Held::of(
        Keys::on(Network::Testnet),
        vec![WalletView {
            id: WalletId::minted(0),
            name: Text::of("Savings"),
            policy: policy.clone(),
            source: WalletSource::Made,
            checked: true,
            network: Network::Testnet,
        }],
    )
}

/// An open vault holding one plan record of `policy`, with these answers.
fn shelf(policy: &WalletPolicy, answers: &faraday_plan::Answers) -> Shelf {
    let mut store = OpenVaults::default();
    let file = StretchJob::make(
        [1; 16],
        Text::of("t"),
        faraday_vault::Cost {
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
    .unwrap_or_default();
    let stretched = StretchJob::open(file, SecretText::of("abc")).run(test_compute());
    let Ok((id, _)) = store.adopt(stretched) else {
        panic!("the vault file opens")
    };
    let record = Record::new(kind::PLAN)
        .with(
            field::PLAN_WALLET,
            policy.to_descriptor_checksummed().as_bytes(),
        )
        .with(field::PLAN_ANSWERS, answers.to_text().as_bytes());
    assert!(store.insert(id, record).is_some());
    Shelf(store, id)
}

/// The answers a begun backup of `policy` starts from, with the files in the other form.
fn saved_answers(policy: &WalletPolicy, split: bool) -> faraday_plan::Answers {
    let view = TestView::device().with_selftest_passed();
    let held = held_of(policy);
    let cx = on(&view, &held);
    let flow = begun(&cx);
    let mut answers = flow.answers().clone();
    answers.form = [false, true];
    answers.split = split;
    answers
}

/// Invariant: Back up for a wallet begins from the plan an open vault saved for it, not from the defaults.
/// Regression: Begin ignored the open vaults, so every backup began from the defaults and the person's earlier answers were asked again.
/// Owner: app
#[test]
fn back_up_begins_from_the_plan_a_vault_saved() {
    let (policy, _) = wallets();
    let saved = saved_answers(&policy, false);
    let view = TestView::device()
        .with_selftest_passed()
        .with_vaults(Box::new(shelf(&policy, &saved)));
    let held = held_of(&policy);
    let cx = on(&view, &held);
    let flow = begun(&cx);
    assert_eq!(flow.answers().form, [false, true]);
    assert!(!flow.other_order());
}

/// Invariant: A vault keeping the wallet's plan for the same keys in another order, whose shares the wallet does not read, refuses Make the checklist and Make a share, so the plan and its shares are not lost.
/// Regression: Make went ahead and the plan written over the other order's lost the shares only that plan held.
/// Owner: app
#[test]
fn a_plan_of_the_other_key_order_refuses_a_make() {
    let (policy, other) = wallets();
    let saved = saved_answers(&policy, true);
    let view = TestView::device()
        .with_selftest_passed()
        .with_vaults(Box::new(shelf(&policy, &saved)));
    let held = held_of(&other);
    let cx = on(&view, &held);
    let mut flow = begun(&cx);
    assert!(flow.other_order());
    assert!(matches!(flow.forward(&cx), Err(Refusal::OtherKeyOrder)));
    assert!(matches!(
        flow.refuses(&Own::SetMake, &cx.view),
        Some(Refusal::OtherKeyOrder)
    ));
    // The wallet whose order the plan was kept for makes its checklist.
    let held = held_of(&policy);
    let cx = on(&view, &held);
    let mut flow = begun(&cx);
    assert!(!flow.other_order());
    assert!(flow.forward(&cx).is_ok());
}

/// Invariant: Make the checklist puts the plan in the open vaults: one change to the vault owner (what it holds is the owner's test).
/// Regression: Back up never asked for a save, so a plan was lost with the session and no vault ever kept one.
/// Owner: app
#[test]
fn make_the_checklist_saves_the_plan() {
    let (policy, _) = wallets();
    let view = TestView::device().with_selftest_passed();
    let held = held_of(&policy);
    let cx = on(&view, &held);
    let (mut flow, _) = <BackUp as StepFlow>::start(&mut Carried::empty(), &cx);
    drop(flow.own(
        Own::Begin {
            wallet: WalletId::minted(0),
            from: crate::From::Wallet,
        },
        &cx,
    ));
    let fx = flow.forward(&cx).expect("the checklist is made");
    assert_eq!(
        seen(fx).changes.len(),
        1,
        "the plan goes to the vault owner"
    );
}

/// Invariant: A vault opened after Back up began, keeping the wallet's plan for the other key order, refuses Make the checklist at the press.
/// Regression: The other key order was read once at Begin, so a vault unlocked later was not counted and the plan saved over its shares came back refused with no word.
/// Owner: app
#[test]
fn a_vault_opened_later_with_the_other_key_orders_plan_refuses_the_make() {
    use faraday_kernel::Notice;
    use faraday_kernel::shared::Changed;
    let (policy, other) = wallets();
    let saved = saved_answers(&policy, true);
    let held = held_of(&other);
    let first = TestView::device().with_selftest_passed();
    let mut flow = begun(&on(&first, &held));
    assert!(!flow.other_order());
    let shelf = shelf(&policy, &saved);
    let id = shelf.1;
    let view = TestView::device()
        .with_selftest_passed()
        .with_vaults(Box::new(shelf));
    let cx = on(&view, &held);
    drop(flow.notice(
        &Notice::Shared(&Changed::Vaults(vaults::Changed::Opened(id))),
        &cx,
    ));
    assert!(matches!(flow.forward(&cx), Err(Refusal::OtherKeyOrder)));
}

/// Invariant: A save the open vaults refuse is said, and the board's edits wait for the next save; one they take clears the edits.
/// Regression: The refusal was dropped with no word, and the edits were forgotten whether or not any vault kept them.
/// Owner: app
#[test]
fn a_refused_plan_save_is_said_and_keeps_the_boards_edits() {
    let (policy, _) = wallets();
    let view = TestView::device().with_selftest_passed();
    let held = held_of(&policy);
    let cx = on(&view, &held);
    let mut flow = begun(&cx);
    flow.note_edit(faraday_plan::Edit::Clear(faraday_plan::At::Software));
    let fx = seen(flow.own(
        Own::PlanSaved(Err(vaults::PlanRefusal::NoRoom)),
        &cx,
    ));
    assert_eq!(fx.notes.len(), 1);
    assert_eq!(flow.edits().len(), 1);
    let fx = seen(flow.own(Own::PlanSaved(Ok(())), &cx));
    assert!(fx.notes.is_empty());
    assert!(flow.edits().is_empty());
}
