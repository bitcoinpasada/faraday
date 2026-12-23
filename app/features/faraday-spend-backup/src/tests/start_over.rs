//! Start over, Cancel and a file offered again beside a spend that is open: a begun spend is never
//! given up without a question.

use faraday_kernel::session::{FileKind, SpendOpen};
use faraday_kernel::{CancelOffer, FlowMsg, StepFlow, WalletId};
use faraday_present::ShowFlow;
use faraday_strings::EN;
use faraday_text::Text;

use super::opens::{Desk, one_seed};
use crate::{Kind, Out, Own, Press, SpendBackup, State, Step};

pub(super) fn open(wallet: Option<WalletId>, begun: bool) -> Own {
    Own::Spending(Some(SpendOpen {
        wallet,
        source: Text::of("pay.psbt"),
        txid: [0; 32],
        begun,
        finished: false,
    }))
}

/// What the question over the card says, and its answers by their labels.
pub(super) fn question(desk: &Desk, flow: &State) -> Option<(String, Vec<(&'static str, Press)>)> {
    let mut cx = desk.tv.ctx();
    cx.view.session = &desk.held;
    faraday_app_test::with_show(|show| {
        <SpendBackup as ShowFlow>::question(flow.inner(), &cx.view, show).map(|q| {
            let said: Vec<&str> = q.lines.iter().map(Text::as_str).collect();
            (said.join(" "), q.answers)
        })
    })
}

/// The question's answer with this label, pressed.
pub(super) fn answer(desk: &mut Desk, flow: &mut State, label: &str) -> Vec<Out> {
    let (_, answers) = question(desk, flow).expect("the question is up");
    let (_, press) = answers
        .into_iter()
        .find(|(l, _)| *l == label)
        .expect("the answer is drawn");
    desk.send(flow, press.into())
}

/// Two wallets of the one seed, each a file of Files: the first opened and chosen.
fn one_of_two() -> (Desk, State, [faraday_kernel::FileId; 2]) {
    let (mut desk, seed) = one_seed();
    let files = [Kind::NativeSegwit, Kind::NestedSegwit].map(|kind| {
        let text = {
            let mut cx = desk.tv.ctx();
            cx.view.session = &desk.held;
            crate::opens::single(kind, seed, &cx).expect("the seed is held")
        };
        desk.file("wallet.txt", FileKind::Wallet, text.as_str().as_bytes())
    });
    let mut flow = desk.holding();
    let _ = desk.send(&mut flow, Own::TakeFile(files[0]));
    assert_eq!(desk.held.wallets.len(), 1);
    assert_eq!(flow.inner().at(), Step::Check);
    (desk, flow, files)
}

/// Invariant: Start over and Cancel act at once while no step of a spend is done, and leave the spend alone or end with the tab. With a step done both ask first: Keep going and Back leave everything as it was, and only the yes starts the tab again and gives the spend up.
/// Regression: Start over forgot the tab beside a half-signed spend with no question asked, and the spend stayed open behind it.
/// Owner: app
/// Slow (over 0.1 s): each seed loaded and each wallet made derives keys.
#[test]
fn a_begun_spend_goes_only_by_the_questions_yes() {
    let (mut desk, mut flow, _) = one_of_two();
    let wallet = flow.inner().wallet();
    let _ = desk.send(&mut flow, open(wallet, false));
    assert!(matches!(flow.inner().cancel(), CancelOffer::Now));
    assert!(desk.send(&mut flow, Press::StartOver.into()).is_empty());
    assert!(question(&desk, &flow).is_none());
    assert_eq!(flow.inner().route(), None, "it began again at once");

    let (mut desk, mut flow, _) = one_of_two();
    let _ = desk.send(&mut flow, open(wallet, true));
    assert!(matches!(flow.inner().cancel(), CancelOffer::Ask(_)));
    assert!(desk.send(&mut flow, Press::StartOver.into()).is_empty());
    let (said, _) = question(&desk, &flow).expect("it asks");
    assert_eq!(said, EN.flow_lost_spend);
    assert!(answer(&mut desk, &mut flow, EN.flow_keep_going).is_empty());
    assert!(question(&desk, &flow).is_none());

    let _ = desk.send(&mut flow, Press::StartOver.into());
    {
        let mut cx = desk.tv.ctx();
        cx.view.session = &desk.held;
        let fx = faraday_app_test::seen(faraday_kernel::route::<SpendBackup>(
            &mut flow,
            FlowMsg::Back,
            &cx,
        ));
        assert!(fx.outs.is_empty(), "Back only puts the question away");
    }
    assert!(question(&desk, &flow).is_none());
    assert_eq!(flow.inner().wallet(), wallet);
    assert_eq!(flow.inner().at(), Step::Check);

    let _ = desk.send(&mut flow, Press::StartOver.into());
    let outs = answer(&mut desk, &mut flow, EN.spend_backup_start_over);
    assert!(matches!(outs.as_slice(), [Out::GiveUp]));
    assert_eq!(flow.inner().at(), Step::Holding);
    assert_eq!(flow.inner().wallet(), None);
    assert!(flow.inner().came().is_empty());
}

/// Invariant: Files' offer of the begun spend's own wallet takes the file with no question. The offer of another wallet asks first and takes nothing; offered again after the yes, it opens its wallet, and a spend of the other one with no step done stays while a file is refused and gives way unasked once one opens, with that file alone as what came in.
/// Regression: Another wallet's file took the tab over, and the half-signed spend was left behind or lost with no question; or a spend went before the file was accepted, and the tab begun again kept every file that had come in (main 4e38374d4).
/// Owner: app
/// Slow (over 0.1 s): each seed loaded and each wallet made derives keys.
#[test]
fn another_wallets_file_asks_before_the_begun_spend_goes() {
    let (mut desk, mut flow, [own, other]) = one_of_two();
    let wallet = flow.inner().wallet();
    let _ = desk.send(&mut flow, open(wallet, true));
    assert!(desk.send(&mut flow, Own::TakeFile(own)).is_empty());
    assert!(question(&desk, &flow).is_none(), "its own wallet's file");

    let held = desk.held.wallets.len();
    assert!(desk.send(&mut flow, Own::TakeFile(other)).is_empty());
    assert!(question(&desk, &flow).is_some());
    assert_eq!(desk.held.wallets.len(), held, "nothing is taken yet");
    assert_eq!(flow.inner().wallet(), wallet);
    assert!(!flow.inner().came().contains(&crate::Came::File(other)));

    let outs = answer(&mut desk, &mut flow, EN.spend_backup_start_over);
    assert!(matches!(outs.as_slice(), [Out::GiveUp]));
    let _ = desk.send(&mut flow, Own::Spending(None));
    let _ = desk.send(&mut flow, Own::TakeFile(other));
    assert_eq!(desk.held.wallets.len(), held + 1);
    assert_ne!(flow.inner().wallet(), wallet);

    let (mut desk, mut flow, [_, other]) = one_of_two();
    let wallet = flow.inner().wallet();
    let _ = desk.send(&mut flow, open(wallet, false));
    let bad = desk.file("bad.txt", FileKind::Wallet, b"no wallet at all");
    assert!(desk.send(&mut flow, Own::TakeFile(bad)).is_empty());
    assert_eq!(flow.inner().wallet(), wallet);
    let outs = desk.send(&mut flow, Own::TakeFile(other));
    assert!(matches!(outs.as_slice(), [Out::GiveUp]));
    assert_ne!(flow.inner().wallet(), wallet);
    assert_eq!(flow.inner().came(), [crate::Came::File(other)]);
}
