//! What do you have? asks for the wallet in Your choices (F351, `docs/SPEND-FROM-BACKUP.md`
//! pages 3 and 7): the loaded wallets stand under the question, below the choices made, and the
//! card keeps no list of its own.

use faraday_app_test::{TestView, with_show};
use faraday_kernel::{Carried, Ctx, Feature};
use faraday_strings::EN;

use super::{State, Step, held_session, loaded_keys, picked, press_in, rows_in, said_in};
use crate::SpendBackup;

/// The flow opened on What do you have?.
fn holding(cx: &Ctx<'_>) -> State {
    let mut flow = <SpendBackup as Feature>::start(&mut Carried::empty(), cx).0;
    let _ = press_in(&mut flow, cx, "Start");
    assert_eq!(faraday_kernel::StepFlow::at(flow.inner()), Step::Holding);
    flow
}

/// The question the open step's pick asks, and how many rows each of its groups holds.
fn asked(flow: &SpendBackup, cx: &Ctx<'_>) -> Option<(String, Vec<usize>)> {
    with_show(|show| {
        let at = faraday_kernel::StepFlow::at(flow);
        faraday_present::pick_of(flow, at, &cx.view, show).map(|pick| {
            (
                pick.question().as_str().to_owned(),
                pick.groups().iter().map(|g| g.rows().len()).collect(),
            )
        })
    })
}

/// Invariant: On What do you have? the wallet is asked in Your choices: the pick asks "Spend from" over each loaded wallet, by its name (the default where it has none), its shape and how many of its keys are here as the line; the card says no "Spend from" and lists no wallet.
/// Regression: The card kept its own list of wallets in place of Your choices' pick (F351: the pick stands inside Your choices, below the choices made).
/// Owner: app
#[test]
fn what_do_you_have_asks_for_the_wallet_in_your_choices() {
    let tv = TestView::device();
    let (mut held, _) = held_session();
    held.keys = loaded_keys();
    let mut cx = tv.ctx();
    cx.view.session = &held;
    let flow = holding(&cx);
    let (question, groups) = asked(flow.inner(), &cx).expect("the step asks for the wallet");
    assert_eq!(question, EN.spend_backup_spend_from_label);
    assert_eq!(groups, vec![1], "one group, the one wallet");
    let wallet = &held.wallets[0];
    let shape = with_show(|show| {
        faraday_kernel::session::shape(&wallet.policy, show.strings())
            .as_str()
            .to_owned()
    });
    let rows = picked(flow.inner(), &cx);
    let [(head, line, Some(_))] = rows.as_slice() else {
        panic!("one wallet, offered");
    };
    // The wallet has no name of its own: it goes by the default.
    assert_eq!(head, EN.wallet_default_name);
    assert_eq!(line, &format!("{shape} · 3 of 3 keys here"));
    assert!(
        !said_in(flow.inner(), &cx)
            .iter()
            .any(|t| t == EN.spend_backup_spend_from_label),
        "the card says no Spend from"
    );
    assert!(
        rows_in(flow.inner(), &cx).is_empty(),
        "the card lists no wallet"
    );
}

/// Invariant: With no wallet loaded, What do you have? still asks "Spend from" in Your choices, over a Wallets group that holds no row (its words say none is loaded).
/// Regression: The question went with the card's list, so with no wallet loaded nothing said where the wallet would stand.
/// Owner: app
#[test]
fn with_no_wallet_loaded_the_question_stands_over_none() {
    let tv = TestView::device();
    let (mut held, _) = held_session();
    held.wallets.clear();
    let mut cx = tv.ctx();
    cx.view.session = &held;
    let flow = holding(&cx);
    let (question, groups) = asked(flow.inner(), &cx).expect("the step asks for the wallet");
    assert_eq!(question, EN.spend_backup_spend_from_label);
    assert_eq!(groups, vec![0], "the Wallets group stands with none");
    assert!(picked(flow.inner(), &cx).is_empty());
}
