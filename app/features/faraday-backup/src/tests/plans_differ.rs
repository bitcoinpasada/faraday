//! Lock and write waits while the open vaults keep copies of the wallet's plan that differ: the
//! plan is kept in each vault that keeps it, and no stick is written from one copy while another
//! says otherwise.

use faraday_plan::Answers;
use faraday_plan::text::{SealLine, with_seals};

use super::handover::{at_the_sticks, sealed_description, with};
use super::{go_on, on, stopped};
use crate::Refusal;
use crate::tests_plan::{held_of, shelf_twice, wallets};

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
