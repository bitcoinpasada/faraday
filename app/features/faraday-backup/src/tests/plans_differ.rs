//! Lock and write waits while the open vaults keep copies of the wallet's plan that differ: the
//! plan is kept in each vault that keeps it, and no stick is written from one copy while another
//! says otherwise.

use faraday_kernel::Carried;
use faraday_plan::Answers;
use faraday_plan::text::{SealLine, with_seals};

use super::handover::{at_the_sticks, sealed_description, with};
use super::{go_on, on, stopped, tell};
use crate::tests_plan::{held_of, saves, shelf_twice, wallets};
use crate::{Own, Refusal};

/// Invariant: With two copies of the wallet's plan that differ, Lock and write is refused as differing; with two copies alike it goes on, whatever each says of the other vaults' seals and of the keys that wait.
/// Regression: The sticks were written from the first copy read while another vault kept a different plan, so the backup on the sticks and the plan in a vault disagreed; then the copies were compared with the other vault's seal count each records, so no plan kept in two vaults could be locked and written.
/// Owner: app
#[test]
fn lock_and_write_is_refused_while_the_copies_of_the_plan_differ() {
    let (policy, _) = wallets();
    let held = held_of(&policy);
    let plan = sealed_description();
    let text = plan.to_text();
    let form = Answers {
        form: [!plan.form[0], !plan.form[1]],
        ..plan
    };
    let seal = SealLine {
        id: [b'7'; 32],
        count: 2,
        digest: [0x42; 32],
    };
    let mut own_lines = with_seals(&text, &[seal]);
    own_lines.push_str("held 73c5da0a\n");
    for (copy, differ) in [(&*form.to_text(), true), (&*own_lines, false)] {
        let view = with(shelf_twice(&policy, &text, copy));
        let cx = on(&view, &held);
        let mut state = at_the_sticks(&cx);
        let why = stopped(&state, &cx);
        assert_eq!(matches!(why, Some(Refusal::PlansDiffer)), differ);
        assert_eq!(why.is_some(), differ);
        assert_eq!(go_on(&mut state, &cx).changes.is_empty(), differ);
    }
}

/// Invariant: Of two kept copies of the wallet's plan that differ, in either order, the first read is shown and nothing is saved by it: a vault's copy is written over only once the person makes the checklist, and Lock and write waits until then. Nothing in a plan's record says which is the newer.
/// Regression: Nothing held that a vault opened with an older plan leaves the newer one alone until a press.
/// Owner: app
#[test]
fn an_older_copy_of_the_plan_writes_over_nothing_by_itself() {
    let (policy, _) = wallets();
    let held = held_of(&policy);
    let older = sealed_description();
    let newer = Answers {
        form: [!older.form[0], !older.form[1]],
        ..sealed_description()
    };
    for (first, second) in [(&older, &newer), (&newer, &older)] {
        let view = with(shelf_twice(&policy, &first.to_text(), &second.to_text()));
        let cx = on(&view, &held);
        let (mut state, _) =
            <crate::BackUp as faraday_kernel::Feature>::start(&mut Carried::empty(), &cx);
        let begin = Own::Begin {
            wallet: faraday_kernel::WalletId::minted(0),
            from: crate::From::Wallet,
        };
        let fx = tell(&mut state, &cx, begin);
        assert!(saves(fx.changes).is_empty());
        assert!(state.inner().answers().form == first.form);
        assert!(state.inner().plans_differ());
    }
}
