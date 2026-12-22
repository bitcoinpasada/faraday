//! The Path step of a wallet with several ways (WALLETS §4): each way with its keys, its waits and
//! whether the transaction's inputs have aged enough for it, chosen by a press on its drawn row; a
//! way not aged enough refused with its reason; the way chosen deciding how many signatures are
//! needed and which keys sign.

use faraday_app_test::TestView;
use faraday_bip::bitcoin;
use faraday_kernel::{FlowMsg, Line, StepFlow, route};
use faraday_organisms::Offered;
use faraday_organisms::content::Block;
use faraday_port::Text;
use faraday_present::{FlowPress, ShowFlow};
use faraday_strings::EN;
use faraday_testkit::{TestWallet, kits, test_seeds, unsigned};

use crate::review_tests::{drawn_lines, tweaked};
use crate::sign_tests::{offered_flow, tap_continue};
use crate::{Own, Press, State, Step};

fn inheritance() -> TestWallet {
    kits()
        .into_iter()
        .find(|k| k.id == "inheritance")
        .expect("the inheritance kit")
}

/// The inheritance kit with its recovery way's wait replaced by `wait`.
fn inheritance_with(wait: &str) -> TestWallet {
    let mut kit = inheritance();
    kit.descriptor = kit.descriptor.replace("older(52560)", wait);
    kit
}

/// A Liana-shaped wallet whose primary way needs two seeds (test seeds 1 and 3, a `multi`) and
/// whose recovery way needs seed 2 alone after 52560 blocks: its fewest way needs one seed.
fn two_key_primary() -> TestWallet {
    let savings = kits().remove(0).descriptor;
    let inner = savings
        .split_once("sortedmulti(2,")
        .and_then(|(_, rest)| rest.split_once("))"))
        .map(|(keys, _)| keys)
        .expect("the savings kit's keys");
    let keys: Vec<&str> = inner.split(',').collect();
    TestWallet {
        id: "liana",
        name: "Liana",
        descriptor: format!(
            "wsh(or_d(multi(2,{},{}),and_v(v:pkh({}),older(52560))))",
            keys[0], keys[2], keys[1]
        ),
        cosigner: None,
        fee: 1_980,
    }
}

/// The kit's unsigned spend with its first input's sequence `sequence`, the transaction at
/// `version` and locktime `locktime`.
fn spend_of(kit: &TestWallet, sequence: u32, version: i32, locktime: u32) -> Vec<u8> {
    tweaked(&unsigned(kit).expect("a spend"), |p| {
        p.unsigned_tx.input[0].sequence = bitcoin::Sequence(sequence);
        p.unsigned_tx.version = bitcoin::transaction::Version(version);
        p.unsigned_tx.lock_time = bitcoin::absolute::LockTime::from_consensus(locktime);
    })
}

/// A session holding test seed 1 with `kit` loaded, the spend `bytes` opened on it.
fn opened(kit: &TestWallet, bytes: Vec<u8>) -> (TestView, State) {
    let tv = TestView::demo()
        .with_key(test_seeds()[0])
        .with_loaded_wallet(kit.clone());
    let flow = offered_flow(&tv, bytes);
    (tv, flow)
}

/// One way as the Path card draws it.
#[derive(Debug)]
struct Way {
    headline: String,
    supporting: String,
    tag: String,
    offered: bool,
    refused: bool,
    chosen: bool,
}

/// The ways the Path card draws, a row each.
fn ways(flow: &State, tv: &TestView) -> Vec<Way> {
    tv.showing(|view, show| {
        let mut out = Vec::new();
        for block in ShowFlow::card(flow.inner(), view, show).0 {
            if let Block::Rows(rows) = block {
                for r in rows {
                    if !matches!(
                        r.offered,
                        Offered::Yes(FlowPress::Own(Press::Way(_)))
                            | Offered::Refused(FlowPress::Own(Press::Way(_)), _)
                    ) {
                        continue;
                    }
                    out.push(Way {
                        headline: r.headline.as_str().to_string(),
                        supporting: r.supporting.as_str().to_string(),
                        tag: r
                            .trailing
                            .as_ref()
                            .map_or(String::new(), |t| t.0.as_str().to_string()),
                        offered: matches!(r.offered, Offered::Yes(_)),
                        refused: matches!(r.offered, Offered::Refused(..)),
                        chosen: r.chosen,
                    });
                }
            }
        }
        out
    })
}

