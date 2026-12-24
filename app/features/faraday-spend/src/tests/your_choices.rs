//! Sign a transaction's Your choices: the outputs verified as change under Transaction, and the
//! wallet's keys under Signers with their marks, read from the rows the fill builds and pressed as
//! they are drawn.

use faraday_app_test::TestView;
use faraday_kernel::session::Signed;
use faraday_kernel::{FlowMsg, StepFlow, route};
use faraday_organisms::Offered;
use faraday_port::Text;
use faraday_port::bytes::Bytes;
use faraday_present::FlowPress;
use faraday_psbt::{InputSignature, SigKind, SignResult};
use faraday_strings::EN;
use faraday_testkit::{fingerprint, kits, spend, spend_complete, test_seeds, unsigned};

use crate::review_tests::tweaked;
use crate::sign_tests::{offered_flow, tap_continue};
use crate::{Own, Press, Spend, State, Step};

/// A row under a step's own in Your choices, as the fill builds it: what it reads first (a key's
/// fingerprint, or what an address is), its mark, its address, and the press it takes.
struct Sub {
    head: String,
    mark: Option<String>,
    address: Option<String>,
    press: Option<FlowPress<Step, Press>>,
}

/// The rows under the row of Your choices titled `title`.
fn subs(flow: &State, tv: &TestView, title: &str) -> Vec<Sub> {
    tv.showing(|view, show| {
        let model = faraday_present::fill(flow, view, show);
        model
            .choice_rows()
            .iter()
            .find(|r| r.title.as_str() == title)
            .map(|r| {
                r.subs
                    .iter()
                    .map(|s| Sub {
                        head: match &s.address {
                            Some(_) => s.name.as_str().to_string(),
                            None => s.fingerprint.as_str().to_string(),
                        },
                        mark: s.mark.as_ref().map(|m| m.as_str().to_string()),
                        address: s.address.as_ref().map(|a| a.as_str().to_string()),
                        press: match &s.offered {
                            Offered::Yes(p) => Some(p.clone()),
                            _ => None,
                        },
                    })
                    .collect()
            })
            .unwrap_or_default()
    })
}

/// The flow taken on by its drawn Continue until `step` is the open one.
fn continue_to(flow: &mut State, tv: &TestView, step: Step) {
    for _ in 0..8 {
        if flow.inner().at() == step {
            return;
        }
        tap_continue(flow, tv);
    }
    panic!("Continue never reached the step");
}

/// A press on a drawn row, sent through the flow's root.
fn pressed(flow: &mut State, tv: &TestView, press: FlowPress<Step, Press>) {
    let _ = route::<Spend>(flow, press.into(), &tv.ctx());
}

/// Invariant: Once Transaction is reached, an output verified as change of the wallet spent stands under Transaction's row in Your choices as its path on the change chain over its whole address, drawn in the pane; it takes no press while Transaction is open, and from a later step a press on it opens Transaction.
/// Regression: The payment's own change left out of Your choices, so the person cannot hold it against the wallet's change address at Check, or its row opening no step.
/// Owner: app
#[test]
fn a_verified_change_output_is_a_row_under_transaction_that_opens_it() {
    let tv = TestView::demo()
        .with_key(test_seeds()[0])
        .with_loaded_wallet(kits()[1].clone());
    let mut flow = offered_flow(&tv, unsigned(&kits()[1]).expect("a spend"));
    continue_to(&mut flow, &tv, Step::Transaction);
    // The spend's second output is its change, at 1/0.
    let change = flow.inner().open().expect("a spend").work.table.outputs[1]
        .to
        .address()
        .expect("an address")
        .to_owned();
    let label = Text::fill(EN.step_change_path, &["0"]);
    let rows = subs(&flow, &tv, EN.app_transaction);
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].head, label.as_str());
    assert_eq!(rows[0].address.as_deref(), Some(change.as_str()));
    assert!(rows[0].mark.is_none());
    assert!(
        rows[0].press.is_none(),
        "no press while Transaction is open"
    );
    // The pane stands as a sheet at this size: opened by its press, as a person opens it.
    pressed(&mut flow, &tv, FlowPress::ChoicesOpen);
    let drawn = tv.showing(|view, show| {
        let model = faraday_present::fill(&flow, view, show);
        faraday_app_test::texts_of((1000, 1400), |ui| {
            <Spend as faraday_present::Page>::draw(&model, ui)
        })
    });
    assert!(drawn.iter().any(|t| t == label.as_str()), "{drawn:?}");
    assert!(
        drawn.concat().replace(' ', "").contains(&change),
        "the address is drawn whole: {drawn:?}"
    );

    tap_continue(&mut flow, &tv);
    assert!(flow.inner().at() != Step::Transaction);
    let press = subs(&flow, &tv, EN.app_transaction)
        .into_iter()
        .find_map(|r| r.press)
        .expect("the change row takes a press");
    pressed(&mut flow, &tv, press);
    assert!(flow.inner().at() == Step::Transaction);
}

