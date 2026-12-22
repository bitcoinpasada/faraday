//! A Coldcard export of a single-sig and a silent payments account, taken on the tab.

use faraday_bip::keys::Network;
use faraday_kernel::session::FileKind;
use faraday_kernel::{FileId, StepFlow};
use faraday_strings::{EN, fill};
use faraday_testkit::coldcard_export_on;

use super::opens::Desk;
use super::start_over::{answer, open, question};
use crate::{Out, Own, State, Step};

const NAME: &str = "coldcard.json";

/// The export, of both accounts or the single-sig one alone, in Files.
fn export(desk: &mut Desk, both: bool) -> FileId {
    let text = coldcard_export_on(Network::Mainnet, both);
    desk.file(NAME, FileKind::Wallet, text.as_bytes())
}

/// Open on the file, pressed on What do you have?.
fn opened(desk: &mut Desk) -> State {
    let mut flow = desk.holding();
    let _ = desk.press(&mut flow, &fill(EN.spend_backup_open, &[NAME]));
    flow
}

/// Invariant: With no spend open, Open on an export of two accounts adds nothing until one is chosen: Cancel and Back add none and ask again at the next press, and each choice opens that account's wallet.
/// Regression: The tab loaded the single-sig account and never asked, so someone whose money is on the silent payments account saw an empty wallet.
/// Owner: app
/// Slow (over 0.1 s): each seed loaded and each wallet made derives keys.
#[test]
fn an_export_of_two_accounts_asks_which_one_opens() {
    for silent in [false, true] {
        let mut desk = Desk::new();
        let _ = export(&mut desk, true);
        let mut flow = opened(&mut desk);
        let [_, _, cancel] = desk.which(&flow).expect("it asks which account");
        let _ = desk.send(&mut flow, cancel.into());
        assert!(desk.which(&flow).is_none() && desk.held.wallets.is_empty());
        assert_eq!(flow.inner().at(), Step::Holding);

        let label = fill(EN.spend_backup_open, &[NAME]);
        let _ = desk.press(&mut flow, &label);
        assert!(desk.which(&flow).is_some(), "Cancel settled nothing");
        let _ = desk.back(&mut flow);
        assert!(desk.which(&flow).is_none() && desk.held.wallets.is_empty());

        let _ = desk.press(&mut flow, &label);
        let which = desk.which(&flow).expect("it asks which account");
        let _ = desk.send(&mut flow, which[usize::from(silent)].clone().into());
        let [wallet] = desk.held.wallets.as_slice() else {
            panic!("the account chosen is the one wallet");
        };
        assert_eq!(wallet.policy.silent().is_some(), silent);
        assert_eq!(flow.inner().wallet(), Some(wallet.id));
    }
}

/// Invariant: An account chosen is kept for the session: the same export taken again, after Start over too, opens that account's wallet with no question.
/// Regression: The same file asked the same question every time it was taken.
/// Owner: app
#[test]
fn a_chosen_account_is_not_asked_again() {
    let mut desk = Desk::new();
    let _ = export(&mut desk, true);
    let mut flow = opened(&mut desk);
    let [_, silent, _] = desk.which(&flow).expect("it asks which account");
    let _ = desk.send(&mut flow, silent.into());
    desk.held.wallets.clear();
    let _ = desk.send(&mut flow, crate::Press::StartOver.into());
    let _ = desk.press(&mut flow, &fill(EN.spend_backup_open, &[NAME]));
    assert!(desk.which(&flow).is_none());
    assert!(desk.held.wallets[0].policy.silent().is_some());
}

