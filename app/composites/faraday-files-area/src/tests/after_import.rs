//! Where the boot import ends, and which vault the pull after a lock unlocks.

use faraday_app_test::{TestView, asked, changed};
use faraday_kernel::session::{self, FileKind};
use faraday_kernel::shared::{AnyChange, Done};
use faraday_kernel::{Carried, Feature as _, WalletId};
use faraday_port::bytes::Bytes;
use faraday_port::storage::{StorageAnswer, StorageAsk, Written};
use faraday_port::{Answer, Ask};
use faraday_testkit::{kits, test_seeds};
use faraday_text::Text;

use super::{Fx, Msg, Out, Press, pumped, send, start, stick_id, sticks_changed};
use crate::{Files, ReadBy};

/// The import over with its last vault open, `before` held as its files came in.
fn landed(view: &TestView, before: Vec<WalletId>) -> Fx {
    let mut state = start(view);
    state.wallets_before = Some(before);
    send(&mut state, view, Msg::ImportLanded)
}

/// Which wallet the wallets page is brought up on, if it is.
fn shown(fx: &Fx) -> Option<WalletId> {
    match fx.outs.as_slice() {
        [Out::WalletMade(id), Out::KeyLoaded] => Some(*id),
        [] => None,
        _ => panic!("the wallets page on one wallet, or nothing"),
    }
}

/// Invariant: An import that ends brings up the first of the wallets it loaded that a key held signs for, else the first it loaded; one that loaded none, and one that ends under a wallet's own sheet, leaves the page as it is.
/// Regression: The import ended on a wallet it had not loaded or could not sign for, or took the page from under the sheet of a wallet still to be confirmed.
/// Owner: app
#[test]
fn an_import_ends_on_a_wallet_it_loaded_that_signs() {
    // Only test key 2 signs for the last: the first two are test key 1's alone.
    let [savings, spending, taproot] = [0, 1, 2].map(|i| kits().swap_remove(i));
    let of = |view: &TestView| -> Vec<WalletId> {
        let ctx = view.ctx();
        ctx.view.session.wallets().iter().map(|w| w.id).collect()
    };
    let watch = TestView::demo()
        .with_selftest_passed()
        .with_loaded_wallet(spending)
        .with_loaded_wallet(taproot)
        .with_loaded_wallet(savings);
    let ids = of(&watch);
    assert_eq!(shown(&landed(&watch, Vec::new())), Some(ids[0]));
    assert_eq!(shown(&landed(&watch, vec![ids[0]])), Some(ids[1]));
    assert_eq!(shown(&landed(&watch, ids.clone())), None);
    let signs = watch.with_key(test_seeds()[1]);
    let ids = of(&signs);
    assert_eq!(shown(&landed(&signs, Vec::new())), Some(ids[2]));
    assert_eq!(shown(&landed(&signs, vec![ids[2]])), Some(ids[0]));

    // A wallet held back for its sheet.
    let mut state = start(&signs);
    let described = Msg::Described(Text::of(super::scanned_hold::DESCRIPTION), ReadBy::HomeScan);
    let mut fx = send(&mut state, &signs, described);
    let (what, reply) = changed(fx.changes.remove(0));
    let AnyChange::Session(session::Change::AddWallet(add)) = what else {
        panic!("the description is added as a wallet");
    };
    let held_back = session::AddRefusal::Unconfirmed(session::Confirm {
        policy: add.policy,
        name: add.name,
        source: add.source,
    });
    let answer = Done::Session(session::Done::AddWallet(Err(held_back)));
    let _ = pumped(&mut state, &signs, reply(answer).0);
    assert!(state.loader.sheet().is_some(), "its sheet is up");
    state.wallets_before = Some(Vec::new());
    let fx = send(&mut state, &signs, Msg::ImportLanded);
    assert_eq!(shown(&fx), None, "the sheet keeps the page");
}

/// Invariant: A vault written to the stick before a lock is the one the stick's pull unlocks after it, and not another locked vault of Files that comes first.
/// Regression: What the last write put on the stick was forgotten at the lock, so the pull unlocked nothing of it.
/// Owner: app
#[test]
fn the_pull_after_a_lock_unlocks_the_vault_written_before_it() {
    use faraday_stick_visit::Press as Visit;
    let stick = || super::a_stick("a", false, &[]);
    let view = TestView::device()
        .with_sticks(vec![stick()])
        .with_outbox_named("v.kdbx");
    let mut state = start(&view);
    sticks_changed(&mut state, &view);
    let write = Msg::Press(Press::StickVisit(Visit::Write(stick_id("a"))));
    let mut fx = pumped(&mut state, &view, write);
    let (_, reply) = changed(fx.changes.remove(0));
    let read = Done::Session(session::Done::TakeFile(Ok(Bytes::new(b"a vault".to_vec()))));
    let mut fx = pumped(&mut state, &view, reply(read).0);
    let (what, reply) = asked(fx.asks.remove(0));
    let Ask::Storage(StorageAsk::Write { name, .. }) = what else {
        panic!("a write to the stick");
    };
    let wrote = StorageAnswer::Written(Ok(Written::Wrote { wrote_as: name }));
    let _ = pumped(&mut state, &view, reply(Answer::Storage(wrote)).0);

    let mut carried = Carried::empty();
    Files::carry(&mut state, &mut carried);
    let after = TestView::device()
        .with_inbox_file("other.kdbx", FileKind::Vault)
        .with_inbox_file("v.kdbx", FileKind::Vault);
    let (next, _) = Files::start(&mut carried, &after.ctx());
    let ctx = after.ctx();
    let unlocked = next.unlock_at_pull(&ctx.view).map(|(_, name)| name);
    assert_eq!(unlocked, Some(Text::of("v.kdbx")));
    let fresh = start(&after).unlock_at_pull(&ctx.view);
    assert!(fresh.is_none(), "with nothing written, none is unlocked");
}
