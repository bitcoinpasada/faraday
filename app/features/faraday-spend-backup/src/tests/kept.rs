//! What a lock keeps of the tab, and the tab the next process starts with.

use faraday_app_test::seen;
use faraday_bip::keys::Fingerprint;
use faraday_kernel::session::FileKind;
use faraday_kernel::{Carried, CarryValue, Feature, Notice, StepFlow};
use faraday_strings::EN;
use faraday_text::Text;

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

/// Opens the native SegWit wallet of the one seed from its description, and says its money shows.
fn checked(desk: &mut Desk, seed: Fingerprint) -> (State, String) {
    let text = {
        let mut cx = desk.tv.ctx();
        cx.view.session = &desk.held;
        crate::opens::single(Kind::NativeSegwit, seed, &cx).expect("the seed is held")
    };
    let file = desk.file("mine.txt", FileKind::Wallet, text.as_str().as_bytes());
    let mut flow = desk.holding();
    let _ = desk.send(&mut flow, Press::UseFile(file).into());
    assert_eq!(flow.inner().at(), Step::Check);
    let _ = desk.press(&mut flow, EN.spend_backup_yes_my_money);
    assert_eq!(flow.inner().at(), Step::Write);
    (flow, text.as_str().to_owned())
}

/// Invariant: A lock keeps the files that came in by name, the pages closed and the page open, and the wallet. In the next process, whose files and wallets have other handles and which holds no wallet, the one description that came in opens by itself: the tab shows again on the page the lock found open, with no press and the money not asked twice.
/// Regression: A lock forgot the tab: everything was brought in again and the money checked twice; or a handle of the old process named another file in the new one; or the description waited for a press on Open.
/// Owner: app
/// Slow (over 0.1 s): each seed loaded and each wallet made derives keys.
#[test]
fn a_lock_keeps_where_the_tab_stood_by_names() {
    for back in [false, true] {
        let (mut desk, seed) = one_seed();
        let (mut flow, text) = checked(&mut desk, seed);
        if back {
            let _ = desk.back(&mut flow);
            assert_eq!(flow.inner().at(), Step::Check);
        }
        let at = flow.inner().at();
        let mut into = carried(&mut flow);

        let (mut next, _) = one_seed();
        let _ = next.file("other.txt", FileKind::Other, b"a file of another kind");
        let file = next.file("mine.txt", FileKind::Wallet, text.as_bytes());
        let (flow, outs) = next.restart(&mut into);
        assert!(matches!(outs.as_slice(), [Out::Open]));
        assert_eq!(flow.inner().came(), [Came::File(file)]);
        assert_eq!(next.held.wallets.len(), 1);
        assert_eq!(flow.inner().at(), at);
    }
}

/// Invariant: After a lock nothing opens by itself where two wallets' descriptions came in, nor where the one in Files was not brought in here: What do you have? offers them.
/// Regression: One of two wallets was opened for the person, or a file of Files nobody chose.
/// Owner: app
/// Slow (over 0.1 s): each seed loaded and each wallet made derives keys.
#[test]
fn a_lock_opens_no_wallet_the_person_did_not_choose() {
    let savings = faraday_testkit::savings();
    for second in [false, true] {
        let (mut desk, seed) = one_seed();
        let (mut flow, text) = checked(&mut desk, seed);
        if second {
            let file = desk.file("savings.txt", FileKind::Wallet, savings.as_bytes());
            let _ = desk.send(&mut flow, Press::UseFile(file).into());
        }
        let mut into = carried(&mut flow);

        let (mut next, _) = one_seed();
        let _ = next.file("savings.txt", FileKind::Wallet, savings.as_bytes());
        if second {
            let _ = next.file("mine.txt", FileKind::Wallet, text.as_bytes());
        }
        let (flow, _) = next.restart(&mut into);
        assert!(next.held.wallets.is_empty());
        assert!(next.sheet(&flow).is_none());
        assert_eq!(flow.inner().at(), Step::Holding);
        let open = Text::fill(EN.spend_backup_open, &["savings.txt"]);
        assert!(next.draws(&flow, open.as_str()));
    }
}

/// Invariant: A tab opened and locked before any press on it is shown again after the lock, as one a press was made on.
/// Regression: Only a press told the tab it was on screen, so one just opened was forgotten by the lock.
/// Owner: app
#[test]
fn a_tab_just_opened_is_shown_again_after_a_lock() {
    let mut desk = Desk::new();
    let (mut flow, outs) = desk.restart(&mut Carried::empty());
    assert!(outs.is_empty());
    assert!(carried(&mut flow).take::<Kept>(KEPT).is_none());
    let _ = desk.send(&mut flow, Own::Shown);
    let (flow, outs) = desk.restart(&mut carried(&mut flow));
    assert!(matches!(outs.as_slice(), [Out::Open]));
    assert_eq!(flow.inner().at(), Step::Map);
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

/// Invariant: A file whose name holds a tab or a line break is left out of what a lock keeps, and the rest of the tab is kept.
/// Regression: The name's own break ends its line, so nothing of the entry reads back and the tab is forgotten, or its rest is read as another line of the tab.
/// Owner: app
#[test]
fn a_name_that_would_not_read_back_is_left_out() {
    let kept = Kept {
        active: true,
        route: Some(crate::Route::Paper),
        open: Some(crate::Open::Spend),
        closed: vec![crate::Page::Map],
        wallet: None,
        from_card: true,
        came: ["mine.txt", "a\ncard\t1", "b\tc", "two words.txt"]
            .map(Text::of)
            .to_vec(),
    };
    let read = Kept::decode(kept.encode().expose()).expect("the entry reads");
    assert_eq!(read.came, ["mine.txt", "two words.txt"].map(Text::of));
    let same = Kept {
        came: read.came.clone(),
        ..kept
    };
    assert!(read == same);
}
