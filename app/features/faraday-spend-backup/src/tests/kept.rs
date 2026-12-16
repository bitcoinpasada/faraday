//! What a lock keeps of the tab, and the tab the next process starts with.

use faraday_app_test::seen;
use faraday_kernel::session::FileKind;
use faraday_kernel::{Carried, Feature, Notice, StepFlow};
use faraday_strings::EN;

use super::opens::{Desk, one_seed};
use crate::kept::{KEPT, Kept};
use crate::{Came, Kind, Out, Own, Press, SpendBackup, State, Step};

fn carried(flow: &mut State) -> Carried {
    let mut into = Carried::empty();
    <SpendBackup as Feature>::carry(flow, &mut into);
    into
}

fn left(desk: &Desk, flow: &mut State) {
    let mut cx = desk.tv.ctx();
    cx.view.session = &desk.held;
    let _ = seen(<SpendBackup as Feature>::notice(flow, &Notice::Left, &cx));
}

/// Invariant: A lock keeps the files that came in by name, the pages closed and the wallet, and no seed. The next process, whose files and wallets have other handles, shows the tab again where the lock found it on screen, lists the file, and once the same wallet opens goes on past the money already checked.
/// Regression: A lock forgot the tab: everything was brought in again and the money checked twice; or a handle of the old process named another file in the new one.
/// Owner: app
#[test]
fn a_lock_keeps_where_the_tab_stood_by_names() {
    let (mut desk, seed) = one_seed();
    let text = {
        let mut cx = desk.tv.ctx();
        cx.view.session = &desk.held;
        crate::opens::single(Kind::NativeSegwit, seed, &cx).expect("the seed is held")
    };
    let file = desk.file("mine.txt", FileKind::Wallet, text.as_str().as_bytes());
    let mut flow = desk.holding();
    let came = Own::Came {
        seed,
        scanned: false,
    };
    let _ = desk.send(&mut flow, came);
    let _ = desk.send(&mut flow, Own::UseFile(file));
    assert_eq!(flow.inner().at(), Step::Check);
    let _ = desk.press(&mut flow, EN.spend_backup_yes_my_money);
    assert_eq!(flow.inner().at(), Step::Write);
    let mut into = carried(&mut flow);

    let (mut next, _) = one_seed();
    let _ = next.file("other.txt", FileKind::Wallet, b"other");
    let file = next.file("mine.txt", FileKind::Wallet, text.as_str().as_bytes());
    let (mut flow, fx) = {
        let mut cx = next.tv.ctx();
        cx.view.session = &next.held;
        <SpendBackup as Feature>::start(&mut into, &cx)
    };
    assert!(matches!(seen(fx).outs.as_slice(), [Out::Open]));
    assert_eq!(flow.inner().at(), Step::Holding, "no wallet is open yet");
    assert_eq!(flow.inner().came(), [Came::File(file)]);
    let _ = next.send(&mut flow, Press::UseFile(file).into());
    assert_eq!(
        flow.inner().at(),
        Step::Write,
        "the money is not asked twice"
    );
}

/// Invariant: A tab nothing came into keeps nothing once its page is left, and keeps that it was on screen while it is, the words typed for it on Add a key counted as on it.
/// Regression: A lock on another page came back to the tab, or one while the seed was being typed for the tab did not.
/// Owner: app
#[test]
fn a_tab_left_is_not_shown_after_a_lock() {
    let mut desk = Desk::new();
    let shown = |flow: &mut State| carried(flow).take::<Kept>(KEPT).is_some_and(|k| k.active);
    let mut flow = desk.holding();
    assert!(shown(&mut flow));
    let _ = desk.press(&mut flow, EN.spend_backup_type_the_words);
    left(&desk, &mut flow);
    assert!(shown(&mut flow), "the words are typed for it");
    left(&desk, &mut flow);
    assert!(carried(&mut flow).take::<Kept>(KEPT).is_none());

    // A spend that changes on its own page says nothing of this one.
    let _ = desk.send(&mut flow, Own::Spending(None));
    assert!(!shown(&mut flow));
}
