//! Back up's board on a wallet whose backup is past its lock: it shows the plan the wallet's flow
//! keeps, and a change of it is the flow's to take (`docs/BACKUP-FLOW.md` §15.8).

use faraday_app_test::{TestView, with_show};
use faraday_kernel::{Ctx, Line, WalletId};
use faraday_strings::EN;
use faraday_text::Text;

use crate::board::BoardPress;
use crate::tests::{Run, begun_run, held, on, tell};
use crate::{From, Out, Own, PlanNow, Returned};

fn checksum(cx: &Ctx<'_>) -> Text {
    let wallet = cx.view.session.wallet(WalletId::minted(0));
    Text::of(wallet.expect("the wallet").policy.checksum())
}

/// Back up begun on the wallet, told by its flow that it is past its lock.
fn past_its_lock(cx: &Ctx<'_>) -> Run {
    let mut flow = begun_run(cx);
    let marks = Box::new(Returned::default());
    let wallet = WalletId::minted(0);
    let _ = tell(&mut flow, cx, Own::MarksKept { wallet, marks });
    flow
}

/// The flow's plan: Back up's own with one more vault, and a passphrase known of its first seed.
fn its_plan(flow: &Run, checksum: Text) -> PlanNow {
    let mut shape = flow.inner().shape().clone();
    shape.seeds[0].passphrase = true;
    let mut answers = flow.inner().answers().clone();
    answers.custom = true;
    answers.add_vault(&shape);
    PlanNow {
        checksum,
        shape,
        answers,
    }
}

/// How many vaults the plan's map has.
fn vaults(plan: &faraday_plan::Answers) -> usize {
    let map = plan.map.as_deref().unwrap_or_default();
    let vault = |s: &&faraday_plan::Spot| matches!(s.at, faraday_plan::At::Vault(_));
    map.iter().filter(vault).count()
}

/// The answers a press on the board sends to the flow, and what is said.
fn press(
    flow: &mut Run,
    p: BoardPress,
    cx: &Ctx<'_>,
) -> (Option<faraday_plan::Answers>, Vec<String>) {
    let fx = tell(flow, cx, Own::Board(p));
    let sent = fx.outs.into_iter().find_map(|o| match o {
        Out::PlanChanged { checksum: c, to } if c == checksum(cx) => Some(*to),
        _ => None,
    });
    let line = |words: Line| match words {
        Line::Fixed(t) => t.to_owned(),
        Line::Filled(t) => t.as_str().to_owned(),
    };
    let said = fx.notes.iter().map(|n| with_show(|s| line(n.words(s))));
    (sent, said.collect())
}

/// Invariant: Past its lock Back up's board shows the plan the flow keeps, with what the flow knows of a seed whose key is not here; a change of it is sent to the flow, and the board shows it only once the flow has it.
/// Regression: The board showed the plan a vault had or the defaults, and a change made there went nowhere, so the vault the person added was never made.
/// Owner: app
#[test]
fn a_change_past_the_lock_is_the_flows_to_take() {
    let view = TestView::device();
    let held = held("Spending", false, 0);
    let cx = on(&view, &held);
    let mut flow = past_its_lock(&cx);
    let its = its_plan(&flow, checksum(&cx));
    let kept = its.answers.clone();
    let _ = tell(&mut flow, &cx, Own::PlanNow(Box::new(its)));
    assert!(*flow.inner().answers() == kept && flow.inner().shape().seeds[0].passphrase);
    let (sent, said) = press(&mut flow, BoardPress::AddVault, &cx);
    let sent = sent.expect("the change goes to the flow");
    assert_eq!(vaults(&sent), vaults(&kept) + 1);
    assert!(said.is_empty() && *flow.inner().answers() == kept);
    let now = PlanNow {
        checksum: checksum(&cx),
        shape: flow.inner().kept_shape().clone(),
        answers: sent.clone(),
    };
    let _ = tell(&mut flow, &cx, Own::PlanNow(Box::new(now)));
    assert!(*flow.inner().answers() == sent);
}

/// Invariant: Where the flow gave no plan, as the wallet is loaded with its keys in another order, a change on the board is refused in words and goes nowhere; a plan of another wallet is not taken.
/// Regression: The answers went to the flow as they stood, whose seeds are numbered the other way, so a vault would have taken another seed than the board showed.
/// Owner: app
#[test]
fn a_plan_in_another_order_of_the_keys_is_not_changed_here() {
    let view = TestView::device();
    let held = held("Savings", true, 0);
    let cx = on(&view, &held);
    let mut flow = past_its_lock(&cx);
    let its = its_plan(&flow, Text::of("zxcv5678"));
    let kept = flow.inner().answers().clone();
    let _ = tell(&mut flow, &cx, Own::PlanNow(Box::new(its)));
    assert!(*flow.inner().answers() == kept);
    let (sent, said) = press(&mut flow, BoardPress::Customize, &cx);
    assert!(sent.is_none() && *flow.inner().answers() == kept);
    assert_eq!(said, [EN.plan_store_other_key_order]);
}

/// Invariant: Back up this key, on a wallet whose backup is past its lock, shows the board of the plan its flow keeps: no checklist is made, and nothing says the backup is done.
/// Regression: The quick paper backup had made its own checklist before the flow answered, and with the words typed back before the lock it ended on "Backup done" while the vault's stick was still to write.
/// Owner: app
#[test]
fn a_keys_backup_past_its_lock_shows_the_board() {
    let view = TestView::device();
    let held = held("Spending", true, 0);
    let cx = on(&view, &held);
    let key = cx.view.session.keys().info(0).expect("a key").fingerprint;
    let (mut state, _) = super::quick_support::begun_quick(&cx, From::Key(key));
    assert!(state.inner().quick().is_some());
    let wallet = WalletId::minted(0);
    let marks = Box::new(Returned {
        typed: vec![0],
        ..Returned::default()
    });
    let _ = tell(&mut state, &cx, Own::MarksKept { wallet, marks });
    let its = its_plan(&state, checksum(&cx));
    let _ = tell(&mut state, &cx, Own::PlanNow(Box::new(its)));
    let flow = state.inner();
    assert!(flow.quick().is_none() && flow.past_lock());
    assert!(flow.stage() == crate::state::Stage::Plan && flow.view().is_some());
}