/// Invariant: Under Transaction, Your choices has a row only for an output the device verified as change: the same spend whose change output states no key origin has none, while the spend as made has its one.
/// Regression: An output that only comes back to an address listed as change, or a change row standing where the transaction has no verified change.
/// Owner: app
#[test]
fn no_change_row_stands_where_no_output_is_verified_change() {
    let tv = TestView::demo()
        .with_key(test_seeds()[0])
        .with_loaded_wallet(kits()[1].clone());
    let bytes = unsigned(&kits()[1]).expect("a spend");
    let mut verified = offered_flow(&tv, bytes.clone());
    continue_to(&mut verified, &tv, Step::Transaction);
    assert_eq!(subs(&verified, &tv, EN.app_transaction).len(), 1);

    let unclaimed = tweaked(&bytes, |p| p.outputs[1].bip32_derivation.clear());
    let mut flow = offered_flow(&tv, unclaimed);
    continue_to(&mut flow, &tv, Step::Transaction);
    let titled = tv.showing(|view, show| {
        faraday_present::fill(&flow, view, show)
            .choice_rows()
            .iter()
            .any(|r| r.title.as_str() == EN.app_transaction)
    });
    assert!(titled, "Transaction's own row stands");
    assert!(subs(&flow, &tv, EN.app_transaction).is_empty());
}

/// Invariant: Once Signers is reached, each of the wallet's keys stands under Signers' row by its fingerprint, the key held here marked "Signs here" and the others unmarked; before Signers is reached none stands; the rows take no press while Signers is open, and from Sign a press on a key's row opens Signers.
/// Regression: The keys listed under Signers before the person reached it, a cosigner's key marked as signing here, or a key's row opening no step.
/// Owner: app
#[test]
fn the_wallets_keys_stand_under_signers_once_reached_and_open_it() {
    let tv = TestView::demo()
        .with_key(test_seeds()[0])
        .with_loaded_wallet(kits()[0].clone());
    let mut flow = offered_flow(&tv, unsigned(&kits()[0]).expect("a spend"));
    assert!(
        subs(&flow, &tv, EN.app_signers).is_empty(),
        "Signers is not reached yet"
    );

    continue_to(&mut flow, &tv, Step::Signers);
    let rows = subs(&flow, &tv, EN.app_signers);
    let marks: Vec<(String, Option<String>)> = rows
        .iter()
        .map(|r| (r.head.clone(), r.mark.clone()))
        .collect();
    assert_eq!(marks.len(), 3, "{marks:?}");
    assert_eq!(marks.iter().filter(|(_, m)| m.is_some()).count(), 1);
    let here = fingerprint(0).expect("a key");
    assert!(
        marks.contains(&(here, Some(EN.step_signs_here.to_string()))),
        "{marks:?}"
    );
    assert!(
        rows.iter().all(|r| r.press.is_none()),
        "no press while Signers is open"
    );

    continue_to(&mut flow, &tv, Step::Sign);
    let press = subs(&flow, &tv, EN.app_signers)
        .into_iter()
        .find_map(|r| r.press)
        .expect("a key's row takes a press");
    pressed(&mut flow, &tv, press);
    assert!(flow.inner().at() == Step::Signers);
}

