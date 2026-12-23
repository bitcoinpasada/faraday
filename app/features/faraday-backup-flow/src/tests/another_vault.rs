//! The Vaults card's file that is another vault, and Use another stick.

use faraday_app_test::TestView;
use faraday_kernel::feature::UnlockAnswer;
use faraday_text::Text;

use crate::kind::{Kind, Step};
use crate::{BackupFlow, Plan, VaultPlan};

/// A GPG key's flow at Vaults: Vault 1 known by its identifier, a file tried for it.
fn trying() -> BackupFlow {
    let known = VaultPlan {
        existing: true,
        salt: Some([1; 32]),
        trying: Some(Text::of("other.kdbx")),
        ..VaultPlan::default()
    };
    let plan = Plan {
        places: vec![vec![0], vec![0]],
        vaults: vec![known],
        ..Plan::default()
    };
    let mut f = BackupFlow::with_plan(Kind::Gpg, plan);
    f.step = Step::Vaults;
    f
}

/// Invariant: A file the vault owner says is another vault is given up: the row names it, the vault is not open, and the plan still knows its own.
/// Regression: The file stayed the one tried, so the row went on offering another vault as this one.
/// Owner: app
#[test]
fn a_file_that_is_another_vault_is_given_up() {
    let mut f = trying();
    f.live.unlocking = Some(0);
    f.unlocked(
        0,
        Err(UnlockAnswer::Another),
        &TestView::device().ctx().view,
    );
    let named = f.live.not_it.as_ref().map(|(v, file)| (*v, file.as_str()));
    assert_eq!(named, Some((0, "other.kdbx")));
    assert!(!f.vault_open(0));
    assert_eq!(f.plan.vaults[0].trying, None);
    assert_eq!(f.plan.vaults[0].salt, Some([1; 32]));
}

/// Invariant: Use another stick, under I do not have its passphrase, goes back to Bring in the sticks with the vault an existing one with no file, its places' sticks to be named again; without I do not have its passphrase pressed it does nothing.
/// Regression: The stick stayed the vault's, so no other could be brought in for it.
/// Owner: app
#[test]
fn use_another_stick_goes_back_to_the_sticks() {
    let mut f = trying();
    f.plan.vaults[0].salt = None;
    f.another_stick(0);
    assert_eq!(f.step, Step::Vaults, "not offered yet");
    f.no_passphrase(0);
    f.another_stick(0);
    assert_eq!(f.step, Step::Sticks);
    let vault = &f.plan.vaults[0];
    assert!(vault.existing && !vault.found());
    assert!(f.slots.iter().all(|s| s.bound.is_none()));
}
