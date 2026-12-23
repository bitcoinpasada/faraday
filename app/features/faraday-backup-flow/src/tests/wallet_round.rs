//! A wallet's Copy the key in the round for a vault added after its lock (`docs/BACKUP-FLOW.md`
//! §15.8): what the vault owner is asked, and what the card does with each answer.

use faraday_app_test::{Seen, TestView, changed, seen};
use faraday_bip::keys::Fingerprint;
use faraday_kernel::shared::AnyChange;
use faraday_kernel::vaults::{self, Change, CopyAsk, CopyStop, WalletCopied, WalletCopy};
use faraday_kernel::{Ctx, Done, FlowMsg, StepFlow};
use faraday_text::Text;

use crate::kind::Step;
use crate::msg::KeepPress;
use crate::tests::plan_after_lock::past_the_lock;
use crate::{BackupFlow, Own, VaultPlan};

/// The identifier of the vault added.
const ADDED: [u8; 32] = [7; 32];

/// A wallet's flow at the round's Make card: its keys in Vault 1, Vault 2 added since, both open.
fn in_the_round() -> BackupFlow {
    let mut f = past_the_lock(|_| ());
    let vault = |salt| VaultPlan {
        existing: true,
        file: Some(Text::of("v.kdbx")),
        salt: Some(salt),
        ..VaultPlan::default()
    };
    f.plan.vaults = vec![vault([9; 32]), vault(ADDED)];
    f.plan.places = vec![vec![0], vec![1]];
    f.made_in = vec![0];
    f.adding = true;
    f.step = Step::Make;
    let (_, id) = faraday_testkit::open_vault_of(Vec::new()).expect("a vault");
    f.live.opened = vec![([9; 32], id), (ADDED, id)];
    f
}

/// The one copy `fx` asks of the vault owner.
fn asked(fx: Seen<FlowMsg<Step, Own>, crate::Out>) -> WalletCopy {
    let change = fx.changes.into_iter().next().expect("one change");
    wallet_copy(changed(change).0)
}

fn wallet_copy(change: AnyChange) -> WalletCopy {
    match change {
        AnyChange::Vaults(Change::WalletCopy(ask)) => *ask,
        _ => panic!("another change"),
    }
}

/// Copy the key pressed, and the owner's answer `done`.
fn copied(f: &mut BackupFlow, cx: &Ctx<'_>, done: Result<WalletCopied, CopyStop>) -> WalletCopy {
    let Ok(fx) = f.make(cx) else {
        panic!("Copy the key is refused")
    };
    let change = seen(fx).changes.into_iter().next().expect("one change");
    let (change, reply) = changed(change);
    let answer = reply(Done::Vaults(vaults::Done::WalletCopy(done))).0;
    let FlowMsg::Own(answer) = answer else {
        panic!("the answer is the flow's own")
    };
    let _ = f.own(answer, cx);
    wallet_copy(change)
}

fn nothing() -> WalletCopied {
    WalletCopied {
        before: vec![(ADDED, vec![Text::of("seed0")])],
        others: Vec::new(),
    }
}

/// Invariant: Copy the key asks the vault owner to fill the vault added alone, naming the one that holds the keys as it is; once it is filled the round is over, the flow is at its lock with the wallet in both vaults, and what the vault held before is kept.
/// Regression: The press looked for a GPG or Secure Boot record, found none in a wallet's vaults and copied nothing, so a vault added after the lock was never filled.
/// Owner: app
#[test]
fn a_wallets_copy_fills_the_vault_added_and_goes_on_to_the_lock() {
    let view = TestView::device().with_selftest_passed();
    let mut f = in_the_round();
    let ask = copied(&mut f, &view.ctx(), Ok(nothing()));
    let vaults: Vec<_> = ask.vaults.iter().map(|v| (v.id, v.added)).collect();
    assert_eq!(vaults, [([9; 32], false), (ADDED, true)]);
    assert_eq!(f.made_in, [0, 1]);
    assert!(!f.adding);
    assert_eq!(f.step, Step::Lock);
    let before = &f.wallet.as_ref().expect("a wallet").before;
    assert!(
        before
            .iter()
            .any(|(salt, held)| *salt == ADDED && held.len() == 1)
    );
}

/// Invariant: A seed kept only on paper stops the copy: the round goes on, and the card names the seed to add from its copy.
/// Regression: The copy stopped with no word of which seed was missing, or the vault counted as filled without it.
/// Owner: app
#[test]
fn a_seed_only_on_paper_stops_the_copy_and_is_named() {
    let view = TestView::device().with_selftest_passed();
    let mut f = in_the_round();
    copied(&mut f, &view.ctx(), Err(CopyStop::OnPaper(1)));
    assert!(f.adding);
    assert_eq!((f.step, &f.made_in[..]), (Step::Make, &[0][..]));
    assert_eq!(f.on_paper().map(Text::as_str), Some("9a6a2580"));
}

/// Invariant: Where a seed's record would keep a BIP-85 origin the person is asked first; Cancel copies nothing, and Save sends the copy again with the field they left out.
/// Regression: The origin went into the added vault unasked, or the choice was dropped and the same question came again.
/// Owner: app
#[test]
fn the_copy_goes_on_with_what_the_person_left_out() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut f = in_the_round();
    let asks = || {
        Err(CopyStop::Asks(vec![CopyAsk {
            fingerprint: Fingerprint([1, 2, 3, 4]),
            label: Text::of("Spending"),
            fields: vec![5],
        }]))
    };
    copied(&mut f, &cx, asks());
    let cancelled = seen(f.keep_press(KeepPress::Cancel, &cx));
    assert!(cancelled.changes.is_empty() && f.adding);
    let again = copied(&mut f, &cx, asks());
    assert!(again.asked.is_empty(), "nothing was answered");
    let _ = f.keep_press(KeepPress::Tick(0, 0), &cx);
    let ask = asked(seen(f.keep_press(KeepPress::Save, &cx)));
    assert_eq!(ask.asked, [(Fingerprint([1, 2, 3, 4]), vec![5])]);
}