/// A press on way `k`'s drawn row, through the flow's root: the refusal's words where it is
/// refused.
fn press_way(flow: &mut State, tv: &TestView, k: u8) -> Option<String> {
    let drawn = tv.showing(|view, show| {
        ShowFlow::card(flow.inner(), view, show).0.into_iter().any(|b| match b {
            Block::Rows(rows) => rows.into_iter().any(|r| {
                matches!(r.offered, Offered::Yes(FlowPress::Own(Press::Way(n))) | Offered::Refused(FlowPress::Own(Press::Way(n)), _) if n == k)
            }),
            _ => false,
        })
    });
    assert!(drawn, "way {k} is drawn");
    let fx = faraday_app_test::seen(route::<crate::Spend>(
        flow,
        FlowMsg::Own(Own::Press(Press::Way(k))),
        &tv.ctx(),
    ));
    fx.refused.first().map(|note| {
        tv.showing(|_, show| match note.words(show) {
            Line::Fixed(t) => t.to_string(),
            Line::Filled(t) => t.as_str().to_string(),
        })
    })
}

fn continue_offered(flow: &State, tv: &TestView) -> bool {
    tv.showing(|view, show| {
        faraday_present::onward_button(flow.inner(), view, show)
            .is_some_and(|b| matches!(b.offered, Offered::Yes(_)))
    })
}

/// Invariant: Path lists the primary way and the recovery way with their keys and waits; a recovery way whose wait the inputs have not aged for reads so, is drawn refused, and its press says the sequence does not allow it and chooses nothing; Continue waits for a choice, and the primary way's press chooses it, after which Continue goes on to Transaction and Your choices says the way.
/// Regression: Path drew only "Not reached yet", so a spend of a recovery wallet could not say which way it took nor refuse one whose timelock had not passed.
/// Owner: app
#[test]
fn a_recovery_way_not_aged_is_refused_and_the_primary_is_chosen() {
    let kit = inheritance();
    let (tv, mut flow) = opened(&kit, spend_of(&kit, 0xffff_fffd, 2, 0));
    assert_eq!(flow.inner().at(), Step::Path);
    let drawn = ways(&flow, &tv);
    assert_eq!(drawn.len(), 2, "{drawn:?}");
    assert_eq!(drawn[0].headline, Text::fill(EN.step_path, &["1"]).as_str());
    assert!(drawn[0].supporting.contains(EN.step_no_wait), "{drawn:?}");
    assert!(drawn[0].offered && !drawn[0].chosen, "{drawn:?}");
    let waits = Text::fill(
        EN.step_waits,
        &[Text::fill(EN.psbt_wait_blocks, &["52560"]).as_str()],
    );
    assert!(drawn[1].supporting.contains(waits.as_str()), "{drawn:?}");
    assert_eq!(drawn[1].tag, EN.step_path_not_aged);
    assert!(drawn[1].refused, "{drawn:?}");
    assert!(!continue_offered(&flow, &tv), "Continue waits for a way");

    assert_eq!(
        press_way(&mut flow, &tv, 1).as_deref(),
        Some(EN.step_this_transaction)
    );
    assert!(ways(&flow, &tv).iter().all(|w| !w.chosen));

    assert_eq!(press_way(&mut flow, &tv, 0), None);
    assert!(ways(&flow, &tv)[0].chosen);
    tap_continue(&mut flow, &tv);
    assert_eq!(flow.inner().at(), Step::Transaction);
    let said =
        tv.showing(|_, show| ShowFlow::choice(flow.inner(), &crate::Answer(Step::Path), show).line);
    assert!(
        matches!(&said, Line::Filled(t) if t.as_str() == Text::fill(EN.step_path, &["1"]).as_str()),
        "Your choices says the way"
    );
}