/// Invariant: While a key the spend uses is held for its backup, no key under Signers is marked "Signs here", though the key held here is still to sign.
/// Regression: The key made here marked "Signs here" while Sign refuses to sign with it until its backup is done.
/// Owner: app
#[test]
fn no_key_is_marked_signs_here_while_one_owes_its_backup() {
    let tv = TestView::demo()
        .with_key(test_seeds()[0])
        .with_held_key()
        .with_loaded_wallet(kits()[0].clone());
    let mut flow = offered_flow(&tv, unsigned(&kits()[0]).expect("a spend"));
    continue_to(&mut flow, &tv, Step::Signers);
    let rows = subs(&flow, &tv, EN.app_signers);
    assert_eq!(rows.len(), 3);
    assert!(
        rows.iter().all(|r| r.mark.is_none()),
        "{:?}",
        rows.iter().map(|r| r.mark.clone()).collect::<Vec<_>>()
    );
}

/// Invariant: A key whose verified signature is in the file reads "Signed" under Signers, whether a cosigner's copy brought it or this device made it; once a key here has signed, a press on a key's row opens Signers no more, as the steps before Sign.
/// Regression: A cosigner's signature in the file left unmarked, so the person cannot see who has signed, or a key's row still opening Signers after the spend was signed here.
/// Owner: app
#[test]
fn a_signature_in_the_file_reads_signed_and_signing_here_ends_the_rows_press() {
    let (_, cosigned) = spend().expect("the Savings spend");
    let tv = TestView::demo()
        .with_key(test_seeds()[0])
        .with_loaded_wallet(kits()[0].clone());
    let cx = tv.ctx();
    let fp = cx.view.session.keys().key_refs(cx.compute)[0].fingerprint;
    let mut flow = offered_flow(&tv, cosigned);
    continue_to(&mut flow, &tv, Step::Signers);
    let mark = |flow: &State, of: &str| {
        subs(flow, &tv, EN.app_signers)
            .into_iter()
            .find(|r| r.head == of)
            .and_then(|r| r.mark)
    };
    let cosigner = fingerprint(1).expect("a key");
    let here = fingerprint(0).expect("a key");
    assert_eq!(
        mark(&flow, &cosigner).as_deref(),
        Some(EN.step_choice_signed)
    );
    assert_eq!(mark(&flow, &here).as_deref(), Some(EN.step_signs_here));

    // Signed here: the session's answer brings the file back with this key's signature.
    continue_to(&mut flow, &tv, Step::Sign);
    let _ = route::<Spend>(&mut flow, FlowMsg::Own(Own::Press(Press::SignHere)), &cx);
    let ticket = flow.inner().pending.as_ref().expect("a signing out").ticket;
    let _ = route::<Spend>(
        &mut flow,
        FlowMsg::Own(Own::Signed {
            ticket,
            done: Ok(Signed {
                psbt: Bytes::new(spend_complete().expect("the signed spend")),
                round: None,
                signing: SignResult {
                    signed_inputs: vec![InputSignature {
                        index: 0,
                        fingerprint: fp,
                        kind: SigKind::Ecdsa,
                        sig_bytes: Vec::new(),
                        verified: true,
                        deterministic_ok: true,
                        musig: None,
                    }],
                    nonces_shared: 0,
                    nonces_written: Vec::new(),
                    complete: true,
                },
            }),
        }),
        &cx,
    );
    assert_eq!(mark(&flow, &here).as_deref(), Some(EN.step_choice_signed));
    let rows = subs(&flow, &tv, EN.app_signers);
    assert_eq!(rows.len(), 3);
    assert!(
        rows.iter().all(|r| r.press.is_none()),
        "no key row opens Signers once a key here signed"
    );
    assert!(flow.inner().at() != Step::Signers);
}