/// Invariant: An export of one account opens its wallet with no question, and so does one whose silent payments account is refused, which leaves the single-sig one.
/// Regression: Every Coldcard file asked which account, or a broken silent payments entry kept the whole file out.
/// Owner: app
#[test]
fn an_export_with_one_account_to_open_asks_nothing() {
    let broken = coldcard_export_on(Network::Mainnet, true)
        .replace("\"spscan\":\"", "\"spscan\":\"not a key ");
    let one = coldcard_export_on(Network::Mainnet, false);
    for text in [one, broken] {
        let mut desk = Desk::new();
        let _ = desk.file(NAME, FileKind::Wallet, text.as_bytes());
        let flow = opened(&mut desk);
        assert!(desk.which(&flow).is_none());
        let [wallet] = desk.held.wallets.as_slice() else {
            panic!("the single-sig account's wallet opens");
        };
        assert!(wallet.policy.silent().is_none());
        assert_eq!(flow.inner().at(), Step::Check);
    }
}

/// The single-sig account's wallet open from a file of its own, a spend of it open, and the export
/// of both accounts in Files, its account not chosen yet.
fn spending(begun: bool) -> (Desk, State, FileId) {
    let mut desk = Desk::new();
    let _ = export(&mut desk, false);
    let mut flow = opened(&mut desk);
    let wallet = flow.inner().wallet();
    assert!(wallet.is_some());
    let both = export(&mut desk, true);
    let _ = desk.send(&mut flow, open(wallet, begun));
    (desk, flow, both)
}

/// Invariant: With a begun spend open, Files' offer of an export whose account is not settled asks Start over's question before anything else, though its single-sig account is the spend's own wallet, and Keep going leaves the spend and the wallet. With nothing of the spend to lose the account is asked at once: Cancel leaves the spend, and the other account's wallet gives it up as it opens.
/// Regression: The file was taken as the spend's own wallet, so the silent payments account chosen then ended a half-signed spend with no question; or the spend went before any account was chosen.
/// Owner: app
/// Slow (over 0.1 s): each seed loaded and each wallet made derives keys.
#[test]
fn an_export_taken_over_an_open_spend_leaves_it_until_an_account_opens() {
    let (mut desk, mut flow, both) = spending(true);
    let wallet = flow.inner().wallet();
    assert!(desk.send(&mut flow, Own::TakeFile(both)).is_empty());
    assert!(question(&desk, &flow).is_some() && desk.which(&flow).is_none());
    assert!(answer(&mut desk, &mut flow, EN.flow_keep_going).is_empty());
    assert!(flow.inner().spend_begun() && flow.inner().wallet() == wallet);
    assert_eq!(desk.held.wallets.len(), 1);

    let (mut desk, mut flow, both) = spending(false);
    let wallet = flow.inner().wallet();
    assert!(desk.send(&mut flow, Own::TakeFile(both)).is_empty());
    assert!(question(&desk, &flow).is_none());
    let [_, _, cancel] = desk.which(&flow).expect("it asks which account");
    assert!(desk.send(&mut flow, cancel.into()).is_empty());
    assert_eq!(flow.inner().wallet(), wallet);

    assert!(desk.send(&mut flow, Own::TakeFile(both)).is_empty());
    let [_, silent, _] = desk.which(&flow).expect("it asks which account");
    let outs = desk.send(&mut flow, silent.into());
    assert!(matches!(outs.as_slice(), [Out::GiveUp]));
    assert_ne!(flow.inner().wallet(), wallet);
}

/// Invariant: With a begun spend of the single-sig account open, the export whose single-sig account was chosen here is taken with no question, as that spend's own wallet.
/// Regression: The file the spend's wallet came from asked to give the spend up.
/// Owner: app
#[test]
fn an_export_settled_as_single_sig_is_the_spends_own() {
    let mut desk = Desk::new();
    let both = export(&mut desk, true);
    let mut flow = opened(&mut desk);
    let [single, _, _] = desk.which(&flow).expect("it asks which account");
    let _ = desk.send(&mut flow, single.into());
    let wallet = flow.inner().wallet();
    let _ = desk.send(&mut flow, open(wallet, true));
    assert!(desk.send(&mut flow, Own::TakeFile(both)).is_empty());
    assert!(question(&desk, &flow).is_none() && desk.which(&flow).is_none());
    assert_eq!(flow.inner().wallet(), wallet);
}
