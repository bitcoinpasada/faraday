//! The name a wallet is made with: what the session is given at Make the wallet.

use super::run::{Run, begun, card, onward, send};
use super::*;

/// The name of the wallet the Keys step's Continue gives the session.
fn made_as(run: &mut Run, tv: &TestView, ses: &Session) -> String {
    let mut fx = onward(run, tv, ses);
    let (change, _) = changed(fx.changes.remove(0));
    let session::Change::AddWallet(add) = some_change(&change) else {
        panic!("the wallet is added");
    };
    add.name
        .as_ref()
        .map(|t| t.as_str().to_string())
        .unwrap_or_default()
}

/// The name of a wallet made from `name` at account 1.
fn at_account_1(name: &str) -> String {
    let named = Text::fill(faraday_strings::EN.create_at_account, &[name, "1"]);
    named.as_str().to_string()
}

/// New wallet from the held wallet `name`, a 2-of-2 of the session's keys at account 0.
fn from_held(name: &str) -> (TestView, Session, Run) {
    let (tv, ses) = (view(), Session::of(&[0, 1]));
    let mut held = Session::of(&[0, 1]).wallet(7, NewKind::Multi, &[0, 1], 2, 0);
    held.name = Text::of(name);
    let ses = ses.with_wallets(vec![held]);
    let c = cx(&tv, &ses);
    let mut run = begun(&c);
    let from = FlowMsg::Own(Own::From(WalletId::minted(7)));
    let _ = seen(faraday_kernel::route::<MakeWallet>(&mut run, from, &c));
    (tv, ses, run)
}

/// Invariant: A wallet made from another is given to the session as the other's name and the new account, the account whole however long the name is; once its kind is changed it takes the kind's name in place of the other's.
/// Regression: The session was given no name, so a wallet made from another at the next account was shown as plain "Wallet" beside it.
/// Owner: app
#[test]
fn a_wallet_made_from_another_is_named_after_it_with_its_account() {
    let (tv, ses, mut run) = from_held("Savings");
    assert_eq!(made_as(&mut run, &tv, &ses), at_account_1("Savings"));

    let long = "a".repeat(64);
    let (tv, ses, mut run) = from_held(&long);
    let name = made_as(&mut run, &tv, &ses);
    assert!(name.ends_with(&at_account_1("a")), "{name}");
    assert!(name.len() <= faraday_intake::wallet::WALLET_NAME_MAX);

    let (tv, ses, mut run) = from_held("Savings");
    let c = cx(&tv, &ses);
    for to in [Step::Quorum, Step::Kind] {
        let _ = send(&mut run, &c, FlowPress::Back);
        assert_eq!(run.inner().at, to);
    }
    let _ = card(&mut run, &tv, &ses, Press::MoreKinds);
    let nested = Press::Kind(NewKind::MultiNested.index());
    let _ = card(&mut run, &tv, &ses, nested);
    let _ = onward(&mut run, &tv, &ses);
    let kind = faraday_strings::EN.create_multisig_nested;
    assert_eq!(made_as(&mut run, &tv, &ses), at_account_1(kind));
}

/// Invariant: A wallet made from no other is given to the session as "New wallet" and its number, one past the wallets held.
/// Regression: Every wallet made was given no name, so two of them were both shown as "Wallet".
/// Owner: app
#[test]
fn a_new_wallet_is_numbered_past_the_wallets_held() {
    let (tv, ses) = (view(), Session::of(&[0, 1]));
    let held = Session::of(&[0, 1]).wallet(7, NewKind::Multi, &[0, 1], 2, 0);
    let ses = ses.with_wallets(vec![held]);
    let c = cx(&tv, &ses);
    let mut run = begun(&c);
    let _ = card(&mut run, &tv, &ses, Press::Kind(NewKind::Multi.index()));
    let _ = card(&mut run, &tv, &ses, Press::N(-1));
    let _ = onward(&mut run, &tv, &ses);
    let _ = send(&mut run, &c, FlowPress::Own(Press::SlotHere(0, ses.fp(1))));
    let _ = send(&mut run, &c, FlowPress::Own(Press::SlotHere(1, ses.fp(0))));
    let second = Text::fill(faraday_strings::EN.create_make_new_wallet, &["2"]);
    assert_eq!(made_as(&mut run, &tv, &ses), second.as_str());
}
