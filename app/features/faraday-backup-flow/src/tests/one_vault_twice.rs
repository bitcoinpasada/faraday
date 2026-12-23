//! Vaults: two vaults of a plan are two vaults.

use faraday_kernel::{Carried, FlowMsg, StepFlow};
use faraday_port::storage::Carry;

use super::gpg_restore::Around;
use crate::kind::Step;
use crate::test_support::kept_gpg_at_vaults;

/// Invariant: A vault file opened for one vault of the plan is not taken for another vault of it: that vault stays locked, its row offers the ways on that need no passphrase, and the card does not go on.
/// Regression: One vault stood for both vaults of the plan, so the key was in one vault where the plan says two.
/// Owner: app
#[test]
fn one_vault_is_not_taken_for_two_of_the_plan() {
    let around = Around::new();
    let carry = Carry {
        inbox: Vec::new(),
        outbox: Vec::new(),
        kept: vec![kept_gpg_at_vaults(2)],
    };
    let mut f = around.started(&mut Carried::from_carry(carry, false).0);
    around.unlock(&mut f, 0);
    assert!(f.inner().vault_open(0));
    around.unlock(&mut f, 1);
    assert!(!f.inner().vault_open(1) && f.inner().without_passphrase(1));
    let _ =
        faraday_kernel::route::<crate::BackupFlow>(&mut f, FlowMsg::Forward, &around.view.ctx());
    assert_eq!(f.inner().at(), Step::Vaults);
}