/// Invariant: A recovery way is aged only where every input's sequence counts blocks up to its wait and the transaction is version 2 or later: at the wait it reads aged and its press chooses it; a version 1 transaction, or a second input whose sequence is short of the wait, leaves it refused.
/// Regression: Path read only the first input's sequence and no version, so a transaction that no node would mine under the recovery script (BIP 68 and BIP 112 enforce the wait on every input, and only from version 2) was shown as able to take it.
/// Owner: app
#[test]
fn a_recovery_way_is_aged_only_where_every_input_and_the_version_allow_it() {
    let kit = inheritance();
    let (tv, mut flow) = opened(&kit, spend_of(&kit, 52_560, 2, 0));
    let drawn = ways(&flow, &tv);
    assert_eq!(drawn[1].tag, EN.step_path_aged);
    assert!(drawn[1].offered, "{drawn:?}");
    assert_eq!(press_way(&mut flow, &tv, 1), None);
    assert!(ways(&flow, &tv)[1].chosen);

    let (tv, flow) = opened(&kit, spend_of(&kit, 52_560, 1, 0));
    assert!(
        ways(&flow, &tv)[1].refused,
        "a version 1 transaction has no relative wait"
    );

    let two_inputs = tweaked(&spend_of(&kit, 52_560, 2, 0), |p| {
        let mut second = p.unsigned_tx.input[0].clone();
        second.previous_output.vout = 1;
        second.sequence = bitcoin::Sequence(100);
        p.unsigned_tx.input.push(second);
        p.inputs.push(p.inputs[0].clone());
    });
    let (tv, flow) = opened(&kit, two_inputs);
    assert!(ways(&flow, &tv)[1].refused, "the second input has not aged");
}

/// Invariant: A way with an absolute wait is aged only for a transaction whose locktime is a height that reaches it with no input final; else its press says the locktime does not allow it.
/// Regression: An `after` wait was always read as met, so a spend whose locktime is below it was offered the way.
/// Owner: app
#[test]
fn an_absolute_wait_is_met_only_by_the_locktime() {
    let kit = inheritance_with("after(800000)");
    let (tv, mut flow) = opened(&kit, spend_of(&kit, 0xffff_fffd, 2, 0));
    assert_eq!(
        press_way(&mut flow, &tv, 1).as_deref(),
        Some(EN.step_this_transaction_locktime)
    );
    let (tv, flow) = opened(&kit, spend_of(&kit, 0xffff_fffd, 2, 800_000));
    assert!(ways(&flow, &tv)[1].offered);
    let (tv, flow) = opened(&kit, spend_of(&kit, 0xffff_ffff, 2, 800_000));
    assert!(
        ways(&flow, &tv)[1].refused,
        "a final input turns the locktime off"
    );
}

/// Invariant: A wait counted in time is met only by a transaction that counts time: a relative one by a sequence of 512-second intervals that reaches it, never by as many blocks, and an absolute one by a locktime that is a time.
/// Regression: The unit of a wait is dropped as the numbers are compared, so a way that opens after a date is offered to a transaction locked to a block height, and the person signs what no node relays.
/// Owner: app
#[test]
fn a_wait_in_time_is_met_only_by_time() {
    const INTERVALS: u32 = 1 << 22;
    let relative = format!("older({})", INTERVALS | 1000);
    for (wait, sequence, locktime, met) in [
        (relative.as_str(), INTERVALS | 1000, 0, true),
        (relative.as_str(), INTERVALS | 999, 0, false),
        (relative.as_str(), 1000, 0, false),
        ("after(1700000000)", 0xffff_fffd, 1_700_000_000, true),
        ("after(1700000000)", 0xffff_fffd, 800_000, false),
        ("after(800000)", 0xffff_fffd, 1_700_000_000, false),
    ] {
        let kit = inheritance_with(wait);
        let (tv, flow) = opened(&kit, spend_of(&kit, sequence, 2, locktime));
        assert_eq!(
            ways(&flow, &tv)[1].offered,
            met,
            "{wait} {sequence} {locktime}"
        );
    }
}

/// Invariant: The way chosen decides how many signatures are needed: a primary way of two seeds chosen on a wallet whose recovery way needs one leaves Signers short with one of two, never "Can spend".
/// Regression: The count took the fewest seeds of any way, so one signature of a two-key primary read "Can spend" through a recovery way the transaction cannot take.
/// Owner: app
#[test]
fn the_way_chosen_sets_how_many_signatures_are_needed() {
    let kit = two_key_primary();
    let (tv, mut flow) = opened(&kit, spend_of(&kit, 0xffff_fffd, 2, 0));
    assert_eq!(press_way(&mut flow, &tv, 0), None);
    let mut seen = Vec::new();
    for _ in 0..6 {
        if flow.inner().at() == Step::Signers {
            break;
        }
        seen.push(flow.inner().at());
        tap_continue(&mut flow, &tv);
    }
    assert_eq!(flow.inner().at(), Step::Signers, "{seen:?}");
    let lines = drawn_lines(flow.inner(), &tv);
    let short = Text::fill(EN.signers_count_of_signatures, &["1", "2", "1"]);
    assert!(
        lines
            .iter()
            .any(|(k, t)| *k == "caution" && t == short.as_str()),
        "{lines:?}"
    );
    assert!(
        !lines.iter().any(|(_, t)| t == EN.signers_count_can_spend),
        "{lines:?}"
    );
}

/// Invariant: With the recovery way chosen on a spend whose inputs have aged for it, and only a primary way's key held, Sign is drawn refused; its press says no key of path 2 is in this session and asks the session for no signing.
/// Regression: Sign was offered with the session's keys whatever the way chosen, so a recovery spend held only by the primary key's device read as signable and signed for a way it does not take.
/// Owner: app
#[test]
fn sign_is_refused_where_no_key_of_the_way_chosen_is_held() {
    let kit = two_key_primary();
    let (tv, mut flow) = opened(&kit, spend_of(&kit, 52_560, 2, 0));
    assert_eq!(press_way(&mut flow, &tv, 1), None);
    let mut seen = Vec::new();
    for _ in 0..8 {
        if flow.inner().at() == Step::Sign {
            break;
        }
        seen.push(flow.inner().at());
        assert!(
            continue_offered(&flow, &tv),
            "{seen:?} {:?}",
            drawn_lines(flow.inner(), &tv)
        );
        tap_continue(&mut flow, &tv);
    }
    assert_eq!(flow.inner().at(), Step::Sign, "{seen:?}");
    let refused = tv.showing(|view, show| {
        ShowFlow::card(flow.inner(), view, show)
            .0
            .into_iter()
            .any(|b| match b {
                Block::Buttons(list) => list.into_iter().any(|b| {
                    matches!(
                        b.offered,
                        Offered::Refused(FlowPress::Own(Press::SignHere), _)
                    )
                }),
                _ => false,
            })
    });
    assert!(refused, "Sign is drawn refused");
    let fx = faraday_app_test::seen(route::<crate::Spend>(
        &mut flow,
        FlowMsg::Own(Own::Press(Press::SignHere)),
        &tv.ctx(),
    ));
    let why = fx.refused.first().map(|note| {
        tv.showing(|_, show| match note.words(show) {
            Line::Fixed(t) => t.to_string(),
            Line::Filled(t) => t.as_str().to_string(),
        })
    });
    let said = Text::fill(EN.step_path_no_key_here, &["2"]);
    assert_eq!(why.as_deref(), Some(said.as_str()));
    let asked = fx
        .changes
        .into_iter()
        .map(|c| faraday_app_test::changed(c).0)
        .filter(|c| {
            matches!(
                c,
                faraday_kernel::shared::AnyChange::Session(
                    faraday_kernel::shared::session::Change::Sign(_)
                )
            )
        })
        .count();
    assert_eq!(asked, 0, "nothing signs");
}
